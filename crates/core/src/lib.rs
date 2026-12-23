//! Domain logic for Sashimi.
//!
//! This crate is intentionally independent from Tauri so it can be tested
//! without a graphical environment.

pub mod error;
pub mod inventory;
pub mod keys;
pub mod sftp;
pub mod ssh;
pub mod ssh_config;
pub mod system_users;

pub use error::{CoreError, Result};
pub use inventory::{AuthMethod, Host, HostInput, Inventory};
