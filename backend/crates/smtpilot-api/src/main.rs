use smtpilot_api::{
    build_router,
    cli::{load_dotenv, parse_args, run_db_command, run_extract_registries, usage_text, CliCommand},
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
