use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::entities::{
    AdminBootstrapInput, AdminBootstrapResult, Code, DomainDnsRecord, EndpointSyncItem,
    EndpointWithPermissions, InboundEvent, IpPool, MailAccount, MailAccountPiloBalance, MailLog,
    ManagedDomain, Media, Notification, PermissionRecord, PermissionSyncItem, PiloTransaction,
    PiloWallet, QueueJob, Role, RoleSyncItem, SendingIp, Server, ServerDomain,
    ServerDomainDnsRecord, ServerMailAccount, ServerMailLog, Setting, SettingSeedItem, Suppression,
    User, UserProfile, Wallet, WalletTransaction, WebhookEndpoint,
};
use crate::enums::{CodePurpose, JobStatus, SettingCategory};
use crate::error::AppError;
use crate::pagination::TrashFilter;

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
    async fn save(&self, ip: SendingIp) -> Result<SendingIp, AppError>;
}

#[async_trait]
pub trait SuppressionRepository: Send + Sync {
    async fn list(&self, trash: TrashFilter) -> Result<Vec<Suppression>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Suppression>, AppError>;
    async fn is_suppressed(&self, email: &str) -> Result<bool, AppError>;
    async fn save(&self, suppression: Suppression) -> Result<Suppression, AppError>;
}

#[async_trait]
pub trait WebhookEndpointRepository: Send + Sync {
    async fn list(&self, trash: TrashFilter) -> Result<Vec<WebhookEndpoint>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<WebhookEndpoint>, AppError>;
    async fn save(&self, endpoint: WebhookEndpoint) -> Result<WebhookEndpoint, AppError>;
}

#[async_trait]
pub trait InboundEventRepository: Send + Sync {
    async fn list(&self, trash: TrashFilter) -> Result<Vec<InboundEvent>, AppError>;
    async fn save(&self, event: InboundEvent) -> Result<InboundEvent, AppError>;
}

#[async_trait]
pub trait EndpointRegistryRepository: Send + Sync {
    async fn sync_registries(
        &self,
        endpoints: &[EndpointSyncItem],
        permissions: &[PermissionSyncItem],
    ) -> Result<(), AppError>;
    async fn list_endpoints_with_permissions(&self) -> Result<Vec<EndpointWithPermissions>, AppError>;
}

#[async_trait]
pub trait AgsBootstrapRepository: Send + Sync {
    async fn ensure_roles_and_sync_super_admin(
        &self,
        roles: &[RoleSyncItem],
        super_admin_key: &str,
    ) -> Result<(Uuid, usize), AppError>;

    async fn ensure_admin_user_with_super_admin_access(
        &self,
        input: &AdminBootstrapInput,
        super_admin_role_id: Uuid,
    ) -> Result<AdminBootstrapResult, AppError>;
}

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn list_users(&self, trash: TrashFilter) -> Result<Vec<User>, AppError>;
    async fn find_active_by_identifier(&self, identifier: &str) -> Result<Option<User>, AppError>;
    async fn find_active_by_id(&self, id: Uuid) -> Result<Option<User>, AppError>;
    async fn save_user(&self, user: User) -> Result<User, AppError>;
    async fn create_user_with_role(&self, user: User, role_key: &str) -> Result<User, AppError>;
    async fn get_user_direct_permissions(&self, user_id: Uuid) -> Result<Vec<String>, AppError>;
    async fn get_user_roles_and_permissions(
        &self,
        user_id: Uuid,
    ) -> Result<(Vec<String>, Vec<String>), AppError>;
    async fn sync_user_roles(
        &self,
        user_id: Uuid,
        role_keys: &[String],
    ) -> Result<Vec<String>, AppError>;
    async fn sync_user_permissions(
        &self,
        user_id: Uuid,
        permission_keys: &[String],
    ) -> Result<Vec<String>, AppError>;
}

#[async_trait]
pub trait RoleRepository: Send + Sync {
    async fn list_roles(&self, trash: TrashFilter) -> Result<Vec<Role>, AppError>;
    async fn find_role_by_id(&self, id: Uuid) -> Result<Option<Role>, AppError>;
    async fn find_active_role_by_key(&self, key: &str) -> Result<Option<Role>, AppError>;
    async fn save_role(&self, role: Role) -> Result<Role, AppError>;
    async fn get_role_permissions(&self, role_id: Uuid) -> Result<Vec<String>, AppError>;
    async fn sync_role_permissions(
        &self,
        role_id: Uuid,
        permission_keys: &[String],
    ) -> Result<Vec<String>, AppError>;
}

