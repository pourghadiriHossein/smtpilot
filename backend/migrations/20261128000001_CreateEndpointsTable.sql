-- Create endpoints registry table

CREATE TABLE endpoints (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    method VARCHAR(16) NOT NULL,
    path VARCHAR(255) NOT NULL,
    need_authentication BOOLEAN NOT NULL DEFAULT FALSE,
    need_authorization BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_endpoints_method_path UNIQUE (method, path),
    CONSTRAINT chk_endpoints_method CHECK (method IN ('get', 'post', 'put', 'patch', 'delete')),
    CONSTRAINT chk_endpoints_auth_consistency CHECK (NOT need_authorization OR need_authentication)
);
