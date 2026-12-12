pub mod asset;
pub mod auth;
pub mod dashboard;
pub mod domains;
pub mod health;
pub mod inbound_events;
pub mod ip_pools;
pub mod mail_accounts;
pub mod mail_send;
pub mod notifications;
pub mod roles;
pub mod sending_ips;
pub mod server;
pub mod settings;
pub mod storage;
pub mod suppressions;
pub mod users;
pub mod webhook_endpoints;

use crate::registry::EndpointRegistry;

pub fn register_all(registry: EndpointRegistry) -> EndpointRegistry {
    let registry = health::register(registry);
    let registry = auth::register(registry);
    let registry = dashboard::register(registry);
    let registry = ip_pools::register(registry);
    let registry = mail_accounts::register(registry);
    let registry = mail_send::register(registry);
    let registry = sending_ips::register(registry);
    let registry = suppressions::register(registry);
    let registry = webhook_endpoints::register(registry);
    let registry = inbound_events::register(registry);
    let registry = settings::register(registry);
    let registry = domains::register(registry);
    let registry = users::register(registry);
    let registry = server::register(registry);
    let registry = storage::register(registry);
    let registry = notifications::register(registry);
    let registry = asset::register(registry);
    roles::register(registry)
}
