//! Portfolio domain logic: accounts, assets, transactions, prices and the
//! calculations (positions, average cost, profit/loss, allocation).
//!
//! Version 0.1 treats every amount as being in the user's base currency (EUR).

use std::collections::BTreeMap;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::{Error, Result};

const MAX_NAME: usize = 80;
const MAX_NOTE: usize = 500;

// ---------------------------------------------------------------------------
// Types shared with the UI (camelCase JSON)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub base_currency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInput {
    pub name: String,
    pub kind: String,
    pub color: String,
    pub category_id: Option<i64>,
    pub track_cash: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetInput {
    pub symbol: String,
    pub name: String,
    pub asset_class: String,
    pub coingecko_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub id: i64,
    pub symbol: String,
    pub name: String,
    pub asset_class: String,
    pub coingecko_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionInput {
    pub account_id: i64,
    pub asset_id: Option<i64>,
    pub kind: String,
    #[serde(default)]
    pub quantity: f64,
    #[serde(default)]
    pub price: f64,
    #[serde(default)]
    pub fee: f64,
    #[serde(default)]
    pub amount: f64,
    pub executed_at: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transaction {
    pub id: i64,
    pub account_id: i64,
    pub account_name: String,
    pub asset_id: Option<i64>,
    pub asset_symbol: Option<String>,
    pub asset_name: Option<String>,
    pub kind: String,
    pub quantity: f64,
    pub price: f64,
    pub fee: f64,
    pub amount: f64,
    /// Effect on cash: positive = money in, negative = money out.
    pub cash_effect: f64,
    pub executed_at: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub account_id: i64,
    pub asset_id: i64,
    pub symbol: String,
    pub name: String,
    pub asset_class: String,
    pub quantity: f64,
    pub avg_cost: f64,
    pub invested: f64,
    pub price: Option<f64>,
    pub price_date: Option<String>,
    pub value: f64,
    pub unrealized: f64,
    pub unrealized_pct: f64,
    pub realized: f64,
    pub dividends: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub currency: String,
    pub color: String,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub track_cash: bool,
    pub asset_value: f64,
    pub invested: f64,
    pub unrealized: f64,
    pub unrealized_pct: f64,
    pub cash: f64,
    pub total_value: f64,
    pub positions: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllocationSlice {
    pub key: String,
    pub label: String,
    pub value: f64,
    pub share: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub total_value: f64,
    pub asset_value: f64,
    pub cash: f64,
    pub invested: f64,
    pub unrealized: f64,
    pub unrealized_pct: f64,
    pub realized: f64,
    pub dividends: f64,
    pub missing_prices: usize,
    pub allocation: Vec<AllocationSlice>,
    pub accounts: Vec<AccountSummary>,
}

// ---------------------------------------------------------------------------
// Validation helpers
// ---------------------------------------------------------------------------

const ACCOUNT_KINDS: &[&str] = &["stocks", "crypto", "cash", "collectibles", "other"];
const ASSET_CLASSES: &[&str] = &["stock", "etf", "crypto", "collectible", "commodity", "other"];
const TX_KINDS: &[&str] = &["buy", "sell", "dividend", "deposit", "withdrawal", "fee", "interest"];

fn invalid<T>(msg: &str) -> Result<T> {
    Err(Error::Invalid(msg.to_string()))
}

fn clean_name(s: &str, field: &str) -> Result<String> {
    let t = s.trim();
    if t.is_empty() {
        return invalid(&format!("{field} is verplicht"));
    }
    if t.chars().count() > MAX_NAME {
        return invalid(&format!("{field} is te lang"));
    }
    if t.chars().any(|c| c.is_control()) {
        return invalid(&format!("{field} bevat ongeldige tekens"));
    }
    Ok(t.to_string())
}

fn check_color(c: &str) -> Result<()> {
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit());
    if ok { Ok(()) } else { invalid("ongeldige kleur") }
}

fn check_date(d: &str) -> Result<()> {
    let fmt = time::macros::format_description!("[year]-[month]-[day]");
    time::Date::parse(d, &fmt).map(|_| ()).map_err(|_| Error::Invalid("ongeldige datum (JJJJ-MM-DD)".into()))
}

fn check_num(v: f64, field: &str) -> Result<()> {
    if !v.is_finite() || !(0.0..=1e15).contains(&v) {
        return invalid(&format!("{field} moet een positief getal zijn"));
    }
    Ok(())
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn pct(part: f64, whole: f64) -> f64 {
    if whole.abs() < 1e-9 { 0.0 } else { round2(part / whole * 100.0) }
}

// ---------------------------------------------------------------------------
// Profile & categories
// ---------------------------------------------------------------------------

pub fn get_profile(db: &Database) -> Result<Profile> {
    let get = |k: &str| -> Result<Option<String>> {
        Ok(db.conn().query_row("SELECT value FROM meta WHERE key = ?1", [k], |r| r.get(0)).optional()?)
    };
    Ok(Profile {
        name: get("profile_name")?.unwrap_or_default(),
        base_currency: get("base_currency")?.unwrap_or_else(|| "EUR".into()),
    })
}

pub fn set_profile_name(db: &Database, name: &str) -> Result<()> {
    let name = clean_name(name, "Naam")?;
    db.conn().execute(
        "INSERT INTO meta(key, value) VALUES ('profile_name', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [name],
    )?;
    db.conn().execute("INSERT OR IGNORE INTO meta(key, value) VALUES ('base_currency', 'EUR')", [])?;
    Ok(())
}

/// A simple on/off preference stored in the encrypted database.
pub fn get_flag(db: &Database, key: &str, default: bool) -> Result<bool> {
    let v: Option<String> = db.conn().query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0)).optional()?;
    Ok(v.map(|v| v == "1").unwrap_or(default))
}

pub fn set_flag(db: &Database, key: &str, value: bool) -> Result<()> {
    if !key.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
        return invalid("ongeldige instelling");
    }
    db.conn().execute(
        "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, if value { "1" } else { "0" }],
    )?;
    Ok(())
}

