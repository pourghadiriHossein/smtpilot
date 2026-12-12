use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

use smtpilot_domain::{
    AdminBootstrapInput, AdminBootstrapResult, AgsBootstrapRepository, AppError, Code, CodePurpose,
    CodeRepository, CodeStatus, DomainDnsRecord, EndpointRecord, EndpointRegistryRepository,
    EndpointSyncItem, EndpointWithPermissions, InboundEvent, InboundEventRepository, IpPool,
    IpPoolRepository, JobQueueRepository, JobStatus, Language, MailAccount, MailAccountPiloBalance,
    MailAccountRepository, MailLog, MailLogRepository, MailLogStatus, ManagedDomain,
    ManagedDomainRepository, Media, MediaRepository, Notification, NotificationRepository,
    PermissionRecord, PermissionRepository, PermissionSyncItem, PiloRepository, PiloTransaction,
    PiloTransactionStatus, PiloWallet, QueueJob, Role, RoleRepository, RoleSyncItem, SendingIp,
    SendingIpRepository, Server, ServerDomain, ServerDomainDnsRecord, ServerDomainRepository,
    ServerMailAccount, ServerMailAccountRepository, ServerMailLog, ServerMailLogRepository,
    ServerRepository, Setting, SettingCategory, SettingRepository, SettingSeedItem, Suppression,
    SuppressionRepository, TrashFilter, User, UserProfile, UserProfileRepository, UserRepository,
    UserStatus, Wallet, WalletRepository, WalletTransaction, WebhookEndpoint,
    WebhookEndpointRepository,
};

use crate::demo_seed::build_demo_dataset;

#[derive(Default)]
struct StoreData {
    ip_pools: HashMap<Uuid, IpPool>,
    sending_ips: HashMap<Uuid, SendingIp>,
    suppressions: HashMap<Uuid, Suppression>,
    webhooks: HashMap<Uuid, WebhookEndpoint>,
    inbound_events: HashMap<Uuid, InboundEvent>,
    endpoints: HashMap<(String, String), EndpointRecord>,
    permissions: HashMap<String, PermissionRecord>,
    endpoint_permissions: HashMap<Uuid, Vec<Uuid>>,
    roles: HashMap<String, Role>,
    users: HashMap<Uuid, User>,
    permission_role: HashMap<Uuid, Vec<Uuid>>,
    role_user: HashMap<Uuid, Vec<Uuid>>,
    permission_user: HashMap<Uuid, Vec<Uuid>>,
    settings: HashMap<Uuid, Setting>,
    managed_domains: HashMap<Uuid, ManagedDomain>,
    domain_dns_records: HashMap<Uuid, DomainDnsRecord>,
    mail_accounts: HashMap<Uuid, MailAccount>,
    mail_logs: HashMap<Uuid, MailLog>,
    server: Option<Server>,
    server_domains: HashMap<Uuid, ServerDomain>,
    server_domain_dns_records: HashMap<Uuid, ServerDomainDnsRecord>,
    server_mail_accounts: HashMap<Uuid, ServerMailAccount>,
    server_mail_logs: HashMap<Uuid, ServerMailLog>,
    media: HashMap<Uuid, Media>,
    codes: HashMap<Uuid, Code>,
    profiles: HashMap<Uuid, UserProfile>,
    notifications: HashMap<Uuid, Notification>,
    jobs: HashMap<Uuid, QueueJob>,
    wallets: HashMap<Uuid, Wallet>,
    wallet_transactions: HashMap<Uuid, WalletTransaction>,
    pilo_wallets: HashMap<Uuid, PiloWallet>,
    mail_account_pilo_balances: HashMap<Uuid, MailAccountPiloBalance>,
    pilo_transactions: HashMap<Uuid, PiloTransaction>,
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
        for pool in dataset.ip_pools {
            data.ip_pools.insert(pool.id, pool);
        }
        for ip in dataset.sending_ips {
            data.sending_ips.insert(ip.id, ip);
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

    async fn save(&self, ip: SendingIp) -> Result<SendingIp, AppError> {
        self.inner.write().await.sending_ips.insert(ip.id, ip.clone());
        Ok(ip)
    }
}

#[async_trait]
impl SuppressionRepository for InMemoryStore {
    async fn list(&self, trash: TrashFilter) -> Result<Vec<Suppression>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<Suppression> = guard
            .suppressions
            .values()
            .filter(|s| trash.matches(s.deleted_at.is_some()))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Suppression>, AppError> {
        Ok(self.inner.read().await.suppressions.get(&id).cloned())
    }

