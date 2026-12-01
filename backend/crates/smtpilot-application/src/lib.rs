pub mod ags_access_service;
pub mod auth_service;
pub mod domain_service;
pub mod dtos;
pub mod email_service;
pub mod ip_service;
pub mod mail_account_service;
pub mod mail_send_service;
pub mod managed_domain_service;
pub mod setting_service;
pub mod tenant_service;

pub use ags_access_service::{
    RoleListFilter, RoleManagementService, UserListFilter, UserManagementService,
};
pub use auth_service::{AuthResult, AuthService};
pub use domain_service::SendingDomainService;
pub use dtos::*;
pub use email_service::{
    DashboardService, EmailDispatchService, InboundBounceService, SuppressionService,
    WebhookService,
};
pub use ip_service::{IpPoolService, SendingIpService};
pub use mail_account_service::{MailAccountListFilter, MailAccountService, MailConnectionInfo};
pub use mail_send_service::{MailLogListFilter, MailSendResult, MailSendService};
pub use managed_domain_service::{
    DnsRecordListFilter, ManagedDomainListFilter, ManagedDomainService, SwitchToDomainResult,
    VerifyDomainDnsResult,
};
pub use setting_service::SettingService;
pub use tenant_service::{ApiKeyService, TenantService};
