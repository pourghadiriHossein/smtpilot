use std::sync::Arc;

use smtpilot_application::{
    ApiKeyService, DashboardService, EmailDispatchService, InboundBounceService, IpPoolService,
    SendingDomainService, SendingIpService, SuppressionService, TenantService, WebhookService,
};
use smtpilot_domain::{
    ApiKeyRepository, BounceParser, DkimSigner, DnsInspector, EmailMessageRepository,
    InboundEventRepository, IpPoolRepository, MailTransport, MimeComposer, SendingDomainRepository,
    SendingIpRepository, SuppressionRepository, TenantRepository, WebhookEndpointRepository,
};
use smtpilot_infrastructure::{
    DryRunOrSmtpTransport, PgStore, RsaDkimSigner, StalwartBounceParser, StalwartMimeComposer,
    SystemDnsInspector,
};

pub struct Repositories {
    pub tenants: Arc<dyn TenantRepository>,
    pub api_keys: Arc<dyn ApiKeyRepository>,
    pub ip_pools: Arc<dyn IpPoolRepository>,
    pub sending_ips: Arc<dyn SendingIpRepository>,
    pub sending_domains: Arc<dyn SendingDomainRepository>,
    pub email_messages: Arc<dyn EmailMessageRepository>,
    pub suppressions: Arc<dyn SuppressionRepository>,
    pub webhooks: Arc<dyn WebhookEndpointRepository>,
    pub inbound: Arc<dyn InboundEventRepository>,
}

impl Repositories {
    pub fn from_store<S>(store: Arc<S>) -> Self
    where
        S: TenantRepository
            + ApiKeyRepository
            + IpPoolRepository
            + SendingIpRepository
            + SendingDomainRepository
            + EmailMessageRepository
            + SuppressionRepository
            + WebhookEndpointRepository
            + InboundEventRepository
            + 'static,
    {
        Self {
            tenants: store.clone(),
            api_keys: store.clone(),
            ip_pools: store.clone(),
            sending_ips: store.clone(),
            sending_domains: store.clone(),
            email_messages: store.clone(),
            suppressions: store.clone(),
            webhooks: store.clone(),
            inbound: store,
        }
    }
}

pub struct Adapters {
    pub dns: Arc<dyn DnsInspector>,
    pub dkim: Arc<dyn DkimSigner>,
    pub composer: Arc<dyn MimeComposer>,
    pub transport: Arc<dyn MailTransport>,
    pub parser: Arc<dyn BounceParser>,
}

#[derive(Clone)]
pub struct AppState {
    pub tenants: Arc<TenantService>,
    pub api_keys: Arc<ApiKeyService>,
    pub ip_pools: Arc<IpPoolService>,
    pub sending_ips: Arc<SendingIpService>,
    pub sending_domains: Arc<SendingDomainService>,
    pub email_dispatch: Arc<EmailDispatchService>,
    pub suppressions: Arc<SuppressionService>,
    pub webhooks: Arc<WebhookService>,
    pub inbound: Arc<InboundBounceService>,
    pub dashboard: Arc<DashboardService>,
}

impl AppState {
    pub async fn build_from_env() -> Result<Self, String> {
        let database_url = std::env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL environment variable is required.".to_string())?;
        let max_connections: u32 = std::env::var("DATABASE_MAX_CONNECTIONS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10);

        let store = PgStore::connect(&database_url, max_connections)
            .await
            .map_err(|e| e.to_string())?;

        if std::env::var("RUN_MIGRATIONS").as_deref() != Ok("false") {
            store.run_migrations().await.map_err(|e| e.to_string())?;
        }

        if std::env::var("SEED_DEMO_DATA").as_deref() == Ok("true") {
            store
                .seed_demo_data_if_empty()
                .await
                .map_err(|e| e.to_string())?;
        }

        let repos = Repositories::from_store(Arc::new(store));
        let adapters = Adapters {
            dns: Arc::new(SystemDnsInspector),
            dkim: Arc::new(RsaDkimSigner),
            composer: Arc::new(StalwartMimeComposer),
            transport: Arc::new(DryRunOrSmtpTransport::from_env()),
            parser: Arc::new(StalwartBounceParser),
        };

        Ok(Self::from_parts(repos, adapters))
    }

    pub fn from_parts(repos: Repositories, adapters: Adapters) -> Self {
        let tenants = Arc::new(TenantService::new(
            repos.tenants.clone(),
            repos.sending_domains.clone(),
            repos.api_keys.clone(),
            repos.email_messages.clone(),
            repos.suppressions.clone(),
            repos.webhooks.clone(),
        ));
        let api_keys = Arc::new(ApiKeyService::new(
            repos.api_keys.clone(),
            repos.tenants.clone(),
        ));
        let ip_pools = Arc::new(IpPoolService::new(
            repos.ip_pools.clone(),
            repos.sending_ips.clone(),
            repos.sending_domains.clone(),
        ));
        let sending_ips = Arc::new(SendingIpService::new(
            repos.sending_ips.clone(),
            repos.ip_pools.clone(),
            repos.email_messages.clone(),
            adapters.dns.clone(),
        ));
        let sending_domains = Arc::new(SendingDomainService::new(
            repos.sending_domains.clone(),
            repos.tenants.clone(),
            repos.email_messages.clone(),
            adapters.dkim.clone(),
            adapters.dns,
        ));
        let email_dispatch = Arc::new(EmailDispatchService::new(
            repos.tenants.clone(),
            repos.sending_domains.clone(),
            repos.sending_ips.clone(),
            repos.suppressions.clone(),
            repos.email_messages.clone(),
            adapters.composer,
            adapters.dkim,
            adapters.transport,
        ));
        let suppressions = Arc::new(SuppressionService::new(
            repos.suppressions.clone(),
            repos.tenants.clone(),
        ));
        let webhooks = Arc::new(WebhookService::new(
            repos.webhooks.clone(),
            repos.tenants.clone(),
        ));
        let inbound = Arc::new(InboundBounceService::new(
            repos.inbound.clone(),
            repos.suppressions.clone(),
            adapters.parser,
        ));
        let dashboard = Arc::new(DashboardService::new(
            repos.tenants,
            repos.sending_ips,
            repos.sending_domains,
            repos.email_messages,
            repos.suppressions,
            repos.inbound,
        ));

        Self {
            tenants,
            api_keys,
            ip_pools,
            sending_ips,
            sending_domains,
            email_dispatch,
            suppressions,
            webhooks,
            inbound,
            dashboard,
        }
    }
}
