use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, EndpointRecord, EndpointRegistryRepository, EndpointSyncItem,
    EndpointWithPermissions, PermissionSyncItem, PlatformService,
};

use super::error::map_db_error;
use super::PgStore;

#[derive(FromRow)]
struct EndpointRow {
    id: Uuid,
    method: String,
    service: String,
    path: String,
    need_authentication: bool,
    need_authorization: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

impl TryFrom<EndpointRow> for EndpointRecord {
    type Error = AppError;

    fn try_from(r: EndpointRow) -> Result<Self, Self::Error> {
        let service = PlatformService::parse(&r.service)
            .ok_or_else(|| AppError::Internal(format!("Unknown endpoint service '{}'.", r.service)))?;
        Ok(Self {
            id: r.id,
            method: r.method,
            service,
            path: r.path,
            need_authentication: r.need_authentication,
            need_authorization: r.need_authorization,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        })
    }
}

#[derive(FromRow)]
struct EndpointPermissionRow {
    endpoint_id: Uuid,
    key: String,
}

#[async_trait]
impl EndpointRegistryRepository for PgStore {
    async fn sync_registries(
        &self,
        endpoints: &[EndpointSyncItem],
        permissions: &[PermissionSyncItem],
    ) -> Result<(), AppError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        let mut endpoint_ids: HashMap<(String, String), Uuid> = HashMap::new();
        for ep in endpoints {
            let id: Uuid = sqlx::query_scalar(
                "INSERT INTO endpoints (method, service, path, need_authentication, need_authorization) \
                 VALUES ($1, $2, $3, $4, $5) \
                 ON CONFLICT (method, path) WHERE deleted_at IS NULL DO UPDATE SET \
                    service = EXCLUDED.service, \
                    need_authentication = EXCLUDED.need_authentication, \
                    need_authorization = EXCLUDED.need_authorization, \
                    updated_at = NOW() \
                 RETURNING id",
            )
            .bind(&ep.method)
            .bind(ep.service.as_str())
            .bind(&ep.path)
            .bind(ep.need_authentication)
            .bind(ep.need_authorization)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_error)?;

            endpoint_ids.insert((ep.method.clone(), ep.path.clone()), id);
        }

        let mut permission_ids: HashMap<String, Uuid> = HashMap::new();
        for perm in permissions {
            let id: Uuid = sqlx::query_scalar(
                "INSERT INTO permissions (key, title) \
                 VALUES ($1, $2) \
                 ON CONFLICT (key) WHERE deleted_at IS NULL DO UPDATE SET \
                    title = EXCLUDED.title, \
                    updated_at = NOW() \
                 RETURNING id",
            )
            .bind(&perm.key)
            .bind(&perm.title)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_error)?;

            permission_ids.insert(perm.key.clone(), id);
        }

        sqlx::query("DELETE FROM endpoint_permission")
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        for ep in endpoints {
            let Some(&endpoint_id) = endpoint_ids.get(&(ep.method.clone(), ep.path.clone())) else {
                continue;
            };
            for perm_key in &ep.permission_keys {
                let Some(&permission_id) = permission_ids.get(perm_key) else {
                    return Err(AppError::Internal(format!(
                        "Permission '{}' missing during endpoint_permission sync.",
                        perm_key
                    )));
                };
                sqlx::query(
                    "INSERT INTO endpoint_permission (endpoint_id, permission_id) \
                     VALUES ($1, $2) ON CONFLICT DO NOTHING",
                )
                .bind(endpoint_id)
                .bind(permission_id)
                .execute(&mut *tx)
                .await
                .map_err(map_db_error)?;
            }
        }

        tx.commit().await.map_err(map_db_error)?;
        Ok(())
    }

    async fn list_endpoints_with_permissions(
        &self,
    ) -> Result<Vec<EndpointWithPermissions>, AppError> {
        let ep_rows = sqlx::query_as::<_, EndpointRow>(
            "SELECT id, method, service, path, need_authentication, need_authorization, \
             created_at, updated_at, deleted_at \
             FROM endpoints WHERE deleted_at IS NULL ORDER BY created_at ASC, id ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        let pivot_rows = sqlx::query_as::<_, EndpointPermissionRow>(
            "SELECT ep.endpoint_id, p.key \
             FROM endpoint_permission ep \
             JOIN permissions p ON p.id = ep.permission_id \
             WHERE p.deleted_at IS NULL \
             ORDER BY p.key ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        let mut perm_map: HashMap<Uuid, Vec<String>> = HashMap::new();
        for row in pivot_rows {
            perm_map.entry(row.endpoint_id).or_default().push(row.key);
        }

        ep_rows
            .into_iter()
            .map(|r| {
                let endpoint = EndpointRecord::try_from(r)?;
                let permissions = perm_map.remove(&endpoint.id).unwrap_or_default();
                Ok(EndpointWithPermissions {
                    endpoint,
                    permissions,
                })
            })
            .collect()
    }
}
