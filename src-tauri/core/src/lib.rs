//! LexyFolio core: everything that does not depend on the user interface.
//!
//! * [`vault`]: the encrypted file on disk and its key management
//! * [`db`]: the in-memory SQLite database
//! * [`portfolio`]: accounts, transactions and the calculations
//! * [`prices`]: price-API helpers
//!
//! Kept free of Tauri so it can be tested on any platform with `cargo test`.

pub mod crypto;
pub mod db;
pub mod error;
pub mod portfolio;
pub mod prices;
pub mod vault;

pub use error::{Error, Result};
