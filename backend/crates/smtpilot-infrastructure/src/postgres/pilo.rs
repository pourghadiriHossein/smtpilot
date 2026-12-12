use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, MailAccountPiloBalance, PiloRepository, PiloTransaction, PiloWallet,
};

use super::codec::{
    pilo_tx_status_from_db, pilo_tx_status_to_db, pilo_tx_type_from_db, pilo_tx_type_to_db,
};
use super::error::map_db_error;
use super::PgStore;

const PILO_WALLET_COLUMNS: &str = "id, user_id, balance, created_at, updated_at, deleted_at";
const ACCOUNT_PILO_COLUMNS: &str = "id, mail_account_id, user_id, balance, last_allocated_balance, \
    low_balance_alert_sent, created_at, updated_at, deleted_at";
const PILO_TX_COLUMNS: &str = "id, user_id, mail_account_id, tx_type, status, amount, \
    balance_before, balance_after, parent_transaction_id, wallet_transaction_id, mail_log_id, \
    description, meta, created_at, updated_at, deleted_at";

fn row_to_pilo_wallet(row: &sqlx::postgres::PgRow) -> PiloWallet {
    PiloWallet {
        id: row.get("id"),
        user_id: row.get("user_id"),
        balance: row.get("balance"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    }
}

fn row_to_account_pilo(row: &sqlx::postgres::PgRow) -> MailAccountPiloBalance {
    MailAccountPiloBalance {
        id: row.get("id"),
        mail_account_id: row.get("mail_account_id"),
        user_id: row.get("user_id"),
        balance: row.get("balance"),
        last_allocated_balance: row.get("last_allocated_balance"),
        low_balance_alert_sent: row.get("low_balance_alert_sent"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    }
}

fn row_to_pilo_tx(row: &sqlx::postgres::PgRow) -> Result<PiloTransaction, AppError> {
    let type_raw: String = row.get("tx_type");
    let status_raw: String = row.get("status");
    Ok(PiloTransaction {
        id: row.get("id"),
        user_id: row.get("user_id"),
        mail_account_id: row.get("mail_account_id"),
        tx_type: pilo_tx_type_from_db(&type_raw)?,
        status: pilo_tx_status_from_db(&status_raw)?,
        amount: row.get("amount"),
        balance_before: row.get("balance_before"),
        balance_after: row.get("balance_after"),
        parent_transaction_id: row.get("parent_transaction_id"),
        wallet_transaction_id: row.get("wallet_transaction_id"),
        mail_log_id: row.get("mail_log_id"),
        description: row.get("description"),
        meta: row.get("meta"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

#[async_trait]
impl PiloRepository for PgStore {
    async fn find_central_by_user_id(&self, user_id: Uuid) -> Result<Option<PiloWallet>, AppError> {
        let sql = format!(
            "SELECT {} FROM pilo_wallets WHERE user_id = $1 AND deleted_at IS NULL LIMIT 1",
            PILO_WALLET_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(row.as_ref().map(row_to_pilo_wallet))
    }

    async fn list_all_central(&self) -> Result<Vec<PiloWallet>, AppError> {
        let sql = format!(
            "SELECT {} FROM pilo_wallets WHERE deleted_at IS NULL ORDER BY created_at DESC",
            PILO_WALLET_COLUMNS
        );
        let rows = sqlx::query(&sql)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(rows.iter().map(row_to_pilo_wallet).collect())
    }

    async fn save_central(&self, wallet: PiloWallet) -> Result<PiloWallet, AppError> {
        let sql = format!(
            "INSERT INTO pilo_wallets ({cols}) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (id) DO UPDATE SET \
                balance = EXCLUDED.balance, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = PILO_WALLET_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(wallet.id)
            .bind(wallet.user_id)
            .bind(wallet.balance)
            .bind(wallet.created_at)
            .bind(wallet.updated_at)
            .bind(wallet.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(row_to_pilo_wallet(&row))
    }

    async fn find_account_balance(
        &self,
        mail_account_id: Uuid,
    ) -> Result<Option<MailAccountPiloBalance>, AppError> {
        let sql = format!(
            "SELECT {} FROM mail_account_pilo_balances \
             WHERE mail_account_id = $1 AND deleted_at IS NULL LIMIT 1",
            ACCOUNT_PILO_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(mail_account_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(row.as_ref().map(row_to_account_pilo))
    }

    async fn list_account_balances(
        &self,
        user_id: Option<Uuid>,
    ) -> Result<Vec<MailAccountPiloBalance>, AppError> {
        let sql = format!(
            "SELECT {} FROM mail_account_pilo_balances \
             WHERE deleted_at IS NULL \
               AND ($1::uuid IS NULL OR user_id = $1) \
             ORDER BY created_at DESC",
            ACCOUNT_PILO_COLUMNS
        );
        let rows = sqlx::query(&sql)
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(rows.iter().map(row_to_account_pilo).collect())
    }

    async fn save_account_balance(
        &self,
        balance: MailAccountPiloBalance,
    ) -> Result<MailAccountPiloBalance, AppError> {
        let sql = format!(
            "INSERT INTO mail_account_pilo_balances ({cols}) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) \
             ON CONFLICT (id) DO UPDATE SET \
                balance = EXCLUDED.balance, \
                last_allocated_balance = EXCLUDED.last_allocated_balance, \
                low_balance_alert_sent = EXCLUDED.low_balance_alert_sent, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = ACCOUNT_PILO_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(balance.id)
            .bind(balance.mail_account_id)
            .bind(balance.user_id)
            .bind(balance.balance)
            .bind(balance.last_allocated_balance)
            .bind(balance.low_balance_alert_sent)
            .bind(balance.created_at)
            .bind(balance.updated_at)
            .bind(balance.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(row_to_account_pilo(&row))
    }

    async fn save_tx(&self, tx: PiloTransaction) -> Result<PiloTransaction, AppError> {
        let sql = format!(
            "INSERT INTO pilo_transactions ({cols}) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16) \
             ON CONFLICT (id) DO UPDATE SET \
                status = EXCLUDED.status, \
                meta = EXCLUDED.meta, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = PILO_TX_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(tx.id)
            .bind(tx.user_id)
            .bind(tx.mail_account_id)
            .bind(pilo_tx_type_to_db(tx.tx_type))
            .bind(pilo_tx_status_to_db(tx.status))
            .bind(tx.amount)
            .bind(tx.balance_before)
            .bind(tx.balance_after)
            .bind(tx.parent_transaction_id)
            .bind(tx.wallet_transaction_id)
            .bind(tx.mail_log_id)
            .bind(&tx.description)
            .bind(&tx.meta)
            .bind(tx.created_at)
            .bind(tx.updated_at)
            .bind(tx.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        row_to_pilo_tx(&row)
    }

    async fn find_tx_by_id(&self, id: Uuid) -> Result<Option<PiloTransaction>, AppError> {
        let sql = format!(
            "SELECT {} FROM pilo_transactions WHERE id = $1 AND deleted_at IS NULL LIMIT 1",
            PILO_TX_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(row_to_pilo_tx).transpose()
    }

    async fn list_txs(
        &self,
        user_id: Option<Uuid>,
        mail_account_id: Option<Uuid>,
    ) -> Result<Vec<PiloTransaction>, AppError> {
        let sql = format!(
            "SELECT {} FROM pilo_transactions \
             WHERE deleted_at IS NULL \
               AND ($1::uuid IS NULL OR user_id = $1) \
               AND ($2::uuid IS NULL OR mail_account_id = $2) \
             ORDER BY created_at DESC",
            PILO_TX_COLUMNS
        );
        let rows = sqlx::query(&sql)
            .bind(user_id)
            .bind(mail_account_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        rows.iter().map(row_to_pilo_tx).collect()
    }

    async fn list_stale_held_txs(
        &self,
        older_than: DateTime<Utc>,
    ) -> Result<Vec<PiloTransaction>, AppError> {
        let sql = format!(
            "SELECT {} FROM pilo_transactions \
             WHERE deleted_at IS NULL \
               AND status = 'held' \
               AND created_at <= $1 \
             ORDER BY created_at ASC",
            PILO_TX_COLUMNS
        );
        let rows = sqlx::query(&sql)
            .bind(older_than)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        rows.iter().map(row_to_pilo_tx).collect()
    }
}
