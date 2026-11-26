use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

use smtpilot_domain::{
    ApiKey, ApiKeyRepository, AppError, EmailMessage, EmailMessageRepository, InboundEvent,
    InboundEventRepository, IpPool, IpPoolRepository, SendingDomain, SendingDomainRepository,
    SendingIp, SendingIpRepository, Suppression, SuppressionRepository, Tenant, TenantRepository,
    TrashFilter, WebhookEndpoint, WebhookEndpointRepository,
};

use crate::demo_seed::build_demo_dataset;

#[derive(Default)]
struct StoreData {
    tenants: HashMap<Uuid, Tenant>,
    api_keys: HashMap<Uuid, ApiKey>,
    ip_pools: HashMap<Uuid, IpPool>,
    sending_ips: HashMap<Uuid, SendingIp>,
    sending_domains: HashMap<Uuid, SendingDomain>,
    email_messages: HashMap<Uuid, EmailMessage>,
    suppressions: HashMap<Uuid, Suppression>,
    webhooks: HashMap<Uuid, WebhookEndpoint>,
    inbound_events: HashMap<Uuid, InboundEvent>,
}

#[derive(Clone)]
pub struct InMemoryStore {
    inner: Arc<RwLock<StoreData>>,
}

impl InMemoryStore {
    pub fn empty() -> Self {
        Self {
            inner: Arc::new(RwLock::new(StoreData::default())),
        }
    }

    pub fn seeded() -> Self {
        let mut data = StoreData::default();
        let dataset = build_demo_dataset().expect("Demo dataset generation failed");
        for tenant in dataset.tenants {
            data.tenants.insert(tenant.id, tenant);
        }
        for pool in dataset.ip_pools {
            data.ip_pools.insert(pool.id, pool);
        }
        for ip in dataset.sending_ips {
            data.sending_ips.insert(ip.id, ip);
        }
        for domain in dataset.sending_domains {
            data.sending_domains.insert(domain.id, domain);
        }
        for key in dataset.api_keys {
            data.api_keys.insert(key.id, key);
        }
        for msg in dataset.email_messages {
            data.email_messages.insert(msg.id, msg);
        }
        for sup in dataset.suppressions {
            data.suppressions.insert(sup.id, sup);
        }
        for ev in dataset.inbound_events {
            data.inbound_events.insert(ev.id, ev);
        }

        Self {
            inner: Arc::new(RwLock::new(data)),
        }
    }
}

#[async_trait]
impl TenantRepository for InMemoryStore {
    async fn list(&self, trash: TrashFilter, search: Option<&str>) -> Result<Vec<Tenant>, AppError> {
        let guard = self.inner.read().await;
        let q = search.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
        let mut items: Vec<Tenant> = guard
            .tenants
            .values()
            .filter(|t| trash.matches(t.deleted_at.is_some()))
            .filter(|t| match &q {
                Some(term) => {
                    t.name.to_lowercase().contains(term) || t.slug.to_lowercase().contains(term)
                }
                None => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Tenant>, AppError> {
        Ok(self.inner.read().await.tenants.get(&id).cloned())
    }

    async fn find_by_slug(&self, slug: &str) -> Result<Option<Tenant>, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .tenants
            .values()
            .find(|t| t.deleted_at.is_none() && t.slug == slug)
            .cloned())
    }

    async fn save(&self, tenant: Tenant) -> Result<Tenant, AppError> {
        self.inner.write().await.tenants.insert(tenant.id, tenant.clone());
        Ok(tenant)
    }
}

#[async_trait]
impl ApiKeyRepository for InMemoryStore {
    async fn list_by_tenant(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ApiKey>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<ApiKey> = guard
            .api_keys
            .values()
            .filter(|k| trash.matches(k.deleted_at.is_some()))
            .filter(|k| tenant_id.map_or(true, |tid| k.tenant_id == tid))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<ApiKey>, AppError> {
        Ok(self.inner.read().await.api_keys.get(&id).cloned())
    }

    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .api_keys
            .values()
            .filter(|k| k.deleted_at.is_none() && k.tenant_id == tenant_id)
            .count())
    }

