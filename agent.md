# Agent Knowledge Base: smtpilot

This file serves as the definitive architectural reference for any AI agent working in `/home/pourghadirihossein/Desktop/smtpilot`. Read this file at the start of every task and update it at the end of every task.

## 📦 Domain Entities
- `Tenant` (`tenants`)
- `ApiKey` (`api_keys`)
- `IpPool` (`ip_pools`)
- `SendingIp` (`sending_ips`)
- `SendingDomain` (`sending_domains`)
- `EmailMessage` (`email_messages`)
- `Suppression` (`suppressions`)
- `WebhookEndpoint` (`webhook_endpoints`)
- `InboundEvent` (`inbound_events`)
- `Endpoint` (`endpoints`)
- `Permission` (`permissions`, `endpoint_permission`)
- `User` (`users`)
- `Role` (`roles`, `role_user`, `permission_user`)

## 🚀 API Endpoints (`/api/v1`)
- `Health`: `GET /api/v1/health`
- `Auth`: `POST /api/v1/auth/login`, `POST /api/v1/auth/forgot-password`, `GET /api/v1/auth/me`
- `Dashboard`: `GET /api/v1/dashboard/stats`
- `Tenants`: `GET|POST /api/v1/tenants`, `GET|PATCH|DELETE /api/v1/tenants/{id}`
- `ApiKeys`: `GET|POST /api/v1/api-keys`, `DELETE /api/v1/api-keys/{id}`
- `IpPools`: `GET|POST /api/v1/ip-pools`, `GET|PATCH|DELETE /api/v1/ip-pools/{id}`
- `SendingIps`: `GET|POST /api/v1/sending-ips`, `GET|PATCH|DELETE /api/v1/sending-ips/{id}`, `POST /api/v1/sending-ips/{id}/check-reputation`, `POST /api/v1/sending-ips/scan-subnet`
- `SendingDomains`: `GET|POST /api/v1/sending-domains`, `GET|PATCH|DELETE /api/v1/sending-domains/{id}`, `POST /api/v1/sending-domains/{id}/verify-dns`
- `EmailMessages`: `GET|POST /api/v1/email-messages`, `GET /api/v1/email-messages/{id}`, `POST /api/v1/email-messages/preview-mime`
- `Suppressions`: `GET|POST /api/v1/suppressions`, `DELETE /api/v1/suppressions/{id}`
- `WebhookEndpoints`: `GET|POST /api/v1/webhook-endpoints`, `PATCH|DELETE /api/v1/webhook-endpoints/{id}`
- `InboundEvents`: `GET|POST /api/v1/inbound-events`

## 📚 Documentation Map (`docs/`)
- **Database (`docs/database/`)**:
  - [tables_reference.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/database/tables_reference.md)
  - [data_types_and_relations.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/database/data_types_and_relations.md)
- **Technical (`docs/technical/`)**:
  - [architecture_and_solid.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/architecture_and_solid.md)
  - [antispam_and_deliverability.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/antispam_and_deliverability.md)
  - [inbound_bounce_and_fbl.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/inbound_bounce_and_fbl.md)
  - [deployment_and_installer.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/deployment_and_installer.md)
  - [local_dev_and_migrations.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/local_dev_and_migrations.md)
  - [query_and_result_builder.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/query_and_result_builder.md)
- **History (`docs/history/`)**:
  - [README.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/README.md) (per-entity conversation & decision logs)

## 📝 Recent Notes & Business Logic
- **Per-Entity Controllers Refactoring (2026-11-28)**:
  - Split monolithic `smtpilot-api/src/controllers.rs` into per-entity modules under `smtpilot-api/src/controllers/` (`health`, `auth`, `dashboard`, `tenants`, `api_keys`, `ip_pools`, `sending_ips`, `sending_domains`, `email_messages`, `suppressions`, `webhook_endpoints`, `inbound_events`), each owning its thin handlers and `register(EndpointRegistry)` definition, orchestrated via `controllers::register_all`.
- **One-Click AGS Auth, User Verification Columns, Light/Dark Frontend & Role-Based Dashboards (2026-11-28)**:
  - Added migration `backend/migrations/20261128000005_AddVerifyTimestampsToUsers.sql` (`email_verify_at`, `phone_verify_at`, nullable `username` with partial unique index).
  - Added `user` role in `backend/registries/role.json`, `UserRepository` (`PgStore` + `InMemoryStore`), `TokenService` & `Hs256TokenService` + `JwtTokenAuthenticator` (`smtpilot-infrastructure/src/jwt.rs`), and `AuthService` (`smtpilot-application/src/auth_service.rs`) supporting unified one-click login/register, `POST /api/v1/auth/forgot-password` (always 200 on valid email), and `GET /api/v1/auth/me`.
  - Built emerald-themed Light/Dark frontend (`useTheme.ts`), animated `NetworkCanvas.tsx`, single-slide `LandingPage.tsx` with typewriter headline, `AuthPage.tsx` (one-click login/register + forgot password), `UserDashboard.tsx`, and `AdminDashboard.tsx` routed by user role.