    async fn is_suppressed(&self, email: &str) -> Result<bool, AppError> {
        let normalized = email.trim().to_lowercase();
        Ok(self
            .inner
            .read()
            .await
            .suppressions
            .values()
            .any(|s| s.deleted_at.is_none() && s.email.eq_ignore_ascii_case(&normalized)))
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
    async fn list(&self, trash: TrashFilter) -> Result<Vec<WebhookEndpoint>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<WebhookEndpoint> = guard
            .webhooks
            .values()
            .filter(|w| trash.matches(w.deleted_at.is_some()))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<WebhookEndpoint>, AppError> {
        Ok(self.inner.read().await.webhooks.get(&id).cloned())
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
    async fn list(&self, trash: TrashFilter) -> Result<Vec<InboundEvent>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<InboundEvent> = guard
            .inbound_events
            .values()
            .filter(|e| trash.matches(e.deleted_at.is_some()))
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

#[async_trait]
impl EndpointRegistryRepository for InMemoryStore {
    async fn sync_registries(
        &self,
        endpoints: &[EndpointSyncItem],
        permissions: &[PermissionSyncItem],
    ) -> Result<(), AppError> {
        let mut guard = self.inner.write().await;
        let now = Utc::now();

        let mut endpoint_ids: HashMap<(String, String), Uuid> = HashMap::new();
        for ep in endpoints {
            let key = (ep.method.clone(), ep.path.clone());
            let id = if let Some(existing) = guard
                .endpoints
                .get_mut(&key)
                .filter(|e| e.deleted_at.is_none())
            {
                existing.service = ep.service;
                existing.need_authentication = ep.need_authentication;
                existing.need_authorization = ep.need_authorization;
                existing.updated_at = now;
                existing.id
            } else {
                let id = Uuid::new_v4();
                guard.endpoints.insert(
                    key.clone(),
                    EndpointRecord {
                        id,
                        method: ep.method.clone(),
                        service: ep.service,
                        path: ep.path.clone(),
                        need_authentication: ep.need_authentication,
                        need_authorization: ep.need_authorization,
                        created_at: now,
                        updated_at: now,
                        deleted_at: None,
                    },
                );
                id
            };
            endpoint_ids.insert(key, id);
        }

        let mut permission_ids: HashMap<String, Uuid> = HashMap::new();
        for perm in permissions {
            let id = if let Some(existing) = guard
                .permissions
                .get_mut(&perm.key)
                .filter(|p| p.deleted_at.is_none())
            {
                existing.title = perm.title.clone();
                existing.updated_at = now;
                existing.id
            } else {
                let id = Uuid::new_v4();
                guard.permissions.insert(
                    perm.key.clone(),
                    PermissionRecord {
                        id,
                        key: perm.key.clone(),
                        title: perm.title.clone(),
                        created_at: now,
                        updated_at: now,
                        deleted_at: None,
                    },
                );
                id
            };
            permission_ids.insert(perm.key.clone(), id);
        }

        guard.endpoint_permissions.clear();
        for ep in endpoints {
            let Some(&endpoint_id) = endpoint_ids.get(&(ep.method.clone(), ep.path.clone())) else {
                continue;
            };
            let mut perm_ids = Vec::new();
            for perm_key in &ep.permission_keys {
                let Some(&perm_id) = permission_ids.get(perm_key) else {
                    return Err(AppError::Internal(format!(
                        "Permission '{}' missing during endpoint_permission sync.",
                        perm_key
                    )));
                };
                if !perm_ids.contains(&perm_id) {
                    perm_ids.push(perm_id);
                }
            }
            guard.endpoint_permissions.insert(endpoint_id, perm_ids);
        }

        Ok(())
    }

    async fn list_endpoints_with_permissions(
        &self,
    ) -> Result<Vec<EndpointWithPermissions>, AppError> {
        let guard = self.inner.read().await;
        let id_to_key: HashMap<Uuid, String> = guard
            .permissions
            .values()
            .filter(|p| p.deleted_at.is_none())
            .map(|p| (p.id, p.key.clone()))
            .collect();

        let mut endpoints: Vec<EndpointRecord> = guard
            .endpoints
            .values()
            .filter(|e| e.deleted_at.is_none())
            .cloned()
            .collect();
        endpoints.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)));

        Ok(endpoints
            .into_iter()
            .map(|endpoint| {
                let mut perms: Vec<String> = guard
                    .endpoint_permissions
                    .get(&endpoint.id)
                    .map(|ids| {
                        ids.iter()
                            .filter_map(|id| id_to_key.get(id).cloned())
                            .collect()
                    })
                    .unwrap_or_default();
                perms.sort();
                EndpointWithPermissions {
                    endpoint,
                    permissions: perms,
                }
            })
            .collect())
    }
}

#[async_trait]
impl AgsBootstrapRepository for InMemoryStore {
    async fn ensure_roles_and_sync_super_admin(
        &self,
        roles: &[RoleSyncItem],
        super_admin_key: &str,
    ) -> Result<(Uuid, usize), AppError> {
        let mut guard = self.inner.write().await;
        let now = Utc::now();

        let mut role_ids: HashMap<String, Uuid> = HashMap::new();
        for role in roles {
            let id = if let Some(existing) = guard
                .roles
                .get_mut(&role.key)
                .filter(|r| r.deleted_at.is_none())
            {
                existing.title = role.title.clone();
                existing.updated_at = now;
                existing.id
            } else {
                let id = Uuid::new_v4();
                guard.roles.insert(
                    role.key.clone(),
                    Role {
                        id,
                        key: role.key.clone(),
                        title: role.title.clone(),
                        created_at: now,
                        updated_at: now,
                        deleted_at: None,
                    },
                );
                id
            };
            role_ids.insert(role.key.clone(), id);
        }

        let super_admin_role_id = role_ids.get(super_admin_key).copied().ok_or_else(|| {
            AppError::Internal(format!(
                "Role '{}' was not found in role.json manifest.",
                super_admin_key
            ))
        })?;

        let all_perm_ids: Vec<Uuid> = guard
            .permissions
            .values()
            .filter(|p| p.deleted_at.is_none())
            .map(|p| p.id)
            .collect();
        let count = all_perm_ids.len();
        guard
            .permission_role
            .insert(super_admin_role_id, all_perm_ids);

        Ok((super_admin_role_id, count))
    }

    async fn ensure_admin_user_with_super_admin_access(
        &self,
        input: &AdminBootstrapInput,
        super_admin_role_id: Uuid,
    ) -> Result<AdminBootstrapResult, AppError> {
        let username = input
            .username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);
        let email = input
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);

        if username.is_none() && email.is_none() {
            return Err(AppError::validation_single(
                "admin",
                "Either ADMIN_USERNAME or ADMIN_EMAIL must be provided.",
            ));
        }

        let mut guard = self.inner.write().await;
        let now = Utc::now();

        let existing_id = guard
            .users
            .values()
            .find(|u| {
                u.deleted_at.is_none()
                    && (username
                        .as_deref()
                        .is_some_and(|un| u.username.as_deref() == Some(un))
                        || email
                            .as_deref()
                            .is_some_and(|em| u.email.as_deref() == Some(em)))
            })
            .map(|u| u.id);

        let (user_id, created) = if let Some(id) = existing_id {
            (id, false)
        } else {
            let effective_username = username.or_else(|| email.clone());
            let id = Uuid::new_v4();
            guard.users.insert(
                id,
                User {
                    id,
                    username: effective_username,
                    email,
                    country_code: None,
                    phone: None,
                    password: input.password_hash.clone(),
                    status: UserStatus::Active,
                    preferred_language: Language::Fa,
                    notify_pricing_changes: true,
                    email_verify_at: None,
                    phone_verify_at: None,
                    created_at: now,
                    updated_at: now,
                    deleted_at: None,
                },
            );
            (id, true)
        };

        let user_roles = guard.role_user.entry(user_id).or_default();
        if !user_roles.contains(&super_admin_role_id) {
            user_roles.push(super_admin_role_id);
        }

