use std::collections::HashMap;

use axum::extract::{Extension, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

use smtpilot_application::{
    AdminGiftAssetDto, AllocatePiloToAccountDto, ConvertWalletToPiloDto,
};
use smtpilot_domain::{AppError, AuthenticatedSubject, PlatformService, TrashFilter};

use crate::registry::{EndpointRegistry, PlatformHttpMethod, RegistryEndpoint};
use crate::response::{
    ok_response, paginated_envelope_with_select, ApiSuccess, HttpError, ParsedListQuery,
};
use crate::state::AppState;

fn parse_subject_user_id(subject: &AuthenticatedSubject) -> Result<Uuid, HttpError> {
    Uuid::parse_str(&subject.subject_id)
        .map_err(|_| HttpError(AppError::Unauthorized("Invalid user session.".to_string())))
}

pub async fn get_my_asset_summary(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let summary = state.asset.get_user_summary(user_id).await?;
    Ok(ok_response("Asset summary retrieved.", json!(summary)))
}

pub async fn list_my_wallet_transactions(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let q = ParsedListQuery::from_raw(&raw);
    let items = state
        .asset
        .list_wallet_transactions(Some(user_id), q.trash)
        .await?;
    Ok(paginated_envelope_with_select(
        "walletTransactions",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn list_my_pilo_transactions(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let q = ParsedListQuery::from_raw(&raw);
    let mail_account_id = raw
        .get("mailAccountId")
        .and_then(|s| Uuid::parse_str(s.trim()).ok());
    let items = state
        .asset
        .list_pilo_transactions(Some(user_id), mail_account_id)
        .await?;
    Ok(paginated_envelope_with_select(
        "piloTransactions",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn convert_my_wallet_to_pilo(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<ConvertWalletToPiloDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let summary = state.asset.convert_wallet_to_pilo(user_id, dto).await?;
    Ok(ok_response(
        "Wallet balance converted to central pilo.",
        json!(summary),
    ))
}

pub async fn allocate_my_pilo_to_account(
    State(state): State<AppState>,
    Extension(subject): Extension<AuthenticatedSubject>,
    Json(dto): Json<AllocatePiloToAccountDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let user_id = parse_subject_user_id(&subject)?;
    let balance = state.asset.allocate_pilo_to_account(user_id, dto).await?;
    Ok(ok_response(
        "Pilo allocated to mail account.",
        json!({ "accountPiloBalance": balance }),
    ))
}

pub async fn list_all_wallets_admin(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let wallets = state.asset.list_all_wallets().await?;
    Ok(paginated_envelope_with_select(
        "wallets",
        wallets,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn list_wallet_transactions_admin(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let user_id = raw
        .get("userId")
        .and_then(|s| Uuid::parse_str(s.trim()).ok());
    let items = state
        .asset
        .list_wallet_transactions(user_id, TrashFilter::ActiveOnly)
        .await?;
    Ok(paginated_envelope_with_select(
        "walletTransactions",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn list_pilo_transactions_admin(
    State(state): State<AppState>,
    Query(raw): Query<HashMap<String, String>>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let q = ParsedListQuery::from_raw(&raw);
    let user_id = raw
        .get("userId")
        .and_then(|s| Uuid::parse_str(s.trim()).ok());
    let mail_account_id = raw
        .get("mailAccountId")
        .and_then(|s| Uuid::parse_str(s.trim()).ok());
    let items = state
        .asset
        .list_pilo_transactions(user_id, mail_account_id)
        .await?;
    Ok(paginated_envelope_with_select(
        "piloTransactions",
        items,
        q.page,
        q.per_page,
        q.select.as_deref(),
    ))
}

pub async fn admin_gift_asset(
    State(state): State<AppState>,
    Json(dto): Json<AdminGiftAssetDto>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let res = state.asset.admin_gift(dto).await?;
    Ok(ok_response("Gift credited successfully.", res))
}

pub async fn run_hourly_billing_admin(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiSuccess<Value>>), HttpError> {
    let report = state.storage_billing.run_hourly_billing(Utc::now()).await?;
    Ok(ok_response(
        "Hourly storage billing pass completed.",
        json!({ "report": report }),
    ))
}

pub fn register(registry: EndpointRegistry) -> EndpointRegistry {
    use PlatformHttpMethod::{Get, Post};
    use PlatformService::Asset;

    registry
        .register(
            RegistryEndpoint::new(Get, Asset, "/api/v1/my-asset/summary", &[], true, false),
            get_my_asset_summary,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Asset,
                "/api/v1/my-asset/wallet-transactions",
                &[],
                true,
                false,
            ),
            list_my_wallet_transactions,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Asset,
                "/api/v1/my-asset/pilo-transactions",
                &[],
                true,
                false,
            ),
            list_my_pilo_transactions,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Asset,
                "/api/v1/my-asset/convert-to-pilo",
                &[],
                true,
                false,
            ),
            convert_my_wallet_to_pilo,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Asset,
                "/api/v1/my-asset/allocate-pilo",
                &[],
                true,
                false,
            ),
            allocate_my_pilo_to_account,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Asset,
                "/api/v1/asset/wallets",
                &["asset.wallets.list"],
                true,
                true,
            ),
            list_all_wallets_admin,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Asset,
                "/api/v1/asset/wallet-transactions",
                &["asset.transactions.list"],
                true,
                true,
            ),
            list_wallet_transactions_admin,
        )
        .register(
            RegistryEndpoint::new(
                Get,
                Asset,
                "/api/v1/asset/pilo-transactions",
                &["asset.transactions.list"],
                true,
                true,
            ),
            list_pilo_transactions_admin,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Asset,
                "/api/v1/asset/gift",
                &["asset.gift"],
                true,
                true,
            ),
            admin_gift_asset,
        )
        .register(
            RegistryEndpoint::new(
                Post,
                Asset,
                "/api/v1/asset/billing/run-hourly",
                &["asset.billing.run"],
                true,
                true,
            ),
            run_hourly_billing_admin,
        )
}
