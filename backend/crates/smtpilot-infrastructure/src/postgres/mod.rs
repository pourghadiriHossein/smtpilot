use std::time::Duration;

use sqlx::migrate::MigrateDatabase;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Postgres};

use smtpilot_domain::{
    ApiKeyRepository, AppError, EmailMessageRepository, InboundEventRepository, IpPoolRepository,
    SendingDomainRepository, SendingIpRepository, SuppressionRepository, TenantRepository,
};

use crate::demo_seed::build_demo_dataset;

mod ags_bootstrap;
mod api_keys;
mod codec;
pub mod config;
mod domains;
mod email_messages;
mod endpoint_registry;
mod error;
mod inbound_events;
mod ip_pools;
mod mail_accounts;
mod mail_logs;
pub mod query_builder;
mod roles;
mod sending_domains;
mod sending_ips;
mod settings;
mod suppressions;
mod tenants;
mod users;
mod webhook_endpoints;

pub use config::PgConnectionConfig;

#[derive(Clone)]
pub struct PgStore {
    pool: PgPool,
}

impl PgStore {
    pub async fn ensure_database_exists(database_url: &str) -> Result<bool, AppError> {
        if !Postgres::database_exists(database_url)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to check database existence: {}", e)))?
        {
            Postgres::create_database(database_url)
                .await
                .map_err(|e| AppError::Internal(format!("Failed to create database: {}", e)))?;
            return Ok(true);
        }
        Ok(false)
    }

    pub async fn connect(database_url: &str, max_connections: u32) -> Result<Self, AppError> {
        let cfg = PgConnectionConfig::with_url(database_url, max_connections);
        Self::connect_with_config(&cfg).await
    }

    pub async fn connect_with_config(cfg: &PgConnectionConfig) -> Result<Self, AppError> {
        let opts = cfg.connect_options()?;
        let mut builder = PgPoolOptions::new()
            .min_connections(cfg.min_connections)
            .max_connections(cfg.max_connections)
            .acquire_timeout(Duration::from_secs(10));

        if cfg.idle_timeout_secs > 0 {
            builder = builder.idle_timeout(Some(Duration::from_secs(cfg.idle_timeout_secs)));
        }
        if cfg.max_lifetime_secs > 0 {
            builder = builder.max_lifetime(Some(Duration::from_secs(cfg.max_lifetime_secs)));
        }

        let pool = builder
            .connect_with(opts)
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

    /// Runs migrations directly against `cfg.migration_url` (bypassing PgBouncer transaction pooling).
    pub async fn run_migrations_with_config(cfg: &PgConnectionConfig) -> Result<(), AppError> {
        let opts = cfg.migration_connect_options()?;
        let migration_pool = PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(Duration::from_secs(15))
            .connect_with(opts)
            .await
            .map_err(|e| {
                AppError::Internal(format!("Failed to connect to migration endpoint: {}", e))
            })?;

        let res = sqlx::migrate!("../../migrations")
            .run(&migration_pool)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to run migrations: {}", e)));
        migration_pool.close().await;
        res
    }

    pub async fn reset_schema(&self) -> Result<(), AppError> {
        for stmt in [
            "DROP SCHEMA IF EXISTS public CASCADE",
            "CREATE SCHEMA public",
            "GRANT ALL ON SCHEMA public TO CURRENT_USER",
            "GRANT ALL ON SCHEMA public TO public",
        ] {
            sqlx::query(stmt)
                .execute(&self.pool)
                .await
                .map_err(error::map_db_error)?;
        }
        Ok(())
    }

    pub async fn migrate_fresh(&self, seed: bool) -> Result<bool, AppError> {
        self.reset_schema().await?;
        self.run_migrations().await?;
        if seed {
            self.seed_demo_data_if_empty().await
        } else {
            Ok(false)
        }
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
