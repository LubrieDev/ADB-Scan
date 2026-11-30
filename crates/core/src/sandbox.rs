//! Running inside a Flatpak, and what changes there.
//!
//! The Flatpak brings its own adb, fastboot and scrcpy, and Flathub updates
//! it: the update check, the tools assistant and the capture with TShark
//! (not included) are left out. It cannot install the udev rule either, so
//! the USB hints give the command that installs it on the system.

use std::sync::OnceLock;

use crate::{i18n::tr, t};

/// Whether this copy runs inside a Flatpak (`/.flatpak-info` exists only
/// there).
pub fn flatpak() -> bool {
    static FLATPAK: OnceLock<bool> = OnceLock::new();
    *FLATPAK.get_or_init(|| std::path::Path::new("/.flatpak-info").exists())
}

/// The rule of this version, as published in the repository.
const RULE_URL: &str = concat!("https://raw.githubusercontent.com/LubrieDev/ADB-Scan/v", env!("CARGO_PKG_VERSION"), "/packaging/51-adb-scan.rules");

/// The command that installs ADB Scan's udev rule on the system, for a
/// terminal outside the Flatpak.
pub fn usb_rule_command() -> String {
    format!(
        "curl -fsSL {RULE_URL} | sudo tee /etc/udev/rules.d/51-adb-scan.rules >/dev/null && sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=usb --action=change"
    )
}

/// What to do when the system does not let ADB Scan open the USB device: the
/// package's rule, or in the Flatpak the command that installs it.
pub fn usb_permission_hint() -> String {
    if flatpak() {
        t!("The Flatpak cannot install the USB rule. Run this in a terminal of your system, then reconnect the device: {}", usb_rule_command())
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
}
