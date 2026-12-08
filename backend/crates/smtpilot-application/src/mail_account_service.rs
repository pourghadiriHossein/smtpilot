use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::Utc;
use serde::Serialize;
use uuid::Uuid;

use smtpilot_domain::{
    apply_nullable, apply_required, validate_not_null_when_specified, AppError, DomainDnsStatus,
    MailAccount, MailAccountRepository, MailAccountStatus, ManagedDomainRepository,
    PasswordHasher, PatchField, SettingRepository, TrashFilter,
};

use crate::dtos::{CreateMailAccountDto, UpdateMailAccountDto};

#[derive(Debug, Default, Clone)]
pub struct MailAccountListFilter {
    pub email: Option<String>,
    pub domain_id: Option<Uuid>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailConnectionInfo {
    pub mail_host: String,
    pub smtp_port: u16,
    pub smtp_tls_port: u16,
    pub imap_port: u16,
    pub pop3_port: u16,
}

pub struct MailAccountService {
    mail_accounts: Arc<dyn MailAccountRepository>,
    managed_domains: Arc<dyn ManagedDomainRepository>,
    settings: Arc<dyn SettingRepository>,
    password_hasher: Arc<dyn PasswordHasher>,
}

impl MailAccountService {
    pub fn new(
        mail_accounts: Arc<dyn MailAccountRepository>,
        managed_domains: Arc<dyn ManagedDomainRepository>,
        settings: Arc<dyn SettingRepository>,
        password_hasher: Arc<dyn PasswordHasher>,
    ) -> Self {
        Self {
            mail_accounts,
            managed_domains,
            settings,
            password_hasher,
        }
    }

