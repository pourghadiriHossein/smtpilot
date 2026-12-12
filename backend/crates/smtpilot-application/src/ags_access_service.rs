use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use smtpilot_domain::{
    apply_nullable, apply_required, validate_not_null_when_specified, AppError, Language,
    PasswordHasher, PatchField, PermissionRecord, PermissionRepository, Role, RoleRepository,
    RoleWithPermissions, TrashFilter, User, UserAdminView, UserRepository, UserStatus,
};

use crate::auth_service::AuthService;
use crate::dtos::{
    CreateRoleDto, CreateUserDto, SyncRolePermissionsDto, SyncUserAccessDto, UpdateRoleDto,
    UpdateUserDto,
};

#[derive(Debug, Default, Clone)]
pub struct UserListFilter {
    pub username: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct RoleListFilter {
    pub key: Option<String>,
    pub title: Option<String>,
}

pub struct UserManagementService {
    users: Arc<dyn UserRepository>,
    roles: Arc<dyn RoleRepository>,
    permissions: Arc<dyn PermissionRepository>,
    hasher: Arc<dyn PasswordHasher>,
}

impl UserManagementService {
    pub fn new(
        users: Arc<dyn UserRepository>,
        roles: Arc<dyn RoleRepository>,
        permissions: Arc<dyn PermissionRepository>,
        hasher: Arc<dyn PasswordHasher>,
    ) -> Self {
        Self {
            users,
            roles,
            permissions,
            hasher,
        }
    }

    pub async fn list(
        &self,
        trash: TrashFilter,
        filter: &UserListFilter,
    ) -> Result<Vec<UserAdminView>, AppError> {
        let u_needle = normalize_filter(&filter.username);
        let e_needle = normalize_filter(&filter.email);
        let p_needle = normalize_filter(&filter.phone);

        let users = self.users.list_users(trash).await?;
        let mut views = Vec::with_capacity(users.len());
        for user in users {
            if let Some(ref q) = u_needle {
                if !matches_like(user.username.as_deref(), q) {
                    continue;
                }
            }
            if let Some(ref q) = e_needle {
                if !matches_like(user.email.as_deref(), q) {
                    continue;
                }
            }
            if let Some(ref q) = p_needle {
                if !matches_like(user.phone.as_deref(), q) {
                    continue;
                }
            }
            views.push(self.build_view(user).await?);
        }
        Ok(views)
    }

    pub async fn get(&self, id: Uuid) -> Result<UserAdminView, AppError> {
        let user = self
            .users
            .find_active_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("User".to_string()))?;
        self.build_view(user).await
    }

