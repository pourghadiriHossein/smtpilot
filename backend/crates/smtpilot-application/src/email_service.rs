use chrono::Utc;
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

use smtpilot_domain::{
    apply_required, validate_not_null_when_specified, AppError, BounceParser, DomainDnsStatus,
    InboundEvent, InboundEventRepository, InboundEventType, IpStatus, MailLogRepository,
    MailLogStatus, ManagedDomainRepository, SendingIpRepository, Suppression, SuppressionReason,
    SuppressionRepository, TrashFilter, UserRepository, WebhookDeliveryPayload,
    WebhookDispatcher, WebhookEndpoint, WebhookEndpointRepository,
};

use crate::dtos::{
    CreateSuppressionDto, CreateWebhookDto, DashboardStats, IngestInboundDto, UpdateWebhookDto,
};

pub struct SuppressionService {
    suppressions: Arc<dyn SuppressionRepository>,
}

impl SuppressionService {
    pub fn new(suppressions: Arc<dyn SuppressionRepository>) -> Self {
        Self { suppressions }
    }

    pub async fn list(&self, trash: TrashFilter) -> Result<Vec<Suppression>, AppError> {
        self.suppressions.list(trash).await
    }

    pub async fn create(&self, dto: CreateSuppressionDto) -> Result<Suppression, AppError> {
        if !dto.email.contains('@') {
            return Err(AppError::validation_single("email", "Valid email is required."));
        }

        let normalized_email = dto.email.trim().to_lowercase();
        if self.suppressions.is_suppressed(&normalized_email).await? {
            return Err(AppError::validation_single(
                "email",
                "Email is already suppressed.",
            ));
        }

        let now = Utc::now();
        let entity = Suppression {
            id: Uuid::new_v4(),
            email: normalized_email,
            reason: dto.reason,
            detail: dto.detail,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.suppressions.save(entity).await
    }

    /// Soft-deletes the record (no dependency check).
    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let mut item = self
            .suppressions
            .find_by_id(id)
            .await?
            .filter(|s| s.deleted_at.is_none())
            .ok_or_else(|| AppError::NotFound("Suppression".to_string()))?;

        let now = Utc::now();
        item.deleted_at = Some(now);
        item.updated_at = now;
        self.suppressions.save(item).await?;
        Ok(())
    }
}

pub struct WebhookService {
    webhooks: Arc<dyn WebhookEndpointRepository>,
}

impl WebhookService {
    pub fn new(webhooks: Arc<dyn WebhookEndpointRepository>) -> Self {
        Self { webhooks }
    }

    pub async fn list(&self, trash: TrashFilter) -> Result<Vec<WebhookEndpoint>, AppError> {
        self.webhooks.list(trash).await
    }

