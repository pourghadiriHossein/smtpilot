use async_trait::async_trait;
use sqlx::{Postgres, Row};
use uuid::Uuid;

use smtpilot_domain::{AppError, TrashFilter, User, UserRepository};

use super::codec::{
    language_from_db, language_to_db, trash_sql, user_status_from_db, user_status_to_db,
};
use super::error::map_db_error;
use super::PgStore;

const USER_COLUMNS: &str = "id, username, email, country_code, phone, password, status, \
    preferred_language, notify_pricing_changes, email_verify_at, phone_verify_at, \
    created_at, updated_at, deleted_at";

fn row_to_user(row: &sqlx::postgres::PgRow) -> Result<User, AppError> {
    let status_raw: String = row.get("status");
    let lang_raw: String = row.get("preferred_language");
    Ok(User {
        id: row.get("id"),
        username: row.get("username"),
        email: row.get("email"),
        country_code: row.get("country_code"),
        phone: row.get("phone"),
        password: row.get("password"),
        status: user_status_from_db(&status_raw)?,
        preferred_language: language_from_db(&lang_raw)?,
        notify_pricing_changes: row.get("notify_pricing_changes"),
        email_verify_at: row.get("email_verify_at"),
        phone_verify_at: row.get("phone_verify_at"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

#[async_trait]
impl UserRepository for PgStore {
    async fn list_users(&self, trash: TrashFilter) -> Result<Vec<User>, AppError> {
        let trash_cond = trash_sql(trash);
        let sql = format!(
            "SELECT {} FROM users WHERE {} ORDER BY created_at DESC",
            USER_COLUMNS, trash_cond
        );
        let rows = sqlx::query(&sql)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        rows.iter().map(row_to_user).collect()
    }

    async fn find_active_by_identifier(&self, identifier: &str) -> Result<Option<User>, AppError> {
        let trimmed = identifier.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }

        let sql = format!(
            "SELECT {} FROM users \
             WHERE deleted_at IS NULL \
               AND ((username IS NOT NULL AND LOWER(username) = LOWER($1)) \
                 OR (email IS NOT NULL AND LOWER(email) = LOWER($1))) \
             LIMIT 1",
            USER_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(trimmed)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;

        row.as_ref().map(row_to_user).transpose()
    }

    async fn find_active_by_id(&self, id: Uuid) -> Result<Option<User>, AppError> {
        let sql = format!(
            "SELECT {} FROM users WHERE id = $1 AND deleted_at IS NULL LIMIT 1",
            USER_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;

        row.as_ref().map(row_to_user).transpose()
    }

    async fn save_user(&self, user: User) -> Result<User, AppError> {
        let normalized_username = user.username.as_deref().map(|s| s.trim().to_lowercase());
        let normalized_email = user.email.as_deref().map(|s| s.trim().to_lowercase());
        let sql = format!(
            "INSERT INTO users ({cols}) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) \
             ON CONFLICT (id) DO UPDATE SET \
                username = EXCLUDED.username, \
                email = EXCLUDED.email, \
                country_code = EXCLUDED.country_code, \
                phone = EXCLUDED.phone, \
                password = EXCLUDED.password, \
                status = EXCLUDED.status, \
                preferred_language = EXCLUDED.preferred_language, \
                notify_pricing_changes = EXCLUDED.notify_pricing_changes, \
                email_verify_at = EXCLUDED.email_verify_at, \
                phone_verify_at = EXCLUDED.phone_verify_at, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = USER_COLUMNS
        );

        let row = sqlx::query(&sql)
            .bind(user.id)
            .bind(&normalized_username)
            .bind(&normalized_email)
            .bind(&user.country_code)
            .bind(&user.phone)
            .bind(&user.password)
            .bind(user_status_to_db(user.status))
            .bind(language_to_db(user.preferred_language))
            .bind(user.notify_pricing_changes)
            .bind(user.email_verify_at)
            .bind(user.phone_verify_at)
            .bind(user.created_at)
            .bind(user.updated_at)
            .bind(user.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;

        row_to_user(&row)
    }

    async fn create_user_with_role(&self, user: User, role_key: &str) -> Result<User, AppError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;
        let normalized_username = user.username.as_deref().map(|s| s.trim().to_lowercase());
        let normalized_email = user.email.as_deref().map(|s| s.trim().to_lowercase());

        let sql = format!(
            "INSERT INTO users ({cols}) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) \
             RETURNING {cols}",
            cols = USER_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(user.id)
            .bind(&normalized_username)
            .bind(&normalized_email)
            .bind(&user.country_code)
            .bind(&user.phone)
            .bind(&user.password)
            .bind(user_status_to_db(user.status))
            .bind(language_to_db(user.preferred_language))
            .bind(user.notify_pricing_changes)
            .bind(user.email_verify_at)
            .bind(user.phone_verify_at)
            .bind(user.created_at)
            .bind(user.updated_at)
            .bind(user.deleted_at)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_error)?;

        let role_id: Option<Uuid> = sqlx::query_scalar::<Postgres, Uuid>(
            "SELECT id FROM roles WHERE key = $1 AND deleted_at IS NULL LIMIT 1",
        )
        .bind(role_key)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_db_error)?;

        if let Some(rid) = role_id {
            sqlx::query(
                "INSERT INTO role_user (role_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            )
            .bind(rid)
            .bind(user.id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

            sqlx::query(
                "INSERT INTO permission_user (permission_id, user_id) \
                 SELECT permission_id, $1 FROM permission_role WHERE role_id = $2 \
                 ON CONFLICT DO NOTHING",
            )
            .bind(user.id)
            .bind(rid)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;
        }

        tx.commit().await.map_err(map_db_error)?;
        row_to_user(&row)
    }

    async fn get_user_direct_permissions(&self, user_id: Uuid) -> Result<Vec<String>, AppError> {
        sqlx::query_scalar(
            "SELECT p.key \
             FROM permissions p \
             INNER JOIN permission_user pu ON pu.permission_id = p.id \
             WHERE pu.user_id = $1 AND p.deleted_at IS NULL \
             ORDER BY p.key ASC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)
    }

    async fn get_user_roles_and_permissions(
        &self,
        user_id: Uuid,
    ) -> Result<(Vec<String>, Vec<String>), AppError> {
        let roles: Vec<String> = sqlx::query_scalar(
            "SELECT r.key \
             FROM roles r \
             INNER JOIN role_user ru ON ru.role_id = r.id \
             WHERE ru.user_id = $1 AND r.deleted_at IS NULL \
             ORDER BY r.key ASC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        let permissions: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT p.key \
             FROM permissions p \
             WHERE p.deleted_at IS NULL \
               AND ( \
                 EXISTS ( \
                   SELECT 1 FROM permission_user pu \
                   WHERE pu.permission_id = p.id AND pu.user_id = $1 \
                 ) \
                 OR EXISTS ( \
                   SELECT 1 FROM permission_role pr \
                   INNER JOIN role_user ru ON ru.role_id = pr.role_id \
                   INNER JOIN roles r ON r.id = ru.role_id \
                   WHERE pr.permission_id = p.id AND ru.user_id = $1 AND r.deleted_at IS NULL \
                 ) \
               ) \
             ORDER BY p.key ASC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok((roles, permissions))
    }

    async fn sync_user_roles(
        &self,
        user_id: Uuid,
        role_keys: &[String],
    ) -> Result<Vec<String>, AppError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        sqlx::query("DELETE FROM role_user WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        if !role_keys.is_empty() {
            sqlx::query(
                "INSERT INTO role_user (role_id, user_id) \
                 SELECT id, $1 FROM roles WHERE key = ANY($2) AND deleted_at IS NULL \
                 ON CONFLICT DO NOTHING",
            )
            .bind(user_id)
            .bind(role_keys)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;
        }

        let assigned: Vec<String> = sqlx::query_scalar(
            "SELECT r.key \
             FROM roles r \
             INNER JOIN role_user ru ON ru.role_id = r.id \
             WHERE ru.user_id = $1 AND r.deleted_at IS NULL \
             ORDER BY r.key ASC",
        )
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(map_db_error)?;

        tx.commit().await.map_err(map_db_error)?;
        Ok(assigned)
    }

    async fn sync_user_permissions(
        &self,
        user_id: Uuid,
        permission_keys: &[String],
    ) -> Result<Vec<String>, AppError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        sqlx::query("DELETE FROM permission_user WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        if !permission_keys.is_empty() {
            sqlx::query(
                "INSERT INTO permission_user (permission_id, user_id) \
                 SELECT id, $1 FROM permissions WHERE key = ANY($2) AND deleted_at IS NULL \
                 ON CONFLICT DO NOTHING",
            )
            .bind(user_id)
            .bind(permission_keys)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;
        }

        let assigned: Vec<String> = sqlx::query_scalar(
            "SELECT p.key \
             FROM permissions p \
             INNER JOIN permission_user pu ON pu.permission_id = p.id \
             WHERE pu.user_id = $1 AND p.deleted_at IS NULL \
             ORDER BY p.key ASC",
        )
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(map_db_error)?;

        tx.commit().await.map_err(map_db_error)?;
        Ok(assigned)
    }
}
