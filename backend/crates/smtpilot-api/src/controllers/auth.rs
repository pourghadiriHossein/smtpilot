use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use smtpilot_application::{
    ChangeOwnPasswordDto, ResetPasswordDto, UpdateProfileDto, UpsertUserProfileDto,
    VerifyEmailCodeDto,
};
use smtpilot_domain::{AppError, AuthenticatedSubject, Language, PlatformService};

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{ok_response, ApiSuccess, HttpError};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginDto {
    #[serde(alias = "email")]
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub language: Option<Language>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgotPasswordDto {
    pub email: String,
}

fn resolve_login_language(
    headers: &axum::http::HeaderMap,
    explicit: Option<Language>,
) -> Language {
    if let Some(lang) = explicit {
        return lang;
    }
    let raw = headers
        .get(axum::http::header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if raw.starts_with("en") {
        Language::En
    } else {
        Language::Fa
    }
}

pub async fn login(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Json(dto): Json<LoginDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let lang = resolve_login_language(&headers, dto.language);
    let result = state
        .auth
        .login_or_register(&dto.username, &dto.password, lang)
        .await?;
    Ok(ok_response("Authenticated successfully.", json!(result)))
}

fn resolve_request_language(headers: &axum::http::HeaderMap) -> smtpilot_domain::Language {
    let raw = headers
        .get(axum::http::header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("en")
        .trim()
        .to_ascii_lowercase();
    if raw.starts_with("fa") {
        smtpilot_domain::Language::Fa
    } else {
        smtpilot_domain::Language::En
    }
}

pub async fn forgot_password(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Json(dto): Json<ForgotPasswordDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let lang = resolve_request_language(&headers);
    let result = state.auth.forgot_password(&dto.email, lang).await?;
    Ok(ok_response(
        "Password reset code sent to your verified email.",
        json!(result),
    ))
}

pub async fn reset_password(
    State(state): State<AppState>,
    Json(dto): Json<ResetPasswordDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    state.auth.reset_password(dto).await?;
    Ok(ok_response("Password reset successfully.", json!({})))
}

pub async fn send_verify_email(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Extension(subject): Extension<AuthenticatedSubject>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let lang = resolve_request_language(&headers);
    let result = state.auth.send_verify_email(user_id, lang).await?;
    Ok(ok_response(
        "Verification code sent to your email.",
        json!(result),
    ))
}

pub async fn verify_email(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<VerifyEmailCodeDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let profile = state.auth.verify_email(user_id, &dto.code).await?;
    Ok(ok_response(
        "Email verified successfully.",
        json!({ "user": profile }),
    ))
}

pub async fn request_password_change_code(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Extension(subject): Extension<AuthenticatedSubject>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let lang = resolve_request_language(&headers);
    let result = state.auth.request_password_change_code(user_id, lang).await?;
    Ok(ok_response(
        "Password change verification code sent to your email.",
        json!(result),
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

pub async fn get_my_profile(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let profile = state.user_profiles.get_by_user_id(user_id).await?;
    Ok(ok_response(
        "User profile retrieved.",
        json!({ "profile": profile }),
    ))
}

pub async fn upsert_my_profile(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<UpsertUserProfileDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let profile = state.user_profiles.upsert_for_user(user_id, dto).await?;
    Ok(ok_response(
        "User profile updated.",
        json!({ "profile": profile }),
    ))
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
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/auth/reset-password",
                &[],
                false,
                false,
            ),
            reset_password,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/auth/send-verify-email",
                &[],
                true,
                false,
            ),
            send_verify_email,
        )
        .register(
            RegistryEndpoint::new(Post, Ags, "/api/v1/auth/verify-email", &[], true, false),
            verify_email,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/auth/request-password-change-code",
                &[],
                true,
                false,
            ),
            request_password_change_code,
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
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/auth/profile", &[], true, false),
            get_my_profile,
        )
        .register(
            RegistryEndpoint::new(Patch, Ags, "/api/v1/auth/profile", &[], true, false),
            upsert_my_profile,
        )
}
