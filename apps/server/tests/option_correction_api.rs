use std::{net::SocketAddr, time::Duration};

use axum::{body::Body, http::Request};
use tempfile::tempdir;
use tower::ServiceExt;
use wealthfolio_core::assets::{
    AssetCorrectionState, AssetKind, InstrumentType, NewAsset, QuoteMode,
};
use wealthfolio_server::{api::app_router, build_state, config::Config};

fn test_config(db_path: String, addons_root: String) -> Config {
    Config {
        listen_addr: "127.0.0.1:0".parse::<SocketAddr>().unwrap(),
        db_path,
        cors_allow: vec!["*".to_string()],
        request_timeout: Duration::from_secs(30),
        static_dir: "dist".to_string(),
        addons_root,
        raw_secret_key: vec![7; 32],
        secrets_encryption_key: [7; 32],
        auth: None,
        oidc: None,
        mcp_enabled: false,
        mcp_audit_enabled: true,
        mcp_allowed_hosts: None,
    }
}

fn equity(id: &str, symbol: &str) -> NewAsset {
    NewAsset {
        id: Some(id.to_string()),
        kind: AssetKind::Investment,
        name: Some(symbol.to_string()),
        display_code: Some(symbol.to_string()),
        is_active: true,
        quote_mode: QuoteMode::Market,
        quote_ccy: "USD".to_string(),
        instrument_type: Some(InstrumentType::Equity),
        instrument_symbol: Some(symbol.to_string()),
        instrument_exchange_mic: None,
        provider_config: None,
        provider_id: None,
        provider_symbol: None,
        notes: Some("preserve".to_string()),
        metadata: Some(serde_json::json!({"legacy": {"preserve": true}})),
    }
}

#[tokio::test]
async fn option_correction_failures_map_status_and_perform_zero_writes() {
    let temp_dir = tempdir().unwrap();
    let config = test_config(
        temp_dir
            .path()
            .join("app.db")
            .to_string_lossy()
            .into_owned(),
        temp_dir
            .path()
            .join("addons")
            .to_string_lossy()
            .into_owned(),
    );
    let state = build_state(&config).await.unwrap();
    state
        .asset_service
        .create_asset(equity("legacy-option", "LEGACY"))
        .await
        .unwrap();
    state
        .asset_service
        .create_asset(equity("underlying", "TQQQ"))
        .await
        .unwrap();
    let before = state
        .asset_service
        .get_asset_profile("legacy-option")
        .unwrap();
    let before_state = AssetCorrectionState::from(&before.asset);
    let app = app_router(state.clone(), &config);

    let cases = [
        (
            "/api/v1/assets/missing/option-correction",
            serde_json::json!({
                "expectedHash": "0".repeat(64),
                "target": {"action": "restore", "state": before_state.clone()}
            }),
            404,
        ),
        (
            "/api/v1/assets/legacy-option/option-correction",
            serde_json::json!({
                "expectedHash": before_state.hash(),
                "target": {"action": "convertToOption", "option": {
                    "underlyingAssetId": "underlying", "expiration": "2026-08-14",
                    "right": "CALL", "strike": "45", "multiplier": "10",
                    "occSymbol": "TQQQ260814C00045000"
                }}
            }),
            400,
        ),
        (
            "/api/v1/assets/legacy-option/option-correction",
            serde_json::json!({
                "expectedHash": "0".repeat(64),
                "target": {"action": "convertToOption", "option": {
                    "underlyingAssetId": "underlying", "expiration": "2026-08-14",
                    "right": "CALL", "strike": "45", "multiplier": "100",
                    "occSymbol": "TQQQ260814C00045000"
                }}
            }),
            409,
        ),
    ];

    let app = app;
    for (uri, payload, status) in cases {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(uri)
                    .header("content-type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), status);
        let after = state
            .asset_service
            .get_asset_profile("legacy-option")
            .unwrap();
        assert_eq!(AssetCorrectionState::from(&after.asset), before_state);
    }
}
