// SPDX-FileCopyrightText: 2026 Constantin Bauer
// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

#[tokio::test]
async fn fetch_elyby_account_parses_username_and_normalizes_uuid() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/users/profiles/minecraft/PrathviKushwaha"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "70bceb62a2aa41c3bfac7b30b4bddb52",
            "name": "PrathviKushwaha"
        })))
        .mount(&server)
        .await;

    let api_base = format!("{}/api/users/profiles/minecraft", server.uri());
    let account = fetch_elyby_account_from(&HttpClient::new(), &api_base, "PrathviKushwaha")
        .await
        .unwrap();
    assert_eq!(account.uuid, "70bceb62-a2aa-41c3-bfac-7b30b4bddb52");
    assert_eq!(account.username, "PrathviKushwaha");
    assert_eq!(account.account_type, AccountType::ElyBy);
}

#[tokio::test]
async fn fetch_elyby_account_treats_204_and_404_as_not_found() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/users/profiles/minecraft/Nobody204"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/users/profiles/minecraft/Nobody404"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;

    let api_base = format!("{}/api/users/profiles/minecraft", server.uri());
    for name in ["Nobody204", "Nobody404"] {
        let err = fetch_elyby_account_from(&HttpClient::new(), &api_base, name)
            .await
            .unwrap_err();
        assert!(matches!(err, ElyByError::NotFound(missing) if missing == name));
    }
}
