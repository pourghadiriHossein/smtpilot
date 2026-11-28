use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{CreateWebhookDto, UpdateWebhookDto};
use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, no_content_response, ok_response, paginated_envelope_with_select, ApiSuccess,
    HttpError, ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_webhooks(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.webhooks.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope_with_select(
        "webhookEndpoints",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn store_webhook(
    State(state): State<AppState>,
    Json(dto): Json<CreateWebhookDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let item = state.webhooks.create(dto).await?;
    Ok(created_response(
        "Webhook endpoint created.",
        json!({ "webhookEndpoint": item }),
    ))
}

pub async fn update_webhook(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<UpdateWebhookDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let item = state.webhooks.update(id, dto).await?;
    Ok(ok_response(
        "Webhook endpoint updated.",
        json!({ "webhookEndpoint": item }),
    ))
}

pub async fn delete_webhook(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.webhooks.delete(id).await?;
    Ok(no_content_response())
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Delete, Get, Patch, Post};
    use PlatformService::Mail;

    registry
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/webhook-endpoints",
                &["webhookEndpoints.list"],
                true,
                true,
            ),
            list_webhooks,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/webhook-endpoints",
                &["webhookEndpoints.create"],
                true,
                true,
            ),
            store_webhook,
        )
        .register(
            RegistryEndpoint::new(
                Patch,
                Mail,
                "/api/v1/webhook-endpoints/{id}",
                &["webhookEndpoints.update"],
                true,
                true,
            ),
            update_webhook,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Mail,
                "/api/v1/webhook-endpoints/{id}",
                &["webhookEndpoints.delete"],
                true,
                true,
            ),
            delete_webhook,
        )
}
