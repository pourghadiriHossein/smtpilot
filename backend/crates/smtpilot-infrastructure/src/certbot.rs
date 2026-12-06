use async_trait::async_trait;
use tokio::process::Command;

use smtpilot_domain::{
    AppError, CertbotInstallResult, CertbotIssueInput, CertbotIssueResult, CertbotManager,
    CertbotStatus,
};

pub struct SystemCertbotManager;

#[async_trait]
impl CertbotManager for SystemCertbotManager {
    async fn check_status(&self) -> CertbotStatus {
        match Command::new("certbot").arg("--version").output().await {
            Ok(out) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let version = if !stdout.is_empty() { stdout } else { stderr };
                CertbotStatus {
                    installed: true,
                    version: if version.is_empty() { None } else { Some(version) },
                }
            }
            _ => CertbotStatus {
                installed: false,
                version: None,
            },
        }
    }

    async fn install_certbot(&self) -> Result<CertbotInstallResult, AppError> {
        let current = self.check_status().await;
        if current.installed {
            return Ok(CertbotInstallResult {
                installed: true,
                version: current.version,
                output: "Certbot is already installed.".to_string(),
            });
        }

        let update_out = Command::new("apt-get")
            .args(["update", "-y"])
            .env("DEBIAN_FRONTEND", "noninteractive")
            .output()
            .await
            .map_err(|e| AppError::Internal(format!("Failed to execute apt-get update: {}", e)))?;

        if !update_out.status.success() {
            let err = String::from_utf8_lossy(&update_out.stderr).trim().to_string();
            return Err(AppError::Internal(format!(
                "apt-get update failed: {}",
                err
            )));
        }

        let install_out = Command::new("apt-get")
            .args(["install", "-y", "certbot"])
            .env("DEBIAN_FRONTEND", "noninteractive")
            .output()
            .await
            .map_err(|e| AppError::Internal(format!("Failed to install certbot: {}", e)))?;

        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&install_out.stdout),
            String::from_utf8_lossy(&install_out.stderr)
        )
        .trim()
        .to_string();

        if !install_out.status.success() {
            return Err(AppError::Internal(format!(
                "Certbot installation failed: {}",
                combined
            )));
        }

        let status = self.check_status().await;
        Ok(CertbotInstallResult {
            installed: status.installed,
            version: status.version,
            output: combined,
        })
    }

    async fn issue_certificate(
        &self,
        input: &CertbotIssueInput,
    ) -> Result<CertbotIssueResult, AppError> {
        let status = self.check_status().await;
        if !status.installed {
            return Err(AppError::validation_single(
                "certbot",
                "Certbot is not installed on this server. Please install Certbot first.",
            ));
        }

        let mut cmd = Command::new("certbot");
        cmd.arg("certonly")
            .arg("--non-interactive")
            .arg("--agree-tos")
            .args(["--email", &input.email]);

        if input.challenge_method.eq_ignore_ascii_case("webroot") {
            let webroot = input
                .webroot
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::validation_single(
                        "webroot",
                        "Webroot path is required when using webroot challenge.",
                    )
                })?;
            cmd.arg("--webroot").args(["-w", webroot]);
        } else {
            cmd.arg("--standalone");
        }

        cmd.args(["-d", &input.domain]);

        let out = cmd
            .output()
            .await
            .map_err(|e| AppError::Internal(format!("Failed to execute certbot: {}", e)))?;

        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .trim()
        .to_string();

        if !out.status.success() {
            return Err(AppError::Internal(format!(
                "Certbot certificate issuance failed: {}",
                combined
            )));
        }

        let fullchain_path = format!("/etc/letsencrypt/live/{}/fullchain.pem", input.domain);
        let expires_at = read_cert_expiry(&fullchain_path)
            .await
            .or_else(|| Some(chrono::Utc::now() + chrono::Duration::days(90)));

        Ok(CertbotIssueResult {
            domain: input.domain.clone(),
            privkey_path: format!("/etc/letsencrypt/live/{}/privkey.pem", input.domain),
            fullchain_path,
            expires_at,
            output: combined,
        })
    }
}

async fn read_cert_expiry(fullchain_path: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    let out = Command::new("openssl")
        .args(["x509", "-enddate", "-noout", "-in", fullchain_path])
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let raw = stdout.trim().strip_prefix("notAfter=")?.trim();
    chrono::DateTime::parse_from_str(raw, "%b %e %H:%M:%S %Y %Z")
        .or_else(|_| chrono::DateTime::parse_from_str(raw, "%b %d %H:%M:%S %Y %Z"))
        .ok()
        .map(|dt| dt.with_timezone(&chrono::Utc))
}
