use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::Utc;
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use smtpilot_domain::{
    apply_nullable, apply_required, validate_not_null_when_specified, AppError,
    CertbotInstallResult, CertbotIssueInput, CertbotIssueResult, CertbotManager, CertbotStatus,
    DkimSigner, DnsInspector, DnsRecordType, DomainDnsRecord, ManagedDomain,
    ManagedDomainRepository, ManagedDomainStatus, PanelDomainDnsReport, PatchField, Setting,
    SettingCategory, SettingRepository, SslStatus, TrashFilter,
};

use crate::dtos::{
    CreateSettingDto, IssueSslDto, PanelDomainActionDto, SeoMetadata, UpdateSettingDto,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchToDomainResult {
    pub report: PanelDomainDnsReport,
    pub domain: ManagedDomain,
    pub dns_records: Vec<DomainDnsRecord>,
}

pub struct SettingService {
    repo: Arc<dyn SettingRepository>,
    dns: Arc<dyn DnsInspector>,
    managed_domains: Arc<dyn ManagedDomainRepository>,
    dkim: Arc<dyn DkimSigner>,
    certbot: Arc<dyn CertbotManager>,
}

impl SettingService {
    pub fn new(
        repo: Arc<dyn SettingRepository>,
        dns: Arc<dyn DnsInspector>,
        managed_domains: Arc<dyn ManagedDomainRepository>,
        dkim: Arc<dyn DkimSigner>,
        certbot: Arc<dyn CertbotManager>,
    ) -> Self {
        Self {
            repo,
            dns,
            managed_domains,
            dkim,
            certbot,
        }
    }

    pub async fn list(
        &self,
        category: Option<SettingCategory>,
        trash: TrashFilter,
    ) -> Result<Vec<Setting>, AppError> {
        self.repo.list(category, trash).await
    }

    pub async fn get(&self, id: Uuid) -> Result<Setting, AppError> {
        self.repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Setting".to_string()))
    }

    pub async fn create(&self, dto: CreateSettingDto) -> Result<Setting, AppError> {
        let key = dto.key.trim().to_string();
        let title = dto.title.trim().to_string();
        if key.is_empty() {
            return Err(AppError::validation_single("key", "Setting key is required."));
        }
        if title.is_empty() {
            return Err(AppError::validation_single("title", "Setting title is required."));
        }
        if self.repo.find_active_by_key(&key).await?.is_some() {
            return Err(AppError::validation_single(
                "key",
                "A setting with this key already exists.",
            ));
        }

        let now = Utc::now();
        let setting = Setting {
            id: Uuid::new_v4(),
            category: dto.category,
            title,
            key,
            value: dto.value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            meta: dto.meta.unwrap_or_else(|| json!({})),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.repo.save(setting).await
    }

    pub async fn update(&self, id: Uuid, dto: UpdateSettingDto) -> Result<Setting, AppError> {
        let mut setting = self.get(id).await?;
        let mut changed = false;

        let mut errors = BTreeMap::new();
        validate_not_null_when_specified(&dto.category, "category", &mut errors);
        validate_not_null_when_specified(&dto.title, "title", &mut errors);
        validate_not_null_when_specified(&dto.key, "key", &mut errors);
        validate_not_null_when_specified(&dto.meta, "meta", &mut errors);
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        if setting.key == "dns.panel_domain" && !matches!(dto.value, PatchField::Unspecified) {
            let locked = self
                .repo
                .find_active_by_key("dns.panel_domain_locked")
                .await?
                .and_then(|s| s.value)
                .is_some_and(|v| v.eq_ignore_ascii_case("true"));
            if locked {
                return Err(AppError::validation_single(
                    "value",
                    "Panel domain is locked and cannot be changed once activated.",
                ));
            }
        }

        if let PatchField::Value(cat) = dto.category {
            if setting.category != cat {
                setting.category = cat;
                changed = true;
            }
        }

        if let PatchField::Value(ref raw_title) = dto.title {
            let trimmed = raw_title.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::validation_single("title", "Title cannot be empty."));
            }
            changed |= apply_required(&mut setting.title, &PatchField::Value(trimmed));
        }

        if let PatchField::Value(ref raw_key) = dto.key {
            let trimmed = raw_key.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::validation_single("key", "Key cannot be empty."));
            }
            if trimmed != setting.key && self.repo.find_active_by_key(&trimmed).await?.is_some() {
                return Err(AppError::validation_single(
                    "key",
                    "A setting with this key already exists.",
                ));
            }
            changed |= apply_required(&mut setting.key, &PatchField::Value(trimmed));
        }

        let normalized_value = match dto.value {
            PatchField::Unspecified => PatchField::Unspecified,
            PatchField::Null => PatchField::Null,
            PatchField::Value(v) => {
                let trimmed = v.trim().to_string();
                if trimmed.is_empty() {
                    PatchField::Null
                } else {
                    PatchField::Value(trimmed)
                }
            }
        };
        changed |= apply_nullable(&mut setting.value, &normalized_value);
        changed |= apply_required(&mut setting.meta, &dto.meta);

        if !changed {
            return Ok(setting);
        }

        setting.updated_at = Utc::now();
        self.repo.save(setting).await
    }

    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let mut setting = self.get(id).await?;
        let now = Utc::now();
        setting.deleted_at = Some(now);
        setting.updated_at = now;
        self.repo.save(setting).await?;
        Ok(())
    }

    pub async fn verify_panel_domain(
        &self,
        dto: &PanelDomainActionDto,
    ) -> Result<PanelDomainDnsReport, AppError> {
        let domain = self.resolve_domain(dto.domain.as_deref()).await?;
        let expected_ip = self.resolve_server_ip(dto.server_ip.as_deref()).await?;
        let report = self
            .dns
            .inspect_panel_domain(&domain, expected_ip.as_deref())
            .await;

        if report.can_switch_to_domain {
            self.upsert_value(
                SettingCategory::Dns,
                "Last NS Verified At",
                "dns.last_ns_verified_at",
                Some(Utc::now().to_rfc3339()),
            )
            .await?;
        }

        Ok(report)
    }

    pub async fn switch_to_domain(
        &self,
        owner_user_id: Uuid,
        dto: &PanelDomainActionDto,
    ) -> Result<SwitchToDomainResult, AppError> {
        let locked = self
            .repo
            .find_active_by_key("dns.panel_domain_locked")
            .await?
            .and_then(|s| s.value)
            .is_some_and(|v| v.eq_ignore_ascii_case("true"));
        if locked {
            return Err(AppError::validation_single(
                "domain",
                "Panel domain is already locked and cannot be changed.",
            ));
        }

        let domain = self.resolve_domain(dto.domain.as_deref()).await?;
        let expected_ip = self.resolve_server_ip(dto.server_ip.as_deref()).await?;
        let report = self
            .dns
            .inspect_panel_domain(&domain, expected_ip.as_deref())
            .await;

        if !report.can_switch_to_domain {
            return Err(AppError::validation_single(
                "domain",
                "Domain A/NS records do not yet point to this server.",
            ));
        }

        self.upsert_value(
            SettingCategory::Dns,
            "Panel Domain",
            "dns.panel_domain",
            Some(domain.clone()),
        )
        .await?;

        if let Some(ref ip) = expected_ip {
            self.upsert_value(
                SettingCategory::Dns,
                "Server Public IP",
                "dns.server_ip",
                Some(ip.clone()),
            )
            .await?;
        }

        self.upsert_value(
            SettingCategory::Dns,
            "Panel Access Mode",
            "dns.access_mode",
            Some("domain".to_string()),
        )
        .await?;

        self.upsert_value(
            SettingCategory::Dns,
            "Enforce Domain-Only Access",
            "dns.enforce_domain_only",
            Some("true".to_string()),
        )
        .await?;

        self.upsert_value(
            SettingCategory::Dns,
            "Panel Domain Locked",
            "dns.panel_domain_locked",
            Some("true".to_string()),
        )
        .await?;

        self.upsert_value(
            SettingCategory::Dns,
            "Last NS Verified At",
            "dns.last_ns_verified_at",
            Some(Utc::now().to_rfc3339()),
        )
        .await?;

        let (managed_domain, dns_records) = self
            .provision_managed_domain_with_dns_records(
                owner_user_id,
                &domain,
                expected_ip
                    .as_deref()
                    .or_else(|| report.resolved_ips.first().map(String::as_str)),
            )
            .await?;

        Ok(SwitchToDomainResult {
            report,
            domain: managed_domain,
            dns_records,
        })
    }

    async fn provision_managed_domain_with_dns_records(
        &self,
        owner_user_id: Uuid,
        domain_name: &str,
        server_ip: Option<&str>,
    ) -> Result<(ManagedDomain, Vec<DomainDnsRecord>), AppError> {
        let now = Utc::now();
        let selector = "smtpilot1";
        let dkim_pair = self.dkim.generate_key_pair()?;

        let managed_domain = if let Some(mut existing) = self
            .managed_domains
            .find_active_domain_by_name(domain_name)
            .await?
        {
            existing.admin_permit = true;
            existing.status = ManagedDomainStatus::Active;
            existing.updated_at = now;
            self.managed_domains.save_domain(existing).await?
        } else {
            let new_domain = ManagedDomain {
                id: Uuid::new_v4(),
                user_id: owner_user_id,
                domain: domain_name.to_string(),
                ssl_status: SslStatus::Invalid,
                privkey_path: None,
                fullchain_path: None,
                status: ManagedDomainStatus::Active,
                admin_permit: true,
                meta: json!({
                    "role": "primary_panel_domain",
                    "dkimSelector": selector,
                    "dkimPrivateKeyPem": dkim_pair.private_key_pem,
                }),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            };
            self.managed_domains.save_domain(new_domain).await?
        };

        let existing_records = self
            .managed_domains
            .list_dns_records(managed_domain.id, TrashFilter::ActiveOnly)
            .await?;
        if !existing_records.is_empty() {
            return Ok((managed_domain, existing_records));
        }

        let ip_value = server_ip.unwrap_or("127.0.0.1").to_string();
        let mail_host = format!("mail.{}", domain_name);
        let spf_val = format!("v=spf1 a mx ip4:{} ~all", ip_value);
        let dmarc_val = format!(
            "v=DMARC1; p=quarantine; rua=mailto:dmarc@{}; ruf=mailto:dmarc@{}; fo=1",
            domain_name, domain_name
        );

        let specs: Vec<(DnsRecordType, String, String, i32, &str)> = vec![
            (
                DnsRecordType::A,
                domain_name.to_string(),
                ip_value.clone(),
                3600,
                "panel_root_a",
            ),
            (
                DnsRecordType::A,
                mail_host.clone(),
                ip_value.clone(),
                3600,
                "mail_host_a",
            ),
            (
                DnsRecordType::Mx,
                domain_name.to_string(),
                format!("10 {}", mail_host),
                3600,
                "inbound_mx",
            ),
            (
                DnsRecordType::Txt,
                domain_name.to_string(),
                spf_val,
                3600,
                "spf",
            ),
            (
                DnsRecordType::Txt,
                format!("{}._domainkey.{}", selector, domain_name),
                dkim_pair.public_key_dns_txt,
                3600,
                "dkim",
            ),
            (
                DnsRecordType::Txt,
                format!("_dmarc.{}", domain_name),
                dmarc_val,
                3600,
                "dmarc",
            ),
            (
                DnsRecordType::Txt,
                format!("_mta-sts.{}", domain_name),
                "v=STSv1; id=2026112901".to_string(),
                3600,
                "mta_sts",
            ),
            (
                DnsRecordType::Txt,
                format!("_smtp._tls.{}", domain_name),
                format!("v=TLSRPTv1; rua=mailto:tlsrpt@{}", domain_name),
                3600,
                "tls_rpt",
            ),
            (
                DnsRecordType::Cname,
                format!("autoconfig.{}", domain_name),
                mail_host,
                3600,
                "autoconfig",
            ),
        ];

        let records: Vec<DomainDnsRecord> = specs
            .into_iter()
            .map(|(record_type, name, value, ttl, purpose)| DomainDnsRecord {
                id: Uuid::new_v4(),
                domain_id: managed_domain.id,
                record_type,
                name,
                value: Some(value),
                ttl: Some(ttl),
                is_proxied: false,
                provider_record_id: None,
                meta: json!({ "purpose": purpose, "autoGenerated": true }),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .collect();

        let saved = self
            .managed_domains
            .replace_dns_records(managed_domain.id, records)
            .await?;

        Ok((managed_domain, saved))
    }

    pub async fn certbot_status(&self) -> CertbotStatus {
        self.certbot.check_status().await
    }

    pub async fn install_certbot(&self) -> Result<CertbotInstallResult, AppError> {
        self.certbot.install_certbot().await
    }

    pub async fn issue_ssl_certificate(
        &self,
        dto: &IssueSslDto,
    ) -> Result<CertbotIssueResult, AppError> {
        let mode = self
            .repo
            .find_active_by_key("ssl.mode")
            .await?
            .and_then(|s| s.value)
            .unwrap_or_else(|| "external".to_string());
        if !mode.eq_ignore_ascii_case("internal") {
            return Err(AppError::validation_single(
                "sslMode",
                "SSL mode is set to 'external'. Switch ssl.mode to 'internal' before issuing a local certificate.",
            ));
        }

        if !dto.agree_tos {
            return Err(AppError::validation_single(
                "agreeTos",
                "You must accept the Let's Encrypt Terms of Service.",
            ));
        }

        let email = dto.email.trim().to_string();
        if !email.contains('@') || email.contains(char::is_whitespace) {
            return Err(AppError::validation_single(
                "email",
                "A valid contact email is required for Certbot.",
            ));
        }

        let domain = self.resolve_domain(dto.domain.as_deref()).await?;
        let challenge_method = dto
            .challenge_method
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("standalone")
            .to_lowercase();

        let res = self
            .certbot
            .issue_certificate(&CertbotIssueInput {
                domain: domain.clone(),
                email: email.clone(),
                challenge_method,
                webroot: dto.webroot.clone(),
            })
            .await?;

        self.upsert_value(
            SettingCategory::Ssl,
            "Certbot Contact Email",
            "ssl.certbot_email",
            Some(email),
        )
        .await?;
        self.upsert_value(
            SettingCategory::Ssl,
            "SSL Private Key Path",
            "ssl.privkey_path",
            Some(res.privkey_path.clone()),
        )
        .await?;
        self.upsert_value(
            SettingCategory::Ssl,
            "SSL Fullchain Certificate Path",
            "ssl.fullchain_path",
            Some(res.fullchain_path.clone()),
        )
        .await?;
        self.upsert_value(
            SettingCategory::Dns,
            "Panel Protocol",
            "dns.protocol",
            Some("https".to_string()),
        )
        .await?;

        if let Some(mut dom) = self
            .managed_domains
            .find_active_domain_by_name(&domain)
            .await?
        {
            dom.ssl_status = SslStatus::Valid;
            dom.privkey_path = Some(res.privkey_path.clone());
            dom.fullchain_path = Some(res.fullchain_path.clone());
            dom.updated_at = Utc::now();
            self.managed_domains.save_domain(dom).await?;
        }

        Ok(res)
    }

    pub async fn list_managed_domains(
        &self,
        user_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ManagedDomain>, AppError> {
        self.managed_domains.list_domains(user_id, trash).await
    }

    pub async fn list_domain_dns_records(
        &self,
        domain_id: Uuid,
        trash: TrashFilter,
    ) -> Result<Vec<DomainDnsRecord>, AppError> {
        self.managed_domains
            .find_domain_by_id(domain_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Domain".to_string()))?;
        self.managed_domains.list_dns_records(domain_id, trash).await
    }

    pub async fn get_seo_metadata(&self) -> Result<SeoMetadata, AppError> {
        let mut map = BTreeMap::new();
        for s in self.repo.list(None, TrashFilter::ActiveOnly).await? {
            if let Some(val) = s.value {
                map.insert(s.key, val);
            }
        }

        Ok(SeoMetadata {
            meta_title: map
                .get("seo.meta_title")
                .cloned()
                .unwrap_or_else(|| "smtpilot".to_string()),
            meta_description: map
                .get("seo.meta_description")
                .cloned()
                .unwrap_or_else(|| "Intelligent Outbound Email & Deliverability Platform".to_string()),
            meta_keywords: map
                .get("seo.meta_keywords")
                .cloned()
                .unwrap_or_else(|| "smtp, email delivery, dkim, spf, dmarc".to_string()),
            og_image: map.get("seo.og_image").cloned().filter(|s| !s.is_empty()),
            robots: map
                .get("seo.robots")
                .cloned()
                .unwrap_or_else(|| "index, follow".to_string()),
            canonical_url: map
                .get("seo.canonical_url")
                .cloned()
                .filter(|s| !s.is_empty()),
            panel_domain: map
                .get("dns.panel_domain")
                .cloned()
                .filter(|s| !s.is_empty()),
            protocol: map
                .get("dns.protocol")
                .cloned()
                .unwrap_or_else(|| "http".to_string()),
        })
    }

    pub async fn reset_host_lock(&self) -> Result<(), AppError> {
        self.upsert_value(
            SettingCategory::Dns,
            "Enforce Domain-Only Access",
            "dns.enforce_domain_only",
            Some("false".to_string()),
        )
        .await?;
        self.upsert_value(
            SettingCategory::Dns,
            "Panel Access Mode",
            "dns.access_mode",
            Some("ip".to_string()),
        )
        .await?;
        Ok(())
    }

    pub async fn check_host_allowed(&self, host_header: Option<&str>) -> Result<(), AppError> {
        let enforce = self
            .repo
            .find_active_by_key("dns.enforce_domain_only")
            .await?
            .and_then(|s| s.value)
            .is_some_and(|v| v.eq_ignore_ascii_case("true"));

        if !enforce {
            return Ok(());
        }

        let Some(panel_domain) = self
            .repo
            .find_active_by_key("dns.panel_domain")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
        else {
            return Ok(());
        };

        let incoming_host = host_header
            .map(str::trim)
            .filter(|h| !h.is_empty())
            .map(strip_host_port)
            .unwrap_or_default();

        if incoming_host.eq_ignore_ascii_case(&panel_domain) {
            Ok(())
        } else {
            Err(AppError::Forbidden(format!(
                "Direct IP or host access is disabled. Please use '{}'.",
                panel_domain
            )))
        }
    }

    async fn resolve_domain(&self, override_domain: Option<&str>) -> Result<String, AppError> {
        if let Some(raw) = override_domain.map(str::trim).filter(|s| !s.is_empty()) {
            return Ok(raw.to_lowercase());
        }
        self.repo
            .find_active_by_key("dns.panel_domain")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::validation_single("domain", "Panel domain is required."))
    }

    async fn resolve_server_ip(
        &self,
        override_ip: Option<&str>,
    ) -> Result<Option<String>, AppError> {
        if let Some(raw) = override_ip.map(str::trim).filter(|s| !s.is_empty()) {
            return Ok(Some(raw.to_string()));
        }
        Ok(self
            .repo
            .find_active_by_key("dns.server_ip")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()))
    }

    async fn upsert_value(
        &self,
        category: SettingCategory,
        title: &str,
        key: &str,
        value: Option<String>,
    ) -> Result<(), AppError> {
        let now = Utc::now();
        let setting = if let Some(mut existing) = self.repo.find_active_by_key(key).await? {
            existing.value = value;
            existing.updated_at = now;
            existing
        } else {
            Setting {
                id: Uuid::new_v4(),
                category,
                title: title.to_string(),
                key: key.to_string(),
                value,
                meta: json!({}),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            }
        };
        self.repo.save(setting).await?;
        Ok(())
    }
}

fn strip_host_port(host: &str) -> &str {
    if let Some(rest) = host.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            return &host[1..=end];
        }
    }
    host.split(':').next().unwrap_or(host)
}
