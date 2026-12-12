use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::Utc;
use serde_json::json;
use uuid::Uuid;

use smtpilot_domain::{
    apply_nullable, apply_required, validate_not_null_when_specified, AppError, PatchField,
    UserProfile, UserProfileRepository, UserProfileType,
};

use crate::dtos::UpsertUserProfileDto;

pub struct UserProfileService {
    profiles: Arc<dyn UserProfileRepository>,
}

impl UserProfileService {
    pub fn new(profiles: Arc<dyn UserProfileRepository>) -> Self {
        Self { profiles }
    }

    pub async fn get_by_user_id(&self, user_id: Uuid) -> Result<Option<UserProfile>, AppError> {
        self.profiles.find_by_user_id(user_id).await
    }

    pub async fn upsert_for_user(
        &self,
        user_id: Uuid,
        dto: UpsertUserProfileDto,
    ) -> Result<UserProfile, AppError> {
        let mut errors: BTreeMap<String, Vec<String>> = BTreeMap::new();
        validate_not_null_when_specified(&dto.profile_type, "profileType", &mut errors);
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        let now = Utc::now();
        let mut is_new = false;
        let mut profile = match self.profiles.find_by_user_id(user_id).await? {
            Some(existing) => existing,
            None => {
                is_new = true;
                UserProfile {
                    id: Uuid::new_v4(),
                    user_id,
                    profile_type: UserProfileType::Natural,
                    first_name: None,
                    last_name: None,
                    national_code: None,
                    company_name: None,
                    economic_code: None,
                    registration_number: None,
                    national_id: None,
                    phone: None,
                    postal_code: None,
                    address: None,
                    meta: json!({}),
                    created_at: now,
                    updated_at: now,
                    deleted_at: None,
                }
            }
        };

        let mut changed = false;
        changed |= apply_required(&mut profile.profile_type, &dto.profile_type);
        changed |= apply_nullable(&mut profile.first_name, &normalize_trimmed(&dto.first_name));
        changed |= apply_nullable(&mut profile.last_name, &normalize_trimmed(&dto.last_name));
        changed |= apply_nullable(
            &mut profile.national_code,
            &normalize_trimmed(&dto.national_code),
        );
        changed |= apply_nullable(
            &mut profile.company_name,
            &normalize_trimmed(&dto.company_name),
        );
        changed |= apply_nullable(
            &mut profile.economic_code,
            &normalize_trimmed(&dto.economic_code),
        );
        changed |= apply_nullable(
            &mut profile.registration_number,
            &normalize_trimmed(&dto.registration_number),
        );
        changed |= apply_nullable(&mut profile.national_id, &normalize_trimmed(&dto.national_id));
        changed |= apply_nullable(&mut profile.phone, &normalize_trimmed(&dto.phone));
        changed |= apply_nullable(&mut profile.postal_code, &normalize_trimmed(&dto.postal_code));
        changed |= apply_nullable(&mut profile.address, &normalize_trimmed(&dto.address));

        if !is_new && !changed {
            return Ok(profile);
        }

        profile.updated_at = now;
        self.profiles.save(profile).await
    }
}

fn normalize_trimmed(field: &PatchField<String>) -> PatchField<String> {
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
