use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{CreateSendingIpDto, ScanSubnetDto, UpdateSendingIpDto};
use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, no_content_response, ok_response, paginated_envelope_with_select, ApiSuccess,
    HttpError, ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_sending_ips(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.sending_ips.list(q.ip_pool_id, q.trash).await?;
    Ok(paginated_envelope_with_select(
        "sendingIps",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn show_sending_ip(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let ip = state.sending_ips.get(id).await?;
    Ok(ok_response("Sending IP retrieved.", json!({ "sendingIp": ip })))
}

pub async fn store_sending_ip(
    State(state): State<AppState>,
    Json(dto): Json<CreateSendingIpDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let ip = state.sending_ips.create(dto).await?;
    Ok(created_response("Sending IP created.", json!({ "sendingIp": ip })))
}

pub async fn update_sending_ip(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<UpdateSendingIpDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let ip = state.sending_ips.update(id, dto).await?;
    Ok(ok_response("Sending IP updated.", json!({ "sendingIp": ip })))
}

pub async fn delete_sending_ip(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.sending_ips.delete(id).await?;
    Ok(no_content_response())
}

pub async fn check_ip_reputation(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let (ip, report) = state.sending_ips.check_reputation(id).await?;
    Ok(ok_response(
        "Reputation check completed.",
        json!({ "sendingIp": ip, "report": report }),
    ))
}

pub async fn scan_subnet(
    State(state): State<AppState>,
    Json(dto): Json<ScanSubnetDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let reports = state.sending_ips.scan_subnet(dto).await?;
    Ok(ok_response(
        "Subnet scan completed.",
        json!({ "reports": reports }),
    ))
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Delete, Get, Patch, Post};
    use PlatformService::Mail;

    registry
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/sending-ips",
                &["sendingIps.list"],
                true,
                true,
            ),
            list_sending_ips,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/sending-ips",
                &["sendingIps.create"],
                true,
                true,
            ),
            store_sending_ip,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/sending-ips/scan-subnet",
                &["sendingIps.scanSubnet"],
                true,
                true,
            ),
            scan_subnet,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/sending-ips/{id}",
                &["sendingIps.read"],
                true,
                true,
            ),
            show_sending_ip,
        )
        .register(
            RegistryEndpoint::new(
                Patch,
                Mail,
                "/api/v1/sending-ips/{id}",
                &["sendingIps.update"],
                true,
                true,
            ),
            update_sending_ip,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Mail,
                "/api/v1/sending-ips/{id}",
                &["sendingIps.delete"],
                true,
                true,
            ),
            delete_sending_ip,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/sending-ips/{id}/check-reputation",
                &["sendingIps.checkReputation"],
                true,
                true,
            ),
            check_ip_reputation,
        )
}
