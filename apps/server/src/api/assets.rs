use std::sync::Arc;

use crate::{error::ApiResult, main_lib::AppState};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{delete, get, put},
    Json, Router,
};
use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use wealthfolio_core::assets::{
    Asset as CoreAsset, AssetCorrectionState, AssetKind, AssetProfile, CorrectOptionAssetRequest,
    CorrectOptionAssetResponse, InstrumentType, NewAsset, OptionCorrectionTarget, OptionSpec,
    QuoteMode, UpdateAssetProfile,
};

#[derive(serde::Deserialize)]
struct AssetQuery {
    #[serde(rename = "assetId")]
    asset_id: String,
}

async fn get_asset_profile(
    State(state): State<Arc<AppState>>,
    Query(q): Query<AssetQuery>,
) -> ApiResult<Json<AssetProfile>> {
    Ok(Json(state.asset_service.get_asset_profile(&q.asset_id)?))
}

async fn list_assets(State(state): State<Arc<AppState>>) -> ApiResult<Json<Vec<CoreAsset>>> {
    let assets = state.asset_service.get_assets()?;
    Ok(Json(assets))
}

async fn update_asset_profile(
    Path(id): Path<String>,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<UpdateAssetProfile>,
) -> ApiResult<Json<CoreAsset>> {
    let asset = state
        .asset_service
        .update_asset_profile(&id, payload)
        .await?;

    Ok(Json(asset))
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct OptionSpecApi {
    underlying_asset_id: String,
    expiration: NaiveDate,
    right: String,
    #[schema(value_type = String, example = "45.125")]
    strike: Decimal,
    #[schema(value_type = String, example = "100")]
    multiplier: Decimal,
    occ_symbol: String,
}

impl From<OptionSpecApi> for OptionSpec {
    fn from(value: OptionSpecApi) -> Self {
        Self {
            underlying_asset_id: value.underlying_asset_id,
            expiration: value.expiration,
            right: value.right,
            strike: value.strike,
            multiplier: value.multiplier,
            occ_symbol: Some(value.occ_symbol),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum AssetKindApi {
    Investment,
    Property,
    Vehicle,
    Collectible,
    PreciousMetal,
    PrivateEquity,
    Liability,
    Other,
    Fx,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum QuoteModeApi {
    Market,
    Manual,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum InstrumentTypeApi {
    Equity,
    Crypto,
    Fx,
    Option,
    Metal,
    Bond,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct AssetCorrectionStateApi {
    id: String,
    kind: AssetKindApi,
    name: Option<String>,
    display_code: Option<String>,
    notes: Option<String>,
    metadata: Option<Value>,
    is_active: bool,
    quote_mode: QuoteModeApi,
    quote_ccy: String,
    instrument_type: Option<InstrumentTypeApi>,
    instrument_symbol: Option<String>,
    instrument_exchange_mic: Option<String>,
    provider_config: Option<Value>,
    created_at: NaiveDateTime,
    updated_at: NaiveDateTime,
}

macro_rules! enum_api_conversions {
    ($api:ty, $core:ty, {$($variant:ident),+ $(,)?}) => {
        impl From<$api> for $core {
            fn from(value: $api) -> Self {
                match value { $(<$api>::$variant => <$core>::$variant),+ }
            }
        }
        impl From<$core> for $api {
            fn from(value: $core) -> Self {
                match value { $(<$core>::$variant => <$api>::$variant),+ }
            }
        }
    };
}

enum_api_conversions!(AssetKindApi, AssetKind, {
    Investment, Property, Vehicle, Collectible, PreciousMetal, PrivateEquity, Liability, Other, Fx
});
enum_api_conversions!(QuoteModeApi, QuoteMode, { Market, Manual });
enum_api_conversions!(InstrumentTypeApi, InstrumentType, { Equity, Crypto, Fx, Option, Metal, Bond });

impl From<AssetCorrectionStateApi> for AssetCorrectionState {
    fn from(value: AssetCorrectionStateApi) -> Self {
        Self {
            id: value.id,
            kind: value.kind.into(),
            name: value.name,
            display_code: value.display_code,
            notes: value.notes,
            metadata: value.metadata,
            is_active: value.is_active,
            quote_mode: value.quote_mode.into(),
            quote_ccy: value.quote_ccy,
            instrument_type: value.instrument_type.map(Into::into),
            instrument_symbol: value.instrument_symbol,
            instrument_exchange_mic: value.instrument_exchange_mic,
            provider_config: value.provider_config,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}

impl From<AssetCorrectionState> for AssetCorrectionStateApi {
    fn from(value: AssetCorrectionState) -> Self {
        Self {
            id: value.id,
            kind: value.kind.into(),
            name: value.name,
            display_code: value.display_code,
            notes: value.notes,
            metadata: value.metadata,
            is_active: value.is_active,
            quote_mode: value.quote_mode.into(),
            quote_ccy: value.quote_ccy,
            instrument_type: value.instrument_type.map(Into::into),
            instrument_symbol: value.instrument_symbol,
            instrument_exchange_mic: value.instrument_exchange_mic,
            provider_config: value.provider_config,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "action", rename_all = "camelCase")]
pub(super) enum OptionCorrectionTargetApi {
    ConvertToOption { option: OptionSpecApi },
    Restore { state: AssetCorrectionStateApi },
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct CorrectOptionAssetRequestApi {
    expected_hash: String,
    target: OptionCorrectionTargetApi,
}

impl From<CorrectOptionAssetRequestApi> for CorrectOptionAssetRequest {
    fn from(value: CorrectOptionAssetRequestApi) -> Self {
        Self {
            expected_hash: value.expected_hash,
            target: match value.target {
                OptionCorrectionTargetApi::ConvertToOption { option } => {
                    OptionCorrectionTarget::ConvertToOption {
                        option: option.into(),
                    }
                }
                OptionCorrectionTargetApi::Restore { state } => OptionCorrectionTarget::Restore {
                    state: state.into(),
                },
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct CorrectOptionAssetResponseApi {
    before: AssetCorrectionStateApi,
    before_hash: String,
    after: AssetCorrectionStateApi,
    after_hash: String,
}

impl From<CorrectOptionAssetResponse> for CorrectOptionAssetResponseApi {
    fn from(value: CorrectOptionAssetResponse) -> Self {
        Self {
            before: value.before.into(),
            before_hash: value.before_hash,
            after: value.after.into(),
            after_hash: value.after_hash,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correction_state_dto_round_trip_reproduces_core_hash() {
        let raw = r#"{"createdAt":"2026-08-01T00:00:00","displayCode":"LEGACY","id":"asset-1","instrumentExchangeMic":null,"instrumentSymbol":"LEGACY","instrumentType":"EQUITY","isActive":true,"kind":"INVESTMENT","metadata":{"option":{"expiration":"2026-08-14","multiplier":1e2,"occSymbol":"TQQQ260814C00045125","right":"CALL","strike":4.5125e1,"underlyingAssetId":"underlying"}},"name":"Legacy option","notes":"preserve","providerConfig":null,"quoteCcy":"USD","quoteMode":"MARKET","updatedAt":"2026-08-01T01:02:03"}"#;
        let dto: AssetCorrectionStateApi = serde_json::from_str(raw).unwrap();
        let core: AssetCorrectionState = dto.into();
        assert_eq!(
            core.hash(),
            "427138187cb7d6f8df134dffd56d1d56dfe1a6e7c6f3a0d8065d150a80d1eab1"
        );
        let round_trip: AssetCorrectionState = serde_json::from_value(
            serde_json::to_value(AssetCorrectionStateApi::from(core)).unwrap(),
        )
        .unwrap();
        assert_eq!(
            round_trip.hash(),
            "427138187cb7d6f8df134dffd56d1d56dfe1a6e7c6f3a0d8065d150a80d1eab1"
        );
    }
}

#[utoipa::path(
    put,
    path = "/api/v1/assets/{id}/option-correction",
    operation_id = "correctOptionAsset",
    request_body = CorrectOptionAssetRequestApi,
    responses(
        (status = 200, description = "Guarded option correction applied", body = CorrectOptionAssetResponseApi),
        (status = 400, description = "Invalid option correction"),
        (status = 404, description = "Asset or underlying asset not found"),
        (status = 409, description = "Stale state or option identity conflict")
    )
)]
async fn correct_option_asset(
    Path(id): Path<String>,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CorrectOptionAssetRequestApi>,
) -> ApiResult<Json<CorrectOptionAssetResponseApi>> {
    Ok(Json(
        state
            .asset_service
            .correct_option_asset(&id, payload.into())
            .await?
            .into(),
    ))
}

#[derive(serde::Deserialize)]
struct QuoteModeBody {
    #[serde(alias = "pricingMode", alias = "quoteMode")]
    quote_mode: String,
}

async fn update_quote_mode(
    Path(id): Path<String>,
    State(state): State<Arc<AppState>>,
    Json(body): Json<QuoteModeBody>,
) -> ApiResult<Json<CoreAsset>> {
    let asset = state
        .asset_service
        .update_quote_mode(&id, &body.quote_mode)
        .await?;
    Ok(Json(asset))
}

async fn create_asset(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<NewAsset>,
) -> ApiResult<Json<CoreAsset>> {
    let asset = state.asset_service.create_asset(payload).await?;
    Ok(Json(asset))
}

async fn delete_asset(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    state.asset_service.delete_asset(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/assets", get(list_assets).post(create_asset))
        .route("/assets/{id}", delete(delete_asset))
        .route("/assets/profile", get(get_asset_profile))
        .route("/assets/profile/{id}", put(update_asset_profile))
        .route("/assets/{id}/option-correction", put(correct_option_asset))
        .route("/assets/pricing-mode/{id}", put(update_quote_mode))
}
