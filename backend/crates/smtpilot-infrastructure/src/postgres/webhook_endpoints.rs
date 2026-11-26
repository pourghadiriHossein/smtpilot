use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use smtpilot_domain::{AppError, TrashFilter, WebhookEndpoint, WebhookEndpointRepository};

use super::codec::{count_to_usize, trash_sql};
use super::error::map_db_error;
use super::PgStore;

#[derive(FromRow)]
struct WebhookEndpointRow {
    id: Uuid,
    tenant_id: Uuid,
    url: String,
    events: Vec<String>,
    secret: String,
    is_active: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

impl From<WebhookEndpointRow> for WebhookEndpoint {
    fn from(r: WebhookEndpointRow) -> Self {
        Self {
            id: r.id,
            tenant_id: r.tenant_id,
            url: r.url,
            events: r.events,
            secret: r.secret,
            is_active: r.is_active,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        }
    }
}

#[async_trait]
impl WebhookEndpointRepository for PgStore {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<WebhookEndpoint>, AppError> {
        let sql = format!(
            "SELECT id, tenant_id, url, events, secret, is_active, created_at, updated_at, deleted_at \
             FROM webhook_endpoints \
             WHERE {} AND ($1::uuid IS NULL OR tenant_id = $1) \
             ORDER BY created_at DESC",
            trash_sql(trash)
        );

        let rows = sqlx::query_as::<_, WebhookEndpointRow>(&sql)
            .bind(tenant_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        Ok(rows.into_iter().map(WebhookEndpoint::from).collect())
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<WebhookEndpoint>, AppError> {
        let row = sqlx::query_as::<_, WebhookEndpointRow>(
            "SELECT id, tenant_id, url, events, secret, is_active, created_at, updated_at, deleted_at \
             FROM webhook_endpoints WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(row.map(WebhookEndpoint::from))
    }

    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM webhook_endpoints WHERE deleted_at IS NULL AND tenant_id = $1",
        )
        .bind(tenant_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        count_to_usize(count)
    }

    async fn save(&self, endpoint: WebhookEndpoint) -> Result<WebhookEndpoint, AppError> {
        let row = sqlx::query_as::<_, WebhookEndpointRow>(
            "INSERT INTO webhook_endpoints (id, tenant_id, url, events, secret, is_active, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) \
             ON CONFLICT (id) DO UPDATE SET \
                tenant_id = EXCLUDED.tenant_id, \
                url = EXCLUDED.url, \
                events = EXCLUDED.events, \
                secret = EXCLUDED.secret, \
                is_active = EXCLUDED.is_active, \
                created_at = EXCLUDED.created_at, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, tenant_id, url, events, secret, is_active, created_at, updated_at, deleted_at",
        )
        .bind(endpoint.id)
        .bind(endpoint.tenant_id)
        .bind(&endpoint.url)
        .bind(&endpoint.events)
        .bind(&endpoint.secret)
        .bind(endpoint.is_active)
        .bind(endpoint.created_at)
        .bind(endpoint.updated_at)
        .bind(endpoint.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(WebhookEndpoint::from(row))
    }
}
