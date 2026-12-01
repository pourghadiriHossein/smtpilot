use serde::{Deserialize, Serialize};
use smtpilot_domain::{
    InboundEventType, IpStatus, MailAccountStatus, ManagedDomainStatus, PatchField,
    SettingCategory, StreamType, SuppressionReason, TenantStatus, UserStatus,
};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTenantDto {
    pub name: String,
    pub slug: String,
    pub daily_quota: Option<u32>,
    pub monthly_quota: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTenantDto {
    #[serde(default)]
    pub name: PatchField<String>,
    #[serde(default)]
    pub status: PatchField<TenantStatus>,
    #[serde(default)]
    pub daily_quota: PatchField<u32>,
    #[serde(default)]
    pub monthly_quota: PatchField<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateApiKeyDto {
    pub tenant_id: Uuid,
    pub name: String,
    pub scopes: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedApiKeyResponse {
    pub api_key: smtpilot_domain::ApiKey,
    pub plain_text_key: String,
}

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
pub struct CreateSendingDomainDto {
    pub tenant_id: Uuid,
    pub ip_pool_id: Option<Uuid>,
    pub domain: String,
    pub dkim_selector: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSendingDomainDto {
    #[serde(default)]
    pub ip_pool_id: PatchField<Uuid>,
    #[serde(default)]
    pub dkim_selector: PatchField<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendEmailDto {
    pub tenant_id: Uuid,
    pub from_name: Option<String>,
    pub from_email: String,
    pub to_email: String,
    pub subject: String,
    pub html_body: Option<String>,
    pub text_body: Option<String>,
    pub stream_type: Option<StreamType>,
    pub unsubscribe_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MimePreviewResponse {
    pub raw_rfc822: String,
    pub has_text_fallback: bool,
    pub has_unsubscribe_header: bool,
    pub dkim_signed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSuppressionDto {
    pub tenant_id: Uuid,
    pub email: String,
    pub reason: SuppressionReason,
    pub detail: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWebhookDto {
    pub tenant_id: Uuid,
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
    pub tenant_id: Option<Uuid>,
    pub raw_email: Option<String>,
    pub event_type: Option<InboundEventType>,
    pub sender_email: Option<String>,
    pub recipient_email: Option<String>,
    pub diagnostic_code: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardStats {
    pub total_tenants: usize,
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
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeOwnPasswordDto {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMyDomainDto {
    pub domain: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateManagedDomainDto {
    #[serde(default)]
    pub admin_permit: PatchField<bool>,
    #[serde(default)]
    pub status: PatchField<ManagedDomainStatus>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMailAccountDto {
    pub domain_id: Uuid,
    pub local_part: String,
    pub display_name: Option<String>,
    pub password: String,
    pub quota_mb: Option<i32>,
    pub daily_send_limit: Option<i32>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMailAccountDto {
    #[serde(default)]
    pub display_name: PatchField<String>,
    #[serde(default)]
    pub password: PatchField<String>,
    #[serde(default)]
    pub quota_mb: PatchField<i32>,
    #[serde(default)]
    pub daily_send_limit: PatchField<i32>,
    #[serde(default)]
    pub status: PatchField<MailAccountStatus>,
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
}
