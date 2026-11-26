use chrono::Utc;
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

use smtpilot_domain::{
    apply_required, validate_not_null_when_specified, AppError, BounceParser, DeliveryStatus,
    DispatchPayload, DkimSigner, DomainStatus, EmailMessage, EmailMessageRepository, InboundEvent,
    InboundEventRepository, InboundEventType, IpStatus, MailTransport,
    MimeComposeInput, MimeComposer, SendingDomainRepository, SendingIpRepository, StreamType,
    Suppression, SuppressionReason, SuppressionRepository, TenantRepository, TenantStatus,
    TrashFilter, WebhookEndpoint, WebhookEndpointRepository,
};

use crate::dtos::{
    CreateSuppressionDto, CreateWebhookDto, DashboardStats, IngestInboundDto, MimePreviewResponse,
    SendEmailDto, UpdateWebhookDto,
};

pub struct EmailDispatchService {
    tenants: Arc<dyn TenantRepository>,
    domains: Arc<dyn SendingDomainRepository>,
    ips: Arc<dyn SendingIpRepository>,
    suppressions: Arc<dyn SuppressionRepository>,
    messages: Arc<dyn EmailMessageRepository>,
    composer: Arc<dyn MimeComposer>,
    dkim: Arc<dyn DkimSigner>,
    transport: Arc<dyn MailTransport>,
}

