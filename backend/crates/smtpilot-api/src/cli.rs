use chrono::Utc;
use std::path::PathBuf;
use uuid::Uuid;

use smtpilot_domain::{Setting, SettingCategory, SettingRepository};
use smtpilot_infrastructure::{PgConnectionConfig, PgStore};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Serve,
    Migrate,
    MigrateFresh { seed: bool, force: bool },
    Seed,
    ResetHostLock,
    LocalSetup { force: bool },
    ExtractRegistries { output_dir: Option<String> },
    Help,
}

pub fn usage_text() -> &'static str {
    "smtpilot-api — Multi-Tenant Outbound ESP & Deliverability Backend

Usage:
  smtpilot-api [COMMAND] [OPTIONS]

Commands:
  serve                         Start HTTP API server and reputation watchdog (default)
  migrate                       Run pending PostgreSQL migrations
  migrate-fresh [OPTIONS]       Drop and recreate public schema, then run all migrations
    --seed                      Seed demo data after migrations complete
    --force                     Required when APP_ENV=production
  seed                          Seed demo data if tenants table is empty
  reset-host-lock               Disable domain-only host lock so IP access works again
  local-setup [OPTIONS]         Populate local wizard setup in DB (admin, example.com, S3/local, skip SSL)
    --force                     Required when APP_ENV=production
  extract-registries [OPTIONS]  Write endpoints.json and permissions.json
    --out <DIR>                 Output directory (default: backend/registries)
  help, -h, --help              Print this help message"
}

pub fn load_dotenv() {
    if dotenvy::dotenv().is_err() {
        let _ = dotenvy::from_filename("../.env");
    }
}

pub fn parse_args<I, S>(args: I) -> Result<CliCommand, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter();
    let _bin = iter.next();
    let rest: Vec<String> = iter.map(|s| s.as_ref().to_string()).collect();

    if rest.is_empty() {
        return Ok(CliCommand::Serve);
    }

    match rest[0].as_str() {
        "serve" => {
            if rest.len() > 1 {
                return Err(format!(
                    "Unexpected argument '{}' for 'serve'. Run with --help for usage.",
                    rest[1]
                ));
            }
            Ok(CliCommand::Serve)
        }
        "migrate" => {
            if rest.len() > 1 {
                return Err(format!(
                    "Unexpected argument '{}' for 'migrate'. Run with --help for usage.",
                    rest[1]
                ));
            }
            Ok(CliCommand::Migrate)
        }
        "migrate-fresh" => {
            let mut seed = false;
            let mut force = false;
            for flag in &rest[1..] {
                match flag.as_str() {
                    "--seed" => seed = true,
                    "--force" => force = true,
                    other => {
                        return Err(format!(
                            "Unknown flag '{}' for 'migrate-fresh'. Run with --help for usage.",
                            other
                        ));
                    }
                }
            }
            Ok(CliCommand::MigrateFresh { seed, force })
        }
        "seed" => {
            if rest.len() > 1 {
                return Err(format!(
                    "Unexpected argument '{}' for 'seed'. Run with --help for usage.",
                    rest[1]
                ));
            }
            Ok(CliCommand::Seed)
        }
        "reset-host-lock" => {
            if rest.len() > 1 {
                return Err(format!(
                    "Unexpected argument '{}' for 'reset-host-lock'. Run with --help for usage.",
                    rest[1]
                ));
            }
            Ok(CliCommand::ResetHostLock)
        }
        "local-setup" => {
            let mut force = false;
            for flag in &rest[1..] {
                match flag.as_str() {
                    "--force" => force = true,
                    other => {
                        return Err(format!(
                            "Unknown flag '{}' for 'local-setup'. Run with --help for usage.",
                            other
                        ));
                    }
                }
            }
            Ok(CliCommand::LocalSetup { force })
        }
        "extract-registries" => {
            let mut output_dir = None;
            let mut idx = 1;
            while idx < rest.len() {
                match rest[idx].as_str() {
                    "--out" => {
                        let val = rest.get(idx + 1).ok_or_else(|| {
                            "Missing directory argument after '--out'.".to_string()
                        })?;
                        output_dir = Some(val.clone());
                        idx += 2;
                    }
                    other => {
                        return Err(format!(
                            "Unknown flag '{}' for 'extract-registries'. Run with --help for usage.",
                            other
                        ));
                    }
                }
            }
            Ok(CliCommand::ExtractRegistries { output_dir })
        }
        "help" | "-h" | "--help" => Ok(CliCommand::Help),
        other => Err(format!(
            "Unknown command: '{}'. Run with --help for usage.",
            other
        )),
    }
}

