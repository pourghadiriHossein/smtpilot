use axum::body::Body;
use axum::extract::State;
use axum::http::{header, Method, Request};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use regex::Regex;

use smtpilot_domain::AppError;

use crate::response::HttpError;
use crate::state::AppState;

pub async fn host_enforcement_middleware(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Response {
    if req.uri().path() == "/api/v1/health"
        || req.uri().path() == "/api/v1/server/status"
        || req.uri().path().starts_with("/api/v1/media/")
    {
        return next.run(req).await;
    }

    let host_header = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok());

    if let Err(err) = state.managed_domains.check_host_allowed(host_header).await {
        return HttpError(err).into_response();
    }

    next.run(req).await
}

pub async fn endpoint_guard_middleware(
    State(state): State<AppState>,
    mut req: Request<Body>,
    next: Next,
) -> Response {
    if req.method() == Method::OPTIONS {
        return next.run(req).await;
    }

    let method = req.method().as_str().to_lowercase();
    let trimmed_path = req.uri().path().trim_start_matches('/').to_string();

    if !trimmed_path.starts_with("api/") {
        return next.run(req).await;
    }

    let endpoints = match state.endpoint_registry.list_endpoints_with_permissions().await {
        Ok(list) => list,
        Err(err) => return HttpError(err).into_response(),
    };

    let matched = endpoints.into_iter().find(|item| {
        if item.endpoint.method != method {
            return false;
        }
        match Regex::new(&item.endpoint.path) {
            Ok(re) => re.is_match(&trimmed_path),
            Err(_) => false,
        }
    });

    let Some(matched) = matched else {
        return HttpError(AppError::NotFound("Endpoint".to_string())).into_response();
    };

    if matched.endpoint.need_authentication {
        let auth_header = req
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok());

        let subject = match state.authenticator.authenticate(auth_header).await {
            Ok(s) => s,
            Err(err) => return HttpError(err).into_response(),
        };

        if matched.endpoint.need_authorization {
            if let Err(err) = state
                .authorizer
                .authorize(&subject, &matched.permissions)
                .await
            {
                return HttpError(err).into_response();
            }
        }

        req.extensions_mut().insert(subject);
    }

    next.run(req).await
}
