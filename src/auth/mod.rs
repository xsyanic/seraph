// SPDX-FileCopyrightText: 2026 Constantin Bauer
// SPDX-License-Identifier: GPL-3.0-only

mod accounts;
mod elyby;
mod oauth;

pub use accounts::{
    Account, AccountStore, AccountType, AuthResult, account_store_path, create_offline_account,
    is_valid_minecraft_username, offline_uuid,
};
pub use elyby::{
    ELY_BY_REGISTER_URL, ELY_BY_SERVER_URL, ElyByError, ElyByLookupResult, fetch_elyby_account,
    start_elyby_lookup,
};
pub use oauth::{DeviceCodeInfo, MicrosoftAuth, refresh_and_get_token, start_microsoft_auth};
