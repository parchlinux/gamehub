use std::path::PathBuf;

fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string()))
}

/// XDG data directory for Gamehub (`$XDG_DATA_HOME/gamehub` or `~/.local/share/gamehub`).
pub fn data_dir() -> PathBuf {
    let base = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".local/share"));
    base.join("gamehub")
}

/// Directory storing per-game Wine prefixes managed by Gamehub.
pub fn prefixes_dir() -> PathBuf {
    data_dir().join("prefixes")
}

/// Directory storing custom user-selected game cover images.
pub fn covers_dir() -> PathBuf {
    data_dir().join("covers")
}

/// XDG cache directory for Gamehub (`$XDG_CACHE_HOME/parch-gamehub` or `~/.cache/parch-gamehub`).
pub fn cache_dir() -> PathBuf {
    let base = std::env::var("XDG_CACHE_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".cache"));
    base.join("parch-gamehub")
}

/// Cache directory for Steam/ProtonDB metadata and downloaded cover art.
pub fn compat_cache_dir() -> PathBuf {
    let base = std::env::var("XDG_CACHE_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".cache"));
    base.join("parch-gamehub-compat")
}

/// Cache directory for per-game launch logs.
pub fn game_logs_dir() -> PathBuf {
    cache_dir().join("game-logs")
}

/// Cache directory for GitHub compatibility tool release feeds.
pub fn github_releases_cache_dir() -> PathBuf {
    cache_dir().join("github_releases")
}
