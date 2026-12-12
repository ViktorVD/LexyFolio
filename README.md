<div align="center">

<img src="assets/icon-source.png" width="96" alt="LexyFolio logo" />

# LexyFolio

**A private, local-first portfolio tracker for stocks, crypto, cash and collectables.**
Encrypted on your own computer. No account, no cloud, no tracking.

[![CI](https://github.com/ViktorVD/LexyFolio/actions/workflows/ci.yml/badge.svg)](https://github.com/ViktorVD/LexyFolio/actions/workflows/ci.yml)
![Platform](https://img.shields.io/badge/platform-Windows-blue)
![License](https://img.shields.io/badge/license-MIT-green)

**[⬇ Download for Windows](https://github.com/ViktorVD/LexyFolio/releases/latest)**

<img src="docs/images/overview.png" width="820" alt="LexyFolio overview screen" />

</div>

---

## Why

Most portfolio trackers want your data on their servers. LexyFolio gives you one clear overview of
everything you own **without** handing your financial life to a web service. Everything is stored
in a single encrypted file on your own PC.

## Features (v0.1)

- **Accounts** for brokers, crypto exchanges, savings accounts and collections, with colours and categories
- **Transactions**: buy, sell, dividend, deposit, withdrawal, interest and fees
- **Automatic calculations**: average cost, invested amount, unrealised and realised profit/loss, cash balance
- **Overview**: total net worth, history chart, allocation donut and per-account performance
- **Crypto prices** from CoinGecko (only the coin name is sent, never amounts), manual prices for everything else
- **Collectables** (watches, art, LEGO, wine…) valued manually
- **Security**: encrypted vault, PIN plus device key, recovery code, auto-lock, daily encrypted backups
- **Signed automatic updates** via GitHub Releases
- Large text and simple Dutch wording, designed for non-technical users

## Security at a glance

| | |
| --- | --- |
| Encryption | XChaCha20-Poly1305, Argon2id key derivation |
| Device binding | Random device key protected by Windows DPAPI: a copied vault file cannot be brute-forced |
| Recovery | 160-bit recovery code, shown once |
| App sandbox | No file system, shell or network access from the web view; strict CSP; no remote assets |
| Updates | Signed (minisign/Ed25519); downgrade attacks rejected |

Full details and the threat model: **[SECURITY.md](SECURITY.md)**.

## Tech stack

| Layer | Technology |
| --- | --- |
| Desktop shell | [Tauri 2](https://tauri.app) (Rust + system WebView2) |
| Core logic | Rust crate `lexyfolio-core`: crypto, storage, portfolio maths. UI-independent and fully unit-tested |
| Storage | In-memory SQLite (`rusqlite`), serialized and encrypted on save |
| UI | React 19, TypeScript, Tailwind CSS 4, Vite |
| CI/CD | GitHub Actions: tests, clippy, secret scan, Windows installer build |

See **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)** for how the pieces fit together.

## Install

1. Download `LexyFolio_x.y.z_x64-setup.exe` from the [latest release](https://github.com/ViktorVD/LexyFolio/releases/latest) and run it. No administrator rights needed.
2. Windows may show *"Windows protected your PC"* because the installer is not code-signed with a paid certificate. Click **More info → Run anyway**.
3. Choose a PIN and **write down your recovery code**.

**Updates are automatic and signed.** When a new version is released, LexyFolio offers to update
itself. It only installs updates carrying a valid signature from the project's private key, so a
compromised download location cannot push malicious code. Your data is kept across updates.

Full guide (Dutch): **[docs/UPDATES.md](docs/UPDATES.md)**.

## Development

Requirements: [Node.js 22+](https://nodejs.org), [Rust](https://rustup.rs) and the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS.

```bash
npm install
npm run tauri dev        # run the app with hot reload
npm test                 # frontend unit tests
cd src-tauri && cargo test -p lexyfolio-core   # core tests (crypto, vault, maths)
npm run tauri build      # build the installer
```

## Roadmap

- [ ] v0.2: multi-currency, stock/ETF prices, CSV import from brokers
- [ ] v0.3: trading journal (trades, win rate, profit calendar)
- [ ] v0.4: read-only exchange sync (OKX, Bitvavo)
- [ ] v0.5: end-to-end encrypted sync with an iPhone web app

## Legal

- [Privacy policy](PRIVACY.md): LexyFolio collects nothing.
- [Terms of use](TERMS.md): not financial advice.
- Licensed under the [MIT License](LICENSE).

---

<sub>🇧🇪 **Nederlands:** LexyFolio is een gratis, privé overzicht van je beleggingen, crypto, spaargeld en
verzamelobjecten. Alles blijft versleuteld op je eigen computer. Geen account, geen cloud.</sub>
