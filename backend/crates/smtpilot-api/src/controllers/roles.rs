use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{CreateRoleDto, RoleListFilter, SyncRolePermissionsDto, UpdateRoleDto};
use smtpilot_domain::{JsonApiQueryOptions, PlatformService};

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, no_content_response, ok_response, paginated_envelope_with_select, ApiSuccess,
    HttpError, ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_roles(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let opts = JsonApiQueryOptions::from_raw(&raw);
    let filter = RoleListFilter {
        key: opts.filter.get("key").cloned(),
        title: opts.filter.get("title").cloned(),
    };
    let items = state.roles_mgmt.list_roles(q.trash, &filter).await?;
    Ok(paginated_envelope_with_select(
        "roles",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn show_role(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let role = state.roles_mgmt.get_role(id).await?;
    Ok(ok_response("Role retrieved.", json!({ "role": role })))
}

pub async fn store_role(
    State(state): State<AppState>,
    Json(dto): Json<CreateRoleDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let role = state.roles_mgmt.create_role(dto).await?;
    Ok(created_response("Role created.", json!({ "role": role })))
}

pub async fn update_role(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<UpdateRoleDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let role = state.roles_mgmt.update_role(id, dto).await?;
    Ok(ok_response("Role updated.", json!({ "role": role })))
}

pub async fn delete_role(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.roles_mgmt.delete_role(id).await?;
    Ok(no_content_response())
}

pub async fn sync_role_permissions(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<SyncRolePermissionsDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let role = state.roles_mgmt.sync_role_permissions(id, dto).await?;
    Ok(ok_response(
        "Role permissions updated.",
        json!({ "role": role }),
    ))
}

pub async fn list_permissions(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.roles_mgmt.list_permissions(q.trash).await?;
    Ok(paginated_envelope_with_select(
        "permissions",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Delete, Get, Patch, Post, Put};
    use PlatformService::Ags;

    registry
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/roles", &["roles.list"], true, true),
            list_roles,
        )
        .register(
            RegistryEndpoint::new(Post, Ags, "/api/v1/roles", &["roles.create"], true, true),
            store_role,
        )
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/roles/{id}", &["roles.read"], true, true),
            show_role,
        )
        .register(
            RegistryEndpoint::new(Patch, Ags, "/api/v1/roles/{id}", &["roles.update"], true, true),
            update_role,
        )
        .register(
            RegistryEndpoint::new(Delete, Ags, "/api/v1/roles/{id}", &["roles.delete"], true, true),
            delete_role,
        )
        .register(
            RegistryEndpoint::new(
                Put,
                Ags,
                "/api/v1/roles/{id}/permissions",
                &["roles.assignPermissions"],
                true,
                true,
            ),
            sync_role_permissions,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Ags,
                "/api/v1/permissions",
                &["permissions.list"],
                true,
                true,
            ),
            list_permissions,
        )
}
