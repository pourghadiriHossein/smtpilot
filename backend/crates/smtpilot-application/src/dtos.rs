use serde::{Deserialize, Serialize};
use smtpilot_domain::{
    InboundEventType, IpStatus, Language, MailAccountStatus, ManagedDomainStatus, PatchField,
    SettingCategory, StreamType, SuppressionReason, UserProfileType, UserStatus,
};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateIpPoolDto {
    pub name: String,
    pub stream_type: StreamType,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateIpPoolDto {
    #[serde(default)]
    pub name: PatchField<String>,
    #[serde(default)]
    pub stream_type: PatchField<StreamType>,
    #[serde(default)]
    pub description: PatchField<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSendingIpDto {
    pub ip_pool_id: Uuid,
    pub ip_address: String,
    pub ehlo_hostname: String,
    pub daily_limit: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSendingIpDto {
    #[serde(default)]
    pub ip_pool_id: PatchField<Uuid>,
    #[serde(default)]
    pub ehlo_hostname: PatchField<String>,
    #[serde(default)]
    pub daily_limit: PatchField<u32>,
    #[serde(default)]
    pub warmup_stage: PatchField<u8>,
    #[serde(default)]
    pub status: PatchField<IpStatus>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSubnetDto {
    pub start_ip: String,
    pub end_ip: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSuppressionDto {
    pub email: String,
    pub reason: SuppressionReason,
    pub detail: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWebhookDto {
    pub url: String,
    pub events: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateWebhookDto {
    #[serde(default)]
    pub url: PatchField<String>,
    #[serde(default)]
    pub events: PatchField<Vec<String>>,
    #[serde(default)]
    pub is_active: PatchField<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestInboundDto {
    pub raw_email: Option<String>,
    pub event_type: Option<InboundEventType>,
    pub sender_email: Option<String>,
    pub recipient_email: Option<String>,
    pub diagnostic_code: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardStats {
    pub total_users: usize,
    pub active_ips: usize,
    pub paused_or_blacklisted_ips: usize,
    pub verified_domains: usize,
    pub total_sent_messages: usize,
    pub delivered_messages: usize,
    pub suppressed_recipients: usize,
    pub inbound_bounces_count: usize,
    pub average_ip_reputation: u8,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSettingDto {
    pub category: SettingCategory,
    pub title: String,
    pub key: String,
    pub value: Option<String>,
    #[serde(default)]
    pub is_secret: bool,
    pub meta: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingDto {
    #[serde(default)]
    pub category: PatchField<SettingCategory>,
    #[serde(default)]
    pub title: PatchField<String>,
    #[serde(default)]
    pub key: PatchField<String>,
    #[serde(default)]
    pub value: PatchField<String>,
    #[serde(default)]
    pub is_secret: PatchField<bool>,
    #[serde(default)]
    pub meta: PatchField<serde_json::Value>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PanelDomainActionDto {
    pub domain: Option<String>,
    pub server_ip: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueSslDto {
    pub domain: Option<String>,
    pub email: String,
    #[serde(default)]
    pub agree_tos: bool,
    pub challenge_method: Option<String>,
    pub webroot: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeoMetadata {
    pub meta_title: String,
    pub meta_description: String,
    pub meta_keywords: String,
    pub og_image: Option<String>,
    pub robots: String,
    pub canonical_url: Option<String>,
    pub panel_domain: Option<String>,
    pub protocol: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserDto {
    pub username: Option<String>,
    pub email: Option<String>,
    pub country_code: Option<String>,
    pub phone: Option<String>,
    pub password: String,
    pub status: Option<UserStatus>,
    pub roles: Option<Vec<String>>,
    pub permissions: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserDto {
    #[serde(default)]
    pub username: PatchField<String>,
    #[serde(default)]
    pub email: PatchField<String>,
    #[serde(default)]
    pub country_code: PatchField<String>,
    #[serde(default)]
    pub phone: PatchField<String>,
    #[serde(default)]
    pub password: PatchField<String>,
    #[serde(default)]
    pub status: PatchField<UserStatus>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncUserAccessDto {
    pub roles: Option<Vec<String>>,
    pub permissions: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRoleDto {
    pub key: String,
    pub title: String,
    pub permissions: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRoleDto {
    #[serde(default)]
    pub key: PatchField<String>,
    #[serde(default)]
    pub title: PatchField<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRolePermissionsDto {
    pub permissions: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProfileDto {
    #[serde(default)]
    pub username: PatchField<String>,
    #[serde(default)]
    pub email: PatchField<String>,
    #[serde(default)]
    pub country_code: PatchField<String>,
    #[serde(default)]
    pub phone: PatchField<String>,
    #[serde(default)]
    pub preferred_language: PatchField<Language>,
    #[serde(default)]
    pub notify_pricing_changes: PatchField<bool>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpsertUserProfileDto {
    #[serde(default)]
    pub profile_type: PatchField<UserProfileType>,
    #[serde(default)]
    pub first_name: PatchField<String>,
    #[serde(default)]
    pub last_name: PatchField<String>,
    #[serde(default)]
    pub national_code: PatchField<String>,
    #[serde(default)]
    pub company_name: PatchField<String>,
    #[serde(default)]
    pub economic_code: PatchField<String>,
    #[serde(default)]
    pub registration_number: PatchField<String>,
    #[serde(default)]
    pub national_id: PatchField<String>,
    #[serde(default)]
    pub phone: PatchField<String>,
    #[serde(default)]
    pub postal_code: PatchField<String>,
    #[serde(default)]
    pub address: PatchField<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateNotificationDto {
    pub user_id: Uuid,
    #[serde(default)]
    pub notification_type: Option<String>,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeOwnPasswordDto {
    pub code: String,
    pub new_password: String,
    pub confirm_password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyEmailCodeDto {
    pub code: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetPasswordDto {
    pub email: String,
    pub code: String,
    #[serde(default)]
    pub exp: Option<i64>,
    #[serde(default)]
    pub sig: Option<String>,
    pub new_password: String,
    pub confirm_password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMyDomainDto {
    pub domain: String,
    #[serde(default)]
    pub bimi_logo_url: Option<String>,
    #[serde(default)]
    pub bimi_vmc_url: Option<String>,
    #[serde(default)]
    pub bimi_media_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadBimiLogoDto {
    pub filename: String,
    pub content_base64: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateManagedDomainDto {
    #[serde(default)]
    pub admin_permit: PatchField<bool>,
    #[serde(default)]
    pub status: PatchField<ManagedDomainStatus>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMailAccountDto {
    pub domain_id: Uuid,
    pub local_part: String,
    pub display_name: Option<String>,
    pub password: String,
    #[serde(default = "default_true")]
    pub accept_replies: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMailAccountDto {
    #[serde(default)]
    pub display_name: PatchField<String>,
    #[serde(default)]
    pub password: PatchField<String>,
    #[serde(default)]
    pub accept_replies: PatchField<bool>,
    #[serde(default)]
    pub status: PatchField<MailAccountStatus>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateServerMailAccountDto {
    pub local_part: String,
    pub display_name: Option<String>,
    pub password: String,
    #[serde(default = "default_true")]
    pub accept_replies: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateServerMailAccountDto {
    #[serde(default)]
    pub display_name: PatchField<String>,
    #[serde(default)]
    pub password: PatchField<String>,
    #[serde(default)]
    pub accept_replies: PatchField<bool>,
    #[serde(default)]
    pub status: PatchField<MailAccountStatus>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendServerMailDto {
    pub server_mail_account_id: Uuid,
    pub to_email: String,
    pub subject: String,
    #[serde(default)]
    pub html_body: Option<String>,
    #[serde(default)]
    pub text_body: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailAttachmentDto {
    pub filename: String,
    #[serde(default)]
    pub content_type: Option<String>,
    pub content_base64: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendMailboxEmailDto {
    pub mail_account_id: Uuid,
    pub to_email: String,
    pub subject: String,
    pub html_body: Option<String>,
    pub text_body: Option<String>,
    pub unsubscribe_url: Option<String>,
    #[serde(default)]
    pub stream_type: Option<StreamType>,
    #[serde(default)]
    pub attachments: Vec<EmailAttachmentDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupAdminDto {
    pub username: String,
    pub email: String,
    pub password: String,
    pub confirm_password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupDomainDto {
    pub domain: String,
    pub ipv4: String,
    #[serde(default)]
    pub ipv6: Option<String>,
    #[serde(default)]
    pub mail_hostname: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupSslDto {
    pub email: String,
    #[serde(default)]
    pub r#async: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStorageDto {
    pub disk: String,
    #[serde(default)]
    pub test_only: bool,
    #[serde(default, alias = "endpoint")]
    pub s3_endpoint: Option<String>,
    #[serde(default, alias = "region")]
    pub s3_region: Option<String>,
    #[serde(default, alias = "bucket")]
    pub s3_bucket: Option<String>,
    #[serde(default, alias = "accessKeyId")]
    pub s3_access_key: Option<String>,
    #[serde(default, alias = "secretAccessKey")]
    pub s3_secret_key: Option<String>,
    #[serde(default, alias = "publicBaseUrl")]
    pub s3_public_base_url: Option<String>,
    #[serde(default, alias = "forcePathStyle")]
    pub s3_force_path_style: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupMailVerifyDto {
    #[serde(default)]
    pub confirm_activate: bool,
    #[serde(default)]
    pub force_activate: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateServerDto {
    #[serde(default)]
    pub status: PatchField<smtpilot_domain::ServerStatus>,
    #[serde(default)]
    pub ipv6: PatchField<String>,
    #[serde(default)]
    pub enforce_domain_only: PatchField<bool>,
    #[serde(default)]
    pub ssl_certbot_email: PatchField<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertWalletToPiloDto {
    pub pilo_amount: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllocatePiloToAccountDto {
    pub mail_account_id: Uuid,
    pub pilo_amount: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminGiftAssetDto {
    pub user_id: Uuid,
    pub asset_type: String,
    pub amount: i64,
    #[serde(default)]
    pub description: Option<String>,
}