    async fn save(&self, key: ApiKey) -> Result<ApiKey, AppError> {
        self.inner.write().await.api_keys.insert(key.id, key.clone());
        Ok(key)
    }
}

#[async_trait]
impl IpPoolRepository for InMemoryStore {
    async fn list(&self, trash: TrashFilter) -> Result<Vec<IpPool>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<IpPool> = guard
            .ip_pools
            .values()
            .filter(|p| trash.matches(p.deleted_at.is_some()))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<IpPool>, AppError> {
        Ok(self.inner.read().await.ip_pools.get(&id).cloned())
    }

    async fn find_active_by_name(&self, name: &str) -> Result<Option<IpPool>, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .ip_pools
            .values()
            .find(|p| p.deleted_at.is_none() && p.name == name)
            .cloned())
    }

    async fn save(&self, pool: IpPool) -> Result<IpPool, AppError> {
        self.inner.write().await.ip_pools.insert(pool.id, pool.clone());
        Ok(pool)
    }
}

#[async_trait]
impl SendingIpRepository for InMemoryStore {
    async fn list(
        &self,
        ip_pool_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<SendingIp>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<SendingIp> = guard
            .sending_ips
            .values()
            .filter(|i| trash.matches(i.deleted_at.is_some()))
            .filter(|i| ip_pool_id.map_or(true, |pid| i.ip_pool_id == pid))
            .cloned()
            .collect();
        items.sort_by(|a, b| a.ip_address.cmp(&b.ip_address));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<SendingIp>, AppError> {
        Ok(self.inner.read().await.sending_ips.get(&id).cloned())
    }

    async fn find_by_ip(&self, ip_address: &str) -> Result<Option<SendingIp>, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .sending_ips
            .values()
            .find(|i| i.deleted_at.is_none() && i.ip_address == ip_address)
            .cloned())
    }

    async fn count_active_by_pool(&self, ip_pool_id: Uuid) -> Result<usize, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .sending_ips
            .values()
            .filter(|i| i.deleted_at.is_none() && i.ip_pool_id == ip_pool_id)
            .count())
    }

    async fn save(&self, ip: SendingIp) -> Result<SendingIp, AppError> {
        self.inner.write().await.sending_ips.insert(ip.id, ip.clone());
        Ok(ip)
    }
}

#[async_trait]
impl SendingDomainRepository for InMemoryStore {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<SendingDomain>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<SendingDomain> = guard
            .sending_domains
            .values()
            .filter(|d| trash.matches(d.deleted_at.is_some()))
            .filter(|d| tenant_id.map_or(true, |tid| d.tenant_id == tid))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<SendingDomain>, AppError> {
        Ok(self.inner.read().await.sending_domains.get(&id).cloned())
    }

    async fn find_by_domain(
        &self,
        tenant_id: Uuid,
        domain: &str,
    ) -> Result<Option<SendingDomain>, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .sending_domains
            .values()
            .find(|d| d.deleted_at.is_none() && d.tenant_id == tenant_id && d.domain == domain)
            .cloned())
    }

    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .sending_domains
            .values()
            .filter(|d| d.deleted_at.is_none() && d.tenant_id == tenant_id)
            .count())
    }

    async fn count_active_by_pool(&self, ip_pool_id: Uuid) -> Result<usize, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .sending_domains
            .values()
            .filter(|d| d.deleted_at.is_none() && d.ip_pool_id == Some(ip_pool_id))
            .count())
    }

    async fn save(&self, domain: SendingDomain) -> Result<SendingDomain, AppError> {
        self.inner
            .write()
            .await
            .sending_domains
            .insert(domain.id, domain.clone());
        Ok(domain)
    }
}

