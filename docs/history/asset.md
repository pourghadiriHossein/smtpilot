# Asset Service, Wallets, Pilo & Hourly Storage Billing History

## 2026-12-12 — Phase 2: Asset Service (`PlatformService::Asset`), Wallets, Pilo Ledgers & Hourly Storage Billing

### Scope & Decisions
- Added `PlatformService::Asset` (`asset`) and `SettingCategory::Billing` (`billing`) to decouple financial ledgers, IRR storage billing, and Pilo send-token accounting from core mail dispatch.
- Introduced integer IRR wallets (`wallets` + immutable `wallet_transactions` ledger with `idempotency_key`):
  - Wallets start at `0 IRR` and may go negative (`balance_irr < 0`) solely through hourly storage billing.
  - Hourly storage calculations (`StorageBillingService`) aggregate only active user billable attachment media (`owner_scope = 'user' AND is_billable = true`), apply `billing.storage_unit_mb` and `billing.storage_price_per_unit_hour`, and **floor** fractional units in the customer's favor.
  - Idempotent hourly keys (`storage_hourly:{user_id}:{YYYY-MM-DDTHH}`) prevent double billing in any hour, while saving full rate/byte snapshots into `wallet_transactions.meta`.
- Enforced 5-day debt grace period & >10 MB domain blocking:
  - When a user's wallet is negative (`balance_irr < 0`) and their billable attachment footprint exceeds `billing.debt_domain_block_threshold_mb` (default `10 MB`), all permitted user domains lose `admin_permit` (`meta["revokedForDebt"] = true`).
  - Repaying debt back to `>= 0 IRR` clears `debt_started_at` / `last_debt_warning_day` and automatically restores `admin_permit` on domains flagged with `revokedForDebt`.
  - Daily grace countdown notifications are sent for `billing.debt_grace_days` (default `5` days); upon reaching day 5 while still in debt, billable `media` rows for that user are soft-deleted and purged in the background to halt further charges.
- Added central `pilo_wallets` and per-mailbox `mail_account_pilo_balances` backed by immutable `pilo_transactions`:
  - Pilo balances are strictly non-negative integers.
  - Users convert IRR to central Pilo using `billing.pilo_unit_price` and perform 1-way allocation (`convert` -> `allocate-pilo`) from central Pilo to a specific mailbox (no mailbox-to-mailbox or reverse transfers).
  - Sending mail via `MailSendService` checks wallet capacity against `billing.max_attachment_mb * ceil/hour` tariff (`min_attachment_wallet_irr`) before attachments, holds `billing.mail_send_pilo_cost` Pilo (`tx_type = 'mail_send_charge', status = 'held'`), commits (`status = 'committed'`) upon delivery, or issues a compensating `refund` linked by `parent_transaction_id` on send failure. Stale held records are reconciled via `reconcile_held_pilo` (`reconcile_held_pilo` job queue & background loop).
  - Reaching `<= 10%` of `last_allocated_balance` triggers a one-time `pilo_low_balance` notification; hitting `0` deactivates the `mail_account` to `inactive` with a `pilo_exhausted` alert.
- Added `POST /api/v1/asset/gift` (admin IRR/Pilo credit), `PATCH /api/v1/settings/{id}` tariff change notifications (`notify_pricing_changes == true`), and frontend `AssetPanel` (`/dashboard/asset` & `/admin/asset`).

### Key Migrations & Files
- Migration: `backend/migrations/20261212000002_Phase2AssetWalletsPiloLedgersAndBillingSettings.sql`
- Settings seed: `backend/registries/settings.json` (`billing.*` keys)
- Domain: `smtpilot-domain/src/{enums.rs,entities.rs,repositories.rs}`
- Infrastructure: `smtpilot-infrastructure/src/postgres/{wallets.rs,pilo.rs,media.rs,codec.rs}` and `in_memory_store.rs`
- Application: `smtpilot-application/src/{asset_service.rs,storage_billing_service.rs,mail_send_service.rs,setting_service.rs,job_worker_service.rs}`
- API: `smtpilot-api/src/controllers/asset.rs`, `state.rs`, `main.rs`, `registries/{endpoints,permissions}.json`
- Frontend: `frontend/src/components/AssetPanel.tsx`, `SettingsPanel.tsx`, `UserDashboard.tsx`, `AdminDashboard.tsx`, `routing/routes.ts`, `services/api.ts`, `types/api.ts`, `i18n/{translations.ts,messages.json}`
