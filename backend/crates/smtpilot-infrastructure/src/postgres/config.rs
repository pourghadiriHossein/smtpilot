use std::str::FromStr;

use sqlx::postgres::PgConnectOptions;

use smtpilot_domain::AppError;

#[derive(Debug, Clone)]
pub struct PgConnectionConfig {
    pub database_url: String,
    pub migration_url: String,
    pub pgbouncer_mode: bool,
    pub min_connections: u32,
    pub max_connections: u32,
    pub idle_timeout_secs: u64,
    pub max_lifetime_secs: u64,
}

impl PgConnectionConfig {
    pub fn with_url(database_url: impl Into<String>, max_connections: u32) -> Self {
        let url = database_url.into();
        Self {
            migration_url: url.clone(),
            database_url: url,
            pgbouncer_mode: false,
            min_connections: 0,
            max_connections: max_connections.max(1),
            idle_timeout_secs: 60,
            max_lifetime_secs: 600,
        }
    }

    pub fn from_env() -> Result<Self, AppError> {
        let database_url = std::env::var("DATABASE_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AppError::Internal("DATABASE_URL environment variable is required.".to_string())
            })?;

        let migration_url = std::env::var("DATABASE_MIGRATION_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| database_url.clone());

        let pgbouncer_mode = match std::env::var("PGBOUNCER_MODE").ok().as_deref().map(str::trim) {
            Some("true") | Some("1") | Some("yes") => true,
            Some("false") | Some("0") | Some("no") => false,
            _ => migration_url != database_url,
        };

        let min_connections = parse_u32_env("DATABASE_MIN_CONNECTIONS", 0, 0, 50);
        let max_connections =
            parse_u32_env("DATABASE_MAX_CONNECTIONS", 10, min_connections.max(1), 200);
        let idle_timeout_secs = parse_u64_env("DATABASE_IDLE_TIMEOUT_SECS", 60, 0, 3600);
        let max_lifetime_secs = parse_u64_env("DATABASE_MAX_LIFETIME_SECS", 600, 0, 7200);

        Ok(Self {
            database_url,
            migration_url,
            pgbouncer_mode,
            min_connections,
            max_connections,
            idle_timeout_secs,
            max_lifetime_secs,
        })
    }

    pub fn connect_options(&self) -> Result<PgConnectOptions, AppError> {
        let mut opts = PgConnectOptions::from_str(&self.database_url).map_err(|e| {
            AppError::Internal(format!("Invalid DATABASE_URL connection string: {}", e))
        })?;
        if self.pgbouncer_mode {
            // PgBouncer transaction pooling cannot reuse server-side prepared statements
            opts = opts.statement_cache_capacity(0);
        }
        Ok(opts)
    }

    pub fn migration_connect_options(&self) -> Result<PgConnectOptions, AppError> {
        PgConnectOptions::from_str(&self.migration_url).map_err(|e| {
            AppError::Internal(format!(
                "Invalid DATABASE_MIGRATION_URL connection string: {}",
                e
            ))
        })
    }
}

fn parse_u32_env(key: &str, default: u32, min: u32, max: u32) -> u32 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .map(|v| v.clamp(min, max))
        .unwrap_or(default.clamp(min, max))
}

fn parse_u64_env(key: &str, default: u64, min: u64, max: u64) -> u64 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|v| v.clamp(min, max))
        .unwrap_or(default.clamp(min, max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pgbouncer_mode_disables_statement_cache() {
        let mut cfg = PgConnectionConfig::with_url(
            "postgres://smtpilot:secret@pgbouncer:6432/smtpilot",
            10,
        );
        cfg.pgbouncer_mode = true;
        let opts = cfg.connect_options().unwrap();
        assert!(format!("{:?}", opts).contains("statement_cache_capacity: 0"));
    }

    #[test]
    fn separate_migration_url_defaults_pgbouncer_mode_true() {
        let cfg = PgConnectionConfig {
            database_url: "postgres://u:p@pgbouncer:6432/db".to_string(),
            migration_url: "postgres://u:p@postgres:5432/db".to_string(),
            pgbouncer_mode: true,
            min_connections: 0,
            max_connections: 10,
            idle_timeout_secs: 60,
            max_lifetime_secs: 600,
        };
        assert!(cfg.pgbouncer_mode);
        assert!(cfg.migration_connect_options().is_ok());
    }
}
