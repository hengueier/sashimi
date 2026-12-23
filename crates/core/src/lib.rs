//! Domain logic for Cluster Buddy.
//!
//! This crate is intentionally independent from Tauri so it can be tested
//! without a graphical environment.

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_package_version() {
        assert_eq!(version(), "0.1.0");
    }
}
