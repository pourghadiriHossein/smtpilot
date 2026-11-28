use async_trait::async_trait;
use sqlx::{Postgres, Row};
use uuid::Uuid;

use smtpilot_domain::{AppError, User, UserRepository};

use super::codec::{user_status_from_db, user_status_to_db};
use super::error::map_db_error;
use super::PgStore;

fn row_to_user(row: &sqlx::postgres::PgRow) -> Result<User, AppError> {
    let status_raw: String = row.get("status");
    Ok(User {
        id: row.get("id"),
        username: row.get("username"),
        email: row.get("email"),
        country_code: row.get("country_code"),
        phone: row.get("phone"),
        password: row.get("password"),
        status: user_status_from_db(&status_raw)?,
        email_verify_at: row.get("email_verify_at"),
        phone_verify_at: row.get("phone_verify_at"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

#[async_trait]
impl UserRepository for PgStore {
    async fn find_active_by_identifier(&self, identifier: &str) -> Result<Option<User>, AppError> {
        let trimmed = identifier.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }

        let row = sqlx::query(
            "SELECT id, username, email, country_code, phone, password, status, \
                    email_verify_at, phone_verify_at, created_at, updated_at, deleted_at \
             FROM users \
             WHERE deleted_at IS NULL \
               AND ((username IS NOT NULL AND LOWER(username) = LOWER($1)) \
                 OR (email IS NOT NULL AND LOWER(email) = LOWER($1))) \
             LIMIT 1",
        )
        .bind(trimmed)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.as_ref().map(row_to_user).transpose()
    }

    async fn find_active_by_id(&self, id: Uuid) -> Result<Option<User>, AppError> {
        let row = sqlx::query(
            "SELECT id, username, email, country_code, phone, password, status, \
                    email_verify_at, phone_verify_at, created_at, updated_at, deleted_at \
             FROM users \
             WHERE id = $1 AND deleted_at IS NULL \
             LIMIT 1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.as_ref().map(row_to_user).transpose()
    }

    async fn create_user_with_role(&self, user: User, role_key: &str) -> Result<User, AppError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        let row = sqlx::query(
            "INSERT INTO users ( \
                id, username, email, country_code, phone, password, status, \
                email_verify_at, phone_verify_at, created_at, updated_at, deleted_at \
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) \
             RETURNING id, username, email, country_code, phone, password, status, \
                       email_verify_at, phone_verify_at, created_at, updated_at, deleted_at",
        )
        .bind(user.id)
        .bind(&user.username)
        .bind(&user.email)
        .bind(&user.country_code)
        .bind(&user.phone)
        .bind(&user.password)
        .bind(user_status_to_db(user.status))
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
}
