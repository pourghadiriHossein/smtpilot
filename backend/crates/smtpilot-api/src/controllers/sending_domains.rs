use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{CreateSendingDomainDto, UpdateSendingDomainDto};
use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, no_content_response, ok_response, paginated_envelope_with_select, ApiSuccess,
    HttpError, ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_sending_domains(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.sending_domains.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope_with_select(
        "sendingDomains",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn show_sending_domain(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let domain = state.sending_domains.get(id).await?;
    Ok(ok_response(
        "Sending domain retrieved.",
        json!({ "sendingDomain": domain }),
    ))
}

pub async fn store_sending_domain(
    State(state): State<AppState>,
    Json(dto): Json<CreateSendingDomainDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let domain = state.sending_domains.create(dto).await?;
    Ok(created_response(
        "Sending domain created.",
        json!({ "sendingDomain": domain }),
    ))
}

pub async fn update_sending_domain(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<UpdateSendingDomainDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let domain = state.sending_domains.update(id, dto).await?;
    Ok(ok_response(
        "Sending domain updated.",
        json!({ "sendingDomain": domain }),
    ))
}

pub async fn delete_sending_domain(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.sending_domains.delete(id).await?;
    Ok(no_content_response())
}

pub async fn verify_domain_dns(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let (domain, report) = state.sending_domains.verify_dns(id).await?;
    Ok(ok_response(
        "DNS verification completed.",
        json!({ "sendingDomain": domain, "report": report }),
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
                "/api/v1/sending-domains",
                &["sendingDomains.list"],
                true,
                true,
            ),
            list_sending_domains,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/sending-domains",
                &["sendingDomains.create"],
                true,
                true,
            ),
            store_sending_domain,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/sending-domains/{id}",
                &["sendingDomains.read"],
                true,
                true,
            ),
            show_sending_domain,
        )
        .register(
            RegistryEndpoint::new(
                Patch,
                Mail,
                "/api/v1/sending-domains/{id}",
                &["sendingDomains.update"],
                true,
                true,
            ),
            update_sending_domain,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Mail,
                "/api/v1/sending-domains/{id}",
                &["sendingDomains.delete"],
                true,
                true,
            ),
            delete_sending_domain,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/sending-domains/{id}/verify-dns",
                &["sendingDomains.verifyDns"],
                true,
                true,
            ),
            verify_domain_dns,
        )
}
