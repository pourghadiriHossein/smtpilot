use std::time::Duration;

use async_trait::async_trait;
use smtpilot_domain::ServerProbe;
use tokio::net::TcpStream;

pub struct SystemServerProbe {
    client: reqwest::Client,
}

impl SystemServerProbe {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }
}

impl Default for SystemServerProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ServerProbe for SystemServerProbe {
    async fn detect_public_ipv4(&self) -> Option<String> {
        let resp = self
            .client
            .get("https://api.ipify.org")
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let ip = resp.text().await.ok()?.trim().to_string();
        if ip.parse::<std::net::Ipv4Addr>().is_ok() {
            Some(ip)
        } else {
            None
        }
    }

    async fn check_port_25_outbound(&self) -> bool {
        tokio::time::timeout(
            Duration::from_secs(4),
            TcpStream::connect("gmail-smtp-in.l.google.com:25"),
        )
        .await
        .is_ok_and(|res| res.is_ok())
    }
}

pub struct StubServerProbe {
    pub ipv4: Option<String>,
    pub port_25_open: bool,
}

impl StubServerProbe {
    pub fn new(ipv4: Option<&str>, port_25_open: bool) -> Self {
        Self {
            ipv4: ipv4.map(str::to_string),
            port_25_open,
        }
    }
}

#[async_trait]
impl ServerProbe for StubServerProbe {
    async fn detect_public_ipv4(&self) -> Option<String> {
        self.ipv4.clone()
    }

    async fn check_port_25_outbound(&self) -> bool {
        self.port_25_open
    }
}
