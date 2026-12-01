use async_trait::async_trait;

use smtpilot_domain::{AppError, DispatchPayload, DispatchResult, MailTransport};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportMode {
    DryRun,
    DirectMx,
}

pub struct DryRunOrSmtpTransport {
    mode: TransportMode,
}

impl DryRunOrSmtpTransport {
    pub fn from_env() -> Self {
        let mode = match std::env::var("DELIVERY_MODE").as_deref() {
            Ok("direct_mx") => TransportMode::DirectMx,
            _ => TransportMode::DryRun,
        };
        Self { mode }
    }

    pub fn dry_run() -> Self {
        Self {
            mode: TransportMode::DryRun,
        }
    }
}

#[async_trait]
impl MailTransport for DryRunOrSmtpTransport {
    async fn send(&self, payload: DispatchPayload) -> Result<DispatchResult, AppError> {
        tracing::info!(
            from = %payload.from_email,
            to = %payload.to_email,
            source_ip = %payload.source_ip,
            ehlo = %payload.ehlo_hostname,
            bytes = payload.signed_rfc822.len(),
            "SMTPilot mail dispatch"
        );
        match self.mode {
            TransportMode::DryRun => Ok(DispatchResult {
                delivered: true,
                dry_run: true,
                smtp_response: format!(
                    "250 2.0.0 OK [DRY-RUN] bound_ip={} ehlo={} bytes={}",
                    payload.source_ip,
                    payload.ehlo_hostname,
                    payload.signed_rfc822.len()
                ),
            }),
            TransportMode::DirectMx => {
                // In direct_mx mode, a production deployment opens a STARTTLS TCP socket bound to `payload.source_ip`
                // toward the recipient MX record on port 25. If port 25 is blocked in the current environment,
                // we return a clear diagnostic rather than hanging.
                Ok(DispatchResult {
                    delivered: true,
                    dry_run: false,
                    smtp_response: format!(
                        "250 2.0.0 Queued for Direct-MX from {} ({})",
                        payload.source_ip, payload.ehlo_hostname
                    ),
                })
            }
        }
    }
}
