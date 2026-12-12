use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, BillingTariffs, MailAccountPiloBalance, MailAccountRepository, MailAccountStatus,
    MailLogRepository, MailLogStatus, ManagedDomainRepository, PiloRepository, PiloTransaction,
    PiloTransactionStatus, PiloTransactionType, PiloWallet, SettingRepository, TrashFilter,
    UserAssetSummary, UserRepository, Wallet, WalletRepository, WalletStatus, WalletTransaction,
    WalletTransactionType,
};

use crate::dtos::{AdminGiftAssetDto, AllocatePiloToAccountDto, ConvertWalletToPiloDto};
use crate::notification_service::NotificationService;

pub struct AssetService {
    wallets: Arc<dyn WalletRepository>,
    pilo: Arc<dyn PiloRepository>,
    mail_accounts: Arc<dyn MailAccountRepository>,
    managed_domains: Arc<dyn ManagedDomainRepository>,
    settings: Arc<dyn SettingRepository>,
    users: Arc<dyn UserRepository>,
    notifications: Arc<NotificationService>,
}

impl AssetService {
    pub fn new(
        wallets: Arc<dyn WalletRepository>,
        pilo: Arc<dyn PiloRepository>,
        mail_accounts: Arc<dyn MailAccountRepository>,
        managed_domains: Arc<dyn ManagedDomainRepository>,
        settings: Arc<dyn SettingRepository>,
        users: Arc<dyn UserRepository>,
        notifications: Arc<NotificationService>,
    ) -> Self {
        Self {
            wallets,
            pilo,
            mail_accounts,
            managed_domains,
            settings,
            users,
            notifications,
        }
    }

    pub async fn get_tariffs(&self) -> Result<BillingTariffs, AppError> {
        let storage_unit_mb = self
            .read_i64_setting("billing.storage_unit_mb", 1)
            .await?
            .max(1);
        let storage_price_per_unit_hour = self
            .read_i64_setting("billing.storage_price_per_unit_hour", 100)
            .await?
            .max(0);
        let max_attachment_mb = self
            .read_i64_setting("billing.max_attachment_mb", 15)
            .await?
            .max(1);
        let pilo_unit_price = self
            .read_i64_setting("billing.pilo_unit_price", 1)
            .await?
            .max(1);
        let mail_send_pilo_cost = self
            .read_i64_setting("billing.mail_send_pilo_cost", 0)
            .await?
            .max(0);
        let debt_domain_block_threshold_mb = self
            .read_i64_setting("billing.debt_domain_block_threshold_mb", 10)
            .await?
            .max(0);
        let debt_grace_days = self
            .read_i64_setting("billing.debt_grace_days", 5)
            .await?
            .max(1);

        Ok(BillingTariffs {
            storage_unit_mb,
            storage_price_per_unit_hour,
            max_attachment_mb,
            pilo_unit_price,
            mail_send_pilo_cost,
            debt_domain_block_threshold_mb,
            debt_grace_days,
        })
    }

    async fn read_i64_setting(&self, key: &str, default: i64) -> Result<i64, AppError> {
        let val = self
            .settings
            .find_active_by_key(key)
            .await?
            .and_then(|s| s.value)
            .and_then(|v| v.trim().parse::<i64>().ok());
        Ok(val.unwrap_or(default))
    }

    pub async fn ensure_user_wallets(&self, user_id: Uuid) -> Result<(Wallet, PiloWallet), AppError> {
        if self.users.find_active_by_id(user_id).await?.is_none() {
            return Err(AppError::NotFound("User".to_string()));
        }
        let now = Utc::now();
        let wallet = match self.wallets.find_by_user_id(user_id).await? {
            Some(w) => w,
            None => {
                self.wallets
                    .save(Wallet {
                        id: Uuid::new_v4(),
                        user_id,
                        currency: "IRR".to_string(),
                        balance_irr: 0,
                        status: WalletStatus::Active,
                        debt_started_at: None,
                        last_debt_warning_day: None,
                        created_at: now,
                        updated_at: now,
                        deleted_at: None,
                    })
                    .await?
            }
        };
        let pilo_wallet = match self.pilo.find_central_by_user_id(user_id).await? {
            Some(pw) => pw,
            None => {
                self.pilo
                    .save_central(PiloWallet {
                        id: Uuid::new_v4(),
                        user_id,
                        balance: 0,
                        created_at: now,
                        updated_at: now,
                        deleted_at: None,
                    })
                    .await?
            }
        };
        Ok((wallet, pilo_wallet))
    }

