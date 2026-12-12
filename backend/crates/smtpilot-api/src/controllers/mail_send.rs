use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_application::{MailLogListFilter, SendMailboxEmailDto};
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

fn build_filter(raw: &HashMap<String, String>) -> MailLogListFilter {
    let opts = JsonApiQueryOptions::from_raw(raw);
    let mail_account_id = raw
        .get("mailAccountId")
        .or_else(|| opts.filter.get("mailAccountId"))
        .and_then(|s| Uuid::parse_str(s.trim()).ok());
    let has_attachments = raw
        .get("hasAttachments")
        .or_else(|| opts.filter.get("hasAttachments"))
        .and_then(|s| match s.trim().to_ascii_lowercase().as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        });
    MailLogListFilter {
        from_email: opts.filter.get("fromEmail").cloned(),
        to_email: opts.filter.get("toEmail").cloned(),
        status: opts.filter.get("status").cloned(),
        mail_account_id,
        has_attachments,
    }
}

pub async fn send_mail(
    State(state): State<AppState>,
    Json(dto): Json<SendMailboxEmailDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let res = state.mail_send.send(None, dto).await?;
    Ok(created_response("Email dispatched.", json!(res)))
}

pub async fn list_mail_logs(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let filter = build_filter(&raw);
    let items = state
        .mail_send
        .list_with_storage(None, q.trash, &filter)
        .await?;
    Ok(paginated_envelope_with_select(
        "mailLogs",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn get_mail_log(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let mail_log = state.mail_send.get_by_id(None, id).await?;
    Ok(ok_response(
        "Mail log retrieved.",
        json!({ "mailLog": mail_log }),
    ))
}

pub async fn send_my_mail(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<SendMailboxEmailDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let res = state.mail_send.send(Some(user_id), dto).await?;
    Ok(created_response("Email dispatched.", json!(res)))
}

pub async fn list_my_mail_logs(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let q = ParsedListQuery::from_raw(&raw);
    let filter = build_filter(&raw);
    let items = state
        .mail_send
        .list_with_storage(Some(user_id), q.trash, &filter)
        .await?;
    Ok(paginated_envelope_with_select(
        "mailLogs",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn delete_mail_log(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    state.mail_send.delete(None, id).await?;
    Ok(no_content_response())
}

pub async fn delete_my_mail_log(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    state.mail_send.delete(Some(user_id), id).await?;
    Ok(no_content_response())
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Delete, Get, Post};
    use PlatformService::Mail;

    registry
        .register(
            RegistryEndpoint::new(Post, Mail, "/api/v1/my-mail/send", &[], true, false),
            send_my_mail,
        )
        .register(
            RegistryEndpoint::new(Get, Mail, "/api/v1/my-mail/logs", &[], true, false),
            list_my_mail_logs,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Mail,
                "/api/v1/my-mail/logs/{id}",
                &[],
                true,
                false,
            ),
            delete_my_mail_log,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Mail,
                "/api/v1/mail/send",
                &["mail.send"],
                true,
                true,
            ),
            send_mail,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/mail/logs",
                &["mailLogs.list"],
                true,
                true,
            ),
            list_mail_logs,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Mail,
                "/api/v1/mail/logs/{id}",
                &["mailLogs.read"],
                true,
                true,
            ),
            get_mail_log,
        )
        .register(
            RegistryEndpoint::new(
                Delete,
                Mail,
                "/api/v1/mail/logs/{id}",
                &["mailLogs.delete"],
                true,
                true,
            ),
            delete_mail_log,
        )
}
