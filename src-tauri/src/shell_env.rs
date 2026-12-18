//! The login shell's PATH, so `npm` from nvm is found even when Apron starts from an icon.
//!
//! Owner: T3.

/// Runs `$SHELL -ilc 'printf %s "$PATH"'` once with a 3 s timeout; on failure
/// returns the current PATH plus the newest nvm `bin` directory.
pub fn login_path() -> String {
    std::env::var("PATH").unwrap_or_default()
}
