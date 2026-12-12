# Architecture

```
┌──────────────────────────── LexyFolio.exe ────────────────────────────┐
│                                                                        │
│  WebView2 (React + TypeScript UI)                                      │
│    src/App.tsx, src/screens/*, src/components/*                        │
│    no file system, no shell, no network: only `invoke()` ─────┐        │
│                                                               ▼        │
│  Tauri layer (src-tauri/src)                                           │
│    commands.rs   validated commands the UI may call                    │
│    state.rs      unlocked session + 10-minute auto-lock                │
│    device_key.rs device key protected by Windows DPAPI                 │
│                         │                                              │
│                         ▼                                              │
│  lexyfolio-core (src-tauri/core): no Tauri, fully unit-tested         │
│    crypto.rs     Argon2id, HKDF, XChaCha20-Poly1305, zeroizing keys    │
│    vault.rs      encrypted file format, key wrapping, backups,         │
│                  brute-force throttling                                │
│    db.rs         in-memory SQLite + schema migrations                  │
│    portfolio.rs  accounts, transactions, average-cost maths, overview  │
│    prices.rs     CoinGecko URL building + response parsing             │
└────────────────────────────────────────────────────────────────────────┘
            │ encrypted bytes only                 │ coin ids only (HTTPS)
            ▼                                      ▼
   %APPDATA%\com.lexyfolio.app\            api.coingecko.com
     vault.lxf
     device-<id>.key  (DPAPI)
     backups\lexyfolio-YYYY-MM-DD.lxf
```

## Life of a change

1. The user saves a transaction in the UI → `invoke("add_transaction", {...})`.
2. `commands.rs` takes the session lock (fails with *locked* if the vault is closed or idle for 10 minutes).
3. `portfolio::add_transaction` validates every field (known kind, finite non-negative numbers,
   ISO date, cannot sell more than you hold) and writes to the in-memory SQLite database.
4. `Session::persist` serializes the database, encrypts it with the data key and writes
   `vault.lxf` atomically.

## Why these choices

| Decision | Reason |
| --- | --- |
| Tauri instead of Electron | ~10 MB installer instead of ~150 MB; Rust backend; fine-grained permissions |
| Separate `core` crate | Security-critical code can be tested on any OS without a GUI; keeps the Tauri layer thin |
| In-memory SQLite + whole-file encryption | Real SQL queries, while plaintext never touches the disk. Data is small (a few MB), so re-encrypting on every save is instant |
| DPAPI device key | A stolen vault file cannot be brute-forced offline, even with a short PIN |
| Average-cost method | Matches how most European brokers report the cost basis |
| Plain SVG donut | No chart library, nothing loaded from the internet, tiny bundle |

## Data model (schema v2)

```
categories (id, name)
accounts   (id, name, kind, currency, color, category_id → categories, track_cash, created_at, archived)
assets     (id, symbol, name, asset_class, currency, coingecko_id)
transactions (id, account_id → accounts, asset_id → assets, kind, quantity, price, fee, amount, executed_at, note)
prices     (asset_id → assets, date, price, source)
meta       (key, value)  -- profile name, base currency
snapshots  (date, total_value, invested, cash)  -- v2: one row per day for the history chart
```

Positions are never stored. They are recomputed from the transactions, so the numbers can never drift.
