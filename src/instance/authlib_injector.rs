// SPDX-FileCopyrightText: 2026 Constantin Bauer
// SPDX-License-Identifier: GPL-3.0-only

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::auth::{AccountType, ELY_BY_SERVER_URL};
use crate::config::settings::AuthlibInjectorMode;
use crate::instance::java_installer::{fs_rename_with_retry, verify_checksum};
use crate::net::{HttpClient, NetError, download_file};
use crate::storage::{MetadataPaths, write_atomic};

pub const LATEST_ARTIFACT_URL: &str =
    "https://syaniclauncher.github.io/skin-authlib-injector/artifact/latest.json";
const STATE_FILE_NAME: &str = "skin-authlib-injector.json";

#[derive(Debug, Error)]
pub enum AuthlibInjectorError {
    #[error("Network error: {0}")]
    Network(#[from] NetError),
    #[error("Invalid skin-authlib-injector metadata: {0}")]
    InvalidMetadata(String),
    #[error("Checksum verification failed: {0}")]
    Checksum(String),
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactManifest {
    pub build_number: u64,
    pub version: String,
    #[serde(default)]
    pub release_time: String,
    pub download_url: String,
    pub checksums: ArtifactChecksums,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactChecksums {
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct InstalledAgentState {
    build_number: u64,
    version: String,
    file_name: String,
    sha256: String,
}

pub fn should_apply_authlib_injector(
    mode: AuthlibInjectorMode,
    account_type: &AccountType,
) -> bool {
    match mode {
        AuthlibInjectorMode::Always => true,
        AuthlibInjectorMode::ElyByOnly => *account_type == AccountType::ElyBy,
        AuthlibInjectorMode::Never => false,
    }
}

pub fn javaagent_arg(jar_path: &Path) -> String {
    format!("-javaagent:{}={ELY_BY_SERVER_URL}", jar_path.display())
}

fn state_path(agents_dir: &Path) -> PathBuf {
    agents_dir.join(STATE_FILE_NAME)
}

fn safe_jar_file_name(manifest: &ArtifactManifest) -> Result<String, AuthlibInjectorError> {
    let from_url = manifest
        .download_url
        .split('?')
        .next()
        .and_then(|url| url.rsplit('/').next())
        .filter(|name| !name.is_empty() && name.ends_with(".jar"));
    let candidate = from_url
        .map(str::to_owned)
        .unwrap_or_else(|| format!("skin-authlib-injector-{}.jar", manifest.version.trim()));
    if !crate::storage::safe_relative_path(Path::new(&candidate)) || !candidate.ends_with(".jar") {
        return Err(AuthlibInjectorError::InvalidMetadata(format!(
            "Invalid agent filename '{candidate}'"
        )));
    }
    Ok(candidate)
}

fn load_cached_state(agents_dir: &Path) -> Option<(InstalledAgentState, PathBuf)> {
    let bytes = std::fs::read(state_path(agents_dir)).ok()?;
    let state: InstalledAgentState = serde_json::from_slice(&bytes).ok()?;
    if !crate::storage::safe_relative_path(Path::new(&state.file_name)) {
        return None;
    }
    let path = agents_dir.join(&state.file_name);
    path.is_file().then_some((state, path))
}

fn cleanup_old_jars(agents_dir: &Path, keep_file_name: &str) {
    let Ok(entries) = std::fs::read_dir(agents_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("skin-authlib-injector-")
            && name.ends_with(".jar")
            && name != keep_file_name
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub async fn ensure_authlib_injector(meta_dir: &Path) -> Result<PathBuf, AuthlibInjectorError> {
    let client = HttpClient::new();
    ensure_authlib_injector_from(&client, LATEST_ARTIFACT_URL, meta_dir).await
}

async fn ensure_authlib_injector_from(
    client: &HttpClient,
    artifact_url: &str,
    meta_dir: &Path,
) -> Result<PathBuf, AuthlibInjectorError> {
    let paths = MetadataPaths::new(meta_dir);
    let agents_dir = paths.agents_dir();
    let cached = load_cached_state(&agents_dir);

    let manifest: ArtifactManifest = match client.get_json(artifact_url).await {
        Ok(manifest) => manifest,
        Err(error) => {
            if let Some((_, cached_path)) = cached {
                tracing::warn!(
                    "Could not check skin-authlib-injector updates ({error}); using cached {}",
                    cached_path.display()
                );
                return Ok(cached_path);
            }
            return Err(error.into());
        }
    };

    if manifest.download_url.trim().is_empty() {
        return Err(AuthlibInjectorError::InvalidMetadata(
            "Missing download_url".to_owned(),
        ));
    }
    let expected_sha256 = manifest.checksums.sha256.trim().to_ascii_lowercase();
    let file_name = safe_jar_file_name(&manifest)?;
    let target_path = agents_dir.join(&file_name);

    if let Some((state, cached_path)) = &cached
        && state.version == manifest.version
        && state.build_number == manifest.build_number
        && state.sha256.eq_ignore_ascii_case(&expected_sha256)
        && cached_path == &target_path
    {
        let check_path = cached_path.clone();
        let check_sha = expected_sha256.clone();
        let valid = tokio::task::spawn_blocking(move || verify_checksum(&check_path, &check_sha))
            .await
            .ok()
            .is_some_and(|result| result.is_ok());
        if valid {
            return Ok(cached_path.clone());
        }
        tracing::warn!("Cached skin-authlib-injector failed checksum verification; re-downloading");
    }

    let tmp_dir = paths.temporary();
    std::fs::create_dir_all(&tmp_dir)?;
    std::fs::create_dir_all(&agents_dir)?;

    let task = crate::feedback::progress::ProgressTask::start(format!(
        "Downloading skin-authlib-injector {}",
        manifest.version
    ));
    let download_dir = tempfile::Builder::new()
        .prefix(".authlib-injector-")
        .tempdir_in(&tmp_dir)?;
    let temp_jar = download_dir.path().join(&file_name);
    let task_handle = task.handle();

    if let Err(error) = download_file(
        client,
        &manifest.download_url,
        &temp_jar,
        |downloaded, total| {
            task_handle.set_progress(downloaded, total);
        },
    )
    .await
    {
        task.fail(&error);
        return Err(error.into());
    }

    task.set_sub_action("Verifying SHA-256 checksum…");
    let verify_path = temp_jar.clone();
    let verify_sha = expected_sha256.clone();
    let verified = tokio::task::spawn_blocking(move || verify_checksum(&verify_path, &verify_sha))
        .await
        .map_err(|error| AuthlibInjectorError::Checksum(error.to_string()))?;
    if let Err(error) = verified {
        task.fail(&error);
        return Err(AuthlibInjectorError::Checksum(error.to_string()));
    }

    let staged_jar = agents_dir.join(format!(".tmp-{}-{file_name}", std::process::id()));
    let copy_or_move = fs_rename_with_retry(&temp_jar, &staged_jar).or_else(|_| {
        std::fs::copy(&temp_jar, &staged_jar)?;
        let _ = std::fs::remove_file(&temp_jar);
        Ok::<(), io::Error>(())
    });
    if let Err(error) = copy_or_move {
        task.fail(&error);
        return Err(error.into());
    }
    if let Err(error) = fs_rename_with_retry(&staged_jar, &target_path) {
        let _ = std::fs::remove_file(&staged_jar);
        task.fail(&error);
        return Err(error.into());
    }

    let new_state = InstalledAgentState {
        build_number: manifest.build_number,
        version: manifest.version,
        file_name: file_name.clone(),
        sha256: expected_sha256,
    };
    let encoded = serde_json::to_vec_pretty(&new_state)
        .map_err(|error| AuthlibInjectorError::Io(io::Error::other(error)))?;
    write_atomic(&state_path(&agents_dir), &encoded)?;
    cleanup_old_jars(&agents_dir, &file_name);

    drop(download_dir);
    task.finish();
    Ok(target_path)
}

#[cfg(test)]
#[path = "tests/authlib_injector.rs"]
mod tests;
