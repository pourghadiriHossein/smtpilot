use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, ServerDomain, ServerDomainDnsRecord, ServerDomainRepository, ServerMailAccount,
    ServerMailAccountRepository, ServerMailLog, ServerMailLogRepository, TrashFilter,
};

use super::codec::{
    dns_record_type_from_db, dns_record_type_to_db, dns_verification_status_from_db,
    dns_verification_status_to_db, domain_dns_status_from_db, domain_dns_status_to_db,
    mail_account_status_from_db, mail_account_status_to_db, mail_log_status_from_db,
    mail_log_status_to_db, managed_domain_status_from_db, managed_domain_status_to_db,
    server_ssl_status_from_db, server_ssl_status_to_db, trash_sql,
};
use super::error::map_db_error;
use super::PgStore;

const SERVER_DOMAIN_COLUMNS: &str = "id, domain, ssl_status, privkey_path, fullchain_path, \
    dkim_selector, dkim_public_key, dkim_private_key, mx_verified, spf_verified, dkim_verified, \
    dmarc_verified, dns_status, last_dns_checked_at, status, admin_permit, meta, \
    created_at, updated_at, deleted_at";

const SERVER_DNS_COLUMNS: &str = "id, server_domain_id, type, name, value, ttl, priority, \
    purpose, verification_status, verified_at, last_checked_at, is_proxied, provider_record_id, \
    meta, created_at, updated_at, deleted_at";

const SERVER_MAIL_ACCOUNT_COLUMNS: &str = "id, server_domain_id, local_part, email, display_name, \
    password_hash, quota_mb, daily_send_limit, accept_replies, status, last_login_at, \
    created_at, updated_at, deleted_at";

const SERVER_MAIL_LOG_COLUMNS: &str = "id, server_mail_account_id, server_domain_id, from_email, \
    to_email, subject, body_text, body_html, message_id, dkim_signed, status, smtp_response, \
    created_at, updated_at, deleted_at";

