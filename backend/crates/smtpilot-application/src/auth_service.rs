use std::sync::Arc;

use chrono::Utc;
use serde::Serialize;
use uuid::Uuid;

use smtpilot_domain::{
    apply_nullable, AppError, PasswordHasher, PatchField, SettingRepository, TokenService, User,
    UserRepository, UserStatus, UserWithAccess,
};

use crate::dtos::{ChangeOwnPasswordDto, UpdateProfileDto};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthResult {
    pub token: String,
    pub is_new_user: bool,
    pub user: UserWithAccess,
}

pub struct AuthService {
    users: Arc<dyn UserRepository>,
    hasher: Arc<dyn PasswordHasher>,
    tokens: Arc<dyn TokenService>,
    settings: Arc<dyn SettingRepository>,
}

impl AuthService {
    pub fn new(
        users: Arc<dyn UserRepository>,
        hasher: Arc<dyn PasswordHasher>,
        tokens: Arc<dyn TokenService>,
        settings: Arc<dyn SettingRepository>,
    ) -> Self {
        Self {
            users,
            hasher,
            tokens,
            settings,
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

    pub fn forgot_password(&self, email: &str) -> Result<String, AppError> {
        let trimmed = email.trim();
        if !Self::is_valid_email(trimmed) {
            return Err(AppError::validation_single(
                "email",
                "Please provide a valid email address.",
            ));
        }
        Ok(trimmed.to_lowercase())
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

        if dto.current_password.is_empty()
            || !self
                .hasher
                .verify_password(&dto.current_password, &user.password)?
        {
            return Err(AppError::validation_single(
                "currentPassword",
                "Current password is incorrect.",
            ));
        }

        if dto.new_password.len() < 6 {
            return Err(AppError::validation_single(
                "newPassword",
                "New password must be at least 6 characters.",
            ));
        }

        user.password = self.hasher.hash_password(&dto.new_password)?;
        user.updated_at = Utc::now();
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
