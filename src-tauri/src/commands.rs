//! Commands the user interface can call. Every command validates its input in
//! the core; nothing here trusts the web view.

use std::path::PathBuf;
use std::time::Duration;

use lexyfolio_core::crypto::KdfParams;
use lexyfolio_core::db::Database;
use lexyfolio_core::portfolio::{self as pf, AccountInput, AssetInput, TransactionInput};
use lexyfolio_core::prices;
use lexyfolio_core::vault::{self, Vault};
use lexyfolio_core::{Error, Result};
use serde::Serialize;
use tauri::State;

use crate::state::{AppState, Session};

type Cmd<T> = std::result::Result<T, Error>;

pub(crate) fn today() -> String {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    now.format(time::macros::format_description!("[year]-[month]-[day]")).unwrap_or_default()
}

fn kdf() -> KdfParams {
    KdfParams::DEFAULT
}

fn open_session(state: &AppState, vault: Vault, db_bytes: &[u8]) -> Result<()> {
    let db = Database::from_bytes(db_bytes)?;
    let _ = vault.daily_backup(&today());
    let mut session = Session::new(vault, db);
    // Record today's value so the history chart gets a point even on days without changes.
    session.persist()?;
    state.set_session(session);
    Ok(())
}

// ---------------------------------------------------------------------------
// Vault lifecycle
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    has_vault: bool,
    unlocked: bool,
    profile_name: Option<String>,
    version: &'static str,
}

