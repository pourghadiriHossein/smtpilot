use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use uuid::Uuid;

use smtpilot_domain::{AppError, JsonApiQueryOptions, PagedResult, TrashFilter};

pub use crate::result_builder::{ApiResponse, ResultBuilder};
pub type ApiSuccess<T> = ApiResponse<T>;

pub fn ok_response<T: Serialize>(message: &str, data: T) -> (StatusCode, Json<ApiResponse<Value>>) {
    ResultBuilder::ok(data).message(message).build()
}

pub fn created_response<T: Serialize>(
    message: &str,
    data: T,
) -> (StatusCode, Json<ApiResponse<Value>>) {
    ResultBuilder::created(data).message(message).build()
}

pub fn no_content_response() -> StatusCode {
    StatusCode::NO_CONTENT
}

pub fn paginated_envelope<T: Serialize + Clone>(
    key: &str,
    items: Vec<T>,
    page: usize,
    per_page: usize,
) -> (StatusCode, Json<ApiResponse<Value>>) {
    paginated_envelope_with_select(key, items, page, per_page, None)
}

pub fn paginated_envelope_with_select<T: Serialize + Clone>(
    key: &str,
    items: Vec<T>,
    page: usize,
    per_page: usize,
    select: Option<&str>,
) -> (StatusCode, Json<ApiResponse<Value>>) {
    let paged = PagedResult::from_slice(items, page, per_page);
    ResultBuilder::paged(key, paged).select(select).build()
}

#[derive(Debug, Default)]
pub struct ParsedListQuery {
    pub page: usize,
    pub per_page: usize,
    pub tenant_id: Option<Uuid>,
    pub ip_pool_id: Option<Uuid>,
    pub search: Option<String>,
    pub select: Option<String>,
    pub sort: Option<String>,
    pub trash: TrashFilter,
}

impl ParsedListQuery {
    pub fn from_raw(params: &HashMap<String, String>) -> Self {
        let opts = JsonApiQueryOptions::from_raw(params);
        let tenant_id = opts
            .filter
            .get("tenantId")
            .and_then(|s| Uuid::parse_str(s).ok());
        let ip_pool_id = opts
            .filter
            .get("ipPoolId")
            .and_then(|s| Uuid::parse_str(s).ok());
        let search = opts.filter.get("search").cloned();

        Self {
            page: opts.page_number,
            per_page: opts.page_size,
            tenant_id,
            ip_pool_id,
            search,
            select: opts.select,
            sort: opts.sort,
            trash: opts.trash,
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
            AppError::Unauthorized(msg) => {
                ResultBuilder::error(StatusCode::UNAUTHORIZED, msg)
                    .build()
                    .into_response()
            }
            AppError::Forbidden(msg) => {
                ResultBuilder::error(StatusCode::FORBIDDEN, msg)
                    .build()
                    .into_response()
            }
            AppError::NotFound(msg) => ResultBuilder::error(
                StatusCode::NOT_FOUND,
                format!("{} not found.", msg),
            )
            .build()
            .into_response(),
            AppError::Validation(errors) => {
                ResultBuilder::validation_error(errors)
                    .build()
                    .into_response()
            }
            AppError::QuotaExceeded(msg) => {
                ResultBuilder::error(StatusCode::TOO_MANY_REQUESTS, msg)
                    .build()
                    .into_response()
            }
            AppError::Conflict(msg) => {
                ResultBuilder::error(StatusCode::CONFLICT, msg)
                    .build()
                    .into_response()
            }
            AppError::Internal(msg) => {
                ResultBuilder::error(StatusCode::INTERNAL_SERVER_ERROR, msg)
                    .build()
                    .into_response()
            }
        }
    }
}
