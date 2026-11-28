use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};

use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{ok_response, ApiSuccess, HttpError};
use crate::state::AppState;

pub async fn dashboard_stats(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let stats = state.dashboard.stats().await?;
    Ok(ok_response("Dashboard stats retrieved.", json!({ "stats": stats })))
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    registry.register(
        RegistryEndpoint::new(
            PlatformHttpMethod::Get,
            PlatformService::Mail,
            "/api/v1/dashboard/stats",
            &["dashboard.read"],
            true,
            true,
        ),
        dashboard_stats,
    )
}