        let role_perms = guard
            .permission_role
            .get(&super_admin_role_id)
            .cloned()
            .unwrap_or_default();
        let count = role_perms.len();
        guard.permission_user.insert(user_id, role_perms);

        Ok(AdminBootstrapResult {
            user_id,
            created,
            assigned_permissions_count: count,
        })
    }
}

#[async_trait]
impl UserRepository for InMemoryStore {
    async fn list_users(&self, trash: TrashFilter) -> Result<Vec<User>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<User> = guard
            .users
            .values()
            .filter(|u| match trash {
                TrashFilter::ActiveOnly => u.deleted_at.is_none(),
                TrashFilter::TrashOnly => u.deleted_at.is_some(),
                TrashFilter::All => true,
            })
            .cloned()
            .collect();
        items.sort_by_key(|u| std::cmp::Reverse(u.created_at));
        Ok(items)
    }

    async fn find_active_by_identifier(&self, identifier: &str) -> Result<Option<User>, AppError> {
        let trimmed = identifier.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        let guard = self.inner.read().await;
        Ok(guard
            .users
            .values()
            .find(|u| {
                u.deleted_at.is_none()
                    && (u
                        .username
                        .as_deref()
                        .is_some_and(|un| un.eq_ignore_ascii_case(trimmed))
                        || u.email
                            .as_deref()
                            .is_some_and(|em| em.eq_ignore_ascii_case(trimmed)))
            })
            .cloned())
    }

    async fn find_active_by_id(&self, id: Uuid) -> Result<Option<User>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .users
            .get(&id)
            .filter(|u| u.deleted_at.is_none())
            .cloned())
    }

    async fn save_user(&self, mut user: User) -> Result<User, AppError> {
        user.username = user.username.map(|u| u.trim().to_lowercase());
        user.email = user.email.map(|e| e.trim().to_lowercase());
        let mut guard = self.inner.write().await;
        guard.users.insert(user.id, user.clone());
        Ok(user)
    }

    async fn create_user_with_role(&self, mut user: User, role_key: &str) -> Result<User, AppError> {
        user.username = user.username.map(|u| u.trim().to_lowercase());
        user.email = user.email.map(|e| e.trim().to_lowercase());
        let mut guard = self.inner.write().await;
        guard.users.insert(user.id, user.clone());

        let role_id = guard
            .roles
            .get(role_key)
            .filter(|r| r.deleted_at.is_none())
            .map(|r| r.id);

        if let Some(rid) = role_id {
            let user_roles = guard.role_user.entry(user.id).or_default();
            if !user_roles.contains(&rid) {
                user_roles.push(rid);
            }
            let role_perms = guard.permission_role.get(&rid).cloned().unwrap_or_default();
            let user_perms = guard.permission_user.entry(user.id).or_default();
            for pid in role_perms {
                if !user_perms.contains(&pid) {
                    user_perms.push(pid);
                }
            }
        }

        Ok(user)
    }

    async fn get_user_roles_and_permissions(
        &self,
        user_id: Uuid,
    ) -> Result<(Vec<String>, Vec<String>), AppError> {
        let guard = self.inner.read().await;
        let role_id_to_key: HashMap<Uuid, String> = guard
            .roles
            .values()
            .filter(|r| r.deleted_at.is_none())
            .map(|r| (r.id, r.key.clone()))
            .collect();
        let perm_id_to_key: HashMap<Uuid, String> = guard
            .permissions
            .values()
            .filter(|p| p.deleted_at.is_none())
            .map(|p| (p.id, p.key.clone()))
            .collect();

        let user_role_ids = guard.role_user.get(&user_id).cloned().unwrap_or_default();
        let mut roles: Vec<String> = user_role_ids
            .iter()
            .filter_map(|rid| role_id_to_key.get(rid).cloned())
            .collect();
        roles.sort();
        roles.dedup();

        let mut perm_ids: Vec<Uuid> = guard
            .permission_user
            .get(&user_id)
            .cloned()
            .unwrap_or_default();
        for rid in &user_role_ids {
            if role_id_to_key.contains_key(rid) {
                if let Some(rps) = guard.permission_role.get(rid) {
                    perm_ids.extend(rps.iter().copied());
                }
            }
        }

        let mut permissions: Vec<String> = perm_ids
            .iter()
            .filter_map(|pid| perm_id_to_key.get(pid).cloned())
            .collect();
        permissions.sort();
        permissions.dedup();

        Ok((roles, permissions))
    }

    async fn get_user_direct_permissions(&self, user_id: Uuid) -> Result<Vec<String>, AppError> {
        let guard = self.inner.read().await;
        let perm_id_to_key: HashMap<Uuid, String> = guard
            .permissions
            .values()
            .filter(|p| p.deleted_at.is_none())
            .map(|p| (p.id, p.key.clone()))
            .collect();
        let mut keys: Vec<String> = guard
            .permission_user
            .get(&user_id)
            .into_iter()
            .flatten()
            .filter_map(|pid| perm_id_to_key.get(pid).cloned())
            .collect();
        keys.sort();
        keys.dedup();
        Ok(keys)
    }

    async fn sync_user_roles(
        &self,
        user_id: Uuid,
        role_keys: &[String],
    ) -> Result<Vec<String>, AppError> {
        let mut guard = self.inner.write().await;
        let mut role_ids = Vec::new();
        let mut assigned_keys = Vec::new();
        for role in guard.roles.values().filter(|r| r.deleted_at.is_none()) {
            if role_keys.iter().any(|k| k == &role.key) {
                role_ids.push(role.id);
                assigned_keys.push(role.key.clone());
            }
        }
        guard.role_user.insert(user_id, role_ids);
        assigned_keys.sort();
        assigned_keys.dedup();
        Ok(assigned_keys)
    }

    async fn sync_user_permissions(
        &self,
        user_id: Uuid,
        permission_keys: &[String],
    ) -> Result<Vec<String>, AppError> {
        let mut guard = self.inner.write().await;
        let mut perm_ids = Vec::new();
        let mut assigned_keys = Vec::new();
        for perm in guard.permissions.values().filter(|p| p.deleted_at.is_none()) {
            if permission_keys.iter().any(|k| k == &perm.key) {
                perm_ids.push(perm.id);
                assigned_keys.push(perm.key.clone());
            }
        }
        guard.permission_user.insert(user_id, perm_ids);
        assigned_keys.sort();
        assigned_keys.dedup();
        Ok(assigned_keys)
    }
}

