//! Helpers for the public CoinGecko API. The HTTP request itself is made by the
//! app layer; this module only builds URLs and parses responses so it can be
//! unit-tested without network access.
//!
//! Only coin identifiers (e.g. `bitcoin`) are ever sent. Never amounts or holdings.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub const COINGECKO_HOST: &str = "api.coingecko.com";

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 100 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

/// URL for current EUR prices of the given CoinGecko ids.
pub fn simple_price_url(ids: &[String]) -> Result<String> {
    if ids.is_empty() || ids.len() > 250 || !ids.iter().all(|i| valid_id(i)) {
        return Err(Error::Invalid("ongeldige munt-id".into()));
    }
    Ok(format!("https://{COINGECKO_HOST}/api/v3/simple/price?ids={}&vs_currencies=eur", ids.join(",")))
}

/// Parse `{"bitcoin":{"eur":12345.6}, ...}`.
pub fn parse_simple_price(body: &str) -> Result<BTreeMap<String, f64>> {
    let raw: BTreeMap<String, BTreeMap<String, f64>> = serde_json::from_str(body)?;
    Ok(raw
        .into_iter()
        .filter_map(|(id, m)| m.get("eur").copied().filter(|p| p.is_finite() && *p >= 0.0).map(|p| (id, p)))
        .collect())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoinHit {
    pub id: String,
    pub symbol: String,
    pub name: String,
}

pub fn search_url(query: &str) -> Result<String> {
    let q = query.trim();
    if q.is_empty() || q.len() > 50 || !q.chars().all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '.') {
        return Err(Error::Invalid("ongeldige zoekterm".into()));
    }
    let encoded: String = q
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b == b'-' || b == b'.' { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    Ok(format!("https://{COINGECKO_HOST}/api/v3/search?query={encoded}"))
}

pub fn parse_search(body: &str) -> Result<Vec<CoinHit>> {
    #[derive(Deserialize)]
    struct Resp {
        coins: Vec<CoinHit>,
    }
    let r: Resp = serde_json::from_str(body)?;
    Ok(r.coins.into_iter().filter(|c| valid_id(&c.id)).take(10).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_parses() {
        let url = simple_price_url(&["bitcoin".into(), "ethereum".into()]).unwrap();
        assert!(url.ends_with("ids=bitcoin,ethereum&vs_currencies=eur"));
        let p = parse_simple_price(r#"{"bitcoin":{"eur":50000.5},"bad":{"usd":1}}"#).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p["bitcoin"], 50000.5);
    }

    #[test]
    fn rejects_injection() {
        assert!(simple_price_url(&["bitcoin&x=1".into()]).is_err());
        assert!(search_url("a/../b").is_err());
        assert_eq!(search_url("shiba inu").unwrap(), "https://api.coingecko.com/api/v3/search?query=shiba%20inu");
    }

    #[test]
    fn parses_search() {
        let hits = parse_search(r#"{"coins":[{"id":"bitcoin","symbol":"BTC","name":"Bitcoin","extra":1}]}"#).unwrap();
        assert_eq!(hits[0].id, "bitcoin");
    }
}
