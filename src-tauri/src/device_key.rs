//! Storage for the per-device key.
//!
//! On Windows the key is protected with DPAPI (`CryptProtectData`), the same
//! mechanism Windows Credential Manager uses: only the same Windows user on the
//! same computer can decrypt it. The protected blob is stored next to the vault.
//!
//! On other platforms (development only) the key is stored as a file readable
//! only by the current user.

use std::fs;
use std::path::PathBuf;

use lexyfolio_core::crypto::SecretKey;
use lexyfolio_core::vault::DeviceKeyStore;
use lexyfolio_core::{Error, Result};
use zeroize::Zeroizing;

pub struct LocalDeviceKeyStore {
    dir: PathBuf,
}

impl LocalDeviceKeyStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path(&self, vault_id: &str) -> Result<PathBuf> {
        if vault_id.is_empty() || !vault_id.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(Error::Corrupt("vault id"));
        }
        Ok(self.dir.join(format!("device-{vault_id}.key")))
    }
}

impl DeviceKeyStore for LocalDeviceKeyStore {
    fn get(&self, vault_id: &str) -> Result<Option<SecretKey>> {
        let path = self.path(vault_id)?;
        let blob = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let raw = platform::unprotect(&blob)?;
        Ok(Some(SecretKey::try_from_slice(&raw)?))
    }

    fn set(&self, vault_id: &str, key: &SecretKey) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        let blob = platform::protect(key.as_bytes())?;
        let path = self.path(vault_id)?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, &blob)?;
        platform::restrict_permissions(&tmp)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    fn delete(&self, vault_id: &str) -> Result<()> {
        match fs::remove_file(self.path(vault_id)?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ptr;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    // Extra entropy so other programs running as the same user cannot simply
    // call CryptUnprotectData on our file without knowing this value.
    const ENTROPY: &[u8] = b"LexyFolio device key v1";

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
    }

    fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        // SAFETY: on success Windows allocated `cbData` bytes at `pbData` with LocalAlloc.
        unsafe {
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            std::ptr::write_bytes(out.pbData, 0, out.cbData as usize);
            LocalFree(out.pbData as _);
            v
        }
    }

    pub fn protect(data: &[u8]) -> Result<Vec<u8>> {
        let input = blob(data);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: ptr::null_mut() };
        // SAFETY: all pointers are valid for the duration of the call.
        let ok = unsafe {
            CryptProtectData(&input, ptr::null(), &entropy, ptr::null(), ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok == 0 {
            return Err(Error::Keystore("CryptProtectData mislukt".into()));
        }
        Ok(take(out))
    }

    pub fn unprotect(data: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let input = blob(data);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: ptr::null_mut() };
        // SAFETY: all pointers are valid for the duration of the call.
        let ok = unsafe {
            CryptUnprotectData(&input, ptr::null_mut(), &entropy, ptr::null(), ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok == 0 {
            // Different Windows user or different computer.
            return Err(Error::DeviceKeyMissing);
        }
        Ok(Zeroizing::new(take(out)))
    }

    pub fn restrict_permissions(_path: &std::path::Path) -> Result<()> {
        // Files under %APPDATA% are already private to the user; DPAPI does the rest.
        Ok(())
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub fn protect(data: &[u8]) -> Result<Vec<u8>> {
        Ok(data.to_vec())
    }

    pub fn unprotect(data: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        Ok(Zeroizing::new(data.to_vec()))
    }

    pub fn restrict_permissions(path: &std::path::Path) -> Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        }
        let _ = path;
        Ok(())
    }
}
