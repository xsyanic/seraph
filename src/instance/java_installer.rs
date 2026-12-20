// SPDX-FileCopyrightText: 2026 Constantin Bauer
// SPDX-License-Identifier: GPL-3.0-only

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::net::{HttpClient, NetError, download_file};
use crate::storage::MetadataPaths;

pub const SUPPORTED_VERSIONS: [u32; 4] = [8, 17, 21, 25];
const ADOPTIUM_API_BASE: &str = "https://api.adoptium.net";

#[derive(Debug, Error)]
pub enum JavaInstallError {
    #[error("Unsupported Java version: {0}")]
    UnsupportedVersion(u32),
    #[error("Unsupported platform for Eclipse Temurin downloads ({os}/{arch})")]
    UnsupportedPlatform {
        os: &'static str,
        arch: &'static str,
    },
    #[error("No Eclipse Temurin release found for Java {major} ({os}/{arch})")]
    ReleaseNotFound {
        major: u32,
        os: String,
        arch: String,
    },
    #[error("Network error: {0}")]
    Network(#[from] NetError),
    #[error("Invalid Temurin metadata: {0}")]
    InvalidMetadata(String),
    #[error("Checksum mismatch (expected {expected}, got {actual})")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("Archive extraction failed: {0}")]
    Extract(String),
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
    #[error("Extracted Temurin {major} archive does not contain a Java executable")]
    MissingExecutable { major: u32 },
}

#[derive(Debug, Clone)]
pub enum InstallProgress {
    FetchingMetadata,
    Downloading {
        release_name: String,
        downloaded: u64,
        total: u64,
    },
    Verifying {
        release_name: String,
    },
    Extracting {
        release_name: String,
    },
}

impl InstallProgress {
    pub fn display_message(&self, major: u32) -> String {
        match self {
            Self::FetchingMetadata => format!("Fetching Temurin {major} release metadata…"),
            Self::Downloading {
                downloaded, total, ..
            } => {
                let dl_mib = *downloaded as f64 / (1024.0 * 1024.0);
                if *total > 0 {
                    let total_mib = *total as f64 / (1024.0 * 1024.0);
                    let pct = ((*downloaded as f64 / *total as f64) * 100.0).min(100.0);
                    format!(
                        "Downloading Temurin {major}… {pct:.0}% ({dl_mib:.1} / {total_mib:.1} MiB)"
                    )
                } else {
                    format!("Downloading Temurin {major}… {dl_mib:.1} MiB")
                }
            }
            Self::Verifying { .. } => format!("Verifying Temurin {major} SHA-256 checksum…"),
            Self::Extracting { .. } => format!("Extracting Temurin {major}…"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledJava {
    pub major: u32,
    pub release_name: String,
    pub image_type: String,
    pub install_dir: PathBuf,
    pub executable: PathBuf,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct AdoptiumAsset {
    pub release_name: String,
    pub binary: AdoptiumBinary,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct AdoptiumBinary {
    pub image_type: String,
    pub package: AdoptiumPackage,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct AdoptiumPackage {
    pub name: String,
    pub link: String,
    pub checksum: String,
    #[serde(default)]
    pub size: u64,
}

pub fn java_executable_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "java.exe"
    } else {
        "java"
    }
}

pub fn version_install_dir(meta_dir: &Path, major: u32) -> PathBuf {
    MetadataPaths::new(meta_dir)
        .java_dir()
        .join(format!("temurin-{major}"))
}

pub fn find_installed_executable(meta_dir: &Path, major: u32) -> Option<PathBuf> {
    let dir = version_install_dir(meta_dir, major);
    find_java_executable_in(&dir)
}

pub fn find_java_executable_in(root: &Path) -> Option<PathBuf> {
    let exe = java_executable_name();
    [
        root.join("bin").join(exe),
        root.join("Contents").join("Home").join("bin").join(exe),
    ]
    .into_iter()
    .find(|candidate| candidate.is_file())
}

fn platform_target() -> Result<(&'static str, &'static str), JavaInstallError> {
    let os = match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "mac",
        "linux" => "linux",
        other => {
            return Err(JavaInstallError::UnsupportedPlatform {
                os: other,
                arch: std::env::consts::ARCH,
            });
        }
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "aarch64",
        "x86" => "x32",
        other => {
            return Err(JavaInstallError::UnsupportedPlatform { os, arch: other });
        }
    };
    Ok((os, arch))
}

fn is_valid_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(crate) fn compute_sha256_hex(path: &Path) -> io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub(crate) fn verify_checksum(path: &Path, expected: &str) -> Result<(), JavaInstallError> {
    let expected = expected.trim().to_ascii_lowercase();
    if !is_valid_sha256_hex(&expected) {
        return Err(JavaInstallError::InvalidMetadata(format!(
            "Invalid SHA-256 checksum '{expected}'"
        )));
    }
    let actual = compute_sha256_hex(path)?;
    if actual != expected {
        return Err(JavaInstallError::ChecksumMismatch { expected, actual });
    }
    Ok(())
}

async fn resolve_asset_from(
    client: &HttpClient,
    api_base: &str,
    major: u32,
    os: &str,
    arch: &str,
) -> Result<AdoptiumAsset, JavaInstallError> {
    let base = api_base.trim_end_matches('/');
    // Prefer JRE (~40-60 MiB), falling back to JDK for versions without a JRE build (e.g. Java 16).
    for image_type in ["jre", "jdk"] {
        let url = format!(
            "{base}/v3/assets/latest/{major}/hotspot?os={os}&architecture={arch}&image_type={image_type}&vendor=eclipse"
        );
        let assets: Vec<AdoptiumAsset> = client.get_json(&url).await?;
        if let Some(asset) = assets.into_iter().next() {
            if asset.binary.package.link.trim().is_empty() {
                return Err(JavaInstallError::InvalidMetadata(format!(
                    "Missing download link for Temurin {major}"
                )));
            }
            if !is_valid_sha256_hex(asset.binary.package.checksum.trim()) {
                return Err(JavaInstallError::InvalidMetadata(format!(
                    "Missing or invalid SHA-256 checksum for Temurin {major}"
                )));
            }
            return Ok(asset);
        }
    }
    Err(JavaInstallError::ReleaseNotFound {
        major,
        os: os.to_owned(),
        arch: arch.to_owned(),
    })
}

fn extract_zip(archive_path: &Path, dest: &Path) -> Result<(), JavaInstallError> {
    let file = std::fs::File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|error| JavaInstallError::Extract(format!("Invalid zip archive: {error}")))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| JavaInstallError::Extract(error.to_string()))?;
        let Some(relative) = entry.enclosed_name() else {
            return Err(JavaInstallError::Extract(format!(
                "Archive contains unsafe path: {}",
                entry.name()
            )));
        };
        let target = dest.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut output = std::fs::File::create(&target)?;
        io::copy(&mut entry, &mut output)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Some(mode) = entry.unix_mode() {
                let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode));
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
fn extract_tar_gz(archive_path: &Path, dest: &Path) -> Result<(), JavaInstallError> {
    let status = std::process::Command::new("tar")
        .arg("-xzf")
        .arg(archive_path)
        .arg("-C")
        .arg(dest)
        .status()
        .map_err(|error| JavaInstallError::Extract(format!("Failed to run tar: {error}")))?;
    if !status.success() {
        return Err(JavaInstallError::Extract(format!(
            "tar exited with status {status}"
        )));
    }
    Ok(())
}

#[cfg(not(unix))]
fn extract_tar_gz(_archive_path: &Path, _dest: &Path) -> Result<(), JavaInstallError> {
    Err(JavaInstallError::Extract(
        "tar.gz extraction is not supported on this platform".to_owned(),
    ))
}

fn extract_archive(
    archive_path: &Path,
    package_name: &str,
    dest: &Path,
) -> Result<(), JavaInstallError> {
    let lower = package_name.to_ascii_lowercase();
    if lower.ends_with(".zip") {
        extract_zip(archive_path, dest)
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        extract_tar_gz(archive_path, dest)
    } else {
        Err(JavaInstallError::Extract(format!(
            "Unsupported archive format: {package_name}"
        )))
    }
}

fn locate_extracted_home(staging_dir: &Path) -> Option<PathBuf> {
    if find_java_executable_in(staging_dir).is_some() {
        return Some(staging_dir.to_path_buf());
    }
    for entry in std::fs::read_dir(staging_dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() && find_java_executable_in(&path).is_some() {
            return Some(path);
        }
    }
    None
}

#[cfg(windows)]
fn fs_rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    // Windows Defender/indexing can transiently lock newly extracted executables and DLLs,
    // causing directory renames to fail with ERROR_ACCESS_DENIED (5) or ERROR_SHARING_VIOLATION (32).
    const ERROR_ACCESS_DENIED: i32 = 5;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    const MAX_RETRIES: u32 = 40;

    let mut attempt = 0;
    loop {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error)
                if attempt < MAX_RETRIES
                    && matches!(
                        error.raw_os_error(),
                        Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION)
                    ) =>
            {
                attempt += 1;
                let delay_ms = (25 * attempt as u64).min(100);
                std::thread::sleep(std::time::Duration::from_millis(delay_ms));
            }
            Err(error) => return Err(error),
        }
    }
}

