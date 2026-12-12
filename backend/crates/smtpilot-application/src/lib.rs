pub mod ags_access_service;
pub mod asset_service;
pub mod auth_service;
pub mod dtos;
pub mod email_service;
pub mod email_templates;
pub mod ip_service;
pub mod job_worker_service;
pub mod mail_account_service;
pub mod mail_send_service;
pub mod managed_domain_service;
pub mod media_cleanup_service;
pub mod notification_service;
pub mod server_mail_service;
pub mod server_service;
pub mod setting_service;
pub mod storage_billing_service;
pub mod storage_usage_service;
pub mod user_profile_service;

pub use ags_access_service::{
    RoleListFilter, RoleManagementService, UserListFilter, UserManagementService,
};
pub use asset_service::AssetService;
pub use auth_service::{AuthResult, AuthService, OtpSendResult};
pub use dtos::*;
pub use email_service::{
    DashboardService, InboundBounceService, SuppressionService, WebhookService,
};
pub use ip_service::{IpPoolService, SendingIpService};
pub use job_worker_service::JobWorkerService;
pub use mail_account_service::{MailAccountListFilter, MailAccountService, MailConnectionInfo};
pub use mail_send_service::{MailLogListFilter, MailSendResult, MailSendService};
pub use managed_domain_service::{
    DnsRecordListFilter, ManagedDomainListFilter, ManagedDomainService, MediaUploadResult,
    ResolvedMedia, SwitchToDomainResult, VerifyDomainDnsResult,
};
pub use media_cleanup_service::{MediaCleanupReport, MediaCleanupService};
pub use notification_service::NotificationService;
pub use server_mail_service::{
    ServerMailSendResult, ServerMailService, VerifyServerDomainDnsResult,
};
pub use server_service::{
    MailReadinessReport, ServerPublicStatus, ServerService, ServerSetupSteps,
};
pub use setting_service::SettingService;
pub use storage_billing_service::StorageBillingService;
pub use storage_usage_service::StorageUsageService;
pub use user_profile_service::UserProfileService;
