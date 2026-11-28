use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};

use smtpilot_domain::PlatformService;

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{ok_response, ApiSuccess};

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

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    registry.register(
        RegistryEndpoint::new(
            PlatformHttpMethod::Get,
            PlatformService::Ags,
            "/api/v1/health",
            &[],
            false,
            false,
        ),
        health,
    )
}
