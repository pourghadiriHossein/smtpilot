use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{CreateSettingDto, UpdateSettingDto};
use smtpilot_domain::{AppError, PlatformService, SettingCategory};

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, no_content_response, ok_response, paginated_envelope_with_select, ApiSuccess,
    HttpError, ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_settings(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let category = match raw
        .get("category")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        Some(raw_cat) => Some(SettingCategory::parse(raw_cat).ok_or_else(|| {
            HttpError(AppError::validation_single(
                "category",
                "Invalid setting category.",
            ))
        })?),
        None => None,
    };

    let items = state.settings.list(category, q.trash).await?;
    Ok(paginated_envelope_with_select(
        "settings",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn show_setting(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let setting = state.settings.get(id).await?;
    Ok(ok_response("Setting retrieved.", json!({ "setting": setting })))
}

pub async fn store_setting(
    State(state): State<AppState>,
    Json(dto): Json<CreateSettingDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let setting = state.settings.create(dto).await?;
    Ok(created_response("Setting created.", json!({ "setting": setting })))
}

pub async fn update_setting(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<UpdateSettingDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let setting = state.settings.update(id, dto).await?;
    Ok(ok_response("Setting updated.", json!({ "setting": setting })))
}

pub async fn delete_setting(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.settings.delete(id).await?;
    Ok(no_content_response())
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Delete, Get, Patch, Post};
    use PlatformService::Ags;

    registry
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/settings", &["settings.list"], true, true),
            list_settings,
        )
        .register(
            RegistryEndpoint::new(Post, Ags, "/api/v1/settings", &["settings.create"], true, true),
            store_setting,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Ags,
                "/api/v1/settings/{id}",
                &["settings.read"],
                true,
                true,
            ),
            show_setting,
        )
        .register(
            RegistryEndpoint::new(
                Patch,
                Ags,
                "/api/v1/settings/{id}",
                &["settings.update"],
                true,
                true,
            ),
            update_setting,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Ags,
                "/api/v1/settings/{id}",
                &["settings.delete"],
                true,
                true,
            ),
            delete_setting,
        )
}