    pub async fn list(
        &self,
        owner_user_id: Option<Uuid>,
        trash: TrashFilter,
        filter: &MailAccountListFilter,
    ) -> Result<Vec<MailAccount>, AppError> {
        let email_needle = filter
            .email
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
            .mail_accounts
            .list(owner_user_id, filter.domain_id, trash)
            .await?;

        Ok(items
            .into_iter()
            .filter(|acc| {
                if let Some(ref q) = email_needle {
                    if !acc.email.to_lowercase().contains(q) {
                        return false;
                    }
                }
                if let Some(ref q) = status_needle {
                    if !acc.status.as_str().to_lowercase().contains(q) {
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
    ) -> Result<MailAccount, AppError> {
        let account = self
            .mail_accounts
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("MailAccount".to_string()))?;

        if let Some(uid) = owner_user_id {
            if account.user_id != uid {
                return Err(AppError::NotFound("MailAccount".to_string()));
            }
        }
        Ok(account)
    }

    pub async fn create(
        &self,
        owner_user_id: Option<Uuid>,
        dto: CreateMailAccountDto,
    ) -> Result<MailAccount, AppError> {
        let local_part = validate_local_part(&dto.local_part)?;
        if dto.password.len() < 6 {
            return Err(AppError::validation_single(
                "password",
                "Password must be at least 6 characters.",
            ));
        }

        let quota_mb = dto.quota_mb.unwrap_or(1024);
        if quota_mb <= 0 {
            return Err(AppError::validation_single(
                "quotaMb",
                "Quota must be greater than 0 MB.",
            ));
        }

        let daily_send_limit = dto.daily_send_limit.unwrap_or(500);
        if daily_send_limit <= 0 {
            return Err(AppError::validation_single(
                "dailySendLimit",
                "Daily send limit must be greater than 0.",
            ));
        }

        let domain = self
            .managed_domains
            .find_domain_by_id(dto.domain_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Domain".to_string()))?;

        if let Some(uid) = owner_user_id {
            if domain.user_id != uid {
                return Err(AppError::NotFound("Domain".to_string()));
            }
        }

        if !domain.admin_permit {
            return Err(AppError::validation_single(
                "domainId",
                "Domain does not have admin permit yet.",
            ));
        }

        if domain.dns_status != DomainDnsStatus::Verified {
            return Err(AppError::validation_single(
                "domainId",
                "Domain DNS records must be verified before creating mail accounts.",
            ));
        }

        let email = format!("{}@{}", local_part, domain.domain);
        if self
            .mail_accounts
            .find_active_by_email(&email)
            .await?
            .is_some()
        {
            return Err(AppError::validation_single(
                "localPart",
                "This email address already exists.",
            ));
        }

        let password_hash = self.password_hasher.hash_password(&dto.password)?;
        let display_name = dto
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let now = Utc::now();
        let account = MailAccount {
            id: Uuid::new_v4(),
            domain_id: domain.id,
            user_id: domain.user_id,
            local_part,
            email,
            display_name,
            password_hash,
            quota_mb,
            daily_send_limit,
            accept_replies: dto.accept_replies,
            status: MailAccountStatus::Active,
            last_login_at: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        self.mail_accounts.save(account).await
    }

    pub async fn update(
        &self,
        owner_user_id: Option<Uuid>,
        id: Uuid,
        dto: UpdateMailAccountDto,
    ) -> Result<MailAccount, AppError> {
        let mut account = self.get_by_id(owner_user_id, id).await?;

        let mut errors: BTreeMap<String, Vec<String>> = BTreeMap::new();
        validate_not_null_when_specified(&dto.password, "password", &mut errors);
        validate_not_null_when_specified(&dto.quota_mb, "quotaMb", &mut errors);
        validate_not_null_when_specified(&dto.daily_send_limit, "dailySendLimit", &mut errors);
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
        if apply_nullable(&mut account.display_name, &normalized_display) {
            changed = true;
        }

        if let PatchField::Value(raw_password) = dto.password {
            if raw_password.len() < 6 {
                return Err(AppError::validation_single(
                    "password",
                    "Password must be at least 6 characters.",
                ));
            }
            account.password_hash = self.password_hasher.hash_password(&raw_password)?;
            changed = true;
        }

        if let PatchField::Value(q) = dto.quota_mb {
            if q <= 0 {
                return Err(AppError::validation_single(
                    "quotaMb",
                    "Quota must be greater than 0 MB.",
                ));
            }
            if apply_required(&mut account.quota_mb, &PatchField::Value(q)) {
                changed = true;
            }
        }

        if let PatchField::Value(limit) = dto.daily_send_limit {
            if limit <= 0 {
                return Err(AppError::validation_single(
                    "dailySendLimit",
                    "Daily send limit must be greater than 0.",
                ));
            }
            if apply_required(&mut account.daily_send_limit, &PatchField::Value(limit)) {
                changed = true;
            }
        }

        if apply_required(&mut account.accept_replies, &dto.accept_replies) {
            changed = true;
        }

        if apply_required(&mut account.status, &dto.status) {
            changed = true;
        }

        if !changed {
            return Ok(account);
        }

        account.updated_at = Utc::now();
        self.mail_accounts.save(account).await
    }

    pub async fn delete(
        &self,
        owner_user_id: Option<Uuid>,
        id: Uuid,
    ) -> Result<(), AppError> {
        let _ = self.get_by_id(owner_user_id, id).await?;
        if !self.mail_accounts.soft_delete(id).await? {
            return Err(AppError::NotFound("MailAccount".to_string()));
        }
        Ok(())
    }

    pub async fn connection_info(&self) -> Result<MailConnectionInfo, AppError> {
        let mail_host = if let Some(val) = self
            .settings
            .find_active_by_key("dns.mail_hostname")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
        {
            val
        } else if let Some(panel) = self
            .settings
            .find_active_by_key("dns.panel_domain")
            .await?
            .and_then(|s| s.value)
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
        {
            format!("mail.{}", panel)
        } else {
            "mail.localhost".to_string()
        };

        Ok(MailConnectionInfo {
            mail_host,
            smtp_port: 587,
            smtp_tls_port: 465,
            imap_port: 993,
            pop3_port: 995,
        })
    }
}

fn validate_local_part(raw: &str) -> Result<String, AppError> {
    let local = raw.trim().to_lowercase();
    if local.is_empty() || local.len() > 64 {
        return Err(AppError::validation_single(
            "localPart",
            "Local part must be between 1 and 64 characters.",
        ));
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return Err(AppError::validation_single(
            "localPart",
            "Local part cannot start/end with '.' or contain '..'.",
        ));
    }
    if !local
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '+' | '-'))
    {
        return Err(AppError::validation_single(
            "localPart",
            "Local part may only contain letters, digits, '.', '_', '+', and '-'.",
        ));
    }
    Ok(local)
}
