use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use smtpilot_domain::{
    AppError, ObjectStorage, ObjectUploadInput, S3ConnectionTestInput, SettingRepository,
    UploadedObject,
};

#[derive(Debug, Clone)]
pub struct S3Config {
    pub enabled: bool,
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
    pub public_base_url: Option<String>,
    pub force_path_style: bool,
}

impl S3Config {
    pub fn is_valid(&self) -> bool {
        self.enabled
            && !self.endpoint.trim().is_empty()
            && !self.bucket.trim().is_empty()
            && !self.access_key.trim().is_empty()
            && !self.secret_key.trim().is_empty()
    }
}

pub struct S3ObjectStorage {
    settings: Arc<dyn SettingRepository>,
    client: reqwest::Client,
}

impl S3ObjectStorage {
    pub fn new(settings: Arc<dyn SettingRepository>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { settings, client }
    }

    async fn read_setting_or_env(&self, key: &str, env_key: &str) -> Option<String> {
        if let Ok(Some(setting)) = self.settings.find_active_by_key(key).await {
            if let Some(val) = setting.value {
                let trimmed = val.trim().to_string();
                if !trimmed.is_empty() {
                    return Some(trimmed);
                }
            }
        }
        std::env::var(env_key)
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    }

    async fn load_config(&self) -> S3Config {
        let enabled = self
            .read_setting_or_env("mail.s3_enabled", "S3_ENABLED")
            .await
            .is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1");
        let endpoint = self
            .read_setting_or_env("mail.s3_endpoint", "S3_ENDPOINT")
            .await
            .unwrap_or_default();
        let region = self
            .read_setting_or_env("mail.s3_region", "S3_REGION")
            .await
            .unwrap_or_else(|| "us-east-1".to_string());
        let bucket = self
            .read_setting_or_env("mail.s3_bucket", "S3_BUCKET")
            .await
            .unwrap_or_default();
        let access_key = self
            .read_setting_or_env("mail.s3_access_key", "S3_ACCESS_KEY")
            .await
            .unwrap_or_default();
        let secret_key = self
            .read_setting_or_env("mail.s3_secret_key", "S3_SECRET_KEY")
            .await
            .unwrap_or_default();
        let public_base_url = self
            .read_setting_or_env("mail.s3_public_base_url", "S3_PUBLIC_BASE_URL")
            .await;
        let force_path_style = self
            .read_setting_or_env("mail.s3_force_path_style", "S3_FORCE_PATH_STYLE")
            .await
            .map(|v| !(v.eq_ignore_ascii_case("false") || v == "0"))
            .unwrap_or(true);

        S3Config {
            enabled,
            endpoint,
            region,
            bucket,
            access_key,
            secret_key,
            public_base_url,
            force_path_style,
        }
    }
}

#[async_trait]
impl ObjectStorage for S3ObjectStorage {
    async fn is_configured(&self) -> bool {
        self.load_config().await.is_valid()
    }

    async fn upload_object(
        &self,
        input: ObjectUploadInput,
        public_url: bool,
        presign_expires_secs: u64,
    ) -> Result<UploadedObject, AppError> {
        let cfg = self.load_config().await;
        if !cfg.is_valid() {
            return Err(AppError::validation_single(
                "s3",
                "S3 storage is not enabled or configured in Settings -> Mail.",
            ));
        }
        upload_with_config(&self.client, &cfg, input, public_url, presign_expires_secs, Utc::now()).await
    }

    async fn test_s3_connection(&self, input: &S3ConnectionTestInput) -> Result<(), AppError> {
        let cfg = S3Config {
            enabled: true,
            endpoint: input.endpoint.trim().to_string(),
            region: if input.region.trim().is_empty() {
                "us-east-1".to_string()
            } else {
                input.region.trim().to_string()
            },
            bucket: input.bucket.trim().to_string(),
            access_key: input.access_key.trim().to_string(),
            secret_key: input.secret_key.trim().to_string(),
            public_base_url: None,
            force_path_style: input.force_path_style,
        };
        if !cfg.is_valid() {
            return Err(AppError::validation_single(
                "s3",
                "Endpoint, bucket, accessKey, and secretKey are required for S3.",
            ));
        }

        let resp = send_signed_empty_s3_request(&self.client, &cfg, reqwest::Method::HEAD, "")
            .await?;

        if resp.status().is_success() {
            Ok(())
        } else {
            Err(AppError::validation_single(
                "s3",
                format!("S3 bucket check returned HTTP {}.", resp.status()),
            ))
        }
    }

