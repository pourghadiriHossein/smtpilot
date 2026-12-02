use std::path::Path;
use std::sync::Arc;

use smtpilot_application::{
    ApiKeyService, AuthService, DashboardService, EmailDispatchService, InboundBounceService,
    IpPoolService, MailAccountService, MailSendService, ManagedDomainService,
    RoleManagementService, SendingDomainService, SendingIpService, SettingService,
    SuppressionService, TenantService, UserManagementService, WebhookService,
};
use smtpilot_domain::{
    AdminBootstrapInput, AdminBootstrapResult, AgsBootstrapRepository, ApiKeyRepository,
    BounceParser, CertbotManager, DkimSigner, DnsInspector, EmailMessageRepository,
    EndpointRegistryRepository, InboundEventRepository, IpPoolRepository, MailAccountRepository,
    MailLogRepository, MailTransport, ManagedDomainRepository, MimeComposer, PasswordHasher,
    PermissionAuthorizer, PermissionRepository, RoleRepository, SendingDomainRepository,
    SendingIpRepository, SettingRepository, SuppressionRepository, TenantRepository,
    TokenAuthenticator, TokenService, UserRepository, WebhookEndpointRepository,
};
use smtpilot_infrastructure::{
    Argon2PasswordHasher, DryRunOrSmtpTransport, Hs256TokenService, JwtTokenAuthenticator,
    PgConnectionConfig, PgStore, RsaDkimSigner, StalwartBounceParser, StalwartMimeComposer,
    SubjectPermissionAuthorizer, SystemCertbotManager, SystemDnsInspector,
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
    pub endpoint_registry: Arc<dyn EndpointRegistryRepository>,
    pub ags_bootstrap: Arc<dyn AgsBootstrapRepository>,
    pub users: Arc<dyn UserRepository>,
    pub roles: Arc<dyn RoleRepository>,
    pub permissions: Arc<dyn PermissionRepository>,
    pub settings: Arc<dyn SettingRepository>,
    pub managed_domains: Arc<dyn ManagedDomainRepository>,
    pub mail_accounts: Arc<dyn MailAccountRepository>,
    pub mail_logs: Arc<dyn MailLogRepository>,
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
            + EndpointRegistryRepository
            + AgsBootstrapRepository
            + UserRepository
            + RoleRepository
            + PermissionRepository
            + SettingRepository
            + ManagedDomainRepository
            + MailAccountRepository
            + MailLogRepository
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
            inbound: store.clone(),
            endpoint_registry: store.clone(),
            ags_bootstrap: store.clone(),
            users: store.clone(),
            roles: store.clone(),
            permissions: store.clone(),
            settings: store.clone(),
            managed_domains: store.clone(),
            mail_accounts: store.clone(),
            mail_logs: store,
        }
    }
}

pub struct Adapters {
    pub dns: Arc<dyn DnsInspector>,
    pub dkim: Arc<dyn DkimSigner>,
    pub composer: Arc<dyn MimeComposer>,
    pub transport: Arc<dyn MailTransport>,
    pub parser: Arc<dyn BounceParser>,
    pub authenticator: Arc<dyn TokenAuthenticator>,
    pub authorizer: Arc<dyn PermissionAuthorizer>,
    pub password_hasher: Arc<dyn PasswordHasher>,
    pub token_service: Arc<dyn TokenService>,
    pub certbot: Arc<dyn CertbotManager>,
}

#[derive(Clone)]
pub struct AppState {
    pub auth: Arc<AuthService>,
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
    pub settings: Arc<SettingService>,
    pub managed_domains: Arc<ManagedDomainService>,
    pub mail_accounts: Arc<MailAccountService>,
    pub mail_send: Arc<MailSendService>,
    pub users_mgmt: Arc<UserManagementService>,
    pub roles_mgmt: Arc<RoleManagementService>,
    pub setting_repo: Arc<dyn SettingRepository>,
    pub endpoint_registry: Arc<dyn EndpointRegistryRepository>,
    pub ags_bootstrap: Arc<dyn AgsBootstrapRepository>,
    pub authenticator: Arc<dyn TokenAuthenticator>,
    pub authorizer: Arc<dyn PermissionAuthorizer>,
    pub password_hasher: Arc<dyn PasswordHasher>,
}

impl AppState {
    pub async fn sync_registered_endpoints(&self) -> Result<(), String> {
        let (endpoints, permissions) =
            crate::registry::build_sync_payload(&crate::registered_endpoints());
        self.endpoint_registry
            .sync_registries(&endpoints, &permissions)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn bootstrap_ags_access(
        &self,
        registries_dir: &Path,
        admin_username: Option<String>,
        admin_email: Option<String>,
        admin_password: Option<String>,
    ) -> Result<Option<AdminBootstrapResult>, String> {
        let roles = crate::registry::load_roles_manifest(registries_dir)?;
        let (super_admin_role_id, _synced_count) = self
            .ags_bootstrap
            .ensure_roles_and_sync_super_admin(&roles, "superAdmin")
            .await
            .map_err(|e| e.to_string())?;

        let has_username = admin_username
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        let has_email = admin_email
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        if !has_username && !has_email {
            tracing::warn!("Skipping admin bootstrap: neither ADMIN_USERNAME nor ADMIN_EMAIL is set.");
            return Ok(None);
        }

        let password = admin_password
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                "ADMIN_PASSWORD is required when ADMIN_USERNAME or ADMIN_EMAIL is set.".to_string()
            })?;

