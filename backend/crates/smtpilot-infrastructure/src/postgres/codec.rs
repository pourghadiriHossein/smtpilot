use smtpilot_domain::{
    AppError, DnsRecordType, DnsRecordVerificationStatus, DomainDnsStatus, InboundEventType,
    IpStatus, JobStatus, Language, MailAccountStatus, MailLogStatus, ManagedDomainStatus,
    MediaOwnerScope, PiloTransactionStatus, PiloTransactionType, ServerSslStatus, ServerStatus,
    SettingCategory, StreamType, SuppressionReason, TrashFilter, UserProfileType, UserStatus,
    WalletStatus, WalletTransactionType,
};

pub(crate) fn trash_sql(filter: TrashFilter) -> &'static str {
    match filter {
        TrashFilter::ActiveOnly => "deleted_at IS NULL",
        TrashFilter::TrashOnly => "deleted_at IS NOT NULL",
        TrashFilter::All => "TRUE",
    }
}

pub(crate) fn to_i32(val: u32, field: &str) -> Result<i32, AppError> {
    i32::try_from(val).map_err(|_| AppError::validation_single(field, "Value is too large."))
}

pub(crate) fn from_i32_u32(val: i32, col: &str) -> Result<u32, AppError> {
    u32::try_from(val).map_err(|_| AppError::Internal(format!("Invalid negative integer in column '{}'.", col)))
}

pub(crate) fn from_i32_u8(val: i32, col: &str) -> Result<u8, AppError> {
    u8::try_from(val).map_err(|_| AppError::Internal(format!("Out-of-range integer in column '{}'.", col)))
}

pub(crate) fn user_status_to_db(v: UserStatus) -> &'static str {
    match v {
        UserStatus::Active => "active",
        UserStatus::Inactive => "inactive",
    }
}

pub(crate) fn user_status_from_db(s: &str) -> Result<UserStatus, AppError> {
    match s {
        "active" => Ok(UserStatus::Active),
        "inactive" => Ok(UserStatus::Inactive),
        _ => Err(AppError::Internal(format!("Unknown user status '{}'.", s))),
    }
}

pub(crate) fn setting_category_to_db(v: SettingCategory) -> &'static str {
    v.as_str()
}

pub(crate) fn setting_category_from_db(s: &str) -> Result<SettingCategory, AppError> {
    SettingCategory::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown setting category '{}'.", s)))
}

pub(crate) fn domain_dns_status_to_db(v: DomainDnsStatus) -> &'static str {
    v.as_str()
}

pub(crate) fn domain_dns_status_from_db(s: &str) -> Result<DomainDnsStatus, AppError> {
    DomainDnsStatus::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown domain DNS status '{}'.", s)))
}

pub(crate) fn managed_domain_status_to_db(v: ManagedDomainStatus) -> &'static str {
    v.as_str()
}

pub(crate) fn managed_domain_status_from_db(s: &str) -> Result<ManagedDomainStatus, AppError> {
    ManagedDomainStatus::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown managed domain status '{}'.", s)))
}

pub(crate) fn dns_record_type_to_db(v: DnsRecordType) -> &'static str {
    v.as_str()
}

pub(crate) fn dns_record_type_from_db(s: &str) -> Result<DnsRecordType, AppError> {
    DnsRecordType::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown DNS record type '{}'.", s)))
}

pub(crate) fn dns_verification_status_to_db(v: DnsRecordVerificationStatus) -> &'static str {
    v.as_str()
}

pub(crate) fn dns_verification_status_from_db(
    s: &str,
) -> Result<DnsRecordVerificationStatus, AppError> {
    DnsRecordVerificationStatus::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown DNS verification status '{}'.", s)))
}

pub(crate) fn stream_type_to_db(v: &StreamType) -> &'static str {
    match v {
        StreamType::Transactional => "transactional",
        StreamType::Marketing => "marketing",
    }
}

pub(crate) fn stream_type_from_db(s: &str) -> Result<StreamType, AppError> {
    match s {
        "transactional" => Ok(StreamType::Transactional),
        "marketing" => Ok(StreamType::Marketing),
        _ => Err(AppError::Internal(format!("Unknown stream type '{}'.", s))),
    }
}

pub(crate) fn ip_status_to_db(v: &IpStatus) -> &'static str {
    match v {
        IpStatus::Active => "active",
        IpStatus::WarmingUp => "warming_up",
        IpStatus::Paused => "paused",
        IpStatus::Blacklisted => "blacklisted",
    }
}

pub(crate) fn ip_status_from_db(s: &str) -> Result<IpStatus, AppError> {
    match s {
        "active" => Ok(IpStatus::Active),
        "warming_up" => Ok(IpStatus::WarmingUp),
        "paused" => Ok(IpStatus::Paused),
        "blacklisted" => Ok(IpStatus::Blacklisted),
        _ => Err(AppError::Internal(format!("Unknown IP status '{}'.", s))),
    }
}

pub(crate) fn suppression_reason_to_db(v: &SuppressionReason) -> &'static str {
    match v {
        SuppressionReason::HardBounce => "hard_bounce",
        SuppressionReason::SpamComplaint => "spam_complaint",
        SuppressionReason::Unsubscribe => "unsubscribe",
        SuppressionReason::Manual => "manual",
    }
}

pub(crate) fn suppression_reason_from_db(s: &str) -> Result<SuppressionReason, AppError> {
    match s {
        "hard_bounce" => Ok(SuppressionReason::HardBounce),
        "spam_complaint" => Ok(SuppressionReason::SpamComplaint),
        "unsubscribe" => Ok(SuppressionReason::Unsubscribe),
        "manual" => Ok(SuppressionReason::Manual),
        _ => Err(AppError::Internal(format!("Unknown suppression reason '{}'.", s))),
    }
}