#[async_trait]
impl RoleRepository for InMemoryStore {
    async fn list_roles(&self, trash: TrashFilter) -> Result<Vec<Role>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<Role> = guard
            .roles
            .values()
            .filter(|r| match trash {
                TrashFilter::ActiveOnly => r.deleted_at.is_none(),
                TrashFilter::TrashOnly => r.deleted_at.is_some(),
                TrashFilter::All => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(items)
    }

    async fn find_role_by_id(&self, id: Uuid) -> Result<Option<Role>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .roles
            .values()
            .find(|r| r.id == id && r.deleted_at.is_none())
            .cloned())
    }

    async fn find_active_role_by_key(&self, key: &str) -> Result<Option<Role>, AppError> {
        let trimmed = key.trim();
        let guard = self.inner.read().await;
        Ok(guard
            .roles
            .values()
            .find(|r| r.deleted_at.is_none() && r.key == trimmed)
            .cloned())
    }

    async fn save_role(&self, mut role: Role) -> Result<Role, AppError> {
        role.key = role.key.trim().to_string();
        role.title = role.title.trim().to_string();
        let mut guard = self.inner.write().await;
        guard.roles.retain(|_, existing| existing.id != role.id);
        guard.roles.insert(role.key.clone(), role.clone());
        Ok(role)
    }

    async fn get_role_permissions(&self, role_id: Uuid) -> Result<Vec<String>, AppError> {
        let guard = self.inner.read().await;
        let perm_id_to_key: HashMap<Uuid, String> = guard
            .permissions
            .values()
            .filter(|p| p.deleted_at.is_none())
            .map(|p| (p.id, p.key.clone()))
            .collect();
        let mut keys: Vec<String> = guard
            .permission_role
            .get(&role_id)
            .into_iter()
            .flatten()
            .filter_map(|pid| perm_id_to_key.get(pid).cloned())
            .collect();
        keys.sort();
        keys.dedup();
        Ok(keys)
    }

    async fn sync_role_permissions(
        &self,
        role_id: Uuid,
        permission_keys: &[String],
    ) -> Result<Vec<String>, AppError> {
        let mut guard = self.inner.write().await;
        let mut perm_ids = Vec::new();
        let mut assigned_keys = Vec::new();
        for perm in guard.permissions.values().filter(|p| p.deleted_at.is_none()) {
            if permission_keys.iter().any(|k| k == &perm.key) {
                perm_ids.push(perm.id);
                assigned_keys.push(perm.key.clone());
            }
        }
        guard.permission_role.insert(role_id, perm_ids);
        assigned_keys.sort();
        assigned_keys.dedup();
        Ok(assigned_keys)
    }
}

#[async_trait]
impl PermissionRepository for InMemoryStore {
    async fn list_permissions(
        &self,
        trash: TrashFilter,
    ) -> Result<Vec<PermissionRecord>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<PermissionRecord> = guard
            .permissions
            .values()
            .filter(|p| match trash {
                TrashFilter::ActiveOnly => p.deleted_at.is_none(),
                TrashFilter::TrashOnly => p.deleted_at.is_some(),
                TrashFilter::All => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(items)
    }
}

#[async_trait]
impl SettingRepository for InMemoryStore {
    async fn list(
        &self,
        category: Option<SettingCategory>,
        trash: TrashFilter,
    ) -> Result<Vec<Setting>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<Setting> = guard
            .settings
            .values()
            .filter(|s| match trash {
                TrashFilter::ActiveOnly => s.deleted_at.is_none(),
                TrashFilter::TrashOnly => s.deleted_at.is_some(),
                TrashFilter::All => true,
            })
            .filter(|s| category.is_none_or(|cat| s.category == cat))
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            a.category
                .as_str()
                .cmp(b.category.as_str())
                .then_with(|| a.key.cmp(&b.key))
        });
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Setting>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .settings
            .get(&id)
            .filter(|s| s.deleted_at.is_none())
            .cloned())
    }

    async fn find_active_by_key(&self, key: &str) -> Result<Option<Setting>, AppError> {
        let trimmed = key.trim();
        let guard = self.inner.read().await;
        Ok(guard
            .settings
            .values()
            .find(|s| s.deleted_at.is_none() && s.key == trimmed)
            .cloned())
    }

    async fn save(&self, setting: Setting) -> Result<Setting, AppError> {
        let mut guard = self.inner.write().await;
        guard.settings.insert(setting.id, setting.clone());
        Ok(setting)
    }

    async fn seed_ignore_existing(&self, items: &[SettingSeedItem]) -> Result<usize, AppError> {
        let mut guard = self.inner.write().await;
        let now = Utc::now();
        let mut inserted = 0usize;

        for item in items {
            let exists = guard
                .settings
                .values()
                .any(|s| s.deleted_at.is_none() && s.key == item.key);
            if exists {
                continue;
            }
            let id = Uuid::new_v4();
            let meta = if item.meta.is_null() {
                serde_json::json!({})
            } else {
                item.meta.clone()
            };
            guard.settings.insert(
                id,
                Setting {
                    id,
                    category: item.category,
                    title: item.title.clone(),
                    key: item.key.clone(),
                    value: item.value.clone(),
                    is_secret: item.is_secret,
                    meta,
                    created_at: now,
                    updated_at: now,
                    deleted_at: None,
                },
            );
            inserted += 1;
        }

        Ok(inserted)
    }
}

#[async_trait]
impl ManagedDomainRepository for InMemoryStore {
    async fn list_domains(
        &self,
        user_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ManagedDomain>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<ManagedDomain> = guard
            .managed_domains
            .values()
            .filter(|d| match trash {
                TrashFilter::ActiveOnly => d.deleted_at.is_none(),
                TrashFilter::TrashOnly => d.deleted_at.is_some(),
                TrashFilter::All => true,
            })
            .filter(|d| user_id.is_none_or(|uid| d.user_id == uid))
            .cloned()
            .collect();
        items.sort_by_key(|d| std::cmp::Reverse(d.created_at));
        Ok(items)
    }