    async fn write_local(&self, key: &str, data: &[u8]) -> Result<(), AppError> {
        let path = resolve_local_media_path(key)?;
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| AppError::Internal(format!("Failed to create media dir: {e}")))?;
        }
        tokio::fs::write(&path, data)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to write local media: {e}")))
    }

    async fn read_local(&self, key: &str) -> Result<Vec<u8>, AppError> {
        let path = resolve_local_media_path(key)?;
        tokio::fs::read(&path)
            .await
            .map_err(|_| AppError::NotFound("Media".to_string()))
    }

    async fn delete_local(&self, key: &str) -> Result<bool, AppError> {
        let path = resolve_local_media_path(key)?;
        let exists = tokio::fs::try_exists(&path)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to inspect local media: {e}")))?;
        if !exists {
            return Ok(false);
        }
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(true),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(err) => Err(AppError::Internal(format!(
                "Failed to remove local media: {err}"
            ))),
        }
    }

    async fn delete_object(&self, key: &str) -> Result<bool, AppError> {
        let cfg = self.load_config().await;
        if !cfg.is_valid() {
            return Ok(false);
        }
        let clean_key = key.trim_start_matches('/');
        if clean_key.is_empty() {
            return Ok(false);
        }
        let head_resp =
            send_signed_empty_s3_request(&self.client, &cfg, reqwest::Method::HEAD, clean_key)
                .await?;
        if head_resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(false);
        }
        if !head_resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "S3 HEAD for '{}' returned HTTP {}.",
                clean_key,
                head_resp.status()
            )));
        }

        let del_resp =
            send_signed_empty_s3_request(&self.client, &cfg, reqwest::Method::DELETE, clean_key)
                .await?;
        if del_resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(false);
        }
        if !del_resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "S3 DELETE for '{}' returned HTTP {}.",
                clean_key,
                del_resp.status()
            )));
        }
        Ok(true)
    }
}

async fn send_signed_empty_s3_request(
    client: &reqwest::Client,
    cfg: &S3Config,
    method: reqwest::Method,
    key: &str,
) -> Result<reqwest::Response, AppError> {
    let (scheme, host, base_path) = parse_endpoint(&cfg.endpoint)?;
    let (url_host, canonical_uri) =
        build_host_and_uri(&host, &base_path, &cfg.bucket, key, cfg.force_path_style);
    let target_url = format!("{scheme}://{url_host}{canonical_uri}");

    let now = Utc::now();
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let payload_hash = sha256_hex(&[]);
    let scope = format!("{date_stamp}/{}/s3/aws4_request", cfg.region);
    let canonical_headers = format!(
        "host:{url_host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
    );
    let signed_headers = "host;x-amz-content-sha256;x-amz-date";
    let method_str = method.as_str();
    let canonical_request = format!(
        "{method_str}\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    );
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let signing_key = derive_signing_key(&cfg.secret_key, &date_stamp, &cfg.region, "s3");
    let signature = hex_encode(&hmac_sha256(&signing_key, string_to_sign.as_bytes()));
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
        cfg.access_key
    );

    client
        .request(method, &target_url)
        .header("Host", &url_host)
        .header("x-amz-content-sha256", &payload_hash)
        .header("x-amz-date", &amz_date)
        .header("Authorization", authorization)
        .send()
        .await
        .map_err(|e| AppError::validation_single("s3", format!("S3 request failed: {e}")))
}

fn resolve_local_media_path(key: &str) -> Result<PathBuf, AppError> {
    let base = std::env::var("MEDIA_LOCAL_DIR").unwrap_or_else(|_| "./storage/media".to_string());
    let clean_key = key.trim_start_matches('/');
    if clean_key.is_empty()
        || clean_key.contains("..")
        || Path::new(clean_key).is_absolute()
    {
        return Err(AppError::validation_single("key", "Invalid media object key."));
    }
    Ok(Path::new(&base).join(clean_key))
}

#[derive(Default)]
pub struct NoopObjectStorage {
    local_files: Mutex<HashMap<String, Vec<u8>>>,
}

#[async_trait]
impl ObjectStorage for NoopObjectStorage {
    async fn is_configured(&self) -> bool {
        false
    }

    async fn upload_object(
        &self,
        _input: ObjectUploadInput,
        _public_url: bool,
        _presign_expires_secs: u64,
    ) -> Result<UploadedObject, AppError> {
        Err(AppError::validation_single(
            "s3",
            "S3 storage is not configured.",
        ))
    }