pub(crate) fn inbound_event_type_to_db(v: &InboundEventType) -> &'static str {
    match v {
        InboundEventType::HardBounce => "hard_bounce",
        InboundEventType::SoftBounce => "soft_bounce",
        InboundEventType::SpamComplaint => "spam_complaint",
        InboundEventType::InboundReply => "inbound_reply",
    }
}

pub(crate) fn inbound_event_type_from_db(s: &str) -> Result<InboundEventType, AppError> {
    match s {
        "hard_bounce" => Ok(InboundEventType::HardBounce),
        "soft_bounce" => Ok(InboundEventType::SoftBounce),
        "spam_complaint" => Ok(InboundEventType::SpamComplaint),
        "inbound_reply" => Ok(InboundEventType::InboundReply),
        _ => Err(AppError::Internal(format!("Unknown inbound event type '{}'.", s))),
    }
}

pub(crate) fn mail_account_status_to_db(s: &MailAccountStatus) -> &'static str {
    s.as_str()
}

pub(crate) fn mail_account_status_from_db(s: &str) -> Result<MailAccountStatus, AppError> {
    MailAccountStatus::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown mail account status '{}'.", s)))
}

pub(crate) fn mail_log_status_to_db(s: &MailLogStatus) -> &'static str {
    s.as_str()
}

pub(crate) fn mail_log_status_from_db(s: &str) -> Result<MailLogStatus, AppError> {
    MailLogStatus::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown mail log status '{}'.", s)))
}

pub fn server_status_to_db(v: &ServerStatus) -> &'static str {
    v.as_str()
}

pub fn server_status_from_db(s: &str) -> Result<ServerStatus, AppError> {
    ServerStatus::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown server status '{}'.", s)))
}

pub fn server_ssl_status_to_db(v: &ServerSslStatus) -> &'static str {
    v.as_str()
}

pub fn server_ssl_status_from_db(s: &str) -> Result<ServerSslStatus, AppError> {
    ServerSslStatus::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown server ssl status '{}'.", s)))
}

pub(crate) fn language_to_db(v: Language) -> &'static str {
    v.as_str()
}

pub(crate) fn language_from_db(s: &str) -> Result<Language, AppError> {
    Language::parse(s).ok_or_else(|| AppError::Internal(format!("Unknown language '{}'.", s)))
}

pub(crate) fn media_owner_scope_to_db(v: MediaOwnerScope) -> &'static str {
    v.as_str()
}

pub(crate) fn media_owner_scope_from_db(s: &str) -> Result<MediaOwnerScope, AppError> {
    MediaOwnerScope::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown media owner scope '{}'.", s)))
}

pub(crate) fn user_profile_type_to_db(v: UserProfileType) -> &'static str {
    v.as_str()
}

pub(crate) fn user_profile_type_from_db(s: &str) -> Result<UserProfileType, AppError> {
    UserProfileType::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown user profile type '{}'.", s)))
}

pub(crate) fn job_status_to_db(v: JobStatus) -> &'static str {
    v.as_str()
}

pub(crate) fn job_status_from_db(s: &str) -> Result<JobStatus, AppError> {
    JobStatus::parse(s).ok_or_else(|| AppError::Internal(format!("Unknown job status '{}'.", s)))
}

pub(crate) fn wallet_status_to_db(v: WalletStatus) -> &'static str {
    v.as_str()
}

pub(crate) fn wallet_status_from_db(s: &str) -> Result<WalletStatus, AppError> {
    WalletStatus::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown wallet status '{}'.", s)))
}

pub(crate) fn wallet_tx_type_to_db(v: WalletTransactionType) -> &'static str {
    v.as_str()
}

pub(crate) fn wallet_tx_type_from_db(s: &str) -> Result<WalletTransactionType, AppError> {
    WalletTransactionType::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown wallet transaction type '{}'.", s)))
}

pub(crate) fn pilo_tx_type_to_db(v: PiloTransactionType) -> &'static str {
    v.as_str()
}

pub(crate) fn pilo_tx_type_from_db(s: &str) -> Result<PiloTransactionType, AppError> {
    PiloTransactionType::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown pilo transaction type '{}'.", s)))
}

pub(crate) fn pilo_tx_status_to_db(v: PiloTransactionStatus) -> &'static str {
    v.as_str()
}

pub(crate) fn pilo_tx_status_from_db(s: &str) -> Result<PiloTransactionStatus, AppError> {
    PiloTransactionStatus::parse(s)
        .ok_or_else(|| AppError::Internal(format!("Unknown pilo transaction status '{}'.", s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_round_trips_match_db_snake_case() {
        for v in [StreamType::Transactional, StreamType::Marketing] {
            assert_eq!(stream_type_from_db(stream_type_to_db(&v)).unwrap(), v);
        }
        for v in [
            IpStatus::Active,
            IpStatus::WarmingUp,
            IpStatus::Paused,
            IpStatus::Blacklisted,
        ] {
            assert_eq!(ip_status_from_db(ip_status_to_db(&v)).unwrap(), v);
        }
        for v in [
            SuppressionReason::HardBounce,
            SuppressionReason::SpamComplaint,
            SuppressionReason::Unsubscribe,
            SuppressionReason::Manual,
        ] {
            assert_eq!(
                suppression_reason_from_db(suppression_reason_to_db(&v)).unwrap(),
                v
            );
        }
        for v in [
            InboundEventType::HardBounce,
            InboundEventType::SoftBounce,
            InboundEventType::SpamComplaint,
            InboundEventType::InboundReply,
        ] {
            assert_eq!(
                inbound_event_type_from_db(inbound_event_type_to_db(&v)).unwrap(),
                v
            );
        }
    }
}
