use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, PermissionRecord, PermissionRepository, Role, RoleRepository, TrashFilter,
};

use super::codec::trash_sql;
use super::error::map_db_error;
use super::PgStore;

fn row_to_role(row: &sqlx::postgres::PgRow) -> Role {
    Role {
        id: row.get("id"),
        key: row.get("key"),
        title: row.get("title"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    }
}

fn row_to_permission(row: &sqlx::postgres::PgRow) -> PermissionRecord {
    PermissionRecord {
        id: row.get("id"),
        key: row.get("key"),
        title: row.get("title"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    }
}

#[async_trait]
impl RoleRepository for PgStore {
    async fn list_roles(&self, trash: TrashFilter) -> Result<Vec<Role>, AppError> {
        let trash_cond = trash_sql(trash);
        let sql = format!(
            "SELECT id, key, title, created_at, updated_at, deleted_at \
             FROM roles WHERE {} ORDER BY key ASC",
            trash_cond
        );
        let rows = sqlx::query(&sql)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(rows.iter().map(row_to_role).collect())
    }

    async fn find_role_by_id(&self, id: Uuid) -> Result<Option<Role>, AppError> {
        let row = sqlx::query(
            "SELECT id, key, title, created_at, updated_at, deleted_at \
             FROM roles WHERE id = $1 AND deleted_at IS NULL LIMIT 1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(row.as_ref().map(row_to_role))
    }

    async fn find_active_role_by_key(&self, key: &str) -> Result<Option<Role>, AppError> {
        let row = sqlx::query(
            "SELECT id, key, title, created_at, updated_at, deleted_at \
             FROM roles WHERE key = $1 AND deleted_at IS NULL LIMIT 1",
        )
        .bind(key.trim())
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(row.as_ref().map(row_to_role))
    }

    async fn save_role(&self, role: Role) -> Result<Role, AppError> {
        let row = sqlx::query(
            "INSERT INTO roles (id, key, title, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (id) DO UPDATE SET \
                key = EXCLUDED.key, \
                title = EXCLUDED.title, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, key, title, created_at, updated_at, deleted_at",
        )
        .bind(role.id)
        .bind(role.key.trim())
        .bind(role.title.trim())
        .bind(role.created_at)
        .bind(role.updated_at)
        .bind(role.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(row_to_role(&row))
    }

    async fn get_role_permissions(&self, role_id: Uuid) -> Result<Vec<String>, AppError> {
        sqlx::query_scalar(
            "SELECT p.key \
             FROM permissions p \
             INNER JOIN permission_role pr ON pr.permission_id = p.id \
             WHERE pr.role_id = $1 AND p.deleted_at IS NULL \
             ORDER BY p.key ASC",
        )
        .bind(role_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)
    }

    async fn sync_role_permissions(
        &self,
        role_id: Uuid,
        permission_keys: &[String],
    ) -> Result<Vec<String>, AppError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        sqlx::query("DELETE FROM permission_role WHERE role_id = $1")
            .bind(role_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        if !permission_keys.is_empty() {
            sqlx::query(
                "INSERT INTO permission_role (permission_id, role_id) \
                 SELECT id, $1 FROM permissions WHERE key = ANY($2) AND deleted_at IS NULL \
                 ON CONFLICT DO NOTHING",
            )
            .bind(role_id)
            .bind(permission_keys)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;
        }

        let assigned: Vec<String> = sqlx::query_scalar(
            "SELECT p.key \
             FROM permissions p \
             INNER JOIN permission_role pr ON pr.permission_id = p.id \
             WHERE pr.role_id = $1 AND p.deleted_at IS NULL \
             ORDER BY p.key ASC",
        )
        .bind(role_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(map_db_error)?;

        tx.commit().await.map_err(map_db_error)?;
        Ok(assigned)
    }
}

#[async_trait]
impl PermissionRepository for PgStore {
    async fn list_permissions(
        &self,
        trash: TrashFilter,
    ) -> Result<Vec<PermissionRecord>, AppError> {
        let trash_cond = trash_sql(trash);
        let sql = format!(
            "SELECT id, key, title, created_at, updated_at, deleted_at \
             FROM permissions WHERE {} ORDER BY key ASC",
            trash_cond
        );
        let rows = sqlx::query(&sql)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(rows.iter().map(row_to_permission).collect())
    }
}
