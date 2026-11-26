use chrono::Utc;
use uuid::Uuid;

use smtpilot_domain::{
    ApiKey, AppError, DeliveryStatus, DkimSigner, DomainStatus, EmailMessage, InboundEvent,
    InboundEventType, IpPool, IpStatus, SendingDomain, SendingIp, StreamType, Suppression,
    SuppressionReason, Tenant, TenantStatus,
};

use crate::RsaDkimSigner;

pub struct DemoDataset {
    pub tenants: Vec<Tenant>,
    pub ip_pools: Vec<IpPool>,
    pub sending_ips: Vec<SendingIp>,
    pub sending_domains: Vec<SendingDomain>,
    pub api_keys: Vec<ApiKey>,
    pub email_messages: Vec<EmailMessage>,
    pub suppressions: Vec<Suppression>,
    pub inbound_events: Vec<InboundEvent>,
}

pub fn build_demo_dataset() -> Result<DemoDataset, AppError> {
    let now = Utc::now();

    let tenant_id = Uuid::new_v4();
    let tenants = vec![Tenant {
        id: tenant_id,
        name: "ICOT Core Production".to_string(),
        slug: "icot-core".to_string(),
        status: TenantStatus::Active,
        daily_quota: 25_000,
        monthly_quota: 500_000,
        sent_today: 142,
        sent_this_month: 4_820,
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }];

    let pool_tx_id = Uuid::new_v4();
    let pool_mkt_id = Uuid::new_v4();
    let ip_pools = vec![
        IpPool {
            id: pool_tx_id,
            name: "Transactional Dedicated Pool".to_string(),
            stream_type: StreamType::Transactional,
            description: Some(
                "Isolated clean IPs strictly for OTP, invoices and auth emails.".to_string(),
            ),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        },
        IpPool {
            id: pool_mkt_id,
            name: "Marketing Warm-up Pool".to_string(),
            stream_type: StreamType::Marketing,
            description: Some(
                "Gradual warm-up pool for newsletters and campaign traffic.".to_string(),
            ),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        },
    ];

    // Seed IPs from the user's real range 46.209.12.18..46.209.12.26
    let seed_ips = [
        (
            "46.209.12.18",
            "mx1.smtpilot.local",
            IpStatus::Active,
            vec![],
            85,
            pool_tx_id,
        ),
        (
            "46.209.12.19",
            "mx2.smtpilot.local",
            IpStatus::WarmingUp,
            vec![],
            85,
            pool_tx_id,
        ),
        (
            "46.209.12.26",
            "mx9.smtpilot.local",
            IpStatus::Blacklisted,
            vec![
                "b.barracudacentral.org (127.0.0.2)".to_string(),
                "dnsbl.justspam.org (127.0.0.2)".to_string(),
            ],
            35,
            pool_mkt_id,
        ),
    ];

    let mut sending_ips = Vec::with_capacity(seed_ips.len());
    let mut first_ip_id = None;
    for (idx, (addr, ehlo, status, hits, score, pid)) in seed_ips.into_iter().enumerate() {
        let ip_id = Uuid::new_v4();
        if idx == 0 {
            first_ip_id = Some(ip_id);
        }
        sending_ips.push(SendingIp {
            id: ip_id,
            ip_pool_id: pid,
            ip_address: addr.to_string(),
            ehlo_hostname: ehlo.to_string(),
            ptr_record: None,
            fcrdns_valid: false,
            warmup_stage: if status == IpStatus::Active { 5 } else { 1 },
            daily_limit: if status == IpStatus::Active { 5000 } else { 200 },
            sent_today: if idx == 0 { 142 } else { 0 },
            status,
            blacklist_hits: hits,
            reputation_score: score,
            last_checked_at: Some(now),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        });
    }

    let dkim_keys = RsaDkimSigner.generate_key_pair()?;
    let domain_id = Uuid::new_v4();
    let sending_domains = vec![SendingDomain {
        id: domain_id,
        tenant_id,
        ip_pool_id: Some(pool_tx_id),
        domain: "mail.icot.ir".to_string(),
        dkim_selector: "smtpilot".to_string(),
        dkim_public_key: dkim_keys.public_key_dns_txt,
        dkim_private_key: dkim_keys.private_key_pem,
        spf_verified: true,
        dkim_verified: true,
        dmarc_verified: true,
        status: DomainStatus::Verified,
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }];

    let api_keys = vec![ApiKey {
        id: Uuid::new_v4(),
        tenant_id,
        name: "Primary Production Key".to_string(),
        key_prefix: "sk_live_icot001".to_string(),
        key_hash: "seeded_hash_placeholder".to_string(),
        scopes: vec!["emails:send".to_string(), "domains:read".to_string()],
        last_used_at: Some(now),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }];

    let email_messages = vec![EmailMessage {
        id: Uuid::new_v4(),
        tenant_id,
        sending_domain_id: domain_id,
        sending_ip_id: first_ip_id,
        from_email: "no-reply@mail.icot.ir".to_string(),
        to_email: "developer@gmail.com".to_string(),
        subject: "Your ICOT Verification Code: 482910".to_string(),
        stream_type: StreamType::Transactional,
        status: DeliveryStatus::Delivered,
        message_id_header: "<seed-001@mail.icot.ir>".to_string(),
        dkim_signed: true,
        has_text_fallback: true,
        has_unsubscribe_header: true,
        smtp_response: Some("250 2.0.0 OK 1764060000 gsi".to_string()),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }];

    let suppressions = vec![Suppression {
        id: Uuid::new_v4(),
        tenant_id,
        email: "bounced-user@invalid-domain.test".to_string(),
        reason: SuppressionReason::HardBounce,
        detail: Some("550 5.1.1 The email account does not exist.".to_string()),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }];

    let inbound_events = vec![InboundEvent {
        id: Uuid::new_v4(),
        tenant_id: Some(tenant_id),
        event_type: InboundEventType::HardBounce,
        sender_email: "mailer-daemon@mx.google.com".to_string(),
        recipient_email: "bounced-user@invalid-domain.test".to_string(),
        diagnostic_code: Some("550 5.1.1 The email account does not exist.".to_string()),
        raw_summary: Some("Delivery Status Notification (Failure)".to_string()),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }];

    Ok(DemoDataset {
        tenants,
        ip_pools,
        sending_ips,
        sending_domains,
        api_keys,
        email_messages,
        suppressions,
        inbound_events,
    })
}
