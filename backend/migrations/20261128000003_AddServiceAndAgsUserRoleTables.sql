-- Add service & deleted_at to endpoints, deleted_at to permissions, and create AGS user/role/pivot tables

ALTER TABLE endpoints
    ADD COLUMN service VARCHAR(32) NOT NULL DEFAULT 'mail',
    ADD COLUMN deleted_at TIMESTAMPTZ NULL,
    DROP CONSTRAINT uq_endpoints_method_path,
    ADD CONSTRAINT chk_endpoints_service CHECK (service IN ('ags', 'mail'));

CREATE UNIQUE INDEX uq_endpoints_method_path_active
    ON endpoints(method, path) WHERE deleted_at IS NULL;
CREATE INDEX idx_endpoints_service
    ON endpoints(service) WHERE deleted_at IS NULL;

ALTER TABLE permissions
    ADD COLUMN deleted_at TIMESTAMPTZ NULL,
    DROP CONSTRAINT uq_permissions_key;

CREATE UNIQUE INDEX uq_permissions_key_active
    ON permissions(key) WHERE deleted_at IS NULL;

CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    username VARCHAR(150) NOT NULL,
    email VARCHAR(255) NULL,
    country_code VARCHAR(16) NULL,
    phone VARCHAR(32) NULL,
    password VARCHAR(255) NOT NULL,
    status VARCHAR(32) NOT NULL DEFAULT 'active',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    CONSTRAINT chk_users_status CHECK (status IN ('active', 'inactive'))
);

CREATE UNIQUE INDEX uq_users_username_active
    ON users(username) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX uq_users_email_active
    ON users(email) WHERE deleted_at IS NULL AND email IS NOT NULL;
CREATE UNIQUE INDEX uq_users_phone_active
    ON users(phone) WHERE deleted_at IS NULL AND phone IS NOT NULL;

CREATE TABLE roles (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    key VARCHAR(150) NOT NULL,
    title VARCHAR(200) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL
);

CREATE UNIQUE INDEX uq_roles_key_active
    ON roles(key) WHERE deleted_at IS NULL;

CREATE TABLE role_user (
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, user_id)
);

CREATE INDEX idx_role_user_user_id ON role_user(user_id);

CREATE TABLE permission_user (
    permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    PRIMARY KEY (permission_id, user_id)
);

CREATE INDEX idx_permission_user_user_id ON permission_user(user_id);
