use std::time::Duration;

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use smtpilot_domain::{
    ApiKeyRepository, AppError, EmailMessageRepository, InboundEventRepository, IpPoolRepository,
    SendingDomainRepository, SendingIpRepository, SuppressionRepository, TenantRepository,
};

use crate::demo_seed::build_demo_dataset;

mod api_keys;
mod codec;
mod email_messages;
mod error;
mod inbound_events;
mod ip_pools;
mod sending_domains;
mod sending_ips;
mod suppressions;
mod tenants;
mod webhook_endpoints;

#[derive(Clone)]
pub struct PgStore {
    pool: PgPool,
}

impl PgStore {
    pub async fn connect(database_url: &str, max_connections: u32) -> Result<Self, AppError> {
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .acquire_timeout(Duration::from_secs(10))
            .connect(database_url)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to connect to PostgreSQL: {}", e)))?;
        Ok(Self { pool })
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn run_migrations(&self) -> Result<(), AppError> {
        sqlx::migrate!("../../migrations")
            .run(&self.pool)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to run migrations: {}", e)))?;
        Ok(())
    }

    pub async fn seed_demo_data_if_empty(&self) -> Result<bool, AppError> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tenants")
            .fetch_one(&self.pool)
            .await
            .map_err(error::map_db_error)?;
        if count > 0 {
            return Ok(false);
        }

        let dataset = build_demo_dataset()?;
        for tenant in dataset.tenants {
            TenantRepository::save(self, tenant).await?;
        }
        for pool in dataset.ip_pools {
            IpPoolRepository::save(self, pool).await?;
        }
        for ip in dataset.sending_ips {
            SendingIpRepository::save(self, ip).await?;
        }
        for domain in dataset.sending_domains {
            SendingDomainRepository::save(self, domain).await?;
        }
        for key in dataset.api_keys {
            ApiKeyRepository::save(self, key).await?;
        }
        for msg in dataset.email_messages {
            EmailMessageRepository::save(self, msg).await?;
        }
        for sup in dataset.suppressions {
            SuppressionRepository::save(self, sup).await?;
        }
        for ev in dataset.inbound_events {
            InboundEventRepository::save(self, ev).await?;
        }
        Ok(true)
    }
}
