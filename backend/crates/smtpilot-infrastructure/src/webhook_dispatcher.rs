use std::time::Duration;

use async_trait::async_trait;
use sha2::{Digest, Sha256};
use smtpilot_domain::{WebhookDeliveryPayload, WebhookDispatcher, WebhookEndpoint};

/// Computes an RFC 2104 HMAC-SHA256 signature encoded as lowercase hexadecimal.
pub fn compute_hmac_sha256_hex(secret: &str, body: &[u8]) -> String {
    const BLOCK_SIZE: usize = 64;
    let key_bytes = secret.as_bytes();
    let mut key_block = [0u8; BLOCK_SIZE];
    if key_bytes.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(key_bytes);
        key_block[..hashed.len()].copy_from_slice(&hashed);
    } else {
        key_block[..key_bytes.len()].copy_from_slice(key_bytes);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(body);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let outer_hash = outer.finalize();

    outer_hash.iter().map(|b| format!("{:02x}", b)).collect()
}

pub struct HttpWebhookDispatcher {
    client: reqwest::Client,
}

impl HttpWebhookDispatcher {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }
}

impl Default for HttpWebhookDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl WebhookDispatcher for HttpWebhookDispatcher {
    async fn dispatch(
        &self,
        endpoint: &WebhookEndpoint,
        payload: &WebhookDeliveryPayload,
    ) -> Result<(), String> {
        let body = serde_json::to_vec(payload)
            .map_err(|e| format!("failed to serialize webhook payload: {e}"))?;
        let signature = compute_hmac_sha256_hex(&endpoint.secret, &body);

        let response = self
            .client
            .post(&endpoint.url)
            .header("Content-Type", "application/json")
            .header("X-SMTPilot-Event", &payload.event)
            .header("X-SMTPilot-Signature", format!("sha256={signature}"))
            .body(body)
            .send()
            .await
            .map_err(|e| format!("webhook HTTP request failed: {e}"))?;

        if response.status().is_success() {
            Ok(())
        } else {
            Err(format!(
                "webhook endpoint returned HTTP {}",
                response.status()
            ))
        }
    }
}

pub struct NoopWebhookDispatcher;

#[async_trait]
impl WebhookDispatcher for NoopWebhookDispatcher {
    async fn dispatch(
        &self,
        _endpoint: &WebhookEndpoint,
        _payload: &WebhookDeliveryPayload,
    ) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use uuid::Uuid;

    use super::*;

    #[test]
    fn hmac_sha256_matches_rfc4231_vector() {
        let sig = compute_hmac_sha256_hex("Jefe", b"what do ya want for nothing?");
        assert_eq!(
            sig,
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[tokio::test]
    async fn http_webhook_dispatcher_posts_signed_json_payload() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server_task = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut req = String::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = socket.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                req.push_str(&String::from_utf8_lossy(&buf[..n]));
                if req.contains("\r\n\r\n") && req.contains('}') {
                    break;
                }
            }
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
            req
        });

        let now = Utc::now();
        let endpoint = WebhookEndpoint {
            id: Uuid::new_v4(),
            url: format!("http://{addr}/webhooks/smtpilot"),
            events: vec!["hardBounce".to_string()],
            secret: "whsec_test_secret".to_string(),
            is_active: true,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        let payload = WebhookDeliveryPayload {
            event: "hardBounce".to_string(),
            event_id: Uuid::new_v4(),
            recipient_email: "dead-box@example.org".to_string(),
            sender_email: "mailer-daemon@mx.google.com".to_string(),
            diagnostic_code: Some("550 5.1.1".to_string()),
            occurred_at: now,
        };

        let dispatcher = HttpWebhookDispatcher {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .no_proxy()
                .build()
                .unwrap(),
        };
        let _ = dispatcher.dispatch(&endpoint, &payload).await.unwrap();

        let received = server_task.await.unwrap();
        let received_lower = received.to_lowercase();
        assert!(received_lower.contains("x-smtpilot-event: hardbounce"));
        let expected_body = serde_json::to_vec(&payload).unwrap();
        let expected_sig = compute_hmac_sha256_hex("whsec_test_secret", &expected_body);
        assert!(received_lower.contains(&format!("x-smtpilot-signature: sha256={expected_sig}")));
        assert!(received.contains("\"recipientEmail\":\"dead-box@example.org\""));
    }
}
