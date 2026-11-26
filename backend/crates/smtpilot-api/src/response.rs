use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_domain::{paginate_slice, AppError, PaginationMeta, TrashFilter};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiSuccess<T: Serialize> {
    pub success: bool,
    pub code: u16,
    pub message: String,
    pub data: T,
}

pub fn ok_response<T: Serialize>(message: &str, data: T) -> (StatusCode, Json<ApiSuccess<T>>) {
    (
        StatusCode::OK,
        Json(ApiSuccess {
            success: true,
            code: 200,
            message: message.to_string(),
            data,
        }),
    )
}

pub fn created_response<T: Serialize>(
    message: &str,
    data: T,
) -> (StatusCode, Json<ApiSuccess<T>>) {
    (
        StatusCode::CREATED,
        Json(ApiSuccess {
            success: true,
            code: 201,
            message: message.to_string(),
            data,
        }),
    )
}

pub fn no_content_response() -> StatusCode {
    StatusCode::NO_CONTENT
}

pub fn paginated_envelope<T: Serialize + Clone>(
    key: &str,
    items: Vec<T>,
    page: usize,
    per_page: usize,
) -> (StatusCode, Json<ApiSuccess<Value>>) {
    let (sliced, meta): (Vec<T>, PaginationMeta) = paginate_slice(items, page, per_page);
    let mut map = serde_json::Map::new();
    map.insert(key.to_string(), json!(sliced));
    map.insert("meta".to_string(), json!(meta));
    ok_response("Records retrieved successfully.", Value::Object(map))
}

#[derive(Debug, Default)]
pub struct ParsedListQuery {
    pub page: usize,
    pub per_page: usize,
    pub tenant_id: Option<Uuid>,
    pub ip_pool_id: Option<Uuid>,
    pub search: Option<String>,
    pub trash: TrashFilter,
}

impl ParsedListQuery {
    pub fn from_raw(params: &HashMap<String, String>) -> Self {
        let page = params
            .get("page[number]")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(1);
        let per_page = params
            .get("page[size]")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(20);
        let tenant_id = params
            .get("filter[tenantId]")
            .and_then(|s| Uuid::parse_str(s).ok());
        let ip_pool_id = params
            .get("filter[ipPoolId]")
            .and_then(|s| Uuid::parse_str(s).ok());
        let search = params.get("filter[search]").cloned();
        let trash = TrashFilter::from_query(params.get("trash").map(|s| s.as_str()));

        Self {
            page,
            per_page,
            tenant_id,
            ip_pool_id,
            search,
            trash,
        }
    }
}

pub struct HttpError(pub AppError);

impl From<AppError> for HttpError {
    fn from(value: AppError) -> Self {
        Self(value)
    }
}

impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        match self.0 {
            AppError::Unauthorized(msg) => (
                StatusCode::UNAUTHORIZED,
                Json(json!({
                    "success": false,
                    "code": 401,
                    "message": msg
                })),
            )
                .into_response(),
            AppError::Forbidden(msg) => (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "success": false,
                    "code": 403,
                    "message": msg
                })),
            )
                .into_response(),
            AppError::NotFound(msg) => (
                StatusCode::NOT_FOUND,
                Json(json!({
                    "success": false,
                    "code": 404,
                    "message": format!("{} not found.", msg)
                })),
            )
                .into_response(),
            AppError::Validation(errors) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "success": false,
                    "code": 422,
                    "message": "One or more validation errors occurred.",
                    "errors": errors
                })),
            )
                .into_response(),
            AppError::DependencyConflict { dependent_tables } => (
                StatusCode::CONFLICT,
                Json(json!({
                    "success": false,
                    "code": 409,
                    "message": "Cannot delete this record because it is referenced by active records in dependent tables.",
                    "data": {
                        "dependentTables": dependent_tables
                    }
                })),
            )
                .into_response(),
            AppError::QuotaExceeded(msg) => (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({
                    "success": false,
                    "code": 429,
                    "message": msg
                })),
            )
                .into_response(),
            AppError::Conflict(msg) => (
                StatusCode::CONFLICT,
                Json(json!({
                    "success": false,
                    "code": 409,
                    "message": msg
                })),
            )
                .into_response(),
            AppError::Internal(msg) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "success": false,
                    "code": 500,
                    "message": msg
                })),
            )
                .into_response(),
        }
    }
}
