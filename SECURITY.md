# Security

LexyFolio stores personal financial data, so security is a core feature, not an add-on.
This document explains the design and how to report a problem.

## Reporting a vulnerability

Please **do not open a public issue** for security problems.
Use GitHub's private reporting instead: *Security → Report a vulnerability* on this repository.
You will get a reply within a week.

## Design

### Data at rest

| What | How |
| --- | --- |
| Database | SQLite, kept **in memory only**. Serialized and encrypted before it touches the disk. |
| Encryption | XChaCha20-Poly1305 (authenticated encryption, random 192-bit nonce per save). |
| File header | Authenticated as associated data: any modification is detected. |
| Writes | Atomic (temp file → flush → rename), so a crash never leaves a half-written vault. |
| Backups | Daily encrypted copies (last 30 days). Exported backups stay encrypted. |

### Keys

```
data key (random 256-bit) ──encrypts──▶ database
   ▲                          ▲
   │ wrapped by               │ wrapped by
PIN key                       recovery key
= HKDF-SHA256(                = Argon2id(recovery code)
    Argon2id(PIN) ‖ device key)
```

* **Argon2id** (64 MiB, 3 passes) makes every PIN guess slow.
* **Device key**: a random key protected by Windows DPAPI for the current Windows user.
  A stolen vault file is useless on its own: an attacker also needs the user's Windows account,
  so the PIN cannot be brute-forced offline.
* **Recovery code**: 160 random bits, shown once, never stored. It unlocks the vault on any computer
  (e.g. after restoring a backup) and then binds it to the new device with a new PIN.
* Secrets are wiped from memory after use (`zeroize`).

### Brute-force protection

After 5 wrong attempts the app waits 30 s, doubling up to 1 hour between attempts.

### The application

* Built with [Tauri 2](https://tauri.app): a small Rust core and the system WebView2. No Node.js runtime and no Electron.
* The web view has **no** file system, shell or network access. Everything goes through a small set of
  Rust commands that validate their input.
* Strict Content Security Policy: no remote scripts, styles, fonts or frames. All assets are bundled.
* Network access is limited to price lookups (`api.coingecko.com`), HTTPS only, no redirects.
  Only coin identifiers (e.g. `bitcoin`) are sent, never amounts or holdings.
* Auto-lock after 10 minutes of inactivity (enforced in the UI **and** in the Rust core).
* Deleting an account requires the PIN.

### Updates

* Releases are signed in CI with a private key stored only in GitHub Secrets (and an offline backup).
* The app embeds the public key and installs **only** updates with a valid signature.
* `requireSignedVersion` is on: the signed version must match the announced one, so an attacker
  cannot replay an older, vulnerable release as a "new" update.
* Users can turn off automatic update checks in *Settings*.
* Key rotation and recovery are described in [docs/UPDATES.md](docs/UPDATES.md).

### Repository hygiene

* `.gitignore` blocks vault files, backups, keys, `.env` files and bank/broker exports (PDF, CSV, XLS).
* GitHub secret scanning and push protection are switched on in the repository settings.
* CI runs `gitleaks` on every push.
* Dependabot keeps Rust, npm and GitHub Actions dependencies up to date.

## Out of scope

LexyFolio cannot protect against malware already running as the same Windows user
(e.g. a keylogger), or against someone using an unlocked computer. Keep Windows up to date
and lock your computer when you leave it.
