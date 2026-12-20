// SPDX-FileCopyrightText: 2026 Constantin Bauer
// SPDX-License-Identifier: GPL-3.0-only

use sha2::{Digest, Sha256};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

use super::*;

#[test]
fn should_apply_respects_mode_and_account_type() {
    assert!(should_apply_authlib_injector(
        AuthlibInjectorMode::Always,
        &AccountType::Microsoft
    ));
    assert!(should_apply_authlib_injector(
        AuthlibInjectorMode::Always,
        &AccountType::Offline
    ));
    assert!(should_apply_authlib_injector(
        AuthlibInjectorMode::Always,
        &AccountType::ElyBy
    ));

    assert!(!should_apply_authlib_injector(
        AuthlibInjectorMode::ElyByOnly,
        &AccountType::Microsoft
    ));
    assert!(!should_apply_authlib_injector(
        AuthlibInjectorMode::ElyByOnly,
        &AccountType::Offline
    ));
    assert!(should_apply_authlib_injector(
        AuthlibInjectorMode::ElyByOnly,
        &AccountType::ElyBy
    ));

    assert!(!should_apply_authlib_injector(
        AuthlibInjectorMode::Never,
        &AccountType::ElyBy
    ));
}

#[test]
fn javaagent_arg_uses_elyby_server_url() {
    let path = PathBuf::from("/meta/agents/skin-authlib-injector-1.2.8.jar");
    assert_eq!(
        javaagent_arg(&path),
        format!("-javaagent:{}={}", path.display(), ELY_BY_SERVER_URL)
    );
    assert!(javaagent_arg(&path).ends_with("=ely.by"));
}

#[tokio::test]
async fn ensure_authlib_injector_downloads_verifies_and_caches_in_meta_agents() {
    let server = MockServer::start().await;
    let jar_bytes = b"fake-skin-authlib-injector-jar".to_vec();
    let sha256 = format!("{:x}", Sha256::digest(&jar_bytes));
    let temp_meta = tempfile::tempdir().unwrap();

    Mock::given(method("GET"))
        .and(path("/artifact/latest.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "build_number": 4,
            "version": "1.2.8",
            "release_time": "2026-11-08T22:46:05Z",
            "download_url": format!("{}/releases/skin-authlib-injector-1.2.8.jar", server.uri()),
            "checksums": {
                "sha256": sha256
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/releases/skin-authlib-injector-1.2.8.jar"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(jar_bytes.clone()))
        .expect(1)
        .mount(&server)
        .await;

    let manifest_url = format!("{}/artifact/latest.json", server.uri());
    let first = ensure_authlib_injector_from(&HttpClient::new(), &manifest_url, temp_meta.path())
        .await
        .unwrap();
    let expected = temp_meta
        .path()
        .join("agents")
        .join("skin-authlib-injector-1.2.8.jar");
    assert_eq!(first, expected);
    assert_eq!(std::fs::read(&first).unwrap(), jar_bytes);

    // Second call reuses the verified cached jar without re-downloading.
    let second = ensure_authlib_injector_from(&HttpClient::new(), &manifest_url, temp_meta.path())
        .await
        .unwrap();
    assert_eq!(second, expected);
}

#[tokio::test]
async fn ensure_authlib_injector_rejects_checksum_mismatch() {
    let server = MockServer::start().await;
    let temp_meta = tempfile::tempdir().unwrap();
    let bad_sha = "f".repeat(64);

    Mock::given(method("GET"))
        .and(path("/artifact/latest.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "build_number": 4,
            "version": "1.2.8",
            "download_url": format!("{}/releases/skin-authlib-injector-1.2.8.jar", server.uri()),
            "checksums": {
                "sha256": bad_sha
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/releases/skin-authlib-injector-1.2.8.jar"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"corrupted".to_vec()))
        .mount(&server)
        .await;

    let manifest_url = format!("{}/artifact/latest.json", server.uri());
    let err = ensure_authlib_injector_from(&HttpClient::new(), &manifest_url, temp_meta.path())
        .await
        .unwrap_err();
    assert!(matches!(err, AuthlibInjectorError::Checksum(_)));
    assert!(
        !temp_meta
            .path()
            .join("agents")
            .join("skin-authlib-injector-1.2.8.jar")
            .exists()
    );
}
