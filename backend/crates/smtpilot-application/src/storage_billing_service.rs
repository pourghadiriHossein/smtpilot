use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, HourlyBillingReport, ManagedDomainRepository, MediaOwnerScope, MediaRepository,
    TrashFilter, WalletRepository, WalletTransaction, WalletTransactionType,
};

use crate::asset_service::AssetService;
use crate::notification_service::NotificationService;

pub struct StorageBillingService {
    wallets: Arc<dyn WalletRepository>,
    media_repo: Arc<dyn MediaRepository>,
    managed_domains: Arc<dyn ManagedDomainRepository>,
    asset: Arc<AssetService>,
    notifications: Arc<NotificationService>,
}

impl StorageBillingService {
    pub fn new(
        wallets: Arc<dyn WalletRepository>,
        media_repo: Arc<dyn MediaRepository>,
        managed_domains: Arc<dyn ManagedDomainRepository>,
        asset: Arc<AssetService>,
        notifications: Arc<NotificationService>,
    ) -> Self {
        Self {
            wallets,
            media_repo,
            managed_domains,
            asset,
            notifications,
        }
    }

    pub async fn run_hourly_billing(
        &self,
        now: DateTime<Utc>,
    ) -> Result<HourlyBillingReport, AppError> {
        let tariffs = self.asset.get_tariffs().await?;
        let hour_key = now.format("%Y-%m-%dT%H").to_string();
        let active_media = self.media_repo.list_active().await?;

        let mut user_total_bytes: BTreeMap<Uuid, i64> = BTreeMap::new();
        let mut user_account_bytes: BTreeMap<Uuid, BTreeMap<String, i64>> = BTreeMap::new();

        for m in active_media {
            if m.owner_scope != MediaOwnerScope::User || !m.is_billable {
                continue;
            }
            let Some(uid) = m.user_id else {
                continue;
            };
            let size = m.size.max(0);
            let total_entry = user_total_bytes.entry(uid).or_insert(0);
            *total_entry = total_entry.saturating_add(size);

            let acc_key = m
                .mail_account_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "unassigned".to_string());
            let acc_map = user_account_bytes.entry(uid).or_default();
            let acc_entry = acc_map.entry(acc_key).or_insert(0);
            *acc_entry = acc_entry.saturating_add(size);
        }

        let mut report = HourlyBillingReport {
            hour_key: hour_key.clone(),
            ..Default::default()
        };

        for (user_id, total_bytes) in &user_total_bytes {
            let charge_irr = tariffs.floor_storage_charge_irr(*total_bytes);
            if charge_irr <= 0 {
                continue;
            }
            let idempotency_key = format!("storage_hourly:{user_id}:{hour_key}");
            if self
                .wallets
                .find_tx_by_idempotency_key(&idempotency_key)
                .await?
                .is_some()
            {
                continue;
            }

            let (mut wallet, _) = self.asset.ensure_user_wallets(*user_id).await?;
            let before = wallet.balance_irr;
            let after = before.saturating_sub(charge_irr);
            wallet.balance_irr = after;
            if after < 0 && wallet.debt_started_at.is_none() {
                wallet.debt_started_at = Some(now);
            }
            wallet.updated_at = now;
            let saved_wallet = self.wallets.save(wallet).await?;

            let account_breakdown = user_account_bytes.get(user_id).cloned().unwrap_or_default();
            let _ = self
                .wallets
                .save_tx(WalletTransaction {
                    id: Uuid::new_v4(),
                    wallet_id: saved_wallet.id,
                    user_id: *user_id,
                    tx_type: WalletTransactionType::StorageHourlyCharge,
                    amount_irr: -charge_irr,
                    balance_before: before,
                    balance_after: after,
                    idempotency_key: Some(idempotency_key),
                    reference_type: Some("storage_hourly".to_string()),
                    reference_id: None,
                    description: Some(format!("Hourly storage charge for {hour_key}")),
                    meta: json!({
                        "hourKey": hour_key,
                        "totalBillableBytes": total_bytes,
                        "accountBreakdownBytes": account_breakdown,
                        "tariffsSnapshot": tariffs
                    }),
                    created_at: now,
                    updated_at: now,
                    deleted_at: None,
                })
                .await?;

            report.users_billed += 1;
            report.total_charged_irr = report.total_charged_irr.saturating_add(charge_irr);
        }

