use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, DomainDnsRecord, ManagedDomain, ManagedDomainRepository, TrashFilter,
};

use super::codec::{
    dns_record_type_from_db, dns_record_type_to_db, managed_domain_status_from_db,
    managed_domain_status_to_db, ssl_status_from_db, ssl_status_to_db, trash_sql,
};
use super::error::map_db_error;
use super::PgStore;

fn row_to_domain(row: &sqlx::postgres::PgRow) -> Result<ManagedDomain, AppError> {
    let ssl_raw: String = row.get("ssl_status");
    let status_raw: String = row.get("status");
    Ok(ManagedDomain {
        id: row.get("id"),
        user_id: row.get("user_id"),
        domain: row.get("domain"),
        ssl_status: ssl_status_from_db(&ssl_raw)?,
        privkey_path: row.get("privkey_path"),
        fullchain_path: row.get("fullchain_path"),
        status: managed_domain_status_from_db(&status_raw)?,
        admin_permit: row.get("admin_permit"),
        meta: row.get("meta"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

fn row_to_dns_record(row: &sqlx::postgres::PgRow) -> Result<DomainDnsRecord, AppError> {
    let type_raw: String = row.get("type");
    Ok(DomainDnsRecord {
        id: row.get("id"),
        domain_id: row.get("domain_id"),
        record_type: dns_record_type_from_db(&type_raw)?,
        name: row.get("name"),
        value: row.get("value"),
        ttl: row.get("ttl"),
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
                "SELECT id, user_id, domain, ssl_status, privkey_path, fullchain_path, \
                        status, admin_permit, meta, created_at, updated_at, deleted_at \
                 FROM domains \
                 WHERE {} AND user_id = $1 \
                 ORDER BY created_at DESC",
                trash_cond
            );
            sqlx::query(&sql)
                .bind(uid)
                .fetch_all(&self.pool)
                .await
                .map_err(map_db_error)?
        } else {
            let sql = format!(
                "SELECT id, user_id, domain, ssl_status, privkey_path, fullchain_path, \
                        status, admin_permit, meta, created_at, updated_at, deleted_at \
                 FROM domains \
                 WHERE {} \
                 ORDER BY created_at DESC",
                trash_cond
            );
            sqlx::query(&sql)
                .fetch_all(&self.pool)
                .await
                .map_err(map_db_error)?
        };

        rows.iter().map(row_to_domain).collect()
    }

    async fn find_domain_by_id(&self, id: Uuid) -> Result<Option<ManagedDomain>, AppError> {
        let row = sqlx::query(
            "SELECT id, user_id, domain, ssl_status, privkey_path, fullchain_path, \
                    status, admin_permit, meta, created_at, updated_at, deleted_at \
             FROM domains \
             WHERE id = $1 AND deleted_at IS NULL \
             LIMIT 1",
        )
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
        let row = sqlx::query(
            "SELECT id, user_id, domain, ssl_status, privkey_path, fullchain_path, \
                    status, admin_permit, meta, created_at, updated_at, deleted_at \
             FROM domains \
             WHERE LOWER(domain) = LOWER($1) AND deleted_at IS NULL \
             LIMIT 1",
        )
        .bind(domain.trim())
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.as_ref().map(row_to_domain).transpose()
    }

    async fn save_domain(&self, domain: ManagedDomain) -> Result<ManagedDomain, AppError> {
        let row = sqlx::query(
            "INSERT INTO domains ( \
                id, user_id, domain, ssl_status, privkey_path, fullchain_path, \
                status, admin_permit, meta, created_at, updated_at, deleted_at \
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) \
             ON CONFLICT (id) DO UPDATE SET \
                domain = EXCLUDED.domain, \
                ssl_status = EXCLUDED.ssl_status, \
                privkey_path = EXCLUDED.privkey_path, \
                fullchain_path = EXCLUDED.fullchain_path, \
                status = EXCLUDED.status, \
                admin_permit = EXCLUDED.admin_permit, \
                meta = EXCLUDED.meta, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, user_id, domain, ssl_status, privkey_path, fullchain_path, \
                       status, admin_permit, meta, created_at, updated_at, deleted_at",
        )
        .bind(domain.id)
        .bind(domain.user_id)
        .bind(&domain.domain)
        .bind(ssl_status_to_db(domain.ssl_status))
        .bind(&domain.privkey_path)
        .bind(&domain.fullchain_path)
        .bind(managed_domain_status_to_db(domain.status))
        .bind(domain.admin_permit)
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
            "SELECT id, domain_id, type, name, value, ttl, is_proxied, provider_record_id, \
                    meta, created_at, updated_at, deleted_at \
             FROM domain_dns_records \
             WHERE {} AND domain_id = $1 \
             ORDER BY created_at ASC, type ASC, name ASC",
            trash_cond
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

        let mut saved = Vec::with_capacity(records.len());
        for rec in records {
            let row = sqlx::query(
                "INSERT INTO domain_dns_records ( \
                    id, domain_id, type, name, value, ttl, is_proxied, provider_record_id, \
                    meta, created_at, updated_at, deleted_at \
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) \
                 RETURNING id, domain_id, type, name, value, ttl, is_proxied, provider_record_id, \
                           meta, created_at, updated_at, deleted_at",
            )
            .bind(rec.id)
            .bind(rec.domain_id)
            .bind(dns_record_type_to_db(rec.record_type))
            .bind(&rec.name)
            .bind(&rec.value)
            .bind(rec.ttl)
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