        let password_hash = self
            .password_hasher
            .hash_password(password)
            .map_err(|e| e.to_string())?;

        let result = self
            .ags_bootstrap
            .ensure_admin_user_with_super_admin_access(
                &AdminBootstrapInput {
                    username: admin_username,
                    email: admin_email,
                    password_hash,
                },
                super_admin_role_id,
            )
            .await
            .map_err(|e| e.to_string())?;

        Ok(Some(result))
    }

    pub async fn bootstrap_settings(&self, registries_dir: &Path) -> Result<usize, String> {
        let items = crate::registry::load_settings_manifest(registries_dir)?;
        self.setting_repo
            .seed_ignore_existing(&items)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn build_from_env() -> Result<Self, String> {
        crate::cli::run_extract_registries(None)?;

        let pg_cfg = PgConnectionConfig::from_env().map_err(|e| e.to_string())?;

        PgStore::ensure_database_exists(&pg_cfg.migration_url)
            .await
            .map_err(|e| e.to_string())?;

        if std::env::var("RUN_MIGRATIONS").as_deref() != Ok("false") {
            PgStore::run_migrations_with_config(&pg_cfg)
                .await
                .map_err(|e| e.to_string())?;
        }

        let store = PgStore::connect_with_config(&pg_cfg)
            .await
            .map_err(|e| e.to_string())?;

        if std::env::var("SEED_DEMO_DATA").as_deref() == Ok("true") {
            store
                .seed_demo_data_if_empty()
                .await
                .map_err(|e| e.to_string())?;
        }

        let repos = Repositories::from_store(Arc::new(store));
        let token_service: Arc<dyn TokenService> = Arc::new(Hs256TokenService::from_env());
        let dns: Arc<dyn DnsInspector> = Arc::new(SystemDnsInspector);
        let adapters = Adapters {
            dns: dns.clone(),
            dkim: Arc::new(RsaDkimSigner),
            composer: Arc::new(StalwartMimeComposer),
            transport: Arc::new(DryRunOrSmtpTransport::from_env_with_deps(
                repos.settings.clone(),
                dns,
            )),
            parser: Arc::new(StalwartBounceParser),
            authenticator: Arc::new(JwtTokenAuthenticator::new(
                token_service.clone(),
                repos.users.clone(),
            )),
            authorizer: Arc::new(SubjectPermissionAuthorizer),
            password_hasher: Arc::new(Argon2PasswordHasher),
            token_service,
            certbot: Arc::new(SystemCertbotManager),
        };

        let state = Self::from_parts(repos, adapters);
        state.sync_registered_endpoints().await?;
        state
            .bootstrap_ags_access(
                &crate::registry::default_registries_dir(),
                std::env::var("ADMIN_USERNAME").ok(),
                std::env::var("ADMIN_EMAIL").ok(),
                std::env::var("ADMIN_PASSWORD").ok(),
            )
            .await?;
        state
            .bootstrap_settings(&crate::registry::default_registries_dir())
            .await?;

        Ok(state)
    }

    pub fn from_parts(repos: Repositories, adapters: Adapters) -> Self {
        let auth = Arc::new(AuthService::new(
            repos.users.clone(),
            adapters.password_hasher.clone(),
            adapters.token_service.clone(),
            repos.settings.clone(),
        ));
        let tenants = Arc::new(TenantService::new(repos.tenants.clone()));
        let api_keys = Arc::new(ApiKeyService::new(
            repos.api_keys.clone(),
            repos.tenants.clone(),
        ));
        let ip_pools = Arc::new(IpPoolService::new(repos.ip_pools.clone()));
        let sending_ips = Arc::new(SendingIpService::new(
            repos.sending_ips.clone(),
            repos.ip_pools.clone(),
            adapters.dns.clone(),
        ));
        let sending_domains = Arc::new(SendingDomainService::new(
            repos.sending_domains.clone(),
            repos.tenants.clone(),
            adapters.dkim.clone(),
            adapters.dns.clone(),
        ));
        let settings = Arc::new(SettingService::new(repos.settings.clone()));
        let managed_domains = Arc::new(ManagedDomainService::new(
            repos.managed_domains.clone(),
            repos.settings.clone(),
            adapters.dns,
            adapters.dkim.clone(),
            adapters.certbot,
        ));
        let mail_accounts = Arc::new(MailAccountService::new(
            repos.mail_accounts.clone(),
            repos.managed_domains.clone(),
            repos.settings.clone(),
            adapters.password_hasher.clone(),
        ));
        let mail_send = Arc::new(MailSendService::new(
            repos.mail_logs.clone(),
            repos.mail_accounts.clone(),
            repos.managed_domains.clone(),
            repos.settings.clone(),
            adapters.composer.clone(),
            adapters.dkim.clone(),
            adapters.transport.clone(),
        ));
        let users_mgmt = Arc::new(UserManagementService::new(
            repos.users.clone(),
            repos.roles.clone(),
            repos.permissions.clone(),
            adapters.password_hasher.clone(),
        ));
        let roles_mgmt = Arc::new(RoleManagementService::new(
            repos.roles.clone(),
            repos.permissions.clone(),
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
            auth,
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
            settings,
            managed_domains,
            mail_accounts,
            mail_send,
            users_mgmt,
            roles_mgmt,
            setting_repo: repos.settings,
            endpoint_registry: repos.endpoint_registry,
            ags_bootstrap: repos.ags_bootstrap,
            authenticator: adapters.authenticator,
            authorizer: adapters.authorizer,
            password_hasher: adapters.password_hasher,
        }
    }
}