impl EmailDispatchService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        tenants: Arc<dyn TenantRepository>,
        domains: Arc<dyn SendingDomainRepository>,
        ips: Arc<dyn SendingIpRepository>,
        suppressions: Arc<dyn SuppressionRepository>,
        messages: Arc<dyn EmailMessageRepository>,
        composer: Arc<dyn MimeComposer>,
        dkim: Arc<dyn DkimSigner>,
        transport: Arc<dyn MailTransport>,
    ) -> Self {
        Self {
            tenants,
            domains,
            ips,
            suppressions,
            messages,
            composer,
            dkim,
            transport,
        }
    }

    pub async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<EmailMessage>, AppError> {
        self.messages.list(tenant_id, trash).await
    }

    pub async fn get(&self, id: Uuid) -> Result<EmailMessage, AppError> {
        self.messages
            .find_by_id(id)
            .await?
            .filter(|m| m.deleted_at.is_none())
            .ok_or_else(|| AppError::NotFound("EmailMessage".to_string()))
    }

    pub async fn preview_mime(&self, dto: &SendEmailDto) -> Result<MimePreviewResponse, AppError> {
        let sender_domain = Self::extract_domain(&dto.from_email)?;
        let domain = self
            .domains
            .find_by_domain(dto.tenant_id, &sender_domain)
            .await?
            .filter(|d| d.deleted_at.is_none())
            .ok_or_else(|| {
                AppError::validation_single(
                    "fromEmail",
                    format!("Sending domain '{}' is not registered for this tenant.", sender_domain),
                )
            })?;

        let msg_id = format!("<{}@{}>", Uuid::new_v4(), domain.domain);
        let composed = self.composer.compose(&MimeComposeInput {
            from_name: dto.from_name.clone(),
            from_email: dto.from_email.clone(),
            to_email: dto.to_email.clone(),
            subject: dto.subject.clone(),
            html_body: dto.html_body.clone(),
            text_body: dto.text_body.clone(),
            unsubscribe_url: dto.unsubscribe_url.clone(),
            message_id: msg_id,
        })?;

        let signed = self.dkim.sign_message(
            &composed.raw_rfc822,
            &domain.domain,
            &domain.dkim_selector,
            &domain.dkim_private_key,
        )?;

        Ok(MimePreviewResponse {
            raw_rfc822: signed,
            has_text_fallback: composed.has_text_fallback,
            has_unsubscribe_header: composed.has_unsubscribe_header,
            dkim_signed: true,
        })
    }

    pub async fn send(&self, dto: SendEmailDto) -> Result<EmailMessage, AppError> {
        let mut errors = BTreeMap::new();
        if !dto.from_email.contains('@') {
            errors.insert("fromEmail".to_string(), vec!["Valid fromEmail is required.".to_string()]);
        }
        if !dto.to_email.contains('@') {
            errors.insert("toEmail".to_string(), vec!["Valid toEmail is required.".to_string()]);
        }
        if dto.subject.trim().is_empty() {
            errors.insert("subject".to_string(), vec!["Subject is required.".to_string()]);
        }
        if dto.html_body.as_deref().unwrap_or("").trim().is_empty()
            && dto.text_body.as_deref().unwrap_or("").trim().is_empty()
        {
            errors.insert(
                "htmlBody".to_string(),
                vec!["Either htmlBody or textBody must be provided.".to_string()],
            );
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        // 1. Check tenant status and quotas
        let mut tenant = self
            .tenants
            .find_by_id(dto.tenant_id)
            .await?
            .filter(|t| t.deleted_at.is_none())
            .ok_or_else(|| AppError::NotFound("Tenant".to_string()))?;

        if tenant.status != TenantStatus::Active {
            return Err(AppError::Forbidden("Tenant is suspended.".to_string()));
        }
        if tenant.sent_today >= tenant.daily_quota {
            return Err(AppError::QuotaExceeded(
                "Tenant daily sending quota exceeded.".to_string(),
            ));
        }

        // 2. Validate registered domain
        let sender_domain = Self::extract_domain(&dto.from_email)?;
        let domain = self
            .domains
            .find_by_domain(dto.tenant_id, &sender_domain)
            .await?
            .filter(|d| d.deleted_at.is_none())
            .ok_or_else(|| {
                AppError::validation_single(
                    "fromEmail",
                    format!("Domain '{}' is not registered for this tenant.", sender_domain),
                )
            })?;

        let stream_type = dto.stream_type.clone().unwrap_or(StreamType::Transactional);
        let msg_id_header = format!("<{}@{}>", Uuid::new_v4(), domain.domain);
        let now = Utc::now();

        // 3. Anti-Spam Suppression List Check
        if self
            .suppressions
            .is_suppressed(dto.tenant_id, &dto.to_email)
            .await?
        {
            let suppressed_msg = EmailMessage {
                id: Uuid::new_v4(),
                tenant_id: dto.tenant_id,
                sending_domain_id: domain.id,
                sending_ip_id: None,
                from_email: dto.from_email,
                to_email: dto.to_email,
                subject: dto.subject,
                stream_type,
                status: DeliveryStatus::Suppressed,
                message_id_header: msg_id_header,
                dkim_signed: false,
                has_text_fallback: false,
                has_unsubscribe_header: false,
                smtp_response: Some("Blocked by recipient suppression list.".to_string()),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            };
            return self.messages.save(suppressed_msg).await;
        }

        // 4. Select healthy sending IP from pool (respecting warm-up limit & circuit breaker)
        let all_ips = self.ips.list(domain.ip_pool_id, TrashFilter::ActiveOnly).await?;
        let mut selected_ip = all_ips
            .into_iter()
            .find(|ip| {
                matches!(ip.status, IpStatus::Active | IpStatus::WarmingUp)
                    && ip.blacklist_hits.is_empty()
                    && ip.sent_today < ip.daily_limit
            })
            .ok_or_else(|| {
                AppError::QuotaExceeded(
                    "No healthy sending IP with remaining warm-up capacity is available.".to_string(),
                )
            })?;

        // 5. Compose MIME + text/plain fallback + RFC 8058 One-Click Unsubscribe + DKIM sign
        let composed = self.composer.compose(&MimeComposeInput {
            from_name: dto.from_name,
            from_email: dto.from_email.clone(),
            to_email: dto.to_email.clone(),
            subject: dto.subject.clone(),
            html_body: dto.html_body,
            text_body: dto.text_body,
            unsubscribe_url: dto.unsubscribe_url,
            message_id: msg_id_header.clone(),
        })?;

        let signed_rfc822 = self.dkim.sign_message(
            &composed.raw_rfc822,
            &domain.domain,
            &domain.dkim_selector,
            &domain.dkim_private_key,
        )?;

        // 6. Dispatch via MailTransport
        let result = self
            .transport
            .send(DispatchPayload {
                source_ip: selected_ip.ip_address.clone(),
                ehlo_hostname: selected_ip.ehlo_hostname.clone(),
                from_email: dto.from_email.clone(),
                to_email: dto.to_email.clone(),
                signed_rfc822,
            })
            .await?;

        selected_ip.sent_today += 1;
        selected_ip.updated_at = Utc::now();
        self.ips.save(selected_ip.clone()).await?;

        tenant.sent_today += 1;
        tenant.sent_this_month += 1;
        tenant.updated_at = Utc::now();
        self.tenants.save(tenant).await?;

        let status = if result.dry_run {
            DeliveryStatus::DryRun
        } else if result.delivered {
            DeliveryStatus::Delivered
        } else {
            DeliveryStatus::Failed
        };

        let saved = EmailMessage {
            id: Uuid::new_v4(),
            tenant_id: dto.tenant_id,
            sending_domain_id: domain.id,
            sending_ip_id: Some(selected_ip.id),
            from_email: dto.from_email,
            to_email: dto.to_email,
            subject: dto.subject,
            stream_type,
            status,
            message_id_header: msg_id_header,
            dkim_signed: true,
            has_text_fallback: composed.has_text_fallback,
            has_unsubscribe_header: composed.has_unsubscribe_header,
            smtp_response: Some(result.smtp_response),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.messages.save(saved).await
    }

    fn extract_domain(email: &str) -> Result<String, AppError> {
        email
            .split('@')
            .nth(1)
            .map(|d| d.trim().to_lowercase())
            .filter(|d| !d.is_empty())
            .ok_or_else(|| AppError::validation_single("fromEmail", "Invalid email address."))
    }
}

pub struct SuppressionService {
    suppressions: Arc<dyn SuppressionRepository>,
    tenants: Arc<dyn TenantRepository>,
}

impl SuppressionService {
    pub fn new(
        suppressions: Arc<dyn SuppressionRepository>,
        tenants: Arc<dyn TenantRepository>,
    ) -> Self {
        Self {
            suppressions,
            tenants,
        }
    }

    pub async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<Suppression>, AppError> {
        self.suppressions.list(tenant_id, trash).await
    }

    pub async fn create(&self, dto: CreateSuppressionDto) -> Result<Suppression, AppError> {
        if !dto.email.contains('@') {
            return Err(AppError::validation_single("email", "Valid email is required."));
        }
        if self
            .tenants
            .find_by_id(dto.tenant_id)
            .await?
            .filter(|t| t.deleted_at.is_none())
            .is_none()
        {
            return Err(AppError::NotFound("Tenant".to_string()));
        }

        let normalized_email = dto.email.trim().to_lowercase();
        if self
            .suppressions
            .is_suppressed(dto.tenant_id, &normalized_email)
            .await?
        {
            return Err(AppError::validation_single(
                "email",
                "Email is already suppressed for this tenant.",
            ));
        }

        let now = Utc::now();
        let entity = Suppression {
            id: Uuid::new_v4(),
            tenant_id: dto.tenant_id,
            email: normalized_email,
            reason: dto.reason,
            detail: dto.detail,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.suppressions.save(entity).await
    }

    /// Soft-deletes a suppression entry. `suppressions` is a leaf entity with no dependent tables.
    /// Soft-deletes a webhook endpoint. `webhook_endpoints` is a leaf entity with no dependent tables.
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
    tenants: Arc<dyn TenantRepository>,
}

impl WebhookService {
    pub fn new(
        webhooks: Arc<dyn WebhookEndpointRepository>,
        tenants: Arc<dyn TenantRepository>,
    ) -> Self {
        Self { webhooks, tenants }
    }

    pub async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<WebhookEndpoint>, AppError> {
        self.webhooks.list(tenant_id, trash).await
    }

    pub async fn create(&self, dto: CreateWebhookDto) -> Result<WebhookEndpoint, AppError> {
        if !dto.url.starts_with("http://") && !dto.url.starts_with("https://") {
            return Err(AppError::validation_single(
                "url",
                "Webhook URL must start with http:// or https://.",
            ));
        }
        if self
            .tenants
            .find_by_id(dto.tenant_id)
            .await?
            .filter(|t| t.deleted_at.is_none())
            .is_none()
        {
            return Err(AppError::NotFound("Tenant".to_string()));
        }

        let now = Utc::now();
        let endpoint = WebhookEndpoint {
            id: Uuid::new_v4(),
            tenant_id: dto.tenant_id,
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

    /// Soft-deletes a webhook endpoint. `webhook_endpoints` is a leaf entity with no dependent tables.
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
}

impl InboundBounceService {
    pub fn new(
        inbound: Arc<dyn InboundEventRepository>,
        suppressions: Arc<dyn SuppressionRepository>,
        parser: Arc<dyn BounceParser>,
    ) -> Self {
        Self {
            inbound,
            suppressions,
            parser,
        }
    }

    pub async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<InboundEvent>, AppError> {
        self.inbound.list(tenant_id, trash).await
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
                let recipient = dto
                    .recipient_email
                    .ok_or_else(|| AppError::validation_single("recipientEmail", "Recipient email is required."))?;
                (et, sender, recipient, dto.diagnostic_code, Some("Structured inbound report".to_string()))
            };

        let now = Utc::now();
        let event = InboundEvent {
            id: Uuid::new_v4(),
            tenant_id: dto.tenant_id,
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

        if let Some(tid) = dto.tenant_id {
            let reason = match event_type {
                InboundEventType::HardBounce => Some(SuppressionReason::HardBounce),
                InboundEventType::SpamComplaint => Some(SuppressionReason::SpamComplaint),
                _ => None,
            };
            if let Some(r) = reason {
                if !self.suppressions.is_suppressed(tid, &recipient_email).await? {
                    let _ = self
                        .suppressions
                        .save(Suppression {
                            id: Uuid::new_v4(),
                            tenant_id: tid,
                            email: recipient_email.to_lowercase(),
                            reason: r,
                            detail: diagnostic_code,
                            created_at: now,
                            updated_at: now,
                            deleted_at: None,
                        })
                        .await;
                }
            }
        }

        Ok(saved)
    }
}

pub struct DashboardService {
    tenants: Arc<dyn TenantRepository>,
    ips: Arc<dyn SendingIpRepository>,
    domains: Arc<dyn SendingDomainRepository>,
    messages: Arc<dyn EmailMessageRepository>,
    suppressions: Arc<dyn SuppressionRepository>,
    inbound: Arc<dyn InboundEventRepository>,
}

impl DashboardService {
    pub fn new(
        tenants: Arc<dyn TenantRepository>,
        ips: Arc<dyn SendingIpRepository>,
        domains: Arc<dyn SendingDomainRepository>,
        messages: Arc<dyn EmailMessageRepository>,
        suppressions: Arc<dyn SuppressionRepository>,
        inbound: Arc<dyn InboundEventRepository>,
    ) -> Self {
        Self {
            tenants,
            ips,
            domains,
            messages,
            suppressions,
            inbound,
        }
    }

    pub async fn stats(&self) -> Result<DashboardStats, AppError> {
        let tenants = self.tenants.list(TrashFilter::ActiveOnly, None).await?;
        let ips = self.ips.list(None, TrashFilter::ActiveOnly).await?;
        let domains = self.domains.list(None, TrashFilter::ActiveOnly).await?;
        let messages = self.messages.list(None, TrashFilter::ActiveOnly).await?;
        let suppressions = self.suppressions.list(None, TrashFilter::ActiveOnly).await?;
        let inbound = self.inbound.list(None, TrashFilter::ActiveOnly).await?;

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
            .filter(|d| d.status == DomainStatus::Verified)
            .count();
        let delivered_messages = messages
            .iter()
            .filter(|m| matches!(m.status, DeliveryStatus::Delivered | DeliveryStatus::DryRun))
            .count();

        Ok(DashboardStats {
            total_tenants: tenants.len(),
            active_ips,
            paused_or_blacklisted_ips,
            verified_domains,
            total_sent_messages: messages.len(),
            delivered_messages,
            suppressed_recipients: suppressions.len(),
            inbound_bounces_count: inbound.len(),
            average_ip_reputation,
        })
    }
}
