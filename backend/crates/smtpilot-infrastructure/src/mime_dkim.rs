use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use mail_builder::MessageBuilder;
use mail_parser::MessageParser;
use rand::rngs::OsRng;
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey, LineEnding};
use rsa::signature::{RandomizedSigner, SignatureEncoding};
use rsa::{RsaPrivateKey, RsaPublicKey};
use sha2::{Digest, Sha256};

use smtpilot_domain::{
    AppError, BounceParser, ComposedMimeOutput, DkimKeyPair, DkimSigner, InboundEventType,
    MimeComposeInput, MimeComposer, ParsedInboundReport,
};

pub struct StalwartMimeComposer;

impl StalwartMimeComposer {
    pub fn html_to_plain_text(html: &str) -> String {
        let mut out = String::with_capacity(html.len());
        let mut in_tag = false;
        for ch in html.chars() {
            match ch {
                '<' => in_tag = true,
                '>' => {
                    in_tag = false;
                    out.push(' ');
                }
                _ if !in_tag => out.push(ch),
                _ => {}
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

impl MimeComposer for StalwartMimeComposer {
    fn compose(&self, input: &MimeComposeInput) -> Result<ComposedMimeOutput, AppError> {
        let mut builder = MessageBuilder::new();
        builder = match &input.from_name {
            Some(name) if !name.trim().is_empty() => {
                builder.from((name.as_str(), input.from_email.as_str()))
            }
            _ => builder.from(input.from_email.as_str()),
        };
        builder = builder
            .to(input.to_email.as_str())
            .subject(input.subject.as_str())
            .message_id(
                input
                    .message_id
                    .trim_start_matches('<')
                    .trim_end_matches('>'),
            );

        let has_text_fallback;
        match (&input.html_body, &input.text_body) {
            (Some(html), Some(text)) if !html.trim().is_empty() && !text.trim().is_empty() => {
                builder = builder.html_body(html.as_str()).text_body(text.as_str());
                has_text_fallback = true;
            }
            (Some(html), _) if !html.trim().is_empty() => {
                let plain = Self::html_to_plain_text(html);
                builder = builder.html_body(html.as_str()).text_body(plain);
                has_text_fallback = true;
            }
            (_, Some(text)) if !text.trim().is_empty() => {
                builder = builder.text_body(text.as_str());
                has_text_fallback = true;
            }
            _ => {
                return Err(AppError::validation_single(
                    "htmlBody",
                    "Email body cannot be empty.",
                ));
            }
        }

        let mut has_unsubscribe_header = false;
        if let Some(unsub) = &input.unsubscribe_url {
            if !unsub.trim().is_empty() {
                builder = builder
                    .header(
                        "List-Unsubscribe",
                        mail_builder::headers::raw::Raw::new(format!("<{}>", unsub.trim())),
                    )
                    .header(
                        "List-Unsubscribe-Post",
                        mail_builder::headers::raw::Raw::new("List-Unsubscribe=One-Click"),
                    );
                has_unsubscribe_header = true;
            }
        }

        let raw_bytes = builder
            .write_to_vec()
            .map_err(|e| AppError::Internal(format!("MIME build error: {}", e)))?;
        let raw_rfc822 = String::from_utf8_lossy(&raw_bytes).to_string();

        Ok(ComposedMimeOutput {
            raw_rfc822,
            has_text_fallback,
            has_unsubscribe_header,
        })
    }
}

pub struct RsaDkimSigner;

impl DkimSigner for RsaDkimSigner {
    fn generate_key_pair(&self) -> Result<DkimKeyPair, AppError> {
        let mut rng = OsRng;
        let private_key = RsaPrivateKey::new(&mut rng, 2048)
            .map_err(|e| AppError::Internal(format!("RSA keygen failed: {}", e)))?;
        let public_key = RsaPublicKey::from(&private_key);

        let private_key_pem = private_key
            .to_pkcs8_pem(LineEnding::LF)
            .map_err(|e| AppError::Internal(format!("PEM encode failed: {}", e)))?
            .to_string();

        let spki_der = public_key
            .to_public_key_der()
            .map_err(|e| AppError::Internal(format!("DER encode failed: {}", e)))?;
        let b64_pub = BASE64.encode(spki_der.as_bytes());
        let public_key_dns_txt = format!("v=DKIM1; k=rsa; p={}", b64_pub);

        Ok(DkimKeyPair {
            public_key_dns_txt,
            private_key_pem,
        })
    }

    fn sign_message(
        &self,
        raw_message: &str,
        domain: &str,
        selector: &str,
        private_key_pem: &str,
    ) -> Result<String, AppError> {
        let normalized = raw_message.replace("\r\n", "\n");
        let (headers_part, body_part) = normalized
            .split_once("\n\n")
            .unwrap_or((&normalized, ""));

        let canonical_body = format!("{}\r\n", body_part.replace('\n', "\r\n").trim_end_matches("\r\n"));
        let body_hash = BASE64.encode(Sha256::digest(canonical_body.as_bytes()));

        let timestamp = chrono::Utc::now().timestamp();
        let dkim_header_stub = format!(
            "DKIM-Signature: v=1; a=rsa-sha256; c=relaxed/relaxed; d={}; s={}; t={}; h=from:to:subject:date:message-id; bh={}; b=",
            domain, selector, timestamp, body_hash
        );

        let private_key = RsaPrivateKey::from_pkcs8_pem(private_key_pem)
            .map_err(|e| AppError::Internal(format!("Invalid DKIM private key: {}", e)))?;
        let signing_key = SigningKey::<Sha256>::new(private_key);

        let data_to_sign = format!("{}\r\n{}", headers_part.replace('\n', "\r\n"), dkim_header_stub);
        let mut rng = OsRng;
        let sig = signing_key.sign_with_rng(&mut rng, data_to_sign.as_bytes());
        let b64_sig = BASE64.encode(sig.to_bytes());

        Ok(format!(
            "{}{}\r\n{}",
            dkim_header_stub,
            b64_sig,
            raw_message.trim_start_matches("\r\n")
        ))
    }
}

pub struct StalwartBounceParser;

impl BounceParser for StalwartBounceParser {
    fn parse_raw_email(&self, raw_email: &[u8]) -> Result<ParsedInboundReport, AppError> {
        let message = MessageParser::default()
            .parse(raw_email)
            .ok_or_else(|| AppError::validation_single("rawEmail", "Unable to parse RFC822 message."))?;

        let subject = message.subject().unwrap_or("").to_lowercase();
        let body_text = message
            .body_text(0)
            .map(|c| c.to_string())
            .unwrap_or_default();
        let body_lower = body_text.to_lowercase();

        let sender_email = message
            .from()
            .and_then(|a| a.first())
            .and_then(|a| a.address())
            .unwrap_or("mailer-daemon@unknown.local")
            .to_string();

        let recipient_email = Self::extract_email_from_text(&body_text)
            .or_else(|| {
                message
                    .to()
                    .and_then(|a| a.first())
                    .and_then(|a| a.address())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| "unknown-recipient@invalid.local".to_string());

        let event_type = if subject.contains("complaint")
            || subject.contains("fbl")
            || body_lower.contains("feedback-type: abuse")
        {
            InboundEventType::SpamComplaint
        } else if body_lower.contains("550")
            || body_lower.contains("user unknown")
            || body_lower.contains("mailbox unavailable")
            || subject.contains("undelivered")
            || subject.contains("delivery status notification")
        {
            InboundEventType::HardBounce
        } else if body_lower.contains("421") || body_lower.contains("try again later") {
            InboundEventType::SoftBounce
        } else {
            InboundEventType::InboundReply
        };

        let diagnostic_code = body_text
            .lines()
            .find(|l| {
                let ll = l.to_lowercase();
                ll.contains("550") || ll.contains("421") || ll.contains("diagnostic-code")
            })
            .map(|s| s.trim().to_string());

        Ok(ParsedInboundReport {
            event_type,
            sender_email,
            recipient_email,
            diagnostic_code,
            summary: message.subject().unwrap_or("Inbound email").to_string(),
        })
    }
}

impl StalwartBounceParser {
    fn extract_email_from_text(text: &str) -> Option<String> {
        for token in text.split_whitespace() {
            let cleaned = token.trim_matches(|c: char| "<>()[],;:\"'".contains(c));
            if cleaned.contains('@') && cleaned.contains('.') {
                return Some(cleaned.to_lowercase());
            }
        }
        None
    }
}
