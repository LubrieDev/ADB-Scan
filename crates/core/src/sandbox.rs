//! Running inside a Flatpak, and what changes there.
//!
//! The Flatpak brings its own adb, fastboot and scrcpy: the tools assistant
//! and the capture with TShark (not included) are left out. It cannot install
//! the udev rule either, so the USB hints give the command that installs it
//! on the system.
//!
//! Updates depend on where it came from. The `.flatpak` file published with
//! each GitHub release (built with `ADB_SCAN_FLATPAK_BUNDLE` set, see
//! `packaging/flatpak/`) keeps the update check: it downloads the new file
//! and shows the `flatpak install` command, since the sandbox cannot install
//! it. Any other Flatpak build is left to whatever installed it: it has no
//! check of its own.

use std::sync::OnceLock;

use crate::{i18n::tr, t};

/// Whether this copy runs inside a Flatpak (`/.flatpak-info` exists only
/// there).
pub fn flatpak() -> bool {
    static FLATPAK: OnceLock<bool> = OnceLock::new();
    *FLATPAK.get_or_init(|| std::path::Path::new("/.flatpak-info").exists())
}

/// Whether this copy is the `.flatpak` file of a GitHub release, which
/// nothing else updates. Set when it is built, so it does not depend on how it
/// was installed.
pub fn flatpak_bundle() -> bool {
    flatpak() && option_env!("ADB_SCAN_FLATPAK_BUNDLE").is_some_and(|v| v == "1")
}

/// Whether the app checks GitHub for new versions: everywhere except a
/// Flatpak built without `ADB_SCAN_FLATPAK_BUNDLE`.
pub fn checks_updates() -> bool {
    !flatpak() || flatpak_bundle()
}

/// The command that installs a downloaded `.flatpak` file over this copy,
/// for a terminal outside the sandbox. `--reinstall` replaces the installed
/// version and keeps the app's data; `--user` when this copy is installed in
/// the user's folder (`app-path` in `/.flatpak-info`), so a second copy does
/// not appear in the system installation.
pub fn bundle_install_command(file: &std::path::Path) -> String {
    let info = std::fs::read_to_string("/.flatpak-info").unwrap_or_default();
    let home = crate::paths::home_dir();
    let user = info_value(&info, "app-path").is_some_and(|p| home.is_some_and(|h| std::path::Path::new(p).starts_with(h)));
    install_command(&file.display().to_string(), user)
}

fn install_command(file: &str, user: bool) -> String {
    format!("flatpak install{} -y --reinstall {}", if user { " --user" } else { "" }, crate::exec::shell_quote(file))
}

/// A `key=value` line of the keyfile `/.flatpak-info`.
fn info_value<'a>(info: &'a str, key: &str) -> Option<&'a str> {
    info.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(str::trim)
}

/// Whether this copy comes without the udev rule: the Flatpak and the AppImage
/// cannot install it, so the USB hints give the command that does.
pub fn needs_usb_rule() -> bool {
    flatpak() || crate::appimage::current().is_some()
}

/// The rule of this version, as published in the repository.
const RULE_URL: &str = concat!("https://raw.githubusercontent.com/LubrieDev/ADB-Scan/v", env!("CARGO_PKG_VERSION"), "/packaging/51-adb-scan.rules");

/// The command that installs ADB Scan's udev rule on the system, for a
/// terminal of the system.
pub fn usb_rule_command() -> String {
    format!(
        "curl -fsSL {RULE_URL} | sudo tee /etc/udev/rules.d/51-adb-scan.rules >/dev/null && sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=usb --action=change"
    )
}

/// What to do when the system does not let ADB Scan open the USB device: the
/// package's rule, or the command that installs it where no package did.
pub fn usb_permission_hint() -> String {
    if needs_usb_rule() {
        t!("This copy of ADB Scan cannot install the USB rule. Run this in a terminal of your system, then reconnect the device: {}", usb_rule_command())
    } else {
        tr("Install the package's udev rules or add your user to the plugdev group.").into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_comes_from_this_version() {
        let cmd = usb_rule_command();
        assert!(cmd.starts_with(&format!("curl -fsSL https://raw.githubusercontent.com/LubrieDev/ADB-Scan/v{}/packaging/51-adb-scan.rules |", env!("CARGO_PKG_VERSION"))));
        assert!(cmd.contains("/etc/udev/rules.d/51-adb-scan.rules"));
    }

    #[test]
    fn the_install_command_quotes_the_file() {
        assert_eq!(install_command("/home/ana/.var/app/x/cache/adb-scan/update/ADB-Scan-1.7.0-x86_64.flatpak", true), "flatpak install --user -y --reinstall /home/ana/.var/app/x/cache/adb-scan/update/ADB-Scan-1.7.0-x86_64.flatpak");
        assert_eq!(install_command("/home/Ana María/a.flatpak", false), "flatpak install -y --reinstall '/home/Ana María/a.flatpak'");
    }

    #[test]
    fn reads_the_app_path() {
        let info = "[Application]\nname=io.github.LubrieDev.ADB-Scan\n\n[Instance]\napp-path=/home/ana/.local/share/flatpak/app/x/current/active/files\napp-path-extra=1\n";
        assert_eq!(info_value(info, "app-path"), Some("/home/ana/.local/share/flatpak/app/x/current/active/files"));
        assert_eq!(info_value(info, "branch"), None);
    }
}
