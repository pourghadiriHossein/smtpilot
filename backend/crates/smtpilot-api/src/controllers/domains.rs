use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{
    CreateMyDomainDto, DnsRecordListFilter, IssueSslDto, ManagedDomainListFilter,
    PanelDomainActionDto, UpdateManagedDomainDto, UploadBimiLogoDto,
};
use smtpilot_domain::{AppError, AuthenticatedSubject, JsonApiQueryOptions, PlatformService};

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, ok_response, paginated_envelope_with_select, ApiSuccess, HttpError,
    ParsedListQuery,
};
use crate::state::AppState;

pub async fn list_domains(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let opts = JsonApiQueryOptions::from_raw(&raw);
    let user_id = raw
        .get("userId")
        .and_then(|s| Uuid::parse_str(s.trim()).ok());
    let filter = ManagedDomainListFilter {
        domain: opts.filter.get("domain").cloned(),
        status: opts.filter.get("status").cloned(),
        dns_status: opts.filter.get("dnsStatus").cloned(),
    };
    let items = state
        .managed_domains
        .list_domains(user_id, q.trash, &filter)
        .await?;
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
    let opts = JsonApiQueryOptions::from_raw(&raw);
    let filter = DnsRecordListFilter {
        record_type: opts.filter.get("type").cloned(),
        name: opts.filter.get("name").cloned(),
        purpose: opts.filter.get("purpose").cloned(),
    };
    let items = state
        .managed_domains
        .list_dns_records(id, q.trash, &filter)
        .await?;
    Ok(paginated_envelope_with_select(
        "dnsRecords",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn verify_panel_dns(
    State(state): State<AppState>,
    Json(dto): Json<PanelDomainActionDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let report = state.managed_domains.verify_panel_domain(&dto).await?;
    Ok(ok_response(
        "Panel domain DNS checked.",
        json!({ "report": report }),
    ))
}

pub async fn switch_to_domain(
    State(state): State<AppState>,
    subject: Option<Extension<AuthenticatedSubject>>,
    Json(dto): Json<PanelDomainActionDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let owner_id = subject
        .and_then(|Extension(s)| Uuid::parse_str(&s.subject_id).ok())
        .unwrap_or_else(Uuid::new_v4);
    let result = state
        .managed_domains
        .switch_to_domain(owner_id, &dto)
        .await?;
    Ok(ok_response(
        "Panel access switched to domain mode.",
        json!(result),
    ))
}

pub async fn certbot_status(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let status = state.managed_domains.certbot_status().await;
    Ok(ok_response(
        "Certbot status retrieved.",
        json!({ "certbot": status }),
    ))
}

pub async fn install_certbot(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let result = state.managed_domains.install_certbot().await?;
    Ok(ok_response(
        "Certbot installation completed.",
        json!({ "certbot": result }),
    ))
}

pub async fn issue_ssl(
    State(state): State<AppState>,
    Json(dto): Json<IssueSslDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let result = state.managed_domains.issue_ssl_certificate(&dto).await?;
    Ok(ok_response(
        "SSL certificate issued successfully.",
        json!({ "ssl": result }),
    ))
}

pub async fn list_my_domains(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let q = ParsedListQuery::from_raw(&raw);
    let opts = JsonApiQueryOptions::from_raw(&raw);
    let filter = ManagedDomainListFilter {
        domain: opts.filter.get("domain").cloned(),
        status: opts.filter.get("status").cloned(),
        dns_status: opts.filter.get("dnsStatus").cloned(),
    };
    let items = state
        .managed_domains
        .list_domains(Some(user_id), q.trash, &filter)
        .await?;
    Ok(paginated_envelope_with_select(
        "domains",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn create_my_domain(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<CreateMyDomainDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let (domain, dns_records) = state
        .managed_domains
        .create_user_domain(user_id, &dto)
        .await?;
    Ok(created_response(
        "Domain created successfully.",
        json!({ "domain": domain, "dnsRecords": dns_records }),
    ))
}

pub async fn upload_my_bimi_logo(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<UploadBimiLogoDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let uploaded = state
        .managed_domains
        .upload_bimi_logo(user_id, &dto)
        .await?;
    Ok(created_response(
        "BIMI logo uploaded successfully.",
        json!({ "media": uploaded.media, "url": uploaded.url }),
    ))
}

pub async fn list_my_domain_dns_records(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Path(id): Path<Uuid>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let q = ParsedListQuery::from_raw(&raw);
    let opts = JsonApiQueryOptions::from_raw(&raw);
    let filter = DnsRecordListFilter {
        record_type: opts.filter.get("type").cloned(),
        name: opts.filter.get("name").cloned(),
        purpose: opts.filter.get("purpose").cloned(),
    };
    let items = state
        .managed_domains
        .list_user_dns_records(user_id, id, q.trash, &filter)
        .await?;
    Ok(paginated_envelope_with_select(
        "dnsRecords",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn update_domain(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<UpdateManagedDomainDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let domain = state.managed_domains.update_domain(id, dto).await?;
    Ok(ok_response(
        "Domain updated successfully.",
        json!({ "domain": domain }),
    ))
}

pub async fn verify_domain_dns(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let result = state.managed_domains.verify_domain_dns(id).await?;
    Ok(ok_response("Domain DNS records verified.", json!(result)))
}

pub async fn verify_my_domain_dns(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))?;
    let result = state
        .managed_domains
        .verify_user_domain_dns(user_id, id)
        .await?;
    Ok(ok_response("Domain DNS records verified.", json!(result)))
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Get, Patch, Post};
    use PlatformService::Domain;

    registry
        .register(
            RegistryEndpoint::new(Get, Domain, "/api/v1/my-domains", &[], true, false),
            list_my_domains,
        )
        .register(
            RegistryEndpoint::new(Post, Domain, "/api/v1/my-domains", &[], true, false),
            create_my_domain,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Domain,
                "/api/v1/my-domains/{id}/dns-records",
                &[],
                true,
                false,
            ),
            list_my_domain_dns_records,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Domain,
                "/api/v1/my-domains/{id}/verify-dns",
                &[],
                true,
                false,
            ),
            verify_my_domain_dns,
        )
        .register(
            RegistryEndpoint::new(Get, Domain, "/api/v1/domains", &["domains.list"], true, true),
            list_domains,
        )
        .register(
            RegistryEndpoint::new(
                Patch,
                Domain,
                "/api/v1/domains/{id}",
                &["domains.update"],
                true,
                true,
            ),
            update_domain,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Domain,
                "/api/v1/domains/{id}/verify-dns",
                &["domains.verifyDns"],
                true,
                true,
            ),
            verify_domain_dns,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Domain,
                "/api/v1/domains/{id}/dns-records",
                &["domains.dnsRecords"],
                true,
                true,
            ),
            list_domain_dns_records,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Domain,
                "/api/v1/settings/dns/verify",
                &["settings.verifyDns"],
                true,
                true,
            ),
            verify_panel_dns,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Domain,
                "/api/v1/settings/dns/switch-to-domain",
                &["settings.switchToDomain"],
                true,
                true,
            ),
            switch_to_domain,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Domain,
                "/api/v1/settings/ssl/certbot-status",
                &["settings.sslStatus"],
                true,
                true,
            ),
            certbot_status,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Domain,
                "/api/v1/settings/ssl/install-certbot",
                &["settings.sslInstall"],
                true,
                true,
            ),
            install_certbot,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Domain,
                "/api/v1/my-domains/bimi-logo",
                &[],
                true,
                false,
            ),
            upload_my_bimi_logo,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Domain,
                "/api/v1/settings/ssl/issue",
                &["settings.sslIssue"],
                true,
                true,
            ),
            issue_ssl,
        )
}
