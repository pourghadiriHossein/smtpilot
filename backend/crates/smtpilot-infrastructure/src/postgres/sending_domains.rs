use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use smtpilot_domain::{AppError, SendingDomain, SendingDomainRepository, TrashFilter};

use super::codec::{count_to_usize, domain_status_from_db, domain_status_to_db, trash_sql};
use super::error::map_db_error;
use super::PgStore;

#[derive(FromRow)]
struct SendingDomainRow {
    id: Uuid,
    tenant_id: Uuid,
    ip_pool_id: Option<Uuid>,
    domain: String,
    dkim_selector: String,
    dkim_public_key: String,
    dkim_private_key: String,
    spf_verified: bool,
    dkim_verified: bool,
    dmarc_verified: bool,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

impl TryFrom<SendingDomainRow> for SendingDomain {
    type Error = AppError;

    fn try_from(r: SendingDomainRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            tenant_id: r.tenant_id,
            ip_pool_id: r.ip_pool_id,
            domain: r.domain,
            dkim_selector: r.dkim_selector,
            dkim_public_key: r.dkim_public_key,
            dkim_private_key: r.dkim_private_key,
            spf_verified: r.spf_verified,
            dkim_verified: r.dkim_verified,
            dmarc_verified: r.dmarc_verified,
            status: domain_status_from_db(&r.status)?,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        })
    }
}

#[async_trait]
impl SendingDomainRepository for PgStore {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<SendingDomain>, AppError> {
        let sql = format!(
            "SELECT id, tenant_id, ip_pool_id, domain, dkim_selector, dkim_public_key, dkim_private_key, \
             spf_verified, dkim_verified, dmarc_verified, status, created_at, updated_at, deleted_at \
             FROM sending_domains \
             WHERE {} AND ($1::uuid IS NULL OR tenant_id = $1) \
             ORDER BY created_at DESC",
            trash_sql(trash)
        );

        let rows = sqlx::query_as::<_, SendingDomainRow>(&sql)
            .bind(tenant_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        rows.into_iter().map(SendingDomain::try_from).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<SendingDomain>, AppError> {
        let row = sqlx::query_as::<_, SendingDomainRow>(
            "SELECT id, tenant_id, ip_pool_id, domain, dkim_selector, dkim_public_key, dkim_private_key, \
             spf_verified, dkim_verified, dmarc_verified, status, created_at, updated_at, deleted_at \
             FROM sending_domains WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.map(SendingDomain::try_from).transpose()
    }

    async fn find_by_domain(
        &self,
        tenant_id: Uuid,
        domain: &str,
    ) -> Result<Option<SendingDomain>, AppError> {
        let row = sqlx::query_as::<_, SendingDomainRow>(
            "SELECT id, tenant_id, ip_pool_id, domain, dkim_selector, dkim_public_key, dkim_private_key, \
             spf_verified, dkim_verified, dmarc_verified, status, created_at, updated_at, deleted_at \
             FROM sending_domains WHERE deleted_at IS NULL AND tenant_id = $1 AND domain = $2",
        )
        .bind(tenant_id)
        .bind(domain)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.map(SendingDomain::try_from).transpose()
    }

    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sending_domains WHERE deleted_at IS NULL AND tenant_id = $1",
        )
        .bind(tenant_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        count_to_usize(count)
    }

    async fn count_active_by_pool(&self, ip_pool_id: Uuid) -> Result<usize, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sending_domains WHERE deleted_at IS NULL AND ip_pool_id = $1",
        )
        .bind(ip_pool_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        count_to_usize(count)
    }

    async fn save(&self, domain: SendingDomain) -> Result<SendingDomain, AppError> {
        let status = domain_status_to_db(&domain.status);
        let row = sqlx::query_as::<_, SendingDomainRow>(
            "INSERT INTO sending_domains (id, tenant_id, ip_pool_id, domain, dkim_selector, dkim_public_key, dkim_private_key, \
             spf_verified, dkim_verified, dmarc_verified, status, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) \
             ON CONFLICT (id) DO UPDATE SET \
                tenant_id = EXCLUDED.tenant_id, \
                ip_pool_id = EXCLUDED.ip_pool_id, \
                domain = EXCLUDED.domain, \
                dkim_selector = EXCLUDED.dkim_selector, \
                dkim_public_key = EXCLUDED.dkim_public_key, \
                dkim_private_key = EXCLUDED.dkim_private_key, \
                spf_verified = EXCLUDED.spf_verified, \
                dkim_verified = EXCLUDED.dkim_verified, \
                dmarc_verified = EXCLUDED.dmarc_verified, \
                status = EXCLUDED.status, \
                created_at = EXCLUDED.created_at, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, tenant_id, ip_pool_id, domain, dkim_selector, dkim_public_key, dkim_private_key, \
             spf_verified, dkim_verified, dmarc_verified, status, created_at, updated_at, deleted_at",
        )
        .bind(domain.id)
        .bind(domain.tenant_id)
        .bind(domain.ip_pool_id)
        .bind(&domain.domain)
        .bind(&domain.dkim_selector)
        .bind(&domain.dkim_public_key)
        .bind(&domain.dkim_private_key)
        .bind(domain.spf_verified)
        .bind(domain.dkim_verified)
        .bind(domain.dmarc_verified)
        .bind(status)
        .bind(domain.created_at)
        .bind(domain.updated_at)
        .bind(domain.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        SendingDomain::try_from(row)
    }
}