#[cfg(not(windows))]
fn fs_rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::rename(from, to)
}

fn replace_install_dir(source_home: &Path, target_dir: &Path, java_root: &Path) -> io::Result<()> {
    let backup = if target_dir.exists() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let backup_name = format!(
            ".backup-{}-{}-{}",
            target_dir
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("java"),
            std::process::id(),
            nanos
        );
        let backup_path = java_root.join(backup_name);
        fs_rename_with_retry(target_dir, &backup_path)?;
        Some(backup_path)
    } else {
        None
    };

    if let Err(error) = fs_rename_with_retry(source_home, target_dir) {
        if let Some(backup_path) = backup {
            let _ = fs_rename_with_retry(&backup_path, target_dir);
        }
        return Err(error);
    }

    if let Some(backup_path) = backup {
        let _ = std::fs::remove_dir_all(backup_path);
    }
    Ok(())
}

pub async fn install_temurin(
    major: u32,
    meta_dir: &Path,
    progress_cb: impl Fn(InstallProgress) + Send + Sync + 'static,
) -> Result<InstalledJava, JavaInstallError> {
    if !SUPPORTED_VERSIONS.contains(&major) {
        return Err(JavaInstallError::UnsupportedVersion(major));
    }
    let (os, arch) = platform_target()?;
    let client = HttpClient::new();
    install_temurin_from(
        &client,
        ADOPTIUM_API_BASE,
        major,
        os,
        arch,
        meta_dir,
        progress_cb,
    )
    .await
}

