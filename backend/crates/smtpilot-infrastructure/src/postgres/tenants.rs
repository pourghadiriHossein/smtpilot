use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use smtpilot_domain::{AppError, Tenant, TenantRepository, TrashFilter};

use super::codec::{
    from_i32_u32, tenant_status_from_db, tenant_status_to_db, to_i32, trash_sql,
};
use super::error::map_db_error;
use super::PgStore;

#[derive(FromRow)]
struct TenantRow {
    id: Uuid,
    name: String,
    slug: String,
    status: String,
    daily_quota: i32,
    monthly_quota: i32,
    sent_today: i32,
    sent_this_month: i32,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

impl TryFrom<TenantRow> for Tenant {
    type Error = AppError;

    fn try_from(r: TenantRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            name: r.name,
            slug: r.slug,
            status: tenant_status_from_db(&r.status)?,
            daily_quota: from_i32_u32(r.daily_quota, "daily_quota")?,
            monthly_quota: from_i32_u32(r.monthly_quota, "monthly_quota")?,
            sent_today: from_i32_u32(r.sent_today, "sent_today")?,
            sent_this_month: from_i32_u32(r.sent_this_month, "sent_this_month")?,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        })
    }
}

#[async_trait]
impl TenantRepository for PgStore {
    async fn list(&self, trash: TrashFilter, search: Option<&str>) -> Result<Vec<Tenant>, AppError> {
        let trash_clause = trash_sql(trash);
        let term = search
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty());

        let sql = format!(
            "SELECT id, name, slug, status, daily_quota, monthly_quota, sent_today, sent_this_month, \
             created_at, updated_at, deleted_at \
             FROM tenants \
             WHERE {} AND ($1::text IS NULL OR name ILIKE '%' || $1 || '%' OR slug ILIKE '%' || $1 || '%') \
             ORDER BY created_at DESC",
            trash_clause
        );

        let rows = sqlx::query_as::<_, TenantRow>(&sql)
            .bind(term)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        rows.into_iter().map(Tenant::try_from).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Tenant>, AppError> {
        let row = sqlx::query_as::<_, TenantRow>(
            "SELECT id, name, slug, status, daily_quota, monthly_quota, sent_today, sent_this_month, \
             created_at, updated_at, deleted_at \
             FROM tenants WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.map(Tenant::try_from).transpose()
    }

    async fn find_by_slug(&self, slug: &str) -> Result<Option<Tenant>, AppError> {
        let row = sqlx::query_as::<_, TenantRow>(
            "SELECT id, name, slug, status, daily_quota, monthly_quota, sent_today, sent_this_month, \
             created_at, updated_at, deleted_at \
             FROM tenants WHERE deleted_at IS NULL AND slug = $1",
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.map(Tenant::try_from).transpose()
    }

    async fn save(&self, tenant: Tenant) -> Result<Tenant, AppError> {
        let status = tenant_status_to_db(&tenant.status);
        let daily_quota = to_i32(tenant.daily_quota, "dailyQuota")?;
        let monthly_quota = to_i32(tenant.monthly_quota, "monthlyQuota")?;
        let sent_today = to_i32(tenant.sent_today, "sentToday")?;
        let sent_this_month = to_i32(tenant.sent_this_month, "sentThisMonth")?;

        let row = sqlx::query_as::<_, TenantRow>(
            "INSERT INTO tenants (id, name, slug, status, daily_quota, monthly_quota, sent_today, sent_this_month, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) \
             ON CONFLICT (id) DO UPDATE SET \
                name = EXCLUDED.name, \
                slug = EXCLUDED.slug, \
                status = EXCLUDED.status, \
                daily_quota = EXCLUDED.daily_quota, \
                monthly_quota = EXCLUDED.monthly_quota, \
                sent_today = EXCLUDED.sent_today, \
                sent_this_month = EXCLUDED.sent_this_month, \
                created_at = EXCLUDED.created_at, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, name, slug, status, daily_quota, monthly_quota, sent_today, sent_this_month, created_at, updated_at, deleted_at",
        )
        .bind(tenant.id)
        .bind(&tenant.name)
        .bind(&tenant.slug)
        .bind(status)
        .bind(daily_quota)
        .bind(monthly_quota)
        .bind(sent_today)
        .bind(sent_this_month)
        .bind(tenant.created_at)
        .bind(tenant.updated_at)
        .bind(tenant.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        Tenant::try_from(row)
    }
}
