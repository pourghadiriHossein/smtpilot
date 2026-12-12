use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use uuid::Uuid;

use smtpilot_domain::{AppError, AuthenticatedSubject, PlatformService};

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{ok_response, ApiSuccess, HttpError};
use crate::state::AppState;

fn parse_subject_user_id(subject: &AuthenticatedSubject) -> Result<Uuid, HttpError> {
    Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))
}

pub async fn get_admin_storage_usage(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let usage = state.storage_usage.get_admin_usage().await?;
    Ok(ok_response(
        "Storage usage report retrieved.",
        json!({ "usage": usage }),
    ))
}

pub async fn get_my_storage_usage(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let usage = state.storage_usage.get_user_usage(user_id).await?;
    Ok(ok_response(
        "User storage usage retrieved.",
        json!({ "usage": usage }),
    ))
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::Get;
    use PlatformService::Mail;

    registry
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/storage/usage",
                &["storage.read"],
                true,
                true,
            ),
            get_admin_storage_usage,
        )
        .register(
            RegistryEndpoint::new(Get, Mail, "/api/v1/my-storage/usage", &[], true, false),
            get_my_storage_usage,
        )
}
