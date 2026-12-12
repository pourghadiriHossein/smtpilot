use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlatformService {
    Ags,
    Domain,
    Mail,
    Asset,
}

impl PlatformService {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Ags => "ags",
            Self::Domain => "domain",
            Self::Mail => "mail",
            Self::Asset => "asset",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "ags" => Some(Self::Ags),
            "domain" => Some(Self::Domain),
            "mail" => Some(Self::Mail),
            "asset" => Some(Self::Asset),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UserStatus {
    Active,
    Inactive,
}

impl UserStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "active" => Some(Self::Active),
            "inactive" => Some(Self::Inactive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Fa,
}

impl Language {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fa => "fa",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "en" => Some(Self::En),
            "fa" => Some(Self::Fa),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CodeType {
    Email,
    Sms,
}

impl CodeType {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Sms => "sms",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "email" => Some(Self::Email),
            "sms" => Some(Self::Sms),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CodeStatus {
    Valid,
    Invalid,
}

impl CodeStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::Invalid => "invalid",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "valid" => Some(Self::Valid),
            "invalid" => Some(Self::Invalid),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodePurpose {
    Login,
    VerifyEmail,
    VerifyPhone,
    ResetPassword,
}

impl CodePurpose {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Login => "login",
            Self::VerifyEmail => "verify_email",
            Self::VerifyPhone => "verify_phone",
            Self::ResetPassword => "reset_password",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "login" => Some(Self::Login),
            "verify_email" => Some(Self::VerifyEmail),
            "verify_phone" => Some(Self::VerifyPhone),
            "reset_password" => Some(Self::ResetPassword),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingCategory {
    General,
    Dns,
    Seo,
    Ssl,
    Security,
    Mail,
    Notifications,
    Billing,
}

impl SettingCategory {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Dns => "dns",
            Self::Seo => "seo",
            Self::Ssl => "ssl",
            Self::Security => "security",
            Self::Mail => "mail",
            Self::Notifications => "notifications",
            Self::Billing => "billing",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "general" => Some(Self::General),
            "dns" => Some(Self::Dns),
            "seo" => Some(Self::Seo),
            "ssl" => Some(Self::Ssl),
            "security" => Some(Self::Security),
            "mail" => Some(Self::Mail),
            "notifications" => Some(Self::Notifications),
            "billing" => Some(Self::Billing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SslStatus {
    Valid,
    Invalid,
}

impl SslStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::Invalid => "invalid",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "valid" => Some(Self::Valid),
            "invalid" => Some(Self::Invalid),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ServerStatus {
    WithoutSuperAdmin,
    Init,
    Active,
    Inactive,
}

impl ServerStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::WithoutSuperAdmin => "without_super_admin",
            Self::Init => "init",
            Self::Active => "active",
            Self::Inactive => "inactive",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "without_super_admin" => Some(Self::WithoutSuperAdmin),
            "init" => Some(Self::Init),
            "active" => Some(Self::Active),
            "inactive" => Some(Self::Inactive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerSslStatus {
    Pending,
    Active,
    Expired,
    Failed,
}

impl ServerSslStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::Expired => "expired",
            Self::Failed => "failed",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::Pending),
            "active" => Some(Self::Active),
            "expired" => Some(Self::Expired),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ManagedDomainStatus {
    Active,
    Inactive,
}

impl ManagedDomainStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "active" => Some(Self::Active),
            "inactive" => Some(Self::Inactive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DomainDnsStatus {
    Pending,
    Partial,
    Verified,
}

impl DomainDnsStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Partial => "partial",
            Self::Verified => "verified",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::Pending),
            "partial" => Some(Self::Partial),
            "verified" => Some(Self::Verified),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SslMode {
    External,
    Internal,
}

impl SslMode {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::External => "external",
            Self::Internal => "internal",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "external" => Some(Self::External),
            "internal" => Some(Self::Internal),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DnsRecordType {
    A,
    Aaaa,
    Cname,
    Txt,
    Mx,
    Ns,
    Srv,
    Ptr,
    Caa,
    Soa,
    Aname,
}

impl DnsRecordType {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::A => "a",
            Self::Aaaa => "aaaa",
            Self::Cname => "cname",
            Self::Txt => "txt",
            Self::Mx => "mx",
            Self::Ns => "ns",
            Self::Srv => "srv",
            Self::Ptr => "ptr",
            Self::Caa => "caa",
            Self::Soa => "soa",
            Self::Aname => "aname",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "a" => Some(Self::A),
            "aaaa" => Some(Self::Aaaa),
            "cname" => Some(Self::Cname),
            "txt" => Some(Self::Txt),
            "mx" => Some(Self::Mx),
            "ns" => Some(Self::Ns),
            "srv" => Some(Self::Srv),
            "ptr" => Some(Self::Ptr),
            "caa" => Some(Self::Caa),
            "soa" => Some(Self::Soa),
            "aname" => Some(Self::Aname),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DnsRecordVerificationStatus {
    Pending,
    Verified,
    Failed,
}

impl DnsRecordVerificationStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Verified => "verified",
            Self::Failed => "failed",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::Pending),
            "verified" => Some(Self::Verified),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MailAccountStatus {
    Active,
    Inactive,
    Suspended,
}

impl MailAccountStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
            Self::Suspended => "suspended",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "active" => Some(Self::Active),
            "inactive" => Some(Self::Inactive),
            "suspended" => Some(Self::Suspended),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaOwnerScope {
    User,
    Server,
}

impl MediaOwnerScope {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Server => "server",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "user" => Some(Self::User),
            "server" => Some(Self::Server),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UserProfileType {
    Natural,
    Legal,
}

impl UserProfileType {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Natural => "natural",
            Self::Legal => "legal",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "natural" => Some(Self::Natural),
            "legal" => Some(Self::Legal),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    Pending,
    Processing,
    Completed,
    Failed,
}

impl JobStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Processing => "processing",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::Pending),
            "processing" => Some(Self::Processing),
            "completed" => Some(Self::Completed),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailLogStatus {
    Queued,
    DryRun,
    Delivered,
    Failed,
}

impl MailLogStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::DryRun => "dry_run",
            Self::Delivered => "delivered",
            Self::Failed => "failed",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "queued" => Some(Self::Queued),
            "dry_run" => Some(Self::DryRun),
            "delivered" => Some(Self::Delivered),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WalletStatus {
    Active,
    Frozen,
}

impl WalletStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Frozen => "frozen",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "active" => Some(Self::Active),
            "frozen" => Some(Self::Frozen),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WalletTransactionType {
    Deposit,
    StorageHourlyCharge,
    PiloPurchase,
    AdminGift,
    AdminAdjustment,
    Refund,
}

impl WalletTransactionType {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Deposit => "deposit",
            Self::StorageHourlyCharge => "storage_hourly_charge",
            Self::PiloPurchase => "pilo_purchase",
            Self::AdminGift => "admin_gift",
            Self::AdminAdjustment => "admin_adjustment",
            Self::Refund => "refund",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "deposit" => Some(Self::Deposit),
            "storage_hourly_charge" => Some(Self::StorageHourlyCharge),
            "pilo_purchase" => Some(Self::PiloPurchase),
            "admin_gift" => Some(Self::AdminGift),
            "admin_adjustment" => Some(Self::AdminAdjustment),
            "refund" => Some(Self::Refund),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PiloTransactionType {
    ConvertFromWallet,
    AllocateToAccount,
    ReceiveFromCentral,
    MailSendCharge,
    Refund,
    AdminGift,
}

impl PiloTransactionType {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::ConvertFromWallet => "convert_from_wallet",
            Self::AllocateToAccount => "allocate_to_account",
            Self::ReceiveFromCentral => "receive_from_central",
            Self::MailSendCharge => "mail_send_charge",
            Self::Refund => "refund",
            Self::AdminGift => "admin_gift",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "convert_from_wallet" => Some(Self::ConvertFromWallet),
            "allocate_to_account" => Some(Self::AllocateToAccount),
            "receive_from_central" => Some(Self::ReceiveFromCentral),
            "mail_send_charge" => Some(Self::MailSendCharge),
            "refund" => Some(Self::Refund),
            "admin_gift" => Some(Self::AdminGift),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PiloTransactionStatus {
    Held,
    Committed,
    Refunded,
}

impl PiloTransactionStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Held => "held",
            Self::Committed => "committed",
            Self::Refunded => "refunded",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "held" => Some(Self::Held),
            "committed" => Some(Self::Committed),
            "refunded" => Some(Self::Refunded),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_service_round_trip_and_json() {
        for svc in [
            PlatformService::Ags,
            PlatformService::Domain,
            PlatformService::Mail,
            PlatformService::Asset,
        ] {
            assert_eq!(PlatformService::parse(svc.as_str()), Some(svc));
        }
        assert_eq!(PlatformService::parse("unknown"), None);
        assert_eq!(serde_json::to_string(&PlatformService::Ags).unwrap(), "\"ags\"");
        assert_eq!(serde_json::to_string(&PlatformService::Domain).unwrap(), "\"domain\"");
        assert_eq!(serde_json::to_string(&PlatformService::Mail).unwrap(), "\"mail\"");
        assert_eq!(serde_json::to_string(&PlatformService::Asset).unwrap(), "\"asset\"");
    }

    #[test]
    fn user_status_round_trip_and_json() {
        for status in [UserStatus::Active, UserStatus::Inactive] {
            assert_eq!(UserStatus::parse(status.as_str()), Some(status));
        }
        assert_eq!(UserStatus::parse("suspended"), None);
        assert_eq!(serde_json::to_string(&UserStatus::Active).unwrap(), "\"active\"");
        assert_eq!(serde_json::to_string(&UserStatus::Inactive).unwrap(), "\"inactive\"");
    }

    #[test]
    fn code_enums_round_trip_and_json() {
        for lang in [Language::En, Language::Fa] {
            assert_eq!(Language::parse(lang.as_str()), Some(lang));
        }
        assert_eq!(Language::parse("de"), None);
        assert_eq!(serde_json::to_string(&Language::En).unwrap(), "\"en\"");
        assert_eq!(serde_json::to_string(&Language::Fa).unwrap(), "\"fa\"");

        for ct in [CodeType::Email, CodeType::Sms] {
            assert_eq!(CodeType::parse(ct.as_str()), Some(ct));
        }
        assert_eq!(CodeType::parse("push"), None);
        assert_eq!(serde_json::to_string(&CodeType::Email).unwrap(), "\"email\"");
        assert_eq!(serde_json::to_string(&CodeType::Sms).unwrap(), "\"sms\"");

        for cs in [CodeStatus::Valid, CodeStatus::Invalid] {
            assert_eq!(CodeStatus::parse(cs.as_str()), Some(cs));
        }
        assert_eq!(CodeStatus::parse("expired"), None);
        assert_eq!(serde_json::to_string(&CodeStatus::Valid).unwrap(), "\"valid\"");
        assert_eq!(serde_json::to_string(&CodeStatus::Invalid).unwrap(), "\"invalid\"");
    }

    #[test]
    fn setting_category_round_trip_and_json() {
        for cat in [
            SettingCategory::General,
            SettingCategory::Dns,
            SettingCategory::Seo,
            SettingCategory::Ssl,
            SettingCategory::Security,
            SettingCategory::Mail,
            SettingCategory::Notifications,
            SettingCategory::Billing,
        ] {
            assert_eq!(SettingCategory::parse(cat.as_str()), Some(cat));
        }
        assert_eq!(SettingCategory::parse("unknown_category"), None);
        assert_eq!(serde_json::to_string(&SettingCategory::Dns).unwrap(), "\"dns\"");
        assert_eq!(serde_json::to_string(&SettingCategory::Seo).unwrap(), "\"seo\"");
        assert_eq!(serde_json::to_string(&SettingCategory::Ssl).unwrap(), "\"ssl\"");

        for st in [SslStatus::Valid, SslStatus::Invalid] {
            assert_eq!(SslStatus::parse(st.as_str()), Some(st));
        }
        for st in [ManagedDomainStatus::Active, ManagedDomainStatus::Inactive] {
            assert_eq!(ManagedDomainStatus::parse(st.as_str()), Some(st));
        }
        for ds in [
            DomainDnsStatus::Pending,
            DomainDnsStatus::Partial,
            DomainDnsStatus::Verified,
        ] {
            assert_eq!(DomainDnsStatus::parse(ds.as_str()), Some(ds));
        }
        for mode in [SslMode::External, SslMode::Internal] {
            assert_eq!(SslMode::parse(mode.as_str()), Some(mode));
        }
        for rt in [
            DnsRecordType::A,
            DnsRecordType::Aaaa,
            DnsRecordType::Cname,
            DnsRecordType::Txt,
            DnsRecordType::Mx,
            DnsRecordType::Ns,
            DnsRecordType::Srv,
            DnsRecordType::Ptr,
            DnsRecordType::Caa,
            DnsRecordType::Soa,
            DnsRecordType::Aname,
        ] {
            assert_eq!(DnsRecordType::parse(rt.as_str()), Some(rt));
        }
        assert_eq!(DnsRecordType::parse("spf"), None);
        assert_eq!(DnsRecordType::parse("dkim"), None);
        assert_eq!(serde_json::to_string(&DnsRecordType::Txt).unwrap(), "\"txt\"");

        for vs in [
            DnsRecordVerificationStatus::Pending,
            DnsRecordVerificationStatus::Verified,
            DnsRecordVerificationStatus::Failed,
        ] {
            assert_eq!(DnsRecordVerificationStatus::parse(vs.as_str()), Some(vs));
        }
        for cp in [
            CodePurpose::Login,
            CodePurpose::VerifyEmail,
            CodePurpose::VerifyPhone,
            CodePurpose::ResetPassword,
        ] {
            assert_eq!(CodePurpose::parse(cp.as_str()), Some(cp));
        }
    }
}