    pub async fn create(&self, dto: CreateWebhookDto) -> Result<WebhookEndpoint, AppError> {
        if !dto.url.starts_with("http://") && !dto.url.starts_with("https://") {
            return Err(AppError::validation_single(
                "url",
                "Webhook URL must start with http:// or https://.",
            ));
        }

        let now = Utc::now();
        let endpoint = WebhookEndpoint {
            id: Uuid::new_v4(),
            url: dto.url.trim().to_string(),
            events: dto.events.unwrap_or_else(|| {
                vec![
                    "delivered".to_string(),
                    "bounced".to_string(),
                    "complained".to_string(),
                ]
            }),
            secret: format!("whsec_{}", Uuid::new_v4().simple()),
            is_active: true,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.webhooks.save(endpoint).await
    }

    pub async fn update(&self, id: Uuid, dto: UpdateWebhookDto) -> Result<WebhookEndpoint, AppError> {
        let mut errors = BTreeMap::new();
        validate_not_null_when_specified(&dto.url, "url", &mut errors);
        validate_not_null_when_specified(&dto.events, "events", &mut errors);
        validate_not_null_when_specified(&dto.is_active, "isActive", &mut errors);
        if let Some(u) = dto.url.as_ref() {
            if !u.starts_with("http://") && !u.starts_with("https://") {
                errors.insert(
                    "url".to_string(),
                    vec!["Webhook URL must start with http:// or https://.".to_string()],
                );
            }
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        let mut endpoint = self
            .webhooks
            .find_by_id(id)
            .await?
            .filter(|w| w.deleted_at.is_none())
            .ok_or_else(|| AppError::NotFound("WebhookEndpoint".to_string()))?;

        let mut changed = false;
        changed |= apply_required(&mut endpoint.url, &dto.url);
        changed |= apply_required(&mut endpoint.events, &dto.events);
        changed |= apply_required(&mut endpoint.is_active, &dto.is_active);

        if !changed {
            return Ok(endpoint);
        }
        endpoint.updated_at = Utc::now();
        self.webhooks.save(endpoint).await
    }

    /// Soft-deletes the record (no dependency check).
    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let mut endpoint = self
            .webhooks
            .find_by_id(id)
            .await?
            .filter(|w| w.deleted_at.is_none())
            .ok_or_else(|| AppError::NotFound("WebhookEndpoint".to_string()))?;

        let now = Utc::now();
        endpoint.deleted_at = Some(now);
        endpoint.updated_at = now;
        self.webhooks.save(endpoint).await?;
        Ok(())
    }
}

pub struct InboundBounceService {
    inbound: Arc<dyn InboundEventRepository>,
    suppressions: Arc<dyn SuppressionRepository>,
    parser: Arc<dyn BounceParser>,
    webhooks: Arc<dyn WebhookEndpointRepository>,
    webhook_dispatcher: Arc<dyn WebhookDispatcher>,
}

impl InboundBounceService {
    pub fn new(
        inbound: Arc<dyn InboundEventRepository>,
        suppressions: Arc<dyn SuppressionRepository>,
        parser: Arc<dyn BounceParser>,
        webhooks: Arc<dyn WebhookEndpointRepository>,
        webhook_dispatcher: Arc<dyn WebhookDispatcher>,
    ) -> Self {
        Self {
            inbound,
            suppressions,
            parser,
            webhooks,
            webhook_dispatcher,
        }
    }

    pub async fn list(&self, trash: TrashFilter) -> Result<Vec<InboundEvent>, AppError> {
        self.inbound.list(trash).await
    }

