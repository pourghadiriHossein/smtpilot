use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::Utc;
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use smtpilot_domain::{
    apply_required, validate_not_null_when_specified, AppError, CertbotInstallResult,
    CertbotIssueInput, CertbotIssueResult, CertbotManager, CertbotStatus, DkimSigner, DnsInspector,
    DnsRecordType, DnsRecordVerificationStatus, DomainDnsRecord, DomainDnsStatus, ManagedDomain,
    ManagedDomainRepository, ManagedDomainStatus, PanelDomainDnsReport, PatchField, Setting,
    SettingCategory, SettingRepository, TrashFilter,
};

use crate::dtos::{
    CreateMyDomainDto, IssueSslDto, PanelDomainActionDto, UpdateManagedDomainDto,
};

#[derive(Debug, Default, Clone)]
pub struct ManagedDomainListFilter {
    pub domain: Option<String>,
    pub status: Option<String>,
    pub dns_status: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct DnsRecordListFilter {
    pub record_type: Option<String>,
    pub name: Option<String>,
    pub purpose: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchToDomainResult {
    pub report: PanelDomainDnsReport,
    pub domain: ManagedDomain,
    pub dns_records: Vec<DomainDnsRecord>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyDomainDnsResult {
    pub domain: ManagedDomain,
    pub dns_records: Vec<DomainDnsRecord>,
    pub verified_count: usize,
    pub total_count: usize,
}

pub struct ManagedDomainService {
    managed_domains: Arc<dyn ManagedDomainRepository>,
    settings: Arc<dyn SettingRepository>,
    dns: Arc<dyn DnsInspector>,
    dkim: Arc<dyn DkimSigner>,
    certbot: Arc<dyn CertbotManager>,
}

impl ManagedDomainService {
    pub fn new(
        managed_domains: Arc<dyn ManagedDomainRepository>,
        settings: Arc<dyn SettingRepository>,
        dns: Arc<dyn DnsInspector>,
        dkim: Arc<dyn DkimSigner>,
        certbot: Arc<dyn CertbotManager>,
    ) -> Self {
        Self {
            managed_domains,
            settings,
            dns,
            dkim,
            certbot,
        }
    }

    pub async fn list_domains(
        &self,
        user_id: Option<Uuid>,
        trash: TrashFilter,
        filter: &ManagedDomainListFilter,
    ) -> Result<Vec<ManagedDomain>, AppError> {
        let d_needle = normalize_filter(&filter.domain);
        let s_needle = normalize_filter(&filter.status);
        let ds_needle = normalize_filter(&filter.dns_status);

        let items = self.managed_domains.list_domains(user_id, trash).await?;
        Ok(items
            .into_iter()
            .filter(|dom| {
                if let Some(ref q) = d_needle {
                    if !dom.domain.to_lowercase().contains(q) {
                        return false;
                    }
                }
                if let Some(ref q) = s_needle {
                    if !dom.status.as_str().to_lowercase().contains(q) {
                        return false;
                    }
                }
                if let Some(ref q) = ds_needle {
                    if !dom.dns_status.as_str().to_lowercase().contains(q) {
                        return false;
                    }
                }
                true
            })
            .collect())
    }

    pub async fn list_dns_records(
        &self,
        domain_id: Uuid,
        trash: TrashFilter,
        filter: &DnsRecordListFilter,
    ) -> Result<Vec<DomainDnsRecord>, AppError> {
        self.managed_domains
            .find_domain_by_id(domain_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Domain".to_string()))?;

        let items = self
            .managed_domains
            .list_dns_records(domain_id, trash)
            .await?;
        Ok(filter_dns_records(items, filter))
    }

    pub async fn list_user_dns_records(
        &self,
        owner_user_id: Uuid,
        domain_id: Uuid,
        trash: TrashFilter,
        filter: &DnsRecordListFilter,
    ) -> Result<Vec<DomainDnsRecord>, AppError> {
        let domain = self
            .managed_domains
            .find_domain_by_id(domain_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Domain".to_string()))?;
        if domain.user_id != owner_user_id {
            return Err(AppError::NotFound("Domain".to_string()));
        }

        let items = self
            .managed_domains
            .list_dns_records(domain_id, trash)
            .await?;
        Ok(filter_dns_records(items, filter))
    }

    pub async fn create_user_domain(
        &self,
        owner_user_id: Uuid,
        dto: &CreateMyDomainDto,
    ) -> Result<(ManagedDomain, Vec<DomainDnsRecord>), AppError> {
        let normalized_domain = dto.domain.trim().to_lowercase();
        if normalized_domain.is_empty()
            || normalized_domain.contains(char::is_whitespace)
            || !normalized_domain.contains('.')
        {
            return Err(AppError::validation_single(
                "domain",
                "Please provide a valid domain name (e.g. example.com).",
            ));
        }

        if self
            .managed_domains
            .find_active_domain_by_name(&normalized_domain)
            .await?
            .is_some()
        {
            return Err(AppError::validation_single(
                "domain",
                "This domain is already registered.",
            ));
        }

        let now = Utc::now();
        let selector = "smtpilot1";
        let dkim_pair = self.dkim.generate_key_pair()?;

        let new_domain = ManagedDomain {
            id: Uuid::new_v4(),
            user_id: owner_user_id,
            domain: normalized_domain.clone(),
            status: ManagedDomainStatus::Active,
            admin_permit: false,
            dkim_selector: Some(selector.to_string()),
            dkim_public_key: Some(dkim_pair.public_key_dns_txt.clone()),
            dkim_private_key: Some(dkim_pair.private_key_pem),
            mx_verified: false,
            spf_verified: false,
            dkim_verified: false,
            dmarc_verified: false,
            dns_status: DomainDnsStatus::Pending,
            last_dns_checked_at: None,
            meta: json!({
                "role": "user_domain",
            }),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        let saved_domain = self.managed_domains.save_domain(new_domain).await?;
        let mail_host = self.resolve_mail_hostname(&normalized_domain).await?;
        let server_ipv4 = self.resolve_server_ipv4(None).await?;
        let server_ipv6 = self.resolve_server_ipv6().await?;

        let records = build_mail_dns_records(
            saved_domain.id,
            &normalized_domain,
            &mail_host,
            server_ipv4.as_deref(),
            server_ipv6.as_deref(),
            selector,
            &dkim_pair.public_key_dns_txt,
            now,
        );
        let saved_records = self
            .managed_domains
            .replace_dns_records(saved_domain.id, records)
            .await?;

        Ok((saved_domain, saved_records))
    }

    pub async fn verify_domain_dns(
        &self,
        domain_id: Uuid,
    ) -> Result<VerifyDomainDnsResult, AppError> {
        let domain = self
            .managed_domains
            .find_domain_by_id(domain_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Domain".to_string()))?;
        self.verify_domain_dns_inner(domain).await
    }

    pub async fn verify_user_domain_dns(
        &self,
        owner_user_id: Uuid,
        domain_id: Uuid,
    ) -> Result<VerifyDomainDnsResult, AppError> {
        let domain = self
            .managed_domains
            .find_domain_by_id(domain_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Domain".to_string()))?;
        if domain.user_id != owner_user_id {
            return Err(AppError::NotFound("Domain".to_string()));
        }
        self.verify_domain_dns_inner(domain).await
    }

    async fn verify_domain_dns_inner(
        &self,
        mut domain: ManagedDomain,
    ) -> Result<VerifyDomainDnsResult, AppError> {
        let mut records = self
            .managed_domains
            .list_dns_records(domain.id, TrashFilter::default())
            .await?;

        let now = Utc::now();
        for rec in &mut records {
            let observed = self
                .dns
                .query_records(&rec.name, rec.record_type.as_str())
                .await;
            let matched = dns_record_matches(rec, &observed);
            rec.last_checked_at = Some(now);
            rec.updated_at = now;

            if let Some(obj) = rec.meta.as_object_mut() {
                obj.insert("lastObserved".to_string(), json!(observed));
            } else {
                rec.meta = json!({ "lastObserved": observed });
            }

            if matched {
                rec.verification_status = DnsRecordVerificationStatus::Verified;
                rec.verified_at = Some(now);
            } else {
                rec.verification_status = DnsRecordVerificationStatus::Failed;
                rec.verified_at = None;
            }
        }

        let total_count = records.len();
        let verified_count = records
            .iter()
            .filter(|r| r.verification_status == DnsRecordVerificationStatus::Verified)
            .count();

        let mx_verified = records.iter().any(|r| {
            (r.purpose.as_deref() == Some("inbound_mx") || r.record_type == DnsRecordType::Mx)
                && r.verification_status == DnsRecordVerificationStatus::Verified
        });
        let spf_verified = records.iter().any(|r| {
            r.purpose.as_deref() == Some("spf")
                && r.verification_status == DnsRecordVerificationStatus::Verified
        });
        let dkim_verified = records.iter().any(|r| {
            r.purpose.as_deref() == Some("dkim")
                && r.verification_status == DnsRecordVerificationStatus::Verified
        });
        let dmarc_verified = records.iter().any(|r| {
            r.purpose.as_deref() == Some("dmarc")
                && r.verification_status == DnsRecordVerificationStatus::Verified
        });

        let dns_status = if total_count > 0 && verified_count == total_count {
            DomainDnsStatus::Verified
        } else if verified_count > 0 {
            DomainDnsStatus::Partial
        } else {
            DomainDnsStatus::Pending
        };

        domain.mx_verified = mx_verified;
        domain.spf_verified = spf_verified;
        domain.dkim_verified = dkim_verified;
        domain.dmarc_verified = dmarc_verified;
        domain.dns_status = dns_status;
        domain.last_dns_checked_at = Some(now);
        domain.updated_at = now;

        let saved_records = self
            .managed_domains
            .replace_dns_records(domain.id, records)
            .await?;
        let saved_domain = self.managed_domains.save_domain(domain).await?;

        Ok(VerifyDomainDnsResult {
            domain: saved_domain,
            dns_records: saved_records,
            verified_count,
            total_count,
        })
    }

    pub async fn get_panel_domain(&self) -> Result<Option<String>, AppError> {
        Ok(self
            .settings
            .find_active_by_key("dns.panel_domain")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty()))
    }

    pub async fn update_domain(
        &self,
        id: Uuid,
        dto: UpdateManagedDomainDto,
    ) -> Result<ManagedDomain, AppError> {
        let mut domain = self
            .managed_domains
            .find_domain_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Domain".to_string()))?;

        let mut errors = BTreeMap::new();
        validate_not_null_when_specified(&dto.admin_permit, "adminPermit", &mut errors);
        validate_not_null_when_specified(&dto.status, "status", &mut errors);
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        let mut changed = false;
        changed |= apply_required(&mut domain.admin_permit, &dto.admin_permit);
        if let PatchField::Value(st) = dto.status {
            if domain.status != st {
                domain.status = st;
                changed = true;
            }
        }

        if !changed {
            return Ok(domain);
        }

        domain.updated_at = Utc::now();
        self.managed_domains.save_domain(domain).await
    }

    pub async fn verify_panel_domain(
        &self,
        dto: &PanelDomainActionDto,
    ) -> Result<PanelDomainDnsReport, AppError> {
        let domain = self.resolve_domain(dto.domain.as_deref()).await?;
        let expected_ip = self.resolve_server_ipv4(dto.server_ip.as_deref()).await?;
        let report = self
            .dns
            .inspect_panel_domain(&domain, expected_ip.as_deref())
            .await;

        if report.can_switch_to_domain {
            self.upsert_setting_value(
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
            .settings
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
        let expected_ip = self.resolve_server_ipv4(dto.server_ip.as_deref()).await?;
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

        let mail_hostname = format!("mail.{}", domain);
        self.upsert_setting_value(
            SettingCategory::Dns,
            "Panel Domain",
            "dns.panel_domain",
            Some(domain.clone()),
        )
        .await?;

        if self
            .settings
            .find_active_by_key("dns.mail_hostname")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .is_none()
        {
            self.upsert_setting_value(
                SettingCategory::Dns,
                "Mail Server Hostname",
                "dns.mail_hostname",
                Some(mail_hostname.clone()),
            )
            .await?;
        }

        if let Some(ref ip) = expected_ip {
            self.upsert_setting_value(
                SettingCategory::Dns,
                "Server Public IPv4",
                "dns.server_ipv4",
                Some(ip.clone()),
            )
            .await?;
        }

        self.upsert_setting_value(
            SettingCategory::Dns,
            "Panel Access Mode",
            "dns.access_mode",
            Some("domain".to_string()),
        )
        .await?;

        self.upsert_setting_value(
            SettingCategory::Dns,
            "Enforce Domain-Only Access",
            "dns.enforce_domain_only",
            Some("true".to_string()),
        )
        .await?;

        self.upsert_setting_value(
            SettingCategory::Dns,
            "Panel Domain Locked",
            "dns.panel_domain_locked",
            Some("true".to_string()),
        )
        .await?;

        self.upsert_setting_value(
            SettingCategory::Dns,
            "Last NS Verified At",
            "dns.last_ns_verified_at",
            Some(Utc::now().to_rfc3339()),
        )
        .await?;

        let (managed_domain, dns_records) = self
            .provision_platform_mail_domain(
                owner_user_id,
                &domain,
                &mail_hostname,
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

    async fn provision_platform_mail_domain(
        &self,
        owner_user_id: Uuid,
        domain_name: &str,
        mail_hostname: &str,
        server_ipv4: Option<&str>,
    ) -> Result<(ManagedDomain, Vec<DomainDnsRecord>), AppError> {
        let now = Utc::now();
        let normalized_domain = domain_name.trim().to_lowercase();
        let selector = "smtpilot1";
        let dkim_pair = self.dkim.generate_key_pair()?;

        let managed_domain = if let Some(mut existing) = self
            .managed_domains
            .find_active_domain_by_name(&normalized_domain)
            .await?
        {
            existing.admin_permit = true;
            existing.status = ManagedDomainStatus::Active;
            if existing.dkim_selector.is_none() {
                existing.dkim_selector = Some(selector.to_string());
            }
            if existing.dkim_public_key.is_none() {
                existing.dkim_public_key = Some(dkim_pair.public_key_dns_txt.clone());
            }
            if existing.dkim_private_key.is_none() {
                existing.dkim_private_key = Some(dkim_pair.private_key_pem.clone());
            }
            existing.updated_at = now;
            self.managed_domains.save_domain(existing).await?
        } else {
            let new_domain = ManagedDomain {
                id: Uuid::new_v4(),
                user_id: owner_user_id,
                domain: normalized_domain.clone(),
                status: ManagedDomainStatus::Active,
                admin_permit: true,
                dkim_selector: Some(selector.to_string()),
                dkim_public_key: Some(dkim_pair.public_key_dns_txt.clone()),
                dkim_private_key: Some(dkim_pair.private_key_pem),
                mx_verified: false,
                spf_verified: false,
                dkim_verified: false,
                dmarc_verified: false,
                dns_status: DomainDnsStatus::Pending,
                last_dns_checked_at: None,
                meta: json!({
                    "role": "platform_domain",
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

        let ip_value = server_ipv4.unwrap_or("127.0.0.1").to_string();
        let server_ipv6 = self.resolve_server_ipv6().await?;
        let dkim_pub = managed_domain
            .dkim_public_key
            .clone()
            .unwrap_or(dkim_pair.public_key_dns_txt);
        let effective_selector = managed_domain
            .dkim_selector
            .as_deref()
            .unwrap_or(selector);

        let mut records = vec![
            make_dns_record(
                managed_domain.id,
                DnsRecordType::A,
                normalized_domain.clone(),
                ip_value.clone(),
                3600,
                None,
                "panel_root_a",
                now,
            ),
            make_dns_record(
                managed_domain.id,
                DnsRecordType::A,
                mail_hostname.to_string(),
                ip_value.clone(),
                3600,
                None,
                "mail_host_a",
                now,
            ),
        ];

        records.extend(build_mail_dns_records(
            managed_domain.id,
            &normalized_domain,
            mail_hostname,
            Some(&ip_value),
            server_ipv6.as_deref(),
            effective_selector,
            &dkim_pub,
            now,
        ));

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
            .settings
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

        self.upsert_setting_value(
            SettingCategory::Ssl,
            "SSL Certificate Status",
            "ssl.status",
            Some("valid".to_string()),
        )
        .await?;
        self.upsert_setting_value(
            SettingCategory::Ssl,
            "Certbot Contact Email",
            "ssl.certbot_email",
            Some(email),
        )
        .await?;
        self.upsert_setting_value(
            SettingCategory::Ssl,
            "SSL Private Key Path",
            "ssl.privkey_path",
            Some(res.privkey_path.clone()),
        )
        .await?;
        self.upsert_setting_value(
            SettingCategory::Ssl,
            "SSL Fullchain Certificate Path",
            "ssl.fullchain_path",
            Some(res.fullchain_path.clone()),
        )
        .await?;
        self.upsert_setting_value(
            SettingCategory::Dns,
            "Panel Protocol",
            "dns.protocol",
            Some("https".to_string()),
        )
        .await?;

        Ok(res)
    }

    pub async fn check_host_allowed(&self, host_header: Option<&str>) -> Result<(), AppError> {
        let enforce = self
            .settings
            .find_active_by_key("dns.enforce_domain_only")
            .await?
            .and_then(|s| s.value)
            .is_some_and(|v| v.eq_ignore_ascii_case("true"));

        if !enforce {
            return Ok(());
        }

        let Some(panel_domain) = self.get_panel_domain().await? else {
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
        self.get_panel_domain()
            .await?
            .ok_or_else(|| AppError::validation_single("domain", "Panel domain is required."))
    }

    async fn resolve_mail_hostname(&self, fallback_domain: &str) -> Result<String, AppError> {
        if let Some(val) = self
            .settings
            .find_active_by_key("dns.mail_hostname")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
        {
            return Ok(val);
        }
        if let Some(panel) = self.get_panel_domain().await? {
            return Ok(format!("mail.{}", panel));
        }
        Ok(format!("mail.{}", fallback_domain))
    }

    async fn resolve_server_ipv4(
        &self,
        override_ip: Option<&str>,
    ) -> Result<Option<String>, AppError> {
        if let Some(raw) = override_ip.map(str::trim).filter(|s| !s.is_empty()) {
            return Ok(Some(raw.to_string()));
        }
        if let Some(v4) = self
            .settings
            .find_active_by_key("dns.server_ipv4")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            return Ok(Some(v4));
        }
        Ok(self
            .settings
            .find_active_by_key("dns.server_ip")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()))
    }

    async fn resolve_server_ipv6(&self) -> Result<Option<String>, AppError> {
        Ok(self
            .settings
            .find_active_by_key("dns.server_ipv6")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()))
    }

    async fn upsert_setting_value(
        &self,
        category: SettingCategory,
        title: &str,
        key: &str,
        value: Option<String>,
    ) -> Result<(), AppError> {
        let now = Utc::now();
        let setting = if let Some(mut existing) = self.settings.find_active_by_key(key).await? {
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
                is_secret: false,
                meta: json!({}),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            }
        };
        self.settings.save(setting).await?;
        Ok(())
    }
}

fn filter_dns_records(
    items: Vec<DomainDnsRecord>,
    filter: &DnsRecordListFilter,
) -> Vec<DomainDnsRecord> {
    let t_needle = normalize_filter(&filter.record_type);
    let n_needle = normalize_filter(&filter.name);
    let p_needle = normalize_filter(&filter.purpose);

    items
        .into_iter()
        .filter(|rec| {
            if let Some(ref q) = t_needle {
                if !rec.record_type.as_str().to_lowercase().contains(q) {
                    return false;
                }
            }
            if let Some(ref q) = n_needle {
                if !rec.name.to_lowercase().contains(q) {
                    return false;
                }
            }
            if let Some(ref q) = p_needle {
                let matched = rec
                    .purpose
                    .as_deref()
                    .is_some_and(|p| p.to_lowercase().contains(q));
                if !matched {
                    return false;
                }
            }
            true
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn build_mail_dns_records(
    domain_id: Uuid,
    normalized_domain: &str,
    mail_hostname: &str,
    server_ipv4: Option<&str>,
    server_ipv6: Option<&str>,
    selector: &str,
    dkim_public_key: &str,
    now: chrono::DateTime<Utc>,
) -> Vec<DomainDnsRecord> {
    let mut spf_parts = vec![
        "v=spf1".to_string(),
        "mx".to_string(),
        format!("a:{}", mail_hostname),
    ];
    if let Some(ip4) = server_ipv4 {
        spf_parts.push(format!("ip4:{}", ip4));
    }
    if let Some(ip6) = server_ipv6 {
        spf_parts.push(format!("ip6:{}", ip6));
    }
    spf_parts.push("~all".to_string());
    let spf_val = spf_parts.join(" ");

    let dmarc_val = format!(
        "v=DMARC1; p=quarantine; rua=mailto:dmarc@{}; ruf=mailto:dmarc@{}; fo=1",
        normalized_domain, normalized_domain
    );

    vec![
        make_dns_record(
            domain_id,
            DnsRecordType::Mx,
            normalized_domain.to_string(),
            mail_hostname.to_string(),
            3600,
            Some(10),
            "inbound_mx",
            now,
        ),
        make_dns_record(
            domain_id,
            DnsRecordType::Txt,
            normalized_domain.to_string(),
            spf_val,
            3600,
            None,
            "spf",
            now,
        ),
        make_dns_record(
            domain_id,
            DnsRecordType::Txt,
            format!("{}._domainkey.{}", selector, normalized_domain),
            dkim_public_key.to_string(),
            3600,
            None,
            "dkim",
            now,
        ),
        make_dns_record(
            domain_id,
            DnsRecordType::Txt,
            format!("_dmarc.{}", normalized_domain),
            dmarc_val,
            3600,
            None,
            "dmarc",
            now,
        ),
        make_dns_record(
            domain_id,
            DnsRecordType::Cname,
            format!("autoconfig.{}", normalized_domain),
            mail_hostname.to_string(),
            3600,
            None,
            "autoconfig",
            now,
        ),
        make_dns_record(
            domain_id,
            DnsRecordType::Cname,
            format!("autodiscover.{}", normalized_domain),
            mail_hostname.to_string(),
            3600,
            None,
            "autodiscover",
            now,
        ),
    ]
}

#[allow(clippy::too_many_arguments)]
fn make_dns_record(
    domain_id: Uuid,
    record_type: DnsRecordType,
    name: String,
    value: String,
    ttl: i32,
    priority: Option<i32>,
    purpose: &str,
    now: chrono::DateTime<Utc>,
) -> DomainDnsRecord {
    DomainDnsRecord {
        id: Uuid::new_v4(),
        domain_id,
        record_type,
        name,
        value: Some(value),
        ttl: Some(ttl),
        priority,
        purpose: Some(purpose.to_string()),
        verification_status: DnsRecordVerificationStatus::Pending,
        verified_at: None,
        last_checked_at: None,
        is_proxied: false,
        provider_record_id: None,
        meta: json!({ "autoGenerated": true }),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }
}

fn normalize_filter(val: &Option<String>) -> Option<String> {
    val.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
}

fn strip_host_port(host: &str) -> &str {
    if let Some(rest) = host.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            return &host[1..=end];
        }
    }
    host.split(':').next().unwrap_or(host)
}

fn normalize_txt_record(raw: &str) -> String {
    let mut joined = String::with_capacity(raw.len());
    let mut in_quotes = false;
    let mut saw_quotes = false;
    for ch in raw.chars() {
        if ch == '"' {
            in_quotes = !in_quotes;
            saw_quotes = true;
            continue;
        }
        if saw_quotes && !in_quotes && ch.is_whitespace() {
            continue;
        }
        joined.push(ch);
    }
    joined
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn dns_record_matches(record: &DomainDnsRecord, observed: &[String]) -> bool {
    let expected_raw = match record.value.as_deref() {
        Some(v) if !v.trim().is_empty() => v.trim(),
        _ => return false,
    };

    if observed.is_empty() {
        return false;
    }

    match record.record_type {
        DnsRecordType::A | DnsRecordType::Aaaa => {
            let exp = expected_raw.to_lowercase();
            observed.iter().any(|line| line.trim().to_lowercase() == exp)
        }
        DnsRecordType::Cname | DnsRecordType::Ns | DnsRecordType::Ptr => {
            let exp = expected_raw.trim_end_matches('.').to_lowercase();
            observed
                .iter()
                .any(|line| line.trim().trim_end_matches('.').to_lowercase() == exp)
        }
        DnsRecordType::Mx => {
            let exp = expected_raw.trim_end_matches('.').to_lowercase();
            observed.iter().any(|line| {
                let target = line
                    .split_whitespace()
                    .last()
                    .unwrap_or("")
                    .trim_end_matches('.')
                    .to_lowercase();
                target == exp
            })
        }
        DnsRecordType::Txt => {
            let exp_norm = normalize_txt_record(expected_raw);
            let purpose = record.purpose.as_deref().unwrap_or("");
            observed.iter().any(|line| {
                let obs_norm = normalize_txt_record(line);
                match purpose {
                    "dkim" => {
                        let exp_compact: String =
                            exp_norm.chars().filter(|c| !c.is_whitespace()).collect();
                        let obs_compact: String =
                            obs_norm.chars().filter(|c| !c.is_whitespace()).collect();
                        !exp_compact.is_empty() && obs_compact.contains(&exp_compact)
                    }
                    "spf" => {
                        if !obs_norm.contains("v=spf1") {
                            return false;
                        }
                        exp_norm
                            .split_whitespace()
                            .filter(|tok| *tok != "v=spf1" && !tok.ends_with("all"))
                            .all(|tok| obs_norm.contains(tok))
                    }
                    "dmarc" => obs_norm.contains("v=dmarc1") && obs_norm.contains("p="),
                    _ => obs_norm == exp_norm,
                }
            })
        }
        DnsRecordType::Srv | DnsRecordType::Caa | DnsRecordType::Soa | DnsRecordType::Aname => {
            let exp = expected_raw.trim_end_matches('.').to_lowercase();
            observed
                .iter()
                .any(|line| line.trim().trim_end_matches('.').to_lowercase() == exp)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rec(
        record_type: DnsRecordType,
        value: &str,
        purpose: &str,
    ) -> DomainDnsRecord {
        let mut rec = make_dns_record(
            Uuid::new_v4(),
            record_type,
            "example.com".to_string(),
            value.to_string(),
            3600,
            None,
            purpose,
            Utc::now(),
        );
        rec.purpose = Some(purpose.to_string());
        rec
    }

    #[test]
    fn matches_mx_with_priority_and_trailing_dot() {
        let rec = sample_rec(DnsRecordType::Mx, "mail.example.com", "inbound_mx");
        assert!(dns_record_matches(
            &rec,
            &["10 mail.example.com.".to_string()]
        ));
        assert!(!dns_record_matches(
            &rec,
            &["10 other.example.com.".to_string()]
        ));
    }

    #[test]
    fn matches_split_quoted_dkim_txt() {
        let rec = sample_rec(
            DnsRecordType::Txt,
            "v=DKIM1; k=rsa; p=MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8A",
            "dkim",
        );
        let observed = vec![
            "\"v=DKIM1; k=rsa; p=MIIBIjANBgkq\" \"hkiG9w0BAQEFAAOCAQ8A\"".to_string(),
        ];
        assert!(dns_record_matches(&rec, &observed));
    }

    #[test]
    fn matches_spf_and_dmarc_txt() {
        let spf = sample_rec(
            DnsRecordType::Txt,
            "v=spf1 mx a:mail.example.com -all",
            "spf",
        );
        assert!(dns_record_matches(
            &spf,
            &["\"v=spf1 mx a:mail.example.com ~all\"".to_string()]
        ));

        let dmarc = sample_rec(
            DnsRecordType::Txt,
            "v=DMARC1; p=quarantine; rua=mailto:dmarc@example.com",
            "dmarc",
        );
        assert!(dns_record_matches(
            &dmarc,
            &["\"v=DMARC1; p=reject; rua=mailto:dmarc@example.com\"".to_string()]
        ));
    }
}
