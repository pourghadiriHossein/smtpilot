use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use smtpilot_domain::{AppError, Suppression, SuppressionRepository, TrashFilter};

use super::codec::{
    count_to_usize, suppression_reason_from_db, suppression_reason_to_db, trash_sql,
};
use super::error::map_db_error;
use super::PgStore;

#[derive(FromRow)]
struct SuppressionRow {
    id: Uuid,
    tenant_id: Uuid,
    email: String,
    reason: String,
    detail: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

impl TryFrom<SuppressionRow> for Suppression {
    type Error = AppError;

    fn try_from(r: SuppressionRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            tenant_id: r.tenant_id,
            email: r.email,
            reason: suppression_reason_from_db(&r.reason)?,
            detail: r.detail,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        })
    }
}

#[async_trait]
impl SuppressionRepository for PgStore {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<Suppression>, AppError> {
        let sql = format!(
            "SELECT id, tenant_id, email, reason, detail, created_at, updated_at, deleted_at \
             FROM suppressions \
             WHERE {} AND ($1::uuid IS NULL OR tenant_id = $1) \
             ORDER BY created_at DESC",
            trash_sql(trash)
        );

        let rows = sqlx::query_as::<_, SuppressionRow>(&sql)
            .bind(tenant_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        rows.into_iter().map(Suppression::try_from).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Suppression>, AppError> {
        let row = sqlx::query_as::<_, SuppressionRow>(
            "SELECT id, tenant_id, email, reason, detail, created_at, updated_at, deleted_at \
             FROM suppressions WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.map(Suppression::try_from).transpose()
    }

    async fn is_suppressed(&self, tenant_id: Uuid, email: &str) -> Result<bool, AppError> {
        let normalized = email.trim().to_lowercase();
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM suppressions WHERE deleted_at IS NULL AND tenant_id = $1 AND email = $2)",
        )
        .bind(tenant_id)
        .bind(normalized)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(exists)
    }

    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM suppressions WHERE deleted_at IS NULL AND tenant_id = $1",
        )
        .bind(tenant_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        count_to_usize(count)
    }

    async fn save(&self, suppression: Suppression) -> Result<Suppression, AppError> {
        let reason = suppression_reason_to_db(&suppression.reason);
        let row = sqlx::query_as::<_, SuppressionRow>(
            "INSERT INTO suppressions (id, tenant_id, email, reason, detail, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
             ON CONFLICT (id) DO UPDATE SET \
                tenant_id = EXCLUDED.tenant_id, \
                email = EXCLUDED.email, \
                reason = EXCLUDED.reason, \
                detail = EXCLUDED.detail, \
                created_at = EXCLUDED.created_at, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, tenant_id, email, reason, detail, created_at, updated_at, deleted_at",
        )
        .bind(suppression.id)
        .bind(suppression.tenant_id)
        .bind(&suppression.email)
        .bind(reason)
        .bind(&suppression.detail)
        .bind(suppression.created_at)
        .bind(suppression.updated_at)
        .bind(suppression.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        Suppression::try_from(row)
    }
}
