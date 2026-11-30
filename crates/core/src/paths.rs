//! Where ADB Scan writes. Everything lives in the user's directories.
//!
//! Unix: the XDG folders (`~/.config/adb-scan`, `~/.local/share/adb-scan`…).
//! Windows: `%APPDATA%\adb-scan` for the settings and the data, and
//! `%LOCALAPPDATA%\adb-scan` for the log and the cache.

use std::path::PathBuf;

pub const APP_NAME: &str = "ADB Scan";
pub const APP_SLUG: &str = "adb-scan";
pub const APP_ID: &str = "io.github.LubrieDev.ADB-Scan";

/// Icons, named after the app ID: a Flatpak only exports files with that
/// prefix, and the desktop, the tray and the notification server read them
/// from outside the app.
pub const ICON_APP: &str = APP_ID;
pub const ICON_CONNECTED: &str = "io.github.LubrieDev.ADB-Scan-connected";
pub const ICON_WAITING: &str = "io.github.LubrieDev.ADB-Scan-waiting";
pub const ICON_DISCONNECTED: &str = "io.github.LubrieDev.ADB-Scan-disconnected";
pub const ICON_ERROR: &str = "io.github.LubrieDev.ADB-Scan-error";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(unix)]
fn xdg(var: &str, fallback: &str) -> PathBuf {
    match std::env::var_os(var).map(PathBuf::from) {
        Some(p) if p.is_absolute() => p,
        _ => std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp")).join(fallback),
    }
}

#[cfg(unix)]
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join(APP_SLUG)
}
#[cfg(unix)]
pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join(APP_SLUG)
}
#[cfg(unix)]
pub fn state_dir() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join(APP_SLUG)
}
#[cfg(unix)]
pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join(APP_SLUG)
}

/// A known folder; if Windows does not give it, the temporary folder.
#[cfg(windows)]
fn known(dir: Option<PathBuf>) -> PathBuf {
    dir.unwrap_or_else(std::env::temp_dir)
}
/// `%APPDATA%\adb-scan`.
#[cfg(windows)]
pub fn config_dir() -> PathBuf {
    known(dirs::config_dir()).join(APP_SLUG)
}
/// `%APPDATA%\adb-scan`, the same folder as the settings.
#[cfg(windows)]
pub fn data_dir() -> PathBuf {
    known(dirs::data_dir()).join(APP_SLUG)
}
/// `%LOCALAPPDATA%\adb-scan`.
#[cfg(windows)]
pub fn state_dir() -> PathBuf {
    known(dirs::data_local_dir()).join(APP_SLUG)
}
/// `%LOCALAPPDATA%\adb-scan\cache`.
#[cfg(windows)]
pub fn cache_dir() -> PathBuf {
    known(dirs::cache_dir()).join(APP_SLUG).join("cache")
}
pub fn config_file() -> PathBuf {
    config_dir().join("config.json")
}
pub fn database_file() -> PathBuf {
    data_dir().join("adb-scan.db")
}
pub fn logcat_dir() -> PathBuf {
    data_dir().join("logcat")
}
pub fn screenshots_dir() -> PathBuf {
    pictures_dir().join("ADB Scan")
}
pub fn recordings_dir() -> PathBuf {
    videos_dir().join("ADB Scan")
}
pub fn apk_dir() -> PathBuf {
    data_dir().join("apk")
}
pub fn reports_dir() -> PathBuf {
    let dir = data_dir().join("reports");
    // Before 1.0 the folder had a Spanish name.
    let old = data_dir().join("informes");
    if !dir.exists() && old.is_dir() {
        let _ = std::fs::rename(&old, &dir);
    }
    dir
}
pub fn log_file() -> PathBuf {
    state_dir().join("adb-scan.log")
}
/// Tools downloaded by the app (platform-tools, scrcpy).
pub fn managed_tools_dir() -> PathBuf {
    data_dir().join("tools")
}
/// Linux desktops: `~/.config/autostart/adb-scan.desktop`. On Windows,
/// starting with the session is a registry value (see the app).
#[cfg(unix)]
pub fn autostart_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("autostart").join(format!("{APP_SLUG}.desktop"))
}
#[cfg(unix)]
pub fn applications_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("applications")
}

