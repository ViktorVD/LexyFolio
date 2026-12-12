//! The encrypted vault file.
//!
//! ## Key hierarchy
//!
//! ```text
//!   data key (DK, random 256-bit)  ──encrypts──▶  database
//!      ▲                    ▲
//!      │ wrapped by         │ wrapped by
//!   PIN key                 recovery key
//!   = HKDF( Argon2id(PIN, salt) ‖ device key )     = Argon2id(recovery code, salt2)
//! ```
//!
//! * The **device key** is random and lives in the operating system's credential
//!   store (Windows Credential Manager). A copied vault file alone is therefore
//!   useless: the PIN cannot be brute-forced without also stealing the user's
//!   Windows credentials.
//! * The **recovery code** (160 random bits) unlocks the vault on any computer,
//!   e.g. after restoring a backup on a new PC.
//!
//! ## File layout
//!
//! ```text
//! "LXFV" | version: u8 | header_len: u32 LE | header (JSON) | nonce (24) | ciphertext
//! ```
//! Everything before the nonce is passed as associated data, so the header
//! cannot be modified without detection.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use data_encoding::{BASE32_NOPAD, BASE64, HEXLOWER};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::crypto::{self, KdfParams, SecretKey, SALT_LEN};
use crate::error::{Error, Result};

const MAGIC: &[u8; 4] = b"LXFV";
const FORMAT_VERSION: u8 = 1;
const MAX_HEADER_LEN: usize = 64 * 1024;
pub const VAULT_FILE: &str = "vault.lxf";
const ATTEMPTS_FILE: &str = "attempts.json";
const BACKUP_DIR: &str = "backups";
const BACKUP_KEEP: usize = 30;
pub const MIN_PIN_LEN: usize = 6;
const MAX_PIN_LEN: usize = 128;
const RECOVERY_BYTES: usize = 20;

