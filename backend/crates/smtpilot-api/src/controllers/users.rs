use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{CreateUserDto, SyncUserAccessDto, UpdateUserDto, UserListFilter};
use smtpilot_domain::{JsonApiQueryOptions, PlatformService};

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, no_content_response, ok_response, paginated_envelope_with_select, ApiSuccess,
    HttpError, ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_users(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let opts = JsonApiQueryOptions::from_raw(&raw);
    let filter = UserListFilter {
        username: opts.filter.get("username").cloned(),
        email: opts.filter.get("email").cloned(),
        phone: opts.filter.get("phone").cloned(),
    };
    let items = state.users_mgmt.list(q.trash, &filter).await?;
    Ok(paginated_envelope_with_select(
        "users",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn show_user(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user = state.users_mgmt.get(id).await?;
    Ok(ok_response("User retrieved.", json!({ "user": user })))
}

pub async fn store_user(
    State(state): State<AppState>,
    Json(dto): Json<CreateUserDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user = state.users_mgmt.create(dto).await?;
    Ok(created_response("User created.", json!({ "user": user })))
}

pub async fn update_user(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<UpdateUserDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user = state.users_mgmt.update(id, dto).await?;
    Ok(ok_response("User updated.", json!({ "user": user })))
}

pub async fn delete_user(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.users_mgmt.delete(id).await?;
    Ok(no_content_response())
}

pub async fn sync_user_access(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<SyncUserAccessDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user = state.users_mgmt.sync_access(id, dto).await?;
    Ok(ok_response(
        "User roles and permissions updated.",
        json!({ "user": user }),
    ))
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Delete, Get, Patch, Post, Put};
    use PlatformService::Ags;

    registry
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/users", &["users.list"], true, true),
            list_users,
        )
        .register(
            RegistryEndpoint::new(Post, Ags, "/api/v1/users", &["users.create"], true, true),
            store_user,
        )
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/users/{id}", &["users.read"], true, true),
            show_user,
        )
        .register(
            RegistryEndpoint::new(Patch, Ags, "/api/v1/users/{id}", &["users.update"], true, true),
            update_user,
        )
        .register(
            RegistryEndpoint::new(Delete, Ags, "/api/v1/users/{id}", &["users.delete"], true, true),
            delete_user,
        )
        .register(
            RegistryEndpoint::new(
                Put,
                Ags,
                "/api/v1/users/{id}/access",
                &["users.assignAccess"],
                true,
                true,
            ),
            sync_user_access,
        )
}
