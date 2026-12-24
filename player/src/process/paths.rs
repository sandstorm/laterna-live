//! Where the player keeps the user's files: ~/.config/laterna (or $XDG_CONFIG_HOME/laterna).

use std::path::PathBuf;

/// The folder name under the config, log and state folders.
pub const APP: &str = "laterna";

/// `<config>/laterna/<name>`; None without HOME and XDG_CONFIG_HOME.
pub fn config_file(name: &str) -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join(APP).join(name))
}
