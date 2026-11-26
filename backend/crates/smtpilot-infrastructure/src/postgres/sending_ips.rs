use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use smtpilot_domain::{AppError, SendingIp, SendingIpRepository, TrashFilter};

use super::codec::{
    count_to_usize, from_i32_u32, from_i32_u8, ip_status_from_db, ip_status_to_db, to_i32,
    trash_sql,
};
use super::error::map_db_error;
use super::PgStore;

#[derive(FromRow)]
struct SendingIpRow {
    id: Uuid,
    ip_pool_id: Uuid,
    ip_address: String,
    ehlo_hostname: String,
    ptr_record: Option<String>,
    fcrdns_valid: bool,
    warmup_stage: i32,
    daily_limit: i32,
    sent_today: i32,
    status: String,
    blacklist_hits: Vec<String>,
    reputation_score: i32,
    last_checked_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

impl TryFrom<SendingIpRow> for SendingIp {
    type Error = AppError;

    fn try_from(r: SendingIpRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            ip_pool_id: r.ip_pool_id,
            ip_address: r.ip_address,
            ehlo_hostname: r.ehlo_hostname,
            ptr_record: r.ptr_record,
            fcrdns_valid: r.fcrdns_valid,
            warmup_stage: from_i32_u8(r.warmup_stage, "warmup_stage")?,
            daily_limit: from_i32_u32(r.daily_limit, "daily_limit")?,
            sent_today: from_i32_u32(r.sent_today, "sent_today")?,
            status: ip_status_from_db(&r.status)?,
            blacklist_hits: r.blacklist_hits,
            reputation_score: from_i32_u8(r.reputation_score, "reputation_score")?,
            last_checked_at: r.last_checked_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        })
    }
}

#[async_trait]
impl SendingIpRepository for PgStore {
    async fn list(
        &self,
        ip_pool_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<SendingIp>, AppError> {
        let sql = format!(
            "SELECT id, ip_pool_id, ip_address, ehlo_hostname, ptr_record, fcrdns_valid, \
             warmup_stage, daily_limit, sent_today, status, blacklist_hits, reputation_score, \
             last_checked_at, created_at, updated_at, deleted_at \
             FROM sending_ips \
             WHERE {} AND ($1::uuid IS NULL OR ip_pool_id = $1) \
             ORDER BY ip_address ASC",
            trash_sql(trash)
        );

        let rows = sqlx::query_as::<_, SendingIpRow>(&sql)
            .bind(ip_pool_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        rows.into_iter().map(SendingIp::try_from).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<SendingIp>, AppError> {
        let row = sqlx::query_as::<_, SendingIpRow>(
            "SELECT id, ip_pool_id, ip_address, ehlo_hostname, ptr_record, fcrdns_valid, \
             warmup_stage, daily_limit, sent_today, status, blacklist_hits, reputation_score, \
             last_checked_at, created_at, updated_at, deleted_at \
             FROM sending_ips WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.map(SendingIp::try_from).transpose()
    }

    async fn find_by_ip(&self, ip_address: &str) -> Result<Option<SendingIp>, AppError> {
        let row = sqlx::query_as::<_, SendingIpRow>(
            "SELECT id, ip_pool_id, ip_address, ehlo_hostname, ptr_record, fcrdns_valid, \
             warmup_stage, daily_limit, sent_today, status, blacklist_hits, reputation_score, \
             last_checked_at, created_at, updated_at, deleted_at \
             FROM sending_ips WHERE deleted_at IS NULL AND ip_address = $1",
        )
        .bind(ip_address)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.map(SendingIp::try_from).transpose()
    }

    async fn count_active_by_pool(&self, ip_pool_id: Uuid) -> Result<usize, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sending_ips WHERE deleted_at IS NULL AND ip_pool_id = $1",
        )
        .bind(ip_pool_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        count_to_usize(count)
    }

    async fn save(&self, ip: SendingIp) -> Result<SendingIp, AppError> {
        let status = ip_status_to_db(&ip.status);
        let daily_limit = to_i32(ip.daily_limit, "dailyLimit")?;
        let sent_today = to_i32(ip.sent_today, "sentToday")?;

        let row = sqlx::query_as::<_, SendingIpRow>(
            "INSERT INTO sending_ips (id, ip_pool_id, ip_address, ehlo_hostname, ptr_record, fcrdns_valid, \
             warmup_stage, daily_limit, sent_today, status, blacklist_hits, reputation_score, \
             last_checked_at, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16) \
             ON CONFLICT (id) DO UPDATE SET \
                ip_pool_id = EXCLUDED.ip_pool_id, \
                ip_address = EXCLUDED.ip_address, \
                ehlo_hostname = EXCLUDED.ehlo_hostname, \
                ptr_record = EXCLUDED.ptr_record, \
                fcrdns_valid = EXCLUDED.fcrdns_valid, \
                warmup_stage = EXCLUDED.warmup_stage, \
                daily_limit = EXCLUDED.daily_limit, \
                sent_today = EXCLUDED.sent_today, \
                status = EXCLUDED.status, \
                blacklist_hits = EXCLUDED.blacklist_hits, \
                reputation_score = EXCLUDED.reputation_score, \
                last_checked_at = EXCLUDED.last_checked_at, \
                created_at = EXCLUDED.created_at, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, ip_pool_id, ip_address, ehlo_hostname, ptr_record, fcrdns_valid, \
             warmup_stage, daily_limit, sent_today, status, blacklist_hits, reputation_score, \
             last_checked_at, created_at, updated_at, deleted_at",
        )
        .bind(ip.id)
        .bind(ip.ip_pool_id)
        .bind(&ip.ip_address)
        .bind(&ip.ehlo_hostname)
        .bind(&ip.ptr_record)
        .bind(ip.fcrdns_valid)
        .bind(i32::from(ip.warmup_stage))
        .bind(daily_limit)
        .bind(sent_today)
        .bind(status)
        .bind(&ip.blacklist_hits)
        .bind(i32::from(ip.reputation_score))
        .bind(ip.last_checked_at)
        .bind(ip.created_at)
        .bind(ip.updated_at)
        .bind(ip.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        SendingIp::try_from(row)
    }
}