pub fn run_extract_registries(output_dir: Option<String>) -> Result<(), String> {
    let dir = match output_dir {
        Some(d) => PathBuf::from(d),
        None => crate::registry::default_registries_dir(),
    };

    let (ep_count, perm_count) =
        crate::registry::write_registries(&crate::registered_endpoints(), &dir)?;
    println!(
        "Extracted {} endpoints and {} permissions to {}.",
        ep_count,
        perm_count,
        dir.display()
    );
    Ok(())
}

pub async fn run_db_command(cmd: CliCommand) -> Result<(), String> {
    if let CliCommand::MigrateFresh { force, .. } = cmd {
        if std::env::var("APP_ENV").as_deref() == Ok("production") && !force {
            return Err(
                "Refusing to run migrate-fresh when APP_ENV=production. Pass --force to override."
                    .to_string(),
            );
        }
    }

    let mut pg_cfg = PgConnectionConfig::from_env().map_err(|e| e.to_string())?;
    if std::env::var("DATABASE_MAX_CONNECTIONS").is_err() {
        pg_cfg.max_connections = 5;
    }

    if PgStore::ensure_database_exists(&pg_cfg.migration_url)
        .await
        .map_err(|e| e.to_string())?
    {
        println!("Database created.");
    }

    match cmd {
        CliCommand::Migrate => {
            PgStore::run_migrations_with_config(&pg_cfg)
                .await
                .map_err(|e| e.to_string())?;
            println!("Migrations applied successfully.");
        }
        CliCommand::MigrateFresh { seed, .. } => {
            let mig_cfg = PgConnectionConfig::with_url(&pg_cfg.migration_url, 2);
            let store = PgStore::connect_with_config(&mig_cfg)
                .await
                .map_err(|e| e.to_string())?;
            let seeded = store.migrate_fresh(seed).await.map_err(|e| e.to_string())?;
            println!("Schema reset and migrations applied successfully.");
            if seeded {
                println!("Demo data seeded.");
            }
        }
        CliCommand::Seed => {
            let store = PgStore::connect_with_config(&pg_cfg)
                .await
                .map_err(|e| e.to_string())?;
            let seeded = store
                .seed_demo_data_if_empty()
                .await
                .map_err(|e| e.to_string())?;
            if seeded {
                println!("Demo data seeded.");
            } else {
                println!("Database already contains tenants; skipped seeding.");
            }
        }
        CliCommand::ResetHostLock => {
            let store = PgStore::connect_with_config(&pg_cfg)
                .await
                .map_err(|e| e.to_string())?;
            let now = Utc::now();
            for (key, title, val) in [
                ("dns.enforce_domain_only", "Enforce Domain-Only Access", "false"),
                ("dns.access_mode", "Panel Access Mode", "ip"),
            ] {
                let mut setting = match store
                    .find_active_by_key(key)
                    .await
                    .map_err(|e| e.to_string())?
                {
                    Some(s) => s,
                    None => Setting {
                        id: Uuid::new_v4(),
                        category: SettingCategory::Dns,
                        title: title.to_string(),
                        key: key.to_string(),
                        value: None,
                        is_secret: false,
                        meta: serde_json::json!({}),
                        created_at: now,
                        updated_at: now,
                        deleted_at: None,
                    },
                };
                setting.value = Some(val.to_string());
                setting.updated_at = now;
                store.save(setting).await.map_err(|e| e.to_string())?;
            }
            println!("Host lock disabled (dns.enforce_domain_only=false, dns.access_mode=ip).");
        }
        CliCommand::LocalSetup { .. } => {
            run_local_setup(false).await?;
        }
        CliCommand::Serve | CliCommand::ExtractRegistries { .. } | CliCommand::Help => {}
    }

    Ok(())
}

