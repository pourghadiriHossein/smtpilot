use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use smtpilot_domain::{AppError, EmailMessage, EmailMessageRepository, TrashFilter};

use super::codec::{
    count_to_usize, delivery_status_from_db, delivery_status_to_db, stream_type_from_db,
    stream_type_to_db, trash_sql,
};
use super::error::map_db_error;
use super::PgStore;

#[derive(FromRow)]
struct EmailMessageRow {
    id: Uuid,
    tenant_id: Uuid,
    sending_domain_id: Uuid,
    sending_ip_id: Option<Uuid>,
    from_email: String,
    to_email: String,
    subject: String,
    stream_type: String,
    status: String,
    message_id_header: String,
    dkim_signed: bool,
    has_text_fallback: bool,
    has_unsubscribe_header: bool,
    smtp_response: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

impl TryFrom<EmailMessageRow> for EmailMessage {
    type Error = AppError;

    fn try_from(r: EmailMessageRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            tenant_id: r.tenant_id,
            sending_domain_id: r.sending_domain_id,
            sending_ip_id: r.sending_ip_id,
            from_email: r.from_email,
            to_email: r.to_email,
            subject: r.subject,
            stream_type: stream_type_from_db(&r.stream_type)?,
            status: delivery_status_from_db(&r.status)?,
            message_id_header: r.message_id_header,
            dkim_signed: r.dkim_signed,
            has_text_fallback: r.has_text_fallback,
            has_unsubscribe_header: r.has_unsubscribe_header,
            smtp_response: r.smtp_response,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        })
    }
}

#[async_trait]
impl EmailMessageRepository for PgStore {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<EmailMessage>, AppError> {
        let sql = format!(
            "SELECT id, tenant_id, sending_domain_id, sending_ip_id, from_email, to_email, subject, \
             stream_type, status, message_id_header, dkim_signed, has_text_fallback, \
             has_unsubscribe_header, smtp_response, created_at, updated_at, deleted_at \
             FROM email_messages \
             WHERE {} AND ($1::uuid IS NULL OR tenant_id = $1) \
             ORDER BY created_at DESC",
            trash_sql(trash)
        );

        let rows = sqlx::query_as::<_, EmailMessageRow>(&sql)
            .bind(tenant_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        rows.into_iter().map(EmailMessage::try_from).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<EmailMessage>, AppError> {
        let row = sqlx::query_as::<_, EmailMessageRow>(
            "SELECT id, tenant_id, sending_domain_id, sending_ip_id, from_email, to_email, subject, \
             stream_type, status, message_id_header, dkim_signed, has_text_fallback, \
             has_unsubscribe_header, smtp_response, created_at, updated_at, deleted_at \
             FROM email_messages WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.map(EmailMessage::try_from).transpose()
    }

    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM email_messages WHERE deleted_at IS NULL AND tenant_id = $1",
        )
        .bind(tenant_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        count_to_usize(count)
    }

    async fn count_active_by_domain(&self, domain_id: Uuid) -> Result<usize, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM email_messages WHERE deleted_at IS NULL AND sending_domain_id = $1",
        )
        .bind(domain_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        count_to_usize(count)
    }

    async fn count_active_by_ip(&self, ip_id: Uuid) -> Result<usize, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM email_messages WHERE deleted_at IS NULL AND sending_ip_id = $1",
        )
        .bind(ip_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        count_to_usize(count)
    }

    async fn save(&self, msg: EmailMessage) -> Result<EmailMessage, AppError> {
        let stream_type = stream_type_to_db(&msg.stream_type);
        let status = delivery_status_to_db(&msg.status);

        let row = sqlx::query_as::<_, EmailMessageRow>(
            "INSERT INTO email_messages (id, tenant_id, sending_domain_id, sending_ip_id, from_email, to_email, \
             subject, stream_type, status, message_id_header, dkim_signed, has_text_fallback, \
             has_unsubscribe_header, smtp_response, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17) \
             ON CONFLICT (id) DO UPDATE SET \
                tenant_id = EXCLUDED.tenant_id, \
                sending_domain_id = EXCLUDED.sending_domain_id, \
                sending_ip_id = EXCLUDED.sending_ip_id, \
                from_email = EXCLUDED.from_email, \
                to_email = EXCLUDED.to_email, \
                subject = EXCLUDED.subject, \
                stream_type = EXCLUDED.stream_type, \
                status = EXCLUDED.status, \
                message_id_header = EXCLUDED.message_id_header, \
                dkim_signed = EXCLUDED.dkim_signed, \
                has_text_fallback = EXCLUDED.has_text_fallback, \
                has_unsubscribe_header = EXCLUDED.has_unsubscribe_header, \
                smtp_response = EXCLUDED.smtp_response, \
                created_at = EXCLUDED.created_at, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, tenant_id, sending_domain_id, sending_ip_id, from_email, to_email, subject, \
             stream_type, status, message_id_header, dkim_signed, has_text_fallback, \
             has_unsubscribe_header, smtp_response, created_at, updated_at, deleted_at",
        )
        .bind(msg.id)
        .bind(msg.tenant_id)
        .bind(msg.sending_domain_id)
        .bind(msg.sending_ip_id)
        .bind(&msg.from_email)
        .bind(&msg.to_email)
        .bind(&msg.subject)
        .bind(stream_type)
        .bind(status)
        .bind(&msg.message_id_header)
        .bind(msg.dkim_signed)
        .bind(msg.has_text_fallback)
        .bind(msg.has_unsubscribe_header)
        .bind(&msg.smtp_response)
        .bind(msg.created_at)
        .bind(msg.updated_at)
        .bind(msg.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        EmailMessage::try_from(row)
    }
}