- **Standardized `ResultBuilder`, JSON:API `QueryBuilder`, and PgBouncer Support (2026-11-28)**:
  - Ported `ICOT.Core` patterns from `icot-utils`:
    - `smtpilot-domain/src/query_builder/`: `JsonApiQueryOptions`, `parse_filters` (`$or`, `|`, `in:`, `nin:`, comparison/null ops, `AllowedField`), `parse_sort` (tie-breaker + fallback), `shape_json` (`?select=` shaping), `PagedResult`.
    - `smtpilot-infrastructure/src/postgres/config.rs` (`PgConnectionConfig` with `PGBOUNCER_MODE` -> `statement_cache_capacity(0)`, `DATABASE_MIGRATION_URL` direct migration pool, min/max/idle/lifetime pool settings) & `postgres/query_builder.rs` (`apply_trash_filter`, `apply_filters`, `apply_sort`, `apply_pagination`).
    - `smtpilot-api/src/result_builder.rs` (`ResultBuilder` + `ApiResponse`), wired into `response.rs`, `controllers.rs` (`?select=` support on all list endpoints), `state.rs`, and `cli.rs`.
- **`permission_role` Pivot, `role.json` & Startup Admin Bootstrap (2026-11-28)**:
  - Added `backend/migrations/20261128000004_CreatePermissionRoleTable.sql` (`permission_role` composite PK).
  - Added `backend/registries/role.json` (`superAdmin`), `Argon2PasswordHasher` (`smtpilot-infrastructure/src/password_hasher.rs`), and `AgsBootstrapRepository` (`PgStore` + `InMemoryStore`).
  - `AppState::build_from_env()` now runs `bootstrap_ags_access()` after `sync_registered_endpoints()`: loads `role.json`, syncs all permissions to `superAdmin` (`permission_role`), creates the admin user from `ADMIN_USERNAME`/`ADMIN_EMAIL`/`ADMIN_PASSWORD` (ignoring if an active user with that username or email already exists), and assigns `superAdmin` role (`role_user`) + permissions (`permission_user`).
- **Service-Based Architecture (`ags` / `mail`) & AGS User/Role Tables (2026-11-28)**:
  - Added `smtpilot-domain/src/enums.rs` (`PlatformService`: `ags`/`mail`, `UserStatus`: `active`/`inactive`).
  - Added `backend/migrations/20261128000003_AddServiceAndAgsUserRoleTables.sql`: added `service` and `deleted_at` to `endpoints`, `deleted_at` to `permissions`, converted uniques to partial unique indexes (`WHERE deleted_at IS NULL`), and created `users`, `roles`, `role_user`, and `permission_user`.
  - Updated `RegistryEndpoint::new(method, service, path, ...)` and `endpoints.json` (`health` and `auth/login` under `ags`, mail routes under `mail`).
  - Added **UUID Primary Keys & Partial Uniqueness** strict rule to `GEMINI.md`.
- **Permissions, Endpoint Pivot Sync & Guard Middleware (2026-11-28)**:
  - Added `backend/migrations/20261128000002_CreatePermissionsAndEndpointPermissionTables.sql` (`permissions` + composite-PK `endpoint_permission`).
  - Updated `registry.rs` (`path_to_regex_pattern` generating `^api/v1/...$` with `[^/]+` and escaped hyphens, `permission_key_to_title` generating spaced PascalCase like `ApiKeys Create`, `build_sync_payload`).
  - Added `EndpointRegistryRepository`, `TokenAuthenticator`, `PermissionAuthorizer` in `smtpilot-domain`; implemented in `PgStore`, `InMemoryStore`, and `smtpilot-infrastructure/src/auth_stub.rs`.
  - Wired startup extract + transactional DB sync in `AppState::build_from_env()` and added `endpoint_guard_middleware` (`smtpilot-api/src/middleware.rs`) checking 404, `need_authentication` (401), and `need_authorization` (403).
- **Endpoints Table Migration (2026-11-28)**:
  - Added `backend/migrations/20261128000001_CreateEndpointsTable.sql` creating `endpoints` (`id`, `method`, `path`, `need_authentication`, `need_authorization`, `created_at`, `updated_at`, unique `(method, path)`, and `CHECK` constraints).