/// Where the per-device key is kept. On Windows this is the Credential Manager;
/// tests use an in-memory map.
pub trait DeviceKeyStore: Send + Sync {
    fn get(&self, vault_id: &str) -> Result<Option<SecretKey>>;
    fn set(&self, vault_id: &str, key: &SecretKey) -> Result<()>;
    fn delete(&self, vault_id: &str) -> Result<()>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Wrapped {
    salt: String,
    nonce: String,
    ct: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Header {
    vault_id: String,
    kdf: KdfParams,
    pin: Wrapped,
    recovery: Wrapped,
    created_at: u64,
}

/// An unlocked vault: knows where it lives and holds the data key in memory.
pub struct Vault {
    dir: PathBuf,
    header: Header,
    dk: SecretKey,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault").field("dir", &self.dir).field("vault_id", &self.header.vault_id).finish()
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn b64(b: &[u8]) -> String {
    BASE64.encode(b)
}

fn unb64(s: &str) -> Result<Vec<u8>> {
    BASE64.decode(s.as_bytes()).map_err(|_| Error::Corrupt("base64"))
}

fn validate_pin(pin: &str) -> Result<()> {
    let n = pin.chars().count();
    if n < MIN_PIN_LEN {
        return Err(Error::Invalid(format!("de pincode moet minstens {MIN_PIN_LEN} tekens lang zijn")));
    }
    if n > MAX_PIN_LEN {
        return Err(Error::Invalid("de pincode is te lang".into()));
    }
    Ok(())
}

/// Format 20 random bytes as `ABCD-EFGH-…` (8 groups of 4, base32).
fn format_recovery(bytes: &[u8]) -> String {
    let s = BASE32_NOPAD.encode(bytes);
    s.as_bytes().chunks(4).map(|c| std::str::from_utf8(c).unwrap_or("")).collect::<Vec<_>>().join("-")
}

/// Accepts the code with or without dashes/spaces, any case, and fixes
/// common look-alikes (0→O, 1→I, 8→B) that are not in the base32 alphabet.
fn normalize_recovery(code: &str) -> Zeroizing<String> {
    Zeroizing::new(
        code.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| match c.to_ascii_uppercase() {
                '0' => 'O',
                '1' => 'I',
                '8' => 'B',
                o => o,
            })
            .collect(),
    )
}

fn wrap_aad(kind: &str, vault_id: &str) -> Vec<u8> {
    format!("lexyfolio/wrap/{kind}/{vault_id}").into_bytes()
}

fn pin_key(pin: &str, salt: &[u8], kdf: KdfParams, device: &SecretKey) -> Result<SecretKey> {
    let stretched = crypto::argon2id(pin.as_bytes(), salt, kdf)?;
    crypto::hkdf(&[stretched.as_bytes(), device.as_bytes()], b"lexyfolio/pin-key/v1")
}

fn recovery_key(code: &str, salt: &[u8], kdf: KdfParams) -> Result<SecretKey> {
    let norm = normalize_recovery(code);
    let raw = Zeroizing::new(BASE32_NOPAD.decode(norm.as_bytes()).map_err(|_| Error::WrongKey)?);
    if raw.len() != RECOVERY_BYTES {
        return Err(Error::WrongKey);
    }
    crypto::argon2id(&raw, salt, kdf)
}

fn wrap(kek: &SecretKey, dk: &SecretKey, salt: &[u8], aad: &[u8]) -> Result<Wrapped> {
    let (nonce, ct) = crypto::seal(kek, dk.as_bytes(), aad)?;
    Ok(Wrapped { salt: b64(salt), nonce: b64(&nonce), ct: b64(&ct) })
}

fn unwrap(kek: &SecretKey, w: &Wrapped, aad: &[u8]) -> Result<SecretKey> {
    let pt = Zeroizing::new(crypto::open(kek, &unb64(&w.nonce)?, &unb64(&w.ct)?, aad)?);
    SecretKey::try_from_slice(&pt)
}

// ---------------------------------------------------------------------------
// File encoding
// ---------------------------------------------------------------------------

fn encode_file(header: &Header, dk: &SecretKey, plaintext: &[u8]) -> Result<Vec<u8>> {
    let header_json = serde_json::to_vec(header)?;
    let mut prefix = Vec::with_capacity(9 + header_json.len());
    prefix.extend_from_slice(MAGIC);
    prefix.push(FORMAT_VERSION);
    prefix.extend_from_slice(&(header_json.len() as u32).to_le_bytes());
    prefix.extend_from_slice(&header_json);
    let (nonce, ct) = crypto::seal(dk, plaintext, &prefix)?;
    let mut out = prefix;
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

struct Parsed<'a> {
    header: Header,
    aad: &'a [u8],
    nonce: &'a [u8],
    ct: &'a [u8],
}

fn parse_file(bytes: &[u8]) -> Result<Parsed<'_>> {
    if bytes.len() < 9 || &bytes[..4] != MAGIC {
        return Err(Error::Corrupt("geen LexyFolio-bestand"));
    }
    if bytes[4] != FORMAT_VERSION {
        return Err(Error::Corrupt("onbekende versie"));
    }
    let hlen = u32::from_le_bytes(bytes[5..9].try_into().unwrap()) as usize;
    if hlen > MAX_HEADER_LEN || bytes.len() < 9 + hlen + crypto::NONCE_LEN + 16 {
        return Err(Error::Corrupt("lengte"));
    }
    let header: Header = serde_json::from_slice(&bytes[9..9 + hlen]).map_err(|_| Error::Corrupt("header"))?;
    let aad = &bytes[..9 + hlen];
    let nonce = &bytes[9 + hlen..9 + hlen + crypto::NONCE_LEN];
    let ct = &bytes[9 + hlen + crypto::NONCE_LEN..];
    Ok(Parsed { header, aad, nonce, ct })
}

/// Write `data` to `path` atomically: temp file, flush to disk, then rename.
fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Brute-force throttling
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize)]
struct Attempts {
    failures: u32,
    last_failure: u64,
}

/// Seconds the user must wait before the next attempt. The first 5 tries are free,
/// then 30 s doubling up to 1 hour.
fn wait_seconds(a: &Attempts, now: u64) -> u64 {
    if a.failures < 5 {
        return 0;
    }
    let delay = 30u64.saturating_mul(1u64 << (a.failures - 5).min(7)).min(3600);
    (a.last_failure + delay).saturating_sub(now)
}

