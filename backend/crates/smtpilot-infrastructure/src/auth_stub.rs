use async_trait::async_trait;

use smtpilot_domain::{AppError, AuthenticatedSubject, PermissionAuthorizer, TokenAuthenticator};

pub struct BearerStubAuthenticator;

#[async_trait]
impl TokenAuthenticator for BearerStubAuthenticator {
    async fn authenticate(
        &self,
        authorization_header: Option<&str>,
    ) -> Result<AuthenticatedSubject, AppError> {
        let raw = authorization_header
            .and_then(|v| v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer ")))
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| {
                AppError::Unauthorized("Missing or invalid bearer token.".to_string())
            })?;

        Ok(AuthenticatedSubject {
            subject_id: raw.to_string(),
            permissions: vec!["*".to_string()],
        })
    }
}

pub struct SubjectPermissionAuthorizer;

#[async_trait]
impl PermissionAuthorizer for SubjectPermissionAuthorizer {
    async fn authorize(
        &self,
        subject: &AuthenticatedSubject,
        required_permissions: &[String],
    ) -> Result<(), AppError> {
        if required_permissions.is_empty() || subject.permissions.iter().any(|p| p == "*") {
            return Ok(());
        }

        let has_all = required_permissions
            .iter()
            .all(|req| subject.permissions.iter().any(|held| held == req));
        if has_all {
            Ok(())
        } else {
            Err(AppError::Forbidden("Insufficient permissions.".to_string()))
        }
    }
}
