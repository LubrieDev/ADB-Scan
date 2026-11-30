//! The Linux distribution ADB Scan runs on, for the “install it with …”
//! hints: the package manager and the name each tool's package has there.
//!
//! It reads `/etc/os-release` (or `/usr/lib/os-release`, or in a Flatpak
//! the system's, `/run/host/os-release`) once. A system that
//! is none of the known families gets apt's command, as before.

use std::sync::OnceLock;

/// Package managers the hints know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    /// Debian, Ubuntu, Linux Mint…
    Apt,
    /// Fedora and its relatives.
    Dnf,
    /// Arch, Manjaro, EndeavourOS…
    Pacman,
}

/// Programs the interface may ask the user to install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Adb,
    Fastboot,
    Scrcpy,
    Tshark,
    /// The kernel module behind the webcam mode of scrcpy.
    V4l2loopback,
}

impl PackageManager {
    /// The family named by an os-release file's `ID` or `ID_LIKE`; `None`
    /// for any other.
    pub fn from_os_release(text: &str) -> Option<PackageManager> {
        let field = |key: &str| {
            text.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('=')).map(|v| v.trim().trim_matches(['"', '\'']).to_ascii_lowercase()).unwrap_or_default()
        };
        let (id, like) = (field("ID"), field("ID_LIKE"));
        std::iter::once(id.as_str()).chain(like.split_whitespace()).find_map(|name| match name {
            "debian" | "ubuntu" | "linuxmint" | "pop" | "elementary" => Some(PackageManager::Apt),
            "fedora" | "rhel" | "centos" | "nobara" | "ultramarine" => Some(PackageManager::Dnf),
            "arch" | "manjaro" | "endeavouros" | "cachyos" => Some(PackageManager::Pacman),
            _ => None,
        })
    }

    /// This system's, read once. apt when it is not a known family.
    pub fn current() -> PackageManager {
        static CURRENT: OnceLock<PackageManager> = OnceLock::new();
        *CURRENT.get_or_init(|| {
            // In a Flatpak, /etc is the runtime's: the system's is under
            // /run/host.
            ["/run/host/os-release", "/etc/os-release", "/usr/lib/os-release"]
                .iter()
                .find_map(|p| std::fs::read_to_string(p).ok())
                .and_then(|text| PackageManager::from_os_release(&text))
                .unwrap_or(PackageManager::Apt)
        })
    }

    /// The package that brings `tool`.
    fn package(self, tool: Tool) -> &'static str {
        use PackageManager::*;
        use Tool::*;
        match (self, tool) {
            (Apt, Adb) => "adb",
            (Apt, Fastboot) => "fastboot",
            (Apt, Tshark) => "tshark",
            (Apt, V4l2loopback) | (Pacman, V4l2loopback) => "v4l2loopback-dkms",
            (Dnf, Adb | Fastboot) | (Pacman, Adb | Fastboot) => "android-tools",
            (Dnf, Tshark) | (Pacman, Tshark) => "wireshark-cli",
            // From RPM Fusion: it builds the module for each new kernel.
            (Dnf, V4l2loopback) => "akmod-v4l2loopback",
            (_, Scrcpy) => "scrcpy",
        }
    }

    /// The command that installs `tools` (each package once), such as
    /// `sudo dnf install android-tools`.
    pub fn install_command(self, tools: &[Tool]) -> String {
        let mut packages: Vec<&str> = Vec::new();
        for &tool in tools {
            let p = self.package(tool);
            if !packages.contains(&p) {
                packages.push(p);
            }
        }
        let list = packages.join(" ");
        match self {
            PackageManager::Apt => format!("sudo apt install {list}"),
            PackageManager::Pacman => format!("sudo pacman -S {list}"),
            // Fedora does not package scrcpy: its own instructions use this
            // COPR. akmod-v4l2loopback needs RPM Fusion, which is enabled
            // another way (a package), so it is only named.
            PackageManager::Dnf => {
                let copr = if tools.contains(&Tool::Scrcpy) { "sudo dnf copr enable zeno/scrcpy && " } else { "" };
                let fusion = if tools.contains(&Tool::V4l2loopback) { " (RPM Fusion)" } else { "" };
                format!("{copr}sudo dnf install {list}{fusion}")
            }
        }
    }
}

/// The command that installs `tools` on this system.
pub fn install_command(tools: &[Tool]) -> String {
    PackageManager::current().install_command(tools)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_from_os_release() {
        let fedora = "NAME=\"Fedora Linux\"\nVERSION=\"43 (Workstation Edition)\"\nID=fedora\nVERSION_ID=43\n";
        let mint = "NAME=\"Linux Mint\"\nID=linuxmint\nID_LIKE=\"ubuntu debian\"\n";
        let ubuntu = "ID=ubuntu\nID_LIKE=debian\n";
        let alma = "ID=\"almalinux\"\nID_LIKE=\"rhel centos fedora\"\n";
        let endeavour = "ID=endeavouros\nID_LIKE=arch\n";
        let suse = "ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n";
        assert_eq!(PackageManager::from_os_release(fedora), Some(PackageManager::Dnf));
        assert_eq!(PackageManager::from_os_release(mint), Some(PackageManager::Apt));
        assert_eq!(PackageManager::from_os_release(ubuntu), Some(PackageManager::Apt));
        assert_eq!(PackageManager::from_os_release(alma), Some(PackageManager::Dnf));
        assert_eq!(PackageManager::from_os_release(endeavour), Some(PackageManager::Pacman));
        assert_eq!(PackageManager::from_os_release(suse), None);
        assert_eq!(PackageManager::from_os_release(""), None);
        // VERSION_ID is not ID.
        assert_eq!(PackageManager::from_os_release("VERSION_ID=fedora\n"), None);
    }

    #[test]
    fn commands_per_family() {
        use PackageManager::*;
        use Tool::*;
        assert_eq!(Apt.install_command(&[Adb, Fastboot, Scrcpy]), "sudo apt install adb fastboot scrcpy");
        assert_eq!(Dnf.install_command(&[Adb]), "sudo dnf install android-tools");
        assert_eq!(Dnf.install_command(&[Adb, Fastboot]), "sudo dnf install android-tools", "one package for both");
        assert_eq!(Dnf.install_command(&[Adb, Fastboot, Scrcpy]), "sudo dnf copr enable zeno/scrcpy && sudo dnf install android-tools scrcpy");
        assert_eq!(Dnf.install_command(&[Tshark]), "sudo dnf install wireshark-cli");
        assert_eq!(Dnf.install_command(&[V4l2loopback]), "sudo dnf install akmod-v4l2loopback (RPM Fusion)");
        assert_eq!(Pacman.install_command(&[Fastboot, Tshark]), "sudo pacman -S android-tools wireshark-cli");
        assert_eq!(Apt.install_command(&[V4l2loopback]), "sudo apt install v4l2loopback-dkms");
    }
}
