use std::collections::BTreeMap;
use std::sync::Arc;

use uuid::Uuid;

use smtpilot_domain::{
    AccountStorageUsage, AdminStorageUsageReport, AppError, DiskStorageStats, Media,
    MediaOwnerScope, MediaRepository, UserStorageUsage,
};

pub struct StorageUsageService {
    media_repo: Arc<dyn MediaRepository>,
}

impl StorageUsageService {
    pub fn new(media_repo: Arc<dyn MediaRepository>) -> Self {
        Self { media_repo }
    }

    pub async fn get_admin_usage(&self) -> Result<AdminStorageUsageReport, AppError> {
        let items = self.media_repo.list_active().await?;
        let mut by_disk = DiskStorageStats::default();
        let mut total_bytes: i64 = 0;
        let mut total_billable_bytes: i64 = 0;
        let mut total_free_bytes: i64 = 0;
        let mut server_bytes: i64 = 0;
        let mut users_total_bytes: i64 = 0;
        let mut users_billable_bytes: i64 = 0;

        let mut user_items_map: BTreeMap<Uuid, Vec<Media>> = BTreeMap::new();

        for item in items {
            let size = item.size.max(0);
            total_bytes = total_bytes.saturating_add(size);
            if item.is_billable {
                total_billable_bytes = total_billable_bytes.saturating_add(size);
            } else {
                total_free_bytes = total_free_bytes.saturating_add(size);
            }

            if item.disk == "s3" {
                by_disk.s3_bytes = by_disk.s3_bytes.saturating_add(size);
            } else {
                by_disk.local_bytes = by_disk.local_bytes.saturating_add(size);
            }
            by_disk.total_bytes = by_disk.total_bytes.saturating_add(size);
            by_disk.file_count += 1;

            match (item.owner_scope, item.user_id) {
                (MediaOwnerScope::User, Some(uid)) => {
                    users_total_bytes = users_total_bytes.saturating_add(size);
                    if item.is_billable {
                        users_billable_bytes = users_billable_bytes.saturating_add(size);
                    }
                    user_items_map.entry(uid).or_default().push(item);
                }
                _ => {
                    server_bytes = server_bytes.saturating_add(size);
                }
            }
        }

        let users = user_items_map
            .into_iter()
            .map(|(uid, list)| aggregate_user_usage(uid, &list))
            .collect();

        Ok(AdminStorageUsageReport {
            total_bytes,
            total_billable_bytes,
            total_free_bytes,
            server_bytes,
            users_total_bytes,
            users_billable_bytes,
            by_disk,
            users,
        })
    }

    pub async fn get_user_usage(&self, user_id: Uuid) -> Result<UserStorageUsage, AppError> {
        let items = self.media_repo.list_active_by_user(user_id).await?;
        let owned: Vec<Media> = items
            .into_iter()
            .filter(|m| m.owner_scope == MediaOwnerScope::User)
            .collect();
        Ok(aggregate_user_usage(user_id, &owned))
    }
}

fn aggregate_user_usage(user_id: Uuid, items: &[Media]) -> UserStorageUsage {
    let mut billable_bytes: i64 = 0;
    let mut free_bytes: i64 = 0;
    let mut total_bytes: i64 = 0;
    let mut file_count: i64 = 0;
    let mut account_map: BTreeMap<Uuid, AccountStorageUsage> = BTreeMap::new();

    for item in items {
        let size = item.size.max(0);
        total_bytes = total_bytes.saturating_add(size);
        file_count += 1;
        if item.is_billable {
            billable_bytes = billable_bytes.saturating_add(size);
        } else {
            free_bytes = free_bytes.saturating_add(size);
        }

        if let Some(account_id) = item.mail_account_id {
            let entry = account_map
                .entry(account_id)
                .or_insert_with(|| AccountStorageUsage {
                    mail_account_id: account_id,
                    user_id: Some(user_id),
                    billable_bytes: 0,
                    free_bytes: 0,
                    total_bytes: 0,
                    file_count: 0,
                });
            entry.total_bytes = entry.total_bytes.saturating_add(size);
            entry.file_count += 1;
            if item.is_billable {
                entry.billable_bytes = entry.billable_bytes.saturating_add(size);
            } else {
                entry.free_bytes = entry.free_bytes.saturating_add(size);
            }
        }
    }

    UserStorageUsage {
        user_id,
        billable_bytes,
        free_bytes,
        total_bytes,
        file_count,
        accounts: account_map.into_values().collect(),
    }
}