    pub async fn create(&self, dto: CreateUserDto) -> Result<UserAdminView, AppError> {
        let username = normalize_opt_lower(dto.username);
        let email = normalize_opt_lower(dto.email);
        let country_code = normalize_opt_trimmed(dto.country_code);
        let phone = normalize_opt_trimmed(dto.phone);

        if username.is_none() && email.is_none() && phone.is_none() {
            return Err(AppError::validation_single(
                "username",
                "At least one of username, email, or phone is required.",
            ));
        }

        if let Some(ref em) = email {
            if !AuthService::is_valid_email(em) {
                return Err(AppError::validation_single(
                    "email",
                    "Please provide a valid email address.",
                ));
            }
        }

        if dto.password.len() < 6 {
            return Err(AppError::validation_single(
                "password",
                "Password must be at least 6 characters.",
            ));
        }

        let role_keys = dto.roles.unwrap_or_else(|| vec!["user".to_string()]);
        self.validate_role_keys(&role_keys).await?;
        if let Some(ref perm_keys) = dto.permissions {
            validate_permission_keys(self.permissions.as_ref(), perm_keys).await?;
        }

        let password_hash = self.hasher.hash_password(&dto.password)?;
        let now = Utc::now();
        let user = User {
            id: Uuid::new_v4(),
            username,
            email,
            country_code,
            phone,
            password: password_hash,
            status: dto.status.unwrap_or(UserStatus::Active),
            preferred_language: Language::Fa,
            notify_pricing_changes: true,
            email_verify_at: None,
            phone_verify_at: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        let saved = self.users.save_user(user).await?;
        self.users.sync_user_roles(saved.id, &role_keys).await?;
        if let Some(ref perm_keys) = dto.permissions {
            self.users
                .sync_user_permissions(saved.id, perm_keys)
                .await?;
        }

        self.build_view(saved).await
    }

    pub async fn update(&self, id: Uuid, dto: UpdateUserDto) -> Result<UserAdminView, AppError> {
        let mut user = self
            .users
            .find_active_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("User".to_string()))?;

        let mut errors = BTreeMap::new();
        validate_not_null_when_specified(&dto.status, "status", &mut errors);
        validate_not_null_when_specified(&dto.password, "password", &mut errors);
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        let mut changed = false;

        let username_patch = normalize_patch_lower(&dto.username);
        changed |= apply_nullable(&mut user.username, &username_patch);

        let email_patch = normalize_patch_lower(&dto.email);
        if let PatchField::Value(ref em) = email_patch {
            if !AuthService::is_valid_email(em) {
                return Err(AppError::validation_single(
                    "email",
                    "Please provide a valid email address.",
                ));
            }
        }
        changed |= apply_nullable(&mut user.email, &email_patch);

        let cc_patch = normalize_patch_trimmed(&dto.country_code);
        changed |= apply_nullable(&mut user.country_code, &cc_patch);

        let phone_patch = normalize_patch_trimmed(&dto.phone);
        changed |= apply_nullable(&mut user.phone, &phone_patch);

        if user.username.is_none() && user.email.is_none() && user.phone.is_none() {
            return Err(AppError::validation_single(
                "username",
                "User must retain at least one of username, email, or phone.",
            ));
        }

        if let PatchField::Value(ref new_password) = dto.password {
            if new_password.len() < 6 {
                return Err(AppError::validation_single(
                    "password",
                    "Password must be at least 6 characters.",
                ));
            }
            user.password = self.hasher.hash_password(new_password)?;
            changed = true;
        }

        if let PatchField::Value(status) = dto.status {
            if user.status != status {
                user.status = status;
                changed = true;
            }
        }

        if !changed {
            return self.build_view(user).await;
        }

        user.updated_at = Utc::now();
        let saved = self.users.save_user(user).await?;
        self.build_view(saved).await
    }

    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let mut user = self
            .users
            .find_active_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("User".to_string()))?;
        let now = Utc::now();
        user.deleted_at = Some(now);
        user.updated_at = now;
        self.users.save_user(user).await?;
        Ok(())
    }

    pub async fn sync_access(
        &self,
        id: Uuid,
        dto: SyncUserAccessDto,
    ) -> Result<UserAdminView, AppError> {
        let user = self
            .users
            .find_active_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("User".to_string()))?;

        if let Some(ref role_keys) = dto.roles {
            self.validate_role_keys(role_keys).await?;
            self.users.sync_user_roles(id, role_keys).await?;
        }
        if let Some(ref perm_keys) = dto.permissions {
            validate_permission_keys(self.permissions.as_ref(), perm_keys).await?;
            self.users.sync_user_permissions(id, perm_keys).await?;
        }

        self.build_view(user).await
    }

    async fn validate_role_keys(&self, role_keys: &[String]) -> Result<(), AppError> {
        if role_keys.is_empty() {
            return Ok(());
        }
        let active: HashSet<String> = self
            .roles
            .list_roles(TrashFilter::ActiveOnly)
            .await?
            .into_iter()
            .map(|r| r.key)
            .collect();
        for key in role_keys {
            if !active.contains(key) {
                return Err(AppError::validation_single(
                    "roles",
                    format!("Unknown role key '{}'.", key),
                ));
            }
        }
        Ok(())
    }

    async fn build_view(&self, user: User) -> Result<UserAdminView, AppError> {
        let (roles, effective_permissions) =
            self.users.get_user_roles_and_permissions(user.id).await?;
        let direct_permissions = self.users.get_user_direct_permissions(user.id).await?;
        Ok(UserAdminView {
            user,
            roles,
            direct_permissions,
            effective_permissions,
        })
    }
}

pub struct RoleManagementService {
    roles: Arc<dyn RoleRepository>,
    permissions: Arc<dyn PermissionRepository>,
}

impl RoleManagementService {
    pub fn new(
        roles: Arc<dyn RoleRepository>,
        permissions: Arc<dyn PermissionRepository>,
    ) -> Self {
        Self { roles, permissions }
    }

    pub async fn list_roles(
        &self,
        trash: TrashFilter,
        filter: &RoleListFilter,
    ) -> Result<Vec<RoleWithPermissions>, AppError> {
        let k_needle = normalize_filter(&filter.key);
        let t_needle = normalize_filter(&filter.title);

        let roles = self.roles.list_roles(trash).await?;
        let mut items = Vec::with_capacity(roles.len());
        for role in roles {
            if let Some(ref q) = k_needle {
                if !matches_like(Some(role.key.as_str()), q) {
                    continue;
                }
            }
            if let Some(ref q) = t_needle {
                if !matches_like(Some(role.title.as_str()), q) {
                    continue;
                }
            }
            let permissions = self.roles.get_role_permissions(role.id).await?;
            items.push(RoleWithPermissions { role, permissions });
        }
        Ok(items)
    }

    pub async fn get_role(&self, id: Uuid) -> Result<RoleWithPermissions, AppError> {
        let role = self
            .roles
            .find_role_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Role".to_string()))?;
        let permissions = self.roles.get_role_permissions(role.id).await?;
        Ok(RoleWithPermissions { role, permissions })
    }