    async fn find_domain_by_id(&self, id: Uuid) -> Result<Option<ManagedDomain>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .managed_domains
            .get(&id)
            .filter(|d| d.deleted_at.is_none())
            .cloned())
    }

    async fn find_active_domain_by_name(
        &self,
        domain: &str,
    ) -> Result<Option<ManagedDomain>, AppError> {
        let trimmed = domain.trim();
        let guard = self.inner.read().await;
        Ok(guard
            .managed_domains
            .values()
            .find(|d| d.deleted_at.is_none() && d.domain.eq_ignore_ascii_case(trimmed))
            .cloned())
    }

    async fn save_domain(&self, mut domain: ManagedDomain) -> Result<ManagedDomain, AppError> {
        domain.domain = domain.domain.trim().to_lowercase();
        let mut guard = self.inner.write().await;
        guard.managed_domains.insert(domain.id, domain.clone());
        Ok(domain)
    }

    async fn list_dns_records(
        &self,
        domain_id: Uuid,
        trash: TrashFilter,
    ) -> Result<Vec<DomainDnsRecord>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<DomainDnsRecord> = guard
            .domain_dns_records
            .values()
            .filter(|r| r.domain_id == domain_id)
            .filter(|r| match trash {
                TrashFilter::ActiveOnly => r.deleted_at.is_none(),
                TrashFilter::TrashOnly => r.deleted_at.is_some(),
                TrashFilter::All => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.name.cmp(&b.name)));
        Ok(items)
    }

    async fn replace_dns_records(
        &self,
        domain_id: Uuid,
        records: Vec<DomainDnsRecord>,
    ) -> Result<Vec<DomainDnsRecord>, AppError> {
        let mut guard = self.inner.write().await;
        guard
            .domain_dns_records
            .retain(|_, r| r.domain_id != domain_id);
        for rec in &records {
            guard.domain_dns_records.insert(rec.id, rec.clone());
        }
        Ok(records)
    }
}

#[async_trait]
impl MailAccountRepository for InMemoryStore {
    async fn list(
        &self,
        user_id: Option<Uuid>,
        domain_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<MailAccount>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<MailAccount> = guard
            .mail_accounts
            .values()
            .filter(|a| user_id.map_or(true, |uid| a.user_id == uid))
            .filter(|a| domain_id.map_or(true, |did| a.domain_id == did))
            .filter(|a| match trash {
                TrashFilter::ActiveOnly => a.deleted_at.is_none(),
                TrashFilter::TrashOnly => a.deleted_at.is_some(),
                TrashFilter::All => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<MailAccount>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .mail_accounts
            .get(&id)
            .filter(|a| a.deleted_at.is_none())
            .cloned())
    }

    async fn find_active_by_email(&self, email: &str) -> Result<Option<MailAccount>, AppError> {
        let needle = email.trim().to_lowercase();
        let guard = self.inner.read().await;
        Ok(guard
            .mail_accounts
            .values()
            .find(|a| a.deleted_at.is_none() && a.email == needle)
            .cloned())
    }

    async fn save(&self, mut account: MailAccount) -> Result<MailAccount, AppError> {
        account.local_part = account.local_part.trim().to_lowercase();
        account.email = account.email.trim().to_lowercase();
        let mut guard = self.inner.write().await;
        guard.mail_accounts.insert(account.id, account.clone());
        Ok(account)
    }

    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let mut guard = self.inner.write().await;
        if let Some(acc) = guard.mail_accounts.get_mut(&id) {
            if acc.deleted_at.is_none() {
                let now = Utc::now();
                acc.deleted_at = Some(now);
                acc.updated_at = now;
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[async_trait]
impl MailLogRepository for InMemoryStore {
    async fn list(
        &self,
        user_id: Option<Uuid>,
        mail_account_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<MailLog>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<MailLog> = guard
            .mail_logs
            .values()
            .filter(|l| user_id.map_or(true, |uid| l.user_id == uid))
            .filter(|l| mail_account_id.map_or(true, |aid| l.mail_account_id == aid))
            .filter(|l| match trash {
                TrashFilter::ActiveOnly => l.deleted_at.is_none(),
                TrashFilter::TrashOnly => l.deleted_at.is_some(),
                TrashFilter::All => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<MailLog>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .mail_logs
            .get(&id)
            .filter(|l| l.deleted_at.is_none())
            .cloned())
    }

    async fn count_sent_today(&self, mail_account_id: Uuid) -> Result<i64, AppError> {
        let today = Utc::now().date_naive();
        let guard = self.inner.read().await;
        let count = guard
            .mail_logs
            .values()
            .filter(|l| {
                l.deleted_at.is_none()
                    && l.mail_account_id == mail_account_id
                    && l.created_at.date_naive() == today
                    && matches!(
                        l.status,
                        MailLogStatus::Queued | MailLogStatus::DryRun | MailLogStatus::Delivered
                    )
            })
            .count();
        Ok(count as i64)
    }

    async fn save(&self, log: MailLog) -> Result<MailLog, AppError> {
        let mut guard = self.inner.write().await;
        guard.mail_logs.insert(log.id, log.clone());
        Ok(log)
    }

    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let mut guard = self.inner.write().await;
        if let Some(log) = guard.mail_logs.get_mut(&id).filter(|l| l.deleted_at.is_none()) {
            let now = Utc::now();
            log.deleted_at = Some(now);
            log.updated_at = now;
            return Ok(true);
        }
        Ok(false)
    }
}

#[async_trait]
impl ServerRepository for InMemoryStore {
    async fn get_active(&self) -> Result<Option<Server>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard.server.as_ref().filter(|s| s.deleted_at.is_none()).cloned())
    }

    async fn save(&self, server: Server) -> Result<Server, AppError> {
        let mut guard = self.inner.write().await;
        guard.server = Some(server.clone());
        Ok(server)
    }
}

#[async_trait]
impl MediaRepository for InMemoryStore {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Media>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard.media.get(&id).filter(|m| m.deleted_at.is_none()).cloned())
    }

