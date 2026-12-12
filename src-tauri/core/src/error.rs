use serde::Serialize;

/// Errors returned by the core. Messages are deliberately short and never
/// contain secrets (PINs, keys, recovery codes) or financial data.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Onjuiste pincode of herstelcode")]
    WrongKey,
    #[error("Te veel pogingen. Probeer opnieuw over {0} seconden")]
    TooManyAttempts(u64),
    #[error("De kluis is vergrendeld")]
    Locked,
    #[error("Er bestaat al een kluis")]
    AlreadyExists,
    #[error("Er is nog geen kluis aangemaakt")]
    NoVault,
    #[error("Het kluisbestand is beschadigd ({0})")]
    Corrupt(&'static str),
    #[error("De sleutel van dit toestel ontbreekt. Gebruik je herstelcode")]
    DeviceKeyMissing,
    #[error("Ongeldige invoer: {0}")]
    Invalid(String),
    #[error("Niet gevonden")]
    NotFound,
    #[error("Cryptografische fout")]
    Crypto,
    #[error("Willekeurige getallen konden niet worden aangemaakt")]
    Random,
    #[error("Bestandsfout: {0}")]
    Io(#[from] std::io::Error),
    #[error("Databasefout: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("Gegevensfout: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Sleutelopslag van Windows: {0}")]
    Keystore(String),
}

pub type Result<T> = std::result::Result<T, Error>;

// Lets Tauri commands return core errors directly to the UI as plain strings.
impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
