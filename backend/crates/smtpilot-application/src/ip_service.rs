use chrono::Utc;
use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::sync::Arc;
use uuid::Uuid;

use smtpilot_domain::{
    apply_nullable, apply_required, validate_not_null_when_specified, AppError, DnsInspector,
    EmailMessageRepository, IpPool, IpPoolRepository, IpReputationReport, IpStatus,
    SendingDomainRepository, SendingIp, SendingIpRepository, TrashFilter,
};

use crate::dtos::{
    CreateIpPoolDto, CreateSendingIpDto, ScanSubnetDto, UpdateIpPoolDto, UpdateSendingIpDto,
};
use crate::guards::DeletionDependencyGuard;

pub struct IpPoolService {
    pools: Arc<dyn IpPoolRepository>,
    ips: Arc<dyn SendingIpRepository>,
    domains: Arc<dyn SendingDomainRepository>,
}

impl IpPoolService {
    pub fn new(
        pools: Arc<dyn IpPoolRepository>,
        ips: Arc<dyn SendingIpRepository>,
        domains: Arc<dyn SendingDomainRepository>,
    ) -> Self {
        Self {
            pools,
            ips,
            domains,
        }
    }

    pub async fn list(&self, trash: TrashFilter) -> Result<Vec<IpPool>, AppError> {
        self.pools.list(trash).await
    }

    pub async fn get(&self, id: Uuid) -> Result<IpPool, AppError> {
        self.pools
            .find_by_id(id)
            .await?
            .filter(|p| p.deleted_at.is_none())
            .ok_or_else(|| AppError::NotFound("IpPool".to_string()))
    }

    pub async fn create(&self, dto: CreateIpPoolDto) -> Result<IpPool, AppError> {
        let trimmed = dto.name.trim().to_string();
        if trimmed.is_empty() {
            return Err(AppError::validation_single("name", "Name is required."));
        }
        if self.pools.find_active_by_name(&trimmed).await?.is_some() {
            return Err(AppError::validation_single(
                "name",
                "IP pool name already exists.",
            ));
        }
        let now = Utc::now();
        let pool = IpPool {
            id: Uuid::new_v4(),
            name: trimmed,
            stream_type: dto.stream_type,
            description: dto.description,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.pools.save(pool).await
    }

    pub async fn update(&self, id: Uuid, dto: UpdateIpPoolDto) -> Result<IpPool, AppError> {
        let mut errors = BTreeMap::new();
        validate_not_null_when_specified(&dto.name, "name", &mut errors);
        validate_not_null_when_specified(&dto.stream_type, "streamType", &mut errors);
        if let Some(name) = dto.name.as_ref() {
            if name.trim().is_empty() {
                errors.insert("name".to_string(), vec!["Name cannot be empty.".to_string()]);
            }
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        let mut pool = self.get(id).await?;
        let mut changed = false;
        if let Some(name) = dto.name.as_ref() {
            let trimmed = name.trim().to_string();
            if pool.name != trimmed {
                if let Some(existing) = self.pools.find_active_by_name(&trimmed).await? {
                    if existing.id != pool.id {
                        return Err(AppError::validation_single(
                            "name",
                            "IP pool name already exists.",
                        ));
                    }
                }
                pool.name = trimmed;
                changed = true;
            }
        }
        changed |= apply_required(&mut pool.stream_type, &dto.stream_type);
        changed |= apply_nullable(&mut pool.description, &dto.description);

        if !changed {
            return Ok(pool);
        }

        pool.updated_at = Utc::now();
        self.pools.save(pool).await
    }

    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let mut pool = self.get(id).await?;
        let ip_count = self.ips.count_active_by_pool(id).await?;
        let domain_count = self.domains.count_active_by_pool(id).await?;
        DeletionDependencyGuard::throw_if_has_dependencies(vec![
            ("sending_ips", ip_count),
            ("sending_domains", domain_count),
        ])?;

        let now = Utc::now();
        pool.deleted_at = Some(now);
        pool.updated_at = now;
        self.pools.save(pool).await?;
        Ok(())
    }
}

pub struct SendingIpService {
    ips: Arc<dyn SendingIpRepository>,
    pools: Arc<dyn IpPoolRepository>,
    messages: Arc<dyn EmailMessageRepository>,
    dns: Arc<dyn DnsInspector>,
}

impl SendingIpService {
    pub fn new(
        ips: Arc<dyn SendingIpRepository>,
        pools: Arc<dyn IpPoolRepository>,
        messages: Arc<dyn EmailMessageRepository>,
        dns: Arc<dyn DnsInspector>,
    ) -> Self {
        Self {
            ips,
            pools,
            messages,
            dns,
        }
    }

    pub async fn list(&self, ip_pool_id: Option<Uuid>, trash: TrashFilter) -> Result<Vec<SendingIp>, AppError> {
        self.ips.list(ip_pool_id, trash).await
    }

    pub async fn get(&self, id: Uuid) -> Result<SendingIp, AppError> {
        self.ips
            .find_by_id(id)
            .await?
            .filter(|ip| ip.deleted_at.is_none())
            .ok_or_else(|| AppError::NotFound("SendingIp".to_string()))
    }

