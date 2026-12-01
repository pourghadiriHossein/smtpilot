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
    AppError, AuthenticatedSubject, CertbotInstallResult, CertbotIssueInput, CertbotIssueResult,
    CertbotManager, CertbotStatus, DnsInspector, DomainDnsReport, IpReputationReport,
    PanelDomainDnsReport, SendingIp, TokenAuthenticator,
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

    async fn inspect_panel_domain(
        &self,
        domain: &str,
        expected_ip: Option<&str>,
    ) -> PanelDomainDnsReport {
        let points = !domain.starts_with("bad.");
        let ip = expected_ip.unwrap_or("203.0.113.10").to_string();
        PanelDomainDnsReport {
            domain: domain.to_string(),
            expected_ip: expected_ip.map(str::to_string),
            resolved_ips: if points { vec![ip] } else { vec!["198.51.100.99".to_string()] },
            ns_records: if points {
                vec!["ns1.smtpilot.test".to_string(), "ns2.smtpilot.test".to_string()]
            } else {
                vec![]
            },
            points_to_server: points,
            can_switch_to_domain: points,
        }
    }

    async fn query_records(&self, name: &str, record_type: &str) -> Vec<String> {
        if name.contains("unverified.") {
            return Vec::new();
        }
        match record_type.to_uppercase().as_str() {
            "MX" => vec![format!("10 mail.{}", name)],
            "CNAME" => {
                let base = name
                    .strip_prefix("autoconfig.")
                    .or_else(|| name.strip_prefix("autodiscover."))
                    .unwrap_or(name);
                vec![format!("mail.{}.", base)]
            }
            "TXT" => {
                if let Some(base) = name.strip_prefix("_dmarc.") {
                    vec![format!("v=DMARC1; p=quarantine; rua=mailto:dmarc@{}", base)]
                } else if !name.contains("._domainkey.") {
                    vec![format!("v=spf1 mx a:mail.{} -all", name)]
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }
}

struct MockCertbotManager {
    installed: std::sync::Mutex<bool>,
}

impl MockCertbotManager {
    fn new() -> Self {
        Self {
            installed: std::sync::Mutex::new(false),
        }
    }
}

#[async_trait]
impl CertbotManager for MockCertbotManager {
    async fn check_status(&self) -> CertbotStatus {
        let installed = *self.installed.lock().unwrap();
        CertbotStatus {
            installed,
            version: if installed {
                Some("certbot 2.11.0".to_string())
            } else {
                None
            },
        }
    }

    async fn install_certbot(&self) -> Result<CertbotInstallResult, AppError> {
        *self.installed.lock().unwrap() = true;
        Ok(CertbotInstallResult {
            installed: true,
            version: Some("certbot 2.11.0".to_string()),
            output: "Installed mock certbot 2.11.0".to_string(),
        })
    }

    async fn issue_certificate(
        &self,
        input: &CertbotIssueInput,
    ) -> Result<CertbotIssueResult, AppError> {
        if !*self.installed.lock().unwrap() {
            return Err(AppError::validation_single(
                "certbot",
                "Certbot is not installed.",
            ));
        }
        Ok(CertbotIssueResult {
            domain: input.domain.clone(),
            privkey_path: format!("/etc/letsencrypt/live/{}/privkey.pem", input.domain),
            fullchain_path: format!("/etc/letsencrypt/live/{}/fullchain.pem", input.domain),
            output: format!("Successfully received certificate for {}", input.domain),
        })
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
        certbot: Arc::new(MockCertbotManager::new()),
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
    assert_eq!(items.len(), 91);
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
    assert_eq!(first.assigned_permissions_count, 75);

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
    assert_eq!(second.assigned_permissions_count, 75);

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
    assert_eq!(created_email_only.assigned_permissions_count, 75);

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
            assert_eq!(pg_first.assigned_permissions_count, 75);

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
            assert_eq!(pg_second.assigned_permissions_count, 75);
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

    // 9. Self-service profile update & password change (auth-only, no ACL permission needed)
    let (status, _) = send_req_with_auth(
        &app,
        "PATCH",
        "/api/v1/auth/me",
        Some(json!({ "username": "unauthed" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "[{backend}] PATCH /auth/me requires token");

    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/change-password",
        Some(json!({ "currentPassword": "SecretPassword1", "newPassword": "NewPassword9" })),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "[{backend}] POST /auth/change-password requires token"
    );

    let (status, patched_me) = send_req_with_auth(
        &app,
        "PATCH",
        "/api/v1/auth/me",
        Some(json!({
            "username": "CustomerUser",
            "countryCode": "+98",
            "phone": "9121234567"
        })),
        Some(&auth_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] regular user updates own profile");
    assert_eq!(patched_me["data"]["user"]["username"], "customeruser");
    assert_eq!(patched_me["data"]["user"]["countryCode"], "+98");
    assert_eq!(patched_me["data"]["user"]["phone"], "9121234567");
    let patched_updated_at = patched_me["data"]["user"]["updatedAt"].as_str().unwrap().to_string();

    // No-op PATCH /auth/me does not bump updatedAt
    let (status, noop_me) = send_req_with_auth(
        &app,
        "PATCH",
        "/api/v1/auth/me",
        Some(json!({ "username": "customeruser" })),
        Some(&auth_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        noop_me["data"]["user"]["updatedAt"].as_str().unwrap(),
        patched_updated_at
    );

    // Wrong current password -> 422
    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/change-password",
        Some(json!({ "currentPassword": "WrongCurrent", "newPassword": "NewPassword9" })),
        Some(&auth_header),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "[{backend}] wrong current password 422");

    // Valid password change -> 200 and can login with new password
    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/change-password",
        Some(json!({ "currentPassword": "SecretPassword1", "newPassword": "NewPassword9" })),
        Some(&auth_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] user changes own password");

    let (status, relogin) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "customeruser", "password": "NewPassword9" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] login with new password succeeds");
    assert_eq!(relogin["data"]["isNewUser"], false);

    // 10. User-scoped self-service /api/v1/my-domains (auth-only, isolated per user)
    let (status, _) = send_req_with_auth(&app, "GET", "/api/v1/my-domains", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "[{backend}] my-domains requires token");

    let (status, my_dom_created) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-domains",
        Some(json!({ "domain": "MyBrand.Example.com" })),
        Some(&auth_header),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "[{backend}] user creates own domain");
    assert_eq!(my_dom_created["data"]["domain"]["domain"], "mybrand.example.com");
    assert_eq!(my_dom_created["data"]["domain"]["adminPermit"], false);
    assert_eq!(my_dom_created["data"]["domain"]["dnsStatus"], "pending");
    assert_eq!(my_dom_created["data"]["domain"]["mxVerified"], false);
    assert!(my_dom_created["data"]["domain"].get("dkimPrivateKey").is_none());
    assert_eq!(
        my_dom_created["data"]["dnsRecords"].as_array().unwrap().len(),
        6
    );
    let my_dom_id = my_dom_created["data"]["domain"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (status, my_dom_list) = send_req_with_auth(
        &app,
        "GET",
        "/api/v1/my-domains?page[number]=1&page[size]=10&filter[domain]=mybrand",
        None,
        Some(&auth_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] list own domains");
    assert_eq!(my_dom_list["data"]["domains"].as_array().unwrap().len(), 1);

    let (status, my_dns_list) = send_req_with_auth(
        &app,
        "GET",
        &format!("/api/v1/my-domains/{my_dom_id}/dns-records?page[number]=1&page[size]=10"),
        None,
        Some(&auth_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] list own domain DNS records");
    assert_eq!(my_dns_list["data"]["dnsRecords"].as_array().unwrap().len(), 6);

    // Admin user cannot see another user's domain in /my-domains or its DNS records
    let (status, admin_my_doms) = send_req_with_auth(
        &app,
        "GET",
        "/api/v1/my-domains",
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(admin_my_doms["data"]["domains"].as_array().unwrap().is_empty());

    let (status, _) = send_req_with_auth(
        &app,
        "GET",
        &format!("/api/v1/my-domains/{my_dom_id}/dns-records"),
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "[{backend}] another user cannot access my-domains DNS records"
    );

    // Admin grants adminPermit via PATCH /api/v1/domains/{id}
    let (status, permit_res) = send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/domains/{my_dom_id}"),
        Some(json!({ "adminPermit": true })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] admin grants adminPermit");
    assert_eq!(permit_res["data"]["domain"]["adminPermit"], true);
    let permit_updated_at = permit_res["data"]["domain"]["updatedAt"]
        .as_str()
        .unwrap()
        .to_string();

    // No-op PATCH /api/v1/domains/{id} preserves updatedAt
    let (status, permit_noop) = send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/domains/{my_dom_id}"),
        Some(json!({ "adminPermit": true })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        permit_noop["data"]["domain"]["updatedAt"].as_str().unwrap(),
        permit_updated_at
    );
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

async fn verify_settings_flow_for_state(backend: &str, state: AppState) {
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

    let inserted_first = state.bootstrap_settings(&dir).await.unwrap();
    assert!(inserted_first > 0, "[{backend}] seeds settings.json");
    let inserted_second = state.bootstrap_settings(&dir).await.unwrap();
    assert_eq!(inserted_second, 0, "[{backend}] ignores existing setting keys");

    let app = build_router(state);

    let (status, login_res) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "superadmin", "password": "Admin@123456" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] admin login");
    let admin_header = format!("Bearer {}", login_res["data"]["token"].as_str().unwrap());

    // 1. List settings filtered by category=dns, seo, ssl
    let (status, dns_list) =
        send_req_with_auth(&app, "GET", "/api/v1/settings?category=dns", None, Some(&admin_header))
            .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] list dns settings");
    assert!(dns_list["data"]["settings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|s| s["category"] == "dns"));

    let (status, seo_list) =
        send_req_with_auth(&app, "GET", "/api/v1/settings?category=seo", None, Some(&admin_header))
            .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] list seo settings");
    assert!(!seo_list["data"]["settings"].as_array().unwrap().is_empty());

    let (status, ssl_list) =
        send_req_with_auth(&app, "GET", "/api/v1/settings?category=ssl", None, Some(&admin_header))
            .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] list ssl settings");
    let ssl_mode_id = ssl_list["data"]["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "ssl.mode")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 2. Live general.allow_registration=false blocks new user registration
    let (status, gen_list) = send_req_with_auth(
        &app,
        "GET",
        "/api/v1/settings?category=general",
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let allow_reg_id = gen_list["data"]["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "general.allow_registration")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, _) = send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/settings/{allow_reg_id}"),
        Some(json!({ "value": "false" })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "blocked_new_user", "password": "SecretPassword1" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "[{backend}] registration disabled");

    // 3. CRUD: create, patch, delete (204 then 404)
    let (status, created) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/settings",
        Some(json!({
            "category": "general",
            "title": "Custom Banner",
            "key": "general.custom_banner",
            "value": "Hello",
            "meta": { "inputType": "text" }
        })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "[{backend}] create setting");
    let setting_id = created["data"]["setting"]["id"].as_str().unwrap();

    let (status, patched) = send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/settings/{setting_id}"),
        Some(json!({ "value": "Updated" })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] patch setting");
    assert_eq!(patched["data"]["setting"]["value"], "Updated");

    let (status, _) = send_req_with_auth(
        &app,
        "DELETE",
        &format!("/api/v1/settings/{setting_id}"),
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "[{backend}] delete setting 204");

    let (status, _) = send_req_with_auth(
        &app,
        "DELETE",
        &format!("/api/v1/settings/{setting_id}"),
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "[{backend}] repeat delete 404");

    // Secret setting masks value in API responses
    let (status, secret_created) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/settings",
        Some(json!({
            "category": "security",
            "title": "Provider API Token",
            "key": "security.provider_token",
            "value": "super-secret-token",
            "isSecret": true
        })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "[{backend}] create secret setting");
    assert_eq!(secret_created["data"]["setting"]["isSecret"], true);
    assert_eq!(secret_created["data"]["setting"]["value"], "********");
    let secret_id = secret_created["data"]["setting"]["id"].as_str().unwrap();
    let (status, secret_fetched) = send_req_with_auth(
        &app,
        "GET",
        &format!("/api/v1/settings/{secret_id}"),
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(secret_fetched["data"]["setting"]["value"], "********");

    // 4. DNS verification & switch_to_domain locks domain and creates domain + Stalwart DNS records
    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/settings/dns/switch-to-domain",
        Some(json!({ "domain": "bad.smtpilot.test", "serverIp": "203.0.113.10" })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, switched) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/settings/dns/switch-to-domain",
        Some(json!({ "domain": "panel.smtpilot.test", "serverIp": "203.0.113.10" })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] switch to domain");
    assert_eq!(switched["data"]["domain"]["domain"], "panel.smtpilot.test");
    assert_eq!(switched["data"]["domain"]["adminPermit"], true);
    assert_eq!(switched["data"]["domain"]["dnsStatus"], "pending");
    assert_eq!(switched["data"]["domain"]["mxVerified"], false);
    assert_eq!(switched["data"]["domain"]["dkimSelector"], "smtpilot1");
    assert!(
        switched["data"]["domain"]["dkimPublicKey"]
            .as_str()
            .is_some_and(|s| s.contains("v=DKIM1")),
        "[{backend}] dkimPublicKey present"
    );
    assert!(
        switched["data"]["domain"].get("dkimPrivateKey").is_none(),
        "[{backend}] dkimPrivateKey must never be serialized"
    );
    assert!(
        switched["data"]["domain"]["meta"]
            .get("dkimPrivateKeyPem")
            .is_none(),
        "[{backend}] dkimPrivateKeyPem must not be in meta"
    );
    let dns_records = switched["data"]["dnsRecords"].as_array().unwrap();
    assert_eq!(dns_records.len(), 8, "[{backend}] 8 DNS records generated (2 A + 6 mail)");
    let mx_rec = dns_records
        .iter()
        .find(|r| r["type"] == "mx")
        .expect("MX record present");
    assert_eq!(mx_rec["priority"], 10);
    assert_eq!(mx_rec["purpose"], "inbound_mx");
    assert_eq!(mx_rec["verificationStatus"], "pending");
    assert_eq!(mx_rec["value"], "mail.panel.smtpilot.test");

    // Repeated switch_to_domain is rejected with 422 because panel domain is locked
    let locked_req = Request::builder()
        .method("POST")
        .uri("/api/v1/settings/dns/switch-to-domain")
        .header("host", "panel.smtpilot.test:1234")
        .header("content-type", "application/json")
        .header("authorization", &admin_header)
        .body(Body::from(
            json!({ "domain": "other.smtpilot.test", "serverIp": "203.0.113.10" }).to_string(),
        ))
        .unwrap();
    let locked_resp = app.clone().oneshot(locked_req).await.unwrap();
    assert_eq!(
        locked_resp.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "[{backend}] domain locked"
    );

    // 5. List /api/v1/domains and /api/v1/domains/{id}/dns-records
    let domain_id = switched["data"]["domain"]["id"].as_str().unwrap();
    let doms_req = Request::builder()
        .method("GET")
        .uri("/api/v1/domains")
        .header("host", "panel.smtpilot.test:1234")
        .header("authorization", &admin_header)
        .body(Body::empty())
        .unwrap();
    let doms_resp = app.clone().oneshot(doms_req).await.unwrap();
    assert_eq!(doms_resp.status(), StatusCode::OK);
    let doms_bytes = axum::body::to_bytes(doms_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let doms_res: Value = serde_json::from_slice(&doms_bytes).unwrap();
    assert_eq!(doms_res["data"]["domains"].as_array().unwrap().len(), 1);

    let recs_req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/domains/{domain_id}/dns-records"))
        .header("host", "panel.smtpilot.test:1234")
        .header("authorization", &admin_header)
        .body(Body::empty())
        .unwrap();
    let recs_resp = app.clone().oneshot(recs_req).await.unwrap();
    assert_eq!(recs_resp.status(), StatusCode::OK);
    let recs_bytes = axum::body::to_bytes(recs_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let recs_res: Value = serde_json::from_slice(&recs_bytes).unwrap();
    assert_eq!(recs_res["data"]["dnsRecords"].as_array().unwrap().len(), 8);

    // 6. SSL / Certbot flow (switch ssl.mode=internal, check status, install, issue)
    let mode_req = Request::builder()
        .method("PATCH")
        .uri(format!("/api/v1/settings/{ssl_mode_id}"))
        .header("host", "panel.smtpilot.test:1234")
        .header("content-type", "application/json")
        .header("authorization", &admin_header)
        .body(Body::from(json!({ "value": "internal" }).to_string()))
        .unwrap();
    let mode_resp = app.clone().oneshot(mode_req).await.unwrap();
    assert_eq!(mode_resp.status(), StatusCode::OK);

    let cb_status_req = Request::builder()
        .method("GET")
        .uri("/api/v1/settings/ssl/certbot-status")
        .header("host", "panel.smtpilot.test:1234")
        .header("authorization", &admin_header)
        .body(Body::empty())
        .unwrap();
    let cb_status_resp = app.clone().oneshot(cb_status_req).await.unwrap();
    assert_eq!(cb_status_resp.status(), StatusCode::OK);
    let cb_status_bytes = axum::body::to_bytes(cb_status_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let cb_status: Value = serde_json::from_slice(&cb_status_bytes).unwrap();
    assert_eq!(cb_status["data"]["certbot"]["installed"], false);

    let cb_inst_req = Request::builder()
        .method("POST")
        .uri("/api/v1/settings/ssl/install-certbot")
        .header("host", "panel.smtpilot.test:1234")
        .header("authorization", &admin_header)
        .body(Body::empty())
        .unwrap();
    let cb_inst_resp = app.clone().oneshot(cb_inst_req).await.unwrap();
    assert_eq!(cb_inst_resp.status(), StatusCode::OK);
    let cb_inst_bytes = axum::body::to_bytes(cb_inst_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let cb_inst: Value = serde_json::from_slice(&cb_inst_bytes).unwrap();
    assert_eq!(cb_inst["data"]["certbot"]["installed"], true);

    let ssl_issue_req = Request::builder()
        .method("POST")
        .uri("/api/v1/settings/ssl/issue")
        .header("host", "panel.smtpilot.test:1234")
        .header("content-type", "application/json")
        .header("authorization", &admin_header)
        .body(Body::from(
            json!({
                "email": "ops@panel.smtpilot.test",
                "agreeTos": true,
                "challengeMethod": "standalone"
            })
            .to_string(),
        ))
        .unwrap();
    let ssl_issue_resp = app.clone().oneshot(ssl_issue_req).await.unwrap();
    assert_eq!(ssl_issue_resp.status(), StatusCode::OK, "[{backend}] issue SSL");
    let ssl_issue_bytes = axum::body::to_bytes(ssl_issue_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let ssl_issue: Value = serde_json::from_slice(&ssl_issue_bytes).unwrap();
    assert_eq!(
        ssl_issue["data"]["ssl"]["privkeyPath"],
        "/etc/letsencrypt/live/panel.smtpilot.test/privkey.pem"
    );

    let ssl_settings_req = Request::builder()
        .method("GET")
        .uri("/api/v1/settings?category=ssl")
        .header("host", "panel.smtpilot.test:1234")
        .header("authorization", &admin_header)
        .body(Body::empty())
        .unwrap();
    let ssl_settings_resp = app.clone().oneshot(ssl_settings_req).await.unwrap();
    assert_eq!(ssl_settings_resp.status(), StatusCode::OK);
    let ssl_settings_bytes = axum::body::to_bytes(ssl_settings_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let ssl_settings_res: Value = serde_json::from_slice(&ssl_settings_bytes).unwrap();
    let ssl_status_val = ssl_settings_res["data"]["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "ssl.status")
        .and_then(|s| s["value"].as_str());
    assert_eq!(ssl_status_val, Some("valid"));

    // 7. Host enforcement: /api/v1/health bypasses, other IP host requests return 403, domain host allowed
    let health_ip_req = Request::builder()
        .method("GET")
        .uri("/api/v1/health")
        .header("host", "203.0.113.10:1234")
        .body(Body::empty())
        .unwrap();
    let health_ip_resp = app.clone().oneshot(health_ip_req).await.unwrap();
    assert_eq!(health_ip_resp.status(), StatusCode::OK, "[{backend}] health bypasses lock");

    let ip_req = Request::builder()
        .method("GET")
        .uri("/api/v1/settings")
        .header("host", "203.0.113.10:1234")
        .header("authorization", &admin_header)
        .body(Body::empty())
        .unwrap();
    let ip_resp = app.clone().oneshot(ip_req).await.unwrap();
    assert_eq!(ip_resp.status(), StatusCode::FORBIDDEN, "[{backend}] IP host blocked");

    let robots_req = Request::builder()
        .method("GET")
        .uri("/robots.txt")
        .header("host", "panel.smtpilot.test:1234")
        .body(Body::empty())
        .unwrap();
    let robots_resp = app.clone().oneshot(robots_req).await.unwrap();
    assert_eq!(robots_resp.status(), StatusCode::OK, "[{backend}] robots.txt");

    let sitemap_req = Request::builder()
        .method("GET")
        .uri("/sitemap.xml")
        .header("host", "panel.smtpilot.test:1234")
        .body(Body::empty())
        .unwrap();
    let sitemap_resp = app.oneshot(sitemap_req).await.unwrap();
    assert_eq!(sitemap_resp.status(), StatusCode::OK, "[{backend}] sitemap.xml");

    // 8. Verify endpoints.json assigns domain/DNS/SSL endpoints to service "domain"
    let endpoints_raw =
        std::fs::read_to_string(dir.join("endpoints.json")).expect("read endpoints.json");
    let endpoints_json: Value = serde_json::from_str(&endpoints_raw).unwrap();
    let domain_eps: Vec<&Value> = endpoints_json["endpoints"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|ep| {
            let p = ep["path"].as_str().unwrap_or("");
            p.starts_with("^api/v1/domains")
                || p.starts_with("^api/v1/settings/dns/")
                || p.starts_with("^api/v1/settings/ssl/")
        })
        .collect();
    assert_eq!(domain_eps.len(), 9);
    for ep in domain_eps {
        assert_eq!(ep["service"], "domain", "endpoint {} must belong to domain service", ep["path"]);
    }
}

#[tokio::test]
async fn settings_seed_crud_dns_verify_and_domain_lock() {
    let mem_store = Arc::new(InMemoryStore::seeded());
    let mem_repos = Repositories::from_store(mem_store);
    let mut mem_adapters = test_adapters();
    mem_adapters.authenticator = Arc::new(JwtTokenAuthenticator::new(
        mem_adapters.token_service.clone(),
        mem_repos.users.clone(),
    ));
    let mem_state = AppState::from_parts(mem_repos, mem_adapters);
    verify_settings_flow_for_state("memory", mem_state).await;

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
            verify_settings_flow_for_state("postgres", pg_state).await;
        }
    }
}

async fn verify_ags_access_flow_for_state(backend: &str, state: AppState) {
    state.sync_registered_endpoints().await.unwrap();
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../registries");
    state
        .bootstrap_ags_access(
            &dir,
            Some("admin".to_string()),
            Some("admin@smtpilot.test".to_string()),
            Some("AdminPass123!".to_string()),
        )
        .await
        .unwrap();
    let app = smtpilot_api::build_router(state);

    let (status, login) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "admin", "password": "AdminPass123!" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] admin login");
    let admin_header = format!("Bearer {}", login["data"]["token"].as_str().unwrap());

    // 1. List permissions
    let (status, perms_res) =
        send_req_with_auth(&app, "GET", "/api/v1/permissions?page[size]=200", None, Some(&admin_header))
            .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] list permissions");
    let perms = perms_res["data"]["permissions"].as_array().unwrap();
    assert!(perms.len() >= 50, "[{backend}] expected >=50 permissions");

    // 2. Role CRUD + sync permissions + noop PATCH + DELETE 204/404
    let (status, role_created) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/roles",
        Some(json!({
            "key": "auditor",
            "title": "Security Auditor",
            "permissions": ["users.list", "roles.list"]
        })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "[{backend}] create role");
    let role_id = role_created["data"]["role"]["id"].as_str().unwrap().to_string();
    let initial_updated_at = role_created["data"]["role"]["updatedAt"]
        .as_str()
        .unwrap()
        .to_string();

    // No-op PATCH must not change updatedAt
    let (status, role_noop) = send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/roles/{role_id}"),
        Some(json!({ "title": "Security Auditor" })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] noop role patch");
    assert_eq!(
        role_noop["data"]["role"]["updatedAt"].as_str().unwrap(),
        initial_updated_at
    );

    // Sync role permissions
    let (status, role_synced) = send_req_with_auth(
        &app,
        "PUT",
        &format!("/api/v1/roles/{role_id}/permissions"),
        Some(json!({ "permissions": ["users.list", "permissions.list"] })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] sync role permissions");
    assert_eq!(
        role_synced["data"]["role"]["permissions"],
        json!(["permissions.list", "users.list"])
    );

    // 3. User CRUD + sync access (roles + direct permissions) + DELETE 204/404
    let (status, user_created) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/users",
        Some(json!({
            "username": "OpsUser",
            "email": "Ops@Smtpilot.Test",
            "password": "Secret123!",
            "roles": ["auditor"],
            "permissions": ["tenants.list"]
        })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "[{backend}] create user");
    assert_eq!(user_created["data"]["user"]["username"], "opsuser");
    assert_eq!(user_created["data"]["user"]["email"], "ops@smtpilot.test");
    let user_id = user_created["data"]["user"]["id"].as_str().unwrap().to_string();
    assert_eq!(user_created["data"]["user"]["roles"], json!(["auditor"]));
    assert_eq!(
        user_created["data"]["user"]["directPermissions"],
        json!(["tenants.list"])
    );
    assert_eq!(
        user_created["data"]["user"]["effectivePermissions"],
        json!(["permissions.list", "tenants.list", "users.list"])
    );

    // Update user status via PATCH
    let (status, user_patched) = send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/users/{user_id}"),
        Some(json!({ "status": "inactive" })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] patch user status");
    assert_eq!(user_patched["data"]["user"]["status"], "inactive");

    // Sync user access
    let (status, user_synced) = send_req_with_auth(
        &app,
        "PUT",
        &format!("/api/v1/users/{user_id}/access"),
        Some(json!({
            "roles": ["user", "auditor"],
            "permissions": ["settings.list"]
        })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] sync user access");
    assert_eq!(
        user_synced["data"]["user"]["directPermissions"],
        json!(["settings.list"])
    );
    assert!(user_synced["data"]["user"]["effectivePermissions"]
        .as_array()
        .unwrap()
        .contains(&json!("settings.list")));
    assert!(user_synced["data"]["user"]["effectivePermissions"]
        .as_array()
        .unwrap()
        .contains(&json!("users.list")));

    // LIKE filtering & 10-per-page pagination on users and roles
    let (status, filtered_users) = send_req_with_auth(
        &app,
        "GET",
        "/api/v1/users?page[number]=1&page[size]=10&filter[username]=ops&filter[email]=smtpilot",
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] filter users");
    assert_eq!(filtered_users["data"]["meta"]["perPage"], 10);
    assert_eq!(filtered_users["data"]["users"].as_array().unwrap().len(), 1);
    assert_eq!(filtered_users["data"]["users"][0]["username"], "opsuser");

    let (status, filtered_roles) = send_req_with_auth(
        &app,
        "GET",
        "/api/v1/roles?page[number]=1&page[size]=10&filter[key]=aud&filter[title]=security",
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "[{backend}] filter roles");
    assert_eq!(filtered_roles["data"]["meta"]["perPage"], 10);
    assert_eq!(filtered_roles["data"]["roles"].as_array().unwrap().len(), 1);
    assert_eq!(filtered_roles["data"]["roles"][0]["key"], "auditor");

    // Delete user (204 then 404)
    let (status, _) = send_req_with_auth(
        &app,
        "DELETE",
        &format!("/api/v1/users/{user_id}"),
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "[{backend}] delete user 204");

    let (status, _) = send_req_with_auth(
        &app,
        "DELETE",
        &format!("/api/v1/users/{user_id}"),
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "[{backend}] delete user 404");

    // Delete role (204 then 404)
    let (status, _) = send_req_with_auth(
        &app,
        "DELETE",
        &format!("/api/v1/roles/{role_id}"),
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "[{backend}] delete role 204");

    let (status, _) = send_req_with_auth(
        &app,
        "DELETE",
        &format!("/api/v1/roles/{role_id}"),
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "[{backend}] delete role 404");
}

#[tokio::test]
async fn ags_users_roles_and_permissions_management() {
    let mem_store = Arc::new(InMemoryStore::seeded());
    let mem_repos = Repositories::from_store(mem_store);
    let mut mem_adapters = test_adapters();
    mem_adapters.authenticator = Arc::new(JwtTokenAuthenticator::new(
        mem_adapters.token_service.clone(),
        mem_repos.users.clone(),
    ));
    let mem_state = AppState::from_parts(mem_repos, mem_adapters);
    verify_ags_access_flow_for_state("memory", mem_state).await;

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
            verify_ags_access_flow_for_state("postgres", pg_state).await;
        }
    }
}

#[tokio::test]
async fn test_managed_domain_live_dns_verification() {
    let mem_store = Arc::new(InMemoryStore::seeded());
    let mem_repos = Repositories::from_store(mem_store);
    let mut mem_adapters = test_adapters();
    mem_adapters.authenticator = Arc::new(JwtTokenAuthenticator::new(
        mem_adapters.token_service.clone(),
        mem_repos.users.clone(),
    ));
    let state = AppState::from_parts(mem_repos, mem_adapters);
    state.sync_registered_endpoints().await.unwrap();
    state
        .bootstrap_ags_access(
            &smtpilot_api::registry::default_registries_dir(),
            Some("admin".to_string()),
            Some("admin@smtpilot.local".to_string()),
            Some("AdminPassword123!".to_string()),
        )
        .await
        .unwrap();
    let app = smtpilot_api::build_router(state);

    // 1. Login/register user1 & user2
    let (status, body) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "dnsuser1@example.com", "password": "UserPass123!" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let user1_header = format!("Bearer {}", body["data"]["token"].as_str().unwrap());

    let (status, body) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "dnsuser2@example.com", "password": "UserPass123!" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let user2_header = format!("Bearer {}", body["data"]["token"].as_str().unwrap());

    // 2. Admin login
    let (status, body) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let admin_header = format!("Bearer {}", body["data"]["token"].as_str().unwrap());

    // 3. User1 creates a domain
    let (status, body) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-domains",
        Some(json!({ "domain": "verifyme.example.com" })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let domain_id = body["data"]["domain"]["id"].as_str().unwrap().to_string();

    // 4. User1 verifies DNS -> partial (MX, SPF, DMARC, autoconfig, autodiscover = 5/6)
    let (status, body) = send_req_with_auth(
        &app,
        "POST",
        &format!("/api/v1/my-domains/{domain_id}/verify-dns"),
        None,
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["verifiedCount"], 5);
    assert_eq!(body["data"]["totalCount"], 6);
    assert_eq!(body["data"]["domain"]["dnsStatus"], "partial");
    assert_eq!(body["data"]["domain"]["mxVerified"], true);
    assert_eq!(body["data"]["domain"]["spfVerified"], true);
    assert_eq!(body["data"]["domain"]["dmarcVerified"], true);
    assert!(body["data"]["domain"]["lastDnsCheckedAt"].is_string());

    // 5. User2 cannot verify User1's domain (404)
    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        &format!("/api/v1/my-domains/{domain_id}/verify-dns"),
        None,
        Some(&user2_header),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // 6. Admin can verify via /api/v1/domains/{id}/verify-dns
    let (status, body) = send_req_with_auth(
        &app,
        "POST",
        &format!("/api/v1/domains/{domain_id}/verify-dns"),
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["verifiedCount"], 5);

    // 7. Unverified domain stays pending with failed records
    let (status, body) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-domains",
        Some(json!({ "domain": "unverified.example.com" })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let unverified_id = body["data"]["domain"]["id"].as_str().unwrap().to_string();

    let (status, body) = send_req_with_auth(
        &app,
        "POST",
        &format!("/api/v1/my-domains/{unverified_id}/verify-dns"),
        None,
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["verifiedCount"], 0);
    assert_eq!(body["data"]["domain"]["dnsStatus"], "pending");
    let recs = body["data"]["dnsRecords"].as_array().unwrap();
    assert!(recs.iter().all(|r| r["verificationStatus"] == "failed"));
}

#[tokio::test]
async fn test_mail_accounts_lifecycle_and_domain_gates() {
    let mem_store = Arc::new(InMemoryStore::seeded());
    let mem_repos = Repositories::from_store(mem_store);
    let mut mem_adapters = test_adapters();
    mem_adapters.authenticator = Arc::new(JwtTokenAuthenticator::new(
        mem_adapters.token_service.clone(),
        mem_repos.users.clone(),
    ));
    let domain_repo = mem_repos.managed_domains.clone();
    let state = AppState::from_parts(mem_repos, mem_adapters);
    state.sync_registered_endpoints().await.unwrap();
    state
        .bootstrap_ags_access(
            &smtpilot_api::registry::default_registries_dir(),
            Some("admin".to_string()),
            Some("admin@smtpilot.local".to_string()),
            Some("AdminPassword123!".to_string()),
        )
        .await
        .unwrap();
    let app = smtpilot_api::build_router(state);

    // 1. Login user1, user2, admin
    let (_, body) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "mbuser1@example.com", "password": "UserPass123!" })),
    )
    .await;
    let user1_header = format!("Bearer {}", body["data"]["token"].as_str().unwrap());

    let (_, body) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "mbuser2@example.com", "password": "UserPass123!" })),
    )
    .await;
    let user2_header = format!("Bearer {}", body["data"]["token"].as_str().unwrap());

    let (_, body) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
    )
    .await;
    let admin_header = format!("Bearer {}", body["data"]["token"].as_str().unwrap());

    // 2. User1 creates domain -> adminPermit = false, dnsStatus = pending
    let (status, body) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-domains",
        Some(json!({ "domain": "mailbox.example.com" })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let domain_id_str = body["data"]["domain"]["id"].as_str().unwrap().to_string();
    let domain_id = Uuid::parse_str(&domain_id_str).unwrap();

    // 3. Cannot create mail account when adminPermit = false (422)
    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-mail-accounts",
        Some(json!({
            "domainId": domain_id_str,
            "localPart": "info",
            "password": "MailPassword123!"
        })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // 4. Admin grants permit, but dnsStatus is still pending -> 422
    let (status, _) = send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/domains/{domain_id_str}"),
        Some(json!({ "adminPermit": true })),
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-mail-accounts",
        Some(json!({
            "domainId": domain_id_str,
            "localPart": "info",
            "password": "MailPassword123!"
        })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // 5. Mark domain dnsStatus = verified -> now mail account creation succeeds (201)
    let mut dom = domain_repo.find_domain_by_id(domain_id).await.unwrap().unwrap();
    dom.dns_status = smtpilot_domain::DomainDnsStatus::Verified;
    domain_repo.save_domain(dom).await.unwrap();

    let (status, body) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-mail-accounts",
        Some(json!({
            "domainId": domain_id_str,
            "localPart": "Info",
            "displayName": "Info Desk",
            "password": "MailPassword123!",
            "quotaMb": 2048,
            "dailySendLimit": 1000
        })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["data"]["mailAccount"]["email"], "info@mailbox.example.com");
    assert!(body["data"]["mailAccount"].get("passwordHash").is_none());
    let account_id = body["data"]["mailAccount"]["id"].as_str().unwrap().to_string();
    let created_updated_at = body["data"]["mailAccount"]["updatedAt"].as_str().unwrap().to_string();

    // 6. Duplicate localPart -> 422
    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-mail-accounts",
        Some(json!({
            "domainId": domain_id_str,
            "localPart": "info",
            "password": "MailPassword123!"
        })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // 7. No-op PATCH does not change updatedAt
    let (status, body) = send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/my-mail-accounts/{account_id}"),
        Some(json!({ "quotaMb": 2048 })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["mailAccount"]["updatedAt"], created_updated_at);

    // 8. Explicit null on required quotaMb -> 422
    let (status, _) = send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/my-mail-accounts/{account_id}"),
        Some(json!({ "quotaMb": null })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // 9. Cross-user PATCH & DELETE -> 404
    let (status, _) = send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/my-mail-accounts/{account_id}"),
        Some(json!({ "status": "suspended" })),
        Some(&user2_header),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = send_req_with_auth(
        &app,
        "DELETE",
        &format!("/api/v1/my-mail-accounts/{account_id}"),
        None,
        Some(&user2_header),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // 10. Admin list & Owner DELETE (204 then 404)
    let (status, body) = send_req_with_auth(
        &app,
        "GET",
        "/api/v1/mail-accounts",
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["mailAccounts"].as_array().unwrap().len(), 1);

    let (status, _) = send_req_with_auth(
        &app,
        "DELETE",
        &format!("/api/v1/my-mail-accounts/{account_id}"),
        None,
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = send_req_with_auth(
        &app,
        "DELETE",
        &format!("/api/v1/my-mail-accounts/{account_id}"),
        None,
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_mailbox_http_send_and_logs() {
    let mem_store = Arc::new(InMemoryStore::seeded());
    let mem_repos = Repositories::from_store(mem_store);
    let mut mem_adapters = test_adapters();
    mem_adapters.authenticator = Arc::new(JwtTokenAuthenticator::new(
        mem_adapters.token_service.clone(),
        mem_repos.users.clone(),
    ));
    let domain_repo = mem_repos.managed_domains.clone();
    let state = AppState::from_parts(mem_repos, mem_adapters);
    state.sync_registered_endpoints().await.unwrap();
    state
        .bootstrap_ags_access(
            &smtpilot_api::registry::default_registries_dir(),
            Some("admin".to_string()),
            Some("admin@smtpilot.local".to_string()),
            Some("AdminPassword123!".to_string()),
        )
        .await
        .unwrap();
    let app = smtpilot_api::build_router(state);

    // 1. Login user1, user2, admin
    let (_, body) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "senduser1@example.com", "password": "UserPass123!" })),
    )
    .await;
    let user1_header = format!("Bearer {}", body["data"]["token"].as_str().unwrap());

    let (_, body) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "senduser2@example.com", "password": "UserPass123!" })),
    )
    .await;
    let user2_header = format!("Bearer {}", body["data"]["token"].as_str().unwrap());

    let (_, body) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
    )
    .await;
    let admin_header = format!("Bearer {}", body["data"]["token"].as_str().unwrap());

    // 2. User1 creates domain, admin approves & marks verified
    let (_, body) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-domains",
        Some(json!({ "domain": "sendbox.example.com" })),
        Some(&user1_header),
    )
    .await;
    let domain_id_str = body["data"]["domain"]["id"].as_str().unwrap().to_string();
    let domain_id = Uuid::parse_str(&domain_id_str).unwrap();

    send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/domains/{domain_id_str}"),
        Some(json!({ "adminPermit": true })),
        Some(&admin_header),
    )
    .await;

    let mut dom = domain_repo.find_domain_by_id(domain_id).await.unwrap().unwrap();
    dom.dns_status = smtpilot_domain::DomainDnsStatus::Verified;
    domain_repo.save_domain(dom).await.unwrap();

    // 3. Create mailbox with dailySendLimit = 1
    let (status, body) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-mail-accounts",
        Some(json!({
            "domainId": domain_id_str,
            "localPart": "hello",
            "displayName": "Hello Sender",
            "password": "MailPassword123!",
            "dailySendLimit": 1
        })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let mailbox_id = body["data"]["mailAccount"]["id"].as_str().unwrap().to_string();

    // 4. Send email from active mailbox -> 201 Created, dkimSigned = true, status = dry_run
    let (status, body) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-mail/send",
        Some(json!({
            "mailAccountId": mailbox_id,
            "toEmail": "recipient@external.test",
            "subject": "Phase 4 Test",
            "htmlBody": "<p>Hello from SMTPilot</p>"
        })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["data"]["mailLog"]["dkimSigned"], true);
    assert_eq!(body["data"]["mailLog"]["status"], "dry_run");
    assert_eq!(body["data"]["mailLog"]["fromEmail"], "hello@sendbox.example.com");
    assert!(body["data"]["rawRfc822"].as_str().unwrap().contains("DKIM-Signature:"));

    // 5. Cross-user send -> 404
    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-mail/send",
        Some(json!({
            "mailAccountId": mailbox_id,
            "toEmail": "recipient@external.test",
            "subject": "Hijack",
            "textBody": "No"
        })),
        Some(&user2_header),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // 6. Daily limit reached -> 422
    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-mail/send",
        Some(json!({
            "mailAccountId": mailbox_id,
            "toEmail": "recipient@external.test",
            "subject": "Second today",
            "textBody": "Over limit"
        })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // 7. Logs visible in /my-mail/logs and /mail/logs
    let (status, body) = send_req_with_auth(
        &app,
        "GET",
        "/api/v1/my-mail/logs",
        None,
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["mailLogs"].as_array().unwrap().len(), 1);

    let (status, body) = send_req_with_auth(
        &app,
        "GET",
        "/api/v1/mail/logs",
        None,
        Some(&admin_header),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["mailLogs"].as_array().unwrap().len(), 1);

    // 8. Suspend mailbox -> send returns 422
    send_req_with_auth(
        &app,
        "PATCH",
        &format!("/api/v1/my-mail-accounts/{mailbox_id}"),
        Some(json!({ "status": "suspended" })),
        Some(&user1_header),
    )
    .await;

    let (status, _) = send_req_with_auth(
        &app,
        "POST",
        "/api/v1/my-mail/send",
        Some(json!({
            "mailAccountId": mailbox_id,
            "toEmail": "recipient@external.test",
            "subject": "Suspended",
            "textBody": "Should fail"
        })),
        Some(&user1_header),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}
