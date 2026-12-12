use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::Utc;
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use smtpilot_domain::{
    apply_nullable, apply_required, validate_not_null_when_specified, AppError, DispatchPayload,
    DkimSigner, DnsInspector, DnsRecordType, DnsRecordVerificationStatus, DomainDnsRecord,
    DomainDnsStatus, IpPoolRepository, IpStatus, MailAccountStatus, MailLogStatus, MailTransport,
    ManagedDomainStatus, MimeComposeInput, MimeComposer, PasswordHasher, PatchField,
    SendingIpRepository, ServerDomain, ServerDomainDnsRecord, ServerDomainRepository,
    ServerMailAccount, ServerMailAccountRepository, ServerMailLog, ServerMailLogRepository,
    ServerRepository, ServerSslStatus, SettingRepository, TrashFilter,
};

use crate::dtos::{CreateServerMailAccountDto, SendServerMailDto, UpdateServerMailAccountDto};
use crate::managed_domain_service::{
    append_panel_aaaa_records, build_mail_dns_records, dns_record_matches,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyServerDomainDnsResult {
    pub server_domain: ServerDomain,
    pub dns_records: Vec<ServerDomainDnsRecord>,
    pub verified_count: usize,
    pub total_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerMailSendResult {
    pub log: ServerMailLog,
    pub accepted: bool,
    pub dry_run: bool,
}

pub struct ServerMailService {
    server_domains: Arc<dyn ServerDomainRepository>,
    accounts: Arc<dyn ServerMailAccountRepository>,
    logs: Arc<dyn ServerMailLogRepository>,
    servers: Arc<dyn ServerRepository>,
    sending_ips: Arc<dyn SendingIpRepository>,
    ip_pools: Arc<dyn IpPoolRepository>,
    settings: Arc<dyn SettingRepository>,
    dkim: Arc<dyn DkimSigner>,
    dns: Arc<dyn DnsInspector>,
    hasher: Arc<dyn PasswordHasher>,
    composer: Arc<dyn MimeComposer>,
    transport: Arc<dyn MailTransport>,
}

impl ServerMailService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        server_domains: Arc<dyn ServerDomainRepository>,
        accounts: Arc<dyn ServerMailAccountRepository>,
        logs: Arc<dyn ServerMailLogRepository>,
        servers: Arc<dyn ServerRepository>,
        sending_ips: Arc<dyn SendingIpRepository>,
        ip_pools: Arc<dyn IpPoolRepository>,
        settings: Arc<dyn SettingRepository>,
        dkim: Arc<dyn DkimSigner>,
        dns: Arc<dyn DnsInspector>,
        hasher: Arc<dyn PasswordHasher>,
        composer: Arc<dyn MimeComposer>,
        transport: Arc<dyn MailTransport>,
    ) -> Self {
        Self {
            server_domains,
            accounts,
            logs,
            servers,
            sending_ips,
            ip_pools,
            settings,
            dkim,
            dns,
            hasher,
            composer,
            transport,
        }
    }

    pub async fn get_server_domain_with_records(
        &self,
    ) -> Result<(Option<ServerDomain>, Vec<ServerDomainDnsRecord>), AppError> {
        let Some(domain) = self.server_domains.get_active().await? else {
            return Ok((None, Vec::new()));
        };
        let records = self
            .server_domains
            .list_dns_records(domain.id, TrashFilter::ActiveOnly)
            .await?;
        Ok((Some(domain), records))
    }

    pub async fn provision_server_domain(
        &self,
        domain: &str,
        mail_hostname: &str,
        ipv4: &str,
        ipv6: Option<&str>,
    ) -> Result<(ServerDomain, Vec<ServerDomainDnsRecord>), AppError> {
        let normalized_domain = domain.trim().trim_end_matches('.').to_lowercase();
        let selector = "smtpilot1";
        let now = Utc::now();

        let bimi_logo_url = format!("https://{normalized_domain}/bimi-logo.svg");
        let server_domain = if let Some(mut existing) = self.server_domains.get_active().await? {
            let domain_changed = existing.domain != normalized_domain;
            let meta_needs_bimi = existing.meta.get("bimiLogoUrl").and_then(|v| v.as_str())
                != Some(bimi_logo_url.as_str());
            if domain_changed || meta_needs_bimi {
                if domain_changed {
                    existing.domain = normalized_domain.clone();
                    existing.mx_verified = false;
                    existing.spf_verified = false;
                    existing.dkim_verified = false;
                    existing.dmarc_verified = false;
                    existing.dns_status = DomainDnsStatus::Pending;
                    existing.last_dns_checked_at = None;
                }
                if let Some(obj) = existing.meta.as_object_mut() {
                    obj.insert("role".to_string(), json!("server_domain"));
                    obj.insert("bimiLogoUrl".to_string(), json!(bimi_logo_url));
                } else {
                    existing.meta = json!({
                        "role": "server_domain",
                        "bimiLogoUrl": bimi_logo_url,
                    });
                }
                existing.updated_at = now;
                self.server_domains.save_domain(existing).await?
            } else {
                existing
            }
        } else {
            let dkim_pair = self.dkim.generate_key_pair()?;
            let created = ServerDomain {
                id: Uuid::new_v4(),
                domain: normalized_domain.clone(),
                ssl_status: ServerSslStatus::Pending,
                privkey_path: None,
                fullchain_path: None,
                dkim_selector: Some(selector.to_string()),
                dkim_public_key: Some(dkim_pair.public_key_dns_txt),
                dkim_private_key: Some(dkim_pair.private_key_pem),
                mx_verified: false,
                spf_verified: false,
                dkim_verified: false,
                dmarc_verified: false,
                dns_status: DomainDnsStatus::Pending,
                last_dns_checked_at: None,
                status: ManagedDomainStatus::Active,
                admin_permit: true,
                meta: json!({
                    "role": "server_domain",
                    "bimiLogoUrl": bimi_logo_url,
                }),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            };
            self.server_domains.save_domain(created).await?
        };

        let dkim_pub = match server_domain.dkim_public_key.clone() {
            Some(pub_key) => pub_key,
            None => self.dkim.generate_key_pair()?.public_key_dns_txt,
        };
        let effective_selector = server_domain
            .dkim_selector
            .as_deref()
            .unwrap_or(selector);

        let mut domain_records = vec![
            DomainDnsRecord {
                id: Uuid::new_v4(),
                domain_id: server_domain.id,
                record_type: DnsRecordType::A,
                name: normalized_domain.clone(),
                value: Some(ipv4.to_string()),
                ttl: Some(3600),
                priority: None,
                purpose: Some("panel_root_a".to_string()),
                verification_status: DnsRecordVerificationStatus::Pending,
                verified_at: None,
                last_checked_at: None,
                is_proxied: false,
                provider_record_id: None,
                meta: json!({}),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
            DomainDnsRecord {
                id: Uuid::new_v4(),
                domain_id: server_domain.id,
                record_type: DnsRecordType::A,
                name: mail_hostname.to_string(),
                value: Some(ipv4.to_string()),
                ttl: Some(3600),
                priority: None,
                purpose: Some("mail_host_a".to_string()),
                verification_status: DnsRecordVerificationStatus::Pending,
                verified_at: None,
                last_checked_at: None,
                is_proxied: false,
                provider_record_id: None,
                meta: json!({}),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
        ];
        append_panel_aaaa_records(
            &mut domain_records,
            server_domain.id,
            &normalized_domain,
            mail_hostname,
            ipv6,
            now,
        );

        let active_ips = self.sending_ips.list(None, TrashFilter::ActiveOnly).await?;
        domain_records.extend(build_mail_dns_records(
            server_domain.id,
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
        domain_records.push(DomainDnsRecord {
            id: Uuid::new_v4(),
            domain_id: server_domain.id,
            record_type: DnsRecordType::Txt,
            name: format!("default._bimi.{normalized_domain}"),
            value: Some(format!("v=BIMI1; l={bimi_logo_url}; a=;")),
            ttl: Some(3600),
            priority: None,
            purpose: Some("bimi".to_string()),
            verification_status: DnsRecordVerificationStatus::Pending,
            verified_at: None,
            last_checked_at: None,
            is_proxied: false,
            provider_record_id: None,
            meta: json!({}),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        });

        let records: Vec<ServerDomainDnsRecord> = domain_records
            .into_iter()
            .map(|r| ServerDomainDnsRecord {
                id: r.id,
                server_domain_id: server_domain.id,
                record_type: r.record_type,
                name: r.name,
                value: r.value.unwrap_or_default(),
                ttl: r.ttl.unwrap_or(3600),
                priority: r.priority,
                purpose: r.purpose,
                verification_status: r.verification_status,
                verified_at: r.verified_at,
                last_checked_at: r.last_checked_at,
                is_proxied: r.is_proxied,
                provider_record_id: r.provider_record_id,
                meta: r.meta,
                created_at: r.created_at,
                updated_at: r.updated_at,
                deleted_at: r.deleted_at,
            })
            .collect();

        let saved = self
            .server_domains
            .replace_dns_records(server_domain.id, records)
            .await?;
        Ok((server_domain, saved))
    }

    pub async fn verify_server_domain_dns(&self) -> Result<VerifyServerDomainDnsResult, AppError> {
        let mut server_domain = self
            .server_domains
            .get_active()
            .await?
            .ok_or_else(|| AppError::NotFound("ServerDomain".to_string()))?;
        let records = self
            .server_domains
            .list_dns_records(server_domain.id, TrashFilter::ActiveOnly)
            .await?;

        let now = Utc::now();
        let mut updated_records = Vec::with_capacity(records.len());
        let mut verified_count = 0usize;
        let mut mx_ok = false;
        let mut spf_ok = false;
        let mut dkim_ok = false;
        let mut dmarc_ok = false;

        for mut rec in records {
            let observed = self
                .dns
                .query_records(&rec.name, rec.record_type.as_str())
                .await;
            let as_domain_rec = DomainDnsRecord {
                id: rec.id,
                domain_id: rec.server_domain_id,
                record_type: rec.record_type.clone(),
                name: rec.name.clone(),
                value: Some(rec.value.clone()),
                ttl: Some(rec.ttl),
                priority: rec.priority,
                purpose: rec.purpose.clone(),
                verification_status: rec.verification_status.clone(),
                verified_at: rec.verified_at,
                last_checked_at: rec.last_checked_at,
                is_proxied: rec.is_proxied,
                provider_record_id: rec.provider_record_id.clone(),
                meta: rec.meta.clone(),
                created_at: rec.created_at,
                updated_at: rec.updated_at,
                deleted_at: rec.deleted_at,
            };
            let matched = dns_record_matches(&as_domain_rec, &observed);
            rec.last_checked_at = Some(now);
            rec.updated_at = now;
            if matched {
                rec.verification_status = DnsRecordVerificationStatus::Verified;
                if rec.verified_at.is_none() {
                    rec.verified_at = Some(now);
                }
                verified_count += 1;
                match rec.purpose.as_deref() {
                    Some("mx") => mx_ok = true,
                    Some("spf") => spf_ok = true,
                    Some("dkim") => dkim_ok = true,
                    Some("dmarc") => dmarc_ok = true,
                    _ => {}
                }
            } else {
                rec.verification_status = DnsRecordVerificationStatus::Failed;
            }
            let mut meta_obj = rec.meta.as_object().cloned().unwrap_or_default();
            meta_obj.insert("lastObserved".to_string(), json!(observed));
            rec.meta = serde_json::Value::Object(meta_obj);
            updated_records.push(self.server_domains.save_dns_record(rec).await?);
        }

        let total_count = updated_records.len();
        server_domain.mx_verified = mx_ok;
        server_domain.spf_verified = spf_ok;
        server_domain.dkim_verified = dkim_ok;
        server_domain.dmarc_verified = dmarc_ok;
        server_domain.last_dns_checked_at = Some(now);
        server_domain.dns_status = if total_count > 0 && verified_count == total_count {
            DomainDnsStatus::Verified
        } else if verified_count > 0 {
            DomainDnsStatus::Partial
        } else {
            DomainDnsStatus::Pending
        };
        server_domain.updated_at = now;
        let saved_domain = self.server_domains.save_domain(server_domain).await?;

        Ok(VerifyServerDomainDnsResult {
            server_domain: saved_domain,
            dns_records: updated_records,
            verified_count,
            total_count,
        })
    }

    pub async fn force_mark_all_dns_verified(&self) -> Result<ServerDomain, AppError> {
        let mut server_domain = self
            .server_domains
            .get_active()
            .await?
            .ok_or_else(|| AppError::NotFound("ServerDomain".to_string()))?;
        let now = Utc::now();
        let records = self
            .server_domains
            .list_dns_records(server_domain.id, TrashFilter::ActiveOnly)
            .await?;

        for mut rec in records {
            rec.verification_status = DnsRecordVerificationStatus::Verified;
            if rec.verified_at.is_none() {
                rec.verified_at = Some(now);
            }
            rec.last_checked_at = Some(now);
            rec.updated_at = now;
            let _ = self.server_domains.save_dns_record(rec).await?;
        }

        server_domain.mx_verified = true;
        server_domain.spf_verified = true;
        server_domain.dkim_verified = true;
        server_domain.dmarc_verified = true;
        server_domain.dns_status = DomainDnsStatus::Verified;
        server_domain.last_dns_checked_at = Some(now);
        server_domain.updated_at = now;
        self.server_domains.save_domain(server_domain).await
    }

    pub async fn sync_server_domain_ssl(
        &self,
        ssl_status: ServerSslStatus,
        privkey_path: Option<String>,
        fullchain_path: Option<String>,
    ) -> Result<(), AppError> {
        let Some(mut domain) = self.server_domains.get_active().await? else {
            return Ok(());
        };
        domain.ssl_status = ssl_status;
        domain.privkey_path = privkey_path;
        domain.fullchain_path = fullchain_path;
        domain.updated_at = Utc::now();
        let _ = self.server_domains.save_domain(domain).await?;
        Ok(())
    }

    pub async fn ensure_default_noreply_account(
        &self,
        server_domain: &ServerDomain,
    ) -> Result<ServerMailAccount, AppError> {
        let email = format!("noreply@{}", server_domain.domain);
        if let Some(existing) = self.accounts.find_active_by_email(&email).await? {
            return Ok(existing);
        }
        let password_hash = self.hasher.hash_password("123456")?;
        let now = Utc::now();
        self.accounts
            .save(ServerMailAccount {
                id: Uuid::new_v4(),
                server_domain_id: server_domain.id,
                local_part: "noreply".to_string(),
                email,
                display_name: Some("SMTPilot".to_string()),
                password_hash,
                accept_replies: false,
                status: MailAccountStatus::Active,
                last_login_at: None,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await
    }

    pub async fn list_accounts(&self) -> Result<Vec<ServerMailAccount>, AppError> {
        let domain_id = self.server_domains.get_active().await?.map(|d| d.id);
        self.accounts.list(domain_id, TrashFilter::ActiveOnly).await
    }

    pub async fn create_account(
        &self,
        dto: CreateServerMailAccountDto,
    ) -> Result<ServerMailAccount, AppError> {
        let server_domain = self
            .server_domains
            .get_active()
            .await?
            .ok_or_else(|| AppError::validation_single("domain", "Server domain is not configured."))?;
        let local_part = dto.local_part.trim().to_lowercase();
        if local_part.is_empty()
            || local_part.contains('@')
            || local_part.contains(char::is_whitespace)
            || local_part.contains("..")
        {
            return Err(AppError::validation_single(
                "localPart",
                "Local part must be a valid email username (without @).",
            ));
        }
        if dto.password.len() < 6 {
            return Err(AppError::validation_single(
                "password",
                "Password must be at least 6 characters.",
            ));
        }

        let email = format!("{}@{}", local_part, server_domain.domain);
        if self.accounts.find_active_by_email(&email).await?.is_some() {
            return Err(AppError::validation_single(
                "localPart",
                "A server mailbox with this address already exists.",
            ));
        }

        let password_hash = self.hasher.hash_password(&dto.password)?;
        let display_name = dto
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let now = Utc::now();
        self.accounts
            .save(ServerMailAccount {
                id: Uuid::new_v4(),
                server_domain_id: server_domain.id,
                local_part,
                email,
                display_name,
                password_hash,
                accept_replies: dto.accept_replies,
                status: MailAccountStatus::Active,
                last_login_at: None,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await
    }

    pub async fn update_account(
        &self,
        id: Uuid,
        dto: UpdateServerMailAccountDto,
    ) -> Result<ServerMailAccount, AppError> {
        let mut account = self
            .accounts
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("ServerMailAccount".to_string()))?;

        let mut errors: BTreeMap<String, Vec<String>> = BTreeMap::new();
        validate_not_null_when_specified(&dto.password, "password", &mut errors);
        validate_not_null_when_specified(&dto.accept_replies, "acceptReplies", &mut errors);
        validate_not_null_when_specified(&dto.status, "status", &mut errors);
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        let mut changed = false;
        let normalized_display = match dto.display_name {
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
        changed |= apply_nullable(&mut account.display_name, &normalized_display);

        if let PatchField::Value(raw_password) = dto.password {
            if raw_password.len() < 6 {
                return Err(AppError::validation_single(
                    "password",
                    "Password must be at least 6 characters.",
                ));
            }
            account.password_hash = self.hasher.hash_password(&raw_password)?;
            changed = true;
        }
        changed |= apply_required(&mut account.accept_replies, &dto.accept_replies);
        changed |= apply_required(&mut account.status, &dto.status);

        if !changed {
            return Ok(account);
        }

        account.updated_at = Utc::now();
        self.accounts.save(account).await
    }

    pub async fn delete_account(&self, id: Uuid) -> Result<(), AppError> {
        let deleted = self.accounts.soft_delete(id).await?;
        if !deleted {
            return Err(AppError::NotFound("ServerMailAccount".to_string()));
        }
        Ok(())
    }

    pub async fn list_logs(
        &self,
        server_mail_account_id: Option<Uuid>,
    ) -> Result<Vec<ServerMailLog>, AppError> {
        self.logs
            .list(server_mail_account_id, TrashFilter::ActiveOnly)
            .await
    }

    pub async fn send_server_mail(
        &self,
        dto: SendServerMailDto,
    ) -> Result<ServerMailSendResult, AppError> {
        let account = self
            .accounts
            .find_by_id(dto.server_mail_account_id)
            .await?
            .ok_or_else(|| AppError::NotFound("ServerMailAccount".to_string()))?;

        if account.status != MailAccountStatus::Active {
            return Err(AppError::validation_single(
                "serverMailAccountId",
                "Server mail account is suspended.",
            ));
        }
        let server_domain = self
            .server_domains
            .get_active()
            .await?
            .ok_or_else(|| AppError::NotFound("ServerDomain".to_string()))?;

        let to_email = dto.to_email.trim().to_lowercase();
        if !to_email.contains('@') || to_email.contains(char::is_whitespace) {
            return Err(AppError::validation_single(
                "toEmail",
                "A valid recipient email address is required.",
            ));
        }
        let subject = dto.subject.trim().to_string();
        if subject.is_empty() {
            return Err(AppError::validation_single(
                "subject",
                "Email subject is required.",
            ));
        }

        let message_id = format!("<{}@{}>", Uuid::new_v4(), server_domain.domain);
        let composed = self.composer.compose(&MimeComposeInput {
            from_name: account.display_name.clone(),
            from_email: account.email.clone(),
            to_email: to_email.clone(),
            subject: subject.clone(),
            html_body: dto.html_body.clone(),
            text_body: dto.text_body.clone(),
            unsubscribe_url: None,
            message_id: message_id.clone(),
            attachments: Vec::new(),
            accept_replies: account.accept_replies,
        })?;

        let (signed_rfc822, dkim_signed) = match (
            server_domain.dkim_selector.as_deref(),
            server_domain.dkim_private_key.as_deref(),
        ) {
            (Some(selector), Some(priv_key)) if !priv_key.trim().is_empty() => {
                let signed = self.dkim.sign_message(
                    &composed.raw_rfc822,
                    &server_domain.domain,
                    selector,
                    priv_key,
                )?;
                (signed, true)
            }
            _ => (composed.raw_rfc822, false),
        };

        let server_row = self.servers.get_active().await.ok().flatten();
        let all_ips = self.sending_ips.list(None, TrashFilter::ActiveOnly).await?;
        let mut selected_ip = None;
        if let Ok(pools) = self.ip_pools.list(TrashFilter::ActiveOnly).await {
            if let Some(otp_pool) = pools.into_iter().find(|p| p.name == "otp-pool") {
                selected_ip = all_ips.into_iter().find(|ip| {
                    ip.ip_pool_id == otp_pool.id
                        && matches!(ip.status, IpStatus::Active | IpStatus::WarmingUp)
                        && ip.blacklist_hits.is_empty()
                });
            }
        }
        let source_ip = selected_ip
            .as_ref()
            .map(|i| i.ip_address.clone())
            .or_else(|| server_row.as_ref().and_then(|s| s.ipv4.clone()))
            .unwrap_or_else(|| "127.0.0.1".to_string());
        let ehlo_hostname = selected_ip
            .as_ref()
            .map(|i| i.ehlo_hostname.clone())
            .or_else(|| server_row.as_ref().and_then(|s| s.mail_hostname.clone()))
            .or_else(|| {
                self.settings
                    .find_active_by_key("dns.mail_hostname")
                    .now_or_never_unused()
            })
            .unwrap_or_else(|| format!("mail.{}", server_domain.domain));

        let dispatch = self
            .transport
            .send(DispatchPayload {
                source_ip,
                ehlo_hostname,
                from_email: account.email.clone(),
                to_email: to_email.clone(),
                signed_rfc822,
            })
            .await?;

        if let Some(mut ip) = selected_ip {
            ip.sent_today += 1;
            ip.updated_at = Utc::now();
            let _ = self.sending_ips.save(ip).await;
        }

        let status = if !dispatch.delivered {
            MailLogStatus::Failed
        } else if dispatch.dry_run {
            MailLogStatus::DryRun
        } else {
            MailLogStatus::Delivered
        };

        let now = Utc::now();
        let log = self
            .logs
            .save(ServerMailLog {
                id: Uuid::new_v4(),
                server_mail_account_id: account.id,
                server_domain_id: server_domain.id,
                from_email: account.email,
                to_email,
                subject,
                body_text: dto.text_body,
                body_html: dto.html_body,
                message_id,
                dkim_signed,
                status,
                smtp_response: Some(dispatch.smtp_response),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await?;

        Ok(ServerMailSendResult {
            log,
            accepted: dispatch.delivered,
            dry_run: dispatch.dry_run,
        })
    }

    pub async fn send_system_email(
        &self,
        to_email: &str,
        subject: &str,
        html_body: Option<String>,
        text_body: Option<String>,
    ) -> Result<Option<ServerMailSendResult>, AppError> {
        let Some(server_domain) = self.server_domains.get_active().await? else {
            return Ok(None);
        };
        let noreply_email = format!("noreply@{}", server_domain.domain);
        let account = match self.accounts.find_active_by_email(&noreply_email).await? {
            Some(acc) if acc.status == MailAccountStatus::Active => Some(acc),
            _ => self
                .accounts
                .list(Some(server_domain.id), TrashFilter::ActiveOnly)
                .await?
                .into_iter()
                .find(|a| a.status == MailAccountStatus::Active),
        };
        let Some(account) = account else {
            return Ok(None);
        };

        let result = self
            .send_server_mail(SendServerMailDto {
                server_mail_account_id: account.id,
                to_email: to_email.to_string(),
                subject: subject.to_string(),
                html_body,
                text_body,
            })
            .await?;
        Ok(Some(result))
    }
}

trait UnusedSyncHelper {
    fn now_or_never_unused(self) -> Option<String>;
}
impl<T> UnusedSyncHelper for T {
    fn now_or_never_unused(self) -> Option<String> {
        None
    }
}
