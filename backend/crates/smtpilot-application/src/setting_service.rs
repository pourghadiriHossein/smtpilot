use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::Utc;
use serde_json::json;
use uuid::Uuid;

use smtpilot_domain::{
    apply_nullable, apply_required, validate_not_null_when_specified, AppError, PatchField,
    Setting, SettingCategory, SettingRepository, TrashFilter, UserRepository, UserStatus,
};

use crate::dtos::{CreateSettingDto, SeoMetadata, UpdateSettingDto};
use crate::notification_service::NotificationService;

pub struct SettingService {
    repo: Arc<dyn SettingRepository>,
    users: Option<Arc<dyn UserRepository>>,
    notifications: Option<Arc<NotificationService>>,
}

impl SettingService {
    pub fn new(repo: Arc<dyn SettingRepository>) -> Self {
        Self {
            repo,
            users: None,
            notifications: None,
        }
    }

    pub fn with_notifications(
        repo: Arc<dyn SettingRepository>,
        users: Arc<dyn UserRepository>,
        notifications: Arc<NotificationService>,
    ) -> Self {
        Self {
            repo,
            users: Some(users),
            notifications: Some(notifications),
        }
    }

    pub async fn list(
        &self,
        category: Option<SettingCategory>,
        trash: TrashFilter,
    ) -> Result<Vec<Setting>, AppError> {
        let items = self.repo.list(category, trash).await?;
        Ok(items.into_iter().map(|s| s.redacted()).collect())
    }

    pub async fn get(&self, id: Uuid) -> Result<Setting, AppError> {
        let setting = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Setting".to_string()))?;
        Ok(setting.redacted())
    }

    pub async fn create(&self, dto: CreateSettingDto) -> Result<Setting, AppError> {
        let key = dto.key.trim().to_string();
        let title = dto.title.trim().to_string();
        if key.is_empty() {
            return Err(AppError::validation_single("key", "Setting key is required."));
        }
        if title.is_empty() {
            return Err(AppError::validation_single("title", "Setting title is required."));
        }
        if self.repo.find_active_by_key(&key).await?.is_some() {
            return Err(AppError::validation_single(
                "key",
                "A setting with this key already exists.",
            ));
        }

        let now = Utc::now();
        let setting = Setting {
            id: Uuid::new_v4(),
            category: dto.category,
            title,
            key,
            value: dto.value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            is_secret: dto.is_secret,
            meta: dto.meta.unwrap_or_else(|| json!({})),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        let saved = self.repo.save(setting).await?;
        Ok(saved.redacted())
    }

    pub async fn update(&self, id: Uuid, dto: UpdateSettingDto) -> Result<Setting, AppError> {
        let mut setting = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Setting".to_string()))?;

        if setting.meta.get("readonly").and_then(|v| v.as_bool()) == Some(true) {
            return Err(AppError::validation_single(
                "setting",
                "This setting is read-only and cannot be modified manually.",
            ));
        }

        let mut changed = false;

        let mut errors = BTreeMap::new();
        validate_not_null_when_specified(&dto.category, "category", &mut errors);
        validate_not_null_when_specified(&dto.title, "title", &mut errors);
        validate_not_null_when_specified(&dto.key, "key", &mut errors);
        validate_not_null_when_specified(&dto.is_secret, "isSecret", &mut errors);
        validate_not_null_when_specified(&dto.meta, "meta", &mut errors);
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        if let PatchField::Value(cat) = dto.category {
            if setting.category != cat {
                setting.category = cat;
                changed = true;
            }
        }

        if let PatchField::Value(ref raw_title) = dto.title {
            let trimmed = raw_title.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::validation_single("title", "Title cannot be empty."));
            }
            changed |= apply_required(&mut setting.title, &PatchField::Value(trimmed));
        }

