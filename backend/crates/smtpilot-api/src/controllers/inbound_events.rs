use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;

use smtpilot_application::IngestInboundDto;
use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, paginated_envelope_with_select, ApiSuccess, HttpError, ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_inbound_events(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.inbound.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope_with_select(
        "inboundEvents",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn store_inbound_event(
    State(state): State<AppState>,
    Json(dto): Json<IngestInboundDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let item = state.inbound.ingest(dto).await?;
    Ok(created_response(
        "Inbound event processed.",
        json!({ "inboundEvent": item }),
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
                "/api/v1/inbound-events",
                &["inboundEvents.list"],
                true,
                true,
            ),
            list_inbound_events,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/inbound-events",
                &["inboundEvents.ingest"],
                true,
                true,
            ),
            store_inbound_event,
        )
}
