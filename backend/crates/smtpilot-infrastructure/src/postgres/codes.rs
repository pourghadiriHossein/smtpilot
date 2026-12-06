use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;

use smtpilot_domain::{
    AppError, Code, CodePurpose, CodeRepository, CodeStatus, CodeType, Language,
};

use super::error::map_db_error;
use super::PgStore;

fn row_to_code(r: &sqlx::postgres::PgRow) -> Result<Code, AppError> {
    let lang_raw: String = r.get("language");
    let type_raw: String = r.get("type");
    let purpose_raw: String = r.get("purpose");
    let status_raw: String = r.get("status");

    Ok(Code {
        id: r.get("id"),
        user_id: r.get("user_id"),
        destination: r.get("destination"),
        ip: r.get("ip"),
        language: Language::parse(&lang_raw)
            .ok_or_else(|| AppError::Internal(format!("Unknown code language '{lang_raw}'")))?,
        code_type: CodeType::parse(&type_raw)
            .ok_or_else(|| AppError::Internal(format!("Unknown code type '{type_raw}'")))?,
        purpose: CodePurpose::parse(&purpose_raw)
            .ok_or_else(|| AppError::Internal(format!("Unknown code purpose '{purpose_raw}'")))?,
        value: r.get("value"),
        expired_at: r.get("expired_at"),
        used_at: r.get("used_at"),
        status: CodeStatus::parse(&status_raw)
            .ok_or_else(|| AppError::Internal(format!("Unknown code status '{status_raw}'")))?,
        created_at: r.get::<DateTime<Utc>, _>("created_at"),
        updated_at: r.get::<DateTime<Utc>, _>("updated_at"),
        deleted_at: r.get::<Option<DateTime<Utc>>, _>("deleted_at"),
    })
}

#[async_trait]
impl CodeRepository for PgStore {
    async fn find_active_valid(
        &self,
        destination: &str,
        purpose: CodePurpose,
        now: DateTime<Utc>,
    ) -> Result<Option<Code>, AppError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, destination, ip, language, type, purpose, value,
                   expired_at, used_at, status, created_at, updated_at, deleted_at
            FROM codes
            WHERE deleted_at IS NULL
              AND LOWER(destination) = LOWER($1)
              AND purpose = $2
              AND status = 'valid'
              AND used_at IS NULL
              AND (expired_at IS NULL OR expired_at > $3)
            ORDER BY created_at DESC
            LIMIT 1
            "#,
        )
        .bind(destination.trim())
        .bind(purpose.as_str())
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.as_ref().map(row_to_code).transpose()
    }

    async fn find_matching_valid(
        &self,
        destination: &str,
        purpose: CodePurpose,
        value: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<Code>, AppError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, destination, ip, language, type, purpose, value,
                   expired_at, used_at, status, created_at, updated_at, deleted_at
            FROM codes
            WHERE deleted_at IS NULL
              AND LOWER(destination) = LOWER($1)
              AND purpose = $2
              AND value = $3
              AND status = 'valid'
              AND used_at IS NULL
              AND (expired_at IS NULL OR expired_at > $4)
            ORDER BY created_at DESC
            LIMIT 1
            "#,
        )
        .bind(destination.trim())
        .bind(purpose.as_str())
        .bind(value.trim())
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.as_ref().map(row_to_code).transpose()
    }

    async fn save(&self, code: Code) -> Result<Code, AppError> {
        let row = sqlx::query(
            r#"
            INSERT INTO codes (
                id, user_id, destination, ip, language, type, purpose, value,
                expired_at, used_at, status, created_at, updated_at, deleted_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            ON CONFLICT (id) DO UPDATE SET
                used_at = EXCLUDED.used_at,
                status = EXCLUDED.status,
                updated_at = EXCLUDED.updated_at,
                deleted_at = EXCLUDED.deleted_at
            RETURNING id, user_id, destination, ip, language, type, purpose, value,
                      expired_at, used_at, status, created_at, updated_at, deleted_at
            "#,
        )
        .bind(code.id)
        .bind(code.user_id)
        .bind(code.destination.trim().to_lowercase())
        .bind(&code.ip)
        .bind(code.language.as_str())
        .bind(code.code_type.as_str())
        .bind(code.purpose.as_str())
        .bind(&code.value)
        .bind(code.expired_at)
        .bind(code.used_at)
        .bind(code.status.as_str())
        .bind(code.created_at)
        .bind(code.updated_at)
        .bind(code.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        row_to_code(&row)
    }
}
