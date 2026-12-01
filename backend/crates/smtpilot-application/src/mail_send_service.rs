use std::sync::Arc;

use chrono::Utc;
use serde::Serialize;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, DispatchPayload, DkimSigner, DomainDnsStatus, MailAccountRepository,
    MailAccountStatus, MailLog, MailLogRepository, MailLogStatus, MailTransport,
    ManagedDomainRepository, MimeComposeInput, MimeComposer, SettingRepository, TrashFilter,
};

use crate::dtos::SendMailboxEmailDto;

#[derive(Debug, Default, Clone)]
pub struct MailLogListFilter {
    pub from_email: Option<String>,
    pub to_email: Option<String>,
    pub status: Option<String>,
    pub mail_account_id: Option<Uuid>,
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
    composer: Arc<dyn MimeComposer>,
    dkim: Arc<dyn DkimSigner>,
    transport: Arc<dyn MailTransport>,
}

impl MailSendService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        mail_logs: Arc<dyn MailLogRepository>,
        mail_accounts: Arc<dyn MailAccountRepository>,
        managed_domains: Arc<dyn ManagedDomainRepository>,
        settings: Arc<dyn SettingRepository>,
        composer: Arc<dyn MimeComposer>,
        dkim: Arc<dyn DkimSigner>,
        transport: Arc<dyn MailTransport>,
    ) -> Self {
        Self {
            mail_logs,
            mail_accounts,
            managed_domains,
            settings,
            composer,
            dkim,
            transport,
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

        if account.status != MailAccountStatus::Active {
            return Err(AppError::validation_single(
                "mailAccountId",
                "Mail account is suspended.",
            ));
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

        let sent_today = self.mail_logs.count_sent_today(account.id).await?;
        if sent_today >= i64::from(account.daily_send_limit) {
            return Err(AppError::validation_single(
                "mailAccountId",
                format!(
                    "Daily send limit ({}) reached for {}.",
                    account.daily_send_limit, account.email
                ),
            ));
        }

        let message_id = format!("<{}@{}>", Uuid::new_v4(), domain.domain);
        let composed = self.composer.compose(&MimeComposeInput {
            from_name: account.display_name.clone(),
            from_email: account.email.clone(),
            to_email: to_email.clone(),
            subject: subject.clone(),
            html_body: dto.html_body.clone(),
            text_body: dto.text_body.clone(),
            unsubscribe_url: dto.unsubscribe_url.clone(),
            message_id: message_id.clone(),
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

        let source_ip = self
            .settings
            .find_active_by_key("dns.server_ipv4")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "127.0.0.1".to_string());

        let ehlo_hostname = self
            .settings
            .find_active_by_key("dns.mail_hostname")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("mail.{}", domain.domain));

        let dispatch = self
            .transport
            .send(DispatchPayload {
                source_ip,
                ehlo_hostname,
                from_email: account.email.clone(),
                to_email: to_email.clone(),
                signed_rfc822: signed_rfc822.clone(),
            })
            .await?;

        let status = if !dispatch.delivered {
            MailLogStatus::Failed
        } else if dispatch.dry_run {
            MailLogStatus::DryRun
        } else {
            MailLogStatus::Delivered
        };

        let now = Utc::now();
        let log = MailLog {
            id: Uuid::new_v4(),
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
}
