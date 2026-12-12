# smtpilot Developer Task Runner
LOCAL_PG_PORT ?= 5433
LOCAL_PG_CONTAINER ?= smtpilot-local-pg
LOCAL_PG_USER ?= smtpilot
LOCAL_PG_PASSWORD ?= smtpilot_secret_password
LOCAL_PG_DB ?= smtpilot

.PHONY: help dev-db dev-db-stop migrate migrate-fresh migrate-fresh-seed seed extract-registries local-setup dev-backend dev-frontend dev test

help:
	@echo "smtpilot Makefile targets:"
	@echo "  make dev-db              Start local PostgreSQL container on 127.0.0.1:$(LOCAL_PG_PORT)"
	@echo "  make dev-db-stop         Stop and remove local PostgreSQL container"
	@echo "  make migrate             Run pending database migrations"
	@echo "  make migrate-fresh       Drop & recreate public schema, then run all migrations"
	@echo "  make migrate-fresh-seed  Same as migrate-fresh, then seed demo data"
	@echo "  make seed                Seed demo data if tenants table is empty"
	@echo "  make extract-registries  Generate backend/registries/endpoints.json & permissions.json"
	@echo "  make local-setup         Auto-populate initial server wizard in DB for local dev"
	@echo "  make dev                 Run backend + frontend together (scripts/dev.sh)"
	@echo "  make dev-backend         Run Rust API server only"
	@echo "  make dev-frontend        Run Vite React dev server only"
	@echo "  make test                Run backend workspace tests"

dev-db:
	@if docker ps -a --format '{{.Names}}' | grep -qx "$(LOCAL_PG_CONTAINER)"; then \
		docker start "$(LOCAL_PG_CONTAINER)" >/dev/null; \
	else \
		docker run -d --name "$(LOCAL_PG_CONTAINER)" \
			-e POSTGRES_USER="$(LOCAL_PG_USER)" \
			-e POSTGRES_PASSWORD="$(LOCAL_PG_PASSWORD)" \
			-e POSTGRES_DB="$(LOCAL_PG_DB)" \
			-p "127.0.0.1:$(LOCAL_PG_PORT):5432" \
			postgres:16-alpine; \
	fi
	@echo "PostgreSQL ready on 127.0.0.1:$(LOCAL_PG_PORT)"
	@echo "DATABASE_URL=postgres://$(LOCAL_PG_USER):$(LOCAL_PG_PASSWORD)@127.0.0.1:$(LOCAL_PG_PORT)/$(LOCAL_PG_DB)"

dev-db-stop:
	@docker rm -f "$(LOCAL_PG_CONTAINER)" >/dev/null 2>&1 || true
	@echo "Stopped and removed $(LOCAL_PG_CONTAINER)"

migrate:
	cd backend && cargo run -p smtpilot-api -- migrate

migrate-fresh:
	cd backend && cargo run -p smtpilot-api -- migrate-fresh

migrate-fresh-seed:
	cd backend && cargo run -p smtpilot-api -- migrate-fresh --seed

seed:
	cd backend && cargo run -p smtpilot-api -- seed

extract-registries:
	cd backend && cargo run -p smtpilot-api -- extract-registries

local-setup:
	bash scripts/local-setup.sh

dev-backend:
	cd backend && cargo run -p smtpilot-api

dev-frontend:
	cd frontend && npm run dev

dev:
	bash scripts/dev.sh

test:
	cd backend && cargo test --workspace
