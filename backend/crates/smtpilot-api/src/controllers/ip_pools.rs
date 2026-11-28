use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{CreateIpPoolDto, UpdateIpPoolDto};
use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, no_content_response, ok_response, paginated_envelope_with_select, ApiSuccess,
    HttpError, ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_ip_pools(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.ip_pools.list(q.trash).await?;
    Ok(paginated_envelope_with_select(
        "ipPools",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn show_ip_pool(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let pool = state.ip_pools.get(id).await?;
    Ok(ok_response("IP pool retrieved.", json!({ "ipPool": pool })))
}

pub async fn store_ip_pool(
    State(state): State<AppState>,
    Json(dto): Json<CreateIpPoolDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let pool = state.ip_pools.create(dto).await?;
    Ok(created_response("IP pool created.", json!({ "ipPool": pool })))
}

pub async fn update_ip_pool(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<UpdateIpPoolDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let pool = state.ip_pools.update(id, dto).await?;
    Ok(ok_response("IP pool updated.", json!({ "ipPool": pool })))
}

pub async fn delete_ip_pool(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.ip_pools.delete(id).await?;
    Ok(no_content_response())
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Delete, Get, Patch, Post};
    use PlatformService::Mail;

    registry
        .register(
            RegistryEndpoint::new(Get, Mail, "/api/v1/ip-pools", &["ipPools.list"], true, true),
            list_ip_pools,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/ip-pools",
                &["ipPools.create"],
                true,
                true,
            ),
            store_ip_pool,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/ip-pools/{id}",
                &["ipPools.read"],
                true,
                true,
            ),
            show_ip_pool,
        )
        .register(
            RegistryEndpoint::new(
                Patch,
                Mail,
                "/api/v1/ip-pools/{id}",
                &["ipPools.update"],
                true,
                true,
            ),
            update_ip_pool,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Mail,
                "/api/v1/ip-pools/{id}",
                &["ipPools.delete"],
                true,
                true,
            ),
            delete_ip_pool,
        )
}
