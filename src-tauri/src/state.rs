//! Application state: the unlocked session (if any) and automatic locking.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use lexyfolio_core::db::Database;
use lexyfolio_core::vault::Vault;
use lexyfolio_core::{Error, Result};

use crate::device_key::LocalDeviceKeyStore;

/// Lock automatically after this much inactivity.
pub const AUTO_LOCK: Duration = Duration::from_secs(10 * 60);

pub struct Session {
    pub vault: Vault,
    pub db: Database,
    last_active: Instant,
}

impl Session {
    pub fn new(vault: Vault, db: Database) -> Self {
        Self { vault, db, last_active: Instant::now() }
    }

    /// Update today's history point, then encrypt and write the database to disk.
    pub fn persist(&mut self) -> Result<()> {
        lexyfolio_core::portfolio::record_snapshot(&self.db, &crate::commands::today())?;
        let bytes = self.db.to_bytes()?;
        self.vault.save(&bytes)
    }
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub keys: LocalDeviceKeyStore,
    pub session: Mutex<Option<Session>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> Self {
        Self { keys: LocalDeviceKeyStore::new(data_dir.clone()), data_dir, session: Mutex::new(None) }
    }

    fn guard(&self) -> std::sync::MutexGuard<'_, Option<Session>> {
        // A poisoned lock only means an earlier command panicked; the data is still valid.
        self.session.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_session(&self, s: Session) {
        *self.guard() = Some(s);
    }

    pub fn lock(&self) {
        *self.guard() = None;
    }

    pub fn is_unlocked(&self) -> bool {
        let mut g = self.guard();
        expire_if_idle(&mut g);
        g.is_some()
    }

    /// Run `f` on the open session (read-only use).
    pub fn read<T>(&self, f: impl FnOnce(&Session) -> Result<T>) -> Result<T> {
        let mut g = self.guard();
        expire_if_idle(&mut g);
        let s = g.as_mut().ok_or(Error::Locked)?;
        s.last_active = Instant::now();
        f(s)
    }

    /// Run `f` on the open session and save the database afterwards.
    pub fn write<T>(&self, f: impl FnOnce(&mut Session) -> Result<T>) -> Result<T> {
        let mut g = self.guard();
        expire_if_idle(&mut g);
        let s = g.as_mut().ok_or(Error::Locked)?;
        s.last_active = Instant::now();
        let out = f(s)?;
        s.persist()?;
        Ok(out)
    }
}

fn expire_if_idle(g: &mut Option<Session>) {
    if g.as_ref().is_some_and(|s| s.last_active.elapsed() > AUTO_LOCK) {
        *g = None;
    }
}