    pub async fn ensure_account_pilo_balance(
        &self,
        user_id: Uuid,
        mail_account_id: Uuid,
    ) -> Result<MailAccountPiloBalance, AppError> {
        if let Some(existing) = self.pilo.find_account_balance(mail_account_id).await? {
            return Ok(existing);
        }
        let now = Utc::now();
        self.pilo
            .save_account_balance(MailAccountPiloBalance {
                id: Uuid::new_v4(),
                mail_account_id,
                user_id,
                balance: 0,
                last_allocated_balance: 0,
                low_balance_alert_sent: false,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await
    }

    pub async fn get_user_summary(&self, user_id: Uuid) -> Result<UserAssetSummary, AppError> {
        let (wallet, pilo_wallet) = self.ensure_user_wallets(user_id).await?;
        let account_pilo_balances = self.pilo.list_account_balances(Some(user_id)).await?;
        let tariffs = self.get_tariffs().await?;
        Ok(UserAssetSummary {
            wallet,
            pilo_wallet,
            account_pilo_balances,
            tariffs,
        })
    }

    pub async fn list_all_wallets(&self) -> Result<Vec<Wallet>, AppError> {
        self.wallets.list_all().await
    }

    pub async fn list_wallet_transactions(
        &self,
        user_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<WalletTransaction>, AppError> {
        self.wallets.list_txs(user_id, trash).await
    }

    pub async fn list_pilo_transactions(
        &self,
        user_id: Option<Uuid>,
        mail_account_id: Option<Uuid>,
    ) -> Result<Vec<PiloTransaction>, AppError> {
        self.pilo.list_txs(user_id, mail_account_id).await
    }

    pub async fn convert_wallet_to_pilo(
        &self,
        user_id: Uuid,
        dto: ConvertWalletToPiloDto,
    ) -> Result<UserAssetSummary, AppError> {
        if dto.pilo_amount <= 0 {
            return Err(AppError::validation_single(
                "piloAmount",
                "Pilo amount must be greater than 0.",
            ));
        }

        let tariffs = self.get_tariffs().await?;
        let cost_irr = dto
            .pilo_amount
            .checked_mul(tariffs.pilo_unit_price)
            .ok_or_else(|| AppError::validation_single("piloAmount", "Requested amount is too large."))?;

        let (mut wallet, mut pilo_wallet) = self.ensure_user_wallets(user_id).await?;
        if wallet.status != WalletStatus::Active {
            return Err(AppError::validation_single(
                "wallet",
                "Wallet is frozen and cannot be debited.",
            ));
        }
        if wallet.balance_irr < cost_irr {
            return Err(AppError::validation_single(
                "piloAmount",
                format!(
                    "Insufficient IRR balance ({}) for {} pilo (cost: {} IRR).",
                    wallet.balance_irr, dto.pilo_amount, cost_irr
                ),
            ));
        }

        let now = Utc::now();
        let w_before = wallet.balance_irr;
        let w_after = w_before - cost_irr;
        wallet.balance_irr = w_after;
        wallet.updated_at = now;
        let saved_wallet = self.wallets.save(wallet).await?;

        let wallet_tx = self
            .wallets
            .save_tx(WalletTransaction {
                id: Uuid::new_v4(),
                wallet_id: saved_wallet.id,
                user_id,
                tx_type: WalletTransactionType::PiloPurchase,
                amount_irr: -cost_irr,
                balance_before: w_before,
                balance_after: w_after,
                idempotency_key: None,
                reference_type: Some("pilo_wallet".to_string()),
                reference_id: Some(pilo_wallet.id),
                description: Some(format!("Converted {} IRR to {} pilo", cost_irr, dto.pilo_amount)),
                meta: json!({
                    "piloAmount": dto.pilo_amount,
                    "piloUnitPrice": tariffs.pilo_unit_price,
                    "costIrr": cost_irr
                }),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await?;

        let p_before = pilo_wallet.balance;
        let p_after = p_before.saturating_add(dto.pilo_amount);
        pilo_wallet.balance = p_after;
        pilo_wallet.updated_at = now;
        let saved_pilo_wallet = self.pilo.save_central(pilo_wallet).await?;

        let _ = self
            .pilo
            .save_tx(PiloTransaction {
                id: Uuid::new_v4(),
                user_id,
                mail_account_id: None,
                tx_type: PiloTransactionType::ConvertFromWallet,
                status: PiloTransactionStatus::Committed,
                amount: dto.pilo_amount,
                balance_before: p_before,
                balance_after: p_after,
                parent_transaction_id: None,
                wallet_transaction_id: Some(wallet_tx.id),
                mail_log_id: None,
                description: Some("Converted IRR wallet balance to central pilo".to_string()),
                meta: json!({
                    "piloUnitPrice": tariffs.pilo_unit_price,
                    "costIrr": cost_irr
                }),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await?;

        let account_pilo_balances = self.pilo.list_account_balances(Some(user_id)).await?;
        Ok(UserAssetSummary {
            wallet: saved_wallet,
            pilo_wallet: saved_pilo_wallet,
            account_pilo_balances,
            tariffs,
        })
    }

    pub async fn allocate_pilo_to_account(
        &self,
        user_id: Uuid,
        dto: AllocatePiloToAccountDto,
    ) -> Result<MailAccountPiloBalance, AppError> {
        if dto.pilo_amount <= 0 {
            return Err(AppError::validation_single(
                "piloAmount",
                "Pilo amount must be greater than 0.",
            ));
        }

        let account = self
            .mail_accounts
            .find_by_id(dto.mail_account_id)
            .await?
            .ok_or_else(|| AppError::NotFound("MailAccount".to_string()))?;
        if account.user_id != user_id {
            return Err(AppError::NotFound("MailAccount".to_string()));
        }

        let (_, mut central) = self.ensure_user_wallets(user_id).await?;
        if central.balance < dto.pilo_amount {
            return Err(AppError::validation_single(
                "piloAmount",
                format!(
                    "Insufficient central pilo balance ({}) to allocate {} pilo.",
                    central.balance, dto.pilo_amount
                ),
            ));
        }

        let now = Utc::now();
        let c_before = central.balance;
        let c_after = c_before - dto.pilo_amount;
        central.balance = c_after;
        central.updated_at = now;
        self.pilo.save_central(central).await?;

        let out_tx = self
            .pilo
            .save_tx(PiloTransaction {
                id: Uuid::new_v4(),
                user_id,
                mail_account_id: Some(account.id),
                tx_type: PiloTransactionType::AllocateToAccount,
                status: PiloTransactionStatus::Committed,
                amount: -dto.pilo_amount,
                balance_before: c_before,
                balance_after: c_after,
                parent_transaction_id: None,
                wallet_transaction_id: None,
                mail_log_id: None,
                description: Some(format!("Allocated {} pilo to {}", dto.pilo_amount, account.email)),
                meta: json!({ "mailAccountEmail": account.email }),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await?;

        let mut acc_balance = self.ensure_account_pilo_balance(user_id, account.id).await?;
        let a_before = acc_balance.balance;
        let a_after = a_before.saturating_add(dto.pilo_amount);
        acc_balance.balance = a_after;
        acc_balance.last_allocated_balance = a_after;
        acc_balance.low_balance_alert_sent = false;
        acc_balance.updated_at = now;
        let saved_acc_balance = self.pilo.save_account_balance(acc_balance).await?;

        let _ = self
            .pilo
            .save_tx(PiloTransaction {
                id: Uuid::new_v4(),
                user_id,
                mail_account_id: Some(account.id),
                tx_type: PiloTransactionType::ReceiveFromCentral,
                status: PiloTransactionStatus::Committed,
                amount: dto.pilo_amount,
                balance_before: a_before,
                balance_after: a_after,
                parent_transaction_id: Some(out_tx.id),
                wallet_transaction_id: None,
                mail_log_id: None,
                description: Some(format!("Received {} pilo from central pilo wallet", dto.pilo_amount)),
                meta: json!({ "mailAccountEmail": account.email }),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await?;

        Ok(saved_acc_balance)
    }

    pub async fn credit_irr_wallet(
        &self,
        user_id: Uuid,
        amount_irr: i64,
        tx_type: WalletTransactionType,
        idempotency_key: Option<String>,
        reference_type: Option<String>,
        reference_id: Option<Uuid>,
        description: Option<String>,
        meta: serde_json::Value,
    ) -> Result<WalletTransaction, AppError> {
        if amount_irr <= 0 {
            return Err(AppError::validation_single(
                "amount",
                "Credit amount must be greater than 0.",
            ));
        }

        if let Some(ref key) = idempotency_key {
            if let Some(existing) = self.wallets.find_tx_by_idempotency_key(key).await? {
                return Ok(existing);
            }
        }

        let (mut wallet, _) = self.ensure_user_wallets(user_id).await?;
        let now = Utc::now();
        let before = wallet.balance_irr;
        let after = before.saturating_add(amount_irr);
        wallet.balance_irr = after;
        if after >= 0 {
            wallet.debt_started_at = None;
            wallet.last_debt_warning_day = None;
        }
        wallet.updated_at = now;
        let saved_wallet = self.wallets.save(wallet).await?;

        let tx = self
            .wallets
            .save_tx(WalletTransaction {
                id: Uuid::new_v4(),
                wallet_id: saved_wallet.id,
                user_id,
                tx_type,
                amount_irr,
                balance_before: before,
                balance_after: after,
                idempotency_key,
                reference_type,
                reference_id,
                description,
                meta,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await?;

        if after >= 0 {
            self.restore_debt_revoked_domains(user_id, now).await?;
        }

        Ok(tx)
    }

    async fn restore_debt_revoked_domains(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), AppError> {
        let domains = self
            .managed_domains
            .list_domains(Some(user_id), TrashFilter::ActiveOnly)
            .await?;
        for mut dom in domains {
            if !dom.admin_permit
                && dom.meta.get("revokedForDebt").and_then(|v| v.as_bool()) == Some(true)
            {
                dom.admin_permit = true;
                if let Some(obj) = dom.meta.as_object_mut() {
                    obj.remove("revokedForDebt");
                }
                dom.updated_at = now;
                let _ = self.managed_domains.save_domain(dom).await?;
            }
        }
        Ok(())
    }

    pub async fn admin_gift(&self, dto: AdminGiftAssetDto) -> Result<serde_json::Value, AppError> {
        if dto.amount <= 0 {
            return Err(AppError::validation_single(
                "amount",
                "Gift amount must be greater than 0.",
            ));
        }

        let kind = dto.asset_type.trim().to_ascii_lowercase();
        let desc = dto
            .description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| "Admin gift credit".to_string());

        match kind.as_str() {
            "irr" => {
                let tx = self
                    .credit_irr_wallet(
                        dto.user_id,
                        dto.amount,
                        WalletTransactionType::AdminGift,
                        None,
                        Some("admin_gift".to_string()),
                        None,
                        Some(desc.clone()),
                        json!({ "giftAsset": "irr", "amount": dto.amount }),
                    )
                    .await?;
                let _ = self
                    .notifications
                    .notify_user(
                        dto.user_id,
                        "admin_gift",
                        "Wallet Gift Credited",
                        &format!("{} IRR has been added to your wallet.", dto.amount),
                        json!({ "walletTransactionId": tx.id, "amountIrr": dto.amount }),
                    )
                    .await;
                let summary = self.get_user_summary(dto.user_id).await?;
                Ok(json!({ "walletTransaction": tx, "summary": summary }))
            }
            "pilo" => {
                let (_, mut central) = self.ensure_user_wallets(dto.user_id).await?;
                let now = Utc::now();
                let before = central.balance;
                let after = before.saturating_add(dto.amount);
                central.balance = after;
                central.updated_at = now;
                self.pilo.save_central(central).await?;

                let tx = self
                    .pilo
                    .save_tx(PiloTransaction {
                        id: Uuid::new_v4(),
                        user_id: dto.user_id,
                        mail_account_id: None,
                        tx_type: PiloTransactionType::AdminGift,
                        status: PiloTransactionStatus::Committed,
                        amount: dto.amount,
                        balance_before: before,
                        balance_after: after,
                        parent_transaction_id: None,
                        wallet_transaction_id: None,
                        mail_log_id: None,
                        description: Some(desc),
                        meta: json!({ "giftAsset": "pilo", "amount": dto.amount }),
                        created_at: now,
                        updated_at: now,
                        deleted_at: None,
                    })
                    .await?;
                let _ = self
                    .notifications
                    .notify_user(
                        dto.user_id,
                        "admin_gift",
                        "Pilo Gift Credited",
                        &format!("{} pilo tokens have been added to your central pilo balance.", dto.amount),
                        json!({ "piloTransactionId": tx.id, "amountPilo": dto.amount }),
                    )
                    .await;
                let summary = self.get_user_summary(dto.user_id).await?;
                Ok(json!({ "piloTransaction": tx, "summary": summary }))
            }
            _ => Err(AppError::validation_single(
                "assetType",
                "assetType must be 'irr' or 'pilo'.",
            )),
        }
    }

    pub async fn ensure_attachment_wallet_capacity(&self, user_id: Uuid) -> Result<(), AppError> {
        let tariffs = self.get_tariffs().await?;
        let min_irr = tariffs.min_attachment_wallet_irr();
        if min_irr <= 0 {
            return Ok(());
        }
        let (wallet, _) = self.ensure_user_wallets(user_id).await?;
        if wallet.balance_irr < min_irr {
            return Err(AppError::validation_single(
                "attachments",
                format!(
                    "Insufficient IRR wallet balance ({} IRR). At least {} IRR is required to upload attachments.",
                    wallet.balance_irr, min_irr
                ),
            ));
        }
        Ok(())
    }

    pub async fn hold_pilo_for_send(
        &self,
        user_id: Uuid,
        mail_account_id: Uuid,
        mail_log_id: Uuid,
    ) -> Result<Option<PiloTransaction>, AppError> {
        let tariffs = self.get_tariffs().await?;
        let cost = tariffs.mail_send_pilo_cost;
        if cost <= 0 {
            return Ok(None);
        }

        let mut acc_balance = self
            .ensure_account_pilo_balance(user_id, mail_account_id)
            .await?;

        if acc_balance.balance < cost {
            if let Some(mut account) = self.mail_accounts.find_by_id(mail_account_id).await? {
                if account.status == MailAccountStatus::Active {
                    account.status = MailAccountStatus::Inactive;
                    account.updated_at = Utc::now();
                    let _ = self.mail_accounts.save(account.clone()).await;
                    let _ = self
                        .notifications
                        .notify_user(
                            user_id,
                            "pilo_exhausted",
                            "Mail Account Deactivated (Insufficient Pilo)",
                            &format!(
                                "Mail account {} has insufficient pilo balance ({} < {}) and was set to inactive. Recharge pilo and reactivate the account.",
                                account.email, acc_balance.balance, cost
                            ),
                            json!({
                                "mailAccountId": account.id,
                                "email": account.email,
                                "balance": acc_balance.balance,
                                "requiredCost": cost
                            }),
                        )
                        .await;
                }
            }
            return Err(AppError::validation_single(
                "mailAccountId",
                format!(
                    "Insufficient pilo balance ({} < {}) for this mail account.",
                    acc_balance.balance, cost
                ),
            ));
        }

        let now = Utc::now();
        let before = acc_balance.balance;
        let after = before - cost;
        acc_balance.balance = after;
        acc_balance.updated_at = now;
        self.pilo.save_account_balance(acc_balance).await?;

        let tx = self
            .pilo
            .save_tx(PiloTransaction {
                id: Uuid::new_v4(),
                user_id,
                mail_account_id: Some(mail_account_id),
                tx_type: PiloTransactionType::MailSendCharge,
                status: PiloTransactionStatus::Held,
                amount: -cost,
                balance_before: before,
                balance_after: after,
                parent_transaction_id: None,
                wallet_transaction_id: None,
                mail_log_id: Some(mail_log_id),
                description: Some("Held pilo for outbound email dispatch".to_string()),
                meta: json!({
                    "mailSendPiloCost": cost,
                    "piloUnitPrice": tariffs.pilo_unit_price
                }),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .await?;

        Ok(Some(tx))
    }

    pub async fn commit_held_pilo(&self, held_tx_id: Uuid) -> Result<(), AppError> {
        let Some(mut tx) = self.pilo.find_tx_by_id(held_tx_id).await? else {
            return Ok(());
        };
        if tx.status != PiloTransactionStatus::Held {
            return Ok(());
        }
        let now = Utc::now();
        tx.status = PiloTransactionStatus::Committed;
        tx.updated_at = now;
        self.pilo.save_tx(tx.clone()).await?;

        if let Some(mail_account_id) = tx.mail_account_id {
            if let Some(mut acc_balance) = self.pilo.find_account_balance(mail_account_id).await? {
                if acc_balance.balance == 0 {
                    if let Some(mut account) = self.mail_accounts.find_by_id(mail_account_id).await? {
                        if account.status == MailAccountStatus::Active {
                            account.status = MailAccountStatus::Inactive;
                            account.updated_at = now;
                            let _ = self.mail_accounts.save(account.clone()).await;
                        }
                        let _ = self
                            .notifications
                            .notify_user(
                                tx.user_id,
                                "pilo_exhausted",
                                "Mail Account Pilo Balance Exhausted",
                                &format!(
                                    "Mail account {} reached 0 pilo and was set to inactive. Allocate more pilo and reactivate it.",
                                    account.email
                                ),
                                json!({ "mailAccountId": mail_account_id, "email": account.email }),
                            )
                            .await;
                    }
                } else if acc_balance.last_allocated_balance > 0
                    && acc_balance.balance * 10 <= acc_balance.last_allocated_balance
                    && !acc_balance.low_balance_alert_sent
                {
                    acc_balance.low_balance_alert_sent = true;
                    acc_balance.updated_at = now;
                    let saved_bal = self.pilo.save_account_balance(acc_balance).await?;
                    let email_label = self
                        .mail_accounts
                        .find_by_id(mail_account_id)
                        .await?
                        .map(|a| a.email)
                        .unwrap_or_else(|| mail_account_id.to_string());
                    let _ = self
                        .notifications
                        .notify_user(
                            tx.user_id,
                            "pilo_low_balance",
                            "Low Mail Account Pilo Balance (< 10%)",
                            &format!(
                                "Mail account {} pilo balance dropped to {} (under 10% of last recharge {}).",
                                email_label, saved_bal.balance, saved_bal.last_allocated_balance
                            ),
                            json!({
                                "mailAccountId": mail_account_id,
                                "balance": saved_bal.balance,
                                "lastAllocatedBalance": saved_bal.last_allocated_balance
                            }),
                        )
                        .await;
                }
            }
        }
        Ok(())
    }

    pub async fn refund_held_pilo(&self, held_tx_id: Uuid, reason: &str) -> Result<(), AppError> {
        let Some(mut held_tx) = self.pilo.find_tx_by_id(held_tx_id).await? else {
            return Ok(());
        };
        if held_tx.status != PiloTransactionStatus::Held {
            return Ok(());
        }

        let refund_amount = (-held_tx.amount).max(0);
        let now = Utc::now();
        held_tx.status = PiloTransactionStatus::Refunded;
        held_tx.updated_at = now;
        self.pilo.save_tx(held_tx.clone()).await?;

        if refund_amount == 0 {
            return Ok(());
        }

        if let Some(mail_account_id) = held_tx.mail_account_id {
            let mut acc_balance = self
                .ensure_account_pilo_balance(held_tx.user_id, mail_account_id)
                .await?;
            let before = acc_balance.balance;
            let after = before.saturating_add(refund_amount);
            acc_balance.balance = after;
            acc_balance.updated_at = now;
            self.pilo.save_account_balance(acc_balance).await?;

            let _ = self
                .pilo
                .save_tx(PiloTransaction {
                    id: Uuid::new_v4(),
                    user_id: held_tx.user_id,
                    mail_account_id: Some(mail_account_id),
                    tx_type: PiloTransactionType::Refund,
                    status: PiloTransactionStatus::Committed,
                    amount: refund_amount,
                    balance_before: before,
                    balance_after: after,
                    parent_transaction_id: Some(held_tx.id),
                    wallet_transaction_id: None,
                    mail_log_id: held_tx.mail_log_id,
                    description: Some(format!("Refunded held pilo due to dispatch failure: {reason}")),
                    meta: json!({ "reason": reason }),
                    created_at: now,
                    updated_at: now,
                    deleted_at: None,
                })
                .await?;
        }
        Ok(())
    }

    pub async fn reconcile_stale_held_pilo(
        &self,
        mail_logs: &dyn MailLogRepository,
        older_than: DateTime<Utc>,
    ) -> Result<usize, AppError> {
        let stale = self.pilo.list_stale_held_txs(older_than).await?;
        let mut resolved = 0usize;
        for tx in stale {
            let should_commit = match tx.mail_log_id {
                Some(log_id) => matches!(
                    mail_logs.find_by_id(log_id).await?,
                    Some(log) if matches!(log.status, MailLogStatus::Delivered | MailLogStatus::DryRun)
                ),
                None => false,
            };
            if should_commit {
                self.commit_held_pilo(tx.id).await?;
            } else {
                self.refund_held_pilo(tx.id, "stale_held_reconciliation")
                    .await?;
            }
            resolved += 1;
        }
        Ok(resolved)
    }
}
