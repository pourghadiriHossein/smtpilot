use smtpilot_api::{
    build_router,
    cli::{
        load_dotenv, parse_args, run_db_command, run_extract_registries, run_local_setup,
        usage_text, CliCommand,
    },
    state::AppState,
};

#[tokio::main]
async fn main() {
    load_dotenv();

    let cmd = match parse_args(std::env::args()) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("{}", err);
            std::process::exit(2);
        }
    };

    match cmd {
        CliCommand::Help => {
            println!("{}", usage_text());
            return;
        }
        CliCommand::ExtractRegistries { output_dir } => {
            if let Err(err) = run_extract_registries(output_dir) {
                eprintln!("Error: {}", err);
                std::process::exit(1);
            }
            return;
        }
        CliCommand::Migrate
        | CliCommand::MigrateFresh { .. }
        | CliCommand::Seed
        | CliCommand::ResetHostLock => {
            if let Err(err) = run_db_command(cmd).await {
                eprintln!("Error: {}", err);
                std::process::exit(1);
            }
            return;
        }
        CliCommand::LocalSetup { force } => {
            if let Err(err) = run_local_setup(force).await {
                eprintln!("Error: {}", err);
                std::process::exit(1);
            }
            return;
        }
        CliCommand::Serve => {}
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "smtpilot_api=info,tower_http=info".into()),
        )
        .init();

    let state = match AppState::build_from_env().await {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("Failed to initialize application state: {}", e);
            std::process::exit(1);
        }
    };
    let watchdog_state = state.clone();
    let interval_secs: u64 = std::env::var("WATCHDOG_INTERVAL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3600);

    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(interval_secs));
        loop {
            ticker.tick().await;
            if let Ok(ips) = watchdog_state
                .sending_ips
                .list(None, smtpilot_domain::TrashFilter::ActiveOnly)
                .await
            {
                for ip in ips {
                    let _ = watchdog_state.sending_ips.check_reputation(ip.id).await;
                }
            }
        }
    });

    let media_cleanup_state = state.clone();
    let media_cleanup_interval_secs: u64 = std::env::var("MEDIA_CLEANUP_INTERVAL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|v| *v > 0)
        .unwrap_or(86_400);

    tokio::spawn(async move {
        let mut ticker =
            tokio::time::interval(std::time::Duration::from_secs(media_cleanup_interval_secs));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            match media_cleanup_state
                .media_cleanup
                .purge_soft_deleted_media()
                .await
            {
                Ok(report) => {
                    if report.scanned > 0 || report.errors > 0 {
                        tracing::info!(
                            scanned = report.scanned,
                            files_deleted = report.files_deleted,
                            records_hard_deleted = report.records_hard_deleted,
                            errors = report.errors,
                            "Completed 24h soft-deleted media cleanup pass"
                        );
                    }
                }
                Err(err) => {
                    tracing::warn!(error = %err, "Soft-deleted media cleanup pass failed");
                }
            }
        }
    });

    let job_worker_state = state.clone();
    let job_worker_interval_secs: u64 = std::env::var("JOB_WORKER_INTERVAL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|v| *v > 0)
        .unwrap_or(5);

    tokio::spawn(async move {
        let mut ticker =
            tokio::time::interval(std::time::Duration::from_secs(job_worker_interval_secs));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            for queue in ["notifications", "default"] {
                if let Err(err) = job_worker_state
                    .job_worker
                    .drain_queue(queue, "api-worker", 25)
                    .await
                {
                    tracing::warn!(queue = queue, error = %err, "Job queue worker pass failed");
                }
            }
        }
    });

    let storage_billing_state = state.clone();
    let storage_billing_interval_secs: u64 = std::env::var("STORAGE_BILLING_INTERVAL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|v| *v > 0)
        .unwrap_or(3600);

    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(
            storage_billing_interval_secs,
        ));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            match storage_billing_state
                .storage_billing
                .run_hourly_billing(chrono::Utc::now())
                .await
            {
                Ok(report) => {
                    if report.users_billed > 0
                        || report.domains_revoked > 0
                        || report.warnings_sent > 0
                        || report.users_purged > 0
                    {
                        tracing::info!(
                            hour_key = %report.hour_key,
                            users_billed = report.users_billed,
                            total_charged_irr = report.total_charged_irr,
                            domains_revoked = report.domains_revoked,
                            warnings_sent = report.warnings_sent,
                            users_purged = report.users_purged,
                            "Completed hourly storage billing pass"
                        );
                    }
                }
                Err(err) => {
                    tracing::warn!(error = %err, "Hourly storage billing pass failed");
                }
            }
        }
    });

    let held_reconcile_state = state.clone();
    let held_reconcile_interval_secs: u64 = std::env::var("HELD_PILO_RECONCILE_INTERVAL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|v| *v > 0)
        .unwrap_or(300);

    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(
            held_reconcile_interval_secs,
        ));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            let cutoff = chrono::Utc::now() - chrono::Duration::minutes(5);
            if let Err(err) = held_reconcile_state
                .asset
                .reconcile_stale_held_pilo(held_reconcile_state.mail_log_repo.as_ref(), cutoff)
                .await
            {
                tracing::warn!(error = %err, "Stale held pilo reconciliation failed");
            }
        }
    });

    let host = std::env::var("HTTP_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = std::env::var("HTTP_PORT").unwrap_or_else(|_| "1234".to_string());
    let addr = format!("{}:{}", host, port);

    tracing::info!("smtpilot API listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind HTTP listener");
    axum::serve(listener, build_router(state))
        .await
        .expect("Axum server failed");
}
