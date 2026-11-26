use chrono::Utc;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

use smtpilot_domain::{
    apply_required, validate_not_null_when_specified, ApiKey, ApiKeyRepository, AppError,
    EmailMessageRepository, SendingDomainRepository, SuppressionRepository, Tenant,
    TenantRepository, TenantStatus, TrashFilter, WebhookEndpointRepository,
};

use crate::dtos::{CreateApiKeyDto, CreateTenantDto, CreatedApiKeyResponse, UpdateTenantDto};
use crate::guards::DeletionDependencyGuard;

pub struct TenantService {
    tenants: Arc<dyn TenantRepository>,
    domains: Arc<dyn SendingDomainRepository>,
    api_keys: Arc<dyn ApiKeyRepository>,
    messages: Arc<dyn EmailMessageRepository>,
    suppressions: Arc<dyn SuppressionRepository>,
    webhooks: Arc<dyn WebhookEndpointRepository>,
}

impl TenantService {
    pub fn new(
        tenants: Arc<dyn TenantRepository>,
        domains: Arc<dyn SendingDomainRepository>,
        api_keys: Arc<dyn ApiKeyRepository>,
        messages: Arc<dyn EmailMessageRepository>,
        suppressions: Arc<dyn SuppressionRepository>,
        webhooks: Arc<dyn WebhookEndpointRepository>,
    ) -> Self {
        Self {
            tenants,
            domains,
            api_keys,
            messages,
            suppressions,
            webhooks,
        }
    }

    pub async fn list(&self, trash: TrashFilter, search: Option<&str>) -> Result<Vec<Tenant>, AppError> {
        self.tenants.list(trash, search).await
    }

    pub async fn get(&self, id: Uuid) -> Result<Tenant, AppError> {
        self.tenants
            .find_by_id(id)
            .await?
            .filter(|t| t.deleted_at.is_none())
            .ok_or_else(|| AppError::NotFound("Tenant".to_string()))
    }

    pub async fn create(&self, dto: CreateTenantDto) -> Result<Tenant, AppError> {
        let mut errors = BTreeMap::new();
        if dto.name.trim().is_empty() {
            errors.insert("name".to_string(), vec!["Name is required.".to_string()]);
        }
        let slug = dto.slug.trim().to_lowercase();
        if slug.is_empty() || !slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            errors.insert(
                "slug".to_string(),
                vec!["Slug must be kebab-case alphanumeric.".to_string()],
            );
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        if self.tenants.find_by_slug(&slug).await?.is_some() {
            return Err(AppError::validation_single("slug", "Slug already exists."));
        }

        let now = Utc::now();
        let tenant = Tenant {
            id: Uuid::new_v4(),
            name: dto.name.trim().to_string(),
            slug,
            status: TenantStatus::Active,
            daily_quota: dto.daily_quota.unwrap_or(5_000),
            monthly_quota: dto.monthly_quota.unwrap_or(100_000),
            sent_today: 0,
            sent_this_month: 0,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.tenants.save(tenant).await
    }

    pub async fn update(&self, id: Uuid, dto: UpdateTenantDto) -> Result<Tenant, AppError> {
        let mut errors = BTreeMap::new();
        validate_not_null_when_specified(&dto.name, "name", &mut errors);
        validate_not_null_when_specified(&dto.status, "status", &mut errors);
        validate_not_null_when_specified(&dto.daily_quota, "dailyQuota", &mut errors);
        validate_not_null_when_specified(&dto.monthly_quota, "monthlyQuota", &mut errors);
        if let Some(name) = dto.name.as_ref() {
            if name.trim().is_empty() {
                errors.insert("name".to_string(), vec!["Name cannot be empty.".to_string()]);
            }
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        let mut tenant = self.get(id).await?;
        let mut changed = false;
        if let Some(name) = dto.name.as_ref() {
            let trimmed = name.trim().to_string();
            if tenant.name != trimmed {
                tenant.name = trimmed;
                changed = true;
            }
        }
        changed |= apply_required(&mut tenant.status, &dto.status);
        changed |= apply_required(&mut tenant.daily_quota, &dto.daily_quota);
        changed |= apply_required(&mut tenant.monthly_quota, &dto.monthly_quota);

        if !changed {
            return Ok(tenant);
        }

        tenant.updated_at = Utc::now();
        self.tenants.save(tenant).await
    }

    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let mut tenant = self.get(id).await?;

        let checks = vec![
            ("sending_domains", self.domains.count_active_by_tenant(id).await?),
            ("api_keys", self.api_keys.count_active_by_tenant(id).await?),
            ("email_messages", self.messages.count_active_by_tenant(id).await?),
            ("suppressions", self.suppressions.count_active_by_tenant(id).await?),
            ("webhook_endpoints", self.webhooks.count_active_by_tenant(id).await?),
        ];
        DeletionDependencyGuard::throw_if_has_dependencies(checks)?;

        let now = Utc::now();
        tenant.deleted_at = Some(now);
        tenant.updated_at = now;
        self.tenants.save(tenant).await?;
        Ok(())
    }
}

pub struct ApiKeyService {
    api_keys: Arc<dyn ApiKeyRepository>,
    tenants: Arc<dyn TenantRepository>,
}

impl ApiKeyService {
    pub fn new(api_keys: Arc<dyn ApiKeyRepository>, tenants: Arc<dyn TenantRepository>) -> Self {
        Self { api_keys, tenants }
    }

    pub async fn list(&self, tenant_id: Option<Uuid>, trash: TrashFilter) -> Result<Vec<ApiKey>, AppError> {
        self.api_keys.list_by_tenant(tenant_id, trash).await
    }

    pub async fn create(&self, dto: CreateApiKeyDto) -> Result<CreatedApiKeyResponse, AppError> {
        if dto.name.trim().is_empty() {
            return Err(AppError::validation_single("name", "Name is required."));
        }
        let tenant = self.tenants.find_by_id(dto.tenant_id).await?;
        if tenant.filter(|t| t.deleted_at.is_none()).is_none() {
            return Err(AppError::NotFound("Tenant".to_string()));
        }

        let raw_secret = format!("sk_live_{}", Uuid::new_v4().simple());
        let key_prefix = raw_secret[..15].to_string();
        let mut hasher = Sha256::new();
        hasher.update(raw_secret.as_bytes());
        let key_hash = format!("{:x}", hasher.finalize());

        let now = Utc::now();
        let key = ApiKey {
            id: Uuid::new_v4(),
            tenant_id: dto.tenant_id,
            name: dto.name.trim().to_string(),
            key_prefix,
            key_hash,
            scopes: dto.scopes.unwrap_or_else(|| vec!["emails:send".to_string()]),
            last_used_at: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        let saved = self.api_keys.save(key).await?;
        Ok(CreatedApiKeyResponse {
            api_key: saved,
            plain_text_key: raw_secret,
        })
    }

    /// Soft-deletes an API key. `api_keys` is a leaf entity with no dependent tables.
    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let mut key = self
            .api_keys
            .find_by_id(id)
            .await?
            .filter(|k| k.deleted_at.is_none())
            .ok_or_else(|| AppError::NotFound("ApiKey".to_string()))?;

        let now = Utc::now();
        key.deleted_at = Some(now);
        key.updated_at = now;
        self.api_keys.save(key).await?;
        Ok(())
    }
}
