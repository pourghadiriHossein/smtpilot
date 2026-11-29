-- Create AGS settings table for runtime configuration and IP/domain access control

CREATE TABLE settings (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    category VARCHAR(32) NOT NULL,
    title VARCHAR(200) NOT NULL,
    key VARCHAR(150) NOT NULL,
    value TEXT NULL,
    meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    CONSTRAINT chk_settings_category CHECK (category IN ('general', 'dns', 'security', 'mail', 'notifications'))
);

CREATE UNIQUE INDEX uq_settings_key_active
    ON settings(key) WHERE deleted_at IS NULL;
CREATE INDEX idx_settings_category
    ON settings(category) WHERE deleted_at IS NULL;
