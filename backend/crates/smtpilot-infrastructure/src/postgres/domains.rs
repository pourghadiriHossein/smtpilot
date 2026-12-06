use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, DomainDnsRecord, ManagedDomain, ManagedDomainRepository, TrashFilter,
};

use super::codec::{
    dns_record_type_from_db, dns_record_type_to_db, dns_verification_status_from_db,
    dns_verification_status_to_db, domain_dns_status_from_db, domain_dns_status_to_db,
    managed_domain_status_from_db, managed_domain_status_to_db, trash_sql,
};
use super::error::map_db_error;
use super::PgStore;

const DOMAIN_COLUMNS: &str = "id, user_id, domain, status, admin_permit, \
    dkim_selector, dkim_public_key, dkim_private_key, \
    mx_verified, spf_verified, dkim_verified, dmarc_verified, dns_status, last_dns_checked_at, \
    bimi_media_id, meta, created_at, updated_at, deleted_at";

const DNS_RECORD_COLUMNS: &str = "id, domain_id, type, name, value, ttl, priority, purpose, \
    verification_status, verified_at, last_checked_at, is_proxied, provider_record_id, \
    meta, created_at, updated_at, deleted_at";

fn row_to_domain(row: &sqlx::postgres::PgRow) -> Result<ManagedDomain, AppError> {
    let status_raw: String = row.get("status");
    let dns_status_raw: String = row.get("dns_status");
    Ok(ManagedDomain {
        id: row.get("id"),
        user_id: row.get("user_id"),
        domain: row.get("domain"),
        status: managed_domain_status_from_db(&status_raw)?,
        admin_permit: row.get("admin_permit"),
        dkim_selector: row.get("dkim_selector"),
        dkim_public_key: row.get("dkim_public_key"),
        dkim_private_key: row.get("dkim_private_key"),
        mx_verified: row.get("mx_verified"),
        spf_verified: row.get("spf_verified"),
        dkim_verified: row.get("dkim_verified"),
        dmarc_verified: row.get("dmarc_verified"),
        dns_status: domain_dns_status_from_db(&dns_status_raw)?,
        last_dns_checked_at: row.get("last_dns_checked_at"),
        bimi_media_id: row.get("bimi_media_id"),
        media_link: smtpilot_domain::build_media_link(row.get("bimi_media_id"), None),
        meta: row.get("meta"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

fn row_to_dns_record(row: &sqlx::postgres::PgRow) -> Result<DomainDnsRecord, AppError> {
    let type_raw: String = row.get("type");
    let ver_raw: String = row.get("verification_status");
    Ok(DomainDnsRecord {
        id: row.get("id"),
        domain_id: row.get("domain_id"),
        record_type: dns_record_type_from_db(&type_raw)?,
        name: row.get("name"),
        value: row.get("value"),
        ttl: row.get("ttl"),
        priority: row.get("priority"),
        purpose: row.get("purpose"),
        verification_status: dns_verification_status_from_db(&ver_raw)?,
        verified_at: row.get("verified_at"),
        last_checked_at: row.get("last_checked_at"),
        is_proxied: row.get("is_proxied"),
        provider_record_id: row.get("provider_record_id"),
        meta: row.get("meta"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

#[async_trait]
impl ManagedDomainRepository for PgStore {
    async fn list_domains(
        &self,
        user_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ManagedDomain>, AppError> {
        let trash_cond = trash_sql(trash);
        let rows = if let Some(uid) = user_id {
            let sql = format!(
                "SELECT {} FROM domains WHERE {} AND user_id = $1 ORDER BY created_at DESC",
                DOMAIN_COLUMNS, trash_cond
            );
            sqlx::query(&sql)
                .bind(uid)
                .fetch_all(&self.pool)
                .await
                .map_err(map_db_error)?
        } else {
            let sql = format!(
                "SELECT {} FROM domains WHERE {} ORDER BY created_at DESC",
                DOMAIN_COLUMNS, trash_cond
            );
            sqlx::query(&sql)
                .fetch_all(&self.pool)
                .await
                .map_err(map_db_error)?
        };

        rows.iter().map(row_to_domain).collect()
    }

    async fn find_domain_by_id(&self, id: Uuid) -> Result<Option<ManagedDomain>, AppError> {
        let sql = format!(
            "SELECT {} FROM domains WHERE id = $1 AND deleted_at IS NULL LIMIT 1",
            DOMAIN_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;

        row.as_ref().map(row_to_domain).transpose()
    }

    async fn find_active_domain_by_name(
        &self,
        domain: &str,
    ) -> Result<Option<ManagedDomain>, AppError> {
        let sql = format!(
            "SELECT {} FROM domains WHERE LOWER(domain) = LOWER($1) AND deleted_at IS NULL LIMIT 1",
            DOMAIN_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(domain.trim())
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;

        row.as_ref().map(row_to_domain).transpose()
    }

    async fn save_domain(&self, domain: ManagedDomain) -> Result<ManagedDomain, AppError> {
        let normalized_domain = domain.domain.trim().to_lowercase();
        let sql = format!(
            "INSERT INTO domains ( \
                {cols} \
             ) VALUES ( \
                $1, $2, $3, $4, $5, \
                $6, $7, $8, \
                $9, $10, $11, $12, $13, $14, \
                $15, $16, $17, $18, $19 \
             ) \
             ON CONFLICT (id) DO UPDATE SET \
                domain = EXCLUDED.domain, \
                status = EXCLUDED.status, \
                admin_permit = EXCLUDED.admin_permit, \
                dkim_selector = EXCLUDED.dkim_selector, \
                dkim_public_key = EXCLUDED.dkim_public_key, \
                dkim_private_key = EXCLUDED.dkim_private_key, \
                mx_verified = EXCLUDED.mx_verified, \
                spf_verified = EXCLUDED.spf_verified, \
                dkim_verified = EXCLUDED.dkim_verified, \
                dmarc_verified = EXCLUDED.dmarc_verified, \
                dns_status = EXCLUDED.dns_status, \
                last_dns_checked_at = EXCLUDED.last_dns_checked_at, \
                bimi_media_id = EXCLUDED.bimi_media_id, \
                meta = EXCLUDED.meta, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = DOMAIN_COLUMNS
        );

        let row = sqlx::query(&sql)
            .bind(domain.id)
            .bind(domain.user_id)
            .bind(&normalized_domain)
            .bind(managed_domain_status_to_db(domain.status))
            .bind(domain.admin_permit)
            .bind(&domain.dkim_selector)
            .bind(&domain.dkim_public_key)
            .bind(&domain.dkim_private_key)
            .bind(domain.mx_verified)
            .bind(domain.spf_verified)
            .bind(domain.dkim_verified)
            .bind(domain.dmarc_verified)
            .bind(domain_dns_status_to_db(domain.dns_status))
            .bind(domain.last_dns_checked_at)
            .bind(domain.bimi_media_id)
            .bind(&domain.meta)
            .bind(domain.created_at)
            .bind(domain.updated_at)
            .bind(domain.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;

        row_to_domain(&row)
    }

    async fn list_dns_records(
        &self,
        domain_id: Uuid,
        trash: TrashFilter,
    ) -> Result<Vec<DomainDnsRecord>, AppError> {
        let trash_cond = trash_sql(trash);
        let sql = format!(
            "SELECT {} FROM domain_dns_records \
             WHERE {} AND domain_id = $1 \
             ORDER BY created_at ASC, type ASC, name ASC",
            DNS_RECORD_COLUMNS, trash_cond
        );
        let rows = sqlx::query(&sql)
            .bind(domain_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        rows.iter().map(row_to_dns_record).collect()
    }

    async fn replace_dns_records(
        &self,
        domain_id: Uuid,
        records: Vec<DomainDnsRecord>,
    ) -> Result<Vec<DomainDnsRecord>, AppError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        sqlx::query("DELETE FROM domain_dns_records WHERE domain_id = $1")
            .bind(domain_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        let insert_sql = format!(
            "INSERT INTO domain_dns_records ({cols}) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17) \
             RETURNING {cols}",
            cols = DNS_RECORD_COLUMNS
        );

        let mut saved = Vec::with_capacity(records.len());
        for rec in records {
            let row = sqlx::query(&insert_sql)
                .bind(rec.id)
                .bind(rec.domain_id)
                .bind(dns_record_type_to_db(rec.record_type))
                .bind(&rec.name)
                .bind(&rec.value)
                .bind(rec.ttl)
                .bind(rec.priority)
                .bind(&rec.purpose)
                .bind(dns_verification_status_to_db(rec.verification_status))
                .bind(rec.verified_at)
                .bind(rec.last_checked_at)
                .bind(rec.is_proxied)
                .bind(&rec.provider_record_id)
                .bind(&rec.meta)
                .bind(rec.created_at)
                .bind(rec.updated_at)
                .bind(rec.deleted_at)
                .fetch_one(&mut *tx)
                .await
                .map_err(map_db_error)?;

            saved.push(row_to_dns_record(&row)?);
        }

        tx.commit().await.map_err(map_db_error)?;
        Ok(saved)
    }
}
