pub mod auth_service;
pub mod domain_service;
pub mod dtos;
pub mod email_service;
pub mod ip_service;
pub mod setting_service;
pub mod tenant_service;

pub use auth_service::{AuthResult, AuthService};
pub use domain_service::SendingDomainService;
pub use dtos::*;
pub use email_service::{
    DashboardService, EmailDispatchService, InboundBounceService, SuppressionService,
    WebhookService,
};
pub use ip_service::{IpPoolService, SendingIpService};
pub use setting_service::{SettingService, SwitchToDomainResult};
pub use tenant_service::{ApiKeyService, TenantService};
