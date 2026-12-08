use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use uuid::Uuid;

use smtpilot_domain::{
    apply_nullable, AppError, Code, CodePurpose, CodeRepository, CodeStatus, CodeType,
    DispatchPayload, DkimSigner, Language, MailAccountRepository, MailLog, MailLogRepository,
    MailLogStatus, MailTransport, ManagedDomainRepository, MimeComposeInput, MimeComposer,
    PasswordHasher, PatchField, ServerRepository, ServerStatus, SettingRepository, TokenService,
    User, UserRepository, UserStatus, UserWithAccess,
};

use crate::dtos::{ChangeOwnPasswordDto, ResetPasswordDto, UpdateProfileDto};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthResult {
    pub token: String,
    pub is_new_user: bool,
    pub user: UserWithAccess,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtpSendResult {
    pub email: String,
    pub expires_at: DateTime<Utc>,
    pub cooldown_seconds: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug_code: Option<String>,
}

pub struct AuthService {
    users: Arc<dyn UserRepository>,
    hasher: Arc<dyn PasswordHasher>,
    tokens: Arc<dyn TokenService>,
    settings: Arc<dyn SettingRepository>,
    servers: Arc<dyn ServerRepository>,
    codes: Arc<dyn CodeRepository>,
    domains: Arc<dyn ManagedDomainRepository>,
    mail_accounts: Arc<dyn MailAccountRepository>,
    mail_logs: Arc<dyn MailLogRepository>,
    dkim: Arc<dyn DkimSigner>,
    composer: Arc<dyn MimeComposer>,
    transport: Arc<dyn MailTransport>,
}

impl AuthService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        users: Arc<dyn UserRepository>,
        hasher: Arc<dyn PasswordHasher>,
        tokens: Arc<dyn TokenService>,
        settings: Arc<dyn SettingRepository>,
        servers: Arc<dyn ServerRepository>,
        codes: Arc<dyn CodeRepository>,
        domains: Arc<dyn ManagedDomainRepository>,
        mail_accounts: Arc<dyn MailAccountRepository>,
        mail_logs: Arc<dyn MailLogRepository>,
        dkim: Arc<dyn DkimSigner>,
        composer: Arc<dyn MimeComposer>,
        transport: Arc<dyn MailTransport>,
    ) -> Self {
        Self {
            users,
            hasher,
            tokens,
            settings,
            servers,
            codes,
            domains,
            mail_accounts,
            mail_logs,
            dkim,
            composer,
            transport,
        }
    }

    pub fn is_valid_email(value: &str) -> bool {
        let trimmed = value.trim();
        if trimmed.is_empty() || trimmed.contains(char::is_whitespace) {
            return false;
        }
        let Some((local, domain)) = trimmed.split_once('@') else {
            return false;
        };
        if local.is_empty() || domain.contains('@') || !domain.contains('.') {
            return false;
        }
        let labels: Vec<&str> = domain.split('.').collect();
        labels.len() >= 2 && labels.iter().all(|l| !l.is_empty())
    }

    pub async fn login_or_register(
        &self,
        username_or_email: &str,
        password: &str,
    ) -> Result<AuthResult, AppError> {
        let identifier = username_or_email.trim();
        if identifier.is_empty() {
            return Err(AppError::validation_single(
                "username",
                "Username or email is required.",
            ));
        }
        if password.is_empty() {
            return Err(AppError::validation_single(
                "password",
                "Password is required.",
            ));
        }

        let server_status = self
            .servers
            .get_active()
            .await?
            .map(|s| s.status)
            .unwrap_or(ServerStatus::Active);

        if let Some(existing) = self.users.find_active_by_identifier(identifier).await? {
            if existing.status != UserStatus::Active {
                return Err(AppError::Unauthorized(
                    "User account is inactive.".to_string(),
                ));
            }
            let valid = self.hasher.verify_password(password, &existing.password)?;
            if !valid {
                return Err(AppError::Unauthorized("Invalid credentials.".to_string()));
            }
            let (roles, permissions) = self.users.get_user_roles_and_permissions(existing.id).await?;
            if server_status != ServerStatus::Active && !roles.iter().any(|r| r == "superAdmin") {
                return Err(AppError::Forbidden(
                    "Server is currently unavailable for non-admin login.".to_string(),
                ));
            }
            let token = self.tokens.issue_token(existing.id)?;
            return Ok(AuthResult {
                token,
                is_new_user: false,
                user: UserWithAccess {
                    user: existing,
                    roles,
                    permissions,
                },
            });
        }

        if server_status != ServerStatus::Active {
            return Err(AppError::Forbidden(
                "Registration is disabled while server is inactive or initializing.".to_string(),
            ));
        }

        let allow_registration = self
            .settings
            .find_active_by_key("general.allow_registration")
            .await?
            .and_then(|s| s.value)
            .is_none_or(|v| !v.eq_ignore_ascii_case("false"));

        if !allow_registration {
            return Err(AppError::Forbidden(
                "Registration is currently disabled.".to_string(),
            ));
        }

        if password.len() < 6 {
            return Err(AppError::validation_single(
                "password",
                "Password must be at least 6 characters.",
            ));
        }

        let password_hash = self.hasher.hash_password(password)?;
        let now = Utc::now();
        let is_email = Self::is_valid_email(identifier);
        let new_user = User {
            id: Uuid::new_v4(),
            username: if is_email {
                None
            } else {
                Some(identifier.to_lowercase())
            },
            email: if is_email {
                Some(identifier.to_lowercase())
            } else {
                None
            },
            country_code: None,
            phone: None,
            password: password_hash,
            status: UserStatus::Active,
            email_verify_at: None,
            phone_verify_at: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        let created = self.users.create_user_with_role(new_user, "user").await?;
        let (roles, permissions) = self.users.get_user_roles_and_permissions(created.id).await?;
        let token = self.tokens.issue_token(created.id)?;

        Ok(AuthResult {
            token,
            is_new_user: true,
            user: UserWithAccess {
                user: created,
                roles,
                permissions,
            },
        })
    }

    async fn otp_expiry_minutes(&self) -> i64 {
        self.settings
            .find_active_by_key("security.otp_expiry_minutes")
            .await
            .ok()
            .flatten()
            .and_then(|s| s.value)
            .and_then(|v| v.trim().parse::<i64>().ok())
            .filter(|m| *m > 0)
            .unwrap_or(10)
    }

    async fn issue_email_otp(
        &self,
        user: &User,
        purpose: CodePurpose,
        subject: &str,
        html_intro: &str,
        reset_link: Option<&str>,
    ) -> Result<OtpSendResult, AppError> {
        let email = user
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AppError::validation_single("email", "Account does not have an email address.")
            })?
            .to_lowercase();

        let now = Utc::now();
        if let Some(existing) = self
            .codes
            .find_active_valid(&email, purpose, now)
            .await?
        {
            let remaining = existing
                .expired_at
                .map(|exp| (exp - now).num_seconds().max(1))
                .unwrap_or(600);
            return Err(AppError::validation_single(
                "code",
                format!(
                    "A valid verification code was already sent. Please wait {} seconds before requesting a new code.",
                    remaining
                ),
            ));
        }

        let expiry_mins = self.otp_expiry_minutes().await;
        let expires_at = now + Duration::minutes(expiry_mins);
        let value = format!("{}", (Uuid::new_v4().as_u128() % 900_000) + 100_000);

        let code = Code {
            id: Uuid::new_v4(),
            user_id: Some(user.id),
            destination: email.clone(),
            ip: None,
            language: Language::En,
            code_type: CodeType::Email,
            purpose,
            value: value.clone(),
            expired_at: Some(expires_at),
            used_at: None,
            status: CodeStatus::Valid,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.codes.save(code).await?;

        let link_html = reset_link
            .map(|u| format!("<p><a href=\"{u}\">Reset Password Link</a></p>"))
            .unwrap_or_default();
        let html_body = format!(
            "<p>{html_intro}</p><p>Code: <strong>{value}</strong> (valid for {expiry_mins} minutes)</p>{link_html}"
        );
        let text_body = match reset_link {
            Some(u) => format!("{html_intro}\nCode: {value} (valid for {expiry_mins} minutes)\nLink: {u}"),
            None => format!("{html_intro}\nCode: {value} (valid for {expiry_mins} minutes)"),
        };

        let server = self.servers.get_active().await.ok().flatten();
        let domain = server
            .as_ref()
            .and_then(|s| s.domain.as_deref())
            .unwrap_or("smtpilot.local");
        let ehlo = server
            .as_ref()
            .and_then(|s| s.mail_hostname.as_deref())
            .unwrap_or("mail.smtpilot.local")
            .to_string();
        let source_ip = server
            .as_ref()
            .and_then(|s| s.ipv4.as_deref())
            .unwrap_or("127.0.0.1")
            .to_string();
        let from_email = format!("noreply@{domain}");
        let noreply_account = self
            .mail_accounts
            .find_active_by_email(&from_email)
            .await
            .ok()
            .flatten();
        let effective_from = noreply_account
            .as_ref()
            .map(|a| a.email.clone())
            .unwrap_or_else(|| from_email.clone());
        let effective_name = noreply_account
            .as_ref()
            .and_then(|a| a.display_name.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "SMTPilot".to_string());
        let msg_id = format!("<{}@{domain}>", Uuid::new_v4());

        if let Ok(composed) = self.composer.compose(&MimeComposeInput {
            from_name: Some(effective_name),
            from_email: effective_from.clone(),
            to_email: email.clone(),
            subject: subject.to_string(),
            html_body: Some(html_body.clone()),
            text_body: Some(text_body.clone()),
            unsubscribe_url: None,
            message_id: msg_id.clone(),
            attachments: Vec::new(),
        }) {
            let mut signed_rfc822 = composed.raw_rfc822;
            let mut dkim_signed = false;
            if let Ok(Some(managed_domain)) = self.domains.find_active_domain_by_name(domain).await {
                if let Some(ref private_key) = managed_domain.dkim_private_key {
                    let selector = managed_domain
                        .dkim_selector
                        .as_deref()
                        .unwrap_or("smtpilot1");
                    if let Ok(signed) = self.dkim.sign_message(&signed_rfc822, domain, selector, private_key) {
                        signed_rfc822 = signed;
                        dkim_signed = true;
                    }
                }
            }
            let send_res = self
                .transport
                .send(DispatchPayload {
                    source_ip,
                    ehlo_hostname: ehlo,
                    from_email: effective_from.clone(),
                    to_email: email.clone(),
                    signed_rfc822,
                })
                .await;

            if let Some(account) = noreply_account {
                let (log_status, smtp_response) = match send_res {
                    Ok(dispatch) => {
                        let st = if !dispatch.delivered {
                            MailLogStatus::Failed
                        } else if dispatch.dry_run {
                            MailLogStatus::DryRun
                        } else {
                            MailLogStatus::Delivered
                        };
                        (st, Some(dispatch.smtp_response))
                    }
                    Err(e) => (MailLogStatus::Failed, Some(e.to_string())),
                };
                let log_now = Utc::now();
                let _ = self
                    .mail_logs
                    .save(MailLog {
                        id: Uuid::new_v4(),
                        mail_account_id: account.id,
                        domain_id: account.domain_id,
                        user_id: account.user_id,
                        from_email: effective_from,
                        to_email: email.clone(),
                        subject: subject.to_string(),
                        body_text: Some(text_body),
                        body_html: Some(html_body),
                        message_id: msg_id,
                        dkim_signed,
                        status: log_status,
                        smtp_response,
                        created_at: log_now,
                        updated_at: log_now,
                        deleted_at: None,
                    })
                    .await;
            }
        }

        let is_prod = std::env::var("APP_ENV")
            .is_ok_and(|v| v.eq_ignore_ascii_case("production"));

        Ok(OtpSendResult {
            email,
            expires_at,
            cooldown_seconds: expiry_mins * 60,
            debug_code: if is_prod { None } else { Some(value) },
        })
    }

    pub async fn active_verify_email_expires_at(&self, email: &str) -> Option<DateTime<Utc>> {
        let normalized = email.trim().to_lowercase();
        if normalized.is_empty() {
            return None;
        }
        self.codes
            .find_active_valid(&normalized, CodePurpose::VerifyEmail, Utc::now())
            .await
            .ok()
            .flatten()
            .and_then(|c| c.expired_at)
    }

    pub async fn send_verify_email(&self, user_id: Uuid) -> Result<OtpSendResult, AppError> {
        let user = self
            .users
            .find_active_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::Unauthorized("User account not found.".to_string()))?;
        if user.email_verify_at.is_some() {
            return Err(AppError::validation_single(
                "email",
                "Email address is already verified.",
            ));
        }
        self.issue_email_otp(
            &user,
            CodePurpose::VerifyEmail,
            "Verify your SMTPilot email",
            "Use the code below to verify your email address:",
            None,
        )
        .await
    }

    pub async fn verify_email(&self, user_id: Uuid, code_val: &str) -> Result<UserWithAccess, AppError> {
        let mut user = self
            .users
            .find_active_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::Unauthorized("User account not found.".to_string()))?;
        let email = user
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::validation_single("email", "Email address is required."))?
            .to_lowercase();

        let now = Utc::now();
        let mut code = self
            .codes
            .find_matching_valid(&email, CodePurpose::VerifyEmail, code_val, now)
            .await?
            .ok_or_else(|| {
                AppError::validation_single("code", "Invalid or expired verification code.")
            })?;

        code.used_at = Some(now);
        code.status = CodeStatus::Invalid;
        code.updated_at = now;
        self.codes.save(code).await?;

        user.email_verify_at = Some(now);
        user.updated_at = now;
        let saved = self.users.save_user(user).await?;
        let (roles, permissions) = self.users.get_user_roles_and_permissions(saved.id).await?;
        Ok(UserWithAccess {
            user: saved,
            roles,
            permissions,
        })
    }

    pub async fn forgot_password(&self, email: &str) -> Result<OtpSendResult, AppError> {
        let trimmed = email.trim().to_lowercase();
        if !Self::is_valid_email(&trimmed) {
            return Err(AppError::validation_single(
                "email",
                "Please provide a valid email address.",
            ));
        }
        let user = self
            .users
            .find_active_by_identifier(&trimmed)
            .await?
            .ok_or_else(|| {
                AppError::validation_single("email", "No active account found for this email.")
            })?;
        if user.email_verify_at.is_none() {
            return Err(AppError::validation_single(
                "email",
                "Only verified email addresses can reset their password.",
            ));
        }

        let server = self.servers.get_active().await.ok().flatten();
        let base_url = server
            .as_ref()
            .and_then(|s| s.domain.as_deref())
            .map(|d| format!("https://{d}"))
            .unwrap_or_else(|| "http://localhost:5173".to_string());

        let now = Utc::now();
        if let Some(existing) = self
            .codes
            .find_active_valid(&trimmed, CodePurpose::ResetPassword, now)
            .await?
        {
            let remaining = existing
                .expired_at
                .map(|exp| (exp - now).num_seconds().max(1))
                .unwrap_or(600);
            return Err(AppError::validation_single(
                "code",
                format!(
                    "A valid reset code was already sent. Please wait {} seconds before requesting a new code.",
                    remaining
                ),
            ));
        }

        // Generate code and embed in reset link
        let reset_url_prefix = format!("{base_url}/reset-password?email={trimmed}");
        self.issue_email_otp(
            &user,
            CodePurpose::ResetPassword,
            "SMTPilot Password Reset",
            "Use the verification code below (or open the reset link) to reset your password:",
            Some(&reset_url_prefix),
        )
        .await
    }

    pub async fn reset_password(&self, dto: ResetPasswordDto) -> Result<(), AppError> {
        let email = dto.email.trim().to_lowercase();
        if !Self::is_valid_email(&email) {
            return Err(AppError::validation_single(
                "email",
                "Please provide a valid email address.",
            ));
        }
        if dto.new_password.len() < 8 {
            return Err(AppError::validation_single(
                "newPassword",
                "New password must be at least 8 characters.",
            ));
        }
        if dto.new_password != dto.confirm_password {
            return Err(AppError::validation_single(
                "confirmPassword",
                "Passwords do not match.",
            ));
        }

        let mut user = self
            .users
            .find_active_by_identifier(&email)
            .await?
            .ok_or_else(|| {
                AppError::validation_single("email", "No active account found for this email.")
            })?;
        if user.email_verify_at.is_none() {
            return Err(AppError::validation_single(
                "email",
                "Only verified email addresses can reset their password.",
            ));
        }

        let now = Utc::now();
        let mut code = self
            .codes
            .find_matching_valid(&email, CodePurpose::ResetPassword, &dto.code, now)
            .await?
            .ok_or_else(|| {
                AppError::validation_single("code", "Invalid or expired reset code.")
            })?;

        code.used_at = Some(now);
        code.status = CodeStatus::Invalid;
        code.updated_at = now;
        self.codes.save(code).await?;

        user.password = self.hasher.hash_password(&dto.new_password)?;
        user.updated_at = now;
        self.users.save_user(user).await?;
        Ok(())
    }

    pub async fn request_password_change_code(
        &self,
        user_id: Uuid,
    ) -> Result<OtpSendResult, AppError> {
        let user = self
            .users
            .find_active_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::Unauthorized("User account not found.".to_string()))?;
        if user.email_verify_at.is_none() {
            return Err(AppError::validation_single(
                "email",
                "Please verify your email address before changing your password.",
            ));
        }
        self.issue_email_otp(
            &user,
            CodePurpose::ResetPassword,
            "SMTPilot Password Change Verification",
            "Use the code below to confirm your password change:",
            None,
        )
        .await
    }

    pub async fn me(&self, user_id: Uuid) -> Result<UserWithAccess, AppError> {
        let user = self
            .users
            .find_active_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::Unauthorized("User account not found.".to_string()))?;

        if user.status != UserStatus::Active {
            return Err(AppError::Unauthorized(
                "User account is inactive.".to_string(),
            ));
        }

        let (roles, permissions) = self.users.get_user_roles_and_permissions(user.id).await?;
        Ok(UserWithAccess {
            user,
            roles,
            permissions,
        })
    }

    pub async fn update_profile(
        &self,
        user_id: Uuid,
        dto: UpdateProfileDto,
    ) -> Result<UserWithAccess, AppError> {
        let mut user = self
            .users
            .find_active_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::Unauthorized("User account not found.".to_string()))?;

        if user.status != UserStatus::Active {
            return Err(AppError::Unauthorized(
                "User account is inactive.".to_string(),
            ));
        }

        let mut changed = false;

        let username_patch = normalize_patch_lower(&dto.username);
        changed |= apply_nullable(&mut user.username, &username_patch);

        let prev_email = user.email.clone();
        let email_patch = normalize_patch_lower(&dto.email);
        if let PatchField::Value(ref em) = email_patch {
            if !Self::is_valid_email(em) {
                return Err(AppError::validation_single(
                    "email",
                    "Please provide a valid email address.",
                ));
            }
        }
        if apply_nullable(&mut user.email, &email_patch) {
            changed = true;
            if user.email != prev_email {
                user.email_verify_at = None;
            }
        }

        let cc_patch = normalize_patch_trimmed(&dto.country_code);
        changed |= apply_nullable(&mut user.country_code, &cc_patch);

        let prev_phone = user.phone.clone();
        let phone_patch = normalize_patch_trimmed(&dto.phone);
        if apply_nullable(&mut user.phone, &phone_patch) {
            changed = true;
            if user.phone != prev_phone {
                user.phone_verify_at = None;
            }
        }

        if user.username.is_none() && user.email.is_none() && user.phone.is_none() {
            return Err(AppError::validation_single(
                "username",
                "User must retain at least one of username, email, or phone.",
            ));
        }

        if changed {
            user.updated_at = Utc::now();
            user = self.users.save_user(user).await?;
        }

        let (roles, permissions) = self.users.get_user_roles_and_permissions(user.id).await?;
        Ok(UserWithAccess {
            user,
            roles,
            permissions,
        })
    }

    pub async fn change_own_password(
        &self,
        user_id: Uuid,
        dto: ChangeOwnPasswordDto,
    ) -> Result<(), AppError> {
        let mut user = self
            .users
            .find_active_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::Unauthorized("User account not found.".to_string()))?;

        if user.status != UserStatus::Active {
            return Err(AppError::Unauthorized(
                "User account is inactive.".to_string(),
            ));
        }
        if user.email_verify_at.is_none() {
            return Err(AppError::validation_single(
                "email",
                "Please verify your email address before changing your password.",
            ));
        }

        if dto.new_password.len() < 8 {
            return Err(AppError::validation_single(
                "newPassword",
                "New password must be at least 8 characters.",
            ));
        }
        if dto.new_password != dto.confirm_password {
            return Err(AppError::validation_single(
                "confirmPassword",
                "Passwords do not match.",
            ));
        }

        let email = user
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::validation_single("email", "Email address is required."))?
            .to_lowercase();

        let now = Utc::now();
        let mut code = self
            .codes
            .find_matching_valid(&email, CodePurpose::ResetPassword, &dto.code, now)
            .await?
            .ok_or_else(|| {
                AppError::validation_single("code", "Invalid or expired verification code.")
            })?;

        code.used_at = Some(now);
        code.status = CodeStatus::Invalid;
        code.updated_at = now;
        self.codes.save(code).await?;

        user.password = self.hasher.hash_password(&dto.new_password)?;
        user.updated_at = now;
        self.users.save_user(user).await?;
        Ok(())
    }
}

fn normalize_patch_lower(field: &PatchField<String>) -> PatchField<String> {
    match field {
        PatchField::Unspecified => PatchField::Unspecified,
        PatchField::Null => PatchField::Null,
        PatchField::Value(v) => {
            let trimmed = v.trim().to_lowercase();
            if trimmed.is_empty() {
                PatchField::Null
            } else {
                PatchField::Value(trimmed)
            }
        }
    }
}

fn normalize_patch_trimmed(field: &PatchField<String>) -> PatchField<String> {
    match field {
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
    }
}
