use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{AppError, UserProfile, UserProfileRepository};

use super::codec::{user_profile_type_from_db, user_profile_type_to_db};
use super::error::map_db_error;
use super::PgStore;

const PROFILE_COLUMNS: &str = "id, user_id, profile_type, first_name, last_name, national_code, \
    company_name, economic_code, registration_number, national_id, phone, postal_code, address, \
    meta, created_at, updated_at, deleted_at";

fn row_to_profile(row: &sqlx::postgres::PgRow) -> Result<UserProfile, AppError> {
    let type_raw: String = row.get("profile_type");
    Ok(UserProfile {
        id: row.get("id"),
        user_id: row.get("user_id"),
        profile_type: user_profile_type_from_db(&type_raw)?,
        first_name: row.get("first_name"),
        last_name: row.get("last_name"),
        national_code: row.get("national_code"),
        company_name: row.get("company_name"),
        economic_code: row.get("economic_code"),
        registration_number: row.get("registration_number"),
        national_id: row.get("national_id"),
        phone: row.get("phone"),
        postal_code: row.get("postal_code"),
        address: row.get("address"),
        meta: row.get("meta"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

#[async_trait]
impl UserProfileRepository for PgStore {
    async fn find_by_user_id(&self, user_id: Uuid) -> Result<Option<UserProfile>, AppError> {
        let sql = format!(
            "SELECT {} FROM profiles WHERE user_id = $1 AND deleted_at IS NULL LIMIT 1",
            PROFILE_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(row_to_profile).transpose()
    }

    async fn save(&self, profile: UserProfile) -> Result<UserProfile, AppError> {
        let sql = format!(
            "INSERT INTO profiles ({cols}) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17) \
             ON CONFLICT (id) DO UPDATE SET \
                profile_type = EXCLUDED.profile_type, \
                first_name = EXCLUDED.first_name, \
                last_name = EXCLUDED.last_name, \
                national_code = EXCLUDED.national_code, \
                company_name = EXCLUDED.company_name, \
                economic_code = EXCLUDED.economic_code, \
                registration_number = EXCLUDED.registration_number, \
                national_id = EXCLUDED.national_id, \
                phone = EXCLUDED.phone, \
                postal_code = EXCLUDED.postal_code, \
                address = EXCLUDED.address, \
                meta = EXCLUDED.meta, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = PROFILE_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(profile.id)
            .bind(profile.user_id)
            .bind(user_profile_type_to_db(profile.profile_type))
            .bind(&profile.first_name)
            .bind(&profile.last_name)
            .bind(&profile.national_code)
            .bind(&profile.company_name)
            .bind(&profile.economic_code)
            .bind(&profile.registration_number)
            .bind(&profile.national_id)
            .bind(&profile.phone)
            .bind(&profile.postal_code)
            .bind(&profile.address)
            .bind(&profile.meta)
            .bind(profile.created_at)
            .bind(profile.updated_at)
            .bind(profile.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        row_to_profile(&row)
    }
}