async fn install_temurin_from(
    client: &HttpClient,
    api_base: &str,
    major: u32,
    os: &str,
    arch: &str,
    meta_dir: &Path,
    progress_cb: impl Fn(InstallProgress) + Send + Sync + 'static,
) -> Result<InstalledJava, JavaInstallError> {
    let task = crate::feedback::progress::ProgressTask::start(format!(
        "Installing Eclipse Temurin {major}"
    ));
    progress_cb(InstallProgress::FetchingMetadata);
    task.set_sub_action("Fetching release metadata…");

    let asset = match resolve_asset_from(client, api_base, major, os, arch).await {
        Ok(asset) => asset,
        Err(error) => {
            task.fail(&error);
            return Err(error);
        }
    };

    let paths = MetadataPaths::new(meta_dir);
    let tmp_dir = paths.temporary();
    let java_root = paths.java_dir();
    if let Err(error) =
        std::fs::create_dir_all(&tmp_dir).and_then(|()| std::fs::create_dir_all(&java_root))
    {
        task.fail(&error);
        return Err(error.into());
    }

    let archive_dir = match tempfile::Builder::new()
        .prefix(&format!(".temurin-{major}-"))
        .tempdir_in(&tmp_dir)
    {
        Ok(dir) => dir,
        Err(error) => {
            task.fail(&error);
            return Err(error.into());
        }
    };
    let archive_path = archive_dir.path().join(&asset.binary.package.name);
    let expected_total = asset.binary.package.size;
    let release_name = asset.release_name.clone();
    let last_reported = std::sync::atomic::AtomicU64::new(0);
    let task_handle = task.handle();
    task.set_sub_action(format!("Downloading {release_name}…"));

    if let Err(error) = download_file(
        client,
        &asset.binary.package.link,
        &archive_path,
        |downloaded, reported_total| {
            let total = if reported_total > 0 {
                reported_total
            } else {
                expected_total
            };
            let prev = last_reported.load(std::sync::atomic::Ordering::Relaxed);
            let done = total > 0 && downloaded >= total;
            if done || downloaded.saturating_sub(prev) >= 256 * 1024 {
                last_reported.store(downloaded, std::sync::atomic::Ordering::Relaxed);
                task_handle.set_progress(downloaded, total);
                progress_cb(InstallProgress::Downloading {
                    release_name: release_name.clone(),
                    downloaded,
                    total,
                });
            }
        },
    )
    .await
    {
        task.fail(&error);
        return Err(error.into());
    }

    progress_cb(InstallProgress::Verifying {
        release_name: asset.release_name.clone(),
    });
    task.set_sub_action("Verifying SHA-256 checksum…");

    let verify_path = archive_path.clone();
    let expected_checksum = asset.binary.package.checksum.clone();
    let verify_result =
        tokio::task::spawn_blocking(move || verify_checksum(&verify_path, &expected_checksum))
            .await
            .map_err(|error| {
                JavaInstallError::Extract(format!("Verification task failed: {error}"))
            })?;
    if let Err(error) = verify_result {
        task.fail(&error);
        return Err(error);
    }

    progress_cb(InstallProgress::Extracting {
        release_name: asset.release_name.clone(),
    });
    task.set_sub_action(format!("Extracting {release_name}…"));

    let package_name = asset.binary.package.name.clone();
    let target_dir = version_install_dir(meta_dir, major);
    let extract_result =
        tokio::task::spawn_blocking(move || -> Result<PathBuf, JavaInstallError> {
            let staging = tempfile::Builder::new()
                .prefix(&format!(".staging-temurin-{major}-"))
                .tempdir_in(&java_root)?;
            extract_archive(&archive_path, &package_name, staging.path())?;
            let home = locate_extracted_home(staging.path())
                .ok_or(JavaInstallError::MissingExecutable { major })?;
            replace_install_dir(&home, &target_dir, &java_root).map_err(|error| {
                #[cfg(windows)]
                if matches!(error.raw_os_error(), Some(5 | 32)) {
                    return JavaInstallError::Extract(format!(
                        "Failed to move Temurin {major} into {}: {error} (close any running Minecraft instance using this Java version and retry)",
                        target_dir.display()
                    ));
                }
                JavaInstallError::Io(error)
            })?;
            find_java_executable_in(&target_dir)
                .ok_or(JavaInstallError::MissingExecutable { major })
        })
        .await
        .map_err(|error| JavaInstallError::Extract(format!("Extraction task failed: {error}")))?;

    let executable = match extract_result {
        Ok(executable) => executable,
        Err(error) => {
            task.fail(&error);
            return Err(error);
        }
    };

    drop(archive_dir);
    task.finish();

    Ok(InstalledJava {
        major,
        release_name: asset.release_name,
        image_type: asset.binary.image_type,
        install_dir: version_install_dir(meta_dir, major),
        executable,
    })
}

#[cfg(test)]
mod tests {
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
}
