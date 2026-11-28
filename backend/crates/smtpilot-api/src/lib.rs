use axum::Router;
use tower_http::cors::{Any, CorsLayer};

pub mod cli;
pub mod controllers;
pub mod middleware;
pub mod registry;
pub mod response;
pub mod result_builder;
pub mod state;

use registry::{EndpointRegistry, RegistryEndpoint};
use state::AppState;

pub fn register_all_endpoints() -> EndpointRegistry {
    controllers::register_all(EndpointRegistry::new())
}

pub fn registered_endpoints() -> Vec<RegistryEndpoint> {
    register_all_endpoints().into_parts().1
}

pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let (router, _endpoints) = register_all_endpoints().into_parts();
    router
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::endpoint_guard_middleware,
        ))
        .layer(cors)
        .with_state(state)
}
