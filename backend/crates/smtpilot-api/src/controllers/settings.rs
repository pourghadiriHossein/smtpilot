use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{
    CreateSettingDto, IssueSslDto, PanelDomainActionDto, UpdateSettingDto,
};
use smtpilot_domain::{AppError, AuthenticatedSubject, PlatformService, SettingCategory};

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

pub async fn verify_panel_dns(
    State(state): State<AppState>,
    Json(dto): Json<PanelDomainActionDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let report = state.settings.verify_panel_domain(&dto).await?;
    Ok(ok_response(
        "Panel domain DNS checked.",
        json!({ "report": report }),
    ))
}

pub async fn switch_to_domain(
    State(state): State<AppState>,
    subject: Option<Extension<AuthenticatedSubject>>,
    Json(dto): Json<PanelDomainActionDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let owner_id = subject
        .and_then(|Extension(s)| Uuid::parse_str(&s.subject_id).ok())
        .unwrap_or_else(Uuid::new_v4);
    let result = state.settings.switch_to_domain(owner_id, &dto).await?;
    Ok(ok_response(
        "Panel access switched to domain mode.",
        json!(result),
    ))
}

pub async fn certbot_status(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let status = state.settings.certbot_status().await;
    Ok(ok_response(
        "Certbot status retrieved.",
        json!({ "certbot": status }),
    ))
}

pub async fn install_certbot(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let result = state.settings.install_certbot().await?;
    Ok(ok_response(
        "Certbot installation completed.",
        json!({ "certbot": result }),
    ))
}

pub async fn issue_ssl(
    State(state): State<AppState>,
    Json(dto): Json<IssueSslDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let result = state.settings.issue_ssl_certificate(&dto).await?;
    Ok(ok_response(
        "SSL certificate issued successfully.",
        json!({ "ssl": result }),
    ))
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
                Post,
                Ags,
                "/api/v1/settings/dns/verify",
                &["settings.verifyDns"],
                true,
                true,
            ),
            verify_panel_dns,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/settings/dns/switch-to-domain",
                &["settings.switchToDomain"],
                true,
                true,
            ),
            switch_to_domain,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Ags,
                "/api/v1/settings/ssl/certbot-status",
                &["settings.sslStatus"],
                true,
                true,
            ),
            certbot_status,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/settings/ssl/install-certbot",
                &["settings.sslInstall"],
                true,
                true,
            ),
            install_certbot,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/settings/ssl/issue",
                &["settings.sslIssue"],
                true,
                true,
            ),
            issue_ssl,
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
