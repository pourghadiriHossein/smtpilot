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

        if !input.accept_replies {
            builder = builder
                .header(
                    "Auto-Submitted",
                    mail_builder::headers::raw::Raw::new("auto-generated"),
                )
                .header(
                    "Precedence",
                    mail_builder::headers::raw::Raw::new("bulk"),
                );
        }

        for att in &input.attachments {
            builder = builder.attachment(
                att.content_type.as_str(),
                att.filename.as_str(),
                att.content.as_slice(),
            );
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

/// Canonicalize an email body using RFC 6376 section 3.4.4 (`relaxed` body canonicalization).
fn canonicalize_body_relaxed(body: &str) -> String {
    let normalized = body.replace("\r\n", "\n");
    let mut lines: Vec<String> = normalized
        .split('\n')
        .map(|line| {
            let trimmed_end = line.trim_end_matches([' ', '\t']);
            let mut collapsed = String::with_capacity(trimmed_end.len());
            let mut in_wsp = false;
            for ch in trimmed_end.chars() {
                if ch == ' ' || ch == '\t' {
                    if !in_wsp {
                        collapsed.push(' ');
                        in_wsp = true;
                    }
                } else {
                    collapsed.push(ch);
                    in_wsp = false;
                }
            }
            collapsed
        })
        .collect();

    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }

    if lines.is_empty() {
        String::new()
    } else {
        format!("{}\r\n", lines.join("\r\n"))
    }
}

/// Unfold and split raw RFC 5322 headers into `(name, raw_value)` pairs.
fn parse_raw_headers(headers_part: &str) -> Vec<(String, String)> {
    let normalized = headers_part.replace("\r\n", "\n");
    let mut unfolded: Vec<String> = Vec::new();
    for line in normalized.split('\n') {
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some(last) = unfolded.last_mut() {
                last.push_str("\r\n");
                last.push_str(line);
            }
        } else if !line.is_empty() {
            unfolded.push(line.to_string());
        }
    }

    unfolded
        .into_iter()
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.to_string(), value.to_string()))
        })
        .collect()
}

