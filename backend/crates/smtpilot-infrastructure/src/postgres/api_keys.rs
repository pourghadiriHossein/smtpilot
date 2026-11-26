use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use smtpilot_domain::{ApiKey, ApiKeyRepository, AppError, TrashFilter};

use super::codec::{count_to_usize, trash_sql};
use super::error::map_db_error;
use super::PgStore;

#[derive(FromRow)]
struct ApiKeyRow {
    id: Uuid,
    tenant_id: Uuid,
    name: String,
    key_prefix: String,
    key_hash: String,
    scopes: Vec<String>,
    last_used_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

impl From<ApiKeyRow> for ApiKey {
    fn from(r: ApiKeyRow) -> Self {
        Self {
            id: r.id,
            tenant_id: r.tenant_id,
            name: r.name,
            key_prefix: r.key_prefix,
            key_hash: r.key_hash,
            scopes: r.scopes,
            last_used_at: r.last_used_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        }
    }
}

#[async_trait]
impl ApiKeyRepository for PgStore {
    async fn list_by_tenant(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ApiKey>, AppError> {
        let sql = format!(
            "SELECT id, tenant_id, name, key_prefix, key_hash, scopes, last_used_at, \
             created_at, updated_at, deleted_at \
             FROM api_keys \
             WHERE {} AND ($1::uuid IS NULL OR tenant_id = $1) \
             ORDER BY created_at DESC",
            trash_sql(trash)
        );

        let rows = sqlx::query_as::<_, ApiKeyRow>(&sql)
            .bind(tenant_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        Ok(rows.into_iter().map(ApiKey::from).collect())
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<ApiKey>, AppError> {
        let row = sqlx::query_as::<_, ApiKeyRow>(
            "SELECT id, tenant_id, name, key_prefix, key_hash, scopes, last_used_at, \
             created_at, updated_at, deleted_at \
             FROM api_keys WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(row.map(ApiKey::from))
    }

    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM api_keys WHERE deleted_at IS NULL AND tenant_id = $1",
        )
        .bind(tenant_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        count_to_usize(count)
    }

    async fn save(&self, key: ApiKey) -> Result<ApiKey, AppError> {
        let row = sqlx::query_as::<_, ApiKeyRow>(
            "INSERT INTO api_keys (id, tenant_id, name, key_prefix, key_hash, scopes, last_used_at, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             ON CONFLICT (id) DO UPDATE SET \
                tenant_id = EXCLUDED.tenant_id, \
                name = EXCLUDED.name, \
                key_prefix = EXCLUDED.key_prefix, \
                key_hash = EXCLUDED.key_hash, \
                scopes = EXCLUDED.scopes, \
                last_used_at = EXCLUDED.last_used_at, \
                created_at = EXCLUDED.created_at, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, tenant_id, name, key_prefix, key_hash, scopes, last_used_at, created_at, updated_at, deleted_at",
        )
        .bind(key.id)
        .bind(key.tenant_id)
        .bind(&key.name)
        .bind(&key.key_prefix)
        .bind(&key.key_hash)
        .bind(&key.scopes)
        .bind(key.last_used_at)
        .bind(key.created_at)
        .bind(key.updated_at)
        .bind(key.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(ApiKey::from(row))
    }
}
