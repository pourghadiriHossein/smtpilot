use std::collections::HashMap;

use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use uuid::Uuid;

use smtpilot_application::CreateNotificationDto;
use smtpilot_domain::{
    paginate_slice, AppError, AuthenticatedSubject, PlatformService, TrashFilter,
};

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    created_response, ok_response, paginated_envelope_with_select, ApiSuccess, HttpError,
    ParsedListQuery,
};
use crate::state::AppState;

fn parse_subject_user_id(subject: &AuthenticatedSubject) -> Result<Uuid, HttpError> {
    Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))
}

pub async fn list_my_notifications(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let q = ParsedListQuery::from_raw(&raw);
    let unread_only = raw
        .get("unreadOnly")
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1"));

    let items = state
        .notifications
        .list_for_user(Some(user_id), unread_only, q.trash)
        .await?;
    let unread_count = state.notifications.count_unread(user_id).await?;
    let (paged, meta) = paginate_slice(items, q.page, q.per_page);

    Ok(ok_response(
        "Notifications retrieved.",
        json!({
            "notifications": paged,
            "unreadCount": unread_count,
            "meta": meta,
        }),
    ))
}

pub async fn mark_my_notification_read(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let notification = state.notifications.mark_read(Some(user_id), id).await?;
    let unread_count = state.notifications.count_unread(user_id).await?;
    Ok(ok_response(
        "Notification marked as read.",
        json!({
            "notification": notification,
            "unreadCount": unread_count,
        }),
    ))
}

pub async fn mark_all_my_notifications_read(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let updated = state.notifications.mark_all_read(user_id).await?;
    Ok(ok_response(
        "All notifications marked as read.",
        json!({
            "updatedCount": updated,
            "unreadCount": 0,
        }),
    ))
}

pub async fn list_notifications_admin(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let user_id = raw
        .get("userId")
        .and_then(|s| Uuid::parse_str(s.trim()).ok());
    let unread_only = raw
        .get("unreadOnly")
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1"));

    let items = state
        .notifications
        .list_for_user(user_id, unread_only, TrashFilter::ActiveOnly)
        .await?;
    Ok(paginated_envelope_with_select(
        "notifications",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn create_notification_admin(
    State(state): State<AppState>,
    Json(dto): Json<CreateNotificationDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let notification = state
        .notifications
        .notify_user(
            dto.user_id,
            dto.notification_type.as_deref().unwrap_or("general"),
            &dto.title,
            &dto.body,
            dto.meta.unwrap_or_else(|| json!({})),
        )
        .await?;
    Ok(created_response(
        "Notification created and queued for email delivery.",
        json!({ "notification": notification }),
    ))
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Get, Patch, Post};
    use PlatformService::Ags;

    registry
        .register(
            RegistryEndpoint::new(Get, Ags, "/api/v1/my-notifications", &[], true, false),
            list_my_notifications,
        )
        .register(
            RegistryEndpoint::new(
                Patch,
                Ags,
                "/api/v1/my-notifications/{id}/read",
                &[],
                true,
                false,
            ),
            mark_my_notification_read,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/my-notifications/read-all",
                &[],
                true,
                false,
            ),
            mark_all_my_notifications_read,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Ags,
                "/api/v1/notifications",
                &["notifications.list"],
                true,
                true,
            ),
            list_notifications_admin,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Ags,
                "/api/v1/notifications",
                &["notifications.create"],
                true,
                true,
            ),
            create_notification_admin,
        )
}