    async fn test_s3_connection(&self, input: &S3ConnectionTestInput) -> Result<(), AppError> {
        if input.endpoint.trim().starts_with("http") && !input.bucket.trim().is_empty() {
            Ok(())
        } else {
            Err(AppError::validation_single(
                "s3",
                "Invalid S3 test configuration.",
            ))
        }
    }

    async fn write_local(&self, key: &str, data: &[u8]) -> Result<(), AppError> {
        let mut guard = self.local_files.lock().unwrap();
        guard.insert(key.to_string(), data.to_vec());
        Ok(())
    }

    async fn read_local(&self, key: &str) -> Result<Vec<u8>, AppError> {
        let guard = self.local_files.lock().unwrap();
        guard
            .get(key)
            .cloned()
            .ok_or_else(|| AppError::NotFound("Media".to_string()))
    }

    async fn delete_local(&self, key: &str) -> Result<bool, AppError> {
        let mut guard = self.local_files.lock().unwrap();
        Ok(guard.remove(key).is_some())
    }

    async fn delete_object(&self, _key: &str) -> Result<bool, AppError> {
        Ok(false)
    }
}

async fn upload_with_config(
    client: &reqwest::Client,
    cfg: &S3Config,
    input: ObjectUploadInput,
    public_url: bool,
    presign_expires_secs: u64,
    now: DateTime<Utc>,
) -> Result<UploadedObject, AppError> {
    let key = input.key.trim_start_matches('/').to_string();
    let (scheme, host, base_path) = parse_endpoint(&cfg.endpoint)?;
    let (url_host, canonical_uri) = build_host_and_uri(&host, &base_path, &cfg.bucket, &key, cfg.force_path_style);
    let target_url = format!("{scheme}://{url_host}{canonical_uri}");

    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let payload_hash = sha256_hex(&input.data);
    let scope = format!("{date_stamp}/{}/s3/aws4_request", cfg.region);

    let canonical_headers = format!(
        "host:{url_host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
    );
    let signed_headers = "host;x-amz-content-sha256;x-amz-date";
    let canonical_request = format!(
        "PUT\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    );
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let signing_key = derive_signing_key(&cfg.secret_key, &date_stamp, &cfg.region, "s3");
    let signature = hex_encode(&hmac_sha256(&signing_key, string_to_sign.as_bytes()));
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
        cfg.access_key
    );

    let response = client
        .put(&target_url)
        .header("Host", &url_host)
        .header("Content-Type", &input.content_type)
        .header("x-amz-content-sha256", &payload_hash)
        .header("x-amz-date", &amz_date)
        .header("Authorization", authorization)
        .body(input.data)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("S3 upload failed: {e}")))?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "S3 returned HTTP {status}: {body}"
        )));
    }

    let url = if public_url {
        if let Some(ref base) = cfg.public_base_url {
            format!("{}/{}", base.trim_end_matches('/'), key)
        } else {
            target_url
        }
    } else {
        presign_get_url(cfg, &key, presign_expires_secs.max(60), now)?
    };

    Ok(UploadedObject { key, url })
}

pub fn presign_get_url(
    cfg: &S3Config,
    key: &str,
    expires_secs: u64,
    now: DateTime<Utc>,
) -> Result<String, AppError> {
    let key = key.trim_start_matches('/');
    let (scheme, host, base_path) = parse_endpoint(&cfg.endpoint)?;
    let (url_host, canonical_uri) =
        build_host_and_uri(&host, &base_path, &cfg.bucket, key, cfg.force_path_style);

    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let scope = format!("{date_stamp}/{}/s3/aws4_request", cfg.region);
    let credential = format!("{}/{}", cfg.access_key, scope);

    let mut query_params = [
        ("X-Amz-Algorithm", "AWS4-HMAC-SHA256".to_string()),
        ("X-Amz-Credential", url_encode(&credential)),
        ("X-Amz-Date", amz_date.clone()),
        ("X-Amz-Expires", expires_secs.to_string()),
        ("X-Amz-SignedHeaders", "host".to_string()),
    ];
    query_params.sort_by(|a, b| a.0.cmp(b.0));
    let canonical_query: String = query_params
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");

    let canonical_headers = format!("host:{url_host}\n");
    let canonical_request = format!(
        "GET\n{canonical_uri}\n{canonical_query}\n{canonical_headers}\nhost\nUNSIGNED-PAYLOAD"
    );
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let signing_key = derive_signing_key(&cfg.secret_key, &date_stamp, &cfg.region, "s3");
    let signature = hex_encode(&hmac_sha256(&signing_key, string_to_sign.as_bytes()));

    Ok(format!(
        "{scheme}://{url_host}{canonical_uri}?{canonical_query}&X-Amz-Signature={signature}"
    ))
}