/// User directories (`user-dirs.dirs`), falling back to `~/Pictures`. In a
/// Flatpak, `XDG_CONFIG_HOME` is the app's own folder: the system's file is
/// still readable in `~/.config`.
#[cfg(unix)]
fn user_dir(key: &str, fallback: &str) -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let files = [xdg("XDG_CONFIG_HOME", ".config").join("user-dirs.dirs"), home.join(".config").join("user-dirs.dirs")];
    if let Some(text) = files.iter().find_map(|f| std::fs::read_to_string(f).ok()) {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix(&format!("{key}=")) {
                let value = rest.trim().trim_matches('"').replace("$HOME", &home.display().to_string());
                if !value.is_empty() {
                    return PathBuf::from(value);
                }
            }
        }
    }
    home.join(fallback)
}

#[cfg(unix)]
pub fn pictures_dir() -> PathBuf {
    user_dir("XDG_PICTURES_DIR", "Pictures")
}
#[cfg(unix)]
pub fn videos_dir() -> PathBuf {
    user_dir("XDG_VIDEOS_DIR", "Videos")
}
#[cfg(unix)]
pub fn downloads_dir() -> PathBuf {
    user_dir("XDG_DOWNLOAD_DIR", "Downloads")
}

/// The user's known folder (it may have been moved, e.g. to OneDrive),
/// falling back to the profile's `fallback`.
#[cfg(windows)]
fn user_dir(dir: Option<PathBuf>, fallback: &str) -> PathBuf {
    dir.unwrap_or_else(|| dirs::home_dir().unwrap_or_else(std::env::temp_dir).join(fallback))
}
#[cfg(windows)]
pub fn pictures_dir() -> PathBuf {
    user_dir(dirs::picture_dir(), "Pictures")
}
#[cfg(windows)]
pub fn videos_dir() -> PathBuf {
    user_dir(dirs::video_dir(), "Videos")
}
#[cfg(windows)]
pub fn downloads_dir() -> PathBuf {
    user_dir(dirs::download_dir(), "Downloads")
}

/// The user's home folder (`$HOME`).
#[cfg(unix)]
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}
/// The user's profile folder (`%USERPROFILE%`).
#[cfg(windows)]
pub fn home_dir() -> Option<PathBuf> {
    dirs::home_dir()
}

/// What can be deleted from the cache without losing anything: app names
/// read from the APKs, file previews, the Magisk download and the update
/// download. They are fetched again when needed. (The interface icons, also
/// in the cache, are in use and are left.)
const CLEARABLE_CACHE: [&str; 4] = ["labels.json", "preview", "magisk", "update"];

fn size_of(path: &std::path::Path) -> u64 {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => std::fs::read_dir(path).map(|it| it.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

/// Bytes [`clear_cache_in`] would free.
pub fn clearable_cache_size_in(root: &std::path::Path) -> u64 {
    CLEARABLE_CACHE.iter().map(|n| size_of(&root.join(n))).sum()
}

/// Deletes the clearable cache under `root`; returns the bytes freed.
pub fn clear_cache_in(root: &std::path::Path) -> std::io::Result<u64> {
    let mut freed = 0;
    for n in CLEARABLE_CACHE {
        let p = root.join(n);
        let size = size_of(&p);
        let r = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        match r {
            Ok(()) => freed += size,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(freed)
}

pub fn ensure_dirs() -> std::io::Result<()> {
    for d in [config_dir(), data_dir(), state_dir(), cache_dir(), logcat_dir()] {
        std::fs::create_dir_all(d)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_cache_keeps_the_icons() {
        let root = std::env::temp_dir().join(format!("adbscan-cache-{}", std::process::id()));
        std::fs::create_dir_all(root.join("preview")).unwrap();
        std::fs::create_dir_all(root.join("icons")).unwrap();
        std::fs::write(root.join("labels.json"), b"{}").unwrap();
        std::fs::write(root.join("preview/a.png"), b"12345").unwrap();
        std::fs::write(root.join("icons/x.svg"), b"<svg/>").unwrap();
        assert_eq!(clearable_cache_size_in(&root), 7);
        assert_eq!(clear_cache_in(&root).unwrap(), 7);
        assert!(!root.join("preview").exists() && !root.join("labels.json").exists());
        assert!(root.join("icons/x.svg").exists());
        assert_eq!(clear_cache_in(&root).unwrap(), 0);
        std::fs::remove_file(root.join("icons/x.svg")).unwrap();
        std::fs::remove_dir(root.join("icons")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
