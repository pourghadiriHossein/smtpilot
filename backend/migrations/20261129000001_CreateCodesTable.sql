-- Create AGS codes table for OTP / verification / reset codes

CREATE TABLE codes (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NULL REFERENCES users(id) ON DELETE SET NULL,
    destination VARCHAR(255) NOT NULL,
    ip VARCHAR(64) NULL,
    language VARCHAR(16) NOT NULL,
    type VARCHAR(16) NOT NULL,
    value VARCHAR(255) NOT NULL,
    expired_at TIMESTAMPTZ NULL,
    used_at TIMESTAMPTZ NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'valid',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    CONSTRAINT chk_codes_language CHECK (language IN ('en', 'fa')),
    CONSTRAINT chk_codes_type CHECK (type IN ('email', 'sms')),
    CONSTRAINT chk_codes_status CHECK (status IN ('valid', 'invalid'))
);

CREATE INDEX idx_codes_user_id
    ON codes(user_id) WHERE deleted_at IS NULL AND user_id IS NOT NULL;
CREATE INDEX idx_codes_destination
    ON codes(destination) WHERE deleted_at IS NULL;
