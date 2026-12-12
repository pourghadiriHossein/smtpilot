use std::collections::HashMap;
use std::sync::Arc;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::Utc;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use smtpilot_domain::{
    build_storage_key, sanitize_storage_filename, AppError, DispatchPayload, DkimSigner,
    DomainDnsStatus, EmailAttachmentInput, IpPoolRepository, IpStatus, MailAccountRepository,
    MailAccountStatus, MailLog, MailLogRepository, MailLogStatus, MailLogWithStorage,
    MailTransport, ManagedDomainRepository, Media, MediaOwnerScope, MediaRepository,
    MimeComposeInput, MimeComposer, ObjectStorage, ObjectUploadInput, SendingIp,
    SendingIpRepository, ServerRepository, SettingRepository, StreamType, SuppressionRepository,
    TrashFilter,
};

use crate::asset_service::AssetService;
use crate::dtos::SendMailboxEmailDto;

#[derive(Debug, Default, Clone)]
pub struct MailLogListFilter {
    pub from_email: Option<String>,
    pub to_email: Option<String>,
    pub status: Option<String>,
    pub mail_account_id: Option<Uuid>,
    pub has_attachments: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailSendResult {
    pub mail_log: MailLog,
    pub raw_rfc822: String,
}

pub struct MailSendService {
    mail_logs: Arc<dyn MailLogRepository>,
    mail_accounts: Arc<dyn MailAccountRepository>,
    managed_domains: Arc<dyn ManagedDomainRepository>,
    settings: Arc<dyn SettingRepository>,
    suppressions: Arc<dyn SuppressionRepository>,
    ip_pools: Arc<dyn IpPoolRepository>,
    sending_ips: Arc<dyn SendingIpRepository>,
    composer: Arc<dyn MimeComposer>,
    dkim: Arc<dyn DkimSigner>,
    transport: Arc<dyn MailTransport>,
    object_storage: Arc<dyn ObjectStorage>,
    servers: Arc<dyn ServerRepository>,
    media_repo: Arc<dyn MediaRepository>,
    asset: Arc<AssetService>,
}

impl MailSendService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        mail_logs: Arc<dyn MailLogRepository>,
        mail_accounts: Arc<dyn MailAccountRepository>,
        managed_domains: Arc<dyn ManagedDomainRepository>,
        settings: Arc<dyn SettingRepository>,
        suppressions: Arc<dyn SuppressionRepository>,
        ip_pools: Arc<dyn IpPoolRepository>,
        sending_ips: Arc<dyn SendingIpRepository>,
        composer: Arc<dyn MimeComposer>,
        dkim: Arc<dyn DkimSigner>,
        transport: Arc<dyn MailTransport>,
        object_storage: Arc<dyn ObjectStorage>,
        servers: Arc<dyn ServerRepository>,
        media_repo: Arc<dyn MediaRepository>,
        asset: Arc<AssetService>,
    ) -> Self {
        Self {
            mail_logs,
            mail_accounts,
            managed_domains,
            settings,
            suppressions,
            ip_pools,
            sending_ips,
            composer,
            dkim,
            transport,
            object_storage,
            servers,
            media_repo,
            asset,
        }
    }

    pub async fn list(
        &self,
        owner_user_id: Option<Uuid>,
        trash: TrashFilter,
        filter: &MailLogListFilter,
    ) -> Result<Vec<MailLog>, AppError> {
        let from_needle = filter
            .from_email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);
        let to_needle = filter
            .to_email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);
        let status_needle = filter
            .status
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);

        let items = self
            .mail_logs
            .list(owner_user_id, filter.mail_account_id, trash)
            .await?;

        Ok(items
            .into_iter()
            .filter(|log| {
                if let Some(ref q) = from_needle {
                    if !log.from_email.to_lowercase().contains(q) {
                        return false;
                    }
                }
                if let Some(ref q) = to_needle {
                    if !log.to_email.to_lowercase().contains(q) {
                        return false;
                    }
                }
                if let Some(ref q) = status_needle {
                    if !log.status.as_str().to_lowercase().contains(q) {
                        return false;
                    }
                }
                true
            })
            .collect())
    }

    pub async fn list_with_storage(
        &self,
        owner_user_id: Option<Uuid>,
        trash: TrashFilter,
        filter: &MailLogListFilter,
    ) -> Result<Vec<MailLogWithStorage>, AppError> {
        let logs = self.list(owner_user_id, trash, filter).await?;
        let media_items = match owner_user_id {
            Some(uid) => self.media_repo.list_active_by_user(uid).await?,
            None => self.media_repo.list_active().await?,
        };

        let mut stats_by_log: HashMap<Uuid, (i64, usize)> = HashMap::new();
        for m in media_items {
            if let Some(log_id) = m.mail_log_id {
                let entry = stats_by_log.entry(log_id).or_insert((0, 0));
                entry.0 = entry.0.saturating_add(m.size);
                entry.1 += 1;
            }
        }

        let mut enriched: Vec<MailLogWithStorage> = logs
            .into_iter()
            .filter_map(|log| {
                let (storage_bytes, attachment_media_count) =
                    stats_by_log.get(&log.id).copied().unwrap_or((0, 0));
                if filter.has_attachments == Some(true) && attachment_media_count == 0 {
                    return None;
                }
                if filter.has_attachments == Some(false) && attachment_media_count > 0 {
                    return None;
                }
                Some(MailLogWithStorage {
                    log,
                    storage_bytes,
                    attachment_media_count,
                })
            })
            .collect();

        if filter.has_attachments == Some(true) {
            enriched.sort_by(|a, b| {
                b.storage_bytes
                    .cmp(&a.storage_bytes)
                    .then_with(|| b.log.created_at.cmp(&a.log.created_at))
            });
        }

        Ok(enriched)
    }

    pub async fn get_by_id(
        &self,
        owner_user_id: Option<Uuid>,
        id: Uuid,
    ) -> Result<MailLog, AppError> {
        let log = self
            .mail_logs
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("MailLog".to_string()))?;

        if let Some(uid) = owner_user_id {
            if log.user_id != uid {
                return Err(AppError::NotFound("MailLog".to_string()));
            }
        }
        Ok(log)
    }

    pub async fn delete(
        &self,
        owner_user_id: Option<Uuid>,
        id: Uuid,
    ) -> Result<(), AppError> {
        let _ = self.get_by_id(owner_user_id, id).await?;
        if !self.mail_logs.soft_delete(id).await? {
            return Err(AppError::NotFound("MailLog".to_string()));
        }
        let _ = self.media_repo.soft_delete_by_mail_log_id(id).await?;
        Ok(())
    }

    pub async fn send(
        &self,
        owner_user_id: Option<Uuid>,
        dto: SendMailboxEmailDto,
    ) -> Result<MailSendResult, AppError> {
        let to_email = dto.to_email.trim().to_lowercase();
        if to_email.is_empty() || !to_email.contains('@') || !to_email.contains('.') {
            return Err(AppError::validation_single(
                "toEmail",
                "Please provide a valid recipient email address.",
            ));
        }

        let subject = dto.subject.trim().to_string();
        if subject.is_empty() {
            return Err(AppError::validation_single(
                "subject",
                "Subject is required.",
            ));
        }

        let has_html = dto
            .html_body
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        let has_text = dto
            .text_body
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        if !has_html && !has_text {
            return Err(AppError::validation_single(
                "htmlBody",
                "Either htmlBody or textBody is required.",
            ));
        }

        let account = self
            .mail_accounts
            .find_by_id(dto.mail_account_id)
            .await?
            .ok_or_else(|| AppError::NotFound("MailAccount".to_string()))?;

        if let Some(uid) = owner_user_id {
            if account.user_id != uid {
                return Err(AppError::NotFound("MailAccount".to_string()));
            }
        }

        match account.status {
            MailAccountStatus::Active => {}
            MailAccountStatus::Inactive => {
                return Err(AppError::validation_single(
                    "mailAccountId",
                    "Mail account is inactive.",
                ));
            }
            MailAccountStatus::Suspended => {
                return Err(AppError::validation_single(
                    "mailAccountId",
                    "Mail account is suspended.",
                ));
            }
        }

        let domain = self
            .managed_domains
            .find_domain_by_id(account.domain_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Domain".to_string()))?;

        if !domain.admin_permit || domain.dns_status != DomainDnsStatus::Verified {
            return Err(AppError::validation_single(
                "mailAccountId",
                "Sending domain must have admin permit and verified DNS records.",
            ));
        }

        if self.suppressions.is_suppressed(&to_email).await? {
            return Err(AppError::validation_single(
                "toEmail",
                format!("Recipient '{}' is on the suppression list.", to_email),
            ));
        }

        let mail_log_id = Uuid::new_v4();
        let decoded_attachments = decode_and_validate_attachments(&dto.attachments)?;
        let total_attachment_bytes: usize = decoded_attachments.iter().map(|a| a.content.len()).sum();

        let mut final_html_body = dto.html_body.clone();
        let mut final_text_body = dto.text_body.clone();
        let mime_attachments = if total_attachment_bytes > MAX_INLINE_ATTACHMENT_BYTES {
            self.asset
                .ensure_attachment_wallet_capacity(account.user_id)
                .await?;
            if !self.object_storage.is_configured().await {
                return Err(AppError::validation_single(
                    "attachments",
                    "Attachments exceed 15 MB. Configure S3 storage in Settings -> Mail to offload large files as download links.",
                ));
            }
            let mut uploaded_links = Vec::with_capacity(decoded_attachments.len());
            for att in decoded_attachments {
                let media_id = Uuid::new_v4();
                let safe_name = sanitize_storage_filename(&att.filename);
                let obj_key = build_storage_key("message", &format!("{}_{}", media_id, safe_name));
                let checksum: String = Sha256::digest(&att.content)
                    .iter()
                    .map(|b| format!("{:02x}", b))
                    .collect();
                let size = att.content.len() as i64;
                let ext = att
                    .filename
                    .rsplit('.')
                    .next()
                    .filter(|e| !e.is_empty() && *e != att.filename)
                    .map(|e| e.to_lowercase());
                let uploaded = self
                    .object_storage
                    .upload_object(
                        ObjectUploadInput {
                            key: obj_key.clone(),
                            content_type: att.content_type.clone(),
                            data: att.content,
                        },
                        false,
                        604_800,
                    )
                    .await?;
                let now = Utc::now();
                let _ = self
                    .media_repo
                    .save(Media {
                        id: media_id,
                        disk: "s3".to_string(),
                        object_key: obj_key,
                        original_name: att.filename.clone(),
                        extension: ext,
                        mime_type: att.content_type,
                        size,
                        checksum,
                        owner_scope: MediaOwnerScope::User,
                        user_id: Some(account.user_id),
                        mail_account_id: Some(account.id),
                        server_mail_account_id: None,
                        mail_log_id: Some(mail_log_id),
                        purpose: "email_attachment".to_string(),
                        is_billable: true,
                        meta: json!({
                            "purpose": "email_attachment",
                            "mailAccountId": account.id,
                            "mailLogId": mail_log_id
                        }),
                        created_at: now,
                        updated_at: now,
                        deleted_at: None,
                    })
                    .await?;
                uploaded_links.push((att.filename, uploaded.url));
            }
            let html_links = uploaded_links
                .iter()
                .map(|(name, url)| {
                    format!(
                        "<li><a href=\"{url}\" target=\"_blank\" rel=\"noopener noreferrer\">{name}</a></li>"
                    )
                })
                .collect::<Vec<_>>()
                .join("");
            let text_links = uploaded_links
                .iter()
                .map(|(name, url)| format!("- {name}: {url}"))
                .collect::<Vec<_>>()
                .join("\n");
            let html_block = format!(
                "<hr style=\"margin:16px 0;border:none;border-top:1px solid #e2e8f0\"/><p><strong>Attachments (S3):</strong></p><ul>{html_links}</ul>"
            );
            final_html_body = Some(match final_html_body {
                Some(h) if !h.trim().is_empty() => format!("{h}{html_block}"),
                _ => html_block,
            });
            final_text_body = Some(match final_text_body {
                Some(t) if !t.trim().is_empty() => format!("{t}\n\nAttachments:\n{text_links}"),
                _ => format!("Attachments:\n{text_links}"),
            });
            Vec::new()
        } else {
            decoded_attachments
        };

        let message_id = format!("<{}@{}>", Uuid::new_v4(), domain.domain);
        let composed = self.composer.compose(&MimeComposeInput {
            from_name: account.display_name.clone(),
            from_email: account.email.clone(),
            to_email: to_email.clone(),
            subject: subject.clone(),
            html_body: final_html_body,
            text_body: final_text_body,
            unsubscribe_url: dto.unsubscribe_url.clone(),
            message_id: message_id.clone(),
            attachments: mime_attachments,
            accept_replies: account.accept_replies,
        })?;

        let (signed_rfc822, dkim_signed) = match (
            domain.dkim_selector.as_deref(),
            domain.dkim_private_key.as_deref(),
        ) {
            (Some(selector), Some(priv_key)) if !priv_key.trim().is_empty() => {
                let signed = self.dkim.sign_message(
                    &composed.raw_rfc822,
                    &domain.domain,
                    selector,
                    priv_key,
                )?;
                (signed, true)
            }
            _ => (composed.raw_rfc822, false),
        };

        let mut selected_ip = self.select_ip_for_stream(dto.stream_type.clone()).await?;

        let (source_ip, ehlo_hostname) = if let Some(ref ip) = selected_ip {
            (ip.ip_address.clone(), ip.ehlo_hostname.clone())
        } else {
            let server_row = self.servers.get_active().await?;
            let fallback_ip = server_row
                .as_ref()
                .and_then(|s| s.ipv4.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let fallback_ip = match fallback_ip {
                Some(ip) => ip,
                None => self
                    .settings
                    .find_active_by_key("dns.server_ipv4")
                    .await?
                    .and_then(|s| s.value)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "127.0.0.1".to_string()),
            };

            let fallback_ehlo = server_row
                .as_ref()
                .and_then(|s| s.mail_hostname.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_lowercase());
            let fallback_ehlo = match fallback_ehlo {
                Some(ehlo) => ehlo,
                None => self
                    .settings
                    .find_active_by_key("dns.mail_hostname")
                    .await?
                    .and_then(|s| s.value)
                    .map(|s| s.trim().to_lowercase())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("mail.{}", domain.domain)),
            };

            (fallback_ip, fallback_ehlo)
        };

        let held_pilo = self
            .asset
            .hold_pilo_for_send(account.user_id, account.id, mail_log_id)
            .await?;

        let dispatch = match self
            .transport
            .send(DispatchPayload {
                source_ip,
                ehlo_hostname,
                from_email: account.email.clone(),
                to_email: to_email.clone(),
                signed_rfc822: signed_rfc822.clone(),
            })
            .await
        {
            Ok(d) => d,
            Err(err) => {
                if let Some(ref held) = held_pilo {
                    let _ = self.asset.refund_held_pilo(held.id, &err.to_string()).await;
                }
                return Err(err);
            }
        };

        if let Some(ref held) = held_pilo {
            if dispatch.delivered {
                let _ = self.asset.commit_held_pilo(held.id).await;
            } else {
                let _ = self
                    .asset
                    .refund_held_pilo(held.id, &dispatch.smtp_response)
                    .await;
            }
        }

        if let Some(mut ip) = selected_ip.take() {
            ip.sent_today += 1;
            ip.updated_at = Utc::now();
            self.sending_ips.save(ip).await?;
        }

        let status = if !dispatch.delivered {
            MailLogStatus::Failed
        } else if dispatch.dry_run {
            MailLogStatus::DryRun
        } else {
            MailLogStatus::Delivered
        };

        let now = Utc::now();
        let log = MailLog {
            id: mail_log_id,
            mail_account_id: account.id,
            domain_id: domain.id,
            user_id: account.user_id,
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
        };

        let saved_log = self.mail_logs.save(log).await?;
        Ok(MailSendResult {
            mail_log: saved_log,
            raw_rfc822: signed_rfc822,
        })
    }

    async fn select_ip_for_stream(
        &self,
        stream_type: Option<StreamType>,
    ) -> Result<Option<SendingIp>, AppError> {
        let Some(stream) = stream_type else {
            return Ok(None);
        };

        let pools = self.ip_pools.list(TrashFilter::ActiveOnly).await?;
        let matching_pools: Vec<_> = pools
            .into_iter()
            .filter(|p| p.stream_type == stream)
            .collect();

        if matching_pools.is_empty() {
            return Ok(None);
        }

        let mut candidates = Vec::new();
        for pool in matching_pools {
            let mut ips = self
                .sending_ips
                .list(Some(pool.id), TrashFilter::ActiveOnly)
                .await?;
            candidates.append(&mut ips);
        }

        if candidates.is_empty() {
            return Ok(None);
        }

        let healthy = candidates.into_iter().find(|ip| {
            matches!(ip.status, IpStatus::Active | IpStatus::WarmingUp)
                && ip.blacklist_hits.is_empty()
                && ip.sent_today < ip.daily_limit
        });

        match healthy {
            Some(ip) => Ok(Some(ip)),
            None => Err(AppError::QuotaExceeded(
                "No healthy sending IP with remaining warm-up capacity is available for this stream."
                    .to_string(),
            )),
        }
    }
}