    pub async fn create(&self, dto: CreateSendingIpDto) -> Result<SendingIp, AppError> {
        let mut errors = BTreeMap::new();
        if dto.ip_address.parse::<std::net::IpAddr>().is_err() {
            errors.insert(
                "ipAddress".to_string(),
                vec!["Must be a valid IPv4 or IPv6 address.".to_string()],
            );
        }
        if dto.ehlo_hostname.trim().is_empty() {
            errors.insert(
                "ehloHostname".to_string(),
                vec!["EHLO hostname is required.".to_string()],
            );
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        if self
            .pools
            .find_by_id(dto.ip_pool_id)
            .await?
            .filter(|p| p.deleted_at.is_none())
            .is_none()
        {
            return Err(AppError::NotFound("IpPool".to_string()));
        }

        if self.ips.find_by_ip(&dto.ip_address).await?.is_some() {
            return Err(AppError::validation_single(
                "ipAddress",
                "IP address already exists.",
            ));
        }

        let now = Utc::now();
        let ip = SendingIp {
            id: Uuid::new_v4(),
            ip_pool_id: dto.ip_pool_id,
            ip_address: dto.ip_address.trim().to_string(),
            ehlo_hostname: dto.ehlo_hostname.trim().to_string(),
            ptr_record: None,
            fcrdns_valid: false,
            warmup_stage: 1,
            daily_limit: dto.daily_limit.unwrap_or(100),
            sent_today: 0,
            status: IpStatus::WarmingUp,
            blacklist_hits: Vec::new(),
            reputation_score: 100,
            last_checked_at: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.ips.save(ip).await
    }

    pub async fn update(&self, id: Uuid, dto: UpdateSendingIpDto) -> Result<SendingIp, AppError> {
        let mut errors = BTreeMap::new();
        validate_not_null_when_specified(&dto.ip_pool_id, "ipPoolId", &mut errors);
        validate_not_null_when_specified(&dto.ehlo_hostname, "ehloHostname", &mut errors);
        validate_not_null_when_specified(&dto.daily_limit, "dailyLimit", &mut errors);
        validate_not_null_when_specified(&dto.warmup_stage, "warmupStage", &mut errors);
        validate_not_null_when_specified(&dto.status, "status", &mut errors);
        if let Some(ehlo) = dto.ehlo_hostname.as_ref() {
            if ehlo.trim().is_empty() {
                errors.insert(
                    "ehloHostname".to_string(),
                    vec!["EHLO hostname cannot be empty.".to_string()],
                );
            }
        }
        if let Some(&stage) = dto.warmup_stage.as_ref() {
            if stage == 0 {
                errors.insert(
                    "warmupStage".to_string(),
                    vec!["warmupStage must be at least 1.".to_string()],
                );
            }
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }

        let mut ip = self.get(id).await?;
        let mut changed = false;
        changed |= apply_required(&mut ip.ip_pool_id, &dto.ip_pool_id);
        changed |= apply_required(&mut ip.ehlo_hostname, &dto.ehlo_hostname);
        changed |= apply_required(&mut ip.daily_limit, &dto.daily_limit);
        changed |= apply_required(&mut ip.warmup_stage, &dto.warmup_stage);
        changed |= apply_required(&mut ip.status, &dto.status);

        if !changed {
            return Ok(ip);
        }
        ip.updated_at = Utc::now();
        self.ips.save(ip).await
    }

    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let mut ip = self.get(id).await?;
        let msg_count = self.messages.count_active_by_ip(id).await?;
        DeletionDependencyGuard::throw_if_has_dependencies(vec![("email_messages", msg_count)])?;

        let now = Utc::now();
        ip.deleted_at = Some(now);
        ip.updated_at = now;
        self.ips.save(ip).await?;
        Ok(())
    }

    /// Runs live PTR + FCrDNS + 19-DNSBL check and triggers Circuit Breaker if blacklisted.
    pub async fn check_reputation(&self, id: Uuid) -> Result<(SendingIp, IpReputationReport), AppError> {
        let mut ip = self.get(id).await?;
        let report = self.dns.inspect_ip(&ip.ip_address, &ip.ehlo_hostname).await;

        ip.ptr_record = report.ptr_record.clone();
        ip.fcrdns_valid = report.fcrdns_valid;
        ip.blacklist_hits = report.blacklist_hits.clone();
        ip.reputation_score = report.reputation_score;
        ip.last_checked_at = Some(Utc::now());
        if !report.blacklist_hits.is_empty() {
            // Circuit Breaker: automatically pause blacklisted IPs
            ip.status = IpStatus::Blacklisted;
        }
        ip.updated_at = Utc::now();

        let saved = self.ips.save(ip).await?;
        Ok((saved, report))
    }

    /// Scans an IPv4 range (up to 32 IPs per request) across PTR and DNSBLs.
    pub async fn scan_subnet(&self, dto: ScanSubnetDto) -> Result<Vec<IpReputationReport>, AppError> {
        let start: Ipv4Addr = dto
            .start_ip
            .trim()
            .parse()
            .map_err(|_| AppError::validation_single("startIp", "Invalid IPv4 address."))?;
        let end: Ipv4Addr = dto
            .end_ip
            .trim()
            .parse()
            .map_err(|_| AppError::validation_single("endIp", "Invalid IPv4 address."))?;

        let s_num = u32::from(start);
        let e_num = u32::from(end);
        if e_num < s_num || (e_num - s_num) > 31 {
            return Err(AppError::validation_single(
                "endIp",
                "Range must be ascending and cover at most 32 IPs.",
            ));
        }

        let mut reports = Vec::new();
        for addr_num in s_num..=e_num {
            let ip_str = Ipv4Addr::from(addr_num).to_string();
            let report = self.dns.inspect_ip(&ip_str, "mail.smtpilot.local").await;
            reports.push(report);
        }
        Ok(reports)
    }
}
