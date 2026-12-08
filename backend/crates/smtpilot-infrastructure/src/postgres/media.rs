use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{AppError, Media, MediaRepository};

use super::error::map_db_error;
use super::PgStore;

fn row_to_media(r: &sqlx::postgres::PgRow) -> Media {
    Media {
        id: r.get("id"),
        disk: r.get("disk"),
        object_key: r.get("object_key"),
        original_name: r.get("original_name"),
        extension: r.get("extension"),
        mime_type: r.get("mime_type"),
        size: r.get("size"),
        checksum: r.get("checksum"),
        meta: r.get("meta"),
        created_at: r.get::<DateTime<Utc>, _>("created_at"),
        updated_at: r.get::<DateTime<Utc>, _>("updated_at"),
        deleted_at: r.get::<Option<DateTime<Utc>>, _>("deleted_at"),
    }
}

#[async_trait]
impl MediaRepository for PgStore {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Media>, AppError> {
        let row = sqlx::query(
            r#"
            SELECT id, disk, object_key, original_name, extension, mime_type, size, checksum,
                   meta, created_at, updated_at, deleted_at
            FROM media
            WHERE id = $1 AND deleted_at IS NULL
            LIMIT 1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(row.as_ref().map(row_to_media))
    }

    async fn save(&self, media: Media) -> Result<Media, AppError> {
        let row = sqlx::query(
            r#"
            INSERT INTO media (
                id, disk, object_key, original_name, extension, mime_type, size, checksum,
                meta, created_at, updated_at, deleted_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            ON CONFLICT (id) DO UPDATE SET
                disk = EXCLUDED.disk,
                object_key = EXCLUDED.object_key,
                original_name = EXCLUDED.original_name,
                extension = EXCLUDED.extension,
                mime_type = EXCLUDED.mime_type,
                size = EXCLUDED.size,
                checksum = EXCLUDED.checksum,
                meta = EXCLUDED.meta,
                updated_at = EXCLUDED.updated_at,
                deleted_at = EXCLUDED.deleted_at
            RETURNING id, disk, object_key, original_name, extension, mime_type, size, checksum,
                      meta, created_at, updated_at, deleted_at
            "#,
        )
        .bind(media.id)
        .bind(&media.disk)
        .bind(&media.object_key)
        .bind(&media.original_name)
        .bind(&media.extension)
        .bind(&media.mime_type)
        .bind(media.size)
        .bind(&media.checksum)
        .bind(&media.meta)
        .bind(media.created_at)
        .bind(media.updated_at)
        .bind(media.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(row_to_media(&row))
    }

    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let now = Utc::now();
        let res = sqlx::query(
            r#"
            UPDATE media
            SET deleted_at = $2, updated_at = $2
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(res.rows_affected() > 0)
    }

    async fn list_soft_deleted(&self) -> Result<Vec<Media>, AppError> {
        let rows = sqlx::query(
            r#"
            SELECT id, disk, object_key, original_name, extension, mime_type, size, checksum,
                   meta, created_at, updated_at, deleted_at
            FROM media
            WHERE deleted_at IS NOT NULL
            ORDER BY deleted_at ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(rows.iter().map(row_to_media).collect())
    }

    async fn hard_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let res = sqlx::query(
            r#"
            DELETE FROM media
            WHERE id = $1 AND deleted_at IS NOT NULL
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(res.rows_affected() > 0)
    }
}
