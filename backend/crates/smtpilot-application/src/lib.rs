pub mod ags_access_service;
pub mod auth_service;
pub mod dtos;
pub mod email_service;
pub mod email_templates;
pub mod ip_service;
pub mod mail_account_service;
pub mod mail_send_service;
pub mod managed_domain_service;
pub mod media_cleanup_service;
pub mod server_mail_service;
pub mod server_service;
pub mod setting_service;

pub use ags_access_service::{
    RoleListFilter, RoleManagementService, UserListFilter, UserManagementService,
};
pub use auth_service::{AuthResult, AuthService, OtpSendResult};
pub use dtos::*;
pub use email_service::{
    DashboardService, InboundBounceService, SuppressionService, WebhookService,
};
pub use ip_service::{IpPoolService, SendingIpService};
pub use mail_account_service::{MailAccountListFilter, MailAccountService, MailConnectionInfo};
pub use mail_send_service::{MailLogListFilter, MailSendResult, MailSendService};
pub use managed_domain_service::{
    DnsRecordListFilter, ManagedDomainListFilter, ManagedDomainService, MediaUploadResult,
    ResolvedMedia, SwitchToDomainResult, VerifyDomainDnsResult,
};
pub use media_cleanup_service::{MediaCleanupReport, MediaCleanupService};
pub use server_mail_service::{
    ServerMailSendResult, ServerMailService, VerifyServerDomainDnsResult,
};
pub use server_service::{
    MailReadinessReport, ServerPublicStatus, ServerService, ServerSetupSteps,
};
pub use setting_service::SettingService;
