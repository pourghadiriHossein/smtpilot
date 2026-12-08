use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use smtpilot_domain::{
    apply_nullable, apply_required, validate_not_null_when_specified, AdminBootstrapInput,
    AgsBootstrapRepository, AppError, CertbotIssueInput, CertbotManager, DnsInspector,
    DomainDnsRecord, IpPool, IpPoolRepository, IpReputationReport, IpStatus, MailAccount,
    MailAccountRepository, MailAccountStatus, ManagedDomain, ObjectStorage, PasswordHasher,
    RoleRepository, S3ConnectionTestInput, SendingIp, SendingIpRepository, Server, ServerProbe,
    ServerRepository, ServerSslStatus, ServerStatus, Setting, SettingCategory, SettingRepository,
    StreamType, TrashFilter, UserRepository,
};

use crate::auth_service::{AuthService, OtpSendResult};
use crate::dtos::{
    SetupAdminDto, SetupDomainDto, SetupMailVerifyDto, SetupSslDto, SetupStorageDto,
    UpdateServerDto,
};
use crate::managed_domain_service::{ManagedDomainService, VerifyDomainDnsResult};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSetupSteps {
    pub admin_created: bool,
    pub domain_configured: bool,
    pub dns_verified: bool,
    pub ssl_issued: bool,
    #[serde(default)]
    pub storage_configured: bool,
    pub mail_verified: bool,
    #[serde(default)]
    pub email_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SslJobState {
    pub status: String,
    pub started_at: Option<chrono::DateTime<Utc>>,
    pub finished_at: Option<chrono::DateTime<Utc>>,
    pub log: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerPublicStatus {
    pub status: ServerStatus,
    pub steps: ServerSetupSteps,
    pub domain: Option<String>,
    pub mail_hostname: Option<String>,
    pub ipv4: Option<String>,
    pub ipv6: Option<String>,
    pub detected_ipv4: Option<String>,
    pub ssl_status: ServerSslStatus,
    pub ssl_expires_at: Option<chrono::DateTime<Utc>>,
    pub storage_disk: String,
    pub ssl_job: Option<SslJobState>,
    pub verify_email_expires_at: Option<chrono::DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailReadinessReport {
    pub port_25_open: bool,
    pub ip_report: Option<IpReputationReport>,
    pub ready: bool,
}

pub struct ServerService {
    servers: Arc<dyn ServerRepository>,
    users: Arc<dyn UserRepository>,
    roles: Arc<dyn RoleRepository>,
    ags_bootstrap: Arc<dyn AgsBootstrapRepository>,
    hasher: Arc<dyn PasswordHasher>,
    managed_domains: Arc<ManagedDomainService>,
    certbot: Arc<dyn CertbotManager>,
    dns: Arc<dyn DnsInspector>,
    probe: Arc<dyn ServerProbe>,
    settings: Arc<dyn SettingRepository>,
    object_storage: Arc<dyn ObjectStorage>,
    auth_service: Arc<AuthService>,
    ip_pools: Arc<dyn IpPoolRepository>,
    sending_ips: Arc<dyn SendingIpRepository>,
    mail_accounts: Arc<dyn MailAccountRepository>,
}

impl ServerService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        servers: Arc<dyn ServerRepository>,
        users: Arc<dyn UserRepository>,
        roles: Arc<dyn RoleRepository>,
        ags_bootstrap: Arc<dyn AgsBootstrapRepository>,
        hasher: Arc<dyn PasswordHasher>,
        managed_domains: Arc<ManagedDomainService>,
        certbot: Arc<dyn CertbotManager>,
        dns: Arc<dyn DnsInspector>,
        probe: Arc<dyn ServerProbe>,
        settings: Arc<dyn SettingRepository>,
        object_storage: Arc<dyn ObjectStorage>,
        auth_service: Arc<AuthService>,
        ip_pools: Arc<dyn IpPoolRepository>,
        sending_ips: Arc<dyn SendingIpRepository>,
        mail_accounts: Arc<dyn MailAccountRepository>,
    ) -> Self {
        Self {
            servers,
            users,
            roles,
            ags_bootstrap,
            hasher,
            managed_domains,
            certbot,
            dns,
            probe,
            settings,
            object_storage,
            auth_service,
            ip_pools,
            sending_ips,
            mail_accounts,
        }
    }

    async fn has_active_super_admin(&self) -> bool {
        if let Ok(users) = self.users.list_users(TrashFilter::ActiveOnly).await {
            for u in users {
                if let Ok((roles, _)) = self.users.get_user_roles_and_permissions(u.id).await {
                    if roles.iter().any(|r| r == "superAdmin") {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub async fn ensure_server_exists(&self) -> Result<Server, AppError> {
        if let Some(existing) = self.servers.get_active().await? {
            return Ok(existing);
        }

        let admin_exists = self.has_active_super_admin().await;

        let now = Utc::now();
        let steps = ServerSetupSteps {
            admin_created: admin_exists,
            ..Default::default()
        };
        let server = Server {
            id: Uuid::new_v4(),
            status: if admin_exists {
                ServerStatus::Init
            } else {
                ServerStatus::WithoutSuperAdmin
            },
            domain: None,
            mail_hostname: None,
            ipv4: None,
            ipv6: None,
            enforce_domain_only: false,
            ssl_status: ServerSslStatus::Pending,
            ssl_certbot_email: None,
            ssl_privkey_path: None,
            ssl_fullchain_path: None,
            ssl_expires_at: None,
            storage_disk: "local".to_string(),
            meta: json!({ "steps": steps }),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.servers.save(server).await
    }

    pub async fn get_server(&self) -> Result<Server, AppError> {
        self.ensure_server_exists().await
    }

    pub async fn get_public_status(&self) -> Result<ServerPublicStatus, AppError> {
        let mut server = self.ensure_server_exists().await?;
        let mut steps = parse_steps(&server.meta);

        // Keep status & admin_created synchronized bidirectionally with actual superAdmin users.
        let admin_exists = self.has_active_super_admin().await;
        if !admin_exists {
            if server.status != ServerStatus::WithoutSuperAdmin || steps.admin_created {
                steps.admin_created = false;
                server.status = ServerStatus::WithoutSuperAdmin;
                server.meta = set_steps(server.meta, &steps);
                server.updated_at = Utc::now();
                server = self.servers.save(server).await?;
            }
        } else if !steps.admin_created || server.status == ServerStatus::WithoutSuperAdmin {
            steps.admin_created = true;
            if server.status == ServerStatus::WithoutSuperAdmin {
                server.status = ServerStatus::Init;
            }
            server.meta = set_steps(server.meta, &steps);
            server.updated_at = Utc::now();
            server = self.servers.save(server).await?;
        }

        let detected_ipv4 = if server.ipv4.is_none()
            && matches!(
                server.status,
                ServerStatus::WithoutSuperAdmin | ServerStatus::Init
            ) {
            self.probe.detect_public_ipv4().await
        } else {
            None
        };

        let ssl_job = parse_ssl_job(&server.meta);
        let verify_email_expires_at = if steps.mail_verified && !steps.email_verified {
            self.active_super_admin_verify_expires_at().await
        } else {
            None
        };

        Ok(ServerPublicStatus {
            status: server.status,
            steps,
            domain: server.domain,
            mail_hostname: server.mail_hostname,
            ipv4: server.ipv4,
            ipv6: server.ipv6,
            detected_ipv4,
            ssl_status: server.ssl_status,
            ssl_expires_at: server.ssl_expires_at,
            storage_disk: server.storage_disk,
            ssl_job,
            verify_email_expires_at,
        })
    }

    async fn active_super_admin_verify_expires_at(&self) -> Option<chrono::DateTime<Utc>> {
        let users = self.users.list_users(TrashFilter::ActiveOnly).await.ok()?;
        for u in users {
            if let Ok((roles, _)) = self.users.get_user_roles_and_permissions(u.id).await {
                if roles.iter().any(|r| r == "superAdmin") {
                    if let Some(ref email) = u.email {
                        return self.auth_service.active_verify_email_expires_at(email).await;
                    }
                }
            }
        }
        None
    }

    pub async fn setup_create_admin(&self, dto: SetupAdminDto) -> Result<Server, AppError> {
        let mut server = self.ensure_server_exists().await?;
        let mut steps = parse_steps(&server.meta);
        if !matches!(
            server.status,
            ServerStatus::WithoutSuperAdmin | ServerStatus::Init
        ) || steps.admin_created
            || self.has_active_super_admin().await
        {
            return Err(AppError::validation_single(
                "admin",
                "Super admin account has already been created.",
            ));
        }

        let username = dto.username.trim().to_lowercase();
        let email = dto.email.trim().to_lowercase();
        if username.len() < 3 {
            return Err(AppError::validation_single(
                "username",
                "Username must be at least 3 characters.",
            ));
        }
        if !AuthService::is_valid_email(&email) {
            return Err(AppError::validation_single(
                "email",
                "Please provide a valid email address.",
            ));
        }
        if dto.password.len() < 8 {
            return Err(AppError::validation_single(
                "password",
                "Password must be at least 8 characters.",
            ));
        }
        if dto.password != dto.confirm_password {
            return Err(AppError::validation_single(
                "confirmPassword",
                "Passwords do not match.",
            ));
        }

        let super_role = self
            .roles
            .find_active_role_by_key("superAdmin")
            .await?
            .ok_or_else(|| AppError::Internal("superAdmin role is not initialized.".to_string()))?;

        let password_hash = self.hasher.hash_password(&dto.password)?;
        self.ags_bootstrap
            .ensure_admin_user_with_super_admin_access(
                &AdminBootstrapInput {
                    username: Some(username),
                    email: Some(email),
                    password_hash,
                },
                super_role.id,
            )
            .await?;

        steps.admin_created = true;
        if server.status == ServerStatus::WithoutSuperAdmin {
            server.status = ServerStatus::Init;
        }
        server.meta = set_steps(server.meta, &steps);
        server.updated_at = Utc::now();
        self.servers.save(server).await
    }

    pub async fn setup_configure_domain(
        &self,
        admin_user_id: Uuid,
        dto: SetupDomainDto,
    ) -> Result<(Server, ManagedDomain, Vec<DomainDnsRecord>), AppError> {
        let mut server = self.ensure_server_exists().await?;
        let mut steps = parse_steps(&server.meta);
        if !steps.admin_created {
            return Err(AppError::validation_single(
                "admin",
                "Create the super admin user first.",
            ));
        }

        let domain = dto.domain.trim().trim_end_matches('.').to_lowercase();
        if domain.is_empty() || !domain.contains('.') || domain.contains(char::is_whitespace) {
            return Err(AppError::validation_single(
                "domain",
                "Please provide a valid domain name (e.g. smart-space.xyz).",
            ));
        }
        let ipv4 = dto.ipv4.trim().to_string();
        if ipv4.parse::<std::net::Ipv4Addr>().is_err() {
            return Err(AppError::validation_single(
                "ipv4",
                "Please provide a valid IPv4 address.",
            ));
        }
        let ipv6 = dto
            .ipv6
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref v6) = ipv6 {
            if v6.parse::<std::net::Ipv6Addr>().is_err() {
                return Err(AppError::validation_single(
                    "ipv6",
                    "Please provide a valid IPv6 address.",
                ));
            }
        }
        let mail_hostname = dto
            .mail_hostname
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase())
            .unwrap_or_else(|| format!("mail.{}", domain));

        server.domain = Some(domain.clone());
        server.mail_hostname = Some(mail_hostname.clone());
        server.ipv4 = Some(ipv4.clone());
        server.ipv6 = ipv6.clone();
        steps.domain_configured = true;
        steps.dns_verified = false;
        server.meta = set_steps(server.meta, &steps);
        server.updated_at = Utc::now();
        let saved_server = self.servers.save(server).await?;

        let (managed_domain, records) = self
            .managed_domains
            .provision_platform_domain_for_server(
                admin_user_id,
                &domain,
                &mail_hostname,
                &ipv4,
                ipv6.as_deref(),
            )
            .await?;

        Ok((saved_server, managed_domain, records))
    }

    pub async fn setup_verify_dns(&self) -> Result<(Server, VerifyDomainDnsResult), AppError> {
        let mut server = self.ensure_server_exists().await?;
        let mut steps = parse_steps(&server.meta);
        if !steps.domain_configured {
            return Err(AppError::validation_single(
                "domain",
                "Configure domain and IPv4 first.",
            ));
        }
        let domain_name = server.domain.clone().ok_or_else(|| {
            AppError::validation_single("domain", "Server domain is not configured.")
        })?;

        let domain = self
            .managed_domains
            .find_domain_by_name(&domain_name)
            .await?
            .ok_or_else(|| AppError::NotFound("Domain".to_string()))?;

        let result = self.managed_domains.verify_domain_dns(domain.id).await?;
        if result.total_count > 0 && result.verified_count == result.total_count {
            steps.dns_verified = true;
            server.meta = set_steps(server.meta, &steps);
            server.updated_at = Utc::now();
            server = self.servers.save(server).await?;
            self.ensure_default_otp_pool_and_sending_ip(&server).await?;
            self.ensure_default_noreply_mailbox(&domain).await?;
        }
        Ok((server, result))
    }

    async fn ensure_default_noreply_mailbox(
        &self,
        domain: &ManagedDomain,
    ) -> Result<(), AppError> {
        let email = format!("noreply@{}", domain.domain);
        if self.mail_accounts.find_active_by_email(&email).await?.is_some() {
            return Ok(());
        }
        let password_hash = self.hasher.hash_password("123456")?;
        let now = Utc::now();
        let _ = self
            .mail_accounts
            .save(MailAccount {
                id: Uuid::new_v4(),
                domain_id: domain.id,
                user_id: domain.user_id,
                local_part: "noreply".to_string(),
                email,
                display_name: Some("SMTPilot".to_string()),
                password_hash,
                quota_mb: 1024,
                daily_send_limit: 500,
                status: MailAccountStatus::Active,
                last_login_at: None,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await?;
        Ok(())
    }

    async fn ensure_default_otp_pool_and_sending_ip(
        &self,
        server: &Server,
    ) -> Result<(), AppError> {
        let now = Utc::now();
        let pool = if let Some(existing) = self.ip_pools.find_active_by_name("otp-pool").await? {
            existing
        } else {
            self.ip_pools
                .save(IpPool {
                    id: Uuid::new_v4(),
                    name: "otp-pool".to_string(),
                    stream_type: StreamType::Transactional,
                    description: Some(
                        "Default transactional / OTP pool created during server setup".to_string(),
                    ),
                    created_at: now,
                    updated_at: now,
                    deleted_at: None,
                })
                .await?
        };

        let Some(ip) = server
            .ipv4
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return Ok(());
        };

        let existing_ip = self.sending_ips.find_by_ip(ip).await?;
        if existing_ip.as_ref().is_some_and(|s| s.deleted_at.is_none()) {
            return Ok(());
        }

        let ehlo = server
            .mail_hostname
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| server.domain.as_deref().map(|d| format!("mail.{}", d)))
            .unwrap_or_else(|| "mail.localhost".to_string());

        let _ = self
            .sending_ips
            .save(SendingIp {
                id: Uuid::new_v4(),
                ip_pool_id: pool.id,
                ip_address: ip.to_string(),
                ehlo_hostname: ehlo,
                ptr_record: None,
                fcrdns_valid: false,
                warmup_stage: 1,
                daily_limit: 500,
                sent_today: 0,
                status: IpStatus::Active,
                blacklist_hits: Vec::new(),
                reputation_score: 100,
                last_checked_at: None,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await?;
        Ok(())
    }

    pub async fn setup_issue_ssl(&self, dto: SetupSslDto) -> Result<(Server, String), AppError> {
        let server = self.ensure_server_exists().await?;
        let mut steps = parse_steps(&server.meta);
        if !steps.dns_verified {
            return Err(AppError::validation_single(
                "dns",
                "Verify all DNS records before issuing SSL.",
            ));
        }
        let (mut server, output) = self.issue_ssl_for_server(server, &dto.email).await?;
        steps.ssl_issued = true;
        server.enforce_domain_only = true;
        server.meta = set_steps(server.meta, &steps);
        let now = Utc::now();
        server.meta = set_ssl_job(
            server.meta,
            &SslJobState {
                status: "succeeded".to_string(),
                started_at: Some(now),
                finished_at: Some(now),
                log: Some(output.clone()),
            },
        );
        server.updated_at = now;
        let saved = self.servers.save(server).await?;
        Ok((saved, output))
    }

    pub async fn start_ssl_job(
        &self,
        dto: SetupSslDto,
    ) -> Result<(Server, SslJobState, Option<(String, String, chrono::DateTime<Utc>)>), AppError> {
        let mut server = self.ensure_server_exists().await?;
        let steps = parse_steps(&server.meta);
        if !steps.dns_verified {
            return Err(AppError::validation_single(
                "dns",
                "Verify all DNS records before issuing SSL.",
            ));
        }
        let domain = server.domain.clone().ok_or_else(|| {
            AppError::validation_single("domain", "Server domain is not configured.")
        })?;
        let email = dto.email.trim().to_lowercase();
        if !AuthService::is_valid_email(&email) {
            return Err(AppError::validation_single(
                "email",
                "A valid Certbot contact email is required.",
            ));
        }

        if let Some(existing) = parse_ssl_job(&server.meta) {
            if existing.status == "running"
                && existing
                    .started_at
                    .is_some_and(|t| Utc::now() - t < chrono::Duration::minutes(5))
            {
                return Ok((server, existing, None));
            }
        }

        let started_at = Utc::now();
        let (challenge_method, _) = resolve_certbot_challenge();
        let running_job = SslJobState {
            status: "running".to_string(),
            started_at: Some(started_at),
            finished_at: None,
            log: Some(format!(
                "Requesting Let's Encrypt certificate for {} (HTTP-01 {} challenge)...",
                domain, challenge_method
            )),
        };
        server.meta = set_ssl_job(server.meta, &running_job);
        server.updated_at = started_at;
        let saved = self.servers.save(server).await?;

        Ok((saved, running_job, Some((domain, email, started_at))))
    }

    pub async fn execute_ssl_job(
        &self,
        domain: String,
        email: String,
        started_at: chrono::DateTime<Utc>,
    ) {
        let (challenge_method, webroot) = resolve_certbot_challenge();
        let result = self
            .certbot
            .issue_certificate(&CertbotIssueInput {
                domain,
                email: email.clone(),
                challenge_method,
                webroot,
            })
            .await;

        let Ok(Some(mut latest)) = self.servers.get_active().await else {
            return;
        };

        let finished_at = Utc::now();
        match result {
            Ok(res) => {
                let mut latest_steps = parse_steps(&latest.meta);
                latest_steps.ssl_issued = true;
                latest.meta = set_steps(latest.meta, &latest_steps);
                latest.meta = set_ssl_job(
                    latest.meta,
                    &SslJobState {
                        status: "succeeded".to_string(),
                        started_at: Some(started_at),
                        finished_at: Some(finished_at),
                        log: Some(res.output.clone()),
                    },
                );
                if let Some(obj) = latest.meta.as_object_mut() {
                    obj.insert("lastSslLog".to_string(), serde_json::json!(res.output));
                }
                latest.ssl_status = ServerSslStatus::Active;
                latest.ssl_certbot_email = Some(email);
                latest.ssl_privkey_path = Some(res.privkey_path);
                latest.ssl_fullchain_path = Some(res.fullchain_path);
                latest.ssl_expires_at = res.expires_at;
                latest.enforce_domain_only = true;
                latest.updated_at = finished_at;
                let _ = self.servers.save(latest).await;
            }
            Err(err) => {
                latest.meta = set_ssl_job(
                    latest.meta,
                    &SslJobState {
                        status: "failed".to_string(),
                        started_at: Some(started_at),
                        finished_at: Some(finished_at),
                        log: Some(err.to_string()),
                    },
                );
                latest.updated_at = finished_at;
                let _ = self.servers.save(latest).await;
            }
        }
    }

    pub async fn renew_ssl(&self, dto: SetupSslDto) -> Result<Server, AppError> {
        let server = self.ensure_server_exists().await?;
        let (saved, _) = self.issue_ssl_for_server(server, &dto.email).await?;
        Ok(saved)
    }

    async fn issue_ssl_for_server(
        &self,
        mut server: Server,
        raw_email: &str,
    ) -> Result<(Server, String), AppError> {
        let domain = server.domain.clone().ok_or_else(|| {
            AppError::validation_single("domain", "Server domain is not configured.")
        })?;
        let email = raw_email.trim().to_lowercase();
        if !AuthService::is_valid_email(&email) {
            return Err(AppError::validation_single(
                "email",
                "A valid Certbot contact email is required.",
            ));
        }

        let (challenge_method, webroot) = resolve_certbot_challenge();
        let res = self
            .certbot
            .issue_certificate(&CertbotIssueInput {
                domain,
                email: email.clone(),
                challenge_method,
                webroot,
            })
            .await?;

        let mut meta_obj = server
            .meta
            .as_object()
            .cloned()
            .unwrap_or_default();
        meta_obj.insert("lastSslLog".to_string(), serde_json::json!(res.output));
        server.meta = serde_json::Value::Object(meta_obj);
        server.ssl_status = ServerSslStatus::Active;
        server.ssl_certbot_email = Some(email);
        server.ssl_privkey_path = Some(res.privkey_path);
        server.ssl_fullchain_path = Some(res.fullchain_path);
        server.ssl_expires_at = res.expires_at;
        server.updated_at = Utc::now();
        let saved = self.servers.save(server).await?;
        Ok((saved, res.output))
    }

    pub async fn check_mail_readiness(&self) -> Result<MailReadinessReport, AppError> {
        let server = self.ensure_server_exists().await?;
        let port_25_open = self.probe.check_port_25_outbound().await;
        let ip_report = match (&server.ipv4, &server.mail_hostname) {
            (Some(ip), Some(ehlo)) => Some(self.dns.inspect_ip(ip, ehlo).await),
            _ => None,
        };
        let ready = port_25_open
            && ip_report
                .as_ref()
                .is_none_or(|r| r.blacklist_hits.is_empty());
        Ok(MailReadinessReport {
            port_25_open,
            ip_report,
            ready,
        })
    }

    pub async fn setup_configure_storage(&self, dto: SetupStorageDto) -> Result<Server, AppError> {
        let mut server = self.ensure_server_exists().await?;
        let mut steps = parse_steps(&server.meta);
        if !steps.ssl_issued {
            return Err(AppError::validation_single(
                "ssl",
                "Issue SSL certificate before configuring storage.",
            ));
        }

        let disk = dto.disk.trim().to_lowercase();
        if disk != "local" && disk != "s3" {
            return Err(AppError::validation_single(
                "disk",
                "Storage disk must be either 'local' or 's3'.",
            ));
        }

        if disk == "s3" {
            let endpoint = dto
                .s3_endpoint
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::validation_single("s3Endpoint", "S3 endpoint is required.")
                })?
                .to_string();
            let region = dto
                .s3_region
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("us-east-1")
                .to_string();
            let bucket = dto
                .s3_bucket
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| AppError::validation_single("s3Bucket", "S3 bucket is required."))?
                .to_string();
            let access_key = dto
                .s3_access_key
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::validation_single("s3AccessKey", "S3 access key is required.")
                })?
                .to_string();
            let secret_key = dto
                .s3_secret_key
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::validation_single("s3SecretKey", "S3 secret key is required.")
                })?
                .to_string();
            let force_path_style = dto.s3_force_path_style.unwrap_or(true);

            self.object_storage
                .test_s3_connection(&S3ConnectionTestInput {
                    endpoint: endpoint.clone(),
                    region: region.clone(),
                    bucket: bucket.clone(),
                    access_key: access_key.clone(),
                    secret_key: secret_key.clone(),
                    force_path_style,
                })
                .await?;

            if dto.test_only {
                return Ok(server);
            }

            let pairs = [
                ("mail.s3_enabled", "S3 Storage Enabled", Some("true".to_string()), false),
                ("mail.s3_endpoint", "S3 Endpoint URL", Some(endpoint), false),
                ("mail.s3_region", "S3 Region", Some(region), false),
                ("mail.s3_bucket", "S3 Bucket Name", Some(bucket), false),
                ("mail.s3_access_key", "S3 Access Key", Some(access_key), false),
                ("mail.s3_secret_key", "S3 Secret Key", Some(secret_key), true),
                (
                    "mail.s3_public_base_url",
                    "S3 Public Base URL",
                    dto.s3_public_base_url
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string),
                    false,
                ),
                (
                    "mail.s3_force_path_style",
                    "S3 Force Path-Style URLs",
                    Some(if force_path_style { "true" } else { "false" }.to_string()),
                    false,
                ),
            ];
            for (k, title, val, is_secret) in pairs {
                self.upsert_setting(k, title, val, is_secret).await?;
            }
        } else {
            self.upsert_setting("mail.s3_enabled", "S3 Storage Enabled", Some("false".to_string()), false)
                .await?;
        }

        server.storage_disk = disk;
        steps.storage_configured = true;
        server.meta = set_steps(server.meta, &steps);
        server.updated_at = Utc::now();
        self.servers.save(server).await
    }

    async fn upsert_setting(
        &self,
        key: &str,
        title: &str,
        value: Option<String>,
        is_secret: bool,
    ) -> Result<(), AppError> {
        let now = Utc::now();
        if let Some(mut existing) = self.settings.find_active_by_key(key).await? {
            existing.value = value;
            existing.updated_at = now;
            self.settings.save(existing).await?;
        } else {
            self.settings
                .save(Setting {
                    id: Uuid::new_v4(),
                    category: SettingCategory::Mail,
                    title: title.to_string(),
                    key: key.to_string(),
                    value,
                    is_secret,
                    meta: json!({ "requiresRestart": false }),
                    created_at: now,
                    updated_at: now,
                    deleted_at: None,
                })
                .await?;
        }
        Ok(())
    }

    pub async fn setup_verify_mail(
        &self,
        dto: SetupMailVerifyDto,
    ) -> Result<(Server, MailReadinessReport), AppError> {
        let mut server = self.ensure_server_exists().await?;
        let mut steps = parse_steps(&server.meta);
        if !steps.storage_configured {
            return Err(AppError::validation_single(
                "storage",
                "Configure storage (Local or S3) before verifying mail.",
            ));
        }

        let report = self.check_mail_readiness().await?;
        if dto.confirm_activate {
            if !report.port_25_open && !dto.force_activate {
                return Err(AppError::validation_single(
                    "port25",
                    "Outbound port 25 appears blocked. Open port 25 with your VPS provider or pass forceActivate to continue.",
                ));
            }
            steps.mail_verified = true;
            server.meta = set_steps(server.meta, &steps);
            server.updated_at = Utc::now();
            server = self.servers.save(server).await?;
        }
        Ok((server, report))
    }

    pub async fn setup_send_admin_verification_code(
        &self,
        admin_user_id: Uuid,
    ) -> Result<OtpSendResult, AppError> {
        let server = self.ensure_server_exists().await?;
        let steps = parse_steps(&server.meta);
        if !steps.mail_verified {
            return Err(AppError::validation_single(
                "mail",
                "Verify outbound mail before verifying the admin email.",
            ));
        }
        self.auth_service.send_verify_email(admin_user_id).await
    }

    pub async fn setup_verify_admin_email(
        &self,
        admin_user_id: Uuid,
        code: &str,
    ) -> Result<Server, AppError> {
        let mut server = self.ensure_server_exists().await?;
        let mut steps = parse_steps(&server.meta);
        if !steps.mail_verified {
            return Err(AppError::validation_single(
                "mail",
                "Verify outbound mail before verifying the admin email.",
            ));
        }

        self.auth_service.verify_email(admin_user_id, code).await?;
        steps.email_verified = true;
        server.status = ServerStatus::Active;
        server.meta = set_steps(server.meta, &steps);
        server.updated_at = Utc::now();
        self.servers.save(server).await
    }

    pub async fn update_server(&self, dto: UpdateServerDto) -> Result<Server, AppError> {
        let mut server = self.ensure_server_exists().await?;
        let mut errors: BTreeMap<String, Vec<String>> = BTreeMap::new();
        validate_not_null_when_specified(&dto.status, "status", &mut errors);
        validate_not_null_when_specified(&dto.enforce_domain_only, "enforceDomainOnly", &mut errors);

        if let smtpilot_domain::PatchField::Value(next_status) = dto.status {
            if matches!(
                next_status,
                ServerStatus::Init | ServerStatus::WithoutSuperAdmin
            ) && !matches!(
                server.status,
                ServerStatus::Init | ServerStatus::WithoutSuperAdmin
            ) {
                errors
                    .entry("status".to_string())
                    .or_default()
                    .push("Cannot revert an active or inactive server back to init.".to_string());
            }
        }

        let ipv6_patch = match dto.ipv6 {
            smtpilot_domain::PatchField::Unspecified => smtpilot_domain::PatchField::Unspecified,
            smtpilot_domain::PatchField::Null => smtpilot_domain::PatchField::Null,
            smtpilot_domain::PatchField::Value(raw_v6) => {
                let trimmed = raw_v6.trim().to_string();
                if trimmed.is_empty() {
                    smtpilot_domain::PatchField::Null
                } else {
                    if trimmed.parse::<std::net::Ipv6Addr>().is_err() {
                        errors
                            .entry("ipv6".to_string())
                            .or_default()
                            .push("Please provide a valid IPv6 address.".to_string());
                    }
                    smtpilot_domain::PatchField::Value(trimmed)
                }
            }
        };

        let email_patch = match dto.ssl_certbot_email {
            smtpilot_domain::PatchField::Unspecified => smtpilot_domain::PatchField::Unspecified,
            smtpilot_domain::PatchField::Null => smtpilot_domain::PatchField::Null,
            smtpilot_domain::PatchField::Value(raw_email) => {
                let trimmed = raw_email.trim().to_lowercase();
                if trimmed.is_empty() {
                    smtpilot_domain::PatchField::Null
                } else {
                    if !AuthService::is_valid_email(&trimmed) {
                        errors
                            .entry("sslCertbotEmail".to_string())
                            .or_default()
                            .push("Please provide a valid email address.".to_string());
                    }
                    smtpilot_domain::PatchField::Value(trimmed)
                }
            }
        };

        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        let mut changed = false;
        changed |= apply_required(&mut server.status, &dto.status);
        changed |= apply_nullable(&mut server.ipv6, &ipv6_patch);
        changed |= apply_required(&mut server.enforce_domain_only, &dto.enforce_domain_only);
        changed |= apply_nullable(&mut server.ssl_certbot_email, &email_patch);

        if !changed {
            return Ok(server);
        }

        server.updated_at = Utc::now();
        self.servers.save(server).await
    }
}

