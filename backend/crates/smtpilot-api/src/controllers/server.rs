use axum::extract::{Extension, Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Redirect};
use axum::Json;
use serde_json::{json, Value};
use uuid::Uuid;

use smtpilot_application::{
    ResolvedMedia, SetupAdminDto, SetupDomainDto, SetupMailVerifyDto, SetupSslDto,
    SetupStorageDto, UpdateServerDto, VerifyEmailCodeDto,
};
use smtpilot_domain::{AppError, AuthenticatedSubject, PlatformService};

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{ok_response, ApiSuccess, HttpError};
use crate::state::AppState;

pub async fn get_server_status(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let status = state.server.get_public_status().await?;
    Ok(ok_response("Server status retrieved.", json!(status)))
}

pub async fn setup_create_admin(
    State(state): State<AppState>,
    Json(dto): Json<SetupAdminDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let server = state.server.setup_create_admin(dto).await?;
    Ok(ok_response(
        "Super admin user created successfully.",
        json!({ "server": server }),
    ))
}

pub async fn get_server(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let server = state.server.get_server().await?;
    Ok(ok_response(
        "Server record retrieved.",
        json!({ "server": server }),
    ))
}

pub async fn update_server(
    State(state): State<AppState>,
    Json(dto): Json<UpdateServerDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let server = state.server.update_server(dto).await?;
    Ok(ok_response(
        "Server updated successfully.",
        json!({ "server": server }),
    ))
}

pub async fn setup_configure_domain(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<SetupDomainDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let admin_user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let (server, domain, dns_records) = state
        .server
        .setup_configure_domain(admin_user_id, dto)
        .await?;
    Ok(ok_response(
        "Server domain configured and DNS records generated.",
        json!({
            "server": server,
            "domain": domain,
            "dnsRecords": dns_records,
        }),
    ))
}

pub async fn setup_verify_dns(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let (server, result) = state.server.setup_verify_dns().await?;
    Ok(ok_response(
        "Server DNS verification completed.",
        json!({
            "server": server,
            "domain": result.domain,
            "dnsRecords": result.dns_records,
            "verifiedCount": result.verified_count,
            "totalCount": result.total_count,
        }),
    ))
}

pub async fn setup_issue_ssl(
    State(state): State<AppState>,
    Json(dto): Json<SetupSslDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    if dto.r#async {
        let (server, job, task_args) = state.server.start_ssl_job(dto).await?;
        if let Some((domain, email, started_at)) = task_args {
            let server_svc = state.server.clone();
            tokio::spawn(async move {
                server_svc.execute_ssl_job(domain, email, started_at).await;
            });
        }
        return Ok(ok_response(
            "SSL certificate issuance started in background.",
            json!({ "server": server, "sslJob": job }),
        ));
    }
    let (server, output) = state.server.setup_issue_ssl(dto).await?;
    Ok(ok_response(
        "SSL certificate issued via Certbot.",
        json!({ "server": server, "output": output }),
    ))
}

pub async fn setup_verify_mail(
    State(state): State<AppState>,
    Json(dto): Json<SetupMailVerifyDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let (server, report) = state.server.setup_verify_mail(dto).await?;
    Ok(ok_response(
        "Mail readiness verification completed.",
        json!({
            "server": server,
            "report": report,
        }),
    ))
}

pub async fn renew_ssl(
    State(state): State<AppState>,
    Json(dto): Json<SetupSslDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let server = state.server.renew_ssl(dto).await?;
    Ok(ok_response(
        "SSL certificate renewed successfully.",
        json!({ "server": server }),
    ))
}

pub async fn check_mail_readiness(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let report = state.server.check_mail_readiness().await?;
    Ok(ok_response(
        "Mail readiness check completed.",
        json!({ "report": report }),
    ))
}

pub async fn setup_configure_storage(
    State(state): State<AppState>,
    Json(dto): Json<SetupStorageDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let test_only = dto.test_only;
    let server = state.server.setup_configure_storage(dto).await?;
    let msg = if test_only {
        "S3 connection test succeeded."
    } else {
        "Storage configured and verified successfully."
    };
    Ok(ok_response(msg, json!({ "server": server })))
}

pub async fn setup_send_verify_email(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let admin_user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let result = state
        .server
        .setup_send_admin_verification_code(admin_user_id)
        .await?;
    Ok(ok_response(
        "Admin verification code sent to your email.",
        json!(result),
    ))
}

pub async fn setup_verify_email(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<VerifyEmailCodeDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let admin_user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let server = state
        .server
        .setup_verify_admin_email(admin_user_id, &dto.code)
        .await?;
    Ok(ok_response(
        "Admin email verified and server activated.",
        json!({ "server": server }),
    ))
}

pub async fn serve_local_media(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, HttpError> {
    match state.managed_domains.resolve_media(id).await? {
        ResolvedMedia::Bytes { media, bytes } => Ok((
            StatusCode::OK,
            [(header::CONTENT_TYPE, media.mime_type)],
            bytes,
        )
            .into_response()),
        ResolvedMedia::Redirect { url } => Ok(Redirect::temporary(&url).into_response()),
    }
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Get, Patch, Post};
    use PlatformService::Ags;

    registry
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/server/status", &[], false, false),
            get_server_status,
        )
        .register(
            RegistryEndpoint::new(Post, Ags, "/api/v1/server/setup/admin", &[], false, false),
            setup_create_admin,
        )
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/server", &["server.read"], true, true),
            get_server,
        )
        .register(
            RegistryEndpoint::new(Patch, Ags, "/api/v1/server", &["server.update"], true, true),
            update_server,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/server/setup/domain",
                &["server.update"],
                true,
                true,
            ),
            setup_configure_domain,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/server/setup/verify-dns",
                &["server.update"],
                true,
                true,
            ),
            setup_verify_dns,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/server/setup/issue-ssl",
                &["server.update"],
                true,
                true,
            ),
            setup_issue_ssl,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/server/setup/verify-mail",
                &["server.update"],
                true,
                true,
            ),
            setup_verify_mail,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/server/ssl/renew",
                &["server.update"],
                true,
                true,
            ),
            renew_ssl,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Ags,
                "/api/v1/server/mail-check",
                &["server.read"],
                true,
                true,
            ),
            check_mail_readiness,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/server/setup/storage",
                &["server.update"],
                true,
                true,
            ),
            setup_configure_storage,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/server/setup/send-verify-email",
                &["server.update"],
                true,
                true,
            ),
            setup_send_verify_email,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/server/setup/verify-email",
                &["server.update"],
                true,
                true,
            ),
            setup_verify_email,
        )
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/media/{id}", &[], false, false),
            serve_local_media,
        )
}