- **Endpoint Registry (`RegistryEndpoint`) & JSON Extraction (2026-11-28)**:
  - Added `smtpilot-api/src/registry.rs` (`PlatformHttpMethod`, `RegistryEndpoint`, `EndpointRegistry`, `build_manifests`, `write_registries`).
  - Registered all 42 HTTP endpoints in `smtpilot-api/src/lib.rs` via `register_all_endpoints()` and `EndpointRegistry`.
  - Added `extract-registries [--out <DIR>]` CLI command (`cli.rs`, `Makefile`) generating `backend/registries/endpoints.json` and `backend/registries/permissions.json`.
  - Added mandatory **Endpoint Registry** rule to `GEMINI.md`.
- **DB Migration CLI & Local Dev Workflow (2026-11-28)**:
  - Added `PgStore::ensure_database_exists()`, `PgStore::reset_schema()`, and `PgStore::migrate_fresh(seed)` in `smtpilot-infrastructure/src/postgres/mod.rs` (auto-creates target DB if missing in both CLI commands and `AppState::build_from_env`).
  - Added `smtpilot-api/src/cli.rs` with subcommands `serve` (default), `migrate`, `migrate-fresh [--seed] [--force]`, `seed`, and `help`, plus automatic `.env` loading via `dotenvy` (`load_dotenv()`). Refuses `migrate-fresh` when `APP_ENV=production` unless `--force` is passed.
  - Added `scripts/dev.sh` and root `Makefile` (`dev-db`, `dev-db-stop`, `migrate`, `migrate-fresh`, `migrate-fresh-seed`, `seed`, `dev`, `dev-backend`, `dev-frontend`, `test`).
  - Added `docs/technical/local_dev_and_migrations.md` and updated `README.md` and `deployment_and_installer.md`.
- **Removed DELETE Dependency Conflict (`409`) Rule (2026-11-28)**:
  - Per user clarification, the `409 Conflict` dependency guard belonged to another project; in `smtpilot`, every `DELETE` endpoint performs a direct soft delete (`deleted_at` / `updated_at`) without checking dependent tables.
  - Removed `DeletionDependencyGuard` (`guards.rs`), `AppError::DependencyConflict`, all `count_active_by_*` repository methods, `dependentTables` handling in `response.rs` and `frontend/src/services/api.ts`, and simplified `TenantService`, `IpPoolService`, `SendingIpService`, and `SendingDomainService` constructors.
- **Phase 1 — PostgreSQL Persistence & Migration Hardening (2026-11-26)**:
  - Replaced default runtime `InMemoryStore` wiring with `PgStore` (`sqlx` 0.8 runtime queries, `PgPool`, `sqlx::migrate!`) in `smtpilot-infrastructure/src/postgres/`.
  - Added `backend/migrations/20261126000001_AddIndexesAndCheckConstraints.sql` with partial unique indexes (`WHERE deleted_at IS NULL`), lookup indexes, and `CHECK` constraints (enum values stored as `snake_case`).
  - Added `Repositories` and `Adapters` composition structs in `smtpilot-api/src/state.rs` with `AppState::build_from_env()` (`DATABASE_URL`, `DATABASE_MAX_CONNECTIONS`, `RUN_MIGRATIONS`, `SEED_DEMO_DATA`).
  - Extracted `demo_seed::build_demo_dataset()` shared between `InMemoryStore::seeded()` and `PgStore::seed_demo_data_if_empty()`.
  - Fixed `IpPoolService::delete` dead code, added `IpPoolRepository::find_active_by_name`, `warmupStage >= 1` validation, and duplicate suppression `422` validation.
  - Upgraded `integration_tests.rs` to run all tests against both `memory` and `postgres` (when `TEST_DATABASE_URL` is set) and added DELETE tests for all entities (updated to direct soft delete on 2026-11-28).
- **Structured `docs/` Hierarchy & ICOT Process Rules (2026-11-25)**:
  - Created `docs/database/`, `docs/technical/`, and entity-based `docs/history/` logs.
  - Upgraded `GEMINI.md` and `agent.md` to enforce mandatory initialization, documentation maintenance, SOLID audit, tri-state `PatchField<T>`, direct soft-delete `DELETE`, and naming standards.
- **Initial Monorepo Implementation (2026-11-25)**:
  - Built 4-crate Rust backend (`smtpilot-domain`, `smtpilot-application`, `smtpilot-infrastructure`, `smtpilot-api`) with `mail-builder`, `mail-parser`, `rsa` 2048-bit DKIM, RFC 8058 One-Click Unsubscribe, and 19-DNSBL `SystemDnsInspector` (`DeletionDependencyGuard` removed 2026-11-28).
  - Fixed `StalwartBounceParser` recipient extraction priority so DSN bounce bodies are parsed before the `To:` mailbox header.
  - Built bilingual (`FA RTL` / `EN LTR`) Vite + React + TypeScript + Tailwind CSS dashboard (`frontend/`).
  - Created Dockerfiles, `docker-compose.yml`, `docker-compose.app-only.yml`, and `scripts/install.sh` (`--mode full` / `--mode app-only`).