/// Canonicalize a single header using RFC 6376 section 3.4.2 (`relaxed` header canonicalization).
fn canonicalize_header_relaxed(name: &str, value: &str) -> String {
    let lower_name = name.trim().to_ascii_lowercase();
    let unfolded = value.replace("\r\n", "").replace('\n', "");
    let mut collapsed = String::with_capacity(unfolded.len());
    let mut in_wsp = false;
    for ch in unfolded.chars() {
        if ch == ' ' || ch == '\t' {
            if !in_wsp {
                collapsed.push(' ');
                in_wsp = true;
            }
        } else {
            collapsed.push(ch);
            in_wsp = false;
        }
    }
    let trimmed = collapsed.trim_matches(' ');
    format!("{}:{}", lower_name, trimmed)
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
        let (headers_part, body_part) = if let Some((h, b)) = raw_message.split_once("\r\n\r\n") {
            (h, b)
        } else if let Some((h, b)) = raw_message.split_once("\n\n") {
            (h, b)
        } else {
            (raw_message, "")
        };

        let canonical_body = canonicalize_body_relaxed(body_part);
        let body_hash = BASE64.encode(Sha256::digest(canonical_body.as_bytes()));

        let parsed_headers = parse_raw_headers(headers_part);
        let candidate_headers = [
            "from",
            "to",
            "subject",
            "date",
            "message-id",
            "mime-version",
            "content-type",
        ];

        let mut used = vec![false; parsed_headers.len()];
        let mut signed_names: Vec<String> = Vec::new();
        let mut canonical_headers_block = String::new();

        for target in candidate_headers {
            if let Some(idx) = (0..parsed_headers.len())
                .rev()
                .find(|&i| !used[i] && parsed_headers[i].0.trim().eq_ignore_ascii_case(target))
            {
                used[idx] = true;
                signed_names.push(target.to_string());
                canonical_headers_block.push_str(&canonicalize_header_relaxed(
                    &parsed_headers[idx].0,
                    &parsed_headers[idx].1,
                ));
                canonical_headers_block.push_str("\r\n");
            }
        }

        let h_tag = signed_names.join(":");
        let timestamp = chrono::Utc::now().timestamp();
        let dkim_header_value = format!(
            "v=1; a=rsa-sha256; c=relaxed/relaxed; d={}; s={}; t={}; h={}; bh={}; b=",
            domain, selector, timestamp, h_tag, body_hash
        );

        let private_key = RsaPrivateKey::from_pkcs8_pem(private_key_pem)
            .map_err(|e| AppError::Internal(format!("Invalid DKIM private key: {}", e)))?;
        let signing_key = SigningKey::<Sha256>::new(private_key);

        let dkim_canonical = canonicalize_header_relaxed("DKIM-Signature", &dkim_header_value);
        let data_to_sign = format!("{}{}", canonical_headers_block, dkim_canonical);

        let mut rng = OsRng;
        let sig = signing_key.sign_with_rng(&mut rng, data_to_sign.as_bytes());
        let b64_sig = BASE64.encode(sig.to_bytes());

        Ok(format!(
            "DKIM-Signature: {}{}\r\n{}",
            dkim_header_value,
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

#[cfg(test)]
mod tests {
    use super::*;
    use rsa::pkcs1v15::{Signature, VerifyingKey};
    use rsa::pkcs8::DecodePublicKey;
    use rsa::signature::Verifier;

    #[test]
    fn dkim_signature_passes_rfc6376_relaxed_verification() {
        let signer = RsaDkimSigner;
        let key_pair = signer.generate_key_pair().unwrap();

        let composer = StalwartMimeComposer;
        let composed = composer
            .compose(&MimeComposeInput {
                from_name: Some("Smart Space Info".to_string()),
                from_email: "info@smart-space.xyz".to_string(),
                to_email: "pourghadirihossein@gmail.com".to_string(),
                subject: "RFC 6376 Verification Test".to_string(),
                html_body: Some("<p>Hello from <strong>SMTPilot</strong>!</p>".to_string()),
                text_body: Some("Hello from SMTPilot!".to_string()),
                unsubscribe_url: Some("https://smart-space.xyz/unsubscribe".to_string()),
                message_id: "<test-123@smart-space.xyz>".to_string(),
                attachments: Vec::new(),
                accept_replies: true,
            })
            .unwrap();

        let signed = signer
            .sign_message(
                &composed.raw_rfc822,
                "smart-space.xyz",
                "smtpilot1",
                &key_pair.private_key_pem,
            )
            .unwrap();

        let (headers_part, body_part) = signed.split_once("\r\n\r\n").unwrap();
        let headers = parse_raw_headers(headers_part);
        let dkim_val = &headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("DKIM-Signature"))
            .unwrap()
            .1;

        let mut h_tag = "";
        let mut bh_tag = "";
        let mut b_tag = "";
        for part in dkim_val.split(';') {
            let trimmed = part.trim();
            if let Some(v) = trimmed.strip_prefix("h=") {
                h_tag = v;
            } else if let Some(v) = trimmed.strip_prefix("bh=") {
                bh_tag = v;
            } else if let Some(v) = trimmed.strip_prefix("b=") {
                b_tag = v;
            }
        }

        // 1. Verify body hash
        let expected_bh = BASE64.encode(Sha256::digest(canonicalize_body_relaxed(body_part).as_bytes()));
        assert_eq!(bh_tag, expected_bh);

        // 2. Verify RSA-SHA256 signature over canonicalized headers + DKIM-Signature (with empty b=)
        let mut signed_block = String::new();
        for name in h_tag.split(':') {
            let (hdr_n, hdr_v) = headers
                .iter()
                .rev()
                .find(|(n, _)| n.trim().eq_ignore_ascii_case(name))
                .unwrap();
            signed_block.push_str(&canonicalize_header_relaxed(hdr_n, hdr_v));
            signed_block.push_str("\r\n");
        }
        let dkim_stub = dkim_val.strip_suffix(b_tag).unwrap();
        signed_block.push_str(&canonicalize_header_relaxed("DKIM-Signature", dkim_stub));

        let pub_b64 = key_pair
            .public_key_dns_txt
            .split("p=")
            .nth(1)
            .unwrap()
            .trim();
        let pub_der = BASE64.decode(pub_b64).unwrap();
        let pub_key = RsaPublicKey::from_public_key_der(&pub_der).unwrap();
        let verifying_key = VerifyingKey::<Sha256>::new(pub_key);
        let sig_bytes = BASE64.decode(b_tag).unwrap();
        let signature = Signature::try_from(sig_bytes.as_slice()).unwrap();

        verifying_key
            .verify(signed_block.as_bytes(), &signature)
            .expect("DKIM signature must verify under RFC 6376 relaxed/relaxed");
    }

    #[test]
    fn compose_includes_binary_attachment_in_mime() {
        let signer = RsaDkimSigner;
        let key_pair = signer.generate_key_pair().unwrap();
        let composer = StalwartMimeComposer;
        let composed = composer
            .compose(&MimeComposeInput {
                from_name: None,
                from_email: "info@smart-space.xyz".to_string(),
                to_email: "user@example.com".to_string(),
                subject: "Attachment Test".to_string(),
                html_body: Some("<p>See attached file.</p>".to_string()),
                text_body: None,
                unsubscribe_url: None,
                message_id: "<att-1@smart-space.xyz>".to_string(),
                attachments: vec![smtpilot_domain::EmailAttachmentInput {
                    filename: "invoice.pdf".to_string(),
                    content_type: "application/pdf".to_string(),
                    content: b"%PDF-1.4 test payload".to_vec(),
                }],
                accept_replies: true,
            })
            .unwrap();

        assert!(composed.raw_rfc822.contains("Content-Disposition: attachment"));
        assert!(composed.raw_rfc822.contains("invoice.pdf"));
        assert!(composed.raw_rfc822.contains("application/pdf"));

        let signed = signer
            .sign_message(
                &composed.raw_rfc822,
                "smart-space.xyz",
                "smtpilot1",
                &key_pair.private_key_pem,
            )
            .unwrap();
        assert!(signed.contains("DKIM-Signature:"));
    }
}
