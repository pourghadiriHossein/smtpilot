use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

use smtpilot_api::{
    build_router,
    state::{Adapters, AppState, Repositories},
};
use smtpilot_domain::{
    AppError, AuthenticatedSubject, DnsInspector, DomainDnsReport, IpReputationReport, SendingIp,
    TokenAuthenticator,
};
use smtpilot_infrastructure::{
    Argon2PasswordHasher, BearerStubAuthenticator, DryRunOrSmtpTransport, Hs256TokenService,
    InMemoryStore, JwtTokenAuthenticator, PgStore, RsaDkimSigner, StalwartBounceParser,
    StalwartMimeComposer, SubjectPermissionAuthorizer,
};

struct MockDnsInspector;

#[async_trait]
impl DnsInspector for MockDnsInspector {
    async fn inspect_ip(&self, ip_address: &str, ehlo_hostname: &str) -> IpReputationReport {
        let is_bad = ip_address.ends_with(".26");
        IpReputationReport {
            ip_address: ip_address.to_string(),
            ptr_record: Some(ehlo_hostname.to_string()),
            fcrdns_valid: !is_bad,
            blacklist_hits: if is_bad {
                vec!["b.barracudacentral.org (127.0.0.2)".to_string()]
            } else {
                vec![]
            },
            reputation_score: if is_bad { 60 } else { 100 },
            checked_lists_count: 19,
        }
    }

    async fn inspect_domain(&self, domain: &str, _dkim_selector: &str) -> DomainDnsReport {
        DomainDnsReport {
            domain: domain.to_string(),
            spf_verified: true,
            dkim_verified: true,
            dmarc_verified: true,
            mx_records: vec![format!("10 mail.{}", domain)],
        }
    }
}

fn test_adapters() -> Adapters {
    Adapters {
        dns: Arc::new(MockDnsInspector),
        dkim: Arc::new(RsaDkimSigner),
        composer: Arc::new(StalwartMimeComposer),
        transport: Arc::new(DryRunOrSmtpTransport::dry_run()),
        parser: Arc::new(StalwartBounceParser),
        authenticator: Arc::new(BearerStubAuthenticator),
        authorizer: Arc::new(SubjectPermissionAuthorizer),
        password_hasher: Arc::new(Argon2PasswordHasher),
        token_service: Arc::new(Hs256TokenService::from_env()),
    }
}

struct DashboardOnlyAuthenticator;

#[async_trait]
impl TokenAuthenticator for DashboardOnlyAuthenticator {
    async fn authenticate(
        &self,
        authorization_header: Option<&str>,
    ) -> Result<AuthenticatedSubject, AppError> {
        let _ = authorization_header
            .and_then(|v| v.strip_prefix("Bearer "))
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| AppError::Unauthorized("Missing token.".to_string()))?;
        Ok(AuthenticatedSubject {
            subject_id: "limited-user".to_string(),
            permissions: vec!["dashboard.read".to_string()],
        })
    }
}

fn replace_db_name(admin_url: &str, new_db: &str) -> String {
    let (base, query) = match admin_url.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (admin_url, None),
    };
    let prefix = match base.rsplit_once('/') {
        Some((p, _)) => p,
        None => base,
    };
    match query {
        Some(q) => format!("{}/{}?{}", prefix, new_db, q),
        None => format!("{}/{}", prefix, new_db),
    }
}

