use async_trait::async_trait;
use uuid::Uuid;

use crate::entities::{
    ApiKey, EmailMessage, InboundEvent, IpPool, SendingDomain, SendingIp, Suppression, Tenant,
    WebhookEndpoint,
};
use crate::error::AppError;
use crate::pagination::TrashFilter;

#[async_trait]
pub trait TenantRepository: Send + Sync {
    async fn list(&self, trash: TrashFilter, search: Option<&str>) -> Result<Vec<Tenant>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Tenant>, AppError>;
    async fn find_by_slug(&self, slug: &str) -> Result<Option<Tenant>, AppError>;
    async fn save(&self, tenant: Tenant) -> Result<Tenant, AppError>;
}

#[async_trait]
pub trait ApiKeyRepository: Send + Sync {
    async fn list_by_tenant(&self, tenant_id: Option<Uuid>, trash: TrashFilter) -> Result<Vec<ApiKey>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ApiKey>, AppError>;
    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError>;
    async fn save(&self, key: ApiKey) -> Result<ApiKey, AppError>;
}

#[async_trait]
pub trait IpPoolRepository: Send + Sync {
    async fn list(&self, trash: TrashFilter) -> Result<Vec<IpPool>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<IpPool>, AppError>;
    async fn find_active_by_name(&self, name: &str) -> Result<Option<IpPool>, AppError>;
    async fn save(&self, pool: IpPool) -> Result<IpPool, AppError>;
}

#[async_trait]
pub trait SendingIpRepository: Send + Sync {
    async fn list(
        &self,
        ip_pool_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<SendingIp>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<SendingIp>, AppError>;
    async fn find_by_ip(&self, ip_address: &str) -> Result<Option<SendingIp>, AppError>;
    async fn count_active_by_pool(&self, ip_pool_id: Uuid) -> Result<usize, AppError>;
    async fn save(&self, ip: SendingIp) -> Result<SendingIp, AppError>;
}

#[async_trait]
pub trait SendingDomainRepository: Send + Sync {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<SendingDomain>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<SendingDomain>, AppError>;
    async fn find_by_domain(&self, tenant_id: Uuid, domain: &str) -> Result<Option<SendingDomain>, AppError>;
    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError>;
    async fn count_active_by_pool(&self, ip_pool_id: Uuid) -> Result<usize, AppError>;
    async fn save(&self, domain: SendingDomain) -> Result<SendingDomain, AppError>;
}

#[async_trait]
pub trait EmailMessageRepository: Send + Sync {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<EmailMessage>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<EmailMessage>, AppError>;
    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError>;
    async fn count_active_by_domain(&self, domain_id: Uuid) -> Result<usize, AppError>;
    async fn count_active_by_ip(&self, ip_id: Uuid) -> Result<usize, AppError>;
    async fn save(&self, msg: EmailMessage) -> Result<EmailMessage, AppError>;
}

#[async_trait]
pub trait SuppressionRepository: Send + Sync {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<Suppression>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Suppression>, AppError>;
    async fn is_suppressed(&self, tenant_id: Uuid, email: &str) -> Result<bool, AppError>;
    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError>;
    async fn save(&self, suppression: Suppression) -> Result<Suppression, AppError>;
}

#[async_trait]
pub trait WebhookEndpointRepository: Send + Sync {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<WebhookEndpoint>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<WebhookEndpoint>, AppError>;
    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError>;
    async fn save(&self, endpoint: WebhookEndpoint) -> Result<WebhookEndpoint, AppError>;
}

#[async_trait]
pub trait InboundEventRepository: Send + Sync {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<InboundEvent>, AppError>;
    async fn save(&self, event: InboundEvent) -> Result<InboundEvent, AppError>;
}
