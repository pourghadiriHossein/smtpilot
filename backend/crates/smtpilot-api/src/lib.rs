use axum::routing::{delete, get, patch, post};
use axum::Router;
use tower_http::cors::{Any, CorsLayer};

pub mod controllers;
pub mod response;
pub mod state;

use state::AppState;

pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let api = Router::new()
        .route("/health", get(controllers::health))
        .route("/auth/login", post(controllers::login))
        .route("/dashboard/stats", get(controllers::dashboard_stats))
        .route(
            "/tenants",
            get(controllers::list_tenants).post(controllers::store_tenant),
        )
        .route(
            "/tenants/:id",
            get(controllers::show_tenant)
                .patch(controllers::update_tenant)
                .delete(controllers::delete_tenant),
        )
        .route(
            "/api-keys",
            get(controllers::list_api_keys).post(controllers::store_api_key),
        )
        .route("/api-keys/:id", delete(controllers::delete_api_key))
        .route(
            "/ip-pools",
            get(controllers::list_ip_pools).post(controllers::store_ip_pool),
        )
        .route(
            "/ip-pools/:id",
            get(controllers::show_ip_pool)
                .patch(controllers::update_ip_pool)
                .delete(controllers::delete_ip_pool),
        )
        .route(
            "/sending-ips",
            get(controllers::list_sending_ips).post(controllers::store_sending_ip),
        )
        .route("/sending-ips/scan-subnet", post(controllers::scan_subnet))
        .route(
            "/sending-ips/:id",
            get(controllers::show_sending_ip)
                .patch(controllers::update_sending_ip)
                .delete(controllers::delete_sending_ip),
        )
        .route(
            "/sending-ips/:id/check-reputation",
            post(controllers::check_ip_reputation),
        )
        .route(
            "/sending-domains",
            get(controllers::list_sending_domains).post(controllers::store_sending_domain),
        )
        .route(
            "/sending-domains/:id",
            get(controllers::show_sending_domain)
                .patch(controllers::update_sending_domain)
                .delete(controllers::delete_sending_domain),
        )
        .route(
            "/sending-domains/:id/verify-dns",
            post(controllers::verify_domain_dns),
        )
        .route(
            "/email-messages",
            get(controllers::list_email_messages).post(controllers::send_email),
        )
        .route(
            "/email-messages/preview-mime",
            post(controllers::preview_mime),
        )
        .route("/email-messages/:id", get(controllers::show_email_message))
        .route(
            "/suppressions",
            get(controllers::list_suppressions).post(controllers::store_suppression),
        )
        .route("/suppressions/:id", delete(controllers::delete_suppression))
        .route(
            "/webhook-endpoints",
            get(controllers::list_webhooks).post(controllers::store_webhook),
        )
        .route(
            "/webhook-endpoints/:id",
            patch(controllers::update_webhook).delete(controllers::delete_webhook),
        )
        .route(
            "/inbound-events",
            get(controllers::list_inbound_events).post(controllers::store_inbound_event),
        );

    Router::new()
        .nest("/api/v1", api)
        .layer(cors)
        .with_state(state)
}