async fn test_apps() -> Vec<(&'static str, axum::Router)> {
    let mem_store = Arc::new(InMemoryStore::seeded());
    let mem_state = AppState::from_parts(Repositories::from_store(mem_store), test_adapters());
    mem_state
        .sync_registered_endpoints()
        .await
        .expect("Failed to sync memory endpoint registry");
    let mut apps = vec![("memory", build_router(mem_state))];

    if let Ok(admin_url) = std::env::var("TEST_DATABASE_URL") {
        if !admin_url.trim().is_empty() {
            let db_name = format!("smtpilot_test_{}", Uuid::new_v4().simple());
            let admin_pool = PgPoolOptions::new()
                .max_connections(2)
                .connect(&admin_url)
                .await
                .expect("Failed to connect to TEST_DATABASE_URL");
            sqlx::query(&format!(r#"CREATE DATABASE "{}""#, db_name))
                .execute(&admin_pool)
                .await
                .expect("Failed to create isolated test database");
            admin_pool.close().await;

            let test_url = replace_db_name(&admin_url, &db_name);
            let pg_store = PgStore::connect(&test_url, 5)
                .await
                .expect("Failed to connect to isolated test database");
            pg_store
                .run_migrations()
                .await
                .expect("Failed to run migrations on test database");
            pg_store
                .seed_demo_data_if_empty()
                .await
                .expect("Failed to seed test database");

            let pg_state =
                AppState::from_parts(Repositories::from_store(Arc::new(pg_store)), test_adapters());
            pg_state
                .sync_registered_endpoints()
                .await
                .expect("Failed to sync postgres endpoint registry");
            apps.push(("postgres", build_router(pg_state)));
        }
    }

    apps
}

async fn send_req_with_auth(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
    auth_header: Option<&str>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(auth) = auth_header {
        builder = builder.header("authorization", auth);
    }
    let req = match body {
        Some(b) => builder.body(Body::from(b.to_string())).unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json_val = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, json_val)
}

async fn send_req(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    send_req_with_auth(app, method, uri, body, Some("Bearer test-token")).await
}

#[tokio::test]
async fn patch_tri_state_validation_and_noop_updated_at() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (status, created) = send_req(
            &app,
            "POST",
            "/api/v1/tenants",
            Some(json!({ "name": "Acme Mail", "slug": "acme-mail", "dailyQuota": 2000 })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "[{backend}] create tenant");
        let tenant_id = created["data"]["tenant"]["id"].as_str().unwrap().to_string();
        let original_updated_at = created["data"]["tenant"]["updatedAt"]
            .as_str()
            .unwrap()
            .to_string();

        let (status, err) = send_req(
            &app,
            "PATCH",
            &format!("/api/v1/tenants/{}", tenant_id),
            Some(json!({ "name": null })),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "[{backend}] null on required name"
        );
        assert!(err["errors"]["name"].is_array(), "[{backend}] name error array");

        let (status, noop) = send_req(
            &app,
            "PATCH",
            &format!("/api/v1/tenants/{}", tenant_id),
            Some(json!({ "name": "Acme Mail" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "[{backend}] noop patch");
        assert_eq!(
            noop["data"]["tenant"]["updatedAt"].as_str().unwrap(),
            original_updated_at,
            "[{backend}] updatedAt unchanged on noop"
        );

        let (status, _) =
            send_req(&app, "DELETE", &format!("/api/v1/tenants/{}", tenant_id), None).await;
        assert_eq!(
            status,
            StatusCode::NO_CONTENT,
            "[{backend}] delete clean tenant"
        );
    }
}

#[tokio::test]
async fn delete_seeded_tenant_with_children_soft_deletes() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (_, list) = send_req(&app, "GET", "/api/v1/tenants", None).await;
        let seeded_tenant_id = list["data"]["tenants"][0]["id"].as_str().unwrap();

        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/tenants/{}", seeded_tenant_id),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NO_CONTENT,
            "[{backend}] delete seeded tenant"
        );

        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/tenants/{}", seeded_tenant_id),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "[{backend}] second delete seeded tenant returns 404"
        );

        let (_, active_list) = send_req(&app, "GET", "/api/v1/tenants", None).await;
        assert!(
            !active_list["data"]["tenants"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["id"] == seeded_tenant_id),
            "[{backend}] deleted tenant absent from active list"
        );

        let (_, trash_list) = send_req(&app, "GET", "/api/v1/tenants?trash=true", None).await;
        assert!(
            trash_list["data"]["tenants"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["id"] == seeded_tenant_id),
            "[{backend}] deleted tenant present in trash"
        );
    }
}

