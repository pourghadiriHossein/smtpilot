use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{AppError, MailLog, MailLogRepository, TrashFilter};

use super::codec::{mail_log_status_from_db, mail_log_status_to_db, trash_sql};
use super::error::map_db_error;
use super::PgStore;

const MAIL_LOG_COLUMNS: &str = "id, mail_account_id, domain_id, user_id, from_email, to_email, \
    subject, body_text, body_html, message_id, dkim_signed, status, smtp_response, \
    created_at, updated_at, deleted_at";

fn row_to_mail_log(row: &sqlx::postgres::PgRow) -> Result<MailLog, AppError> {
    let status_raw: String = row.get("status");
    Ok(MailLog {
        id: row.get("id"),
        mail_account_id: row.get("mail_account_id"),
        domain_id: row.get("domain_id"),
        user_id: row.get("user_id"),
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
impl MailLogRepository for PgStore {
    async fn list(
        &self,
        user_id: Option<Uuid>,
        mail_account_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<MailLog>, AppError> {
        let trash_cond = trash_sql(trash);
        let sql = format!(
            "SELECT {} FROM mail_logs \
             WHERE {} \
             AND ($1::uuid IS NULL OR user_id = $1) \
             AND ($2::uuid IS NULL OR mail_account_id = $2) \
             ORDER BY created_at DESC",
            MAIL_LOG_COLUMNS, trash_cond
        );
        let rows = sqlx::query(&sql)
            .bind(user_id)
            .bind(mail_account_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        rows.iter().map(row_to_mail_log).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<MailLog>, AppError> {
        let sql = format!(
            "SELECT {} FROM mail_logs WHERE id = $1 AND deleted_at IS NULL",
            MAIL_LOG_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(row_to_mail_log).transpose()
    }

    async fn count_sent_today(&self, mail_account_id: Uuid) -> Result<i64, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM mail_logs \
             WHERE mail_account_id = $1 \
               AND deleted_at IS NULL \
               AND created_at >= date_trunc('day', NOW()) \
               AND status IN ('queued', 'dry_run', 'delivered')",
        )
        .bind(mail_account_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(count)
    }

    async fn save(&self, log: MailLog) -> Result<MailLog, AppError> {
        let sql = format!(
            "INSERT INTO mail_logs ( \
                {cols} \
             ) VALUES ( \
                $1, $2, $3, $4, $5, $6, \
                $7, $8, $9, $10, $11, $12, $13, \
                $14, $15, $16 \
             ) \
             ON CONFLICT (id) DO UPDATE SET \
                status = EXCLUDED.status, \
                smtp_response = EXCLUDED.smtp_response, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = MAIL_LOG_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(log.id)
            .bind(log.mail_account_id)
            .bind(log.domain_id)
            .bind(log.user_id)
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
        row_to_mail_log(&row)
    }

    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let res = sqlx::query(
            "UPDATE mail_logs SET deleted_at = NOW(), updated_at = NOW() \
             WHERE id = $1 AND deleted_at IS NULL",
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(res.rows_affected() > 0)
    }
}
