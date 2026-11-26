use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use smtpilot_domain::{AppError, InboundEvent, InboundEventRepository, TrashFilter};

use super::codec::{inbound_event_type_from_db, inbound_event_type_to_db, trash_sql};
use super::error::map_db_error;
use super::PgStore;

#[derive(FromRow)]
struct InboundEventRow {
    id: Uuid,
    tenant_id: Option<Uuid>,
    event_type: String,
    sender_email: String,
    recipient_email: String,
    diagnostic_code: Option<String>,
    raw_summary: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

impl TryFrom<InboundEventRow> for InboundEvent {
    type Error = AppError;

    fn try_from(r: InboundEventRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            tenant_id: r.tenant_id,
            event_type: inbound_event_type_from_db(&r.event_type)?,
            sender_email: r.sender_email,
            recipient_email: r.recipient_email,
            diagnostic_code: r.diagnostic_code,
            raw_summary: r.raw_summary,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        })
    }
}

#[async_trait]
impl InboundEventRepository for PgStore {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<InboundEvent>, AppError> {
        let sql = format!(
            "SELECT id, tenant_id, event_type, sender_email, recipient_email, diagnostic_code, \
             raw_summary, created_at, updated_at, deleted_at \
             FROM inbound_events \
             WHERE {} AND ($1::uuid IS NULL OR tenant_id = $1) \
             ORDER BY created_at DESC",
            trash_sql(trash)
        );

        let rows = sqlx::query_as::<_, InboundEventRow>(&sql)
            .bind(tenant_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        rows.into_iter().map(InboundEvent::try_from).collect()
    }

    async fn save(&self, event: InboundEvent) -> Result<InboundEvent, AppError> {
        let event_type = inbound_event_type_to_db(&event.event_type);
        let row = sqlx::query_as::<_, InboundEventRow>(
            "INSERT INTO inbound_events (id, tenant_id, event_type, sender_email, recipient_email, \
             diagnostic_code, raw_summary, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             ON CONFLICT (id) DO UPDATE SET \
                tenant_id = EXCLUDED.tenant_id, \
                event_type = EXCLUDED.event_type, \
                sender_email = EXCLUDED.sender_email, \
                recipient_email = EXCLUDED.recipient_email, \
                diagnostic_code = EXCLUDED.diagnostic_code, \
                raw_summary = EXCLUDED.raw_summary, \
                created_at = EXCLUDED.created_at, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, tenant_id, event_type, sender_email, recipient_email, \
             diagnostic_code, raw_summary, created_at, updated_at, deleted_at",
        )
        .bind(event.id)
        .bind(event.tenant_id)
        .bind(event_type)
        .bind(&event.sender_email)
        .bind(&event.recipient_email)
        .bind(&event.diagnostic_code)
        .bind(&event.raw_summary)
        .bind(event.created_at)
        .bind(event.updated_at)
        .bind(event.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        InboundEvent::try_from(row)
    }
}
