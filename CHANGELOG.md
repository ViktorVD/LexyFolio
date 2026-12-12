# Changelog

All notable changes to LexyFolio are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-12

### Added
- Encrypted vault (XChaCha20-Poly1305, Argon2id) with PIN, Windows DPAPI device key and recovery code
- Onboarding, unlock, recovery with a new PIN, restore from backup
- Accounts with type, colour, category and optional cash tracking
- Transactions: buy, sell, dividend, deposit, withdrawal, interest, fees
- Positions with average cost, unrealised and realised profit/loss
- Overview with net worth, allocation donut and per-account results
- Net worth history chart (one point per day, schema v2)
- Crypto prices via CoinGecko; manual prices for stocks and collectables
- Daily encrypted backups (30 days), manual backup export, PIN change
- Auto-lock after 10 minutes of inactivity
- Signed automatic updates via GitHub Releases, with an in-app banner, a check in Settings and an off switch
- CI: core tests, clippy, frontend tests, secret scanning, Windows installer build
