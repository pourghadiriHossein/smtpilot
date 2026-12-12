use async_trait::async_trait;
use chrono::Utc;
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{AppError, Notification, NotificationRepository, TrashFilter};

use super::codec::trash_sql;
use super::error::map_db_error;
use super::PgStore;

const NOTIFICATION_COLUMNS: &str = "id, user_id, notification_type, title, body, is_read, \
    read_at, email_dispatched_at, meta, created_at, updated_at, deleted_at";

fn row_to_notification(row: &sqlx::postgres::PgRow) -> Notification {
    Notification {
        id: row.get("id"),
        user_id: row.get("user_id"),
        notification_type: row.get("notification_type"),
        title: row.get("title"),
        body: row.get("body"),
        is_read: row.get("is_read"),
        read_at: row.get("read_at"),
        email_dispatched_at: row.get("email_dispatched_at"),
        meta: row.get("meta"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    }
}

#[async_trait]
impl NotificationRepository for PgStore {
    async fn list_for_user(
        &self,
        user_id: Option<Uuid>,
        unread_only: bool,
        trash: TrashFilter,
    ) -> Result<Vec<Notification>, AppError> {
        let trash_cond = trash_sql(trash);
        let sql = format!(
            "SELECT {} FROM notifications \
             WHERE {} \
               AND ($1::uuid IS NULL OR user_id = $1) \
               AND ($2::bool = false OR is_read = false) \
             ORDER BY created_at DESC",
            NOTIFICATION_COLUMNS, trash_cond
        );
        let rows = sqlx::query(&sql)
            .bind(user_id)
            .bind(unread_only)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(rows.iter().map(row_to_notification).collect())
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Notification>, AppError> {
        let sql = format!(
            "SELECT {} FROM notifications WHERE id = $1 AND deleted_at IS NULL LIMIT 1",
            NOTIFICATION_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(row.as_ref().map(row_to_notification))
    }

    async fn save(&self, notification: Notification) -> Result<Notification, AppError> {
        let sql = format!(
            "INSERT INTO notifications ({cols}) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) \
             ON CONFLICT (id) DO UPDATE SET \
                notification_type = EXCLUDED.notification_type, \
                title = EXCLUDED.title, \
                body = EXCLUDED.body, \
                is_read = EXCLUDED.is_read, \
                read_at = EXCLUDED.read_at, \
                email_dispatched_at = EXCLUDED.email_dispatched_at, \
                meta = EXCLUDED.meta, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = NOTIFICATION_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(notification.id)
            .bind(notification.user_id)
            .bind(&notification.notification_type)
            .bind(&notification.title)
            .bind(&notification.body)
            .bind(notification.is_read)
            .bind(notification.read_at)
            .bind(notification.email_dispatched_at)
            .bind(&notification.meta)
            .bind(notification.created_at)
            .bind(notification.updated_at)
            .bind(notification.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(row_to_notification(&row))
    }

    async fn mark_all_read(&self, user_id: Uuid) -> Result<u64, AppError> {
        let now = Utc::now();
        let res = sqlx::query(
            "UPDATE notifications \
             SET is_read = true, read_at = COALESCE(read_at, $2), updated_at = $2 \
             WHERE user_id = $1 AND deleted_at IS NULL AND is_read = false",
        )
        .bind(user_id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(res.rows_affected())
    }

    async fn count_unread(&self, user_id: Uuid) -> Result<i64, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM notifications \
             WHERE user_id = $1 AND deleted_at IS NULL AND is_read = false",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(count)
    }
}