#[async_trait]
pub trait PermissionRepository: Send + Sync {
    async fn list_permissions(
        &self,
        trash: TrashFilter,
    ) -> Result<Vec<PermissionRecord>, AppError>;
}

#[async_trait]
pub trait SettingRepository: Send + Sync {
    async fn list(
        &self,
        category: Option<SettingCategory>,
        trash: TrashFilter,
    ) -> Result<Vec<Setting>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Setting>, AppError>;
    async fn find_active_by_key(&self, key: &str) -> Result<Option<Setting>, AppError>;
    async fn save(&self, setting: Setting) -> Result<Setting, AppError>;
    async fn seed_ignore_existing(&self, items: &[SettingSeedItem]) -> Result<usize, AppError>;
}

#[async_trait]
pub trait ManagedDomainRepository: Send + Sync {
    async fn list_domains(
        &self,
        user_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ManagedDomain>, AppError>;
    async fn find_domain_by_id(&self, id: Uuid) -> Result<Option<ManagedDomain>, AppError>;
    async fn find_active_domain_by_name(
        &self,
        domain: &str,
    ) -> Result<Option<ManagedDomain>, AppError>;
    async fn save_domain(&self, domain: ManagedDomain) -> Result<ManagedDomain, AppError>;
    async fn list_dns_records(
        &self,
        domain_id: Uuid,
        trash: TrashFilter,
    ) -> Result<Vec<DomainDnsRecord>, AppError>;
    async fn replace_dns_records(
        &self,
        domain_id: Uuid,
        records: Vec<DomainDnsRecord>,
    ) -> Result<Vec<DomainDnsRecord>, AppError>;
}

#[async_trait]
pub trait MailAccountRepository: Send + Sync {
    async fn list(
        &self,
        user_id: Option<Uuid>,
        domain_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<MailAccount>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<MailAccount>, AppError>;
    async fn find_active_by_email(&self, email: &str) -> Result<Option<MailAccount>, AppError>;
    async fn save(&self, account: MailAccount) -> Result<MailAccount, AppError>;
    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError>;
}

#[async_trait]
pub trait MailLogRepository: Send + Sync {
    async fn list(
        &self,
        user_id: Option<Uuid>,
        mail_account_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<MailLog>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<MailLog>, AppError>;
    async fn count_sent_today(&self, mail_account_id: Uuid) -> Result<i64, AppError>;
    async fn save(&self, log: MailLog) -> Result<MailLog, AppError>;
    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError>;
}

#[async_trait]
pub trait ServerRepository: Send + Sync {
    async fn get_active(&self) -> Result<Option<Server>, AppError>;
    async fn save(&self, server: Server) -> Result<Server, AppError>;
}

#[async_trait]
pub trait ServerDomainRepository: Send + Sync {
    async fn get_active(&self) -> Result<Option<ServerDomain>, AppError>;
    async fn find_active_by_name(&self, domain: &str) -> Result<Option<ServerDomain>, AppError>;
    async fn save_domain(&self, domain: ServerDomain) -> Result<ServerDomain, AppError>;
    async fn list_dns_records(
        &self,
        server_domain_id: Uuid,
        trash: TrashFilter,
    ) -> Result<Vec<ServerDomainDnsRecord>, AppError>;
    async fn replace_dns_records(
        &self,
        server_domain_id: Uuid,
        records: Vec<ServerDomainDnsRecord>,
    ) -> Result<Vec<ServerDomainDnsRecord>, AppError>;
    async fn save_dns_record(
        &self,
        record: ServerDomainDnsRecord,
    ) -> Result<ServerDomainDnsRecord, AppError>;
}

#[async_trait]
pub trait ServerMailAccountRepository: Send + Sync {
    async fn list(
        &self,
        server_domain_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ServerMailAccount>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ServerMailAccount>, AppError>;
    async fn find_active_by_email(&self, email: &str) -> Result<Option<ServerMailAccount>, AppError>;
    async fn save(&self, account: ServerMailAccount) -> Result<ServerMailAccount, AppError>;
    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError>;
}

#[async_trait]
pub trait ServerMailLogRepository: Send + Sync {
    async fn list(
        &self,
        server_mail_account_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ServerMailLog>, AppError>;
    async fn count_sent_today(&self, server_mail_account_id: Uuid) -> Result<i64, AppError>;
    async fn save(&self, log: ServerMailLog) -> Result<ServerMailLog, AppError>;
}

#[async_trait]
pub trait MediaRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Media>, AppError>;
    async fn list_active(&self) -> Result<Vec<Media>, AppError>;
    async fn list_active_by_user(&self, user_id: Uuid) -> Result<Vec<Media>, AppError>;
    async fn save(&self, media: Media) -> Result<Media, AppError>;
    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError>;
    async fn soft_delete_by_mail_log_id(&self, mail_log_id: Uuid) -> Result<u64, AppError>;
    async fn soft_delete_billable_by_user(&self, user_id: Uuid) -> Result<u64, AppError>;
    async fn list_soft_deleted(&self) -> Result<Vec<Media>, AppError>;
    async fn hard_delete(&self, id: Uuid) -> Result<bool, AppError>;
}

#[async_trait]
pub trait UserProfileRepository: Send + Sync {
    async fn find_by_user_id(&self, user_id: Uuid) -> Result<Option<UserProfile>, AppError>;
    async fn save(&self, profile: UserProfile) -> Result<UserProfile, AppError>;
}

#[async_trait]
pub trait NotificationRepository: Send + Sync {
    async fn list_for_user(
        &self,
        user_id: Option<Uuid>,
        unread_only: bool,
        trash: TrashFilter,
    ) -> Result<Vec<Notification>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Notification>, AppError>;
    async fn save(&self, notification: Notification) -> Result<Notification, AppError>;
    async fn mark_all_read(&self, user_id: Uuid) -> Result<u64, AppError>;
    async fn count_unread(&self, user_id: Uuid) -> Result<i64, AppError>;
}

#[async_trait]
pub trait JobQueueRepository: Send + Sync {
    async fn enqueue(&self, job: QueueJob) -> Result<QueueJob, AppError>;
    async fn claim_next(&self, queue: &str, worker_id: &str) -> Result<Option<QueueJob>, AppError>;
    async fn mark_completed(&self, id: Uuid) -> Result<(), AppError>;
    async fn mark_failed(
        &self,
        id: Uuid,
        error: &str,
        retry_at: Option<DateTime<Utc>>,
    ) -> Result<(), AppError>;
    async fn list(
        &self,
        queue: Option<&str>,
        status: Option<JobStatus>,
    ) -> Result<Vec<QueueJob>, AppError>;
}

#[async_trait]
pub trait CodeRepository: Send + Sync {
    async fn find_active_valid(
        &self,
        destination: &str,
        purpose: CodePurpose,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<Option<Code>, AppError>;
    async fn find_matching_valid(
        &self,
        destination: &str,
        purpose: CodePurpose,
        value: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<Option<Code>, AppError>;
    async fn save(&self, code: Code) -> Result<Code, AppError>;
}

#[async_trait]
pub trait WalletRepository: Send + Sync {
    async fn find_by_user_id(&self, user_id: Uuid) -> Result<Option<Wallet>, AppError>;
    async fn list_all(&self) -> Result<Vec<Wallet>, AppError>;
    async fn save(&self, wallet: Wallet) -> Result<Wallet, AppError>;
    async fn find_tx_by_idempotency_key(
        &self,
        key: &str,
    ) -> Result<Option<WalletTransaction>, AppError>;
    async fn save_tx(&self, tx: WalletTransaction) -> Result<WalletTransaction, AppError>;
    async fn list_txs(
        &self,
        user_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<WalletTransaction>, AppError>;
}

#[async_trait]
pub trait PiloRepository: Send + Sync {
    async fn find_central_by_user_id(&self, user_id: Uuid) -> Result<Option<PiloWallet>, AppError>;
    async fn list_all_central(&self) -> Result<Vec<PiloWallet>, AppError>;
    async fn save_central(&self, wallet: PiloWallet) -> Result<PiloWallet, AppError>;
    async fn find_account_balance(
        &self,
        mail_account_id: Uuid,
    ) -> Result<Option<MailAccountPiloBalance>, AppError>;
    async fn list_account_balances(
        &self,
        user_id: Option<Uuid>,
    ) -> Result<Vec<MailAccountPiloBalance>, AppError>;
    async fn save_account_balance(
        &self,
        balance: MailAccountPiloBalance,
    ) -> Result<MailAccountPiloBalance, AppError>;
    async fn save_tx(&self, tx: PiloTransaction) -> Result<PiloTransaction, AppError>;
    async fn find_tx_by_id(&self, id: Uuid) -> Result<Option<PiloTransaction>, AppError>;
    async fn list_txs(
        &self,
        user_id: Option<Uuid>,
        mail_account_id: Option<Uuid>,
    ) -> Result<Vec<PiloTransaction>, AppError>;
    async fn list_stale_held_txs(
        &self,
        older_than: DateTime<Utc>,
    ) -> Result<Vec<PiloTransaction>, AppError>;
}