fn load_attempts(dir: &Path) -> Attempts {
    fs::read(dir.join(ATTEMPTS_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn store_attempts(dir: &Path, a: &Attempts) {
    if let Ok(b) = serde_json::to_vec(a) {
        let _ = atomic_write(&dir.join(ATTEMPTS_FILE), &b);
    }
}

fn check_throttle(dir: &Path) -> Result<()> {
    let wait = wait_seconds(&load_attempts(dir), now());
    if wait > 0 {
        return Err(Error::TooManyAttempts(wait));
    }
    Ok(())
}

fn record_result<T>(dir: &Path, r: Result<T>) -> Result<T> {
    match &r {
        Ok(_) => store_attempts(dir, &Attempts::default()),
        Err(Error::WrongKey) => {
            let mut a = load_attempts(dir);
            a.failures = a.failures.saturating_add(1);
            a.last_failure = now();
            store_attempts(dir, &a);
        }
        Err(_) => {}
    }
    r
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Result of creating a vault: the unlocked vault and the one-time recovery code
/// that must be shown to the user (it is not stored anywhere).
pub struct Created {
    pub vault: Vault,
    pub recovery_code: Zeroizing<String>,
}

impl Vault {
    pub fn exists(dir: &Path) -> bool {
        dir.join(VAULT_FILE).is_file()
    }

    fn path(&self) -> PathBuf {
        self.dir.join(VAULT_FILE)
    }

    pub fn vault_id(&self) -> &str {
        &self.header.vault_id
    }

    /// Create a brand-new vault containing `initial_db`.
    pub fn create(dir: &Path, pin: &str, kdf: KdfParams, store: &dyn DeviceKeyStore, initial_db: &[u8]) -> Result<Created> {
        validate_pin(pin)?;
        if Self::exists(dir) {
            return Err(Error::AlreadyExists);
        }
        fs::create_dir_all(dir)?;

        let vault_id = HEXLOWER.encode(&crypto::random_bytes::<16>()?);
        let dk = SecretKey::random()?;
        let device = SecretKey::random()?;
        store.set(&vault_id, &device)?;

        let pin_salt = crypto::random_bytes::<SALT_LEN>()?;
        let pin_wrap = wrap(&pin_key(pin, &pin_salt, kdf, &device)?, &dk, &pin_salt, &wrap_aad("pin", &vault_id))?;

        let rec_raw = Zeroizing::new(crypto::random_bytes::<RECOVERY_BYTES>()?);
        let recovery_code = Zeroizing::new(format_recovery(&*rec_raw));
        let rec_salt = crypto::random_bytes::<SALT_LEN>()?;
        let rec_wrap = wrap(&recovery_key(&recovery_code, &rec_salt, kdf)?, &dk, &rec_salt, &wrap_aad("recovery", &vault_id))?;

        let header = Header { vault_id, kdf, pin: pin_wrap, recovery: rec_wrap, created_at: now() };
        let vault = Vault { dir: dir.to_path_buf(), header, dk };
        vault.save(initial_db)?;
        Ok(Created { vault, recovery_code })
    }

    /// Unlock with the PIN on this device. Returns the vault and the decrypted database bytes.
    pub fn unlock_with_pin(dir: &Path, pin: &str, store: &dyn DeviceKeyStore) -> Result<(Vault, Zeroizing<Vec<u8>>)> {
        check_throttle(dir)?;
        let bytes = fs::read(dir.join(VAULT_FILE)).map_err(|_| Error::NoVault)?;
        let p = parse_file(&bytes)?;
        let device = store.get(&p.header.vault_id)?.ok_or(Error::DeviceKeyMissing)?;
        let res = (|| {
            let salt = unb64(&p.header.pin.salt)?;
            let kek = pin_key(pin, &salt, p.header.kdf, &device)?;
            let dk = unwrap(&kek, &p.header.pin, &wrap_aad("pin", &p.header.vault_id))?;
            let pt = Zeroizing::new(crypto::open(&dk, p.nonce, p.ct, p.aad)?);
            Ok((dk, pt))
        })();
        let (dk, pt) = record_result(dir, res)?;
        Ok((Vault { dir: dir.to_path_buf(), header: p.header, dk }, pt))
    }

    /// Unlock with the recovery code (works on any computer). The caller should
    /// immediately call [`Vault::set_new_pin`] so the vault is bound to this device.
    pub fn unlock_with_recovery(dir: &Path, code: &str) -> Result<(Vault, Zeroizing<Vec<u8>>)> {
        check_throttle(dir)?;
        let bytes = fs::read(dir.join(VAULT_FILE)).map_err(|_| Error::NoVault)?;
        let p = parse_file(&bytes)?;
        let res = (|| {
            let salt = unb64(&p.header.recovery.salt)?;
            let kek = recovery_key(code, &salt, p.header.kdf)?;
            let dk = unwrap(&kek, &p.header.recovery, &wrap_aad("recovery", &p.header.vault_id))?;
            let pt = Zeroizing::new(crypto::open(&dk, p.nonce, p.ct, p.aad)?);
            Ok((dk, pt))
        })();
        let (dk, pt) = record_result(dir, res)?;
        Ok((Vault { dir: dir.to_path_buf(), header: p.header, dk }, pt))
    }

    /// Replace the PIN (and generate a fresh device key). The recovery code stays valid.
    pub fn set_new_pin(&mut self, new_pin: &str, store: &dyn DeviceKeyStore, current_db: &[u8]) -> Result<()> {
        validate_pin(new_pin)?;
        let device = SecretKey::random()?;
        let salt = crypto::random_bytes::<SALT_LEN>()?;
        let new_wrap = wrap(&pin_key(new_pin, &salt, self.header.kdf, &device)?, &self.dk, &salt, &wrap_aad("pin", &self.header.vault_id))?;
        store.set(&self.header.vault_id, &device)?;
        self.header.pin = new_wrap;
        self.save(current_db)
    }

    /// Check a PIN against the open vault without locking it (used before sensitive actions).
    pub fn verify_pin(&self, pin: &str, store: &dyn DeviceKeyStore) -> Result<()> {
        check_throttle(&self.dir)?;
        let device = store.get(&self.header.vault_id)?.ok_or(Error::DeviceKeyMissing)?;
        let res = (|| {
            let salt = unb64(&self.header.pin.salt)?;
            let kek = pin_key(pin, &salt, self.header.kdf, &device)?;
            unwrap(&kek, &self.header.pin, &wrap_aad("pin", &self.header.vault_id)).map(|_| ())
        })();
        record_result(&self.dir, res)
    }

    /// Encrypt and atomically write the database.
    pub fn save(&self, db: &[u8]) -> Result<()> {
        let bytes = encode_file(&self.header, &self.dk, db)?;
        atomic_write(&self.path(), &bytes)
    }

    /// Keep one encrypted copy per day for the last 30 days. Returns the backup path if one was made.
    pub fn daily_backup(&self, today: &str) -> Result<Option<PathBuf>> {
        let dir = self.dir.join(BACKUP_DIR);
        fs::create_dir_all(&dir)?;
        let target = dir.join(format!("lexyfolio-{today}.lxf"));
        if target.exists() {
            return Ok(None);
        }
        fs::copy(self.path(), &target)?;
        let mut files: Vec<PathBuf> = fs::read_dir(&dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "lxf"))
            .collect();
        files.sort();
        while files.len() > BACKUP_KEEP {
            let _ = fs::remove_file(files.remove(0));
        }
        Ok(Some(target))
    }

    /// Copy the encrypted vault file to `dest` (e.g. a USB stick). The copy stays encrypted.
    pub fn export_to(&self, dest: &Path) -> Result<()> {
        let bytes = fs::read(self.path())?;
        atomic_write(dest, &bytes)
    }
}

/// Check that `src` is a LexyFolio backup and install it as the vault in `dir`,
/// keeping the previous vault as `vault.lxf.before-restore`. The restored vault
/// must then be unlocked with its recovery code (or PIN, on the same computer).
pub fn restore_backup(dir: &Path, src: &Path) -> Result<()> {
    let bytes = fs::read(src)?;
    parse_file(&bytes)?;
    fs::create_dir_all(dir)?;
    let current = dir.join(VAULT_FILE);
    if current.exists() {
        fs::copy(&current, dir.join("vault.lxf.before-restore"))?;
    }
    atomic_write(&current, &bytes)?;
    store_attempts(dir, &Attempts::default());
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct MemStore(Mutex<HashMap<String, [u8; 32]>>);

    impl DeviceKeyStore for MemStore {
        fn get(&self, id: &str) -> Result<Option<SecretKey>> {
            Ok(self.0.lock().unwrap().get(id).map(|b| SecretKey::from_bytes(*b)))
        }
        fn set(&self, id: &str, k: &SecretKey) -> Result<()> {
            self.0.lock().unwrap().insert(id.into(), *k.as_bytes());
            Ok(())
        }
        fn delete(&self, id: &str) -> Result<()> {
            self.0.lock().unwrap().remove(id);
            Ok(())
        }
    }

    const K: KdfParams = KdfParams::TEST;

    #[test]
    fn create_and_unlock_with_pin() {
        let d = tempfile::tempdir().unwrap();
        let s = MemStore::default();
        Vault::create(d.path(), "123456", K, &s, b"db-bytes").unwrap();
        let (_, db) = Vault::unlock_with_pin(d.path(), "123456", &s).unwrap();
        assert_eq!(&db[..], b"db-bytes");
    }

    #[test]
    fn file_does_not_contain_plaintext() {
        let d = tempfile::tempdir().unwrap();
        let s = MemStore::default();
        Vault::create(d.path(), "123456", K, &s, b"SECRET-PORTFOLIO-DATA").unwrap();
        let raw = fs::read(d.path().join(VAULT_FILE)).unwrap();
        assert!(!raw.windows(21).any(|w| w == b"SECRET-PORTFOLIO-DATA"));
    }

    #[test]
    fn wrong_pin_fails_and_is_throttled() {
        let d = tempfile::tempdir().unwrap();
        let s = MemStore::default();
        Vault::create(d.path(), "123456", K, &s, b"x").unwrap();
        for _ in 0..5 {
            assert!(matches!(Vault::unlock_with_pin(d.path(), "000000", &s), Err(Error::WrongKey)));
        }
        assert!(matches!(Vault::unlock_with_pin(d.path(), "123456", &s), Err(Error::TooManyAttempts(_))));
    }

    #[test]
    fn copied_file_is_useless_without_device_key() {
        let d = tempfile::tempdir().unwrap();
        Vault::create(d.path(), "123456", K, &MemStore::default(), b"x").unwrap();
        let other_pc = MemStore::default();
        assert!(matches!(Vault::unlock_with_pin(d.path(), "123456", &other_pc), Err(Error::DeviceKeyMissing)));
    }

    #[test]
    fn recovery_code_works_on_new_device_and_rebinds_pin() {
        let d = tempfile::tempdir().unwrap();
        let created = Vault::create(d.path(), "123456", K, &MemStore::default(), b"data").unwrap();
        let code = created.recovery_code.to_lowercase().replace('-', " ");
        let new_pc = MemStore::default();
        let (mut v, db) = Vault::unlock_with_recovery(d.path(), &code).unwrap();
        assert_eq!(&db[..], b"data");
        v.set_new_pin("654321", &new_pc, &db).unwrap();
        let (_, db2) = Vault::unlock_with_pin(d.path(), "654321", &new_pc).unwrap();
        assert_eq!(&db2[..], b"data");
    }

    #[test]
    fn wrong_recovery_code_fails() {
        let d = tempfile::tempdir().unwrap();
        Vault::create(d.path(), "123456", K, &MemStore::default(), b"x").unwrap();
        assert!(Vault::unlock_with_recovery(d.path(), "AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA").is_err());
        assert!(Vault::unlock_with_recovery(d.path(), "nonsense").is_err());
    }

    #[test]
    fn tampered_header_is_rejected() {
        let d = tempfile::tempdir().unwrap();
        let s = MemStore::default();
        Vault::create(d.path(), "123456", K, &s, b"x").unwrap();
        let p = d.path().join(VAULT_FILE);
        let mut raw = fs::read(&p).unwrap();
        // flip a byte inside the created_at digits of the JSON header
        let pos = raw.windows(12).position(|w| w == b"\"created_at\"").unwrap() + 14;
        raw[pos] = if raw[pos] == b'1' { b'2' } else { b'1' };
        fs::write(&p, raw).unwrap();
        assert!(Vault::unlock_with_pin(d.path(), "123456", &s).is_err());
    }

    #[test]
    fn short_pin_rejected() {
        let d = tempfile::tempdir().unwrap();
        assert!(matches!(Vault::create(d.path(), "123", K, &MemStore::default(), b""), Err(Error::Invalid(_))));
    }

    #[test]
    fn save_backup_export_restore() {
        let d = tempfile::tempdir().unwrap();
        let s = MemStore::default();
        let c = Vault::create(d.path(), "123456", K, &s, b"v1").unwrap();
        c.vault.save(b"v2").unwrap();
        assert!(c.vault.daily_backup("2026-12-12").unwrap().is_some());
        assert!(c.vault.daily_backup("2026-12-12").unwrap().is_none());
        let out = d.path().join("export.lxf");
        c.vault.export_to(&out).unwrap();

        let d2 = tempfile::tempdir().unwrap();
        restore_backup(d2.path(), &out).unwrap();
        let (_, db) = Vault::unlock_with_recovery(d2.path(), &c.recovery_code).unwrap();
        assert_eq!(&db[..], b"v2");
    }

    #[test]
    fn restore_rejects_non_vault_files() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("evil.lxf");
        fs::write(&f, b"not a vault").unwrap();
        assert!(restore_backup(d.path(), &f).is_err());
    }

    #[test]
    fn throttle_schedule() {
        let a = Attempts { failures: 5, last_failure: 1000 };
        assert_eq!(wait_seconds(&a, 1000), 30);
        let a = Attempts { failures: 6, last_failure: 1000 };
        assert_eq!(wait_seconds(&a, 1010), 50);
        let a = Attempts { failures: 30, last_failure: 1000 };
        assert_eq!(wait_seconds(&a, 1000), 3600);
        assert_eq!(wait_seconds(&Attempts { failures: 4, last_failure: 1000 }, 1000), 0);
    }
}
