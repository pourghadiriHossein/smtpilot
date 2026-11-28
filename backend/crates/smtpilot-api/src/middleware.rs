use axum::body::Body;
use axum::extract::State;
use axum::http::{header, Method, Request};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use regex::Regex;

use smtpilot_domain::AppError;

use crate::response::HttpError;
use crate::state::AppState;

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
