use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{AppError, Media, MediaRepository};

use super::codec::{media_owner_scope_from_db, media_owner_scope_to_db};
use super::error::map_db_error;
use super::PgStore;

const MEDIA_COLUMNS: &str = "id, disk, object_key, original_name, extension, mime_type, size, \
    checksum, owner_scope, user_id, mail_account_id, server_mail_account_id, mail_log_id, \
    purpose, is_billable, meta, created_at, updated_at, deleted_at";

fn row_to_media(r: &sqlx::postgres::PgRow) -> Result<Media, AppError> {
    let scope_raw: String = r.get("owner_scope");
    Ok(Media {
        id: r.get("id"),
        disk: r.get("disk"),
        object_key: r.get("object_key"),
        original_name: r.get("original_name"),
        extension: r.get("extension"),
        mime_type: r.get("mime_type"),
        size: r.get("size"),
        checksum: r.get("checksum"),
        owner_scope: media_owner_scope_from_db(&scope_raw)?,
        user_id: r.get("user_id"),
        mail_account_id: r.get("mail_account_id"),
        server_mail_account_id: r.get("server_mail_account_id"),
        mail_log_id: r.get("mail_log_id"),
        purpose: r.get("purpose"),
        is_billable: r.get("is_billable"),
        meta: r.get("meta"),
        created_at: r.get::<DateTime<Utc>, _>("created_at"),
        updated_at: r.get::<DateTime<Utc>, _>("updated_at"),
        deleted_at: r.get::<Option<DateTime<Utc>>, _>("deleted_at"),
    })
}

#[async_trait]
impl MediaRepository for PgStore {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Media>, AppError> {
        let sql = format!(
            "SELECT {} FROM media WHERE id = $1 AND deleted_at IS NULL LIMIT 1",
            MEDIA_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;

        row.as_ref().map(row_to_media).transpose()
    }

    async fn list_active(&self) -> Result<Vec<Media>, AppError> {
        let sql = format!(
            "SELECT {} FROM media WHERE deleted_at IS NULL ORDER BY created_at DESC",
            MEDIA_COLUMNS
        );
        let rows = sqlx::query(&sql)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        rows.iter().map(row_to_media).collect()
    }

    async fn list_active_by_user(&self, user_id: Uuid) -> Result<Vec<Media>, AppError> {
        let sql = format!(
            "SELECT {} FROM media WHERE deleted_at IS NULL AND user_id = $1 ORDER BY created_at DESC",
            MEDIA_COLUMNS
        );
        let rows = sqlx::query(&sql)
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        rows.iter().map(row_to_media).collect()
    }

    async fn save(&self, media: Media) -> Result<Media, AppError> {
        let sql = format!(
            "INSERT INTO media ( \
                {cols} \
             ) VALUES ( \
                $1, $2, $3, $4, $5, $6, $7, $8, \
                $9, $10, $11, $12, $13, $14, $15, $16, \
                $17, $18, $19 \
             ) \
             ON CONFLICT (id) DO UPDATE SET \
                disk = EXCLUDED.disk, \
                object_key = EXCLUDED.object_key, \
                original_name = EXCLUDED.original_name, \
                extension = EXCLUDED.extension, \
                mime_type = EXCLUDED.mime_type, \
                size = EXCLUDED.size, \
                checksum = EXCLUDED.checksum, \
                owner_scope = EXCLUDED.owner_scope, \
                user_id = EXCLUDED.user_id, \
                mail_account_id = EXCLUDED.mail_account_id, \
                server_mail_account_id = EXCLUDED.server_mail_account_id, \
                mail_log_id = EXCLUDED.mail_log_id, \
                purpose = EXCLUDED.purpose, \
                is_billable = EXCLUDED.is_billable, \
                meta = EXCLUDED.meta, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = MEDIA_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(media.id)
            .bind(&media.disk)
            .bind(&media.object_key)
            .bind(&media.original_name)
            .bind(&media.extension)
            .bind(&media.mime_type)
            .bind(media.size)
            .bind(&media.checksum)
            .bind(media_owner_scope_to_db(media.owner_scope))
            .bind(media.user_id)
            .bind(media.mail_account_id)
            .bind(media.server_mail_account_id)
            .bind(media.mail_log_id)
            .bind(&media.purpose)
            .bind(media.is_billable)
            .bind(&media.meta)
            .bind(media.created_at)
            .bind(media.updated_at)
            .bind(media.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;

        row_to_media(&row)
    }

    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let now = Utc::now();
        let res = sqlx::query(
            "UPDATE media SET deleted_at = $2, updated_at = $2 WHERE id = $1 AND deleted_at IS NULL",
        )
        .bind(id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(res.rows_affected() > 0)
    }

    async fn soft_delete_by_mail_log_id(&self, mail_log_id: Uuid) -> Result<u64, AppError> {
        let now = Utc::now();
        let res = sqlx::query(
            "UPDATE media SET deleted_at = $2, updated_at = $2 WHERE mail_log_id = $1 AND deleted_at IS NULL",
        )
        .bind(mail_log_id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(res.rows_affected())
    }

    async fn soft_delete_billable_by_user(&self, user_id: Uuid) -> Result<u64, AppError> {
        let now = Utc::now();
        let res = sqlx::query(
            "UPDATE media SET deleted_at = $2, updated_at = $2 \
             WHERE user_id = $1 AND is_billable = true AND deleted_at IS NULL",
        )
        .bind(user_id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(res.rows_affected())
    }

    async fn list_soft_deleted(&self) -> Result<Vec<Media>, AppError> {
        let sql = format!(
            "SELECT {} FROM media WHERE deleted_at IS NOT NULL ORDER BY deleted_at ASC",
            MEDIA_COLUMNS
        );
        let rows = sqlx::query(&sql)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        rows.iter().map(row_to_media).collect()
    }

    async fn hard_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let res = sqlx::query("DELETE FROM media WHERE id = $1 AND deleted_at IS NOT NULL")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(map_db_error)?;

        Ok(res.rows_affected() > 0)
    }
}