pub async fn run_local_setup(force: bool) -> Result<(), String> {
    if std::env::var("APP_ENV").as_deref() == Ok("production") && !force {
        return Err(
            "Refusing to run local-setup when APP_ENV=production. Pass --force to override."
                .to_string(),
        );
    }

    let state = crate::state::AppState::build_from_env().await?;
    let admin_username = std::env::var("ADMIN_USERNAME")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "admin".to_string());
    let admin_email = std::env::var("ADMIN_EMAIL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "admin@example.com".to_string());
    let admin_password = std::env::var("ADMIN_PASSWORD")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Admin@123456".to_string());

    state
        .bootstrap_ags_access(
            &crate::registry::default_registries_dir(),
            Some(admin_username.clone()),
            Some(admin_email.clone()),
            Some(admin_password),
        )
        .await?;

    let server = state
        .server
        .setup_local_dev_from_env(&admin_email)
        .await
        .map_err(|e| e.to_string())?;

    println!("Local wizard setup completed successfully.");
    println!("  Admin Username : {}", admin_username);
    println!("  Admin Email    : {}", admin_email);
    println!(
        "  Server Domain  : {} (mail: {}, ipv4: {})",
        server.domain.as_deref().unwrap_or("example.com"),
        server.mail_hostname.as_deref().unwrap_or("mail.example.com"),
        server.ipv4.as_deref().unwrap_or("127.0.0.1")
    );
    println!("  Storage Disk   : {}", server.storage_disk);
    println!("  Server Status  : {:?} (SSL skipped, IP access enabled)", server.status);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_commands_and_flags() {
        assert_eq!(parse_args(["smtpilot-api"]).unwrap(), CliCommand::Serve);
        assert_eq!(
            parse_args(["smtpilot-api", "serve"]).unwrap(),
            CliCommand::Serve
        );
        assert_eq!(
            parse_args(["smtpilot-api", "migrate"]).unwrap(),
            CliCommand::Migrate
        );
        assert_eq!(
            parse_args(["smtpilot-api", "seed"]).unwrap(),
            CliCommand::Seed
        );
        assert_eq!(
            parse_args(["smtpilot-api", "extract-registries"]).unwrap(),
            CliCommand::ExtractRegistries { output_dir: None }
        );
        assert_eq!(
            parse_args(["smtpilot-api", "extract-registries", "--out", "/tmp/reg"]).unwrap(),
            CliCommand::ExtractRegistries {
                output_dir: Some("/tmp/reg".to_string())
            }
        );
        assert_eq!(
            parse_args(["smtpilot-api", "--help"]).unwrap(),
            CliCommand::Help
        );
        assert_eq!(
            parse_args(["smtpilot-api", "help"]).unwrap(),
            CliCommand::Help
        );
        assert_eq!(
            parse_args(["smtpilot-api", "migrate-fresh"]).unwrap(),
            CliCommand::MigrateFresh {
                seed: false,
                force: false
            }
        );
        assert_eq!(
            parse_args(["smtpilot-api", "migrate-fresh", "--force", "--seed"]).unwrap(),
            CliCommand::MigrateFresh {
                seed: true,
                force: true
            }
        );
        assert_eq!(
            parse_args(["smtpilot-api", "local-setup"]).unwrap(),
            CliCommand::LocalSetup { force: false }
        );
        assert_eq!(
            parse_args(["smtpilot-api", "local-setup", "--force"]).unwrap(),
            CliCommand::LocalSetup { force: true }
        );
    }

    #[test]
    fn rejects_unknown_commands_and_flags() {
        assert!(parse_args(["smtpilot-api", "unknown"]).is_err());
        assert!(parse_args(["smtpilot-api", "migrate", "--bad"]).is_err());
        assert!(parse_args(["smtpilot-api", "migrate-fresh", "--bad"]).is_err());
        assert!(parse_args(["smtpilot-api", "extract-registries", "--out"]).is_err());
        assert!(parse_args(["smtpilot-api", "extract-registries", "--bad"]).is_err());
    }
}
