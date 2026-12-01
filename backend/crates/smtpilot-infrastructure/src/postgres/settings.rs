use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, Setting, SettingCategory, SettingRepository, SettingSeedItem, TrashFilter,
};

use super::codec::{setting_category_from_db, setting_category_to_db, trash_sql};
use super::error::map_db_error;
use super::PgStore;

fn row_to_setting(row: &sqlx::postgres::PgRow) -> Result<Setting, AppError> {
    let category_raw: String = row.get("category");
    Ok(Setting {
        id: row.get("id"),
        category: setting_category_from_db(&category_raw)?,
        title: row.get("title"),
        key: row.get("key"),
        value: row.get("value"),
        is_secret: row.get("is_secret"),
        meta: row.get("meta"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

#[async_trait]
impl SettingRepository for PgStore {
    async fn list(
        &self,
        category: Option<SettingCategory>,
        trash: TrashFilter,
    ) -> Result<Vec<Setting>, AppError> {
        let trash_cond = trash_sql(trash);
        let rows = if let Some(cat) = category {
            let sql = format!(
                "SELECT id, category, title, key, value, is_secret, meta, created_at, updated_at, deleted_at \
                 FROM settings \
                 WHERE {} AND category = $1 \
                 ORDER BY category ASC, key ASC",
                trash_cond
            );
            sqlx::query(&sql)
                .bind(setting_category_to_db(cat))
                .fetch_all(&self.pool)
                .await
                .map_err(map_db_error)?
        } else {
            let sql = format!(
                "SELECT id, category, title, key, value, is_secret, meta, created_at, updated_at, deleted_at \
                 FROM settings \
                 WHERE {} \
                 ORDER BY category ASC, key ASC",
                trash_cond
            );
            sqlx::query(&sql)
                .fetch_all(&self.pool)
                .await
                .map_err(map_db_error)?
        };

        rows.iter().map(row_to_setting).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Setting>, AppError> {
        let row = sqlx::query(
            "SELECT id, category, title, key, value, is_secret, meta, created_at, updated_at, deleted_at \
             FROM settings \
             WHERE id = $1 AND deleted_at IS NULL \
             LIMIT 1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.as_ref().map(row_to_setting).transpose()
    }

    async fn find_active_by_key(&self, key: &str) -> Result<Option<Setting>, AppError> {
        let row = sqlx::query(
            "SELECT id, category, title, key, value, is_secret, meta, created_at, updated_at, deleted_at \
             FROM settings \
             WHERE key = $1 AND deleted_at IS NULL \
             LIMIT 1",
        )
        .bind(key.trim())
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.as_ref().map(row_to_setting).transpose()
    }

    async fn save(&self, setting: Setting) -> Result<Setting, AppError> {
        let row = sqlx::query(
            "INSERT INTO settings (id, category, title, key, value, is_secret, meta, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             ON CONFLICT (id) DO UPDATE SET \
                category = EXCLUDED.category, \
                title = EXCLUDED.title, \
                key = EXCLUDED.key, \
                value = EXCLUDED.value, \
                is_secret = EXCLUDED.is_secret, \
                meta = EXCLUDED.meta, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, category, title, key, value, is_secret, meta, created_at, updated_at, deleted_at",
        )
        .bind(setting.id)
        .bind(setting_category_to_db(setting.category))
        .bind(&setting.title)
        .bind(&setting.key)
        .bind(&setting.value)
        .bind(setting.is_secret)
        .bind(&setting.meta)
        .bind(setting.created_at)
        .bind(setting.updated_at)
        .bind(setting.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        row_to_setting(&row)
    }

    async fn seed_ignore_existing(&self, items: &[SettingSeedItem]) -> Result<usize, AppError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;
        let mut inserted = 0usize;

        for item in items {
            let meta = if item.meta.is_null() {
                serde_json::json!({})
            } else {
                item.meta.clone()
            };
            let res = sqlx::query(
                "INSERT INTO settings (category, title, key, value, is_secret, meta) \
                 VALUES ($1, $2, $3, $4, $5, $6) \
                 ON CONFLICT (key) WHERE deleted_at IS NULL DO NOTHING",
            )
            .bind(setting_category_to_db(item.category))
            .bind(&item.title)
            .bind(&item.key)
            .bind(&item.value)
            .bind(item.is_secret)
            .bind(&meta)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

            if res.rows_affected() > 0 {
                inserted += 1;
            }
        }

        tx.commit().await.map_err(map_db_error)?;
        Ok(inserted)
    }
}