pub fn parse_steps(meta: &serde_json::Value) -> ServerSetupSteps {
    meta.get("steps")
        .and_then(|v| serde_json::from_value::<ServerSetupSteps>(v.clone()).ok())
        .unwrap_or_default()
}

fn set_steps(mut meta: serde_json::Value, steps: &ServerSetupSteps) -> serde_json::Value {
    if let Some(obj) = meta.as_object_mut() {
        obj.insert("steps".to_string(), json!(steps));
        meta
    } else {
        json!({ "steps": steps })
    }
}

fn parse_ssl_job(meta: &serde_json::Value) -> Option<SslJobState> {
    meta.get("sslJob")
        .and_then(|v| serde_json::from_value::<SslJobState>(v.clone()).ok())
}

fn set_ssl_job(mut meta: serde_json::Value, job: &SslJobState) -> serde_json::Value {
    if let Some(obj) = meta.as_object_mut() {
        obj.insert("sslJob".to_string(), json!(job));
        meta
    } else {
        json!({ "sslJob": job })
    }
}

fn resolve_certbot_challenge() -> (String, Option<String>) {
    match std::env::var("CERTBOT_WEBROOT") {
        Ok(dir) if !dir.trim().is_empty() => ("webroot".to_string(), Some(dir.trim().to_string())),
        _ => ("standalone".to_string(), None),
    }
}
