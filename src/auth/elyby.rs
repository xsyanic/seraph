// SPDX-FileCopyrightText: 2026 Constantin Bauer
// SPDX-License-Identifier: GPL-3.0-only

use std::sync::{Arc, Mutex};

use serde::Deserialize;
use thiserror::Error;

use super::{Account, AccountType, oauth::normalize_profile_uuid};
use crate::net::{HttpClient, modrinth::url_encode};

pub const ELY_BY_REGISTER_URL: &str = "https://ely.by";
pub const ELY_BY_SERVER_URL: &str = "ely.by";
const ELY_BY_PROFILE_API: &str = "https://authserver.ely.by/api/users/profiles/minecraft";

#[derive(Debug, Clone, Error)]
pub enum ElyByError {
    #[error("Account '{0}' was not found or is not registered on ely.by.")]
    NotFound(String),
    #[error("Failed to contact ely.by: {0}")]
    Request(String),
    #[error("Invalid ely.by profile response: {0}")]
    InvalidResponse(String),
}

#[derive(Debug, Deserialize)]
struct ElyByProfile {
    id: String,
    name: String,
}

pub type ElyByLookupResult = Arc<Mutex<Option<Result<Account, ElyByError>>>>;

pub fn start_elyby_lookup(username: String) -> ElyByLookupResult {
    let result: ElyByLookupResult = Arc::new(Mutex::new(None));
    let slot = result.clone();
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(async move {
            let outcome = fetch_elyby_account(&username).await;
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(outcome);
            }
            crate::feedback::request_redraw();
        });
    } else {
        std::thread::spawn(move || {
            let outcome = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| ElyByError::Request(error.to_string()))
                .and_then(|runtime| runtime.block_on(fetch_elyby_account(&username)));
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(outcome);
            }
            crate::feedback::request_redraw();
        });
    }
    result
}

pub async fn fetch_elyby_account(username: &str) -> Result<Account, ElyByError> {
    let client = HttpClient::new();
    fetch_elyby_account_from(&client, ELY_BY_PROFILE_API, username).await
}

async fn fetch_elyby_account_from(
    client: &HttpClient,
    api_base: &str,
    username: &str,
) -> Result<Account, ElyByError> {
    let encoded = url_encode(username);
    let url = format!("{}/{}", api_base.trim_end_matches('/'), encoded);
    let response = client
        .inner()
        .get(&url)
        .send()
        .await
        .map_err(|error| ElyByError::Request(error.to_string()))?;

    let status = response.status();
    if status == reqwest::StatusCode::NO_CONTENT || status == reqwest::StatusCode::NOT_FOUND {
        return Err(ElyByError::NotFound(username.to_owned()));
    }
    if !status.is_success() {
        return Err(ElyByError::Request(format!("HTTP {status}")));
    }

    let body = response
        .text()
        .await
        .map_err(|error| ElyByError::Request(error.to_string()))?;
    if body.trim().is_empty() {
        return Err(ElyByError::NotFound(username.to_owned()));
    }

    let profile: ElyByProfile = serde_json::from_str(&body)
        .map_err(|error| ElyByError::InvalidResponse(error.to_string()))?;
    if profile.name.trim().is_empty() {
        return Err(ElyByError::InvalidResponse(
            "missing profile name".to_owned(),
        ));
    }
    let uuid = normalize_profile_uuid(&profile.id)
        .ok_or_else(|| ElyByError::InvalidResponse(format!("invalid UUID '{}'", profile.id)))?;

    Ok(Account {
        uuid,
        username: profile.name,
        account_type: AccountType::ElyBy,
        active: false,
        refresh_token: None,
        cached_mc_token: None,
        cached_mc_token_expires_at: None,
    })
}

#[cfg(test)]
#[path = "tests/elyby.rs"]
mod tests;
