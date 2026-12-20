// SPDX-FileCopyrightText: 2026 Constantin Bauer
// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use std::io::Write;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path, query_param},
};

fn create_fake_temurin_zip() -> Vec<u8> {
    let mut cursor = io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default();
        let exe = java_executable_name();
        writer
            .start_file(format!("jdk-21.0.13+2-jre/bin/{exe}"), options)
            .unwrap();
        writer.write_all(b"fake-java-binary").unwrap();
        writer.finish().unwrap();
    }
    cursor.into_inner()
}

#[test]
fn supported_versions_excludes_java_16() {
    assert_eq!(SUPPORTED_VERSIONS, [8, 17, 21, 25]);
}

#[test]
fn verify_checksum_accepts_match_and_rejects_mismatch() {
    let temp = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(temp.path(), b"temurin-test").unwrap();
    let digest = compute_sha256_hex(temp.path()).unwrap();
    assert!(verify_checksum(temp.path(), &digest).is_ok());
    assert!(verify_checksum(temp.path(), &digest.to_ascii_uppercase()).is_ok());
    let bad = "0".repeat(64);
    assert!(matches!(
        verify_checksum(temp.path(), &bad),
        Err(JavaInstallError::ChecksumMismatch { .. })
    ));
    assert!(matches!(
        verify_checksum(temp.path(), "not-a-hash"),
        Err(JavaInstallError::InvalidMetadata(_))
    ));
}

#[tokio::test]
async fn resolve_asset_falls_back_from_jre_to_jdk() {
    let server = MockServer::start().await;
    let checksum = "a".repeat(64);
    Mock::given(method("GET"))
        .and(path("/v3/assets/latest/16/hotspot"))
        .and(query_param("image_type", "jre"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v3/assets/latest/16/hotspot"))
        .and(query_param("image_type", "jdk"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
            {
                "release_name": "jdk-16.0.2+7",
                "binary": {
                    "image_type": "jdk",
                    "package": {
                        "name": "OpenJDK16U-jdk_x64_windows_hotspot_16.0.2_7.zip",
                        "link": format!("{}/download/jdk16.zip", server.uri()),
                        "checksum": checksum,
                        "size": 123
                    }
                }
            }
        ])))
        .mount(&server)
        .await;

    let asset = resolve_asset_from(&HttpClient::new(), &server.uri(), 16, "windows", "x64")
        .await
        .unwrap();
    assert_eq!(asset.release_name, "jdk-16.0.2+7");
    assert_eq!(asset.binary.image_type, "jdk");
}

#[tokio::test]
async fn install_temurin_verifies_checksum_before_extracting() {
    let server = MockServer::start().await;
    let zip_bytes = create_fake_temurin_zip();
    let temp_meta = tempfile::tempdir().unwrap();
    let wrong_checksum = "f".repeat(64);

    Mock::given(method("GET"))
        .and(path("/v3/assets/latest/21/hotspot"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
            {
                "release_name": "jdk-21.0.13+2",
                "binary": {
                    "image_type": "jre",
                    "package": {
                        "name": "OpenJDK21U-jre_x64_windows_hotspot_21.0.13_2.zip",
                        "link": format!("{}/download/jre21.zip", server.uri()),
                        "checksum": wrong_checksum,
                        "size": zip_bytes.len()
                    }
                }
            }
        ])))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/download/jre21.zip"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(zip_bytes))
        .mount(&server)
        .await;

    let err = install_temurin_from(
        &HttpClient::new(),
        &server.uri(),
        21,
        "windows",
        "x64",
        temp_meta.path(),
        |_| {},
    )
    .await
    .unwrap_err();
    assert!(matches!(err, JavaInstallError::ChecksumMismatch { .. }));
    assert!(!version_install_dir(temp_meta.path(), 21).exists());
}

#[tokio::test]
async fn install_temurin_downloads_verifies_and_extracts_into_meta_java() {
    let server = MockServer::start().await;
    let zip_bytes = create_fake_temurin_zip();
    let checksum = format!("{:x}", Sha256::digest(&zip_bytes));
    let temp_meta = tempfile::tempdir().unwrap();

    Mock::given(method("GET"))
        .and(path("/v3/assets/latest/21/hotspot"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
            {
                "release_name": "jdk-21.0.13+2",
                "binary": {
                    "image_type": "jre",
                    "package": {
                        "name": "OpenJDK21U-jre_x64_windows_hotspot_21.0.13_2.zip",
                        "link": format!("{}/download/jre21.zip", server.uri()),
                        "checksum": checksum,
                        "size": zip_bytes.len()
                    }
                }
            }
        ])))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/download/jre21.zip"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(zip_bytes))
        .mount(&server)
        .await;

    let installed = install_temurin_from(
        &HttpClient::new(),
        &server.uri(),
        21,
        "windows",
        "x64",
        temp_meta.path(),
        |_| {},
    )
    .await
    .unwrap();

    let expected_dir = temp_meta.path().join("java").join("temurin-21");
    assert_eq!(installed.install_dir, expected_dir);
    assert!(installed.executable.is_file());
    assert!(installed.executable.starts_with(&expected_dir));
    assert_eq!(
        find_installed_executable(temp_meta.path(), 21),
        Some(installed.executable)
    );
}
