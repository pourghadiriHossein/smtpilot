use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;

use smtpilot_domain::{AppError, Server, ServerRepository};

use super::codec::{
    server_ssl_status_from_db, server_ssl_status_to_db, server_status_from_db, server_status_to_db,
};
use super::error::map_db_error;
use super::PgStore;

fn row_to_server(r: &sqlx::postgres::PgRow) -> Result<Server, AppError> {
    let status_raw: String = r.get("status");
    let ssl_status_raw: String = r.get("ssl_status");
    Ok(Server {
        id: r.get("id"),
        status: server_status_from_db(&status_raw)?,
        domain: r.get("domain"),
        mail_hostname: r.get("mail_hostname"),
        ipv4: r.get("ipv4"),
        ipv6: r.get("ipv6"),
        enforce_domain_only: r.get("enforce_domain_only"),
        ssl_status: server_ssl_status_from_db(&ssl_status_raw)?,
        ssl_certbot_email: r.get("ssl_certbot_email"),
        ssl_privkey_path: r.get("ssl_privkey_path"),
        ssl_fullchain_path: r.get("ssl_fullchain_path"),
        ssl_expires_at: r.get("ssl_expires_at"),
        storage_disk: r.get("storage_disk"),
        meta: r.get("meta"),
        created_at: r.get::<DateTime<Utc>, _>("created_at"),
        updated_at: r.get::<DateTime<Utc>, _>("updated_at"),
        deleted_at: r.get::<Option<DateTime<Utc>>, _>("deleted_at"),
    })
}

#[async_trait]
impl ServerRepository for PgStore {
    async fn get_active(&self) -> Result<Option<Server>, AppError> {
        let row = sqlx::query(
            r#"
            SELECT id, status, domain, mail_hostname, ipv4, ipv6, enforce_domain_only,
                   ssl_status, ssl_certbot_email, ssl_privkey_path, ssl_fullchain_path,
                   ssl_expires_at, storage_disk, meta, created_at, updated_at, deleted_at
            FROM servers
            WHERE deleted_at IS NULL
            ORDER BY created_at ASC
            LIMIT 1
            "#,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.as_ref().map(row_to_server).transpose()
    }

    async fn save(&self, server: Server) -> Result<Server, AppError> {
        let row = sqlx::query(
            r#"
            INSERT INTO servers (
                id, status, domain, mail_hostname, ipv4, ipv6, enforce_domain_only,
                ssl_status, ssl_certbot_email, ssl_privkey_path, ssl_fullchain_path,
                ssl_expires_at, storage_disk, meta, created_at, updated_at, deleted_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
            ON CONFLICT (id) DO UPDATE SET
                status = EXCLUDED.status,
                domain = EXCLUDED.domain,
                mail_hostname = EXCLUDED.mail_hostname,
                ipv4 = EXCLUDED.ipv4,
                ipv6 = EXCLUDED.ipv6,
                enforce_domain_only = EXCLUDED.enforce_domain_only,
                ssl_status = EXCLUDED.ssl_status,
                ssl_certbot_email = EXCLUDED.ssl_certbot_email,
                ssl_privkey_path = EXCLUDED.ssl_privkey_path,
                ssl_fullchain_path = EXCLUDED.ssl_fullchain_path,
                ssl_expires_at = EXCLUDED.ssl_expires_at,
                storage_disk = EXCLUDED.storage_disk,
                meta = EXCLUDED.meta,
                updated_at = EXCLUDED.updated_at,
                deleted_at = EXCLUDED.deleted_at
            RETURNING id, status, domain, mail_hostname, ipv4, ipv6, enforce_domain_only,
                      ssl_status, ssl_certbot_email, ssl_privkey_path, ssl_fullchain_path,
                      ssl_expires_at, storage_disk, meta, created_at, updated_at, deleted_at
            "#,
        )
        .bind(server.id)
        .bind(server_status_to_db(&server.status))
        .bind(&server.domain)
        .bind(&server.mail_hostname)
        .bind(&server.ipv4)
        .bind(&server.ipv6)
        .bind(server.enforce_domain_only)
        .bind(server_ssl_status_to_db(&server.ssl_status))
        .bind(&server.ssl_certbot_email)
        .bind(&server.ssl_privkey_path)
        .bind(&server.ssl_fullchain_path)
        .bind(server.ssl_expires_at)
        .bind(&server.storage_disk)
        .bind(&server.meta)
        .bind(server.created_at)
        .bind(server.updated_at)
        .bind(server.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        row_to_server(&row)
    }
}