        let threshold_bytes = tariffs
            .debt_domain_block_threshold_mb
            .max(0)
            .saturating_mul(1024 * 1024);
        let all_wallets = self.wallets.list_all().await?;

        for mut wallet in all_wallets {
            if wallet.balance_irr >= 0 {
                continue;
            }
            let started_at = wallet.debt_started_at.unwrap_or(now);
            if wallet.debt_started_at.is_none() {
                wallet.debt_started_at = Some(started_at);
                wallet.updated_at = now;
                wallet = self.wallets.save(wallet).await?;
            }

            let user_bytes = user_total_bytes.get(&wallet.user_id).copied().unwrap_or(0);
            if user_bytes > threshold_bytes {
                let domains = self
                    .managed_domains
                    .list_domains(Some(wallet.user_id), TrashFilter::ActiveOnly)
                    .await?;
                for mut dom in domains {
                    if dom.admin_permit {
                        dom.admin_permit = false;
                        let mut meta_obj = dom.meta.as_object().cloned().unwrap_or_default();
                        meta_obj.insert("revokedForDebt".to_string(), json!(true));
                        dom.meta = serde_json::Value::Object(meta_obj);
                        dom.updated_at = now;
                        let _ = self.managed_domains.save_domain(dom).await?;
                        report.domains_revoked += 1;
                    }
                }
            }

            let elapsed_days = (now - started_at).num_days().max(0);
            if elapsed_days >= tariffs.debt_grace_days {
                let target_day = tariffs.debt_grace_days as i16;
                if wallet.last_debt_warning_day.unwrap_or(0) < target_day {
                    let deleted = self
                        .media_repo
                        .soft_delete_billable_by_user(wallet.user_id)
                        .await?;
                    wallet.last_debt_warning_day = Some(target_day);
                    wallet.updated_at = now;
                    let _ = self.wallets.save(wallet.clone()).await?;
                    let _ = self
                        .notifications
                        .notify_user(
                            wallet.user_id,
                            "storage_files_purged",
                            "Stored Attachment Files Deleted Due to Unpaid Debt",
                            "Your wallet remained negative past the 5-day grace period. Your stored attachment files have been deleted to stop further charges.",
                            json!({
                                "deletedMediaCount": deleted,
                                "balanceIrr": wallet.balance_irr
                            }),
                        )
                        .await;
                    report.users_purged += 1;
                    report.media_soft_deleted = report.media_soft_deleted.saturating_add(deleted);
                }
            } else {
                let warning_day = (elapsed_days + 1) as i16;
                let days_left = tariffs.debt_grace_days - elapsed_days;
                if wallet.last_debt_warning_day.unwrap_or(0) < warning_day {
                    wallet.last_debt_warning_day = Some(warning_day);
                    wallet.updated_at = now;
                    let _ = self.wallets.save(wallet.clone()).await?;
                    let _ = self
                        .notifications
                        .notify_user(
                            wallet.user_id,
                            "storage_debt_warning",
                            &format!(
                                "Wallet Debt Warning: {days_left} Day(s) Remaining Before File Deletion"
                            ),
                            &format!(
                                "Your IRR wallet balance is negative ({} IRR). Recharge your wallet within {} day(s) or your stored attachment files will be deleted.",
                                wallet.balance_irr, days_left
                            ),
                            json!({
                                "daysRemaining": days_left,
                                "balanceIrr": wallet.balance_irr
                            }),
                        )
                        .await;
                    report.warnings_sent += 1;
                }
            }
        }

        Ok(report)
    }
}
