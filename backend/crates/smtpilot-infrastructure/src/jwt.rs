use std::sync::Arc;

use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use smtpilot_domain::{
    AppError, AuthenticatedSubject, TokenAuthenticator, TokenService, UserRepository, UserStatus,
};

#[derive(Debug, Serialize, Deserialize)]
struct JwtHeader {
    alg: String,
    typ: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct JwtClaims {
    sub: String,
    iat: i64,
    exp: i64,
}

pub struct Hs256TokenService {
    secret: Vec<u8>,
    ttl_secs: i64,
}

impl Hs256TokenService {
    pub fn new(secret: impl Into<Vec<u8>>, ttl_secs: i64) -> Self {
        Self {
            secret: secret.into(),
            ttl_secs: ttl_secs.max(60),
        }
    }

    pub fn from_env() -> Self {
        let secret = std::env::var("JWT_SECRET")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "smtpilot-dev-jwt-secret-change-me".to_string());

        let ttl_secs = std::env::var("JWT_TTL_SECS")
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(86_400 * 7);

        Self::new(secret.into_bytes(), ttl_secs)
    }

    fn hmac_sha256(&self, data: &[u8]) -> [u8; 32] {
        const BLOCK_SIZE: usize = 64;
        let mut key_block = [0u8; BLOCK_SIZE];
        if self.secret.len() > BLOCK_SIZE {
            let hashed = Sha256::digest(&self.secret);
            key_block[..32].copy_from_slice(&hashed);
        } else {
            key_block[..self.secret.len()].copy_from_slice(&self.secret);
        }

        let mut o_key_pad = [0x5cu8; BLOCK_SIZE];
        let mut i_key_pad = [0x36u8; BLOCK_SIZE];
        for i in 0..BLOCK_SIZE {
            o_key_pad[i] ^= key_block[i];
            i_key_pad[i] ^= key_block[i];
        }

        let mut inner = Sha256::new();
        inner.update(i_key_pad);
        inner.update(data);
        let inner_hash = inner.finalize();

        let mut outer = Sha256::new();
        outer.update(o_key_pad);
        outer.update(inner_hash);
        let result = outer.finalize();

        let mut out = [0u8; 32];
        out.copy_from_slice(&result);
        out
    }

    fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let mut diff = 0u8;
        for (x, y) in a.iter().zip(b.iter()) {
            diff |= x ^ y;
        }
        diff == 0
    }
}

impl TokenService for Hs256TokenService {
    fn issue_token(&self, user_id: Uuid) -> Result<String, AppError> {
        let now = Utc::now().timestamp();
        let header = JwtHeader {
            alg: "HS256".to_string(),
            typ: "JWT".to_string(),
        };
        let claims = JwtClaims {
            sub: user_id.to_string(),
            iat: now,
            exp: now + self.ttl_secs,
        };

        let header_json = serde_json::to_vec(&header)
            .map_err(|e| AppError::Internal(format!("Failed to serialize JWT header: {}", e)))?;
        let claims_json = serde_json::to_vec(&claims)
            .map_err(|e| AppError::Internal(format!("Failed to serialize JWT claims: {}", e)))?;

        let signing_input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header_json),
            URL_SAFE_NO_PAD.encode(claims_json)
        );
        let sig = self.hmac_sha256(signing_input.as_bytes());
        Ok(format!("{}.{}", signing_input, URL_SAFE_NO_PAD.encode(sig)))
    }

    fn verify_token(&self, token: &str) -> Result<Uuid, AppError> {
        let parts: Vec<&str> = token.split('.').collect();
        if parts.len() != 3 {
            return Err(AppError::Unauthorized("Invalid token format.".to_string()));
        }

        let signing_input = format!("{}.{}", parts[0], parts[1]);
        let expected_sig = self.hmac_sha256(signing_input.as_bytes());
        let provided_sig = URL_SAFE_NO_PAD
            .decode(parts[2])
            .map_err(|_| AppError::Unauthorized("Invalid token signature.".to_string()))?;

        if !Self::constant_time_eq(&expected_sig, &provided_sig) {
            return Err(AppError::Unauthorized("Invalid token signature.".to_string()));
        }

        let claims_bytes = URL_SAFE_NO_PAD
            .decode(parts[1])
            .map_err(|_| AppError::Unauthorized("Invalid token payload.".to_string()))?;
        let claims: JwtClaims = serde_json::from_slice(&claims_bytes)
            .map_err(|_| AppError::Unauthorized("Invalid token claims.".to_string()))?;

        let now = Utc::now().timestamp();
        if claims.exp < now {
            return Err(AppError::Unauthorized("Token has expired.".to_string()));
        }

        Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::Unauthorized("Invalid token subject.".to_string()))
    }
}

pub struct JwtTokenAuthenticator {
    token_service: Arc<dyn TokenService>,
    users: Arc<dyn UserRepository>,
}

impl JwtTokenAuthenticator {
    pub fn new(token_service: Arc<dyn TokenService>, users: Arc<dyn UserRepository>) -> Self {
        Self {
            token_service,
            users,
        }
    }
}

#[async_trait]
impl TokenAuthenticator for JwtTokenAuthenticator {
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

        let user_id = self.token_service.verify_token(raw)?;
        let user = self
            .users
            .find_active_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::Unauthorized("User account not found.".to_string()))?;

        if user.status != UserStatus::Active {
            return Err(AppError::Unauthorized(
                "User account is inactive.".to_string(),
            ));
        }

        let (_roles, permissions) = self.users.get_user_roles_and_permissions(user.id).await?;
        Ok(AuthenticatedSubject {
            subject_id: user.id.to_string(),
            permissions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_and_verifies_hs256_token() {
        let svc = Hs256TokenService::new(b"test-secret-key".to_vec(), 3600);
        let uid = Uuid::new_v4();
        let token = svc.issue_token(uid).expect("token");
        let parsed = svc.verify_token(&token).expect("verify");
        assert_eq!(parsed, uid);
    }

    #[test]
    fn rejects_tampered_token() {
        let svc = Hs256TokenService::new(b"test-secret-key".to_vec(), 3600);
        let uid = Uuid::new_v4();
        let token = svc.issue_token(uid).expect("token");
        let mut parts: Vec<String> = token.split('.').map(str::to_string).collect();
        parts[1] = URL_SAFE_NO_PAD.encode(b"{\"sub\":\"00000000-0000-0000-0000-000000000000\",\"iat\":1,\"exp\":9999999999}");
        let tampered = parts.join(".");
        assert!(svc.verify_token(&tampered).is_err());
    }

    #[test]
    fn rejects_expired_token() {
        let svc = Hs256TokenService {
            secret: b"test-secret-key".to_vec(),
            ttl_secs: -10,
        };
        let uid = Uuid::new_v4();
        let token = svc.issue_token(uid).expect("token");
        assert!(svc.verify_token(&token).is_err());
    }
}
