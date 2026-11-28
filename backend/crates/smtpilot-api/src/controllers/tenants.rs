use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{CreateTenantDto, UpdateTenantDto};
use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, no_content_response, ok_response, paginated_envelope_with_select, ApiSuccess,
    HttpError, ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_tenants(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.tenants.list(q.trash, q.search.as_deref()).await?;
    Ok(paginated_envelope_with_select(
        "tenants",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn show_tenant(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let tenant = state.tenants.get(id).await?;
    Ok(ok_response("Tenant retrieved.", json!({ "tenant": tenant })))
}

pub async fn store_tenant(
    State(state): State<AppState>,
    Json(dto): Json<CreateTenantDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let tenant = state.tenants.create(dto).await?;
    Ok(created_response("Tenant created.", json!({ "tenant": tenant })))
}

pub async fn update_tenant(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<UpdateTenantDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let tenant = state.tenants.update(id, dto).await?;
    Ok(ok_response("Tenant updated.", json!({ "tenant": tenant })))
}

pub async fn delete_tenant(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.tenants.delete(id).await?;
    Ok(no_content_response())
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Delete, Get, Patch, Post};
    use PlatformService::Mail;

    registry
        .register(
            RegistryEndpoint::new(Get, Mail, "/api/v1/tenants", &["tenants.list"], true, true),
            list_tenants,
        )
        .register(
            RegistryEndpoint::new(Post, Mail, "/api/v1/tenants", &["tenants.create"], true, true),
            store_tenant,
        )
        .register(
            RegistryEndpoint::new(Get, Mail, "/api/v1/tenants/{id}", &["tenants.read"], true, true),
            show_tenant,
        )
        .register(
            RegistryEndpoint::new(
                Patch,
                Mail,
                "/api/v1/tenants/{id}",
                &["tenants.update"],
                true,
                true,
            ),
            update_tenant,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Mail,
                "/api/v1/tenants/{id}",
                &["tenants.delete"],
                true,
                true,
            ),
            delete_tenant,
        )
}