#[tauri::command]
pub fn app_status(state: State<'_, AppState>) -> Cmd<AppStatus> {
    let unlocked = state.is_unlocked();
    let profile_name = if unlocked { state.read(|s| pf::get_profile(&s.db)).ok().map(|p| p.name) } else { None };
    Ok(AppStatus { has_vault: Vault::exists(&state.data_dir), unlocked, profile_name, version: env!("CARGO_PKG_VERSION") })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedVault {
    recovery_code: String,
}

#[tauri::command]
pub async fn create_vault(state: State<'_, AppState>, name: String, pin: String) -> Cmd<CreatedVault> {
    let mut db = Database::new_empty()?;
    pf::set_profile_name(&db, &name)?;
    let bytes = db.to_bytes()?;
    let created = Vault::create(&state.data_dir, &pin, kdf(), &state.keys, &bytes)?;
    let code = created.recovery_code.to_string();
    open_session(&state, created.vault, &bytes)?;
    Ok(CreatedVault { recovery_code: code })
}

#[tauri::command]
pub async fn unlock(state: State<'_, AppState>, pin: String) -> Cmd<()> {
    let (vault, bytes) = Vault::unlock_with_pin(&state.data_dir, &pin, &state.keys)?;
    open_session(&state, vault, &bytes)
}

/// Unlock with the recovery code and immediately choose a new PIN for this computer.
#[tauri::command]
pub async fn unlock_with_recovery(state: State<'_, AppState>, code: String, new_pin: String) -> Cmd<()> {
    let (mut vault, bytes) = Vault::unlock_with_recovery(&state.data_dir, &code)?;
    vault.set_new_pin(&new_pin, &state.keys, &bytes)?;
    open_session(&state, vault, &bytes)
}

#[tauri::command]
pub fn lock(state: State<'_, AppState>) -> Cmd<()> {
    state.lock();
    Ok(())
}

#[tauri::command]
pub async fn change_pin(state: State<'_, AppState>, old_pin: String, new_pin: String) -> Cmd<()> {
    state.write(|s| {
        s.vault.verify_pin(&old_pin, &state.keys)?;
        let bytes = s.db.to_bytes()?;
        s.vault.set_new_pin(&new_pin, &state.keys, &bytes)
    })
}

// ---------------------------------------------------------------------------
// Backups
// ---------------------------------------------------------------------------

fn check_backup_path(p: &str) -> Result<PathBuf> {
    let path = PathBuf::from(p);
    if !path.is_absolute() || path.extension().and_then(|e| e.to_str()) != Some("lxf") {
        return Err(Error::Invalid("kies een .lxf-bestand".into()));
    }
    Ok(path)
}

#[tauri::command]
pub fn export_backup(state: State<'_, AppState>, path: String) -> Cmd<()> {
    let dest = check_backup_path(&path)?;
    state.read(|s| s.vault.export_to(&dest))
}

/// Replace the current vault with a backup file. Only allowed while locked.
#[tauri::command]
pub fn restore_backup(state: State<'_, AppState>, path: String) -> Cmd<()> {
    if state.is_unlocked() {
        return Err(Error::Invalid("vergrendel de app eerst".into()));
    }
    let src = check_backup_path(&path)?;
    vault::restore_backup(&state.data_dir, &src)
}

#[tauri::command]
pub fn data_folder(state: State<'_, AppState>) -> Cmd<String> {
    Ok(state.data_dir.display().to_string())
}

// ---------------------------------------------------------------------------
// Profile, categories, accounts
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_profile(state: State<'_, AppState>) -> Cmd<pf::Profile> {
    state.read(|s| pf::get_profile(&s.db))
}

#[tauri::command]
pub fn set_profile_name(state: State<'_, AppState>, name: String) -> Cmd<()> {
    state.write(|s| pf::set_profile_name(&s.db, &name))
}

#[tauri::command]
pub fn get_overview(state: State<'_, AppState>) -> Cmd<pf::Overview> {
    state.read(|s| pf::overview(&s.db))
}

#[tauri::command]
pub fn get_history(state: State<'_, AppState>) -> Cmd<Vec<pf::Snapshot>> {
    state.read(|s| pf::snapshots(&s.db))
}

#[tauri::command]
pub fn list_categories(state: State<'_, AppState>) -> Cmd<Vec<pf::Category>> {
    state.read(|s| pf::list_categories(&s.db))
}

#[tauri::command]
pub fn add_category(state: State<'_, AppState>, name: String) -> Cmd<pf::Category> {
    state.write(|s| pf::add_category(&s.db, &name))
}

#[tauri::command]
pub fn create_account(state: State<'_, AppState>, input: AccountInput) -> Cmd<i64> {
    state.write(|s| pf::create_account(&s.db, &input, &today()))
}

#[tauri::command]
pub fn update_account(state: State<'_, AppState>, id: i64, input: AccountInput) -> Cmd<()> {
    state.write(|s| pf::update_account(&s.db, id, &input))
}

/// Deleting an account also deletes its transactions, so the PIN is required.
#[tauri::command]
pub async fn delete_account(state: State<'_, AppState>, id: i64, pin: String) -> Cmd<()> {
    state.write(|s| {
        s.vault.verify_pin(&pin, &state.keys)?;
        pf::delete_account(&s.db, id)
    })
}

// ---------------------------------------------------------------------------
// Assets, transactions, positions
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_assets(state: State<'_, AppState>) -> Cmd<Vec<pf::Asset>> {
    state.read(|s| pf::list_assets(&s.db))
}

#[tauri::command]
pub fn upsert_asset(state: State<'_, AppState>, input: AssetInput) -> Cmd<i64> {
    state.write(|s| pf::upsert_asset(&s.db, &input))
}

#[tauri::command]
pub fn add_transaction(state: State<'_, AppState>, input: TransactionInput) -> Cmd<i64> {
    state.write(|s| pf::add_transaction(&s.db, &input))
}

#[tauri::command]
pub fn delete_transaction(state: State<'_, AppState>, id: i64) -> Cmd<()> {
    state.write(|s| pf::delete_transaction(&s.db, id))
}

#[tauri::command]
pub fn list_transactions(state: State<'_, AppState>, account_id: Option<i64>) -> Cmd<Vec<pf::Transaction>> {
    state.read(|s| pf::list_transactions(&s.db, account_id))
}

#[tauri::command]
pub fn get_positions(state: State<'_, AppState>, account_id: Option<i64>) -> Cmd<Vec<pf::Position>> {
    state.read(|s| pf::positions(&s.db, account_id))
}

#[tauri::command]
pub fn set_price(state: State<'_, AppState>, asset_id: i64, price: f64) -> Cmd<()> {
    state.write(|s| pf::set_price(&s.db, asset_id, &today(), price, "manual"))
}

// ---------------------------------------------------------------------------
// Online prices (CoinGecko). Only coin ids leave the computer.
// ---------------------------------------------------------------------------

fn http() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("LexyFolio/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| Error::Invalid("netwerk niet beschikbaar".into()))
}

async fn get_text(url: &str) -> Result<String> {
    let resp = http()?.get(url).send().await.map_err(|_| Error::Invalid("geen verbinding met de koersdienst".into()))?;
    if !resp.status().is_success() {
        return Err(Error::Invalid(format!("koersdienst antwoordde met {}", resp.status().as_u16())));
    }
    resp.text().await.map_err(|_| Error::Invalid("onleesbaar antwoord van de koersdienst".into()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceRefresh {
    updated: usize,
    total: usize,
}

#[tauri::command]
pub async fn refresh_prices(state: State<'_, AppState>) -> Cmd<PriceRefresh> {
    // Collect ids while holding the lock, then release it during the network call.
    let assets = state.read(|s| pf::coingecko_assets(&s.db))?;
    if assets.is_empty() {
        return Ok(PriceRefresh { updated: 0, total: 0 });
    }
    let ids: Vec<String> = assets.iter().map(|(_, id)| id.clone()).collect();
    let body = get_text(&prices::simple_price_url(&ids)?).await?;
    let quotes = prices::parse_simple_price(&body)?;
    let day = today();
    state.write(|s| {
        let mut updated = 0;
        for (asset_id, cg) in &assets {
            if let Some(p) = quotes.get(cg) {
                pf::set_price(&s.db, *asset_id, &day, *p, "coingecko")?;
                updated += 1;
            }
        }
        Ok(PriceRefresh { updated, total: assets.len() })
    })
}

#[tauri::command]
pub async fn search_coins(state: State<'_, AppState>, query: String) -> Cmd<Vec<prices::CoinHit>> {
    state.read(|_| Ok(()))?; // only while unlocked
    let body = get_text(&prices::search_url(&query)?).await?;
    prices::parse_search(&body)
}

// ---------------------------------------------------------------------------
// Preferences
// ---------------------------------------------------------------------------

/// Whether the app may check GitHub for a newer version after unlocking (default: yes).
#[tauri::command]
pub fn get_auto_update(state: State<'_, AppState>) -> Cmd<bool> {
    state.read(|s| pf::get_flag(&s.db, "auto_update_check", true))
}

#[tauri::command]
pub fn set_auto_update(state: State<'_, AppState>, enabled: bool) -> Cmd<()> {
    state.write(|s| pf::set_flag(&s.db, "auto_update_check", enabled))
}