fn parse_endpoint(raw: &str) -> Result<(String, String, String), AppError> {
    let trimmed = raw.trim().trim_end_matches('/');
    let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        ("https".to_string(), r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        ("http".to_string(), r)
    } else {
        ("https".to_string(), trimmed)
    };
    let (host, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    if host.trim().is_empty() {
        return Err(AppError::validation_single(
            "s3Endpoint",
            "Invalid S3 endpoint URL.",
        ));
    }
    Ok((scheme, host.to_string(), path.trim_end_matches('/').to_string()))
}

fn build_host_and_uri(
    host: &str,
    base_path: &str,
    bucket: &str,
    key: &str,
    force_path_style: bool,
) -> (String, String) {
    let encoded_key = key
        .split('/')
        .map(url_encode)
        .collect::<Vec<_>>()
        .join("/");
    if force_path_style {
        let prefix = if base_path.is_empty() {
            String::new()
        } else {
            base_path.to_string()
        };
        (host.to_string(), format!("{prefix}/{bucket}/{encoded_key}"))
    } else {
        let prefix = if base_path.is_empty() {
            String::new()
        } else {
            base_path.to_string()
        };
        (format!("{bucket}.{host}"), format!("{prefix}/{encoded_key}"))
    }
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{:02X}", byte)),
        }
    }
    out
}

fn sha256_hex(data: &[u8]) -> String {
    hex_encode(&Sha256::digest(data))
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut key_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(key);
        key_block[..hashed.len()].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let out = outer.finalize();
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&out);
    arr
}

fn derive_signing_key(secret: &str, date_stamp: &str, region: &str, service: &str) -> [u8; 32] {
    let k_date = hmac_sha256(format!("AWS4{secret}").as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, service.as_bytes());
    hmac_sha256(&k_service, b"aws4_request")
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    fn sample_cfg(endpoint: &str) -> S3Config {
        S3Config {
            enabled: true,
            endpoint: endpoint.to_string(),
            region: "us-east-1".to_string(),
            bucket: "smtpilot-files".to_string(),
            access_key: "AKIAIOSFODNN7EXAMPLE".to_string(),
            secret_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".to_string(),
            public_base_url: None,
            force_path_style: true,
        }
    }

    #[test]
    fn s3_presigned_get_url_contains_sigv4_params() {
        let cfg = sample_cfg("https://s3.ir-thr-at1.arvanstorage.ir");
        let now = Utc.with_ymd_and_hms(2026, 12, 5, 12, 0, 0).unwrap();
        let url = presign_get_url(&cfg, "attachments/123/report.pdf", 604800, now).unwrap();
        assert!(url.starts_with(
            "https://s3.ir-thr-at1.arvanstorage.ir/smtpilot-files/attachments/123/report.pdf?"
        ));
        assert!(url.contains("X-Amz-Algorithm=AWS4-HMAC-SHA256"));
        assert!(url.contains("X-Amz-Expires=604800"));
        assert!(url.contains("X-Amz-SignedHeaders=host"));
        assert!(url.contains("X-Amz-Signature="));
    }

    #[tokio::test]
    async fn s3_put_upload_sends_sigv4_headers_and_body() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server_task = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut req = String::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = socket.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                req.push_str(&String::from_utf8_lossy(&buf[..n]));
                if req.contains("\r\n\r\n") && req.contains("<svg/>") {
                    break;
                }
            }
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
            req
        });

        let cfg = sample_cfg(&format!("http://{addr}"));
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .no_proxy()
            .build()
            .unwrap();
        let now = Utc::now();
        let res = upload_with_config(
            &client,
            &cfg,
            ObjectUploadInput {
                key: "bimi/logo.svg".to_string(),
                content_type: "image/svg+xml".to_string(),
                data: b"<svg/>".to_vec(),
            },
            true,
            3600,
            now,
        )
        .await
        .unwrap();

        assert_eq!(res.key, "bimi/logo.svg");
        assert!(res.url.ends_with("/smtpilot-files/bimi/logo.svg"));

        let received = server_task.await.unwrap();
        let lower = received.to_lowercase();
        assert!(lower.starts_with("put /smtpilot-files/bimi/logo.svg"));
        assert!(lower.contains("authorization: aws4-hmac-sha256"));
        assert!(lower.contains("x-amz-date:"));
        assert!(lower.contains("x-amz-content-sha256:"));
        assert!(received.contains("<svg/>"));
    }
}
