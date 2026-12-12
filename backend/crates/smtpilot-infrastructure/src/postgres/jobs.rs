use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{AppError, JobQueueRepository, JobStatus, QueueJob};

use super::codec::{job_status_from_db, job_status_to_db};
use super::error::map_db_error;
use super::PgStore;

const JOB_COLUMNS: &str = "id, queue, job_type, payload, status, attempts, max_attempts, \
    available_at, locked_at, locked_by, completed_at, last_error, created_at, updated_at, deleted_at";

fn row_to_job(row: &sqlx::postgres::PgRow) -> Result<QueueJob, AppError> {
    let status_raw: String = row.get("status");
    Ok(QueueJob {
        id: row.get("id"),
        queue: row.get("queue"),
        job_type: row.get("job_type"),
        payload: row.get("payload"),
        status: job_status_from_db(&status_raw)?,
        attempts: row.get("attempts"),
        max_attempts: row.get("max_attempts"),
        available_at: row.get("available_at"),
        locked_at: row.get("locked_at"),
        locked_by: row.get("locked_by"),
        completed_at: row.get("completed_at"),
        last_error: row.get("last_error"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

#[async_trait]
impl JobQueueRepository for PgStore {
    async fn enqueue(&self, job: QueueJob) -> Result<QueueJob, AppError> {
        let sql = format!(
            "INSERT INTO jobs ({cols}) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15) \
             RETURNING {cols}",
            cols = JOB_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(job.id)
            .bind(&job.queue)
            .bind(&job.job_type)
            .bind(&job.payload)
            .bind(job_status_to_db(job.status))
            .bind(job.attempts)
            .bind(job.max_attempts)
            .bind(job.available_at)
            .bind(job.locked_at)
            .bind(&job.locked_by)
            .bind(job.completed_at)
            .bind(&job.last_error)
            .bind(job.created_at)
            .bind(job.updated_at)
            .bind(job.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        row_to_job(&row)
    }

    async fn claim_next(&self, queue: &str, worker_id: &str) -> Result<Option<QueueJob>, AppError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;
        let candidate_id: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM jobs \
             WHERE queue = $1 \
               AND status = 'pending' \
               AND deleted_at IS NULL \
               AND available_at <= NOW() \
             ORDER BY available_at ASC, created_at ASC \
             FOR UPDATE SKIP LOCKED \
             LIMIT 1",
        )
        .bind(queue)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_db_error)?;

        let Some(job_id) = candidate_id else {
            tx.commit().await.map_err(map_db_error)?;
            return Ok(None);
        };

        let sql = format!(
            "UPDATE jobs \
             SET status = 'processing', \
                 attempts = attempts + 1, \
                 locked_at = NOW(), \
                 locked_by = $2, \
                 updated_at = NOW() \
             WHERE id = $1 \
             RETURNING {cols}",
            cols = JOB_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(job_id)
            .bind(worker_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_error)?;

        tx.commit().await.map_err(map_db_error)?;
        row_to_job(&row).map(Some)
    }

    async fn mark_completed(&self, id: Uuid) -> Result<(), AppError> {
        let now = Utc::now();
        sqlx::query(
            "UPDATE jobs \
             SET status = 'completed', completed_at = $2, updated_at = $2 \
             WHERE id = $1",
        )
        .bind(id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(())
    }

    async fn mark_failed(
        &self,
        id: Uuid,
        error: &str,
        retry_at: Option<DateTime<Utc>>,
    ) -> Result<(), AppError> {
        let now = Utc::now();
        if let Some(next_at) = retry_at {
            sqlx::query(
                "UPDATE jobs \
                 SET status = CASE WHEN attempts >= max_attempts THEN 'failed' ELSE 'pending' END, \
                     available_at = $3, \
                     locked_at = NULL, \
                     locked_by = NULL, \
                     last_error = $2, \
                     updated_at = $4 \
                 WHERE id = $1",
            )
            .bind(id)
            .bind(error)
            .bind(next_at)
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(map_db_error)?;
        } else {
            sqlx::query(
                "UPDATE jobs \
                 SET status = 'failed', \
                     locked_at = NULL, \
                     locked_by = NULL, \
                     last_error = $2, \
                     updated_at = $3 \
                 WHERE id = $1",
            )
            .bind(id)
            .bind(error)
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(map_db_error)?;
        }
        Ok(())
    }

    async fn list(
        &self,
        queue: Option<&str>,
        status: Option<JobStatus>,
    ) -> Result<Vec<QueueJob>, AppError> {
        let status_str = status.map(job_status_to_db);
        let sql = format!(
            "SELECT {} FROM jobs \
             WHERE deleted_at IS NULL \
               AND ($1::text IS NULL OR queue = $1) \
               AND ($2::text IS NULL OR status = $2) \
             ORDER BY created_at DESC",
            JOB_COLUMNS
        );
        let rows = sqlx::query(&sql)
            .bind(queue)
            .bind(status_str)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        rows.iter().map(row_to_job).collect()
    }
}
