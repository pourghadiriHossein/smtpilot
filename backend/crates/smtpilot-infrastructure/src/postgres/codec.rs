use smtpilot_domain::{
    AppError, DeliveryStatus, DnsRecordType, DnsRecordVerificationStatus, DomainDnsStatus,
    DomainStatus, InboundEventType, IpStatus, MailAccountStatus, MailLogStatus,
    ManagedDomainStatus, SettingCategory, StreamType, SuppressionReason, TenantStatus, TrashFilter,
    UserStatus,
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

pub(crate) fn tenant_status_to_db(v: &TenantStatus) -> &'static str {
    match v {
        TenantStatus::Active => "active",
        TenantStatus::Suspended => "suspended",
    }
}

pub(crate) fn tenant_status_from_db(s: &str) -> Result<TenantStatus, AppError> {
    match s {
        "active" => Ok(TenantStatus::Active),
        "suspended" => Ok(TenantStatus::Suspended),
        _ => Err(AppError::Internal(format!("Unknown tenant status '{}'.", s))),
    }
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

pub(crate) fn domain_status_to_db(v: &DomainStatus) -> &'static str {
    match v {
        DomainStatus::Pending => "pending",
        DomainStatus::Verified => "verified",
        DomainStatus::Failed => "failed",
    }
}

pub(crate) fn domain_status_from_db(s: &str) -> Result<DomainStatus, AppError> {
    match s {
        "pending" => Ok(DomainStatus::Pending),
        "verified" => Ok(DomainStatus::Verified),
        "failed" => Ok(DomainStatus::Failed),
        _ => Err(AppError::Internal(format!("Unknown domain status '{}'.", s))),
    }
}

pub(crate) fn delivery_status_to_db(v: &DeliveryStatus) -> &'static str {
    match v {
        DeliveryStatus::Queued => "queued",
        DeliveryStatus::Delivered => "delivered",
        DeliveryStatus::DryRun => "dry_run",
        DeliveryStatus::Bounced => "bounced",
        DeliveryStatus::Suppressed => "suppressed",
        DeliveryStatus::Failed => "failed",
    }
}

pub(crate) fn delivery_status_from_db(s: &str) -> Result<DeliveryStatus, AppError> {
    match s {
        "queued" => Ok(DeliveryStatus::Queued),
        "delivered" => Ok(DeliveryStatus::Delivered),
        "dry_run" => Ok(DeliveryStatus::DryRun),
        "bounced" => Ok(DeliveryStatus::Bounced),
        "suppressed" => Ok(DeliveryStatus::Suppressed),
        "failed" => Ok(DeliveryStatus::Failed),
        _ => Err(AppError::Internal(format!("Unknown delivery status '{}'.", s))),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_round_trips_match_db_snake_case() {
        for v in [TenantStatus::Active, TenantStatus::Suspended] {
            assert_eq!(tenant_status_from_db(tenant_status_to_db(&v)).unwrap(), v);
        }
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
        for v in [DomainStatus::Pending, DomainStatus::Verified, DomainStatus::Failed] {
            assert_eq!(domain_status_from_db(domain_status_to_db(&v)).unwrap(), v);
        }
        for v in [
            DeliveryStatus::Queued,
            DeliveryStatus::Delivered,
            DeliveryStatus::DryRun,
            DeliveryStatus::Bounced,
            DeliveryStatus::Suppressed,
            DeliveryStatus::Failed,
        ] {
            assert_eq!(delivery_status_from_db(delivery_status_to_db(&v)).unwrap(), v);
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