    pub async fn create_role(&self, dto: CreateRoleDto) -> Result<RoleWithPermissions, AppError> {
        let key = dto.key.trim().to_string();
        let title = dto.title.trim().to_string();
        if key.is_empty() {
            return Err(AppError::validation_single("key", "Role key is required."));
        }
        if title.is_empty() {
            return Err(AppError::validation_single(
                "title",
                "Role title is required.",
            ));
        }
        if self.roles.find_active_role_by_key(&key).await?.is_some() {
            return Err(AppError::validation_single(
                "key",
                "A role with this key already exists.",
            ));
        }

        if let Some(ref perm_keys) = dto.permissions {
            validate_permission_keys(self.permissions.as_ref(), perm_keys).await?;
        }

        let now = Utc::now();
        let role = Role {
            id: Uuid::new_v4(),
            key,
            title,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        let saved = self.roles.save_role(role).await?;
        let permissions = if let Some(ref perm_keys) = dto.permissions {
            self.roles
                .sync_role_permissions(saved.id, perm_keys)
                .await?
        } else {
            Vec::new()
        };

        Ok(RoleWithPermissions {
            role: saved,
            permissions,
        })
    }

    pub async fn update_role(
        &self,
        id: Uuid,
        dto: UpdateRoleDto,
    ) -> Result<RoleWithPermissions, AppError> {
        let mut role = self
            .roles
            .find_role_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Role".to_string()))?;

        let mut errors = BTreeMap::new();
        validate_not_null_when_specified(&dto.key, "key", &mut errors);
        validate_not_null_when_specified(&dto.title, "title", &mut errors);
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        let mut changed = false;

        if let PatchField::Value(ref raw_key) = dto.key {
            let trimmed = raw_key.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::validation_single("key", "Role key cannot be empty."));
            }
            if trimmed != role.key && self.roles.find_active_role_by_key(&trimmed).await?.is_some()
            {
                return Err(AppError::validation_single(
                    "key",
                    "A role with this key already exists.",
                ));
            }
            changed |= apply_required(&mut role.key, &PatchField::Value(trimmed));
        }

        if let PatchField::Value(ref raw_title) = dto.title {
            let trimmed = raw_title.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::validation_single(
                    "title",
                    "Role title cannot be empty.",
                ));
            }
            changed |= apply_required(&mut role.title, &PatchField::Value(trimmed));
        }

        if changed {
            role.updated_at = Utc::now();
            role = self.roles.save_role(role).await?;
        }

        let permissions = self.roles.get_role_permissions(role.id).await?;
        Ok(RoleWithPermissions { role, permissions })
    }

    pub async fn delete_role(&self, id: Uuid) -> Result<(), AppError> {
        let mut role = self
            .roles
            .find_role_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Role".to_string()))?;
        let now = Utc::now();
        role.deleted_at = Some(now);
        role.updated_at = now;
        self.roles.save_role(role).await?;
        Ok(())
    }

    pub async fn sync_role_permissions(
        &self,
        id: Uuid,
        dto: SyncRolePermissionsDto,
    ) -> Result<RoleWithPermissions, AppError> {
        let role = self
            .roles
            .find_role_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Role".to_string()))?;

        validate_permission_keys(self.permissions.as_ref(), &dto.permissions).await?;
        let permissions = self
            .roles
            .sync_role_permissions(role.id, &dto.permissions)
            .await?;

        Ok(RoleWithPermissions { role, permissions })
    }

    pub async fn list_permissions(
        &self,
        trash: TrashFilter,
    ) -> Result<Vec<PermissionRecord>, AppError> {
        self.permissions.list_permissions(trash).await
    }
}

async fn validate_permission_keys(
    repo: &dyn PermissionRepository,
    permission_keys: &[String],
) -> Result<(), AppError> {
    if permission_keys.is_empty() {
        return Ok(());
    }
    let active: HashSet<String> = repo
        .list_permissions(TrashFilter::ActiveOnly)
        .await?
        .into_iter()
        .map(|p| p.key)
        .collect();
    for key in permission_keys {
        if !active.contains(key) {
            return Err(AppError::validation_single(
                "permissions",
                format!("Unknown permission key '{}'.", key),
            ));
        }
    }
    Ok(())
}

fn normalize_filter(val: &Option<String>) -> Option<String> {
    val.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
}

fn matches_like(field: Option<&str>, needle_lower: &str) -> bool {
    field
        .map(|v| v.to_lowercase().contains(needle_lower))
        .unwrap_or(false)
}

fn normalize_opt_lower(val: Option<String>) -> Option<String> {
    val.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty())
}

fn normalize_opt_trimmed(val: Option<String>) -> Option<String> {
    val.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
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
