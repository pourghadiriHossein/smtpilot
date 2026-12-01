use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{CreateMailAccountDto, MailAccountListFilter, UpdateMailAccountDto};
use smtpilot_domain::{AppError, AuthenticatedSubject, JsonApiQueryOptions, PlatformService};

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, no_content_response, ok_response, paginated_envelope_with_select,
    ApiSuccess, HttpError, ParsedListQuery,
};
use crate::state::AppState;

fn parse_subject_user_id(subject: &AuthenticatedSubject) -> Result<Uuid, HttpError> {
    Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))
}

fn build_filter(raw: &HashMap<String, String>) -> MailAccountListFilter {
    let opts = JsonApiQueryOptions::from_raw(raw);
    let domain_id = raw
        .get("domainId")
        .or_else(|| opts.filter.get("domainId"))
        .and_then(|s| Uuid::parse_str(s.trim()).ok());
    MailAccountListFilter {
        email: opts.filter.get("email").cloned(),
        domain_id,
        status: opts.filter.get("status").cloned(),
    }
}

pub async fn list_mail_accounts(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let filter = build_filter(&raw);
    let items = state.mail_accounts.list(None, q.trash, &filter).await?;
    Ok(paginated_envelope_with_select(
        "mailAccounts",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn create_mail_account(
    State(state): State<AppState>,
    Json(dto): Json<CreateMailAccountDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let mail_account = state.mail_accounts.create(None, dto).await?;
    let connection_info = state.mail_accounts.connection_info().await?;
    Ok(created_response(
        "Mail account created successfully.",
        json!({ "mailAccount": mail_account, "connectionInfo": connection_info }),
    ))
}

pub async fn get_mail_account(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let mail_account = state.mail_accounts.get_by_id(None, id).await?;
    let connection_info = state.mail_accounts.connection_info().await?;
    Ok(ok_response(
        "Mail account retrieved.",
        json!({ "mailAccount": mail_account, "connectionInfo": connection_info }),
    ))
}

pub async fn update_mail_account(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(dto): Json<UpdateMailAccountDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let mail_account = state.mail_accounts.update(None, id, dto).await?;
    Ok(ok_response(
        "Mail account updated.",
        json!({ "mailAccount": mail_account }),
    ))
}

pub async fn delete_mail_account(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.mail_accounts.delete(None, id).await?;
    Ok(no_content_response())
}

pub async fn list_my_mail_accounts(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let q = ParsedListQuery::from_raw(&raw);
    let filter = build_filter(&raw);
    let items = state
        .mail_accounts
        .list(Some(user_id), q.trash, &filter)
        .await?;
    Ok(paginated_envelope_with_select(
        "mailAccounts",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn create_my_mail_account(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<CreateMailAccountDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let mail_account = state.mail_accounts.create(Some(user_id), dto).await?;
    let connection_info = state.mail_accounts.connection_info().await?;
    Ok(created_response(
        "Mail account created successfully.",
        json!({ "mailAccount": mail_account, "connectionInfo": connection_info }),
    ))
}

pub async fn update_my_mail_account(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Path(id): Path<Uuid>,
    Json(dto): Json<UpdateMailAccountDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let mail_account = state.mail_accounts.update(Some(user_id), id, dto).await?;
    Ok(ok_response(
        "Mail account updated.",
        json!({ "mailAccount": mail_account }),
    ))
}

pub async fn delete_my_mail_account(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    state.mail_accounts.delete(Some(user_id), id).await?;
    Ok(no_content_response())
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Delete, Get, Patch, Post};
    use PlatformService::Mail;

    registry
        .register(
            RegistryEndpoint::new(Get, Mail, "/api/v1/my-mail-accounts", &[], true, false),
            list_my_mail_accounts,
        )
        .register(
            RegistryEndpoint::new(Post, Mail, "/api/v1/my-mail-accounts", &[], true, false),
            create_my_mail_account,
        )
        .register(
            RegistryEndpoint::new(
                Patch,
                Mail,
                "/api/v1/my-mail-accounts/{id}",
                &[],
                true,
                false,
            ),
            update_my_mail_account,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Mail,
                "/api/v1/my-mail-accounts/{id}",
                &[],
                true,
                false,
            ),
            delete_my_mail_account,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/mail-accounts",
                &["mailAccounts.list"],
                true,
                true,
            ),
            list_mail_accounts,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/mail-accounts",
                &["mailAccounts.create"],
                true,
                true,
            ),
            create_mail_account,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/mail-accounts/{id}",
                &["mailAccounts.read"],
                true,
                true,
            ),
            get_mail_account,
        )
        .register(
            RegistryEndpoint::new(
                Patch,
                Mail,
                "/api/v1/mail-accounts/{id}",
                &["mailAccounts.update"],
                true,
                true,
            ),
            update_mail_account,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Mail,
                "/api/v1/mail-accounts/{id}",
                &["mailAccounts.delete"],
                true,
                true,
            ),
            delete_mail_account,
        )
}