    async fn list_active(&self) -> Result<Vec<Media>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<Media> = guard
            .media
            .values()
            .filter(|m| m.deleted_at.is_none())
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn list_active_by_user(&self, user_id: Uuid) -> Result<Vec<Media>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<Media> = guard
            .media
            .values()
            .filter(|m| m.deleted_at.is_none() && m.user_id == Some(user_id))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn save(&self, media: Media) -> Result<Media, AppError> {
        let mut guard = self.inner.write().await;
        guard.media.insert(media.id, media.clone());
        Ok(media)
    }

    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let mut guard = self.inner.write().await;
        if let Some(item) = guard.media.get_mut(&id).filter(|m| m.deleted_at.is_none()) {
            let now = Utc::now();
            item.deleted_at = Some(now);
            item.updated_at = now;
            return Ok(true);
        }
        Ok(false)
    }

    async fn soft_delete_by_mail_log_id(&self, mail_log_id: Uuid) -> Result<u64, AppError> {
        let mut guard = self.inner.write().await;
        let now = Utc::now();
        let mut count = 0u64;
        for item in guard.media.values_mut() {
            if item.deleted_at.is_none() && item.mail_log_id == Some(mail_log_id) {
                item.deleted_at = Some(now);
                item.updated_at = now;
                count += 1;
            }
        }
        Ok(count)
    }

    async fn soft_delete_billable_by_user(&self, user_id: Uuid) -> Result<u64, AppError> {
        let mut guard = self.inner.write().await;
        let now = Utc::now();
        let mut count = 0u64;
        for item in guard.media.values_mut() {
            if item.deleted_at.is_none() && item.user_id == Some(user_id) && item.is_billable {
                item.deleted_at = Some(now);
                item.updated_at = now;
                count += 1;
            }
        }
        Ok(count)
    }

    async fn list_soft_deleted(&self) -> Result<Vec<Media>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<Media> = guard
            .media
            .values()
            .filter(|m| m.deleted_at.is_some())
            .cloned()
            .collect();
        items.sort_by_key(|m| m.deleted_at);
        Ok(items)
    }

    async fn hard_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let mut guard = self.inner.write().await;
        let is_soft_deleted = guard
            .media
            .get(&id)
            .is_some_and(|m| m.deleted_at.is_some());
        if is_soft_deleted {
            guard.media.remove(&id);
            return Ok(true);
        }
        Ok(false)
    }
}

#[async_trait]
impl CodeRepository for InMemoryStore {
    async fn find_active_valid(
        &self,
        destination: &str,
        purpose: CodePurpose,
        now: chrono::DateTime<Utc>,
    ) -> Result<Option<Code>, AppError> {
        let guard = self.inner.read().await;
        let dest = destination.trim().to_lowercase();
        let mut matches: Vec<Code> = guard
            .codes
            .values()
            .filter(|c| {
                c.deleted_at.is_none()
                    && c.destination.to_lowercase() == dest
                    && c.purpose == purpose
                    && c.status == CodeStatus::Valid
                    && c.used_at.is_none()
                    && c.expired_at.is_none_or(|exp| exp > now)
            })
            .cloned()
            .collect();
        matches.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(matches.into_iter().next())
    }

    async fn find_matching_valid(
        &self,
        destination: &str,
        purpose: CodePurpose,
        value: &str,
        now: chrono::DateTime<Utc>,
    ) -> Result<Option<Code>, AppError> {
        let guard = self.inner.read().await;
        let dest = destination.trim().to_lowercase();
        let val = value.trim();
        let mut matches: Vec<Code> = guard
            .codes
            .values()
            .filter(|c| {
                c.deleted_at.is_none()
                    && c.destination.to_lowercase() == dest
                    && c.purpose == purpose
                    && c.value == val
                    && c.status == CodeStatus::Valid
                    && c.used_at.is_none()
                    && c.expired_at.is_none_or(|exp| exp > now)
            })
            .cloned()
            .collect();
        matches.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(matches.into_iter().next())
    }

    async fn save(&self, code: Code) -> Result<Code, AppError> {
        let mut guard = self.inner.write().await;
        guard.codes.insert(code.id, code.clone());
        Ok(code)
    }
}

#[async_trait]
impl ServerDomainRepository for InMemoryStore {
    async fn get_active(&self) -> Result<Option<ServerDomain>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<ServerDomain> = guard
            .server_domains
            .values()
            .filter(|d| d.deleted_at.is_none())
            .cloned()
            .collect();
        items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        Ok(items.into_iter().next())
    }

    async fn find_active_by_name(&self, domain: &str) -> Result<Option<ServerDomain>, AppError> {
        let normalized = domain.trim().trim_end_matches('.').to_lowercase();
        let guard = self.inner.read().await;
        Ok(guard
            .server_domains
            .values()
            .find(|d| d.deleted_at.is_none() && d.domain.to_lowercase() == normalized)
            .cloned())
    }

    async fn save_domain(&self, mut domain: ServerDomain) -> Result<ServerDomain, AppError> {
        domain.domain = domain.domain.trim().trim_end_matches('.').to_lowercase();
        let mut guard = self.inner.write().await;
        guard.server_domains.insert(domain.id, domain.clone());
        Ok(domain)
    }

    async fn list_dns_records(
        &self,
        server_domain_id: Uuid,
        trash: TrashFilter,
    ) -> Result<Vec<ServerDomainDnsRecord>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<ServerDomainDnsRecord> = guard
            .server_domain_dns_records
            .values()
            .filter(|r| {
                r.server_domain_id == server_domain_id
                    && match trash {
                        TrashFilter::ActiveOnly => r.deleted_at.is_none(),
                        TrashFilter::TrashOnly => r.deleted_at.is_some(),
                        TrashFilter::All => true,
                    }
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        Ok(items)
    }

    async fn replace_dns_records(
        &self,
        server_domain_id: Uuid,
        records: Vec<ServerDomainDnsRecord>,
    ) -> Result<Vec<ServerDomainDnsRecord>, AppError> {
        let mut guard = self.inner.write().await;
        let now = Utc::now();
        for r in guard.server_domain_dns_records.values_mut() {
            if r.server_domain_id == server_domain_id && r.deleted_at.is_none() {
                r.deleted_at = Some(now);
                r.updated_at = now;
            }
        }
        let mut saved = Vec::with_capacity(records.len());
        for mut rec in records {
            rec.server_domain_id = server_domain_id;
            guard
                .server_domain_dns_records
                .insert(rec.id, rec.clone());
            saved.push(rec);
        }
        Ok(saved)
    }

    async fn save_dns_record(
        &self,
        record: ServerDomainDnsRecord,
    ) -> Result<ServerDomainDnsRecord, AppError> {
        let mut guard = self.inner.write().await;
        guard
            .server_domain_dns_records
            .insert(record.id, record.clone());
        Ok(record)
    }
}

