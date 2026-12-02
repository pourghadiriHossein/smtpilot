use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::transport::smtp::extension::ClientId;
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

use smtpilot_domain::{
    AppError, DispatchPayload, DispatchResult, DnsInspector, MailTransport, SettingRepository,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportMode {
    DryRun,
    Relay,
    DirectMx,
}

impl TransportMode {
    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "relay" => Self::Relay,
            "direct_mx" | "directmx" => Self::DirectMx,
            _ => Self::DryRun,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpTlsMode {
    None,
    Opportunistic,
    StartTls,
    Tls,
}

impl SmtpTlsMode {
    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "none" | "plain" => Self::None,
            "starttls" | "required" => Self::StartTls,
            "tls" | "smtps" | "wrapper" => Self::Tls,
            _ => Self::Opportunistic,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SmtpTransportConfig {
    pub mode: TransportMode,
    pub relay_host: Option<String>,
    pub relay_port: u16,
    pub relay_tls: SmtpTlsMode,
    pub relay_user: Option<String>,
    pub relay_pass: Option<String>,
    pub timeout_secs: u64,
    pub dangerous_accept_invalid_certs: bool,
}

impl Default for SmtpTransportConfig {
    fn default() -> Self {
        Self {
            mode: TransportMode::DryRun,
            relay_host: None,
            relay_port: 587,
            relay_tls: SmtpTlsMode::Opportunistic,
            relay_user: None,
            relay_pass: None,
            timeout_secs: 20,
            dangerous_accept_invalid_certs: false,
        }
    }
}

impl SmtpTransportConfig {
    pub fn from_env() -> Self {
        let mode = std::env::var("DELIVERY_MODE")
            .ok()
            .as_deref()
            .map(TransportMode::from_str_lossy)
            .unwrap_or(TransportMode::DryRun);

        let relay_host = non_empty_env("SMTP_RELAY_HOST");
        let relay_port = std::env::var("SMTP_RELAY_PORT")
            .ok()
            .and_then(|v| v.trim().parse::<u16>().ok())
            .filter(|&p| p > 0)
            .unwrap_or(587);
        let relay_tls = std::env::var("SMTP_RELAY_TLS")
            .ok()
            .as_deref()
            .map(SmtpTlsMode::from_str_lossy)
            .unwrap_or(SmtpTlsMode::Opportunistic);
        let relay_user = non_empty_env("SMTP_RELAY_USER");
        let relay_pass = non_empty_env("SMTP_RELAY_PASS");
        let timeout_secs = std::env::var("SMTP_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|&s| s > 0)
            .unwrap_or(20);
        let dangerous_accept_invalid_certs = matches!(
            std::env::var("SMTP_RELAY_DANGEROUS_ACCEPT_INVALID_CERTS")
                .ok()
                .as_deref()
                .map(str::trim),
            Some("true" | "1" | "TRUE")
        );

        Self {
            mode,
            relay_host,
            relay_port,
            relay_tls,
            relay_user,
            relay_pass,
            timeout_secs,
            dangerous_accept_invalid_certs,
        }
    }
}

fn non_empty_env(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn non_empty_opt(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub struct DryRunOrSmtpTransport {
    env_config: SmtpTransportConfig,
    settings: Option<Arc<dyn SettingRepository>>,
    dns: Option<Arc<dyn DnsInspector>>,
}

impl DryRunOrSmtpTransport {
    pub fn from_env() -> Self {
        Self {
            env_config: SmtpTransportConfig::from_env(),
            settings: None,
            dns: None,
        }
    }

    pub fn from_env_with_deps(
        settings: Arc<dyn SettingRepository>,
        dns: Arc<dyn DnsInspector>,
    ) -> Self {
        Self {
            env_config: SmtpTransportConfig::from_env(),
            settings: Some(settings),
            dns: Some(dns),
        }
    }

    pub fn dry_run() -> Self {
        Self {
            env_config: SmtpTransportConfig::default(),
            settings: None,
            dns: None,
        }
    }

    pub fn with_config(config: SmtpTransportConfig, dns: Option<Arc<dyn DnsInspector>>) -> Self {
        Self {
            env_config: config,
            settings: None,
            dns,
        }
    }

    async fn read_setting_value(&self, key: &str) -> Option<String> {
        let repo = self.settings.as_ref()?;
        match repo.find_active_by_key(key).await {
            Ok(Some(setting)) => non_empty_opt(setting.value),
            _ => None,
        }
    }

    async fn resolve_effective_config(&self) -> SmtpTransportConfig {
        let mut cfg = self.env_config.clone();
        if self.settings.is_none() {
            return cfg;
        }

        if let Some(mode_str) = self.read_setting_value("mail.delivery_mode").await {
            cfg.mode = TransportMode::from_str_lossy(&mode_str);
        } else if let Some(dry_run_str) = self.read_setting_value("mail.dry_run_mode").await {
            if matches!(
                dry_run_str.to_ascii_lowercase().as_str(),
                "true" | "1" | "yes"
            ) && std::env::var("DELIVERY_MODE").is_err()
            {
                cfg.mode = TransportMode::DryRun;
            }
        }

        if let Some(host) = self.read_setting_value("mail.smtp_relay_host").await {
            cfg.relay_host = Some(host);
        }
        if let Some(port_str) = self.read_setting_value("mail.smtp_relay_port").await {
            if let Ok(port) = port_str.parse::<u16>() {
                if port > 0 {
                    cfg.relay_port = port;
                }
            }
        }
        if let Some(tls_str) = self.read_setting_value("mail.smtp_relay_tls").await {
            cfg.relay_tls = SmtpTlsMode::from_str_lossy(&tls_str);
        }
        if let Some(user) = self.read_setting_value("mail.smtp_relay_user").await {
            cfg.relay_user = Some(user);
        }
        if let Some(pass) = self.read_setting_value("mail.smtp_relay_pass").await {
            cfg.relay_pass = Some(pass);
        }

        cfg
    }
}

fn build_envelope(from: &str, to: &str) -> Result<Envelope, AppError> {
    let from_addr = Address::from_str(from.trim()).map_err(|e| {
        AppError::validation_single("fromEmail", format!("Invalid sender address '{}': {}", from, e))
    })?;
    let to_addr = Address::from_str(to.trim()).map_err(|e| {
        AppError::validation_single(
            "toEmail",
            format!("Invalid recipient address '{}': {}", to, e),
        )
    })?;
    Envelope::new(Some(from_addr), vec![to_addr])
        .map_err(|e| AppError::Internal(format!("Failed to build SMTP envelope: {}", e)))
}

fn build_tls_parameters(host: &str, accept_invalid_certs: bool) -> Result<TlsParameters, String> {
    let mut builder = TlsParameters::builder(host.to_string());
    if accept_invalid_certs {
        builder = builder
            .dangerous_accept_invalid_certs(true)
            .dangerous_accept_invalid_hostnames(true);
    }
    builder.build().map_err(|e| format!("TLS setup error: {}", e))
}

#[allow(clippy::too_many_arguments)]
async fn send_via_smtp(
    host: &str,
    port: u16,
    tls_mode: SmtpTlsMode,
    user: Option<&str>,
    pass: Option<&str>,
    ehlo: &str,
    timeout_secs: u64,
    accept_invalid_certs: bool,
    envelope: &Envelope,
    raw_rfc822: &[u8],
) -> DispatchResult {
    let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host)
        .port(port)
        .timeout(Some(Duration::from_secs(timeout_secs)))
        .hello_name(ClientId::Domain(ehlo.to_string()));

    let tls_result = match tls_mode {
        SmtpTlsMode::None => Ok(Tls::None),
        SmtpTlsMode::Opportunistic => {
            build_tls_parameters(host, accept_invalid_certs).map(Tls::Opportunistic)
        }
        SmtpTlsMode::StartTls => {
            build_tls_parameters(host, accept_invalid_certs).map(Tls::Required)
        }
        SmtpTlsMode::Tls => build_tls_parameters(host, accept_invalid_certs).map(Tls::Wrapper),
    };

    let tls = match tls_result {
        Ok(t) => t,
        Err(err) => {
            return DispatchResult {
                delivered: false,
                dry_run: false,
                smtp_response: format!("SMTP ERROR ({}:{}): {}", host, port, err),
            };
        }
    };
    builder = builder.tls(tls);

    if let (Some(u), Some(p)) = (
        user.map(str::trim).filter(|s| !s.is_empty()),
        pass.filter(|s| !s.is_empty()),
    ) {
        builder = builder.credentials(Credentials::new(u.to_string(), p.to_string()));
    }

    let mailer = builder.build();
    match mailer.send_raw(envelope, raw_rfc822).await {
        Ok(response) => {
            let msg = response.message().collect::<Vec<_>>().join(" ");
            let smtp_response = if msg.is_empty() {
                format!("{}", response.code())
            } else {
                format!("{} {}", response.code(), msg)
            };
            DispatchResult {
                delivered: true,
                dry_run: false,
                smtp_response,
            }
        }
        Err(err) => {
            tracing::warn!(
                host = %host,
                port = port,
                error = %err,
                "SMTP dispatch failed"
            );
            DispatchResult {
                delivered: false,
                dry_run: false,
                smtp_response: format!("SMTP ERROR ({}:{}): {}", host, port, err),
            }
        }
    }
}

pub fn parse_and_sort_mx_records(records: &[String]) -> Vec<String> {
    let mut parsed: Vec<(u16, String)> = records
        .iter()
        .filter_map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return None;
            }
            let mut parts = trimmed.split_whitespace();
            match (parts.next(), parts.next()) {
                (Some(prio_str), Some(host_str)) => {
                    if let Ok(prio) = prio_str.parse::<u16>() {
                        let host = host_str.trim_end_matches('.').to_lowercase();
                        if !host.is_empty() {
                            return Some((prio, host));
                        }
                    }
                    None
                }
                (Some(host_str), None) => {
                    let host = host_str.trim_end_matches('.').to_lowercase();
                    if host.is_empty() {
                        None
                    } else {
                        Some((10, host))
                    }
                }
                _ => None,
            }
        })
        .collect();

    parsed.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    parsed.into_iter().map(|(_, host)| host).collect()
}

#[async_trait]
impl MailTransport for DryRunOrSmtpTransport {
    async fn send(&self, payload: DispatchPayload) -> Result<DispatchResult, AppError> {
        let cfg = self.resolve_effective_config().await;

        tracing::info!(
            mode = ?cfg.mode,
            from = %payload.from_email,
            to = %payload.to_email,
            source_ip = %payload.source_ip,
            ehlo = %payload.ehlo_hostname,
            bytes = payload.signed_rfc822.len(),
            "SMTPilot mail dispatch"
        );

        match cfg.mode {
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
            TransportMode::Relay => {
                let Some(relay_host) = cfg.relay_host.as_deref() else {
                    return Ok(DispatchResult {
                        delivered: false,
                        dry_run: false,
                        smtp_response: "SMTP ERROR: SMTP_RELAY_HOST (or mail.smtp_relay_host setting) is not configured for relay mode.".to_string(),
                    });
                };

                let envelope = build_envelope(&payload.from_email, &payload.to_email)?;
                let result = send_via_smtp(
                    relay_host,
                    cfg.relay_port,
                    cfg.relay_tls,
                    cfg.relay_user.as_deref(),
                    cfg.relay_pass.as_deref(),
                    &payload.ehlo_hostname,
                    cfg.timeout_secs,
                    cfg.dangerous_accept_invalid_certs,
                    &envelope,
                    payload.signed_rfc822.as_bytes(),
                )
                .await;
                Ok(result)
            }
            TransportMode::DirectMx => {
                let envelope = build_envelope(&payload.from_email, &payload.to_email)?;
                let recipient_domain = payload
                    .to_email
                    .rsplit_once('@')
                    .map(|(_, d)| d.trim().to_lowercase())
                    .filter(|d| !d.is_empty())
                    .ok_or_else(|| {
                        AppError::validation_single(
                            "toEmail",
                            "Recipient email is missing domain part.",
                        )
                    })?;

                let mx_hosts = match &self.dns {
                    Some(dns) => {
                        let raw_mx = dns.query_records(&recipient_domain, "MX").await;
                        let sorted = parse_and_sort_mx_records(&raw_mx);
                        if sorted.is_empty() {
                            vec![recipient_domain]
                        } else {
                            sorted
                        }
                    }
                    None => vec![recipient_domain],
                };

                let mut last_result = DispatchResult {
                    delivered: false,
                    dry_run: false,
                    smtp_response: "SMTP ERROR: No MX hosts available.".to_string(),
                };

                for host in mx_hosts {
                    let res = send_via_smtp(
                        &host,
                        25,
                        SmtpTlsMode::Opportunistic,
                        None,
                        None,
                        &payload.ehlo_hostname,
                        cfg.timeout_secs,
                        cfg.dangerous_accept_invalid_certs,
                        &envelope,
                        payload.signed_rfc822.as_bytes(),
                    )
                    .await;
                    if res.delivered {
                        return Ok(res);
                    }
                    last_result = res;
                }

                Ok(last_result)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    fn sample_payload(to_email: &str) -> DispatchPayload {
        DispatchPayload {
            source_ip: "127.0.0.1".to_string(),
            ehlo_hostname: "mail.example.com".to_string(),
            from_email: "sender@example.com".to_string(),
            to_email: to_email.to_string(),
            signed_rfc822: "From: sender@example.com\r\nTo: user@example.org\r\nSubject: Test\r\nDKIM-Signature: v=1; a=rsa-sha256;\r\n\r\nHello SMTPilot!\r\n".to_string(),
        }
    }

    async fn spawn_mock_smtp_server(final_data_response: &'static str) -> (u16, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let handle = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let (reader, mut writer) = socket.into_split();
            let mut lines = BufReader::new(reader).lines();

            writer
                .write_all(b"220 mock-stalwart.local ESMTP Ready\r\n")
                .await
                .unwrap();

            let mut captured_data = String::new();
            let mut in_data = false;

            while let Ok(Some(line)) = lines.next_line().await {
                if in_data {
                    if line == "." {
                        in_data = false;
                        writer
                            .write_all(format!("{}\r\n", final_data_response).as_bytes())
                            .await
                            .unwrap();
                    } else {
                        captured_data.push_str(&line);
                        captured_data.push_str("\r\n");
                    }
                    continue;
                }

                let upper = line.to_ascii_uppercase();
                if upper.starts_with("EHLO") || upper.starts_with("HELO") {
                    writer
                        .write_all(b"250-mock-stalwart.local\r\n250 SIZE 10485760\r\n")
                        .await
                        .unwrap();
                } else if upper.starts_with("MAIL FROM:") || upper.starts_with("RCPT TO:") {
                    writer.write_all(b"250 2.1.0 OK\r\n").await.unwrap();
                } else if upper == "DATA" {
                    in_data = true;
                    writer
                        .write_all(b"354 End data with <CR><LF>.<CR><LF>\r\n")
                        .await
                        .unwrap();
                } else if upper == "QUIT" {
                    writer.write_all(b"221 2.0.0 Bye\r\n").await.unwrap();
                    break;
                } else {
                    writer.write_all(b"250 OK\r\n").await.unwrap();
                }
            }

            captured_data
        });

        (port, handle)
    }

    #[tokio::test]
    async fn dry_run_returns_ok_without_network() {
        let transport = DryRunOrSmtpTransport::dry_run();
        let res = transport
            .send(sample_payload("user@example.org"))
            .await
            .unwrap();
        assert!(res.delivered);
        assert!(res.dry_run);
        assert!(res.smtp_response.contains("[DRY-RUN]"));
    }

    #[tokio::test]
    async fn relay_sends_signed_rfc822_over_real_smtp_socket() {
        let (port, server_handle) = spawn_mock_smtp_server("250 2.0.0 Queued as abc-123").await;
        let payload = sample_payload("user@example.org");

        let transport = DryRunOrSmtpTransport::with_config(
            SmtpTransportConfig {
                mode: TransportMode::Relay,
                relay_host: Some("127.0.0.1".to_string()),
                relay_port: port,
                relay_tls: SmtpTlsMode::None,
                relay_user: None,
                relay_pass: None,
                timeout_secs: 5,
                dangerous_accept_invalid_certs: false,
            },
            None,
        );

        let res = transport.send(payload.clone()).await.unwrap();
        assert!(res.delivered, "expected delivered=true, got {:?}", res);
        assert!(!res.dry_run);
        assert!(res.smtp_response.contains("250"));
        assert!(res.smtp_response.contains("abc-123"));

        let received = server_handle.await.unwrap();
        assert!(received.contains("DKIM-Signature: v=1; a=rsa-sha256;"));
        assert!(received.contains("Hello SMTPilot!"));
    }

    #[tokio::test]
    async fn relay_records_failed_delivery_on_smtp_5xx() {
        let (port, server_handle) = spawn_mock_smtp_server("550 5.1.1 User unknown").await;
        let transport = DryRunOrSmtpTransport::with_config(
            SmtpTransportConfig {
                mode: TransportMode::Relay,
                relay_host: Some("127.0.0.1".to_string()),
                relay_port: port,
                relay_tls: SmtpTlsMode::None,
                relay_user: None,
                relay_pass: None,
                timeout_secs: 5,
                dangerous_accept_invalid_certs: false,
            },
            None,
        );

        let res = transport
            .send(sample_payload("missing@example.org"))
            .await
            .unwrap();
        assert!(!res.delivered);
        assert!(!res.dry_run);
        assert!(res.smtp_response.contains("550"));
        let _ = server_handle.await;
    }

    #[tokio::test]
    async fn relay_without_host_returns_failed_result() {
        let transport = DryRunOrSmtpTransport::with_config(
            SmtpTransportConfig {
                mode: TransportMode::Relay,
                relay_host: None,
                ..Default::default()
            },
            None,
        );

        let res = transport
            .send(sample_payload("user@example.org"))
            .await
            .unwrap();
        assert!(!res.delivered);
        assert!(!res.dry_run);
        assert!(res.smtp_response.contains("SMTP_RELAY_HOST"));
    }

    #[test]
    fn parse_and_sort_mx_records_orders_by_priority() {
        let raw = vec![
            "30 mx3.example.com.".to_string(),
            "10 mx1.example.com.".to_string(),
            "20 MX2.EXAMPLE.COM".to_string(),
            "  ".to_string(),
        ];
        let sorted = parse_and_sort_mx_records(&raw);
        assert_eq!(
            sorted,
            vec!["mx1.example.com", "mx2.example.com", "mx3.example.com"]
        );
    }
}
