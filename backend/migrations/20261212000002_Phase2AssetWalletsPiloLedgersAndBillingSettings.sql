-- Phase 2: Asset service (PlatformService::Asset), IRR wallets, immutable wallet ledger,
-- central & per-account pilo balances, pilo transactions (held/committed/refunded), and billing settings.

-- 1. Expand endpoints.service check constraint to include 'asset'
DO $$
DECLARE
    r RECORD;
BEGIN
    FOR r IN
        SELECT conname
        FROM pg_constraint
        WHERE conrelid = 'endpoints'::regclass
          AND contype = 'c'
          AND pg_get_constraintdef(oid) LIKE '%service%'
    LOOP
        EXECUTE format('ALTER TABLE endpoints DROP CONSTRAINT %I', r.conname);
    END LOOP;
END $$;

ALTER TABLE endpoints
    ADD CONSTRAINT chk_endpoints_service
    CHECK (service IN ('ags', 'domain', 'mail', 'asset'));

-- 2. Expand settings.category check constraint to include 'billing'
DO $$
DECLARE
    r RECORD;
BEGIN
    FOR r IN
        SELECT conname
        FROM pg_constraint
        WHERE conrelid = 'settings'::regclass
          AND contype = 'c'
          AND pg_get_constraintdef(oid) LIKE '%category%'
    LOOP
        EXECUTE format('ALTER TABLE settings DROP CONSTRAINT %I', r.conname);
    END LOOP;
END $$;

ALTER TABLE settings
    ADD CONSTRAINT chk_settings_category
    CHECK (category IN ('general', 'dns', 'seo', 'ssl', 'security', 'mail', 'notifications', 'billing'));

-- 3. wallets: per-user IRR wallet (balance_irr may become negative during hourly storage billing)
CREATE TABLE IF NOT EXISTS wallets (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    currency VARCHAR(16) NOT NULL DEFAULT 'IRR',
    balance_irr BIGINT NOT NULL DEFAULT 0,
    status VARCHAR(24) NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'frozen')),
    debt_started_at TIMESTAMPTZ,
    last_debt_warning_day SMALLINT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_wallets_user_id_active
    ON wallets (user_id)
    WHERE deleted_at IS NULL;

-- 4. wallet_transactions: immutable +/- IRR ledger
CREATE TABLE IF NOT EXISTS wallet_transactions (
    id UUID PRIMARY KEY,
    wallet_id UUID NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    tx_type VARCHAR(40) NOT NULL CHECK (
        tx_type IN ('deposit', 'storage_hourly_charge', 'pilo_purchase', 'admin_gift', 'admin_adjustment', 'refund')
    ),
    amount_irr BIGINT NOT NULL,
    balance_before BIGINT NOT NULL,
    balance_after BIGINT NOT NULL,
    idempotency_key VARCHAR(200),
    reference_type VARCHAR(64),
    reference_id UUID,
    description TEXT,
    meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_wallet_tx_idempotency_active
    ON wallet_transactions (idempotency_key)
    WHERE deleted_at IS NULL AND idempotency_key IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_wallet_tx_user_created
    ON wallet_transactions (user_id, created_at DESC)
    WHERE deleted_at IS NULL;

-- 5. pilo_wallets: central non-negative pilo balance per user
CREATE TABLE IF NOT EXISTS pilo_wallets (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    balance BIGINT NOT NULL DEFAULT 0 CHECK (balance >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_pilo_wallets_user_id_active
    ON pilo_wallets (user_id)
    WHERE deleted_at IS NULL;

-- 6. mail_account_pilo_balances: non-negative pilo balance per mailbox
CREATE TABLE IF NOT EXISTS mail_account_pilo_balances (
    id UUID PRIMARY KEY,
    mail_account_id UUID NOT NULL REFERENCES mail_accounts(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    balance BIGINT NOT NULL DEFAULT 0 CHECK (balance >= 0),
    last_allocated_balance BIGINT NOT NULL DEFAULT 0 CHECK (last_allocated_balance >= 0),
    low_balance_alert_sent BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_mail_account_pilo_active
    ON mail_account_pilo_balances (mail_account_id)
    WHERE deleted_at IS NULL;

-- 7. pilo_transactions: immutable +/- pilo ledger with hold/commit/refund support
CREATE TABLE IF NOT EXISTS pilo_transactions (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    mail_account_id UUID REFERENCES mail_accounts(id) ON DELETE SET NULL,
    tx_type VARCHAR(40) NOT NULL CHECK (
        tx_type IN (
            'convert_from_wallet',
            'allocate_to_account',
            'receive_from_central',
            'mail_send_charge',
            'refund',
            'admin_gift'
        )
    ),
    status VARCHAR(24) NOT NULL DEFAULT 'committed' CHECK (status IN ('held', 'committed', 'refunded')),
    amount BIGINT NOT NULL,
    balance_before BIGINT NOT NULL,
    balance_after BIGINT NOT NULL,
    parent_transaction_id UUID REFERENCES pilo_transactions(id) ON DELETE SET NULL,
    wallet_transaction_id UUID REFERENCES wallet_transactions(id) ON DELETE SET NULL,
    mail_log_id UUID REFERENCES mail_logs(id) ON DELETE SET NULL,
    description TEXT,
    meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_pilo_tx_user_created
    ON pilo_transactions (user_id, created_at DESC)
    WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_pilo_tx_held
    ON pilo_transactions (status, created_at)
    WHERE deleted_at IS NULL AND status = 'held';
