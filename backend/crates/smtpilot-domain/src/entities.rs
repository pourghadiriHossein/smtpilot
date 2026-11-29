use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::enums::{
    CodeStatus, CodeType, DnsRecordType, Language, ManagedDomainStatus, PlatformService,
    SettingCategory, SslStatus, UserStatus,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TenantStatus {
    Active,
    Suspended,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tenant {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub status: TenantStatus,
    pub daily_quota: u32,
    pub monthly_quota: u32,
    pub sent_today: u32,
    pub sent_this_month: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKey {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub name: String,
    pub key_prefix: String,
    #[serde(skip_serializing)]
    pub key_hash: String,
    pub scopes: Vec<String>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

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
pub enum DomainStatus {
    Pending,
    Verified,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendingDomain {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub ip_pool_id: Option<Uuid>,
    pub domain: String,
    pub dkim_selector: String,
    pub dkim_public_key: String,
    #[serde(skip_serializing)]
    pub dkim_private_key: String,
    pub spf_verified: bool,
    pub dkim_verified: bool,
    pub dmarc_verified: bool,
    pub status: DomainStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DeliveryStatus {
    Queued,
    Delivered,
    DryRun,
    Bounced,
    Suppressed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailMessage {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub sending_domain_id: Uuid,
    pub sending_ip_id: Option<Uuid>,
    pub from_email: String,
    pub to_email: String,
    pub subject: String,
    pub stream_type: StreamType,
    pub status: DeliveryStatus,
    pub message_id_header: String,
    pub dkim_signed: bool,
    pub has_text_fallback: bool,
    pub has_unsubscribe_header: bool,
    pub smtp_response: Option<String>,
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
    pub tenant_id: Uuid,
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
    pub tenant_id: Uuid,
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
    pub tenant_id: Option<Uuid>,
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
    pub meta: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingSeedItem {
    pub category: SettingCategory,
    pub title: String,
    pub key: String,
    pub value: Option<String>,
    #[serde(default)]
    pub meta: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedDomain {
    pub id: Uuid,
    pub user_id: Uuid,
    pub domain: String,
    pub ssl_status: SslStatus,
    pub privkey_path: Option<String>,
    pub fullchain_path: Option<String>,
    pub status: ManagedDomainStatus,
    pub admin_permit: bool,
    pub meta: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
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
    pub is_proxied: bool,
    pub provider_record_id: Option<String>,
    pub meta: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
