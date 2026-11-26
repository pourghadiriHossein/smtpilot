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
    DnsInspector, DomainDnsReport, IpReputationReport, SendingIp,
};
use smtpilot_infrastructure::{
    DryRunOrSmtpTransport, InMemoryStore, PgStore, RsaDkimSigner, StalwartBounceParser,
    StalwartMimeComposer,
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
            apps.push(("postgres", build_router(pg_state)));
        }
    }

    apps
}

async fn send_req(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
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
async fn delete_with_active_dependencies_returns_409_conflict() {
    for (backend, app) in test_apps().await {
        eprintln!("running against {backend}");

        let (_, list) = send_req(&app, "GET", "/api/v1/tenants", None).await;
        let seeded_tenant_id = list["data"]["tenants"][0]["id"].as_str().unwrap();

        let (status, body) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/tenants/{}", seeded_tenant_id),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::CONFLICT,
            "[{backend}] delete seeded tenant"
        );
        let deps = body["data"]["dependentTables"].as_array().unwrap();
        assert!(!deps.is_empty(), "[{backend}] dependentTables non-empty");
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
async fn delete_ip_pools_conflict_409_and_clean_204() {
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

        let (status, body) =
            send_req(&app, "DELETE", &format!("/api/v1/ip-pools/{}", tx_pool_id), None).await;
        assert_eq!(status, StatusCode::CONFLICT, "[{backend}] ip-pool 409");
        let deps: Vec<&str> = body["data"]["dependentTables"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert!(deps.contains(&"sending_ips"), "[{backend}] deps contain sending_ips");
        assert!(
            deps.contains(&"sending_domains"),
            "[{backend}] deps contain sending_domains"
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
async fn delete_sending_ips_conflict_409_and_clean_204() {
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

        let (status, body) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/sending-ips/{}", seeded_ip_id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "[{backend}] sending-ip 409");
        assert_eq!(
            body["data"]["dependentTables"],
            json!(["email_messages"]),
            "[{backend}] sending-ip dependentTables"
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
async fn delete_sending_domains_conflict_409_and_clean_204() {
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

        let (status, body) = send_req(
            &app,
            "DELETE",
            &format!("/api/v1/sending-domains/{}", seeded_dom_id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "[{backend}] domain 409");
        assert_eq!(
            body["data"]["dependentTables"],
            json!(["email_messages"]),
            "[{backend}] domain dependentTables"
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
