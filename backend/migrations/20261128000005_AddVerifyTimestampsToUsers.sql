-- Add nullable email_verify_at and phone_verify_at columns to users, and allow nullable username for email-only registrations

ALTER TABLE users
    ADD COLUMN email_verify_at TIMESTAMPTZ NULL,
    ADD COLUMN phone_verify_at TIMESTAMPTZ NULL,
    ALTER COLUMN username DROP NOT NULL;

DROP INDEX IF EXISTS uq_users_username_active;
CREATE UNIQUE INDEX uq_users_username_active
    ON users(username) WHERE deleted_at IS NULL AND username IS NOT NULL;
