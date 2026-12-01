use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use smtpilot_application::{ChangeOwnPasswordDto, UpdateProfileDto};
use smtpilot_domain::{AppError, AuthenticatedSubject, PlatformService};

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{ok_response, ApiSuccess, HttpError};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginDto {
    #[serde(alias = "email")]
    pub username: String,
    pub password: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgotPasswordDto {
    pub email: String,
}

pub async fn login(
    State(state): State<AppState>,
    Json(dto): Json<LoginDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let result = state
        .auth
        .login_or_register(&dto.username, &dto.password)
        .await?;
    Ok(ok_response("Authenticated successfully.", json!(result)))
}

pub async fn forgot_password(
    State(state): State<AppState>,
    Json(dto): Json<ForgotPasswordDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let normalized_email = state.auth.forgot_password(&dto.email)?;
    Ok(ok_response(
        "Password reset instructions processed.",
        json!({ "email": normalized_email }),
    ))
}

pub async fn me(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let profile = state.auth.me(user_id).await?;
    Ok(ok_response(
        "Current user retrieved.",
        json!({ "user": profile }),
    ))
}

pub async fn update_me(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<UpdateProfileDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let profile = state.auth.update_profile(user_id, dto).await?;
    Ok(ok_response(
        "Profile updated successfully.",
        json!({ "user": profile }),
    ))
}

pub async fn change_password(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<ChangeOwnPasswordDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    state.auth.change_own_password(user_id, dto).await?;
    Ok(ok_response("Password changed successfully.", json!({})))
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Get, Patch, Post};
    use PlatformService::Ags;

    registry
        .register(
            RegistryEndpoint::new(Post, Ags, "/api/v1/auth/login", &[], false, false),
            login,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/auth/forgot-password",
                &[],
                false,
                false,
            ),
            forgot_password,
        )
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/auth/me", &[], true, false),
            me,
        )
        .register(
            RegistryEndpoint::new(Patch, Ags, "/api/v1/auth/me", &[], true, false),
            update_me,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/auth/change-password",
                &[],
                true,
                false,
            ),
            change_password,
        )
}
