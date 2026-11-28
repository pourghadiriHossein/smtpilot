use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::CreateSuppressionDto;
use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, no_content_response, paginated_envelope_with_select, ApiSuccess, HttpError,
    ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_suppressions(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.suppressions.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope_with_select(
        "suppressions",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn store_suppression(
    State(state): State<AppState>,
    Json(dto): Json<CreateSuppressionDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let item = state.suppressions.create(dto).await?;
    Ok(created_response(
        "Suppression added.",
        json!({ "suppression": item }),
    ))
}

pub async fn delete_suppression(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.suppressions.delete(id).await?;
    Ok(no_content_response())
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Delete, Get, Post};
    use PlatformService::Mail;

    registry
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/suppressions",
                &["suppressions.list"],
                true,
                true,
            ),
            list_suppressions,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/suppressions",
                &["suppressions.create"],
                true,
                true,
            ),
            store_suppression,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Mail,
                "/api/v1/suppressions/{id}",
                &["suppressions.delete"],
                true,
                true,
            ),
            delete_suppression,
        )
}
