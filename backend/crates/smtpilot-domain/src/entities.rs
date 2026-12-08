use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::enums::{
    CodePurpose, CodeStatus, CodeType, DnsRecordType, DnsRecordVerificationStatus, DomainDnsStatus,
    Language, MailAccountStatus, MailLogStatus, ManagedDomainStatus, PlatformService,
    ServerSslStatus, ServerStatus, SettingCategory, UserStatus,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum StreamType {
    Transactional,
    Marketing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpPool {
    pub id: Uuid,
    pub name: String,
    pub stream_type: StreamType,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum IpStatus {
    Active,
    WarmingUp,
    Paused,
    Blacklisted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendingIp {
    pub id: Uuid,
    pub ip_pool_id: Uuid,
    pub ip_address: String,
    pub ehlo_hostname: String,
    pub ptr_record: Option<String>,
    pub fcrdns_valid: bool,
    pub warmup_stage: u8,
    pub daily_limit: u32,
    pub sent_today: u32,
    pub status: IpStatus,
    pub blacklist_hits: Vec<String>,
    pub reputation_score: u8,
    pub last_checked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SuppressionReason {
    HardBounce,
    SpamComplaint,
    Unsubscribe,
    Manual,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suppression {
    pub id: Uuid,
    pub email: String,
    pub reason: SuppressionReason,
    pub detail: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookEndpoint {
    pub id: Uuid,
    pub url: String,
    pub events: Vec<String>,
    pub secret: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum InboundEventType {
    HardBounce,
    SoftBounce,
    SpamComplaint,
    InboundReply,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundEvent {
    pub id: Uuid,
    pub event_type: InboundEventType,
    pub sender_email: String,
    pub recipient_email: String,
    pub diagnostic_code: Option<String>,
    pub raw_summary: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointRecord {
    pub id: Uuid,
    pub method: String,
    pub service: PlatformService,
    pub path: String,
    pub need_authentication: bool,
    pub need_authorization: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRecord {
    pub id: Uuid,
    pub key: String,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct EndpointSyncItem {
    pub method: String,
    pub service: PlatformService,
    pub path: String,
    pub need_authentication: bool,
    pub need_authorization: bool,
    pub permission_keys: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PermissionSyncItem {
    pub key: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct EndpointWithPermissions {
    pub endpoint: EndpointRecord,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AuthenticatedSubject {
    pub subject_id: String,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: Uuid,
    pub username: Option<String>,
    pub email: Option<String>,
    pub country_code: Option<String>,
    pub phone: Option<String>,
    #[serde(skip_serializing)]
    pub password: String,
    pub status: UserStatus,
    pub email_verify_at: Option<DateTime<Utc>>,
    pub phone_verify_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserWithAccess {
    #[serde(flatten)]
    pub user: User,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub id: Uuid,
    pub key: String,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleWithPermissions {
    #[serde(flatten)]
    pub role: Role,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserAdminView {
    #[serde(flatten)]
    pub user: User,
    pub roles: Vec<String>,
    pub direct_permissions: Vec<String>,
    pub effective_permissions: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RoleSyncItem {
    pub key: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct AdminBootstrapInput {
    pub username: Option<String>,
    pub email: Option<String>,
    pub password_hash: String,
}

#[derive(Debug, Clone)]
pub struct AdminBootstrapResult {
    pub user_id: Uuid,
    pub created: bool,
    pub assigned_permissions_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Code {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub destination: String,
    pub ip: Option<String>,
    pub language: Language,
    #[serde(rename = "type")]
    pub code_type: CodeType,
    pub purpose: CodePurpose,
    pub value: String,
    pub expired_at: Option<DateTime<Utc>>,
    pub used_at: Option<DateTime<Utc>>,
    pub status: CodeStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub id: Uuid,
    pub category: SettingCategory,
    pub title: String,
    pub key: String,
    pub value: Option<String>,
    pub is_secret: bool,
    pub meta: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

impl Setting {
    pub fn redacted(mut self) -> Self {
        if self.is_secret && self.value.is_some() {
            self.value = Some("********".to_string());
        }
        self
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingSeedItem {
    pub category: SettingCategory,
    pub title: String,
    pub key: String,
    pub value: Option<String>,
    #[serde(default)]
    pub is_secret: bool,
    #[serde(default)]
    pub meta: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedDomain {
    pub id: Uuid,
    pub user_id: Uuid,
    pub domain: String,
    pub status: ManagedDomainStatus,
    pub admin_permit: bool,
    pub dkim_selector: Option<String>,
    pub dkim_public_key: Option<String>,
    #[serde(skip_serializing)]
    pub dkim_private_key: Option<String>,
    pub mx_verified: bool,
    pub spf_verified: bool,
    pub dkim_verified: bool,
    pub dmarc_verified: bool,
    pub dns_status: DomainDnsStatus,
    pub last_dns_checked_at: Option<DateTime<Utc>>,
    pub bimi_media_id: Option<Uuid>,
    #[serde(default)]
    pub media_link: Option<String>,
    pub meta: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

pub fn build_media_link(media_id: Option<Uuid>, base_domain: Option<&str>) -> Option<String> {
    let id = media_id?;
    match base_domain.map(str::trim).filter(|s| !s.is_empty()) {
        Some(domain) => Some(format!("https://{domain}/api/v1/media/{id}")),
        None => Some(format!("/api/v1/media/{id}")),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainDnsRecord {
    pub id: Uuid,
    pub domain_id: Uuid,
    #[serde(rename = "type")]
    pub record_type: DnsRecordType,
    pub name: String,
    pub value: Option<String>,
    pub ttl: Option<i32>,
    pub priority: Option<i32>,
    pub purpose: Option<String>,
    pub verification_status: DnsRecordVerificationStatus,
    pub verified_at: Option<DateTime<Utc>>,
    pub last_checked_at: Option<DateTime<Utc>>,
    pub is_proxied: bool,
    pub provider_record_id: Option<String>,
    pub meta: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailAccount {
    pub id: Uuid,
    pub domain_id: Uuid,
    pub user_id: Uuid,
    pub local_part: String,
    pub email: String,
    pub display_name: Option<String>,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub quota_mb: i32,
    pub daily_send_limit: i32,
    pub accept_replies: bool,
    pub status: MailAccountStatus,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailLog {
    pub id: Uuid,
    pub mail_account_id: Uuid,
    pub domain_id: Uuid,
    pub user_id: Uuid,
    pub from_email: String,
    pub to_email: String,
    pub subject: String,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    pub message_id: String,
    pub dkim_signed: bool,
    pub status: MailLogStatus,
    pub smtp_response: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerDomain {
    pub id: Uuid,
    pub domain: String,
    pub ssl_status: ServerSslStatus,
    pub privkey_path: Option<String>,
    pub fullchain_path: Option<String>,
    pub dkim_selector: Option<String>,
    pub dkim_public_key: Option<String>,
    #[serde(skip_serializing)]
    pub dkim_private_key: Option<String>,
    pub mx_verified: bool,
    pub spf_verified: bool,
    pub dkim_verified: bool,
    pub dmarc_verified: bool,
    pub dns_status: DomainDnsStatus,
    pub last_dns_checked_at: Option<DateTime<Utc>>,
    pub status: ManagedDomainStatus,
    pub admin_permit: bool,
    pub meta: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerDomainDnsRecord {
    pub id: Uuid,
    pub server_domain_id: Uuid,
    #[serde(rename = "type")]
    pub record_type: DnsRecordType,
    pub name: String,
    pub value: String,
    pub ttl: i32,
    pub priority: Option<i32>,
    pub purpose: Option<String>,
    pub verification_status: DnsRecordVerificationStatus,
    pub verified_at: Option<DateTime<Utc>>,
    pub last_checked_at: Option<DateTime<Utc>>,
    pub is_proxied: bool,
    pub provider_record_id: Option<String>,
    pub meta: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerMailAccount {
    pub id: Uuid,
    pub server_domain_id: Uuid,
    pub local_part: String,
    pub email: String,
    pub display_name: Option<String>,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub quota_mb: i32,
    pub daily_send_limit: i32,
    pub accept_replies: bool,
    pub status: MailAccountStatus,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerMailLog {
    pub id: Uuid,
    pub server_mail_account_id: Uuid,
    pub server_domain_id: Uuid,
    pub from_email: String,
    pub to_email: String,
    pub subject: String,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    pub message_id: String,
    pub dkim_signed: bool,
    pub status: MailLogStatus,
    pub smtp_response: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub id: Uuid,
    pub status: ServerStatus,
    pub domain: Option<String>,
    pub mail_hostname: Option<String>,
    pub ipv4: Option<String>,
    pub ipv6: Option<String>,
    pub enforce_domain_only: bool,
    pub ssl_status: ServerSslStatus,
    pub ssl_certbot_email: Option<String>,
    pub ssl_privkey_path: Option<String>,
    pub ssl_fullchain_path: Option<String>,
    pub ssl_expires_at: Option<DateTime<Utc>>,
    pub storage_disk: String,
    pub meta: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub id: Uuid,
    pub disk: String,
    pub object_key: String,
    pub original_name: String,
    pub extension: Option<String>,
    pub mime_type: String,
    pub size: i64,
    pub checksum: String,
    pub meta: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
