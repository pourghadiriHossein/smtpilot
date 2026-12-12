use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use axum::handler::Handler;
use axum::routing::{delete, get, patch, post, put, MethodRouter};
use axum::Router;
use serde::{Deserialize, Serialize};

use smtpilot_domain::{
    EndpointSyncItem, PermissionSyncItem, PlatformService, RoleSyncItem, SettingSeedItem,
};

use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlatformHttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl PlatformHttpMethod {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Get => "get",
            Self::Post => "post",
            Self::Put => "put",
            Self::Patch => "patch",
            Self::Delete => "delete",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RegistryEndpoint {
    pub method: PlatformHttpMethod,
    pub service: PlatformService,
    pub path: &'static str,
    pub permissions: &'static [&'static str],
    pub need_authentication: bool,
    pub need_authorization: bool,
}

impl RegistryEndpoint {
    pub const fn new(
        method: PlatformHttpMethod,
        service: PlatformService,
        path: &'static str,
        permissions: &'static [&'static str],
        need_authentication: bool,
        need_authorization: bool,
    ) -> Self {
        Self {
            method,
            service,
            path,
            permissions,
            need_authentication,
            need_authorization,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestEndpoint {
    pub method: PlatformHttpMethod,
    pub service: PlatformService,
    pub path: String,
    #[serde(rename = "permission")]
    pub permissions: Vec<String>,
    pub need_authentication: bool,
    pub need_authorization: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointsManifest {
    pub endpoints: Vec<ManifestEndpoint>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionsManifest {
    pub permissions: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleManifestItem {
    pub key: String,
    pub title: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleManifest {
    pub roles: Vec<RoleManifestItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsManifest {
    pub settings: Vec<SettingSeedItem>,
}

pub fn default_registries_dir() -> PathBuf {
    if Path::new("backend/Cargo.toml").exists() {
        PathBuf::from("backend/registries")
    } else if Path::new("../../registries/role.json").exists() {
        PathBuf::from("../../registries")
    } else {
        PathBuf::from("registries")
    }
}

pub fn load_roles_manifest(dir: &Path) -> Result<Vec<RoleSyncItem>, String> {
    let path = dir.join("role.json");
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read '{}': {}", path.display(), e))?;
    let manifest: RoleManifest = serde_json::from_str(&raw)
        .map_err(|e| format!("Failed to parse '{}': {}", path.display(), e))?;
    Ok(manifest
        .roles
        .into_iter()
        .map(|r| RoleSyncItem {
            key: r.key,
            title: r.title,
        })
        .collect())
}

pub fn load_settings_manifest(dir: &Path) -> Result<Vec<SettingSeedItem>, String> {
    let path = dir.join("settings.json");
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read '{}': {}", path.display(), e))?;
    let manifest: SettingsManifest = serde_json::from_str(&raw)
        .map_err(|e| format!("Failed to parse '{}': {}", path.display(), e))?;
    Ok(manifest.settings)
}

pub struct EndpointRegistry {
    routes: BTreeMap<String, MethodRouter<AppState>>,
    seen: HashSet<(PlatformHttpMethod, &'static str)>,
    endpoints: Vec<RegistryEndpoint>,
}

impl Default for EndpointRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl EndpointRegistry {
    pub fn new() -> Self {
        Self {
            routes: BTreeMap::new(),
            seen: HashSet::new(),
            endpoints: Vec::new(),
        }
    }

    pub fn register<H, T>(mut self, meta: RegistryEndpoint, handler: H) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        assert!(
            meta.path.starts_with("/api/v1/"),
            "RegistryEndpoint path '{}' must start with '/api/v1/'",
            meta.path
        );
        assert!(
            self.seen.insert((meta.method, meta.path)),
            "Duplicate RegistryEndpoint for {:?} '{}'",
            meta.method,
            meta.path
        );
        if meta.need_authorization {
            assert!(
                meta.need_authentication,
                "Endpoint {:?} '{}' has need_authorization=true without need_authentication=true",
                meta.method,
                meta.path
            );
            assert!(
                !meta.permissions.is_empty(),
                "Endpoint {:?} '{}' has need_authorization=true with empty permissions",
                meta.method,
                meta.path
            );
        }

        let axum_path = to_axum_path(meta.path);
        let updated_router = match self.routes.remove(&axum_path) {
            Some(existing) => match meta.method {
                PlatformHttpMethod::Get => existing.get(handler),
                PlatformHttpMethod::Post => existing.post(handler),
                PlatformHttpMethod::Put => existing.put(handler),
                PlatformHttpMethod::Patch => existing.patch(handler),
                PlatformHttpMethod::Delete => existing.delete(handler),
            },
            None => match meta.method {
                PlatformHttpMethod::Get => get(handler),
                PlatformHttpMethod::Post => post(handler),
                PlatformHttpMethod::Put => put(handler),
                PlatformHttpMethod::Patch => patch(handler),
                PlatformHttpMethod::Delete => delete(handler),
            },
        };
        self.routes.insert(axum_path, updated_router);
        self.endpoints.push(meta);
        self
    }

    pub fn into_parts(self) -> (Router<AppState>, Vec<RegistryEndpoint>) {
        let mut router = Router::new();
        for (path, method_router) in self.routes {
            router = router.route(&path, method_router);
        }
        (router, self.endpoints)
    }
}

pub fn to_axum_path(path: &str) -> String {
    path.split('/')
        .map(|seg| {
            if seg.starts_with('{') && seg.ends_with('}') && seg.len() > 2 {
                format!(":{}", &seg[1..seg.len() - 1])
            } else {
                seg.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn path_to_regex_pattern(path: &str) -> String {
    let trimmed = path.trim_start_matches('/');
    let segments: Vec<String> = trimmed
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|seg| {
            if seg.starts_with('{') && seg.ends_with('}') && seg.len() > 2 {
                "[^/]+".to_string()
            } else {
                regex::escape(seg)
            }
        })
        .collect();
    format!("^{}$", segments.join("/"))
}

pub fn permission_key_to_title(key: &str) -> String {
    key.split('.')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn build_manifests(endpoints: &[RegistryEndpoint]) -> (EndpointsManifest, PermissionsManifest) {
    let mut perms = BTreeSet::new();
    let manifest_endpoints = endpoints
        .iter()
        .map(|ep| {
            for p in ep.permissions {
                perms.insert((*p).to_string());
            }
            ManifestEndpoint {
                method: ep.method,
                service: ep.service,
                path: path_to_regex_pattern(ep.path),
                permissions: ep.permissions.iter().map(|p| (*p).to_string()).collect(),
                need_authentication: ep.need_authentication,
                need_authorization: ep.need_authorization,
            }
        })
        .collect();

    (
        EndpointsManifest {
            endpoints: manifest_endpoints,
        },
        PermissionsManifest {
            permissions: perms.into_iter().collect(),
        },
    )
}

pub fn build_sync_payload(
    endpoints: &[RegistryEndpoint],
) -> (Vec<EndpointSyncItem>, Vec<PermissionSyncItem>) {
    let (ep_manifest, perm_manifest) = build_manifests(endpoints);

    let endpoint_items = ep_manifest
        .endpoints
        .into_iter()
        .map(|ep| EndpointSyncItem {
            method: ep.method.as_str().to_string(),
            service: ep.service,
            path: ep.path,
            need_authentication: ep.need_authentication,
            need_authorization: ep.need_authorization,
            permission_keys: ep.permissions,
        })
        .collect();

    let permission_items = perm_manifest
        .permissions
        .into_iter()
        .map(|key| {
            let title = permission_key_to_title(&key);
            PermissionSyncItem { key, title }
        })
        .collect();

    (endpoint_items, permission_items)
}

pub fn write_registries(endpoints: &[RegistryEndpoint], dir: &Path) -> Result<(usize, usize), String> {
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create registry directory '{}': {}", dir.display(), e))?;

    let (endpoints_manifest, permissions_manifest) = build_manifests(endpoints);

    let endpoints_json = serde_json::to_string_pretty(&endpoints_manifest)
        .map_err(|e| format!("Failed to serialize endpoints.json: {}", e))?;
    let permissions_json = serde_json::to_string_pretty(&permissions_manifest)
        .map_err(|e| format!("Failed to serialize permissions.json: {}", e))?;

    std::fs::write(dir.join("endpoints.json"), format!("{}\n", endpoints_json))
        .map_err(|e| format!("Failed to write endpoints.json: {}", e))?;
    std::fs::write(
        dir.join("permissions.json"),
        format!("{}\n", permissions_json),
    )
    .map_err(|e| format!("Failed to write permissions.json: {}", e))?;

    Ok((
        endpoints_manifest.endpoints.len(),
        permissions_manifest.permissions.len(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registered_endpoints;

    #[test]
    fn converts_braced_params_to_axum_params() {
        assert_eq!(
            to_axum_path("/api/v1/tenants/{id}"),
            "/api/v1/tenants/:id"
        );
        assert_eq!(
            to_axum_path("/api/v1/sending-ips/{id}/check-reputation"),
            "/api/v1/sending-ips/:id/check-reputation"
        );
    }

    #[test]
    fn converts_paths_to_regex_and_permissions_to_title() {
        assert_eq!(
            path_to_regex_pattern("/api/v1/health"),
            "^api/v1/health$"
        );
        assert_eq!(
            path_to_regex_pattern("/api/v1/tenants/{id}"),
            "^api/v1/tenants/[^/]+$"
        );
        assert_eq!(
            path_to_regex_pattern("/api/v1/addresses/admin/{id}/change-status"),
            r"^api/v1/addresses/admin/[^/]+/change\-status$"
        );
        assert_eq!(permission_key_to_title("apiKeys.create"), "ApiKeys Create");
        assert_eq!(
            permission_key_to_title("sendingIps.checkReputation"),
            "SendingIps CheckReputation"
        );
    }

    #[test]
    fn registered_endpoints_and_manifests_match_contract() {
        let endpoints = registered_endpoints();
        assert_eq!(endpoints.len(), 121);

        let (ep_manifest, perm_manifest) = build_manifests(&endpoints);
        let ep_val = serde_json::to_value(&ep_manifest).unwrap();
        let first = &ep_val["endpoints"][0];
        assert_eq!(first["method"], "get");
        assert_eq!(first["service"], "ags");
        assert_eq!(first["path"], "^api/v1/health$");
        assert_eq!(first["permission"], serde_json::json!([]));
        assert_eq!(first["needAuthentication"], false);
        assert_eq!(first["needAuthorization"], false);

        let perm_val = serde_json::to_value(&perm_manifest).unwrap();
        assert!(perm_val["permissions"].is_array());
        assert_eq!(perm_manifest.permissions.len(), 75);
    }

    #[test]
    fn loads_role_json_with_super_admin() {
        let dir = default_registries_dir();
        let roles = load_roles_manifest(&dir).expect("role.json should load");
        assert!(roles.iter().any(|r| r.key == "superAdmin"));
    }
}