const MAX_ATTACHMENT_COUNT: usize = 10;
const MAX_INLINE_ATTACHMENT_BYTES: usize = 15 * 1024 * 1024;
const MAX_TOTAL_ATTACHMENT_BYTES: usize = 50 * 1024 * 1024;

fn decode_and_validate_attachments(
    items: &[crate::dtos::EmailAttachmentDto],
) -> Result<Vec<EmailAttachmentInput>, AppError> {
    if items.len() > MAX_ATTACHMENT_COUNT {
        return Err(AppError::validation_single(
            "attachments",
            format!("At most {} attachments are allowed per email.", MAX_ATTACHMENT_COUNT),
        ));
    }

    let mut total_bytes: usize = 0;
    let mut out = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let filename: String = item
            .filename
            .trim()
            .chars()
            .filter(|c| !matches!(c, '/' | '\\' | '\r' | '\n' | '\0'))
            .collect();
        if filename.is_empty() {
            return Err(AppError::validation_single(
                "attachments",
                format!("Attachment #{} must have a valid filename.", idx + 1),
            ));
        }

        let b64 = item.content_base64.trim();
        let bytes = BASE64.decode(b64).map_err(|_| {
            AppError::validation_single(
                "attachments",
                format!("Attachment '{}' contains invalid base64 data.", filename),
            )
        })?;
        if bytes.is_empty() {
            return Err(AppError::validation_single(
                "attachments",
                format!("Attachment '{}' cannot be empty.", filename),
            ));
        }
        total_bytes = total_bytes.saturating_add(bytes.len());
        if total_bytes > MAX_TOTAL_ATTACHMENT_BYTES {
            return Err(AppError::validation_single(
                "attachments",
                "Total attachment size exceeds the 50 MB limit.",
            ));
        }

        let content_type = item
            .content_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("application/octet-stream")
            .to_string();

        out.push(EmailAttachmentInput {
            filename,
            content_type,
            content: bytes,
        });
    }

    Ok(out)
}
