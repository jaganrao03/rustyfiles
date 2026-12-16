//! Linux desktops keep ownership of their panel, launcher and search.
use std::ffi::OsStr;

/// A Windows/imported dock_enabled setting alone is not Linux consent.
/// An explicit --dock launch is already opt-in; this gate is for automatic launches.
pub fn dock_opted_in(value: Option<&OsStr>) -> bool {
    value == Some(OsStr::new("1"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_imported_setting_is_not_consent() {
        for value in [None, Some(OsStr::new("")), Some(OsStr::new("0")), Some(OsStr::new("true"))] {
            assert!(!dock_opted_in(value));
        }
    }
    #[test]
    fn only_explicit_linux_consent_enables_automatic_dock_start() {
        assert!(dock_opted_in(Some(OsStr::new("1"))));
    }
}
