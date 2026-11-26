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

## 🚀 API Endpoints (`/api/v1`)
- `Health`: `GET /api/v1/health`
- `Auth`: `POST /api/v1/auth/login`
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
- **History (`docs/history/`)**:
  - [README.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/README.md) (per-entity conversation & decision logs)

## 📝 Recent Notes & Business Logic
- **Phase 1 — PostgreSQL Persistence & Migration Hardening (2026-11-26)**:
  - Replaced default runtime `InMemoryStore` wiring with `PgStore` (`sqlx` 0.8 runtime queries, `PgPool`, `sqlx::migrate!`) in `smtpilot-infrastructure/src/postgres/`.
  - Added `backend/migrations/20261126000001_AddIndexesAndCheckConstraints.sql` with partial unique indexes (`WHERE deleted_at IS NULL`), lookup indexes, and `CHECK` constraints (enum values stored as `snake_case`).
  - Added `Repositories` and `Adapters` composition structs in `smtpilot-api/src/state.rs` with `AppState::build_from_env()` (`DATABASE_URL`, `DATABASE_MAX_CONNECTIONS`, `RUN_MIGRATIONS`, `SEED_DEMO_DATA`).
  - Extracted `demo_seed::build_demo_dataset()` shared between `InMemoryStore::seeded()` and `PgStore::seed_demo_data_if_empty()`.
  - Fixed `IpPoolService::delete` dead code (removed unused `messages` dependency and invalid `count_active_by_tenant(id)` call), added `IpPoolRepository::find_active_by_name`, `warmupStage >= 1` validation, and duplicate suppression `422` validation.
  - Upgraded `integration_tests.rs` to run all tests against both `memory` and `postgres` (when `TEST_DATABASE_URL` is set) and added `409`/`204`/`404` DELETE tests for all entities.
- **Structured `docs/` Hierarchy & ICOT Process Rules (2026-11-25)**:
  - Created `docs/database/`, `docs/technical/`, and entity-based `docs/history/` logs.
  - Upgraded `GEMINI.md` and `agent.md` to enforce ICOT's mandatory initialization, documentation maintenance, SOLID audit, tri-state `PatchField<T>`, `409 Conflict` delete guard, and naming standards.
- **Initial Monorepo Implementation (2026-11-25)**:
  - Built 4-crate Rust backend (`smtpilot-domain`, `smtpilot-application`, `smtpilot-infrastructure`, `smtpilot-api`) with `mail-builder`, `mail-parser`, `rsa` 2048-bit DKIM, RFC 8058 One-Click Unsubscribe, 19-DNSBL `SystemDnsInspector`, and `DeletionDependencyGuard`.
  - Fixed `StalwartBounceParser` recipient extraction priority so DSN bounce bodies are parsed before the `To:` mailbox header.
  - Built bilingual (`FA RTL` / `EN LTR`) Vite + React + TypeScript + Tailwind CSS dashboard (`frontend/`).
  - Created Dockerfiles, `docker-compose.yml`, `docker-compose.app-only.yml`, and `scripts/install.sh` (`--mode full` / `--mode app-only`).