    /// Parses raw RFC822 DSN/ARF bounce or structured payload, logs the inbound event,
    /// and automatically adds HardBounce / SpamComplaint recipients to the suppression list.
    pub async fn ingest(&self, dto: IngestInboundDto) -> Result<InboundEvent, AppError> {
        let (event_type, sender_email, recipient_email, diagnostic_code, summary) =
            if let Some(raw) = dto.raw_email.as_deref() {
                let parsed = self.parser.parse_raw_email(raw.as_bytes())?;
                (
                    parsed.event_type,
                    parsed.sender_email,
                    parsed.recipient_email,
                    parsed.diagnostic_code,
                    Some(parsed.summary),
                )
            } else {
                let et = dto.event_type.unwrap_or(InboundEventType::HardBounce);
                let sender = dto
                    .sender_email
                    .unwrap_or_else(|| "mailer-daemon@mx.remote.example".to_string());
                let recipient = dto.recipient_email.ok_or_else(|| {
                    AppError::validation_single("recipientEmail", "Recipient email is required.")
                })?;
                (
                    et,
                    sender,
                    recipient,
                    dto.diagnostic_code,
                    Some("Structured inbound report".to_string()),
                )
            };

        let now = Utc::now();
        let event = InboundEvent {
            id: Uuid::new_v4(),
            event_type: event_type.clone(),
            sender_email,
            recipient_email: recipient_email.to_lowercase(),
            diagnostic_code: diagnostic_code.clone(),
            raw_summary: summary,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        let saved = self.inbound.save(event).await?;

        let reason = match event_type {
            InboundEventType::HardBounce => Some(SuppressionReason::HardBounce),
            InboundEventType::SpamComplaint => Some(SuppressionReason::SpamComplaint),
            _ => None,
        };
        if let Some(r) = reason {
            if !self.suppressions.is_suppressed(&recipient_email).await? {
                let _ = self
                    .suppressions
                    .save(Suppression {
                        id: Uuid::new_v4(),
                        email: recipient_email.to_lowercase(),
                        reason: r,
                        detail: diagnostic_code.clone(),
                        created_at: now,
                        updated_at: now,
                        deleted_at: None,
                    })
                    .await;
            }
        }

        let event_name = match event_type {
            InboundEventType::HardBounce => "hardBounce",
            InboundEventType::SoftBounce => "softBounce",
            InboundEventType::SpamComplaint => "spamComplaint",
            InboundEventType::InboundReply => "inboundReply",
        };
        let payload = WebhookDeliveryPayload {
            event: event_name.to_string(),
            event_id: saved.id,
            recipient_email: saved.recipient_email.clone(),
            sender_email: saved.sender_email.clone(),
            diagnostic_code,
            occurred_at: saved.created_at,
        };
        if let Ok(endpoints) = self.webhooks.list(TrashFilter::ActiveOnly).await {
            for wh in endpoints {
                if !wh.is_active {
                    continue;
                }
                let subscribed = wh.events.is_empty()
                    || wh.events.iter().any(|ev| {
                        let ev_norm = ev.trim();
                        ev_norm == "*"
                            || ev_norm.eq_ignore_ascii_case(event_name)
                            || (matches!(
                                event_type,
                                InboundEventType::HardBounce | InboundEventType::SoftBounce
                            ) && ev_norm.eq_ignore_ascii_case("bounce"))
                            || (event_type == InboundEventType::SpamComplaint
                                && ev_norm.eq_ignore_ascii_case("complaint"))
                    });
                if !subscribed {
                    continue;
                }
                if let Err(err) = self.webhook_dispatcher.dispatch(&wh, &payload).await {
                    tracing::warn!(url = %wh.url, error = %err, "webhook delivery failed");
                }
            }
        }

        Ok(saved)
    }
}

pub struct DashboardService {
    users: Arc<dyn UserRepository>,
    ips: Arc<dyn SendingIpRepository>,
    domains: Arc<dyn ManagedDomainRepository>,
    mail_logs: Arc<dyn MailLogRepository>,
    suppressions: Arc<dyn SuppressionRepository>,
    inbound: Arc<dyn InboundEventRepository>,
}

impl DashboardService {
    pub fn new(
        users: Arc<dyn UserRepository>,
        ips: Arc<dyn SendingIpRepository>,
        domains: Arc<dyn ManagedDomainRepository>,
        mail_logs: Arc<dyn MailLogRepository>,
        suppressions: Arc<dyn SuppressionRepository>,
        inbound: Arc<dyn InboundEventRepository>,
    ) -> Self {
        Self {
            users,
            ips,
            domains,
            mail_logs,
            suppressions,
            inbound,
        }
    }

    pub async fn stats(&self) -> Result<DashboardStats, AppError> {
        let users = self.users.list_users(TrashFilter::ActiveOnly).await?;
        let ips = self.ips.list(None, TrashFilter::ActiveOnly).await?;
        let domains = self
            .domains
            .list_domains(None, TrashFilter::ActiveOnly)
            .await?;
        let logs = self
            .mail_logs
            .list(None, None, TrashFilter::ActiveOnly)
            .await?;
        let suppressions = self.suppressions.list(TrashFilter::ActiveOnly).await?;
        let inbound = self.inbound.list(TrashFilter::ActiveOnly).await?;

        let active_ips = ips
            .iter()
            .filter(|i| matches!(i.status, IpStatus::Active | IpStatus::WarmingUp))
            .count();
        let paused_or_blacklisted_ips = ips
            .iter()
            .filter(|i| matches!(i.status, IpStatus::Paused | IpStatus::Blacklisted))
            .count();
        let average_ip_reputation = if ips.is_empty() {
            100
        } else {
            let sum: u32 = ips.iter().map(|i| i.reputation_score as u32).sum();
            (sum / ips.len() as u32) as u8
        };

        let verified_domains = domains
            .iter()
            .filter(|d| d.dns_status == DomainDnsStatus::Verified)
            .count();
        let delivered_messages = logs
            .iter()
            .filter(|m| matches!(m.status, MailLogStatus::Delivered | MailLogStatus::DryRun))
            .count();

        Ok(DashboardStats {
            total_users: users.len(),
            active_ips,
            paused_or_blacklisted_ips,
            verified_domains,
            total_sent_messages: logs.len(),
            delivered_messages,
            suppressed_recipients: suppressions.len(),
            inbound_bounces_count: inbound.len(),
            average_ip_reputation,
        })
    }
}
