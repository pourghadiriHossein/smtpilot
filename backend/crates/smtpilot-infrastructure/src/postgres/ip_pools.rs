use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use smtpilot_domain::{AppError, IpPool, IpPoolRepository, TrashFilter};

use super::codec::{stream_type_from_db, stream_type_to_db, trash_sql};
use super::error::map_db_error;
use super::PgStore;

#[derive(FromRow)]
struct IpPoolRow {
    id: Uuid,
    name: String,
    stream_type: String,
    description: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

impl TryFrom<IpPoolRow> for IpPool {
    type Error = AppError;

    fn try_from(r: IpPoolRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            name: r.name,
            stream_type: stream_type_from_db(&r.stream_type)?,
            description: r.description,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        })
    }
}

#[async_trait]
impl IpPoolRepository for PgStore {
    async fn list(&self, trash: TrashFilter) -> Result<Vec<IpPool>, AppError> {
        let sql = format!(
            "SELECT id, name, stream_type, description, created_at, updated_at, deleted_at \
             FROM ip_pools WHERE {} ORDER BY created_at DESC",
            trash_sql(trash)
        );

        let rows = sqlx::query_as::<_, IpPoolRow>(&sql)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;

        rows.into_iter().map(IpPool::try_from).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<IpPool>, AppError> {
        let row = sqlx::query_as::<_, IpPoolRow>(
            "SELECT id, name, stream_type, description, created_at, updated_at, deleted_at \
             FROM ip_pools WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.map(IpPool::try_from).transpose()
    }

    async fn find_active_by_name(&self, name: &str) -> Result<Option<IpPool>, AppError> {
        let row = sqlx::query_as::<_, IpPoolRow>(
            "SELECT id, name, stream_type, description, created_at, updated_at, deleted_at \
             FROM ip_pools WHERE deleted_at IS NULL AND name = $1",
        )
        .bind(name)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.map(IpPool::try_from).transpose()
    }

    async fn save(&self, pool: IpPool) -> Result<IpPool, AppError> {
        let stream_type = stream_type_to_db(&pool.stream_type);
        let row = sqlx::query_as::<_, IpPoolRow>(
            "INSERT INTO ip_pools (id, name, stream_type, description, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (id) DO UPDATE SET \
                name = EXCLUDED.name, \
                stream_type = EXCLUDED.stream_type, \
                description = EXCLUDED.description, \
                created_at = EXCLUDED.created_at, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING id, name, stream_type, description, created_at, updated_at, deleted_at",
        )
        .bind(pool.id)
        .bind(&pool.name)
        .bind(stream_type)
        .bind(&pool.description)
        .bind(pool.created_at)
        .bind(pool.updated_at)
        .bind(pool.deleted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        IpPool::try_from(row)
    }
}
