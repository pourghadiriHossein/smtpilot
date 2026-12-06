use chrono::Utc;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, InboundEvent, InboundEventType, IpPool, IpStatus, SendingIp, StreamType,
    Suppression, SuppressionReason,
};

pub struct DemoDataset {
    pub ip_pools: Vec<IpPool>,
    pub sending_ips: Vec<SendingIp>,
    pub suppressions: Vec<Suppression>,
    pub inbound_events: Vec<InboundEvent>,
}

pub fn build_demo_dataset() -> Result<DemoDataset, AppError> {
    let now = Utc::now();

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
    for (idx, (addr, ehlo, status, hits, score, pid)) in seed_ips.into_iter().enumerate() {
        sending_ips.push(SendingIp {
            id: Uuid::new_v4(),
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

    let suppressions = vec![Suppression {
        id: Uuid::new_v4(),
        email: "bounced-user@invalid-domain.test".to_string(),
        reason: SuppressionReason::HardBounce,
        detail: Some("550 5.1.1 The email account does not exist.".to_string()),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }];

    let inbound_events = vec![InboundEvent {
        id: Uuid::new_v4(),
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
        ip_pools,
        sending_ips,
        suppressions,
        inbound_events,
    })
}