#[tokio::test]
async fn antispam_mime_dkim_and_suppression_pipeline() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (_, tenants) = send_req(&app, "GET", "/api/v1/tenants", None).await;
        let tenant_id = tenants["data"]["tenants"][0]["id"].as_str().unwrap();

        let (status, preview) = send_req(
            &app,
            "POST",
            "/api/v1/email-messages/preview-mime",
            Some(json!({
                "tenantId": tenant_id,
                "fromEmail": "auth@mail.icot.ir",
                "toEmail": "user@example.com",
                "subject": "OTP Code",
                "htmlBody": "<h1>Hello</h1><p>Your code is <b>1234</b></p>",
                "unsubscribeUrl": "https://icot.ir/unsub/123"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "[{backend}] preview mime");
        let raw = preview["data"]["preview"]["rawRfc822"].as_str().unwrap();
        assert!(raw.contains("DKIM-Signature:"), "[{backend}] dkim signature");
        assert!(
            raw.contains("List-Unsubscribe-Post: List-Unsubscribe=One-Click"),
            "[{backend}] rfc 8058 header"
        );
        assert_eq!(
            preview["data"]["preview"]["hasTextFallback"], true,
            "[{backend}] text fallback"
        );

        let (status, sent) = send_req(
            &app,
            "POST",
            "/api/v1/email-messages",
            Some(json!({
                "tenantId": tenant_id,
                "fromEmail": "auth@mail.icot.ir",
                "toEmail": "bounced-user@invalid-domain.test",
                "subject": "Should be suppressed",
                "htmlBody": "<p>Test</p>"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "[{backend}] suppressed send");
        assert_eq!(
            sent["data"]["emailMessage"]["status"], "suppressed",
            "[{backend}] suppressed status"
        );
    }
}

#[tokio::test]
async fn inbound_hard_bounce_auto_suppresses_recipient() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (_, tenants) = send_req(&app, "GET", "/api/v1/tenants", None).await;
        let tenant_id = tenants["data"]["tenants"][0]["id"].as_str().unwrap();

        let raw_dsn = "From: mailer-daemon@mx.example.com\r\nTo: bounce@mail.icot.ir\r\nSubject: Delivery Status Notification (Failure)\r\n\r\n550 5.1.1 User unknown: dead-box@example.org";

        let (status, inbound) = send_req(
            &app,
            "POST",
            "/api/v1/inbound-events",
            Some(json!({
                "tenantId": tenant_id,
                "rawEmail": raw_dsn
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "[{backend}] ingest bounce");
        assert_eq!(
            inbound["data"]["inboundEvent"]["eventType"], "hardBounce",
            "[{backend}] hardBounce eventType"
        );

        let (_, sup_list) = send_req(
            &app,
            "GET",
            &format!("/api/v1/suppressions?filter[tenantId]={}", tenant_id),
            None,
        )
        .await;
        let found = sup_list["data"]["suppressions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["email"] == "dead-box@example.org");
        assert!(found, "[{backend}] dead-box auto-suppressed");
    }
}

#[tokio::test]
async fn reputation_check_trips_circuit_breaker_for_blacklisted_ip() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (_, ips) = send_req(&app, "GET", "/api/v1/sending-ips", None).await;
        let bad_ip = ips["data"]["sendingIps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["ipAddress"] == "46.209.12.26")
            .unwrap();
        let bad_id = bad_ip["id"].as_str().unwrap();

        let (status, rep) = send_req(
            &app,
            "POST",
            &format!("/api/v1/sending-ips/{}/check-reputation", bad_id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "[{backend}] check reputation");
        let updated: SendingIp = serde_json::from_value(rep["data"]["sendingIp"].clone()).unwrap();
        assert!(!updated.blacklist_hits.is_empty(), "[{backend}] blacklist hits");
        assert_eq!(
            updated.status,
            smtpilot_domain::IpStatus::Blacklisted,
            "[{backend}] status blacklisted"
        );
    }
}

#[tokio::test]
async fn delete_ip_pools_soft_deletes() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (_, pools) = send_req(&app, "GET", "/api/v1/ip-pools", None).await;
        let tx_pool = pools["data"]["ipPools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "Transactional Dedicated Pool")
            .unwrap();
        let tx_pool_id = tx_pool["id"].as_str().unwrap();

        let (status, _) =
            send_req(&app, "DELETE", &format!("/api/v1/ip-pools/{}", tx_pool_id), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "[{backend}] delete seeded ip-pool");

        let (status, _) =
            send_req(&app, "DELETE", &format!("/api/v1/ip-pools/{}", tx_pool_id), None).await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "[{backend}] second delete seeded ip-pool returns 404"
        );

        let (status, created) = send_req(
            &app,
            "POST",
            "/api/v1/ip-pools",
            Some(json!({ "name": "Temp Clean Pool", "streamType": "marketing" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "[{backend}] create temp pool");
        let new_id = created["data"]["ipPool"]["id"].as_str().unwrap();

        let (status, _) =
            send_req(&app, "DELETE", &format!("/api/v1/ip-pools/{}", new_id), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "[{backend}] delete temp pool");

        let (status, _) =
            send_req(&app, "DELETE", &format!("/api/v1/ip-pools/{}", new_id), None).await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "[{backend}] second delete temp pool returns 404"
        );
    }
}

#[tokio::test]
async fn delete_sending_ips_soft_deletes() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (_, ips) = send_req(&app, "GET", "/api/v1/sending-ips", None).await;
        let seeded_ip = ips["data"]["sendingIps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["ipAddress"] == "46.209.12.18")
            .unwrap();
        let seeded_ip_id = seeded_ip["id"].as_str().unwrap();

        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/sending-ips/{}", seeded_ip_id),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NO_CONTENT,
            "[{backend}] delete seeded sending-ip"
        );

        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/sending-ips/{}", seeded_ip_id),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "[{backend}] second delete seeded sending-ip returns 404"
        );

        let (_, pools) = send_req(&app, "GET", "/api/v1/ip-pools", None).await;
        let mkt_pool_id = pools["data"]["ipPools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["streamType"] == "marketing")
            .unwrap()["id"]
            .as_str()
            .unwrap();

        let (status, created) = send_req(
            &app,
            "POST",
            "/api/v1/sending-ips",
            Some(json!({
                "ipPoolId": mkt_pool_id,
                "ipAddress": "10.0.0.5",
                "ehloHostname": "mx-temp.smtpilot.local",
                "dailyLimit": 500
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "[{backend}] create temp ip");
        let new_id = created["data"]["sendingIp"]["id"].as_str().unwrap();

        let (status, _) =
            send_req(&app, "DELETE", &format!("/api/v1/sending-ips/{}", new_id), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "[{backend}] delete temp ip");

        let (status, _) =
            send_req(&app, "DELETE", &format!("/api/v1/sending-ips/{}", new_id), None).await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "[{backend}] second delete temp ip returns 404"
        );
    }
}

#[tokio::test]
async fn delete_sending_domains_soft_deletes() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (_, doms) = send_req(&app, "GET", "/api/v1/sending-domains", None).await;
        let seeded_dom = doms["data"]["sendingDomains"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["domain"] == "mail.icot.ir")
            .unwrap();
        let seeded_dom_id = seeded_dom["id"].as_str().unwrap();

        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/sending-domains/{}", seeded_dom_id),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NO_CONTENT,
            "[{backend}] delete seeded domain"
        );

        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/sending-domains/{}", seeded_dom_id),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "[{backend}] second delete seeded domain returns 404"
        );

        let (_, tenants) = send_req(&app, "GET", "/api/v1/tenants", None).await;
        let tenant_id = tenants["data"]["tenants"][0]["id"].as_str().unwrap();

        let (status, created) = send_req(
            &app,
            "POST",
            "/api/v1/sending-domains",
            Some(json!({
                "tenantId": tenant_id,
                "domain": "news.example.org"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "[{backend}] create temp domain");
        let new_id = created["data"]["sendingDomain"]["id"].as_str().unwrap();

        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/sending-domains/{}", new_id),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NO_CONTENT,
            "[{backend}] delete temp domain"
        );

        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/sending-domains/{}", new_id),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "[{backend}] second delete temp domain returns 404"
        );
    }
}

#[tokio::test]
async fn delete_leaf_entities_204_and_404_and_trash() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (_, tenants) = send_req(&app, "GET", "/api/v1/tenants", None).await;
        let tenant_id = tenants["data"]["tenants"][0]["id"].as_str().unwrap();

        // 1. API Key
        let (status, created_key) = send_req(
            &app,
            "POST",
            "/api/v1/api-keys",
            Some(json!({ "tenantId": tenant_id, "name": "Temp Key" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "[{backend}] create api key");
        let key_id = created_key["data"]["apiKey"]["id"].as_str().unwrap();

        let (status, _) =
            send_req(&app, "DELETE", &format!("/api/v1/api-keys/{}", key_id), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "[{backend}] delete api key");
        let (status, _) =
            send_req(&app, "DELETE", &format!("/api/v1/api-keys/{}", key_id), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "[{backend}] re-delete api key");
        let (_, trash_keys) = send_req(&app, "GET", "/api/v1/api-keys?trash=true", None).await;
        assert!(
            trash_keys["data"]["apiKeys"]
                .as_array()
                .unwrap()
                .iter()
                .any(|k| k["id"] == key_id),
            "[{backend}] deleted api key in trash"
        );

        // 2. Suppression
        let (status, created_sup) = send_req(
            &app,
            "POST",
            "/api/v1/suppressions",
            Some(json!({
                "tenantId": tenant_id,
                "email": "temp-sup@example.org",
                "reason": "manual"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "[{backend}] create suppression");
        let sup_id = created_sup["data"]["suppression"]["id"].as_str().unwrap();

        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/suppressions/{}", sup_id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT, "[{backend}] delete suppression");
        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/suppressions/{}", sup_id),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "[{backend}] re-delete suppression"
        );
        let (_, trash_sups) =
            send_req(&app, "GET", "/api/v1/suppressions?trash=true", None).await;
        assert!(
            trash_sups["data"]["suppressions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["id"] == sup_id),
            "[{backend}] deleted suppression in trash"
        );

        // 3. Webhook Endpoint
        let (status, created_wh) = send_req(
            &app,
            "POST",
            "/api/v1/webhook-endpoints",
            Some(json!({
                "tenantId": tenant_id,
                "url": "https://hooks.example.org/smtpilot"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "[{backend}] create webhook");
        let wh_id = created_wh["data"]["webhookEndpoint"]["id"]
            .as_str()
            .unwrap();

        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/webhook-endpoints/{}", wh_id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT, "[{backend}] delete webhook");
        let (status, _) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/webhook-endpoints/{}", wh_id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "[{backend}] re-delete webhook");
        let (_, trash_whs) =
            send_req(&app, "GET", "/api/v1/webhook-endpoints?trash=true", None).await;
        assert!(
            trash_whs["data"]["webhookEndpoints"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["id"] == wh_id),
            "[{backend}] deleted webhook in trash"
        );
    }
}

#[tokio::test]
async fn duplicate_ip_pool_name_and_suppression_return_422() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (status, err) = send_req(
            &app,
            "POST",
            "/api/v1/ip-pools",
            Some(json!({
                "name": "Transactional Dedicated Pool",
                "streamType": "transactional"
            })),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "[{backend}] duplicate pool name"
        );
        assert!(err["errors"]["name"].is_array(), "[{backend}] pool name error");

        let (_, tenants) = send_req(&app, "GET", "/api/v1/tenants", None).await;
        let tenant_id = tenants["data"]["tenants"][0]["id"].as_str().unwrap();

        let (status, err) = send_req(
            &app,
            "POST",
            "/api/v1/suppressions",
            Some(json!({
                "tenantId": tenant_id,
                "email": "bounced-user@invalid-domain.test",
                "reason": "manual"
            })),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "[{backend}] duplicate suppression"
        );
        assert!(
            err["errors"]["email"].is_array(),
            "[{backend}] suppression email error"
        );
    }
}

#[tokio::test]
async fn endpoint_guard_404_401_403_and_regex_matching() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        // 1. Unknown route -> 404 from middleware
        let (status, _) = send_req(&app, "GET", "/api/v1/does-not-exist", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "[{backend}] unknown route 404");

        // 2. Public route without token -> 200 OK
        let (status, _) = send_req_with_auth(&app, "GET", "/api/v1/health", None, None).await;
        assert_eq!(status, StatusCode::OK, "[{backend}] public health 200");

        // 3. Protected route without token -> 401 Unauthorized
        let (status, _) = send_req_with_auth(&app, "GET", "/api/v1/tenants", None, None).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "[{backend}] protected route without token 401"
        );

        // 4. Dynamic regex route with {id} -> 200 OK
        let (_, tenants) = send_req(&app, "GET", "/api/v1/tenants", None).await;
        let tenant_id = tenants["data"]["tenants"][0]["id"].as_str().unwrap();
        let (status, _) =
            send_req(&app, "GET", &format!("/api/v1/tenants/{}", tenant_id), None).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "[{backend}] dynamic regex route matches"
        );
    }

    // 5. Authorization check (403 vs 200) with limited permissions
    let limited_store = Arc::new(InMemoryStore::seeded());
    let mut adapters = test_adapters();
    adapters.authenticator = Arc::new(DashboardOnlyAuthenticator);
    let limited_state = AppState::from_parts(Repositories::from_store(limited_store), adapters);
    limited_state.sync_registered_endpoints().await.unwrap();
    let limited_app = build_router(limited_state);

    let (status, _) = send_req(&limited_app, "GET", "/api/v1/dashboard/stats", None).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = send_req(&limited_app, "GET", "/api/v1/tenants", None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn registry_sync_populates_tables_and_resyncs_cleanly() {
    let mem_store = Arc::new(InMemoryStore::seeded());
    let mem_state = AppState::from_parts(Repositories::from_store(mem_store), test_adapters());
    mem_state.sync_registered_endpoints().await.unwrap();
    mem_state.sync_registered_endpoints().await.unwrap();

    let items = mem_state
        .endpoint_registry
        .list_endpoints_with_permissions()
        .await
        .unwrap();
    assert_eq!(items.len(), 44);
    let tenant_show = items
        .iter()
        .find(|i| i.endpoint.method == "get" && i.endpoint.path == "^api/v1/tenants/[^/]+$")
        .expect("Expected regex path for tenants/{id}");
    assert_eq!(tenant_show.permissions, vec!["tenants.read".to_string()]);
}

#[tokio::test]
async fn ags_bootstrap_syncs_super_admin_and_ignores_existing_admin() {
    let dir = smtpilot_api::registry::default_registries_dir();

    // 1. Memory backend: create with both username & email, then re-run with only email or only username
    let mem_store = Arc::new(InMemoryStore::seeded());
    let mem_state = AppState::from_parts(Repositories::from_store(mem_store), test_adapters());
    mem_state.sync_registered_endpoints().await.unwrap();

    let first = mem_state
        .bootstrap_ags_access(
            &dir,
            Some("superadmin".to_string()),
            Some("admin@smtpilot.local".to_string()),
            Some("Admin@123456".to_string()),
        )
        .await
        .unwrap()
        .expect("bootstrap result");
    assert!(first.created, "[memory] first bootstrap creates admin");
    assert_eq!(first.assigned_permissions_count, 40);

    let second = mem_state
        .bootstrap_ags_access(
            &dir,
            None,
            Some("admin@smtpilot.local".to_string()),
            Some("Admin@123456".to_string()),
        )
        .await
        .unwrap()
        .expect("bootstrap result");
    assert!(!second.created, "[memory] ignores duplicate by email");
    assert_eq!(second.user_id, first.user_id);
    assert_eq!(second.assigned_permissions_count, 40);

    let third = mem_state
        .bootstrap_ags_access(
            &dir,
            Some("superadmin".to_string()),
            None,
            Some("Admin@123456".to_string()),
        )
        .await
        .unwrap()
        .expect("bootstrap result");
    assert!(!third.created, "[memory] ignores duplicate by username");
    assert_eq!(third.user_id, first.user_id);

    // 2. Email-only bootstrap on fresh store
    let mem_email_only = Arc::new(InMemoryStore::seeded());
    let email_state = AppState::from_parts(Repositories::from_store(mem_email_only), test_adapters());
    email_state.sync_registered_endpoints().await.unwrap();
    let created_email_only = email_state
        .bootstrap_ags_access(
            &dir,
            None,
            Some("only-email@smtpilot.local".to_string()),
            Some("Admin@123456".to_string()),
        )
        .await
        .unwrap()
        .expect("bootstrap result");
    assert!(created_email_only.created);
    assert_eq!(created_email_only.assigned_permissions_count, 40);

    // 3. Postgres backend when TEST_DATABASE_URL is set
    if let Ok(admin_url) = std::env::var("TEST_DATABASE_URL") {
        if !admin_url.trim().is_empty() {
            let db_name = format!("smtpilot_test_{}", Uuid::new_v4().simple());
            let admin_pool = PgPoolOptions::new()
                .max_connections(2)
                .connect(&admin_url)
                .await
                .expect("connect TEST_DATABASE_URL");
            sqlx::query(&format!(r#"CREATE DATABASE "{}""#, db_name))
                .execute(&admin_pool)
                .await
                .expect("create isolated test db");
            admin_pool.close().await;

            let test_url = replace_db_name(&admin_url, &db_name);
            let pg_store = PgStore::connect(&test_url, 5).await.unwrap();
            pg_store.run_migrations().await.unwrap();

            let pg_state =
                AppState::from_parts(Repositories::from_store(Arc::new(pg_store)), test_adapters());
            pg_state.sync_registered_endpoints().await.unwrap();

            let pg_first = pg_state
                .bootstrap_ags_access(
                    &dir,
                    Some("superadmin".to_string()),
                    Some("admin@smtpilot.local".to_string()),
                    Some("Admin@123456".to_string()),
                )
                .await
                .unwrap()
                .expect("pg bootstrap");
            assert!(pg_first.created, "[postgres] first bootstrap creates admin");
            assert_eq!(pg_first.assigned_permissions_count, 40);

            let pg_second = pg_state
                .bootstrap_ags_access(
                    &dir,
                    None,
                    Some("admin@smtpilot.local".to_string()),
                    Some("Admin@123456".to_string()),
                )
                .await
                .unwrap()
                .expect("pg bootstrap");
            assert!(!pg_second.created, "[postgres] ignores duplicate by email");
            assert_eq!(pg_second.user_id, pg_first.user_id);
            assert_eq!(pg_second.assigned_permissions_count, 40);
        }
    }
}

#[tokio::test]
async fn result_builder_select_shaping_and_pg_query_builder_and_pgbouncer_mode() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (status, shaped) =
            send_req(&app, "GET", "/api/v1/tenants?select=id,slug", None).await;
        assert_eq!(status, StatusCode::OK, "[{backend}] select=id,slug");
        let first = shaped["data"]["tenants"][0].as_object().unwrap();
        assert!(first.contains_key("id"), "[{backend}] has id");
        assert!(first.contains_key("slug"), "[{backend}] has slug");
        assert!(!first.contains_key("dailyQuota"), "[{backend}] omits dailyQuota");
        assert!(shaped["data"]["meta"]["total"].is_number(), "[{backend}] preserves meta");

        let (status, excluded) =
            send_req(&app, "GET", "/api/v1/tenants?select=-dailyQuota", None).await;
        assert_eq!(status, StatusCode::OK, "[{backend}] select=-dailyQuota");
        let first_ex = excluded["data"]["tenants"][0].as_object().unwrap();
        assert!(!first_ex.contains_key("dailyQuota"));
        assert!(first_ex.contains_key("slug"));
    }

    if let Ok(admin_url) = std::env::var("TEST_DATABASE_URL") {
        if !admin_url.trim().is_empty() {
            let db_name = format!("smtpilot_test_{}", Uuid::new_v4().simple());
            let admin_pool = PgPoolOptions::new()
                .max_connections(2)
                .connect(&admin_url)
                .await
                .unwrap();
            sqlx::query(&format!(r#"CREATE DATABASE "{}""#, db_name))
                .execute(&admin_pool)
                .await
                .unwrap();
            admin_pool.close().await;

            let test_url = replace_db_name(&admin_url, &db_name);
            let mut pg_cfg = smtpilot_infrastructure::PgConnectionConfig::with_url(&test_url, 4);
            pg_cfg.pgbouncer_mode = true;
            PgStore::run_migrations_with_config(&pg_cfg).await.unwrap();
            let pg_store = PgStore::connect_with_config(&pg_cfg).await.unwrap();
            pg_store.seed_demo_data_if_empty().await.unwrap();

            let allowed = [
                smtpilot_domain::AllowedField {
                    api_name: "id",
                    db_column: "id",
                    field_type: smtpilot_domain::FieldType::Uuid,
                },
                smtpilot_domain::AllowedField {
                    api_name: "name",
                    db_column: "name",
                    field_type: smtpilot_domain::FieldType::String,
                },
                smtpilot_domain::AllowedField {
                    api_name: "dailyQuota",
                    db_column: "daily_quota",
                    field_type: smtpilot_domain::FieldType::Int,
                },
                smtpilot_domain::AllowedField {
                    api_name: "createdAt",
                    db_column: "created_at",
                    field_type: smtpilot_domain::FieldType::DateTime,
                },
            ];

            let mut params = std::collections::HashMap::new();
            params.insert("filter[name]".to_string(), "ICOT".to_string());
            params.insert("filter[dailyQuota]".to_string(), ">=1000".to_string());
            params.insert("sort".to_string(), "-dailyQuota".to_string());
            let opts = smtpilot_domain::JsonApiQueryOptions::from_raw(&params);
            let filters = smtpilot_domain::parse_filters(&opts.filter, &allowed);
            let sorts = smtpilot_domain::parse_sort(opts.sort.as_deref(), &allowed);

            let mut qb = sqlx::QueryBuilder::new("SELECT slug FROM tenants WHERE ");
            smtpilot_infrastructure::postgres::query_builder::apply_trash_filter(&mut qb, opts.trash);
            smtpilot_infrastructure::postgres::query_builder::apply_filters(
                &mut qb, &filters, &allowed,
            )
            .unwrap();
            smtpilot_infrastructure::postgres::query_builder::apply_sort(&mut qb, &sorts);
            smtpilot_infrastructure::postgres::query_builder::apply_pagination(
                &mut qb,
                opts.page_number,
                opts.page_size,
            );

            let slugs: Vec<String> = qb.build_query_scalar().fetch_all(pg_store.pool()).await.unwrap();
            assert_eq!(slugs, vec!["icot-core".to_string()]);
        }
    }
}

async fn verify_one_click_auth_for_state(backend: &str, state: AppState) {
    state.sync_registered_endpoints().await.unwrap();
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../registries");
    state
        .bootstrap_ags_access(
            &dir,
            Some("superadmin".to_string()),
            Some("admin@smtpilot.local".to_string()),
            Some("Admin@123456".to_string()),
        )
        .await
        .unwrap();

    let app = build_router(state);

    // 1. One-click register with email
    let (status, reg_email) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "Customer@Example.com", "password": "SecretPassword1" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] register by email");
    assert_eq!(reg_email["data"]["isNewUser"], true);
    assert_eq!(reg_email["data"]["user"]["email"], "customer@example.com");
    assert!(reg_email["data"]["user"]["username"].is_null());
    assert!(reg_email["data"]["user"]["emailVerifyAt"].is_null());
    assert!(reg_email["data"]["user"]["phoneVerifyAt"].is_null());
    assert_eq!(reg_email["data"]["user"]["roles"], json!(["user"]));
    let user_token = reg_email["data"]["token"].as_str().unwrap().to_string();

    // 2. GET /api/v1/auth/me with user token succeeds
    let auth_header = format!("Bearer {}", user_token);
    let (status, me_body) =
        send_req_with_auth(&app, "GET", "/api/v1/auth/me", None, Some(&auth_header)).await;
    assert_eq!(status, StatusCode::OK, "[{backend}] auth/me");
    assert_eq!(me_body["data"]["user"]["email"], "customer@example.com");

    // 3. Regular user cannot access admin dashboard stats -> 403
    let (status, _) = send_req_with_auth(
        &app,
        "GET",
        "/api/v1/dashboard/stats",
        None,
        Some(&auth_header),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "[{backend}] user 403 on admin stats");

    // 4. Existing email with wrong password -> 401
    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "customer@example.com", "password": "WrongPassword!" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "[{backend}] wrong password");

    // 5. Existing email with correct password -> 200 & isNewUser = false
    let (status, login_email) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "customer@example.com", "password": "SecretPassword1" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] login existing email");
    assert_eq!(login_email["data"]["isNewUser"], false);

    // 6. One-click register with non-email username -> username populated, email null
    let (status, reg_user) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "alice_sender", "password": "SecretPassword1" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] register by username");
    assert_eq!(reg_user["data"]["isNewUser"], true);
    assert_eq!(reg_user["data"]["user"]["username"], "alice_sender");
    assert!(reg_user["data"]["user"]["email"].is_null());

    // 7. Bootstrapped superAdmin login -> roles has superAdmin and can access dashboard stats
    let (status, admin_login) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "superadmin", "password": "Admin@123456" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] superAdmin login");
    let roles = admin_login["data"]["user"]["roles"].as_array().unwrap();
    assert!(roles.iter().any(|r| r == "superAdmin"));
    let admin_token = admin_login["data"]["token"].as_str().unwrap();
    let admin_header = format!("Bearer {}", admin_token);
    let (status, _) = send_req_with_auth(
        &app,
        "GET",
        "/api/v1/dashboard/stats",
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] superAdmin accesses stats");

    // 8. Forgot password: invalid email -> 422, valid existing/non-existing -> 200
    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/forgot-password",
        Some(json!({ "email": "not-an-email" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "[{backend}] invalid email 422");

    for em in ["customer@example.com", "unknown-user@example.org"] {
        let (status, fp_body) = send_req_with_auth(
            &app,
            "POST",
            "/api/v1/auth/forgot-password",
            Some(json!({ "email": em })),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "[{backend}] forgot-password {em}");
        assert_eq!(fp_body["data"]["email"], em);
    }
}

#[tokio::test]
async fn one_click_auth_forgot_password_and_me_flow() {
    let mem_store = Arc::new(InMemoryStore::seeded());
    let mem_repos = Repositories::from_store(mem_store);
    let mut mem_adapters = test_adapters();
    mem_adapters.authenticator = Arc::new(JwtTokenAuthenticator::new(
        mem_adapters.token_service.clone(),
        mem_repos.users.clone(),
    ));
    let mem_state = AppState::from_parts(mem_repos, mem_adapters);
    verify_one_click_auth_for_state("memory", mem_state).await;

    if let Ok(admin_url) = std::env::var("TEST_DATABASE_URL") {
        if !admin_url.trim().is_empty() {
            let db_name = format!("smtpilot_test_{}", Uuid::new_v4().simple());
            let admin_pool = PgPoolOptions::new()
                .max_connections(2)
                .connect(&admin_url)
                .await
                .unwrap();
            sqlx::query(&format!(r#"CREATE DATABASE "{}""#, db_name))
                .execute(&admin_pool)
                .await
                .unwrap();
            admin_pool.close().await;

            let test_url = replace_db_name(&admin_url, &db_name);
            let pg_store = PgStore::connect(&test_url, 5).await.unwrap();
            pg_store.run_migrations().await.unwrap();
            let pg_repos = Repositories::from_store(Arc::new(pg_store));
            let mut pg_adapters = test_adapters();
            pg_adapters.authenticator = Arc::new(JwtTokenAuthenticator::new(
                pg_adapters.token_service.clone(),
                pg_repos.users.clone(),
            ));
            let pg_state = AppState::from_parts(pg_repos, pg_adapters);
            verify_one_click_auth_for_state("postgres", pg_state).await;
        }
    }
}
