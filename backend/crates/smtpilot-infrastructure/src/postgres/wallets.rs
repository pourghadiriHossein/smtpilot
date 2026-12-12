use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use smtpilot_domain::{AppError, TrashFilter, Wallet, WalletRepository, WalletTransaction};

use super::codec::{
    trash_sql, wallet_status_from_db, wallet_status_to_db, wallet_tx_type_from_db,
    wallet_tx_type_to_db,
};
use super::error::map_db_error;
use super::PgStore;

const WALLET_COLUMNS: &str = "id, user_id, currency, balance_irr, status, debt_started_at, \
    last_debt_warning_day, created_at, updated_at, deleted_at";

const WALLET_TX_COLUMNS: &str = "id, wallet_id, user_id, tx_type, amount_irr, balance_before, \
    balance_after, idempotency_key, reference_type, reference_id, description, meta, \
    created_at, updated_at, deleted_at";

fn row_to_wallet(row: &sqlx::postgres::PgRow) -> Result<Wallet, AppError> {
    let status_raw: String = row.get("status");
    Ok(Wallet {
        id: row.get("id"),
        user_id: row.get("user_id"),
        currency: row.get("currency"),
        balance_irr: row.get("balance_irr"),
        status: wallet_status_from_db(&status_raw)?,
        debt_started_at: row.get("debt_started_at"),
        last_debt_warning_day: row.get("last_debt_warning_day"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

fn row_to_wallet_tx(row: &sqlx::postgres::PgRow) -> Result<WalletTransaction, AppError> {
    let type_raw: String = row.get("tx_type");
    Ok(WalletTransaction {
        id: row.get("id"),
        wallet_id: row.get("wallet_id"),
        user_id: row.get("user_id"),
        tx_type: wallet_tx_type_from_db(&type_raw)?,
        amount_irr: row.get("amount_irr"),
        balance_before: row.get("balance_before"),
        balance_after: row.get("balance_after"),
        idempotency_key: row.get("idempotency_key"),
        reference_type: row.get("reference_type"),
        reference_id: row.get("reference_id"),
        description: row.get("description"),
        meta: row.get("meta"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    })
}

#[async_trait]
impl WalletRepository for PgStore {
    async fn find_by_user_id(&self, user_id: Uuid) -> Result<Option<Wallet>, AppError> {
        let sql = format!(
            "SELECT {} FROM wallets WHERE user_id = $1 AND deleted_at IS NULL LIMIT 1",
            WALLET_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(row_to_wallet).transpose()
    }

    async fn list_all(&self) -> Result<Vec<Wallet>, AppError> {
        let sql = format!(
            "SELECT {} FROM wallets WHERE deleted_at IS NULL ORDER BY created_at DESC",
            WALLET_COLUMNS
        );
        let rows = sqlx::query(&sql)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        rows.iter().map(row_to_wallet).collect()
    }

    async fn save(&self, wallet: Wallet) -> Result<Wallet, AppError> {
        let sql = format!(
            "INSERT INTO wallets ({cols}) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             ON CONFLICT (id) DO UPDATE SET \
                currency = EXCLUDED.currency, \
                balance_irr = EXCLUDED.balance_irr, \
                status = EXCLUDED.status, \
                debt_started_at = EXCLUDED.debt_started_at, \
                last_debt_warning_day = EXCLUDED.last_debt_warning_day, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = WALLET_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(wallet.id)
            .bind(wallet.user_id)
            .bind(&wallet.currency)
            .bind(wallet.balance_irr)
            .bind(wallet_status_to_db(wallet.status))
            .bind(wallet.debt_started_at)
            .bind(wallet.last_debt_warning_day)
            .bind(wallet.created_at)
            .bind(wallet.updated_at)
            .bind(wallet.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        row_to_wallet(&row)
    }

    async fn find_tx_by_idempotency_key(
        &self,
        key: &str,
    ) -> Result<Option<WalletTransaction>, AppError> {
        let sql = format!(
            "SELECT {} FROM wallet_transactions \
             WHERE idempotency_key = $1 AND deleted_at IS NULL LIMIT 1",
            WALLET_TX_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(key)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(row_to_wallet_tx).transpose()
    }

    async fn save_tx(&self, tx: WalletTransaction) -> Result<WalletTransaction, AppError> {
        let sql = format!(
            "INSERT INTO wallet_transactions ({cols}) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15) \
             ON CONFLICT (id) DO UPDATE SET \
                meta = EXCLUDED.meta, \
                updated_at = EXCLUDED.updated_at, \
                deleted_at = EXCLUDED.deleted_at \
             RETURNING {cols}",
            cols = WALLET_TX_COLUMNS
        );
        let row = sqlx::query(&sql)
            .bind(tx.id)
            .bind(tx.wallet_id)
            .bind(tx.user_id)
            .bind(wallet_tx_type_to_db(tx.tx_type))
            .bind(tx.amount_irr)
            .bind(tx.balance_before)
            .bind(tx.balance_after)
            .bind(&tx.idempotency_key)
            .bind(&tx.reference_type)
            .bind(tx.reference_id)
            .bind(&tx.description)
            .bind(&tx.meta)
            .bind(tx.created_at)
            .bind(tx.updated_at)
            .bind(tx.deleted_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error)?;
        row_to_wallet_tx(&row)
    }

    async fn list_txs(
        &self,
        user_id: Option<Uuid>,
        trash: TrashFilter,
    ) -> Result<Vec<WalletTransaction>, AppError> {
        let trash_cond = trash_sql(trash);
        let sql = format!(
            "SELECT {} FROM wallet_transactions \
             WHERE {} \
               AND ($1::uuid IS NULL OR user_id = $1) \
             ORDER BY created_at DESC",
            WALLET_TX_COLUMNS, trash_cond
        );
        let rows = sqlx::query(&sql)
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_error)?;
        rows.iter().map(row_to_wallet_tx).collect()
    }
}