#[async_trait]
impl ServerMailAccountRepository for InMemoryStore {
    async fn list(
        &self,
        server_domain_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ServerMailAccount>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<ServerMailAccount> = guard
            .server_mail_accounts
            .values()
            .filter(|a| {
                (match trash {
                    TrashFilter::ActiveOnly => a.deleted_at.is_none(),
                    TrashFilter::TrashOnly => a.deleted_at.is_some(),
                    TrashFilter::All => true,
                }) && server_domain_id.is_none_or(|did| a.server_domain_id == did)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<ServerMailAccount>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .server_mail_accounts
            .get(&id)
            .filter(|a| a.deleted_at.is_none())
            .cloned())
    }

    async fn find_active_by_email(
        &self,
        email: &str,
    ) -> Result<Option<ServerMailAccount>, AppError> {
        let normalized = email.trim().to_lowercase();
        let guard = self.inner.read().await;
        Ok(guard
            .server_mail_accounts
            .values()
            .find(|a| a.deleted_at.is_none() && a.email.to_lowercase() == normalized)
            .cloned())
    }

    async fn save(&self, mut account: ServerMailAccount) -> Result<ServerMailAccount, AppError> {
        account.local_part = account.local_part.trim().to_lowercase();
        account.email = account.email.trim().to_lowercase();
        let mut guard = self.inner.write().await;
        guard
            .server_mail_accounts
            .insert(account.id, account.clone());
        Ok(account)
    }

    async fn soft_delete(&self, id: Uuid) -> Result<bool, AppError> {
        let mut guard = self.inner.write().await;
        if let Some(a) = guard.server_mail_accounts.get_mut(&id) {
            if a.deleted_at.is_none() {
                let now = Utc::now();
                a.deleted_at = Some(now);
                a.updated_at = now;
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[async_trait]
impl ServerMailLogRepository for InMemoryStore {
    async fn list(
        &self,
        server_mail_account_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<ServerMailLog>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<ServerMailLog> = guard
            .server_mail_logs
            .values()
            .filter(|l| {
                (match trash {
                    TrashFilter::ActiveOnly => l.deleted_at.is_none(),
                    TrashFilter::TrashOnly => l.deleted_at.is_some(),
                    TrashFilter::All => true,
                }) && server_mail_account_id.is_none_or(|aid| l.server_mail_account_id == aid)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn count_sent_today(&self, server_mail_account_id: Uuid) -> Result<i64, AppError> {
        let guard = self.inner.read().await;
        let today = Utc::now().date_naive();
        let count = guard
            .server_mail_logs
            .values()
            .filter(|l| {
                l.deleted_at.is_none()
                    && l.server_mail_account_id == server_mail_account_id
                    && l.created_at.date_naive() == today
            })
            .count();
        Ok(count as i64)
    }

    async fn save(&self, log: ServerMailLog) -> Result<ServerMailLog, AppError> {
        let mut guard = self.inner.write().await;
        guard.server_mail_logs.insert(log.id, log.clone());
        Ok(log)
    }
}

#[async_trait]
impl UserProfileRepository for InMemoryStore {
    async fn find_by_user_id(&self, user_id: Uuid) -> Result<Option<UserProfile>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .profiles
            .values()
            .find(|p| p.deleted_at.is_none() && p.user_id == user_id)
            .cloned())
    }

    async fn save(&self, profile: UserProfile) -> Result<UserProfile, AppError> {
        let mut guard = self.inner.write().await;
        guard.profiles.insert(profile.id, profile.clone());
        Ok(profile)
    }
}

#[async_trait]
impl NotificationRepository for InMemoryStore {
    async fn list_for_user(
        &self,
        user_id: Option<Uuid>,
        unread_only: bool,
        trash: TrashFilter,
    ) -> Result<Vec<Notification>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<Notification> = guard
            .notifications
            .values()
            .filter(|n| trash.matches(n.deleted_at.is_some()))
            .filter(|n| user_id.is_none_or(|uid| n.user_id == uid))
            .filter(|n| !unread_only || !n.is_read)
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Notification>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .notifications
            .get(&id)
            .filter(|n| n.deleted_at.is_none())
            .cloned())
    }

    async fn save(&self, notification: Notification) -> Result<Notification, AppError> {
        let mut guard = self.inner.write().await;
        guard
            .notifications
            .insert(notification.id, notification.clone());
        Ok(notification)
    }

    async fn mark_all_read(&self, user_id: Uuid) -> Result<u64, AppError> {
        let mut guard = self.inner.write().await;
        let now = Utc::now();
        let mut count = 0u64;
        for n in guard.notifications.values_mut() {
            if n.deleted_at.is_none() && n.user_id == user_id && !n.is_read {
                n.is_read = true;
                if n.read_at.is_none() {
                    n.read_at = Some(now);
                }
                n.updated_at = now;
                count += 1;
            }
        }
        Ok(count)
    }

    async fn count_unread(&self, user_id: Uuid) -> Result<i64, AppError> {
        let guard = self.inner.read().await;
        let count = guard
            .notifications
            .values()
            .filter(|n| n.deleted_at.is_none() && n.user_id == user_id && !n.is_read)
            .count();
        Ok(count as i64)
    }
}

#[async_trait]
impl JobQueueRepository for InMemoryStore {
    async fn enqueue(&self, job: QueueJob) -> Result<QueueJob, AppError> {
        let mut guard = self.inner.write().await;
        guard.jobs.insert(job.id, job.clone());
        Ok(job)
    }

    async fn claim_next(&self, queue: &str, worker_id: &str) -> Result<Option<QueueJob>, AppError> {
        let mut guard = self.inner.write().await;
        let now = Utc::now();
        let next_id = guard
            .jobs
            .values()
            .filter(|j| {
                j.deleted_at.is_none()
                    && j.queue == queue
                    && j.status == JobStatus::Pending
                    && j.available_at <= now
            })
            .min_by(|a, b| {
                a.available_at
                    .cmp(&b.available_at)
                    .then_with(|| a.created_at.cmp(&b.created_at))
            })
            .map(|j| j.id);

        let Some(id) = next_id else {
            return Ok(None);
        };

        if let Some(job) = guard.jobs.get_mut(&id) {
            job.status = JobStatus::Processing;
            job.attempts += 1;
            job.locked_at = Some(now);
            job.locked_by = Some(worker_id.to_string());
            job.updated_at = now;
            return Ok(Some(job.clone()));
        }
        Ok(None)
    }

    async fn mark_completed(&self, id: Uuid) -> Result<(), AppError> {
        let mut guard = self.inner.write().await;
        if let Some(job) = guard.jobs.get_mut(&id) {
            let now = Utc::now();
            job.status = JobStatus::Completed;
            job.completed_at = Some(now);
            job.updated_at = now;
        }
        Ok(())
    }

    async fn mark_failed(
        &self,
        id: Uuid,
        error: &str,
        retry_at: Option<DateTime<Utc>>,
    ) -> Result<(), AppError> {
        let mut guard = self.inner.write().await;
        if let Some(job) = guard.jobs.get_mut(&id) {
            let now = Utc::now();
            job.last_error = Some(error.to_string());
            job.locked_at = None;
            job.locked_by = None;
            job.updated_at = now;
            if let Some(next_at) = retry_at {
                if job.attempts < job.max_attempts {
                    job.status = JobStatus::Pending;
                    job.available_at = next_at;
                } else {
                    job.status = JobStatus::Failed;
                }
            } else {
                job.status = JobStatus::Failed;
            }
        }
        Ok(())
    }

    async fn list(
        &self,
        queue: Option<&str>,
        status: Option<JobStatus>,
    ) -> Result<Vec<QueueJob>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<QueueJob> = guard
            .jobs
            .values()
            .filter(|j| j.deleted_at.is_none())
            .filter(|j| queue.is_none_or(|q| j.queue == q))
            .filter(|j| status.is_none_or(|s| j.status == s))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }
}

#[async_trait]
impl WalletRepository for InMemoryStore {
    async fn find_by_user_id(&self, user_id: Uuid) -> Result<Option<Wallet>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .wallets
            .values()
            .find(|w| w.deleted_at.is_none() && w.user_id == user_id)
            .cloned())
    }

    async fn list_all(&self) -> Result<Vec<Wallet>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<Wallet> = guard
            .wallets
            .values()
            .filter(|w| w.deleted_at.is_none())
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn save(&self, wallet: Wallet) -> Result<Wallet, AppError> {
        let mut guard = self.inner.write().await;
        guard.wallets.insert(wallet.id, wallet.clone());
        Ok(wallet)
    }

    async fn find_tx_by_idempotency_key(
        &self,
        key: &str,
    ) -> Result<Option<WalletTransaction>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .wallet_transactions
            .values()
            .find(|t| t.deleted_at.is_none() && t.idempotency_key.as_deref() == Some(key))
            .cloned())
    }

    async fn save_tx(&self, tx: WalletTransaction) -> Result<WalletTransaction, AppError> {
        let mut guard = self.inner.write().await;
        guard.wallet_transactions.insert(tx.id, tx.clone());
        Ok(tx)
    }

    async fn list_txs(
        &self,
        user_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<WalletTransaction>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<WalletTransaction> = guard
            .wallet_transactions
            .values()
            .filter(|t| trash.matches(t.deleted_at.is_some()))
            .filter(|t| user_id.is_none_or(|uid| t.user_id == uid))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }
}

