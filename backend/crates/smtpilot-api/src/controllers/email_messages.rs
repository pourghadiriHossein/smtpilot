use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::SendEmailDto;
use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, ok_response, paginated_envelope_with_select, ApiSuccess, HttpError,
    ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_email_messages(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.email_dispatch.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope_with_select(
        "emailMessages",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn show_email_message(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let msg = state.email_dispatch.get(id).await?;
    Ok(ok_response(
        "Email message retrieved.",
        json!({ "emailMessage": msg }),
    ))
}

pub async fn send_email(
    State(state): State<AppState>,
    Json(dto): Json<SendEmailDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let msg = state.email_dispatch.send(dto).await?;
    Ok(created_response(
        "Email processed successfully.",
        json!({ "emailMessage": msg }),
    ))
}

pub async fn preview_mime(
    State(state): State<AppState>,
    Json(dto): Json<SendEmailDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let preview = state.email_dispatch.preview_mime(&dto).await?;
    Ok(ok_response(
        "MIME preview generated.",
        json!({ "preview": preview }),
    ))
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Get, Post};
    use PlatformService::Mail;

    registry
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/email-messages",
                &["emailMessages.list"],
                true,
                true,
            ),
            list_email_messages,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/email-messages",
                &["emailMessages.send"],
                true,
                true,
            ),
            send_email,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/email-messages/preview-mime",
                &["emailMessages.previewMime"],
                true,
                true,
            ),
            preview_mime,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/email-messages/{id}",
                &["emailMessages.read"],
                true,
                true,
            ),
            show_email_message,
        )
}
