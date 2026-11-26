# Agent Context & Knowledge Base Rules (`smtpilot`)

- **MANDATORY TASK EXECUTION**: You must treat the following rules as strict tasks to be executed during every interaction in `smtpilot`.

- **Initialization (MANDATORY)**:
  - At the beginning of EVERY prompt or task, you MUST first read `agent.md` in the root of `/home/pourghadirihossein/Desktop/smtpilot` before making any changes.

- **Documentation & History Maintenance (MANDATORY)**:
  - At the end of EVERY task, if you made any changes to architecture, business logic, domain entities, database schemas, or API endpoints, you MUST update:
    1. `agent.md` (Recent Notes & Business Logic + Entity/Endpoint lists)
    2. `docs/database/tables_reference.md` and `docs/database/data_types_and_relations.md` (if tables/columns changed)
    3. `docs/technical/` (if technical architecture, anti-spam, bounce, or deployment changed)
    4. `docs/history/<entity>.md` (log a dated summary of what was requested, decided, and changed per affected entity)

- **Strict SOLID Principles Mindset & End-of-Task Audit (MANDATORY)**:
  - **SRP**: Controllers (`smtpilot-api`) act strictly as thin HTTP orchestrators; use-case logic and validation reside in `smtpilot-application`; pure entities, `PatchField<T>`, `AppError`, and traits reside in `smtpilot-domain`; concrete MIME, DKIM, DNSBL, SMTP, and persistence implementations reside in `smtpilot-infrastructure`.
  - **OCP**: Extend via trait implementations rather than modifying stable handlers.
  - **LSP**: All implementations must honor their domain trait contracts without behavioral surprises.
  - **ISP**: Keep repository and infrastructure traits focused and segregated by domain concern.
  - **DIP**: `smtpilot-application` must depend ONLY on `smtpilot-domain` traits (`Arc<dyn ...>`), never directly on concrete infrastructure or framework types.
  - **Audit**: At the end of EVERY task, verify all modified/created code against all 5 SOLID principles and summarize the verification in your final response.

- **Partial Updates on PUT/PATCH (Strict Rule — Tri-State `PatchField<T>`)**:
  - All HTTP PUT/PATCH endpoints with an `application/json` body MUST distinguish three states per key using `smtpilot_domain::PatchField<T>`: `Unspecified` (omitted -> no change, no validation), `Null` (explicit `null` -> clear nullable field or `422` on required field), `Value(T)` (validated, updated only if different).
  - If no field actually changed, do NOT update `updated_at` and return `200 OK` with the current record.

- **DELETE Endpoints: Dependency Conflict Check (Strict Rule)**:
  - Every `DELETE` endpoint MUST check active (`deleted_at IS NULL`) dependent records via `DeletionDependencyGuard` before soft-deleting.
  - If any active dependency exists: return `HTTP 409 Conflict` with `data.dependentTables` (list of table names). The record MUST NOT be deleted.
  - There is NO `force` mode: never add `force` query parameters or force-delete flags.
  - Every `DELETE` feature must have tests covering both conflict (`409`) and clean soft-delete (`204`).

- **NO PERSIAN in Source Code**:
  - All comments, variable names, identifiers, and error messages in `.rs`, `.ts`, `.tsx`, `.sql`, and `.sh` files MUST be in English. Persian is allowed ONLY in `.md` documentation files and UI translation dictionaries (`frontend/src/i18n/`).

- **Naming & Casing Convention Standard (Strict Rule)**:
  | Element | Standard Convention | Example |
  | --- | --- | --- |
  | Rust Structs / Traits / Enums | `PascalCase` | `TenantService`, `SendingIp` |
  | Rust Functions / Methods / Variables | `snake_case` | `check_reputation`, `tenant_id` |
  | React Components / Types | `PascalCase` | `StatCard`, `EmailMessage` |
  | TypeScript Variables / Functions | `camelCase` | `scanReports`, `handleSendEmail` |
  | API HTTP Routes | `kebab-case` | `/api/v1/sending-ips`, `/api/v1/ip-pools` |
  | JSON Request/Response Keys & Pagination | `camelCase` | `dailyQuota`, `perPage`, `dependentTables` |
  | PostgreSQL Tables & Columns | `snake_case` | `sending_domains`, `dkim_public_key` |
  | Migration Files | `PascalCase` (after timestamp) | `20261125000001_CreateInitialSchema.sql` |
