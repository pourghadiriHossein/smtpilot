use std::path::Path;
use std::sync::Arc;

use smtpilot_application::{
    AuthService, DashboardService, InboundBounceService, IpPoolService, MailAccountService,
    MailSendService, ManagedDomainService, MediaCleanupService, RoleManagementService,
    SendingIpService, ServerMailService, ServerService, SettingService, SuppressionService,
    UserManagementService, WebhookService,
};
use smtpilot_domain::{
    AdminBootstrapInput, AdminBootstrapResult, AgsBootstrapRepository, BounceParser, CertbotManager,
    CodeRepository, DkimSigner, DnsInspector, EndpointRegistryRepository, InboundEventRepository,
    IpPoolRepository, MailAccountRepository, MailLogRepository, MailTransport,
    ManagedDomainRepository, MediaRepository, MimeComposer, ObjectStorage, PasswordHasher,
    PermissionAuthorizer, PermissionRepository, RoleRepository, SendingIpRepository,
    ServerDomainRepository, ServerMailAccountRepository, ServerMailLogRepository, ServerProbe,
    ServerRepository, SettingRepository, SuppressionRepository, TokenAuthenticator, TokenService,
    UserRepository, WebhookDispatcher, WebhookEndpointRepository,
};
use smtpilot_infrastructure::{
    Argon2PasswordHasher, DryRunOrSmtpTransport, Hs256TokenService, HttpWebhookDispatcher,
    JwtTokenAuthenticator, PgConnectionConfig, PgStore, RsaDkimSigner, S3ObjectStorage,
    StalwartBounceParser, StalwartMimeComposer, SubjectPermissionAuthorizer, SystemCertbotManager,
    SystemDnsInspector, SystemServerProbe,
};

pub struct Repositories {
    pub ip_pools: Arc<dyn IpPoolRepository>,
    pub sending_ips: Arc<dyn SendingIpRepository>,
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
    pub servers: Arc<dyn ServerRepository>,
    pub server_domains: Arc<dyn ServerDomainRepository>,
    pub server_mail_accounts: Arc<dyn ServerMailAccountRepository>,
    pub server_mail_logs: Arc<dyn ServerMailLogRepository>,
    pub media: Arc<dyn MediaRepository>,
    pub codes: Arc<dyn CodeRepository>,
}

impl Repositories {
    pub fn from_store<S>(store: Arc<S>) -> Self
    where
        S: IpPoolRepository
            + SendingIpRepository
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
            + ServerRepository
            + ServerDomainRepository
            + ServerMailAccountRepository
            + ServerMailLogRepository
            + MediaRepository
            + CodeRepository
            + 'static,
    {
        Self {
            ip_pools: store.clone(),
            sending_ips: store.clone(),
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
            mail_logs: store.clone(),
            servers: store.clone(),
            server_domains: store.clone(),
            server_mail_accounts: store.clone(),
            server_mail_logs: store.clone(),
            media: store.clone(),
            codes: store,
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
    pub webhook_dispatcher: Arc<dyn WebhookDispatcher>,
    pub object_storage: Arc<dyn ObjectStorage>,
    pub server_probe: Arc<dyn ServerProbe>,
}

#[derive(Clone)]
pub struct AppState {
    pub auth: Arc<AuthService>,
    pub ip_pools: Arc<IpPoolService>,
    pub sending_ips: Arc<SendingIpService>,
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
    pub server: Arc<ServerService>,
    pub server_mail: Arc<ServerMailService>,
    pub media_cleanup: Arc<MediaCleanupService>,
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
            webhook_dispatcher: Arc::new(HttpWebhookDispatcher::new()),
            object_storage: Arc::new(S3ObjectStorage::new(repos.settings.clone())),
            server_probe: Arc::new(SystemServerProbe::new()),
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
        state
            .server
            .ensure_server_exists()
            .await
            .map_err(|e| e.to_string())?;

        Ok(state)
    }

    pub fn from_parts(repos: Repositories, adapters: Adapters) -> Self {
        let auth = Arc::new(AuthService::new(
            repos.users.clone(),
            adapters.password_hasher.clone(),
            adapters.token_service.clone(),
            repos.settings.clone(),
            repos.servers.clone(),
            repos.codes.clone(),
            repos.server_domains.clone(),
            repos.server_mail_accounts.clone(),
            repos.server_mail_logs.clone(),
            adapters.dkim.clone(),
            adapters.composer.clone(),
            adapters.transport.clone(),
        ));
        let ip_pools = Arc::new(IpPoolService::new(repos.ip_pools.clone()));
        let sending_ips = Arc::new(SendingIpService::new(
            repos.sending_ips.clone(),
            repos.ip_pools.clone(),
            adapters.dns.clone(),
        ));
        let settings = Arc::new(SettingService::new(repos.settings.clone()));
        let managed_domains = Arc::new(ManagedDomainService::new(
            repos.managed_domains.clone(),
            repos.settings.clone(),
            repos.sending_ips.clone(),
            adapters.dns.clone(),
            adapters.dkim.clone(),
            adapters.certbot.clone(),
            adapters.object_storage.clone(),
            repos.servers.clone(),
            repos.server_domains.clone(),
            repos.media.clone(),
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
            repos.suppressions.clone(),
            repos.ip_pools.clone(),
            repos.sending_ips.clone(),
            adapters.composer.clone(),
            adapters.dkim.clone(),
            adapters.transport.clone(),
            adapters.object_storage.clone(),
            repos.servers.clone(),
            repos.media.clone(),
        ));
        let server_mail = Arc::new(ServerMailService::new(
            repos.server_domains.clone(),
            repos.server_mail_accounts.clone(),
            repos.server_mail_logs.clone(),
            repos.servers.clone(),
            repos.sending_ips.clone(),
            repos.ip_pools.clone(),
            repos.settings.clone(),
            adapters.dkim.clone(),
            adapters.dns.clone(),
            adapters.password_hasher.clone(),
            adapters.composer.clone(),
            adapters.transport.clone(),
        ));
        let media_cleanup = Arc::new(MediaCleanupService::new(
            repos.media.clone(),
            adapters.object_storage.clone(),
        ));
        let server = Arc::new(ServerService::new(
            repos.servers.clone(),
            repos.users.clone(),
            repos.roles.clone(),
            repos.ags_bootstrap.clone(),
            adapters.password_hasher.clone(),
            server_mail.clone(),
            adapters.certbot,
            adapters.dns,
            adapters.server_probe,
            repos.settings.clone(),
            adapters.object_storage,
            auth.clone(),
            repos.ip_pools.clone(),
            repos.sending_ips.clone(),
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
        let suppressions = Arc::new(SuppressionService::new(repos.suppressions.clone()));
        let webhooks = Arc::new(WebhookService::new(repos.webhooks.clone()));
        let inbound = Arc::new(InboundBounceService::new(
            repos.inbound.clone(),
            repos.suppressions.clone(),
            adapters.parser,
            repos.webhooks.clone(),
            adapters.webhook_dispatcher,
        ));
        let dashboard = Arc::new(DashboardService::new(
            repos.users,
            repos.sending_ips,
            repos.managed_domains,
            repos.mail_logs,
            repos.suppressions,
            repos.inbound,
        ));

        Self {
            auth,
            ip_pools,
            sending_ips,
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
            server,
            server_mail,
            media_cleanup,
            setting_repo: repos.settings,
            endpoint_registry: repos.endpoint_registry,
            ags_bootstrap: repos.ags_bootstrap,
            authenticator: adapters.authenticator,
            authorizer: adapters.authorizer,
            password_hasher: adapters.password_hasher,
        }
    }
}
