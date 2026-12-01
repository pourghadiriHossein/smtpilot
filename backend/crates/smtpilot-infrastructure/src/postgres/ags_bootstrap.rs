use std::collections::HashMap;

use async_trait::async_trait;
use uuid::Uuid;

use smtpilot_domain::{
    AdminBootstrapInput, AdminBootstrapResult, AgsBootstrapRepository, AppError, RoleSyncItem,
};

use super::error::map_db_error;
use super::PgStore;

#[async_trait]
impl AgsBootstrapRepository for PgStore {
    async fn ensure_roles_and_sync_super_admin(
        &self,
        roles: &[RoleSyncItem],
        super_admin_key: &str,
    ) -> Result<(Uuid, usize), AppError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        let mut role_ids: HashMap<String, Uuid> = HashMap::new();
        for role in roles {
            let id: Uuid = sqlx::query_scalar(
                "INSERT INTO roles (key, title) \
                 VALUES ($1, $2) \
                 ON CONFLICT (key) WHERE deleted_at IS NULL DO UPDATE SET \
                    title = EXCLUDED.title, \
                    updated_at = NOW() \
                 RETURNING id",
            )
            .bind(&role.key)
            .bind(&role.title)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_error)?;

            role_ids.insert(role.key.clone(), id);
        }

        let super_admin_role_id = role_ids.get(super_admin_key).copied().ok_or_else(|| {
            AppError::Internal(format!(
                "Role '{}' was not found in role.json manifest.",
                super_admin_key
            ))
        })?;

        sqlx::query("DELETE FROM permission_role WHERE role_id = $1")
            .bind(super_admin_role_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        sqlx::query(
            "INSERT INTO permission_role (permission_id, role_id) \
             SELECT id, $1 FROM permissions WHERE deleted_at IS NULL \
             ON CONFLICT DO NOTHING",
        )
        .bind(super_admin_role_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM permission_role WHERE role_id = $1",
        )
        .bind(super_admin_role_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_db_error)?;

        tx.commit().await.map_err(map_db_error)?;
        let assigned = usize::try_from(count).unwrap_or(0);
        Ok((super_admin_role_id, assigned))
    }

    async fn ensure_admin_user_with_super_admin_access(
        &self,
        input: &AdminBootstrapInput,
        super_admin_role_id: Uuid,
    ) -> Result<AdminBootstrapResult, AppError> {
        let username = input
            .username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);
        let email = input
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);

        if username.is_none() && email.is_none() {
            return Err(AppError::validation_single(
                "admin",
                "Either ADMIN_USERNAME or ADMIN_EMAIL must be provided.",
            ));
        }

        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        let existing_id: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM users \
             WHERE deleted_at IS NULL \
               AND (($1::text IS NOT NULL AND username = $1) \
                 OR ($2::text IS NOT NULL AND email = $2)) \
             LIMIT 1",
        )
        .bind(&username)
        .bind(&email)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_db_error)?;

        let (user_id, created) = if let Some(id) = existing_id {
            (id, false)
        } else {
            let effective_username = username
                .or_else(|| email.clone())
                .ok_or_else(|| AppError::Internal("Missing effective username.".to_string()))?;

            let id: Uuid = sqlx::query_scalar(
                "INSERT INTO users (username, email, password, status) \
                 VALUES ($1, $2, $3, 'active') \
                 RETURNING id",
            )
            .bind(&effective_username)
            .bind(&email)
            .bind(&input.password_hash)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_error)?;
            (id, true)
        };

        sqlx::query(
            "INSERT INTO role_user (role_id, user_id) \
             VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(super_admin_role_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        sqlx::query("DELETE FROM permission_user WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        sqlx::query(
            "INSERT INTO permission_user (permission_id, user_id) \
             SELECT permission_id, $1 FROM permission_role WHERE role_id = $2 \
             ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(super_admin_role_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM permission_user WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_db_error)?;

        tx.commit().await.map_err(map_db_error)?;

        Ok(AdminBootstrapResult {
            user_id,
            created,
            assigned_permissions_count: usize::try_from(count).unwrap_or(0),
        })
    }
}
