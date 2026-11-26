use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{
    CreateApiKeyDto, CreateIpPoolDto, CreateSendingDomainDto, CreateSendingIpDto,
    CreateSuppressionDto, CreateTenantDto, CreateWebhookDto, IngestInboundDto, ScanSubnetDto,
    SendEmailDto, UpdateIpPoolDto, UpdateSendingDomainDto, UpdateSendingIpDto, UpdateTenantDto,
    UpdateWebhookDto,
};
use smtpilot_domain::AppError;

use crate::response::{
    created_response, no_content_response, ok_response, paginated_envelope, ApiSuccess, HttpError,
    ParsedListQuery,
};
use crate::state::AppState;

pub async fn health() -> (StatusCode, Json<ApiSuccess<Value>>) {
    ok_response(
        "smtpilot is healthy.",
        json!({
            "service": "smtpilot",
            "status": "ok",
            "version": env!("CARGO_PKG_VERSION")
        }),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginDto {
    pub email: String,
    pub password: String,
}

pub async fn login(
    Json(dto): Json<LoginDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let expected_email =
        std::env::var("ADMIN_EMAIL").unwrap_or_else(|_| "admin@smtpilot.local".to_string());
    let expected_pass =
        std::env::var("ADMIN_PASSWORD").unwrap_or_else(|_| "Admin@123456".to_string());

    if dto.email.trim() != expected_email || dto.password != expected_pass {
        return Err(HttpError(AppError::Unauthorized(
            "Invalid email or password.".to_string(),
        )));
    }

    Ok(ok_response(
        "Authenticated successfully.",
        json!({
            "token": format!("smtpilot_jwt_{}", Uuid::new_v4().simple()),
            "user": {
                "email": expected_email,
                "role": "superAdmin"
            }
        }),
    ))
}

pub async fn dashboard_stats(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let stats = state.dashboard.stats().await?;
    Ok(ok_response("Dashboard stats retrieved.", json!({ "stats": stats })))
}

// --- Tenants ---
pub async fn list_tenants(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.tenants.list(q.trash, q.search.as_deref()).await?;
    Ok(paginated_envelope("tenants", items, q.page, q.per_page))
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

// --- API Keys ---
pub async fn list_api_keys(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.api_keys.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope("apiKeys", items, q.page, q.per_page))
}

pub async fn store_api_key(
    State(state): State<AppState>,
    Json(dto): Json<CreateApiKeyDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let res = state.api_keys.create(dto).await?;
    Ok(created_response("API key created.", json!(res)))
}

pub async fn delete_api_key(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.api_keys.delete(id).await?;
    Ok(no_content_response())
}

// --- IP Pools ---
pub async fn list_ip_pools(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.ip_pools.list(q.trash).await?;
    Ok(paginated_envelope("ipPools", items, q.page, q.per_page))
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

// --- Sending IPs ---
pub async fn list_sending_ips(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.sending_ips.list(q.ip_pool_id, q.trash).await?;
    Ok(paginated_envelope("sendingIps", items, q.page, q.per_page))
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

// --- Sending Domains ---
pub async fn list_sending_domains(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.sending_domains.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope("sendingDomains", items, q.page, q.per_page))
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

// --- Email Messages ---
pub async fn list_email_messages(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.email_dispatch.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope("emailMessages", items, q.page, q.per_page))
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

// --- Suppressions ---
pub async fn list_suppressions(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.suppressions.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope("suppressions", items, q.page, q.per_page))
}

pub async fn store_suppression(
    State(state): State<AppState>,
    Json(dto): Json<CreateSuppressionDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let item = state.suppressions.create(dto).await?;
    Ok(created_response(
        "Suppression added.",
        json!({ "suppression": item }),
    ))
}

pub async fn delete_suppression(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.suppressions.delete(id).await?;
    Ok(no_content_response())
}

// --- Webhook Endpoints ---
pub async fn list_webhooks(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.webhooks.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope(
        "webhookEndpoints",
        items,
        q.page,
        q.per_page,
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

// --- Inbound Bounce / FBL Events ---
pub async fn list_inbound_events(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let items = state.inbound.list(q.tenant_id, q.trash).await?;
    Ok(paginated_envelope("inboundEvents", items, q.page, q.per_page))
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
