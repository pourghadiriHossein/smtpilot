use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::CreateApiKeyDto;
use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, no_content_response, paginated_envelope_with_select, ApiSuccess, HttpError,
    ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_api_keys(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.api_keys.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope_with_select(
        "apiKeys",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn store_api_key(
    State(state): State<AppState>,
    Json(dto): Json<CreateApiKeyDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let res = state.api_keys.create(dto).await?;
    Ok(created_response("API key created.", json!(res)))
}

pub async fn delete_api_key(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.api_keys.delete(id).await?;
    Ok(no_content_response())
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Delete, Get, Post};
    use PlatformService::Mail;

    registry
        .register(
            RegistryEndpoint::new(Get, Mail, "/api/v1/api-keys", &["apiKeys.list"], true, true),
            list_api_keys,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/api-keys",
                &["apiKeys.create"],
                true,
                true,
            ),
            store_api_key,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Mail,
                "/api/v1/api-keys/{id}",
                &["apiKeys.delete"],
                true,
                true,
            ),
            delete_api_key,
        )
}
