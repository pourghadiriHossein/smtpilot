use chrono::Utc;
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

use smtpilot_domain::{
    apply_nullable, apply_required, validate_not_null_when_specified, AppError, DkimSigner,
    DnsInspector, DomainDnsReport, DomainStatus, EmailMessageRepository, SendingDomain,
    SendingDomainRepository, TenantRepository, TrashFilter,
};

use crate::dtos::{CreateSendingDomainDto, UpdateSendingDomainDto};
use crate::guards::DeletionDependencyGuard;

pub struct SendingDomainService {
    domains: Arc<dyn SendingDomainRepository>,
    tenants: Arc<dyn TenantRepository>,
    messages: Arc<dyn EmailMessageRepository>,
    dkim: Arc<dyn DkimSigner>,
    dns: Arc<dyn DnsInspector>,
}

impl SendingDomainService {
    pub fn new(
        domains: Arc<dyn SendingDomainRepository>,
        tenants: Arc<dyn TenantRepository>,
        messages: Arc<dyn EmailMessageRepository>,
        dkim: Arc<dyn DkimSigner>,
        dns: Arc<dyn DnsInspector>,
    ) -> Self {
        Self {
            domains,
            tenants,
            messages,
            dkim,
            dns,
        }
    }

    pub async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<SendingDomain>, AppError> {
        self.domains.list(tenant_id, trash).await
    }

    pub async fn get(&self, id: Uuid) -> Result<SendingDomain, AppError> {
        self.domains
            .find_by_id(id)
            .await?
            .filter(|d| d.deleted_at.is_none())
            .ok_or_else(|| AppError::NotFound("SendingDomain".to_string()))
    }

    pub async fn create(&self, dto: CreateSendingDomainDto) -> Result<SendingDomain, AppError> {
        let domain_name = dto.domain.trim().to_lowercase();
        if domain_name.is_empty() || !domain_name.contains('.') {
            return Err(AppError::validation_single(
                "domain",
                "A valid domain name is required.",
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

        if self
            .domains
            .find_by_domain(dto.tenant_id, &domain_name)
            .await?
            .filter(|d| d.deleted_at.is_none())
            .is_some()
        {
            return Err(AppError::validation_single(
                "domain",
                "Domain already registered for this tenant.",
            ));
        }

        let key_pair = self.dkim.generate_key_pair()?;
        let now = Utc::now();
        let entity = SendingDomain {
            id: Uuid::new_v4(),
            tenant_id: dto.tenant_id,
            ip_pool_id: dto.ip_pool_id,
            domain: domain_name,
            dkim_selector: dto
                .dkim_selector
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "smtpilot".to_string()),
            dkim_public_key: key_pair.public_key_dns_txt,
            dkim_private_key: key_pair.private_key_pem,
            spf_verified: false,
            dkim_verified: false,
            dmarc_verified: false,
            status: DomainStatus::Pending,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.domains.save(entity).await
    }

    pub async fn update(
        &self,
        id: Uuid,
        dto: UpdateSendingDomainDto,
    ) -> Result<SendingDomain, AppError> {
        let mut errors = BTreeMap::new();
        validate_not_null_when_specified(&dto.dkim_selector, "dkimSelector", &mut errors);
        if let Some(sel) = dto.dkim_selector.as_ref() {
            if sel.trim().is_empty() {
                errors.insert(
                    "dkimSelector".to_string(),
                    vec!["DKIM selector cannot be empty.".to_string()],
                );
            }
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        let mut domain = self.get(id).await?;
        let mut changed = false;
        changed |= apply_nullable(&mut domain.ip_pool_id, &dto.ip_pool_id);
        changed |= apply_required(&mut domain.dkim_selector, &dto.dkim_selector);

        if !changed {
            return Ok(domain);
        }
        domain.updated_at = Utc::now();
        self.domains.save(domain).await
    }

    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let mut domain = self.get(id).await?;
        let msg_count = self.messages.count_active_by_domain(id).await?;
        DeletionDependencyGuard::throw_if_has_dependencies(vec![("email_messages", msg_count)])?;

        let now = Utc::now();
        domain.deleted_at = Some(now);
        domain.updated_at = now;
        self.domains.save(domain).await?;
        Ok(())
    }

    pub async fn verify_dns(&self, id: Uuid) -> Result<(SendingDomain, DomainDnsReport), AppError> {
        let mut domain = self.get(id).await?;
        let report = self
            .dns
            .inspect_domain(&domain.domain, &domain.dkim_selector)
            .await;

        domain.spf_verified = report.spf_verified;
        domain.dkim_verified = report.dkim_verified;
        domain.dmarc_verified = report.dmarc_verified;
        domain.status = if report.spf_verified && report.dkim_verified && report.dmarc_verified {
            DomainStatus::Verified
        } else {
            DomainStatus::Pending
        };
        domain.updated_at = Utc::now();

        let saved = self.domains.save(domain).await?;
        Ok((saved, report))
    }
}
