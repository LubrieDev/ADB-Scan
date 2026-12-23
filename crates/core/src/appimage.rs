//! Running from an AppImage, and what changes there.
//!
//! The AppImage mounts itself in a temporary folder that disappears when ADB
//! Scan closes: whatever starts it again (a restart, the session's autostart)
//! has to use the `.AppImage` file, not the program inside. It cannot install
//! the udev rule either (see [`crate::sandbox::needs_usb_rule`]).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Variables the AppImage runtime sets for the program inside. They describe
/// this copy only: the programs ADB Scan starts must not get them (`ARGV0`
/// even changes how zsh runs commands).
pub const RUNTIME_VARS: [&str; 4] = ["APPIMAGE", "APPDIR", "ARGV0", "OWD"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppImage {
    /// The `.AppImage` file.
    pub file: PathBuf,
    /// Where its contents are mounted.
    pub dir: PathBuf,
}

/// The AppImage this copy runs from, if any. Read once: `main` asks before it
/// clears [`RUNTIME_VARS`].
pub fn current() -> Option<&'static AppImage> {
    static CURRENT: OnceLock<Option<AppImage>> = OnceLock::new();
    CURRENT
        .get_or_init(|| {
            let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
            detect(var("APPIMAGE"), var("APPDIR"), &std::env::current_exe().ok()?)
        })
        .as_ref()
}

/// The program has to be inside the mounted folder: started from the terminal
/// of another AppImage, the variables would be that one's.
fn detect(file: Option<PathBuf>, dir: Option<PathBuf>, exe: &Path) -> Option<AppImage> {
    let (file, dir) = (file?, dir?);
    let inside = !dir.as_os_str().is_empty() && exe.starts_with(&dir);
    (inside && file.is_absolute()).then_some(AppImage { file, dir })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn only_the_program_inside_the_appimage_counts() {
        let p = |s: &str| Some(PathBuf::from(s));
        let found = detect(p("/home/ana/ADB-Scan.AppImage"), p("/tmp/.mount_ADB"), Path::new("/tmp/.mount_ADB/usr/bin/adb-scan")).unwrap();
        assert_eq!(found.file, Path::new("/home/ana/ADB-Scan.AppImage"));
        // Another AppImage's variables, and none at all.
        assert_eq!(detect(p("/home/ana/Editor.AppImage"), p("/tmp/.mount_Edi"), Path::new("/usr/bin/adb-scan")), None);
        assert_eq!(detect(p("/home/ana/Editor.AppImage"), p(""), Path::new("/usr/bin/adb-scan")), None);
        assert_eq!(detect(None, None, Path::new("/usr/bin/adb-scan")), None);
    }
}
