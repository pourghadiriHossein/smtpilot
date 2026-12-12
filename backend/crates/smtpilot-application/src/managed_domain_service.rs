use std::collections::BTreeMap;
use std::sync::Arc;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::Utc;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use smtpilot_domain::{
    apply_required, build_media_link, build_storage_key, validate_not_null_when_specified,
    AppError, CertbotInstallResult, CertbotIssueInput, CertbotIssueResult, CertbotManager,
    CertbotStatus, DkimSigner, DnsInspector, DnsRecordType, DnsRecordVerificationStatus,
    DomainDnsRecord, DomainDnsStatus, ManagedDomain, ManagedDomainRepository, ManagedDomainStatus,
    Media, MediaOwnerScope, MediaRepository, ObjectStorage, ObjectUploadInput,
    PanelDomainDnsReport, PatchField, SendingIp, SendingIpRepository, ServerDomainRepository,
    ServerRepository, Setting, SettingCategory, SettingRepository, TrashFilter,
};

use crate::dtos::{
    CreateMyDomainDto, IssueSslDto, PanelDomainActionDto, UpdateManagedDomainDto,
    UploadBimiLogoDto,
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaUploadResult {
    pub media: Media,
    pub url: String,
}

#[derive(Debug, Clone)]
pub enum ResolvedMedia {
    Bytes { media: Media, bytes: Vec<u8> },
    Redirect { url: String },
}

pub struct ManagedDomainService {
    managed_domains: Arc<dyn ManagedDomainRepository>,
    settings: Arc<dyn SettingRepository>,
    sending_ips: Arc<dyn SendingIpRepository>,
    dns: Arc<dyn DnsInspector>,
    dkim: Arc<dyn DkimSigner>,
    certbot: Arc<dyn CertbotManager>,
    object_storage: Arc<dyn ObjectStorage>,
    servers: Arc<dyn ServerRepository>,
    server_domains: Arc<dyn ServerDomainRepository>,
    media_repo: Arc<dyn MediaRepository>,
}

impl ManagedDomainService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        managed_domains: Arc<dyn ManagedDomainRepository>,
        settings: Arc<dyn SettingRepository>,
        sending_ips: Arc<dyn SendingIpRepository>,
        dns: Arc<dyn DnsInspector>,
        dkim: Arc<dyn DkimSigner>,
        certbot: Arc<dyn CertbotManager>,
        object_storage: Arc<dyn ObjectStorage>,
        servers: Arc<dyn ServerRepository>,
        server_domains: Arc<dyn ServerDomainRepository>,
        media_repo: Arc<dyn MediaRepository>,
    ) -> Self {
        Self {
            managed_domains,
            settings,
            sending_ips,
            dns,
            dkim,
            certbot,
            object_storage,
            servers,
            server_domains,
            media_repo,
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
        let filtered: Vec<ManagedDomain> = items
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
            .collect();
        Ok(self.attach_media_links(filtered).await)
    }

    async fn attach_media_link(&self, mut domain: ManagedDomain) -> ManagedDomain {
        let panel_domain = self.get_panel_domain().await.ok().flatten();
        domain.media_link = build_media_link(domain.bimi_media_id, panel_domain.as_deref());
        domain
    }

    async fn attach_media_links(&self, domains: Vec<ManagedDomain>) -> Vec<ManagedDomain> {
        let panel_domain = self.get_panel_domain().await.ok().flatten();
        domains
            .into_iter()
            .map(|mut d| {
                d.media_link = build_media_link(d.bimi_media_id, panel_domain.as_deref());
                d
            })
            .collect()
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
            .server_domains
            .find_active_by_name(&normalized_domain)
            .await?
            .is_some()
            || self
                .servers
                .get_active()
                .await?
                .and_then(|s| s.domain)
                .is_some_and(|d| d.trim().trim_end_matches('.').eq_ignore_ascii_case(&normalized_domain))
        {
            return Err(AppError::validation_single(
                "domain",
                "The primary server domain is reserved for system use and cannot be registered as a user domain.",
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

        let bimi_logo_url = dto
            .bimi_logo_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref logo) = bimi_logo_url {
            let lower = logo.to_lowercase();
            if !lower.starts_with("https://") || !lower.ends_with(".svg") {
                return Err(AppError::validation_single(
                    "bimiLogoUrl",
                    "BIMI logo URL must use https:// and point to an .svg file.",
                ));
            }
        }
        let bimi_vmc_url = dto
            .bimi_vmc_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref vmc) = bimi_vmc_url {
            if !vmc.to_lowercase().starts_with("https://") {
                return Err(AppError::validation_single(
                    "bimiVmcUrl",
                    "BIMI VMC URL must use https://.",
                ));
            }
        }

        let now = Utc::now();
        let selector = "smtpilot1";
        let dkim_pair = self.dkim.generate_key_pair()?;

        let mut meta_obj = serde_json::Map::new();
        meta_obj.insert("role".to_string(), json!("user_domain"));
        if let Some(ref logo) = bimi_logo_url {
            meta_obj.insert("bimiLogoUrl".to_string(), json!(logo));
        }
        if let Some(ref vmc) = bimi_vmc_url {
            meta_obj.insert("bimiVmcUrl".to_string(), json!(vmc));
        }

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
            bimi_media_id: dto.bimi_media_id,
            media_link: None,
            meta: serde_json::Value::Object(meta_obj),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        let saved_domain = self.managed_domains.save_domain(new_domain).await?;
        let panel_domain = self.get_panel_domain().await?;
        let mail_host = self.resolve_mail_hostname(&normalized_domain).await?;
        let server_ipv4 = self.resolve_server_ipv4(None).await?;
        let server_ipv6 = self.resolve_server_ipv6().await?;
        let active_ips = self
            .sending_ips
            .list(None, TrashFilter::ActiveOnly)
            .await?;

        let mut records = build_mail_dns_records(
            saved_domain.id,
            &normalized_domain,
            panel_domain.as_deref(),
            &mail_host,
            server_ipv4.as_deref(),
            server_ipv6.as_deref(),
            &active_ips,
            true,
            selector,
            &dkim_pair.public_key_dns_txt,
            now,
        );
        if let Some(logo) = bimi_logo_url.as_deref() {
            records.push(build_bimi_dns_record(
                saved_domain.id,
                &normalized_domain,
                logo,
                bimi_vmc_url.as_deref(),
                now,
            ));
        }
        let saved_records = self
            .managed_domains
            .replace_dns_records(saved_domain.id, records)
            .await?;
        let saved_domain = self.attach_media_link(saved_domain).await;

        Ok((saved_domain, saved_records))
    }

    pub async fn upload_bimi_logo(
        &self,
        owner_user_id: Uuid,
        dto: &UploadBimiLogoDto,
    ) -> Result<MediaUploadResult, AppError> {
        let filename = dto.filename.trim();
        if !filename.to_lowercase().ends_with(".svg") {
            return Err(AppError::validation_single(
                "filename",
                "BIMI logo must be an .svg file.",
            ));
        }

        let bytes = BASE64.decode(dto.content_base64.trim()).map_err(|_| {
            AppError::validation_single("contentBase64", "Invalid base64 SVG payload.")
        })?;
        if bytes.is_empty() || bytes.len() > 512 * 1024 {
            return Err(AppError::validation_single(
                "contentBase64",
                "BIMI SVG logo must be between 1 byte and 512 KB.",
            ));
        }
        let text = std::str::from_utf8(&bytes).map_err(|_| {
            AppError::validation_single("contentBase64", "BIMI logo must be valid UTF-8 SVG.")
        })?;
        if !text.to_lowercase().contains("<svg") {
            return Err(AppError::validation_single(
                "contentBase64",
                "Uploaded file does not appear to be a valid SVG.",
            ));
        }

        let server = self.servers.get_active().await?;
        let use_s3 = server
            .as_ref()
            .is_some_and(|s| s.storage_disk == "s3")
            || self.object_storage.is_configured().await;
        let disk = if use_s3 && self.object_storage.is_configured().await {
            "s3".to_string()
        } else {
            "local".to_string()
        };

        let media_id = Uuid::new_v4();
        let key = build_storage_key(
            &format!("domain/bimi/{}", owner_user_id),
            &format!("{}.svg", media_id),
        );
        let checksum: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect();
        let size = bytes.len() as i64;

        let url = if disk == "s3" {
            let uploaded = self
                .object_storage
                .upload_object(
                    ObjectUploadInput {
                        key: key.clone(),
                        content_type: "image/svg+xml".to_string(),
                        data: bytes,
                    },
                    true,
                    3600,
                )
                .await?;
            uploaded.url
        } else {
            self.object_storage.write_local(&key, &bytes).await?;
            let panel_domain = self.get_panel_domain().await?;
            match panel_domain {
                Some(pd) => format!("https://{pd}/api/v1/media/{media_id}"),
                None => format!("/api/v1/media/{media_id}"),
            }
        };

        let now = Utc::now();
        let media = self
            .media_repo
            .save(Media {
                id: media_id,
                disk,
                object_key: key,
                original_name: filename.to_string(),
                extension: Some("svg".to_string()),
                mime_type: "image/svg+xml".to_string(),
                size,
                checksum,
                owner_scope: MediaOwnerScope::User,
                user_id: Some(owner_user_id),
                mail_account_id: None,
                server_mail_account_id: None,
                mail_log_id: None,
                purpose: "bimi_logo".to_string(),
                is_billable: false,
                meta: json!({ "purpose": "bimi_logo", "userId": owner_user_id, "url": url }),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await?;

        Ok(MediaUploadResult { media, url })
    }

    pub async fn resolve_media(&self, id: Uuid) -> Result<ResolvedMedia, AppError> {
        let media = self
            .media_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Media".to_string()))?;
        if media.disk == "local" {
            let bytes = self.object_storage.read_local(&media.object_key).await?;
            return Ok(ResolvedMedia::Bytes { media, bytes });
        }
        if let Some(url) = media
            .meta
            .get("url")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Ok(ResolvedMedia::Redirect {
                url: url.to_string(),
            });
        }
        Err(AppError::NotFound("Media".to_string()))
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
        let saved_domain = self.attach_media_link(saved_domain).await;

        Ok(VerifyDomainDnsResult {
            domain: saved_domain,
            dns_records: saved_records,
            verified_count,
            total_count,
        })
    }

    pub async fn get_panel_domain(&self) -> Result<Option<String>, AppError> {
        if let Some(server) = self.servers.get_active().await? {
            if let Some(d) = server.domain.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                return Ok(Some(d.to_lowercase()));
            }
        }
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
            return Ok(self.attach_media_link(domain).await);
        }

        domain.updated_at = Utc::now();
        let saved = self.managed_domains.save_domain(domain).await?;
        Ok(self.attach_media_link(saved).await)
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
                bimi_media_id: None,
                media_link: None,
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
        append_panel_aaaa_records(
            &mut records,
            managed_domain.id,
            &normalized_domain,
            mail_hostname,
            server_ipv6.as_deref(),
            now,
        );

        let active_ips = self
            .sending_ips
            .list(None, TrashFilter::ActiveOnly)
            .await?;

        records.extend(build_mail_dns_records(
            managed_domain.id,
            &normalized_domain,
            Some(normalized_domain.as_str()),
            mail_hostname,
            Some(&ip_value),
            server_ipv6.as_deref(),
            &active_ips,
            false,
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
        let server_enforce = self
            .servers
            .get_active()
            .await?
            .map(|s| s.enforce_domain_only)
            .unwrap_or(false);
        let setting_enforce = self
            .settings
            .find_active_by_key("dns.enforce_domain_only")
            .await?
            .and_then(|s| s.value)
            .is_some_and(|v| v.eq_ignore_ascii_case("true"));

        if !server_enforce && !setting_enforce {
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

    pub async fn find_domain_by_name(&self, domain: &str) -> Result<Option<ManagedDomain>, AppError> {
        self.managed_domains
            .find_active_domain_by_name(&domain.trim().to_lowercase())
            .await
    }

    pub async fn provision_platform_domain_for_server(
        &self,
        owner_user_id: Uuid,
        domain: &str,
        mail_hostname: &str,
        ipv4: &str,
        ipv6: Option<&str>,
    ) -> Result<(ManagedDomain, Vec<DomainDnsRecord>), AppError> {
        let normalized_domain = domain.trim().trim_end_matches('.').to_lowercase();
        let selector = "smtpilot1";
        let now = Utc::now();
        let dkim_pair = self.dkim.generate_key_pair()?;

        let managed_domain = if let Some(existing) = self
            .managed_domains
            .find_active_domain_by_name(&normalized_domain)
            .await?
        {
            existing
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
                bimi_media_id: None,
                media_link: None,
                meta: json!({ "role": "platform_domain" }),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            };
            self.managed_domains.save_domain(new_domain).await?
        };

        let dkim_pub = managed_domain
            .dkim_public_key
            .clone()
            .unwrap_or(dkim_pair.public_key_dns_txt);
        let effective_selector = managed_domain.dkim_selector.as_deref().unwrap_or(selector);

        let mut records = vec![
            make_dns_record(
                managed_domain.id,
                DnsRecordType::A,
                normalized_domain.clone(),
                ipv4.to_string(),
                3600,
                None,
                "panel_root_a",
                now,
            ),
            make_dns_record(
                managed_domain.id,
                DnsRecordType::A,
                mail_hostname.to_string(),
                ipv4.to_string(),
                3600,
                None,
                "mail_host_a",
                now,
            ),
        ];
        append_panel_aaaa_records(
            &mut records,
            managed_domain.id,
            &normalized_domain,
            mail_hostname,
            ipv6,
            now,
        );

        let active_ips = self.sending_ips.list(None, TrashFilter::ActiveOnly).await?;
        records.extend(build_mail_dns_records(
            managed_domain.id,
            &normalized_domain,
            Some(normalized_domain.as_str()),
            mail_hostname,
            Some(ipv4),
            ipv6,
            &active_ips,
            false,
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

    async fn resolve_mail_hostname(&self, fallback_domain: &str) -> Result<String, AppError> {
        if let Some(server) = self.servers.get_active().await? {
            if let Some(mh) = server
                .mail_hostname
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Ok(mh.to_lowercase());
            }
        }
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
        if let Some(server) = self.servers.get_active().await? {
            if let Some(v4) = server.ipv4.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                return Ok(Some(v4.to_string()));
            }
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
        if let Some(server) = self.servers.get_active().await? {
            if let Some(v6) = server.ipv6.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                return Ok(Some(v6.to_string()));
            }
        }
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
pub(crate) fn build_mail_dns_records(
    domain_id: Uuid,
    normalized_domain: &str,
    panel_domain: Option<&str>,
    mail_hostname: &str,
    server_ipv4: Option<&str>,
    server_ipv6: Option<&str>,
    sending_ips: &[SendingIp],
    include_mail_host_records: bool,
    selector: &str,
    dkim_public_key: &str,
    now: chrono::DateTime<Utc>,
) -> Vec<DomainDnsRecord> {
    let mut ip_tokens = Vec::new();
    let mut seen_ipv4 = std::collections::HashSet::new();
    if let Some(ip4) = server_ipv4 {
        let trimmed = ip4.trim();
        if !trimmed.is_empty() && seen_ipv4.insert(trimmed.to_string()) {
            ip_tokens.push(format!("ip4:{}", trimmed));
        }
    }
    for sip in sending_ips {
        if !matches!(
            sip.status,
            smtpilot_domain::IpStatus::Active | smtpilot_domain::IpStatus::WarmingUp
        ) {
            continue;
        }
        let trimmed = sip.ip_address.trim();
        if !trimmed.is_empty() && seen_ipv4.insert(trimmed.to_string()) {
            ip_tokens.push(format!("ip4:{}", trimmed));
        }
    }
    if let Some(ip6) = server_ipv6 {
        let trimmed = ip6.trim();
        if !trimmed.is_empty() {
            ip_tokens.push(format!("ip6:{}", trimmed));
        }
    }

    let normalized_panel = panel_domain
        .map(|p| p.trim().trim_end_matches('.').to_lowercase())
        .filter(|p| !p.is_empty());

    let mut spf_include_record: Option<DomainDnsRecord> = None;
    let spf_val = if let Some(ref pd) = normalized_panel {
        let spf_include_host = format!("_spf.{}", pd);
        if normalized_domain == pd.as_str() {
            let mut include_parts = vec!["v=spf1".to_string()];
            if ip_tokens.is_empty() {
                include_parts.push(format!("a:{}", mail_hostname));
            } else {
                include_parts.extend(ip_tokens);
            }
            include_parts.push("~all".to_string());
            spf_include_record = Some(make_dns_record(
                domain_id,
                DnsRecordType::Txt,
                spf_include_host.clone(),
                include_parts.join(" "),
                3600,
                None,
                "spf_include",
                now,
            ));
            format!(
                "v=spf1 mx a:{} include:{} ~all",
                mail_hostname, spf_include_host
            )
        } else {
            format!("v=spf1 mx include:{} ~all", spf_include_host)
        }
    } else {
        let mut spf_parts = vec![
            "v=spf1".to_string(),
            "mx".to_string(),
            format!("a:{}", mail_hostname),
        ];
        spf_parts.extend(ip_tokens);
        spf_parts.push("~all".to_string());
        spf_parts.join(" ")
    };

    let dmarc_val = format!(
        "v=DMARC1; p=quarantine; rua=mailto:dmarc@{}; ruf=mailto:dmarc@{}; fo=1",
        normalized_domain, normalized_domain
    );

    let mut records = vec![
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
    ];
    if let Some(include_rec) = spf_include_record {
        records.push(include_rec);
    }
    records.extend([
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
    ]);

    let domain_suffix = format!(".{}", normalized_domain);
    let mut seen_a = std::collections::HashSet::new();

    if include_mail_host_records
        && (mail_hostname == normalized_domain || mail_hostname.ends_with(&domain_suffix))
    {
        if let Some(ip4) = server_ipv4 {
            let trimmed = ip4.trim();
            if !trimmed.is_empty() && seen_a.insert((mail_hostname.to_string(), trimmed.to_string())) {
                records.push(make_dns_record(
                    domain_id,
                    DnsRecordType::A,
                    mail_hostname.to_string(),
                    trimmed.to_string(),
                    3600,
                    None,
                    "mail_host_a",
                    now,
                ));
            }
        }
        if let Some(ip6) = server_ipv6 {
            let trimmed = ip6.trim();
            if !trimmed.is_empty() {
                records.push(make_dns_record(
                    domain_id,
                    DnsRecordType::Aaaa,
                    mail_hostname.to_string(),
                    trimmed.to_string(),
                    3600,
                    None,
                    "mail_host_aaaa",
                    now,
                ));
            }
        }
    } else if !include_mail_host_records {
        if let Some(ip4) = server_ipv4 {
            seen_a.insert((mail_hostname.to_string(), ip4.trim().to_string()));
        }
    }

    for sip in sending_ips {
        if !matches!(
            sip.status,
            smtpilot_domain::IpStatus::Active | smtpilot_domain::IpStatus::WarmingUp
        ) {
            continue;
        }
        let ehlo = sip.ehlo_hostname.trim().to_lowercase();
        let ip4 = sip.ip_address.trim();
        if !ehlo.is_empty()
            && !ip4.is_empty()
            && (ehlo == normalized_domain || ehlo.ends_with(&domain_suffix))
            && seen_a.insert((ehlo.clone(), ip4.to_string()))
        {
            records.push(make_dns_record(
                domain_id,
                DnsRecordType::A,
                ehlo,
                ip4.to_string(),
                3600,
                None,
                "mta_host",
                now,
            ));
        }
    }

    records
}

#[allow(clippy::too_many_arguments)]
fn build_bimi_dns_record(
    domain_id: Uuid,
    normalized_domain: &str,
    logo_url: &str,
    vmc_url: Option<&str>,
    now: chrono::DateTime<Utc>,
) -> DomainDnsRecord {
    let a_part = vmc_url.unwrap_or("");
    make_dns_record(
        domain_id,
        DnsRecordType::Txt,
        format!("default._bimi.{}", normalized_domain),
        format!("v=BIMI1; l={}; a={};", logo_url, a_part),
        3600,
        None,
        "bimi",
        now,
    )
}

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
        DnsRecordType::A => {
            let exp = expected_raw.to_lowercase();
            observed.iter().any(|line| line.trim().to_lowercase() == exp)
        }
        DnsRecordType::Aaaa => {
            if let Ok(exp_addr) = expected_raw.parse::<std::net::Ipv6Addr>() {
                observed.iter().any(|line| {
                    line.trim()
                        .parse::<std::net::Ipv6Addr>()
                        .is_ok_and(|obs_addr| obs_addr == exp_addr)
                })
            } else {
                let exp = expected_raw.to_lowercase();
                observed.iter().any(|line| line.trim().to_lowercase() == exp)
            }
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
                    "spf" | "spf_include" => {
                        if !obs_norm.contains("v=spf1") {
                            return false;
                        }
                        exp_norm
                            .split_whitespace()
                            .filter(|tok| *tok != "v=spf1" && !tok.ends_with("all"))
                            .all(|tok| obs_norm.contains(tok))
                    }
                    "dmarc" => obs_norm.contains("v=dmarc1") && obs_norm.contains("p="),
                    "bimi" => obs_norm.contains("v=bimi1") && obs_norm.contains("l=https://"),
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

    #[test]
    fn build_mail_dns_records_includes_mail_host_and_multi_ip_mta_a_records() {
        let now = Utc::now();
        let ips = vec![SendingIp {
            id: Uuid::new_v4(),
            ip_pool_id: Uuid::new_v4(),
            ip_address: "193.151.153.192".to_string(),
            ehlo_hostname: "mta2.smart-space.xyz".to_string(),
            ptr_record: None,
            fcrdns_valid: false,
            warmup_stage: 1,
            daily_limit: 500,
            sent_today: 0,
            status: smtpilot_domain::IpStatus::Active,
            blacklist_hits: vec![],
            reputation_score: 100,
            last_checked_at: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }];

        let records = build_mail_dns_records(
            Uuid::new_v4(),
            "smart-space.xyz",
            Some("smart-space.xyz"),
            "mail.smart-space.xyz",
            Some("193.151.153.191"),
            Some("2a05:1a30:1:3::4fb"),
            &ips,
            true,
            "smtpilot1",
            "v=DKIM1; k=rsa; p=ABC",
            now,
        );

        let spf = records
            .iter()
            .find(|r| r.purpose.as_deref() == Some("spf"))
            .and_then(|r| r.value.as_deref())
            .unwrap();
        assert!(spf.contains("include:_spf.smart-space.xyz"));

        let spf_include = records
            .iter()
            .find(|r| r.purpose.as_deref() == Some("spf_include"))
            .unwrap();
        assert_eq!(spf_include.name, "_spf.smart-space.xyz");
        let spf_include_val = spf_include.value.as_deref().unwrap();
        assert!(spf_include_val.contains("ip4:193.151.153.191"));
        assert!(spf_include_val.contains("ip4:193.151.153.192"));
        assert!(spf_include_val.contains("ip6:2a05:1a30:1:3::4fb"));

        assert!(records.iter().any(|r| {
            r.record_type == DnsRecordType::A
                && r.name == "mail.smart-space.xyz"
                && r.value.as_deref() == Some("193.151.153.191")
        }));
        assert!(records.iter().any(|r| {
            r.record_type == DnsRecordType::Aaaa
                && r.name == "mail.smart-space.xyz"
                && r.value.as_deref() == Some("2a05:1a30:1:3::4fb")
        }));
        assert!(records.iter().any(|r| {
            r.record_type == DnsRecordType::A
                && r.name == "mta2.smart-space.xyz"
                && r.value.as_deref() == Some("193.151.153.192")
                && r.purpose.as_deref() == Some("mta_host")
        }));
    }

    #[test]
    fn build_mail_dns_records_uses_spf_include_for_user_domains() {
        let now = Utc::now();
        let records = build_mail_dns_records(
            Uuid::new_v4(),
            "shop.ir",
            Some("smart-space.xyz"),
            "mail.smart-space.xyz",
            Some("193.151.153.191"),
            None,
            &[],
            true,
            "smtpilot1",
            "v=DKIM1; k=rsa; p=ABC",
            now,
        );

        let spf = records
            .iter()
            .find(|r| r.purpose.as_deref() == Some("spf"))
            .and_then(|r| r.value.as_deref())
            .unwrap();
        assert_eq!(spf, "v=spf1 mx include:_spf.smart-space.xyz ~all");
        assert!(records
            .iter()
            .all(|r| r.purpose.as_deref() != Some("spf_include")));
    }

    #[test]
    fn build_bimi_dns_record_and_matcher_work() {
        let now = Utc::now();
        let rec = build_bimi_dns_record(
            Uuid::new_v4(),
            "smart-space.xyz",
            "https://smart-space.xyz/logo.svg",
            Some("https://smart-space.xyz/vmc.pem"),
            now,
        );
        assert_eq!(rec.name, "default._bimi.smart-space.xyz");
        assert_eq!(rec.purpose.as_deref(), Some("bimi"));
        assert_eq!(
            rec.value.as_deref(),
            Some("v=BIMI1; l=https://smart-space.xyz/logo.svg; a=https://smart-space.xyz/vmc.pem;")
        );
        assert!(dns_record_matches(
            &rec,
            &["\"v=BIMI1; l=https://smart-space.xyz/logo.svg; a=;\"".to_string()]
        ));
    }

    #[test]
    fn append_panel_aaaa_records_and_canonical_ipv6_matching_work() {
        let now = Utc::now();
        let mut records = Vec::new();
        append_panel_aaaa_records(
            &mut records,
            Uuid::new_v4(),
            "servesupport.top",
            "mail.servesupport.top",
            Some("2001:0db8:0000::1"),
            now,
        );
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].purpose.as_deref(), Some("panel_root_aaaa"));
        assert_eq!(records[1].purpose.as_deref(), Some("mail_host_aaaa"));
        assert!(dns_record_matches(
            &records[0],
            &["2001:db8::1".to_string()]
        ));
    }
}

pub(crate) fn append_panel_aaaa_records(
    records: &mut Vec<DomainDnsRecord>,
    domain_id: Uuid,
    panel_domain: &str,
    mail_hostname: &str,
    ipv6: Option<&str>,
    now: chrono::DateTime<Utc>,
) {
    let Some(v6) = ipv6.map(str::trim).filter(|s| !s.is_empty()) else {
        return;
    };
    records.push(make_dns_record(
        domain_id,
        DnsRecordType::Aaaa,
        panel_domain.to_string(),
        v6.to_string(),
        3600,
        None,
        "panel_root_aaaa",
        now,
    ));
    records.push(make_dns_record(
        domain_id,
        DnsRecordType::Aaaa,
        mail_hostname.to_string(),
        v6.to_string(),
        3600,
        None,
        "mail_host_aaaa",
        now,
    ));
}
