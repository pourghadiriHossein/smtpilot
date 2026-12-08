use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{AppError, MailAccount, MailAccountRepository, TrashFilter};

use super::codec::{mail_account_status_from_db, mail_account_status_to_db, trash_sql};
use super::error::map_db_error;
use super::PgStore;

const MAIL_ACCOUNT_COLUMNS: &str = "id, domain_id, user_id, local_part, email, display_name, \
    password_hash, quota_mb, daily_send_limit, accept_replies, status, last_login_at, \
    created_at, updated_at, deleted_at";

fn row_to_mail_account(row: &sqlx::postgres::PgRow) -> Result<MailAccount, AppError> {
    let status_raw: String = row.get("status");
    Ok(MailAccount {
        id: row.get("id"),
        domain_id: row.get("domain_id"),
        user_id: row.get("user_id"),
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

#[async_trait]
impl MailAccountRepository for PgStore {
    async fn list(
        &self,
        user_id: Option<Uuid>,
        domain_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<MailAccount>, AppError> {
        let trash_cond = trash_sql(trash);
        let sql = format!(
            "SELECT {} FROM mail_accounts \
             WHERE {} \
             AND ($1::uuid IS NULL OR user_id = $1) \
             AND ($2::uuid IS NULL OR domain_id = $2) \
             ORDER BY created_at DESC",
            MAIL_ACCOUNT_COLUMNS, trash_cond
        );
        let rows = sqlx::query(&sql)
            .bind(user_id)
            .bind(domain_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        rows.iter().map(row_to_mail_account).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<MailAccount>, AppError> {
        let sql = format!(
            "SELECT {} FROM mail_accounts WHERE id = $1 AND deleted_at IS NULL",
            MAIL_ACCOUNT_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(row_to_mail_account).transpose()
    }

    async fn find_active_by_email(&self, email: &str) -> Result<Option<MailAccount>, AppError> {
        let normalized = email.trim().to_lowercase();
        let sql = format!(
            "SELECT {} FROM mail_accounts WHERE email = $1 AND deleted_at IS NULL",
            MAIL_ACCOUNT_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(&normalized)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(row_to_mail_account).transpose()
    }

    async fn save(&self, account: MailAccount) -> Result<MailAccount, AppError> {
        let local_part = account.local_part.trim().to_lowercase();
        let email = account.email.trim().to_lowercase();
        let sql = format!(
            "INSERT INTO mail_accounts ( \
                {cols} \
             ) VALUES ( \
                $1, $2, $3, $4, $5, $6, \
                $7, $8, $9, $10, $11, $12, \
                $13, $14, $15 \
             ) \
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
            cols = MAIL_ACCOUNT_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(account.id)
            .bind(account.domain_id)
            .bind(account.user_id)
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
        row_to_mail_account(&row)
    }

    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let res = sqlx::query(
            "UPDATE mail_accounts SET deleted_at = NOW(), updated_at = NOW() \
             WHERE id = $1 AND deleted_at IS NULL",
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(res.rows_affected() > 0)
    }
}