        if let PatchField::Value(ref raw_key) = dto.key {
            let trimmed = raw_key.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::validation_single("key", "Key cannot be empty."));
            }
            if trimmed != setting.key && self.repo.find_active_by_key(&trimmed).await?.is_some() {
                return Err(AppError::validation_single(
                    "key",
                    "A setting with this key already exists.",
                ));
            }
            changed |= apply_required(&mut setting.key, &PatchField::Value(trimmed));
        }

        let prev_value = setting.value.clone();
        let normalized_value = match dto.value {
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
        changed |= apply_nullable(&mut setting.value, &normalized_value);
        changed |= apply_required(&mut setting.is_secret, &dto.is_secret);
        changed |= apply_required(&mut setting.meta, &dto.meta);

        if !changed {
            return Ok(setting.redacted());
        }

        setting.updated_at = Utc::now();
        let saved = self.repo.save(setting).await?;

        if saved.category == SettingCategory::Billing && saved.value != prev_value {
            if let (Some(users_repo), Some(notif_svc)) = (&self.users, &self.notifications) {
                if let Ok(all_users) = users_repo.list_users(TrashFilter::ActiveOnly).await {
                    for u in all_users {
                        if u.status == UserStatus::Active && u.notify_pricing_changes {
                            let _ = notif_svc
                                .notify_user(
                                    u.id,
                                    "pricing_change",
                                    "Tariff / Pricing Update",
                                    &format!(
                                        "Tariff setting '{}' ({}) has been updated to '{}'.",
                                        saved.title,
                                        saved.key,
                                        saved.value.as_deref().unwrap_or("")
                                    ),
                                    json!({
                                        "key": saved.key,
                                        "newValue": saved.value,
                                    }),
                                )
                                .await;
                        }
                    }
                }
            }
        }

        Ok(saved.redacted())
    }

    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let mut setting = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Setting".to_string()))?;
        let now = Utc::now();
        setting.deleted_at = Some(now);
        setting.updated_at = now;
        self.repo.save(setting).await?;
        Ok(())
    }

    pub async fn get_seo_metadata(
        &self,
        panel_domain: Option<String>,
    ) -> Result<SeoMetadata, AppError> {
        let mut map = BTreeMap::new();
        for s in self.repo.list(None, TrashFilter::ActiveOnly).await? {
            if let Some(val) = s.value {
                map.insert(s.key, val);
            }
        }

        Ok(SeoMetadata {
            meta_title: map
                .get("seo.meta_title")
                .cloned()
                .unwrap_or_else(|| "smtpilot".to_string()),
            meta_description: map
                .get("seo.meta_description")
                .cloned()
                .unwrap_or_else(|| "Intelligent Outbound Email & Deliverability Platform".to_string()),
            meta_keywords: map
                .get("seo.meta_keywords")
                .cloned()
                .unwrap_or_else(|| "smtp, email delivery, dkim, spf, dmarc".to_string()),
            og_image: map.get("seo.og_image").cloned().filter(|s| !s.is_empty()),
            robots: map
                .get("seo.robots")
                .cloned()
                .unwrap_or_else(|| "index, follow".to_string()),
            canonical_url: map
                .get("seo.canonical_url")
                .cloned()
                .filter(|s| !s.is_empty()),
            panel_domain: panel_domain.filter(|s| !s.is_empty()),
            protocol: map
                .get("dns.protocol")
                .cloned()
                .unwrap_or_else(|| "http".to_string()),
        })
    }

    pub async fn reset_host_lock(&self) -> Result<(), AppError> {
        self.upsert_value(
            SettingCategory::Dns,
            "Enforce Domain-Only Access",
            "dns.enforce_domain_only",
            Some("false".to_string()),
        )
        .await?;
        self.upsert_value(
            SettingCategory::Dns,
            "Panel Access Mode",
            "dns.access_mode",
            Some("ip".to_string()),
        )
        .await?;
        Ok(())
    }

    async fn upsert_value(
        &self,
        category: SettingCategory,
        title: &str,
        key: &str,
        value: Option<String>,
    ) -> Result<(), AppError> {
        let now = Utc::now();
        let setting = if let Some(mut existing) = self.repo.find_active_by_key(key).await? {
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
        self.repo.save(setting).await?;
        Ok(())
    }
}
