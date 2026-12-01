use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use uuid::Uuid;

use crate::entities::{AuthenticatedSubject, InboundEventType};
use crate::error::AppError;

#[derive(Debug, Clone)]
pub struct MimeComposeInput {
    pub from_name: Option<String>,
    pub from_email: String,
    pub to_email: String,
    pub subject: String,
    pub html_body: Option<String>,
    pub text_body: Option<String>,
    pub unsubscribe_url: Option<String>,
    pub message_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposedMimeOutput {
    pub raw_rfc822: String,
    pub has_text_fallback: bool,
    pub has_unsubscribe_header: bool,
}

pub trait MimeComposer: Send + Sync {
    fn compose(&self, input: &MimeComposeInput) -> Result<ComposedMimeOutput, AppError>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DkimKeyPair {
    pub public_key_dns_txt: String,
    pub private_key_pem: String,
}

pub trait DkimSigner: Send + Sync {
    fn generate_key_pair(&self) -> Result<DkimKeyPair, AppError>;
    fn sign_message(
        &self,
        raw_message: &str,
        domain: &str,
        selector: &str,
        private_key_pem: &str,
    ) -> Result<String, AppError>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpReputationReport {
    pub ip_address: String,
    pub ptr_record: Option<String>,
    pub fcrdns_valid: bool,
    pub blacklist_hits: Vec<String>,
    pub reputation_score: u8,
    pub checked_lists_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainDnsReport {
    pub domain: String,
    pub spf_verified: bool,
    pub dkim_verified: bool,
    pub dmarc_verified: bool,
    pub mx_records: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelDomainDnsReport {
    pub domain: String,
    pub expected_ip: Option<String>,
    pub resolved_ips: Vec<String>,
    pub ns_records: Vec<String>,
    pub points_to_server: bool,
    pub can_switch_to_domain: bool,
}

#[async_trait]
pub trait DnsInspector: Send + Sync {
    async fn inspect_ip(&self, ip_address: &str, ehlo_hostname: &str) -> IpReputationReport;
    async fn inspect_domain(&self, domain: &str, dkim_selector: &str) -> DomainDnsReport;
    async fn inspect_panel_domain(
        &self,
        domain: &str,
        expected_ip: Option<&str>,
    ) -> PanelDomainDnsReport;
    async fn query_records(&self, name: &str, record_type: &str) -> Vec<String>;
}

#[derive(Debug, Clone)]
pub struct DispatchPayload {
    pub source_ip: String,
    pub ehlo_hostname: String,
    pub from_email: String,
    pub to_email: String,
    pub signed_rfc822: String,
}

#[derive(Debug, Clone)]
pub struct DispatchResult {
    pub delivered: bool,
    pub dry_run: bool,
    pub smtp_response: String,
}

#[async_trait]
pub trait MailTransport: Send + Sync {
    async fn send(&self, payload: DispatchPayload) -> Result<DispatchResult, AppError>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedInboundReport {
    pub event_type: InboundEventType,
    pub sender_email: String,
    pub recipient_email: String,
    pub diagnostic_code: Option<String>,
    pub summary: String,
}

pub trait BounceParser: Send + Sync {
    fn parse_raw_email(&self, raw_email: &[u8]) -> Result<ParsedInboundReport, AppError>;
}

#[async_trait]
pub trait TokenAuthenticator: Send + Sync {
    async fn authenticate(
        &self,
        authorization_header: Option<&str>,
    ) -> Result<AuthenticatedSubject, AppError>;
}

#[async_trait]
pub trait PermissionAuthorizer: Send + Sync {
    async fn authorize(
        &self,
        subject: &AuthenticatedSubject,
        required_permissions: &[String],
    ) -> Result<(), AppError>;
}

pub trait PasswordHasher: Send + Sync {
    fn hash_password(&self, plain: &str) -> Result<String, AppError>;
    fn verify_password(&self, plain: &str, hash: &str) -> Result<bool, AppError>;
}

pub trait TokenService: Send + Sync {
    fn issue_token(&self, user_id: Uuid) -> Result<String, AppError>;
    fn verify_token(&self, token: &str) -> Result<Uuid, AppError>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CertbotStatus {
    pub installed: bool,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CertbotInstallResult {
    pub installed: bool,
    pub version: Option<String>,
    pub output: String,
}

#[derive(Debug, Clone)]
pub struct CertbotIssueInput {
    pub domain: String,
    pub email: String,
    pub challenge_method: String,
    pub webroot: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CertbotIssueResult {
    pub domain: String,
    pub privkey_path: String,
    pub fullchain_path: String,
    pub output: String,
}

#[async_trait]
pub trait CertbotManager: Send + Sync {
    async fn check_status(&self) -> CertbotStatus;
    async fn install_certbot(&self) -> Result<CertbotInstallResult, AppError>;
    async fn issue_certificate(&self, input: &CertbotIssueInput) -> Result<CertbotIssueResult, AppError>;
}
