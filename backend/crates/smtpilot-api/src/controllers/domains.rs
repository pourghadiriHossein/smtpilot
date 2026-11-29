use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::Value;
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{paginated_envelope_with_select, ApiSuccess, HttpError, ParsedListQuery};
use crate::state::AppState;

pub async fn list_domains(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let user_id = raw
        .get("userId")
        .and_then(|s| Uuid::parse_str(s.trim()).ok());
    let items = state.settings.list_managed_domains(user_id, q.trash).await?;
    Ok(paginated_envelope_with_select(
        "domains",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn list_domain_dns_records(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state
        .settings
        .list_domain_dns_records(id, q.trash)
        .await?;
    Ok(paginated_envelope_with_select(
        "dnsRecords",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::Get;
    use PlatformService::Ags;

    registry
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/domains", &["domains.list"], true, true),
            list_domains,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Ags,
                "/api/v1/domains/{id}/dns-records",
                &["domains.dnsRecords"],
                true,
                true,
            ),
            list_domain_dns_records,
        )
}