#[async_trait]
impl EmailMessageRepository for InMemoryStore {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<EmailMessage>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<EmailMessage> = guard
            .email_messages
            .values()
            .filter(|m| trash.matches(m.deleted_at.is_some()))
            .filter(|m| tenant_id.map_or(true, |tid| m.tenant_id == tid))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<EmailMessage>, AppError> {
        Ok(self.inner.read().await.email_messages.get(&id).cloned())
    }

    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .email_messages
            .values()
            .filter(|m| m.deleted_at.is_none() && m.tenant_id == tenant_id)
            .count())
    }

    async fn count_active_by_domain(&self, domain_id: Uuid) -> Result<usize, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .email_messages
            .values()
            .filter(|m| m.deleted_at.is_none() && m.sending_domain_id == domain_id)
            .count())
    }

    async fn count_active_by_ip(&self, ip_id: Uuid) -> Result<usize, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .email_messages
            .values()
            .filter(|m| m.deleted_at.is_none() && m.sending_ip_id == Some(ip_id))
            .count())
    }

    async fn save(&self, msg: EmailMessage) -> Result<EmailMessage, AppError> {
        self.inner.write().await.email_messages.insert(msg.id, msg.clone());
        Ok(msg)
    }
}

#[async_trait]
impl SuppressionRepository for InMemoryStore {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<Suppression>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<Suppression> = guard
            .suppressions
            .values()
            .filter(|s| trash.matches(s.deleted_at.is_some()))
            .filter(|s| tenant_id.map_or(true, |tid| s.tenant_id == tid))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Suppression>, AppError> {
        Ok(self.inner.read().await.suppressions.get(&id).cloned())
    }

    async fn is_suppressed(&self, tenant_id: Uuid, email: &str) -> Result<bool, AppError> {
        let normalized = email.trim().to_lowercase();
        Ok(self
            .inner
            .read()
            .await
            .suppressions
            .values()
            .any(|s| s.deleted_at.is_none() && s.tenant_id == tenant_id && s.email == normalized))
    }

    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .suppressions
            .values()
            .filter(|s| s.deleted_at.is_none() && s.tenant_id == tenant_id)
            .count())
    }

    async fn save(&self, suppression: Suppression) -> Result<Suppression, AppError> {
        self.inner
            .write()
            .await
            .suppressions
            .insert(suppression.id, suppression.clone());
        Ok(suppression)
    }
}

#[async_trait]
impl WebhookEndpointRepository for InMemoryStore {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<WebhookEndpoint>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<WebhookEndpoint> = guard
            .webhooks
            .values()
            .filter(|w| trash.matches(w.deleted_at.is_some()))
            .filter(|w| tenant_id.map_or(true, |tid| w.tenant_id == tid))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<WebhookEndpoint>, AppError> {
        Ok(self.inner.read().await.webhooks.get(&id).cloned())
    }

    async fn count_active_by_tenant(&self, tenant_id: Uuid) -> Result<usize, AppError> {
        Ok(self
            .inner
            .read()
            .await
            .webhooks
            .values()
            .filter(|w| w.deleted_at.is_none() && w.tenant_id == tenant_id)
            .count())
    }

    async fn save(&self, endpoint: WebhookEndpoint) -> Result<WebhookEndpoint, AppError> {
        self.inner
            .write()
            .await
            .webhooks
            .insert(endpoint.id, endpoint.clone());
        Ok(endpoint)
    }
}

#[async_trait]
impl InboundEventRepository for InMemoryStore {
    async fn list(
        &self,
        tenant_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<InboundEvent>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<InboundEvent> = guard
            .inbound_events
            .values()
            .filter(|e| trash.matches(e.deleted_at.is_some()))
            .filter(|e| tenant_id.map_or(true, |tid| e.tenant_id == Some(tid)))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn save(&self, event: InboundEvent) -> Result<InboundEvent, AppError> {
        self.inner
            .write()
            .await
            .inbound_events
            .insert(event.id, event.clone());
        Ok(event)
    }
}
