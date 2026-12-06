use std::path::PathBuf;

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeDir;

pub mod cli;
pub mod controllers;
pub mod middleware;
pub mod registry;
pub mod response;
pub mod result_builder;
pub mod state;

use registry::{EndpointRegistry, RegistryEndpoint};
use state::AppState;

pub fn register_all_endpoints() -> EndpointRegistry {
    controllers::register_all(EndpointRegistry::new())
}

pub fn registered_endpoints() -> Vec<RegistryEndpoint> {
    register_all_endpoints().into_parts().1
}

pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let (api_router, _endpoints) = register_all_endpoints().into_parts();
    let api_router = api_router.layer(axum::middleware::from_fn_with_state(
        state.clone(),
        middleware::endpoint_guard_middleware,
    ));

    let mut router = api_router
        .route("/robots.txt", get(serve_robots_txt))
        .route("/sitemap.xml", get(serve_sitemap_xml));

    if let Some(dist_dir) = resolve_frontend_dist_dir() {
        let spa_fallback = get(serve_ssr_index_html).with_state(state.clone());
        let static_files = ServeDir::new(dist_dir)
            .append_index_html_on_directories(false)
            .fallback(spa_fallback);
        router = router.fallback_service(static_files);
    }

    router
        .layer(axum::extract::DefaultBodyLimit::max(70 * 1024 * 1024))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::host_enforcement_middleware,
        ))
        .layer(cors)
        .with_state(state)
}

async fn load_seo_metadata(state: &AppState) -> Option<smtpilot_application::SeoMetadata> {
    let panel_domain = state.managed_domains.get_panel_domain().await.ok().flatten();
    state.settings.get_seo_metadata(panel_domain).await.ok()
}

async fn serve_robots_txt(State(state): State<AppState>) -> Response {
    let seo = load_seo_metadata(&state).await;
    let base_url = seo
        .as_ref()
        .and_then(|s| s.canonical_url.clone().or_else(|| {
            s.panel_domain
                .as_ref()
                .map(|d| format!("{}://{}", s.protocol, d))
        }));

    let mut body = String::from("User-agent: *\nAllow: /\nDisallow: /api/\nDisallow: /dashboard\n");
    if let Some(url) = base_url {
        body.push_str(&format!("Sitemap: {}/sitemap.xml\n", url.trim_end_matches('/')));
    }

    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        body,
    )
        .into_response()
}

async fn serve_sitemap_xml(State(state): State<AppState>) -> Response {
    let seo = load_seo_metadata(&state).await;
    let base_url = seo
        .as_ref()
        .and_then(|s| s.canonical_url.clone().or_else(|| {
            s.panel_domain
                .as_ref()
                .map(|d| format!("{}://{}", s.protocol, d))
        }))
        .unwrap_or_else(|| "http://localhost:1234".to_string());
    let base = base_url.trim_end_matches('/');

    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n  \
           <url><loc>{}/</loc></url>\n  \
           <url><loc>{}/login</loc></url>\n\
         </urlset>\n",
        escape_xml(base),
        escape_xml(base)
    );

    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        xml,
    )
        .into_response()
}

async fn serve_ssr_index_html(State(state): State<AppState>) -> Response {
    let Some(dist_dir) = resolve_frontend_dist_dir() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let index_path = dist_dir.join("index.html");
    let Ok(raw_html) = tokio::fs::read_to_string(&index_path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let seo = load_seo_metadata(&state).await;
    let html = match seo {
        Some(meta) => inject_seo_tags(&raw_html, &meta),
        None => raw_html,
    };

    Html(html).into_response()
}

fn inject_seo_tags(raw_html: &str, seo: &smtpilot_application::SeoMetadata) -> String {
    let title = escape_html(&seo.meta_title);
    let desc = escape_html(&seo.meta_description);
    let keywords = escape_html(&seo.meta_keywords);
    let robots = escape_html(&seo.robots);

    let mut head_tags = format!(
        "\n    <meta name=\"description\" content=\"{desc}\" />\n    \
         <meta name=\"keywords\" content=\"{keywords}\" />\n    \
         <meta name=\"robots\" content=\"{robots}\" />\n    \
         <meta property=\"og:type\" content=\"website\" />\n    \
         <meta property=\"og:title\" content=\"{title}\" />\n    \
         <meta property=\"og:description\" content=\"{desc}\" />"
    );

    if let Some(ref og_image) = seo.og_image {
        head_tags.push_str(&format!(
            "\n    <meta property=\"og:image\" content=\"{}\" />",
            escape_html(og_image)
        ));
    }
    if let Some(ref canonical) = seo.canonical_url {
        head_tags.push_str(&format!(
            "\n    <link rel=\"canonical\" href=\"{}\" />",
            escape_html(canonical)
        ));
    }

    let with_title = if let (Some(start), Some(end)) =
        (raw_html.find("<title>"), raw_html.find("</title>"))
    {
        if start < end {
            format!(
                "{}<title>{}</title>{}",
                &raw_html[..start],
                title,
                &raw_html[end + "</title>".len()..]
            )
        } else {
            raw_html.to_string()
        }
    } else {
        raw_html.to_string()
    };

    if let Some(idx) = with_title.find("</head>") {
        format!(
            "{}{}\n  {}",
            &with_title[..idx],
            head_tags,
            &with_title[idx..]
        )
    } else {
        with_title
    }
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn escape_xml(s: &str) -> String {
    escape_html(s).replace('\'', "&apos;")
}

fn resolve_frontend_dist_dir() -> Option<PathBuf> {
    if let Ok(env_path) = std::env::var("FRONTEND_DIST_DIR") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.join("index.html").exists() {
                return Some(p);
            }
        }
    }

    for candidate in ["frontend/dist", "../frontend/dist", "../../frontend/dist"] {
        let p = PathBuf::from(candidate);
        if p.join("index.html").exists() {
            return Some(p);
        }
    }

    None
}