fn row_to_server_domain(row: &sqlx::postgres::PgRow) -> Result<ServerDomain, AppError> {
    let ssl_raw: String = row.get("ssl_status");
    let dns_raw: String = row.get("dns_status");
    let status_raw: String = row.get("status");
    Ok(ServerDomain {
        id: row.get("id"),
        domain: row.get("domain"),
        ssl_status: server_ssl_status_from_db(&ssl_raw)?,
        privkey_path: row.get("privkey_path"),
        fullchain_path: row.get("fullchain_path"),
        dkim_selector: row.get("dkim_selector"),
        dkim_public_key: row.get("dkim_public_key"),
        dkim_private_key: row.get("dkim_private_key"),
        mx_verified: row.get("mx_verified"),
        spf_verified: row.get("spf_verified"),
        dkim_verified: row.get("dkim_verified"),
        dmarc_verified: row.get("dmarc_verified"),
        dns_status: domain_dns_status_from_db(&dns_raw)?,
        last_dns_checked_at: row.get("last_dns_checked_at"),
        status: managed_domain_status_from_db(&status_raw)?,
        admin_permit: row.get("admin_permit"),
        meta: row.get("meta"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

fn row_to_server_dns(row: &sqlx::postgres::PgRow) -> Result<ServerDomainDnsRecord, AppError> {
    let type_raw: String = row.get("type");
    let verif_raw: String = row.get("verification_status");
    Ok(ServerDomainDnsRecord {
        id: row.get("id"),
        server_domain_id: row.get("server_domain_id"),
        record_type: dns_record_type_from_db(&type_raw)?,
        name: row.get("name"),
        value: row.get("value"),
        ttl: row.get("ttl"),
        priority: row.get("priority"),
        purpose: row.get("purpose"),
        verification_status: dns_verification_status_from_db(&verif_raw)?,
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

fn row_to_server_mail_account(row: &sqlx::postgres::PgRow) -> Result<ServerMailAccount, AppError> {
    let status_raw: String = row.get("status");
    Ok(ServerMailAccount {
        id: row.get("id"),
        server_domain_id: row.get("server_domain_id"),
        local_part: row.get("local_part"),
        email: row.get("email"),
        display_name: row.get("display_name"),
        password_hash: row.get("password_hash"),
        quota_mb: row.get("quota_mb"),
        daily_send_limit: row.get("daily_send_limit"),
        accept_replies: row.get("accept_replies"),
        status: mail_account_status_from_db(&status_raw)?,
        last_login_at: row.get("last_login_at"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

fn row_to_server_mail_log(row: &sqlx::postgres::PgRow) -> Result<ServerMailLog, AppError> {
    let status_raw: String = row.get("status");
    Ok(ServerMailLog {
        id: row.get("id"),
        server_mail_account_id: row.get("server_mail_account_id"),
        server_domain_id: row.get("server_domain_id"),
        from_email: row.get("from_email"),
        to_email: row.get("to_email"),
        subject: row.get("subject"),
        body_text: row.get("body_text"),
        body_html: row.get("body_html"),
        message_id: row.get("message_id"),
        dkim_signed: row.get("dkim_signed"),
        status: mail_log_status_from_db(&status_raw)?,
        smtp_response: row.get("smtp_response"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

#[async_trait]
impl ServerDomainRepository for PgStore {
    async fn get_active(&self) -> Result<Option<ServerDomain>, AppError> {
        let sql = format!(
            "SELECT {} FROM server_domains WHERE deleted_at IS NULL ORDER BY created_at ASC LIMIT 1",
            SERVER_DOMAIN_COLUMNS
        );
        let row = sqlx::query(&sql)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(row_to_server_domain).transpose()
    }

    async fn find_active_by_name(&self, domain: &str) -> Result<Option<ServerDomain>, AppError> {
        let normalized = domain.trim().trim_end_matches('.').to_lowercase();
        let sql = format!(
            "SELECT {} FROM server_domains WHERE domain = $1 AND deleted_at IS NULL",
            SERVER_DOMAIN_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(&normalized)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(row_to_server_domain).transpose()
    }

    async fn save_domain(&self, domain: ServerDomain) -> Result<ServerDomain, AppError> {
        let normalized = domain.domain.trim().trim_end_matches('.').to_lowercase();
        let sql = format!(
            "INSERT INTO server_domains ( \
                {cols} \
             ) VALUES ( \
                $1, $2, $3, $4, $5, $6, \
                $7, $8, $9, $10, $11, $12, \
                $13, $14, $15, $16, $17, $18, \
                $19, $20 \
             ) \
             ON CONFLICT (id) DO UPDATE SET \
                domain = EXCLUDED.domain, \
                ssl_status = EXCLUDED.ssl_status, \
                privkey_path = EXCLUDED.privkey_path, \
                fullchain_path = EXCLUDED.fullchain_path, \
                dkim_selector = EXCLUDED.dkim_selector, \
                dkim_public_key = EXCLUDED.dkim_public_key, \
                dkim_private_key = EXCLUDED.dkim_private_key, \
                mx_verified = EXCLUDED.mx_verified, \
                spf_verified = EXCLUDED.spf_verified, \
                dkim_verified = EXCLUDED.dkim_verified, \
                dmarc_verified = EXCLUDED.dmarc_verified, \
                dns_status = EXCLUDED.dns_status, \
                last_dns_checked_at = EXCLUDED.last_dns_checked_at, \
                status = EXCLUDED.status, \
                admin_permit = EXCLUDED.admin_permit, \
                meta = EXCLUDED.meta, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = SERVER_DOMAIN_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(domain.id)
            .bind(&normalized)
            .bind(server_ssl_status_to_db(&domain.ssl_status))
            .bind(&domain.privkey_path)
            .bind(&domain.fullchain_path)
            .bind(&domain.dkim_selector)
            .bind(&domain.dkim_public_key)
            .bind(&domain.dkim_private_key)
            .bind(domain.mx_verified)
            .bind(domain.spf_verified)
            .bind(domain.dkim_verified)
            .bind(domain.dmarc_verified)
            .bind(domain_dns_status_to_db(domain.dns_status))
            .bind(domain.last_dns_checked_at)
            .bind(managed_domain_status_to_db(domain.status))
            .bind(domain.admin_permit)
            .bind(&domain.meta)
            .bind(domain.created_at)
            .bind(domain.updated_at)
            .bind(domain.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        row_to_server_domain(&row)
    }

    async fn list_dns_records(
        &self,
        server_domain_id: Uuid,
        trash: TrashFilter,
    ) -> Result<Vec<ServerDomainDnsRecord>, AppError> {
        let trash_cond = trash_sql(trash);
        let sql = format!(
            "SELECT {} FROM server_domain_dns_records WHERE server_domain_id = $1 AND {} ORDER BY created_at ASC",
            SERVER_DNS_COLUMNS, trash_cond
        );
        let rows = sqlx::query(&sql)
            .bind(server_domain_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        rows.iter().map(row_to_server_dns).collect()
    }

    async fn replace_dns_records(
        &self,
        server_domain_id: Uuid,
        records: Vec<ServerDomainDnsRecord>,
    ) -> Result<Vec<ServerDomainDnsRecord>, AppError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;
        sqlx::query(
            "UPDATE server_domain_dns_records SET deleted_at = NOW(), updated_at = NOW() \
             WHERE server_domain_id = $1 AND deleted_at IS NULL",
        )
        .bind(server_domain_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        let sql = format!(
            "INSERT INTO server_domain_dns_records ({cols}) VALUES \
             ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17) \
             RETURNING {cols}",
            cols = SERVER_DNS_COLUMNS
        );
        let mut saved = Vec::with_capacity(records.len());
        for rec in records {
            let row = sqlx::query(&sql)
                .bind(rec.id)
                .bind(server_domain_id)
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
            saved.push(row_to_server_dns(&row)?);
        }
        tx.commit().await.map_err(map_db_error)?;
        Ok(saved)
    }

    async fn save_dns_record(
        &self,
        rec: ServerDomainDnsRecord,
    ) -> Result<ServerDomainDnsRecord, AppError> {
        let sql = format!(
            "INSERT INTO server_domain_dns_records ({cols}) VALUES \
             ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17) \
             ON CONFLICT (id) DO UPDATE SET \
                type = EXCLUDED.type, \
                name = EXCLUDED.name, \
                value = EXCLUDED.value, \
                ttl = EXCLUDED.ttl, \
                priority = EXCLUDED.priority, \
                purpose = EXCLUDED.purpose, \
                verification_status = EXCLUDED.verification_status, \
                verified_at = EXCLUDED.verified_at, \
                last_checked_at = EXCLUDED.last_checked_at, \
                is_proxied = EXCLUDED.is_proxied, \
                provider_record_id = EXCLUDED.provider_record_id, \
                meta = EXCLUDED.meta, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = SERVER_DNS_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(rec.id)
            .bind(rec.server_domain_id)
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
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        row_to_server_dns(&row)
    }
}

#[async_trait]
impl ServerMailAccountRepository for PgStore {
    async fn list(
        &self,
        server_domain_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ServerMailAccount>, AppError> {
        let trash_cond = trash_sql(trash);
        let sql = format!(
            "SELECT {} FROM server_mail_accounts \
             WHERE {} AND ($1::uuid IS NULL OR server_domain_id = $1) \
             ORDER BY created_at DESC",
            SERVER_MAIL_ACCOUNT_COLUMNS, trash_cond
        );
        let rows = sqlx::query(&sql)
            .bind(server_domain_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        rows.iter().map(row_to_server_mail_account).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<ServerMailAccount>, AppError> {
        let sql = format!(
            "SELECT {} FROM server_mail_accounts WHERE id = $1 AND deleted_at IS NULL",
            SERVER_MAIL_ACCOUNT_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(row_to_server_mail_account).transpose()
    }

    async fn find_active_by_email(
        &self,
        email: &str,
    ) -> Result<Option<ServerMailAccount>, AppError> {
        let normalized = email.trim().to_lowercase();
        let sql = format!(
            "SELECT {} FROM server_mail_accounts WHERE email = $1 AND deleted_at IS NULL",
            SERVER_MAIL_ACCOUNT_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(&normalized)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(row_to_server_mail_account).transpose()
    }

    async fn save(&self, account: ServerMailAccount) -> Result<ServerMailAccount, AppError> {
        let local_part = account.local_part.trim().to_lowercase();
        let email = account.email.trim().to_lowercase();
        let sql = format!(
            "INSERT INTO server_mail_accounts ({cols}) VALUES \
             ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) \
             ON CONFLICT (id) DO UPDATE SET \
                local_part = EXCLUDED.local_part, \
                email = EXCLUDED.email, \
                display_name = EXCLUDED.display_name, \
                password_hash = EXCLUDED.password_hash, \
                quota_mb = EXCLUDED.quota_mb, \
                daily_send_limit = EXCLUDED.daily_send_limit, \
                accept_replies = EXCLUDED.accept_replies, \
                status = EXCLUDED.status, \
                last_login_at = EXCLUDED.last_login_at, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = SERVER_MAIL_ACCOUNT_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(account.id)
            .bind(account.server_domain_id)
            .bind(&local_part)
            .bind(&email)
            .bind(&account.display_name)
            .bind(&account.password_hash)
            .bind(account.quota_mb)
            .bind(account.daily_send_limit)
            .bind(account.accept_replies)
            .bind(mail_account_status_to_db(&account.status))
            .bind(account.last_login_at)
            .bind(account.created_at)
            .bind(account.updated_at)
            .bind(account.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        row_to_server_mail_account(&row)
    }

    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let res = sqlx::query(
            "UPDATE server_mail_accounts SET deleted_at = NOW(), updated_at = NOW() \
             WHERE id = $1 AND deleted_at IS NULL",
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(res.rows_affected() > 0)
    }
}

#[async_trait]
impl ServerMailLogRepository for PgStore {
    async fn list(
        &self,
        server_mail_account_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ServerMailLog>, AppError> {
        let trash_cond = trash_sql(trash);
        let sql = format!(
            "SELECT {} FROM server_mail_logs \
             WHERE {} AND ($1::uuid IS NULL OR server_mail_account_id = $1) \
             ORDER BY created_at DESC",
            SERVER_MAIL_LOG_COLUMNS, trash_cond
        );
        let rows = sqlx::query(&sql)
            .bind(server_mail_account_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        rows.iter().map(row_to_server_mail_log).collect()
    }

    async fn count_sent_today(&self, server_mail_account_id: Uuid) -> Result<i64, AppError> {
        let row = sqlx::query(
            "SELECT COUNT(*)::bigint AS cnt FROM server_mail_logs \
             WHERE server_mail_account_id = $1 AND deleted_at IS NULL \
             AND created_at >= date_trunc('day', NOW() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'",
        )
        .bind(server_mail_account_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(row.get("cnt"))
    }

    async fn save(&self, log: ServerMailLog) -> Result<ServerMailLog, AppError> {
        let sql = format!(
            "INSERT INTO server_mail_logs ({cols}) VALUES \
             ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15) \
             ON CONFLICT (id) DO UPDATE SET \
                status = EXCLUDED.status, \
                smtp_response = EXCLUDED.smtp_response, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = SERVER_MAIL_LOG_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(log.id)
            .bind(log.server_mail_account_id)
            .bind(log.server_domain_id)
            .bind(&log.from_email)
            .bind(&log.to_email)
            .bind(&log.subject)
            .bind(&log.body_text)
            .bind(&log.body_html)
            .bind(&log.message_id)
            .bind(log.dkim_signed)
            .bind(mail_log_status_to_db(&log.status))
            .bind(&log.smtp_response)
            .bind(log.created_at)
            .bind(log.updated_at)
            .bind(log.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        row_to_server_mail_log(&row)
    }
}
