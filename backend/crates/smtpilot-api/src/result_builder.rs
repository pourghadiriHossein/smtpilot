use std::collections::BTreeMap;

use axum::http::StatusCode;
use axum::Json;
use serde::Serialize;
use serde_json::{json, Value};

use smtpilot_domain::{shape_json, PagedResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResponse<T: Serialize> {
    pub success: bool,
    pub code: u16,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<BTreeMap<String, Vec<String>>>,
}

pub struct ResultBuilder {
    status: StatusCode,
    success: bool,
    message: String,
    data: Option<Value>,
    meta: Option<Value>,
    errors: Option<BTreeMap<String, Vec<String>>>,
    select: Option<String>,
}

impl ResultBuilder {
    pub fn ok(data: impl Serialize) -> Self {
        Self {
            status: StatusCode::OK,
            success: true,
            message: "Operation completed successfully.".to_string(),
            data: Some(json!(data)),
            meta: None,
            errors: None,
            select: None,
        }
    }

    pub fn created(data: impl Serialize) -> Self {
        Self {
            status: StatusCode::CREATED,
            success: true,
            message: "Record created successfully.".to_string(),
            data: Some(json!(data)),
            meta: None,
            errors: None,
            select: None,
        }
    }

    pub fn paged<T: Serialize>(key: &str, paged: PagedResult<T>) -> Self {
        let mut map = serde_json::Map::new();
        map.insert(key.to_string(), json!(paged.data));
        map.insert("meta".to_string(), json!(paged.meta));
        Self {
            status: StatusCode::OK,
            success: true,
            message: "Records retrieved successfully.".to_string(),
            data: Some(Value::Object(map)),
            meta: None,
            errors: None,
            select: None,
        }
    }

    pub fn error(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            success: false,
            message: message.into(),
            data: None,
            meta: None,
            errors: None,
            select: None,
        }
    }

    pub fn validation_error(errors: BTreeMap<String, Vec<String>>) -> Self {
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            success: false,
            message: "One or more validation errors occurred.".to_string(),
            data: None,
            meta: None,
            errors: Some(errors),
            select: None,
        }
    }

    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = message.into();
        self
    }

    pub fn meta(mut self, meta: impl Serialize) -> Self {
        self.meta = Some(json!(meta));
        self
    }

    pub fn select(mut self, select_query: Option<&str>) -> Self {
        self.select = select_query
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        self
    }

    pub fn build(self) -> (StatusCode, Json<ApiResponse<Value>>) {
        let shaped_data = match (self.data, self.select.as_deref()) {
            (Some(val), Some(sel)) if self.success => Some(shape_json(val, sel)),
            (data, _) => data,
        };

        (
            self.status,
            Json(ApiResponse {
                success: self.success,
                code: self.status.as_u16(),
                message: self.message,
                data: shaped_data,
                meta: self.meta,
                errors: self.errors,
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_ok_created_paged_error_and_select_responses() {
        let (st, Json(ok)) = ResultBuilder::ok(json!({ "id": "1", "secret": "s" }))
            .message("Custom OK")
            .select(Some("id,-secret"))
            .build();
        assert_eq!(st, StatusCode::OK);
        assert!(ok.success);
        assert_eq!(ok.code, 200);
        assert_eq!(ok.message, "Custom OK");
        assert_eq!(ok.data, Some(json!({ "id": "1" })));

        let (st, Json(created)) = ResultBuilder::created(json!({ "ok": true })).build();
        assert_eq!(st, StatusCode::CREATED);
        assert_eq!(created.code, 201);

        let paged = PagedResult::from_slice(
            vec![json!({ "id": "1", "name": "Alpha", "secret": "x" })],
            1,
            20,
        );
        let (st, Json(paged_resp)) = ResultBuilder::paged("items", paged)
            .select(Some("id,name"))
            .build();
        assert_eq!(st, StatusCode::OK);
        assert_eq!(
            paged_resp.data.as_ref().unwrap()["items"],
            json!([{ "id": "1", "name": "Alpha" }])
        );
        assert_eq!(paged_resp.data.as_ref().unwrap()["meta"]["total"], 1);

        let mut errs = BTreeMap::new();
        errs.insert("email".to_string(), vec!["Invalid email.".to_string()]);
        let (st, Json(val_err)) = ResultBuilder::validation_error(errs).build();
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(!val_err.success);
        assert!(val_err.errors.is_some());
    }
}