pub fn list_categories(db: &Database) -> Result<Vec<Category>> {
    let mut st = db.conn().prepare("SELECT id, name FROM categories ORDER BY name")?;
    let rows = st.query_map([], |r| Ok(Category { id: r.get(0)?, name: r.get(1)? }))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn add_category(db: &Database, name: &str) -> Result<Category> {
    let name = clean_name(name, "Categorie")?;
    db.conn().execute("INSERT OR IGNORE INTO categories(name) VALUES (?1)", [&name])?;
    let id = db.conn().query_row("SELECT id FROM categories WHERE name = ?1", [&name], |r| r.get(0))?;
    Ok(Category { id, name })
}

// ---------------------------------------------------------------------------
// Accounts
// ---------------------------------------------------------------------------

fn validate_account(a: &AccountInput) -> Result<String> {
    let name = clean_name(&a.name, "Naam")?;
    if !ACCOUNT_KINDS.contains(&a.kind.as_str()) {
        return invalid("onbekend accounttype");
    }
    check_color(&a.color)?;
    Ok(name)
}

pub fn create_account(db: &Database, a: &AccountInput, today: &str) -> Result<i64> {
    let name = validate_account(a)?;
    db.conn().execute(
        "INSERT INTO accounts(name, kind, color, category_id, track_cash, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![name, a.kind, a.color, a.category_id, a.track_cash as i64, today],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn update_account(db: &Database, id: i64, a: &AccountInput) -> Result<()> {
    let name = validate_account(a)?;
    let n = db.conn().execute(
        "UPDATE accounts SET name = ?1, kind = ?2, color = ?3, category_id = ?4, track_cash = ?5 WHERE id = ?6",
        params![name, a.kind, a.color, a.category_id, a.track_cash as i64, id],
    )?;
    if n == 0 { Err(Error::NotFound) } else { Ok(()) }
}

pub fn delete_account(db: &Database, id: i64) -> Result<()> {
    let n = db.conn().execute("DELETE FROM accounts WHERE id = ?1", [id])?;
    if n == 0 { Err(Error::NotFound) } else { Ok(()) }
}

// ---------------------------------------------------------------------------
// Assets & prices
// ---------------------------------------------------------------------------

pub fn upsert_asset(db: &Database, a: &AssetInput) -> Result<i64> {
    let symbol = clean_name(&a.symbol, "Symbool")?.to_uppercase();
    let name = clean_name(&a.name, "Naam")?;
    if !ASSET_CLASSES.contains(&a.asset_class.as_str()) {
        return invalid("onbekende soort belegging");
    }
    let cg = match &a.coingecko_id {
        Some(s) if !s.trim().is_empty() => {
            let s = s.trim().to_lowercase();
            if s.len() > 100 || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') {
                return invalid("ongeldige CoinGecko-id");
            }
            Some(s)
        }
        _ => None,
    };
    db.conn().execute(
        "INSERT INTO assets(symbol, name, asset_class, coingecko_id) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(symbol, asset_class) DO UPDATE SET name = excluded.name,
             coingecko_id = COALESCE(excluded.coingecko_id, assets.coingecko_id)",
        params![symbol, name, a.asset_class, cg],
    )?;
    Ok(db.conn().query_row(
        "SELECT id FROM assets WHERE symbol = ?1 AND asset_class = ?2",
        params![symbol, a.asset_class],
        |r| r.get(0),
    )?)
}

pub fn list_assets(db: &Database) -> Result<Vec<Asset>> {
    let mut st = db.conn().prepare("SELECT id, symbol, name, asset_class, coingecko_id FROM assets ORDER BY name")?;
    let rows = st.query_map([], |r| {
        Ok(Asset { id: r.get(0)?, symbol: r.get(1)?, name: r.get(2)?, asset_class: r.get(3)?, coingecko_id: r.get(4)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn set_price(db: &Database, asset_id: i64, date: &str, price: f64, source: &str) -> Result<()> {
    check_date(date)?;
    check_num(price, "Koers")?;
    db.conn().execute(
        "INSERT INTO prices(asset_id, date, price, source) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(asset_id, date) DO UPDATE SET price = excluded.price, source = excluded.source",
        params![asset_id, date, price, source],
    )?;
    Ok(())
}

/// Crypto assets that are linked to CoinGecko: `(asset_id, coingecko_id)`.
pub fn coingecko_assets(db: &Database) -> Result<Vec<(i64, String)>> {
    let mut st = db.conn().prepare("SELECT id, coingecko_id FROM assets WHERE coingecko_id IS NOT NULL")?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

fn latest_prices(db: &Database) -> Result<BTreeMap<i64, (f64, String)>> {
    let mut st = db.conn().prepare(
        "SELECT p.asset_id, p.price, p.date FROM prices p
         JOIN (SELECT asset_id, MAX(date) d FROM prices GROUP BY asset_id) m
           ON m.asset_id = p.asset_id AND m.d = p.date",
    )?;
    let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, (r.get::<_, f64>(1)?, r.get::<_, String>(2)?))))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

// ---------------------------------------------------------------------------
// Transactions
// ---------------------------------------------------------------------------

fn cash_effect(kind: &str, quantity: f64, price: f64, fee: f64, amount: f64) -> f64 {
    match kind {
        "buy" => -(quantity * price + fee),
        "sell" => quantity * price - fee,
        "dividend" | "deposit" | "interest" => amount,
        "withdrawal" | "fee" => -amount,
        _ => 0.0,
    }
}

pub fn add_transaction(db: &Database, t: &TransactionInput) -> Result<i64> {
    if !TX_KINDS.contains(&t.kind.as_str()) {
        return invalid("onbekend soort transactie");
    }
    check_date(&t.executed_at)?;
    for (v, f) in [(t.quantity, "Aantal"), (t.price, "Prijs"), (t.fee, "Kosten"), (t.amount, "Bedrag")] {
        check_num(v, f)?;
    }
    if t.note.chars().count() > MAX_NOTE {
        return invalid("notitie is te lang");
    }
    let exists: Option<i64> = db.conn().query_row("SELECT id FROM accounts WHERE id = ?1", [t.account_id], |r| r.get(0)).optional()?;
    if exists.is_none() {
        return Err(Error::NotFound);
    }

    let (asset_id, quantity, price, amount) = match t.kind.as_str() {
        "buy" | "sell" => {
            let a = t.asset_id.ok_or_else(|| Error::Invalid("kies een belegging".into()))?;
            if t.quantity <= 0.0 {
                return invalid("aantal moet groter dan 0 zijn");
            }
            if t.kind == "sell" {
                let held = holding(db, t.account_id, a)?;
                if t.quantity > held + 1e-9 {
                    return invalid(&format!("je kunt niet meer verkopen dan je hebt ({held})"));
                }
            }
            (Some(a), t.quantity, t.price, 0.0)
        }
        "dividend" => {
            if t.amount <= 0.0 {
                return invalid("bedrag moet groter dan 0 zijn");
            }
            (t.asset_id, 0.0, 0.0, t.amount)
        }
        _ => {
            if t.amount <= 0.0 {
                return invalid("bedrag moet groter dan 0 zijn");
            }
            (None, 0.0, 0.0, t.amount)
        }
    };

    db.conn().execute(
        "INSERT INTO transactions(account_id, asset_id, kind, quantity, price, fee, amount, executed_at, note)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![t.account_id, asset_id, t.kind, quantity, price, t.fee, amount, t.executed_at, t.note.trim()],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn delete_transaction(db: &Database, id: i64) -> Result<()> {
    let n = db.conn().execute("DELETE FROM transactions WHERE id = ?1", [id])?;
    if n == 0 { Err(Error::NotFound) } else { Ok(()) }
}

fn holding(db: &Database, account_id: i64, asset_id: i64) -> Result<f64> {
    Ok(db.conn().query_row(
        "SELECT COALESCE(SUM(CASE kind WHEN 'buy' THEN quantity WHEN 'sell' THEN -quantity ELSE 0 END), 0)
         FROM transactions WHERE account_id = ?1 AND asset_id = ?2",
        params![account_id, asset_id],
        |r| r.get(0),
    )?)
}

pub fn list_transactions(db: &Database, account_id: Option<i64>) -> Result<Vec<Transaction>> {
    let mut st = db.conn().prepare(
        "SELECT t.id, t.account_id, a.name, t.asset_id, s.symbol, s.name, t.kind, t.quantity, t.price, t.fee, t.amount, t.executed_at, t.note
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id
         LEFT JOIN assets s ON s.id = t.asset_id
         WHERE (?1 IS NULL OR t.account_id = ?1)
         ORDER BY t.executed_at DESC, t.id DESC",
    )?;
    let rows = st.query_map([account_id], |r| {
        let kind: String = r.get(6)?;
        let (q, p, f, a): (f64, f64, f64, f64) = (r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?);
        Ok(Transaction {
            id: r.get(0)?,
            account_id: r.get(1)?,
            account_name: r.get(2)?,
            asset_id: r.get(3)?,
            asset_symbol: r.get(4)?,
            asset_name: r.get(5)?,
            cash_effect: round2(cash_effect(&kind, q, p, f, a)),
            kind,
            quantity: q,
            price: p,
            fee: f,
            amount: a,
            executed_at: r.get(11)?,
            note: r.get(12)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

// ---------------------------------------------------------------------------
// Calculations
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Lot {
    quantity: f64,
    cost: f64,
    realized: f64,
    dividends: f64,
}

/// Replay all transactions in date order using the average-cost method.
/// Returns per-account cash and per-(account, asset) lots.
type CashByAccount = BTreeMap<i64, f64>;
type Lots = BTreeMap<(i64, i64), Lot>;

fn replay(db: &Database) -> Result<(CashByAccount, Lots)> {
    let mut cash: BTreeMap<i64, f64> = BTreeMap::new();
    let mut lots: BTreeMap<(i64, i64), Lot> = BTreeMap::new();
    let mut st = db.conn().prepare(
        "SELECT account_id, asset_id, kind, quantity, price, fee, amount FROM transactions ORDER BY executed_at, id",
    )?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let (acc, asset, kind): (i64, Option<i64>, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        let (q, p, f, a): (f64, f64, f64, f64) = (r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?);
        *cash.entry(acc).or_default() += cash_effect(&kind, q, p, f, a);
        if let Some(asset) = asset {
            let lot = lots.entry((acc, asset)).or_default();
            match kind.as_str() {
                "buy" => {
                    lot.quantity += q;
                    lot.cost += q * p + f;
                }
                "sell" if lot.quantity > 0.0 => {
                    let avg = lot.cost / lot.quantity;
                    let q = q.min(lot.quantity);
                    lot.realized += q * p - f - avg * q;
                    lot.cost -= avg * q;
                    lot.quantity -= q;
                    if lot.quantity < 1e-12 {
                        lot.quantity = 0.0;
                        lot.cost = 0.0;
                    }
                }
                "dividend" => lot.dividends += a,
                _ => {}
            }
        }
    }
    Ok((cash, lots))
}

pub fn positions(db: &Database, account_id: Option<i64>) -> Result<Vec<Position>> {
    let (_, lots) = replay(db)?;
    let prices = latest_prices(db)?;
    let assets: BTreeMap<i64, Asset> = list_assets(db)?.into_iter().map(|a| (a.id, a)).collect();
    let mut out = Vec::new();
    for ((acc, asset_id), lot) in lots {
        if account_id.is_some_and(|id| id != acc) || (lot.quantity <= 0.0 && lot.realized == 0.0 && lot.dividends == 0.0) {
            continue;
        }
        let Some(a) = assets.get(&asset_id) else { continue };
        let avg = if lot.quantity > 0.0 { lot.cost / lot.quantity } else { 0.0 };
        let price = prices.get(&asset_id).map(|(p, _)| *p);
        // Without a known price, value the position at cost so totals stay sensible.
        let value = lot.quantity * price.unwrap_or(avg);
        out.push(Position {
            account_id: acc,
            asset_id,
            symbol: a.symbol.clone(),
            name: a.name.clone(),
            asset_class: a.asset_class.clone(),
            quantity: lot.quantity,
            avg_cost: avg,
            invested: round2(lot.cost),
            price,
            price_date: prices.get(&asset_id).map(|(_, d)| d.clone()),
            value: round2(value),
            unrealized: round2(value - lot.cost),
            unrealized_pct: pct(value - lot.cost, lot.cost),
            realized: round2(lot.realized),
            dividends: round2(lot.dividends),
        });
    }
    out.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out)
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "stocks" => "Aandelen & ETF's",
        "crypto" => "Crypto",
        "cash" => "Cash",
        "collectibles" => "Verzamelobjecten",
        _ => "Overig",
    }
}

pub fn overview(db: &Database) -> Result<Overview> {
    let (cash_by_acc, _) = replay(db)?;
    let positions = positions(db, None)?;

    let mut st = db.conn().prepare(
        "SELECT a.id, a.name, a.kind, a.currency, a.color, a.category_id, c.name, a.track_cash
         FROM accounts a LEFT JOIN categories c ON c.id = a.category_id
         WHERE a.archived = 0 ORDER BY a.name",
    )?;
    let mut accounts: Vec<AccountSummary> = st
        .query_map([], |r| {
            Ok(AccountSummary {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                currency: r.get(3)?,
                color: r.get(4)?,
                category_id: r.get(5)?,
                category_name: r.get(6)?,
                track_cash: r.get::<_, i64>(7)? != 0,
                ..Default::default()
            })
        })?
        .collect::<std::result::Result<_, _>>()?;

    let mut ov = Overview::default();
    let mut by_kind: BTreeMap<String, f64> = BTreeMap::new();

    for acc in &mut accounts {
        for p in positions.iter().filter(|p| p.account_id == acc.id) {
            acc.asset_value += p.value;
            acc.invested += p.invested;
            acc.positions += usize::from(p.quantity > 0.0);
            ov.realized += p.realized;
            ov.dividends += p.dividends;
            if p.price.is_none() && p.quantity > 0.0 {
                ov.missing_prices += 1;
            }
        }
        // A "cash" account always tracks cash; other accounts only when enabled.
        if acc.track_cash || acc.kind == "cash" {
            acc.cash = round2(*cash_by_acc.get(&acc.id).unwrap_or(&0.0));
        }
        acc.asset_value = round2(acc.asset_value);
        acc.invested = round2(acc.invested);
        acc.unrealized = round2(acc.asset_value - acc.invested);
        acc.unrealized_pct = pct(acc.unrealized, acc.invested);
        acc.total_value = round2(acc.asset_value + acc.cash);

        *by_kind.entry(acc.kind.clone()).or_default() += acc.asset_value;
        if acc.cash != 0.0 {
            *by_kind.entry("cash".into()).or_default() += acc.cash;
        }
        ov.asset_value += acc.asset_value;
        ov.cash += acc.cash;
        ov.invested += acc.invested;
    }

    ov.asset_value = round2(ov.asset_value);
    ov.cash = round2(ov.cash);
    ov.invested = round2(ov.invested);
    ov.total_value = round2(ov.asset_value + ov.cash);
    ov.unrealized = round2(ov.asset_value - ov.invested);
    ov.unrealized_pct = pct(ov.unrealized, ov.invested);
    ov.realized = round2(ov.realized);
    ov.dividends = round2(ov.dividends);

    let positive_total: f64 = by_kind.values().filter(|v| **v > 0.0).sum();
    ov.allocation = by_kind
        .into_iter()
        .filter(|(_, v)| *v > 0.0)
        .map(|(k, v)| AllocationSlice { label: kind_label(&k).into(), share: (v / positive_total * 1000.0).round() / 10.0, value: round2(v), key: k })
        .collect();
    ov.allocation.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal));
    ov.accounts = accounts;
    Ok(ov)
}

// ---------------------------------------------------------------------------
// History
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub date: String,
    pub total_value: f64,
    pub invested: f64,
    pub cash: f64,
}

/// Store (or update) today's totals. Called whenever data changes or the vault is opened.
pub fn record_snapshot(db: &Database, date: &str) -> Result<()> {
    check_date(date)?;
    let ov = overview(db)?;
    if ov.accounts.is_empty() {
        return Ok(());
    }
    db.conn().execute(
        "INSERT INTO snapshots(date, total_value, invested, cash) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(date) DO UPDATE SET total_value = excluded.total_value, invested = excluded.invested, cash = excluded.cash",
        params![date, ov.total_value, ov.invested, ov.cash],
    )?;
    Ok(())
}

/// All snapshots, oldest first.
pub fn snapshots(db: &Database) -> Result<Vec<Snapshot>> {
    let mut st = db.conn().prepare("SELECT date, total_value, invested, cash FROM snapshots ORDER BY date")?;
    let rows = st.query_map([], |r| Ok(Snapshot { date: r.get(0)?, total_value: r.get(1)?, invested: r.get(2)?, cash: r.get(3)? }))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_default_and_persist() {
        let db = Database::new_empty().unwrap();
        assert!(get_flag(&db, "auto_update_check", true).unwrap());
        set_flag(&db, "auto_update_check", false).unwrap();
        assert!(!get_flag(&db, "auto_update_check", true).unwrap());
        assert!(set_flag(&db, "Bad Key", true).is_err());
    }

    #[test]
    fn snapshots_are_one_per_day() {
        let db = Database::new_empty().unwrap();
        record_snapshot(&db, "2026-01-01").unwrap();
        assert!(snapshots(&db).unwrap().is_empty(), "no snapshot without accounts");
        let a = acc(&db, "cash", true);
        tx(&db, a, None, "deposit", 0.0, 0.0, 0.0, 100.0, "2026-01-01").unwrap();
        record_snapshot(&db, "2026-01-01").unwrap();
        tx(&db, a, None, "deposit", 0.0, 0.0, 0.0, 50.0, "2026-01-01").unwrap();
        record_snapshot(&db, "2026-01-01").unwrap();
        record_snapshot(&db, "2026-01-02").unwrap();
        let s = snapshots(&db).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].total_value, 150.0);
    }

    fn acc(db: &Database, kind: &str, track_cash: bool) -> i64 {
        create_account(
            db,
            &AccountInput { name: "Broker".into(), kind: kind.into(), color: "#112233".into(), category_id: None, track_cash },
            "2026-01-01",
        )
        .unwrap()
    }

    fn asset(db: &Database, sym: &str) -> i64 {
        upsert_asset(db, &AssetInput { symbol: sym.into(), name: sym.into(), asset_class: "stock".into(), coingecko_id: None }).unwrap()
    }

    #[allow(clippy::too_many_arguments)]
    fn tx(db: &Database, account_id: i64, asset_id: Option<i64>, kind: &str, q: f64, p: f64, fee: f64, amount: f64, d: &str) -> Result<i64> {
        add_transaction(
            db,
            &TransactionInput { account_id, asset_id, kind: kind.into(), quantity: q, price: p, fee, amount, executed_at: d.into(), note: String::new() },
        )
    }

    #[test]
    fn average_cost_and_realized_profit() {
        let db = Database::new_empty().unwrap();
        let a = acc(&db, "stocks", true);
        let s = asset(&db, "ABC");
        tx(&db, a, None, "deposit", 0.0, 0.0, 0.0, 5000.0, "2026-01-01").unwrap();
        tx(&db, a, Some(s), "buy", 10.0, 100.0, 0.0, 0.0, "2026-01-02").unwrap();
        tx(&db, a, Some(s), "buy", 10.0, 200.0, 0.0, 0.0, "2026-01-03").unwrap();
        tx(&db, a, Some(s), "sell", 5.0, 300.0, 0.0, 0.0, "2026-01-04").unwrap();
        set_price(&db, s, "2026-01-05", 250.0, "manual").unwrap();

        let p = &positions(&db, Some(a)).unwrap()[0];
        assert_eq!(p.quantity, 15.0);
        assert!((p.avg_cost - 150.0).abs() < 1e-9);
        assert_eq!(p.invested, 2250.0);
        assert_eq!(p.realized, 750.0); // 5 * (300 - 150)
        assert_eq!(p.value, 3750.0);
        assert_eq!(p.unrealized, 1500.0);

        let ov = overview(&db).unwrap();
        // cash: 5000 - 1000 - 2000 + 1500 = 3500
        assert_eq!(ov.cash, 3500.0);
        assert_eq!(ov.total_value, 7250.0);
        assert_eq!(ov.unrealized_pct, 66.67);
    }

    #[test]
    fn fees_are_part_of_cost() {
        let db = Database::new_empty().unwrap();
        let a = acc(&db, "crypto", false);
        let s = asset(&db, "BTC");
        tx(&db, a, Some(s), "buy", 1.0, 100.0, 2.0, 0.0, "2026-01-02").unwrap();
        let p = &positions(&db, None).unwrap()[0];
        assert_eq!(p.invested, 102.0);
        assert_eq!(overview(&db).unwrap().cash, 0.0, "cash is not tracked for this account");
    }

    #[test]
    fn cannot_sell_more_than_held() {
        let db = Database::new_empty().unwrap();
        let a = acc(&db, "stocks", false);
        let s = asset(&db, "ABC");
        tx(&db, a, Some(s), "buy", 1.0, 10.0, 0.0, 0.0, "2026-01-02").unwrap();
        assert!(tx(&db, a, Some(s), "sell", 2.0, 10.0, 0.0, 0.0, "2026-01-03").is_err());
    }

    #[test]
    fn rejects_bad_input() {
        let db = Database::new_empty().unwrap();
        let a = acc(&db, "stocks", false);
        assert!(tx(&db, a, None, "deposit", 0.0, 0.0, 0.0, -5.0, "2026-01-01").is_err());
        assert!(tx(&db, a, None, "deposit", 0.0, 0.0, 0.0, f64::NAN, "2026-01-01").is_err());
        assert!(tx(&db, a, None, "deposit", 0.0, 0.0, 0.0, 5.0, "01-01-2026").is_err());
        assert!(tx(&db, a, None, "steal", 0.0, 0.0, 0.0, 5.0, "2026-01-01").is_err());
        assert!(tx(&db, 999, None, "deposit", 0.0, 0.0, 0.0, 5.0, "2026-01-01").is_err());
        assert!(create_account(&db, &AccountInput { name: " ".into(), kind: "stocks".into(), color: "#000000".into(), category_id: None, track_cash: false }, "2026-01-01").is_err());
        assert!(create_account(&db, &AccountInput { name: "x".into(), kind: "stocks".into(), color: "red".into(), category_id: None, track_cash: false }, "2026-01-01").is_err());
    }

    #[test]
    fn missing_price_falls_back_to_cost() {
        let db = Database::new_empty().unwrap();
        let a = acc(&db, "collectibles", false);
        let s = upsert_asset(&db, &AssetInput { symbol: "ROLEX".into(), name: "Horloge".into(), asset_class: "collectible".into(), coingecko_id: None }).unwrap();
        tx(&db, a, Some(s), "buy", 1.0, 8000.0, 0.0, 0.0, "2026-01-02").unwrap();
        let ov = overview(&db).unwrap();
        assert_eq!(ov.total_value, 8000.0);
        assert_eq!(ov.missing_prices, 1);
        assert_eq!(ov.allocation[0].label, "Verzamelobjecten");
    }

    #[test]
    fn deleting_account_removes_its_transactions() {
        let db = Database::new_empty().unwrap();
        let a = acc(&db, "cash", true);
        tx(&db, a, None, "deposit", 0.0, 0.0, 0.0, 100.0, "2026-01-01").unwrap();
        delete_account(&db, a).unwrap();
        assert!(list_transactions(&db, None).unwrap().is_empty());
    }
}