#[async_trait]
impl PiloRepository for InMemoryStore {
    async fn find_central_by_user_id(&self, user_id: Uuid) -> Result<Option<PiloWallet>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .pilo_wallets
            .values()
            .find(|w| w.deleted_at.is_none() && w.user_id == user_id)
            .cloned())
    }

    async fn list_all_central(&self) -> Result<Vec<PiloWallet>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<PiloWallet> = guard
            .pilo_wallets
            .values()
            .filter(|w| w.deleted_at.is_none())
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn save_central(&self, wallet: PiloWallet) -> Result<PiloWallet, AppError> {
        let mut guard = self.inner.write().await;
        guard.pilo_wallets.insert(wallet.id, wallet.clone());
        Ok(wallet)
    }

    async fn find_account_balance(
        &self,
        mail_account_id: Uuid,
    ) -> Result<Option<MailAccountPiloBalance>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .mail_account_pilo_balances
            .values()
            .find(|b| b.deleted_at.is_none() && b.mail_account_id == mail_account_id)
            .cloned())
    }

    async fn list_account_balances(
        &self,
        user_id: Option<Uuid>,
    ) -> Result<Vec<MailAccountPiloBalance>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<MailAccountPiloBalance> = guard
            .mail_account_pilo_balances
            .values()
            .filter(|b| b.deleted_at.is_none() && user_id.is_none_or(|uid| b.user_id == uid))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn save_account_balance(
        &self,
        balance: MailAccountPiloBalance,
    ) -> Result<MailAccountPiloBalance, AppError> {
        let mut guard = self.inner.write().await;
        guard
            .mail_account_pilo_balances
            .insert(balance.id, balance.clone());
        Ok(balance)
    }

    async fn save_tx(&self, tx: PiloTransaction) -> Result<PiloTransaction, AppError> {
        let mut guard = self.inner.write().await;
        guard.pilo_transactions.insert(tx.id, tx.clone());
        Ok(tx)
    }

    async fn find_tx_by_id(&self, id: Uuid) -> Result<Option<PiloTransaction>, AppError> {
        let guard = self.inner.read().await;
        Ok(guard
            .pilo_transactions
            .get(&id)
            .filter(|t| t.deleted_at.is_none())
            .cloned())
    }

    async fn list_txs(
        &self,
        user_id: Option<Uuid>,
        mail_account_id: Option<Uuid>,
    ) -> Result<Vec<PiloTransaction>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<PiloTransaction> = guard
            .pilo_transactions
            .values()
            .filter(|t| {
                t.deleted_at.is_none()
                    && user_id.is_none_or(|uid| t.user_id == uid)
                    && mail_account_id.is_none_or(|aid| t.mail_account_id == Some(aid))
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn list_stale_held_txs(
        &self,
        older_than: DateTime<Utc>,
    ) -> Result<Vec<PiloTransaction>, AppError> {
        let guard = self.inner.read().await;
        let mut items: Vec<PiloTransaction> = guard
            .pilo_transactions
            .values()
            .filter(|t| {
                t.deleted_at.is_none()
                    && t.status == PiloTransactionStatus::Held
                    && t.created_at <= older_than
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        Ok(items)
    }
}
