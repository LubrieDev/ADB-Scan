//! Home screen (Overview with no device): the devices seen before and
//! reconnecting the wireless ones.
//!
//! ADB names a device by its serial number over USB but by `IP:port` over
//! Wi-Fi, and the port changes each time wireless debugging is turned on: the
//! same phone appears in the history under several serials. They are grouped
//! by the phone's own serial number (`ro.serialno`, remembered for each
//! wireless serial in `Settings::hardware_serials`; over USB it is the ADB
//! serial). Older wireless serials without it are grouped by the model identity
//! (`Settings::device_ids`: model and device code name), and joined to the
//! phone of that model only when there is just one: two identical phones stay
//! apart.

use std::collections::BTreeMap;

use crate::adb::Adb;
use crate::db::SeenDevice;
use crate::error::{Error, Result};
use crate::i18n::tr;
use crate::wireless;

/// One physical device seen before.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeDevice {
    /// Its serials, the most recent first.
    pub serials: Vec<String>,
    /// Last name recorded (model or marketing name).
    pub name: String,
    /// Seen over a USB cable.
    pub usb: bool,
    /// An Android emulator on this computer (no cable involved).
    pub emulator: bool,
    /// Last `IP:port` it was connected at over Wi-Fi.
    pub wireless_address: Option<String>,
    pub last_seen: Option<f64>,
    pub last_battery: Option<f64>,
}

/// A wireless serial in the `IP:port` form (`adb connect` accepts it).
pub fn is_address(serial: &str) -> bool {
    serial.rsplit_once(':').is_some_and(|(ip, port)| ip.parse::<std::net::Ipv4Addr>().is_ok() && port.parse::<u16>().is_ok())
}

/// A serial of a wireless connection (`IP:port` or an mDNS name).
pub fn is_wireless(serial: &str) -> bool {
    is_address(serial) || serial.contains("._adb-tls-connect.")
}

/// A serial ADB gives to an emulator on this computer.
pub fn is_emulator(serial: &str) -> bool {
    serial.starts_with("emulator-")
}

/// What ADB Scan remembers to tell devices apart (see the module docs).
pub struct Identities<'a> {
    /// Model identity of each serial (`Settings::device_ids`).
    pub ids: &'a BTreeMap<String, Vec<String>>,
    /// The phone's serial number of each wireless serial
    /// (`Settings::hardware_serials`).
    pub hardware: &'a BTreeMap<String, String>,
}

impl Identities<'_> {
    fn model(&self, serial: &str) -> Option<String> {
        match self.ids.get(serial) {
            Some(id) if id.len() >= 2 => Some(format!("{}|{}", id[0].to_lowercase(), id[1].to_lowercase())),
            _ => None,
        }
    }

    /// The phone's own serial number, when known.
    fn hardware_of(&self, serial: &str) -> Option<String> {
        self.hardware.get(serial).cloned().or_else(|| (!is_wireless(serial)).then(|| serial.to_string()))
    }

    /// The only phone of that model seen, if there is just one.
    fn only_phone_of(&self, model: &str) -> Option<String> {
        let mut found: Option<String> = None;
        for serial in self.ids.keys().chain(self.hardware.keys()) {
            if self.model(serial).as_deref() != Some(model) {
                continue;
            }
            if let Some(hw) = self.hardware_of(serial) {
                match &found {
                    Some(f) if *f != hw => return None,
                    _ => found = Some(hw),
                }
            }
        }
        found
    }

    /// The key that groups the serials of one device.
    pub fn key(&self, serial: &str) -> String {
        if let Some(hw) = self.hardware_of(serial) {
            return format!("hw|{hw}");
        }
        match self.model(serial) {
            Some(m) => match self.only_phone_of(&m) {
                Some(hw) => format!("hw|{hw}"),
                None => format!("model|{m}"),
            },
            None => format!("serial|{serial}"),
        }
    }
}

/// Every serial of a device, to forget it: those in the history and the
/// others of the same device in the settings (old Wi-Fi ports whose
/// connections were already pruned).
pub fn all_serials(d: &HomeDevice, known: &Identities) -> Vec<String> {
    let keys: Vec<String> = d.serials.iter().map(|s| known.key(s)).collect();
    let mut out = d.serials.clone();
    for serial in known.ids.keys().chain(known.hardware.keys()) {
        if !out.contains(serial) && keys.contains(&known.key(serial)) {
            out.push(serial.clone());
        }
    }
    out
}

/// Groups the history's serials into devices, keeping its order (most
/// recent first). Serials without a remembered identity stay on their own.
pub fn group(seen: Vec<SeenDevice>, known: &Identities) -> Vec<HomeDevice> {
    let key = |serial: &str| known.key(serial);
    let mut keys: Vec<String> = Vec::new();
    let mut out: Vec<HomeDevice> = Vec::new();
    for s in seen {
        let k = key(&s.serial);
        let idx = match keys.iter().position(|x| *x == k) {
            Some(i) => i,
            None => {
                keys.push(k);
                out.push(HomeDevice { serials: Vec::new(), name: String::new(), usb: false, emulator: false, wireless_address: None, last_seen: s.last_seen, last_battery: None });
                out.len() - 1
            }
        };
        let d = &mut out[idx];
        if d.name.is_empty() && !s.model.trim().is_empty() {
            d.name = s.model.trim().to_string();
        }
        if d.last_battery.is_none() {
            d.last_battery = s.last_battery;
        }
        if is_address(&s.serial) {
            if d.wireless_address.is_none() {
                d.wireless_address = Some(s.serial.clone());
            }
        } else if is_emulator(&s.serial) {
            d.emulator = true;
        } else if !is_wireless(&s.serial) {
            d.usb = true;
        }
        d.serials.push(s.serial);
    }
    for d in &mut out {
        if d.name.is_empty() {
            d.name = d.serials.first().cloned().unwrap_or_default();
        }
    }
    out
}

/// Connects again to a phone that was connected over Wi-Fi. The last address
/// is tried first; if wireless debugging was turned off and on (a new port),
/// the phone is looked for on the network (mDNS) by the same IP. Returns the
/// address connected to. Up to ~15 s.
pub fn reconnect(adb: &Adb, address: &str) -> Result<String> {
    let first = match adb.connect(address) {
        Ok(_) => return Ok(address.to_string()),
        Err(e) => e,
    };
    let ip = address.rsplit_once(':').map(|(ip, _)| ip).unwrap_or(address);
    let services = wireless::discover(Some(adb));
    if let Some(found) = wireless::connect_address_for(&services, ip).filter(|a| a != address) {
        adb.connect(&found)?;
        return Ok(found);
    }
    log::info!("reconnect {address}: {first}");
    Err(Error::Invalid(tr("The device was not found on the network. On the device, turn on Developer options → Wireless debugging, on the same Wi-Fi as this computer.").into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(serial: &str, model: &str, t: f64, battery: Option<f64>) -> SeenDevice {
        SeenDevice { serial: serial.into(), model: model.into(), last_seen: Some(t), last_battery: battery }
    }

    #[test]
    fn addresses() {
        assert!(is_address("192.168.1.35:38343"));
        assert!(!is_address("A1B2C3D4E5F6"));
        assert!(!is_address("emulator-5554"));
        assert!(is_wireless("adb-ZY22ABC-xyz._adb-tls-connect._tcp"));
        assert!(!is_wireless("R00A00BCDEF"));
    }

    fn moto() -> Vec<String> {
        vec!["moto e20".to_string(), "aruba".to_string()]
    }

    #[test]
    fn same_phone_under_several_serials() {
        let mut ids = BTreeMap::new();
        let hw = BTreeMap::new();
        ids.insert("192.168.1.35:38343".to_string(), moto());
        ids.insert("192.168.1.35:41000".to_string(), moto());
        ids.insert("SERIAL1".to_string(), vec!["NX809J".to_string(), "NX809J".to_string(), "qssi_64".to_string()]);
        let list = vec![
            seen("192.168.1.35:41000", "moto e20", 30.0, None),
            seen("SERIAL1", "NX809J", 20.0, Some(80.0)),
            seen("192.168.1.35:38343", "moto e20", 10.0, Some(9.0)),
            seen("UNKNOWN", "", 5.0, None),
        ];
        let g = group(list, &Identities { ids: &ids, hardware: &hw });
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].name, "moto e20");
        assert_eq!(g[0].serials.len(), 2);
        // The newest address, and the newest battery reading available.
        assert_eq!(g[0].wireless_address.as_deref(), Some("192.168.1.35:41000"));
        assert_eq!(g[0].last_battery, Some(9.0));
        assert!(!g[0].usb);
        assert!(g[1].usb && g[1].wireless_address.is_none());
        assert_eq!(g[2].name, "UNKNOWN");
        // An old port no longer in the history is forgotten too; not the other phone.
        ids.insert("192.168.1.35:5555".to_string(), moto());
        let known = Identities { ids: &ids, hardware: &hw };
        let all = all_serials(&g[0], &known);
        assert_eq!(all.len(), 3);
        assert!(all.contains(&"192.168.1.35:5555".to_string()) && !all.contains(&"SERIAL1".to_string()));
        assert_eq!(all_serials(&g[2], &known), vec!["UNKNOWN".to_string()]);
    }

    #[test]
    fn an_emulator_is_not_usb() {
        let (ids, hw) = (BTreeMap::new(), BTreeMap::new());
        let g = group(vec![seen("emulator-5554", "sdk", 1.0, None)], &Identities { ids: &ids, hardware: &hw });
        assert!(g[0].emulator && !g[0].usb);
    }

    #[test]
    fn two_identical_phones_stay_apart() {
        let mut ids = BTreeMap::new();
        let mut hw = BTreeMap::new();
        // Phone A over USB and over Wi-Fi; phone B only over Wi-Fi; an old
        // Wi-Fi port from before the serial number was remembered.
        for s in ["ZYA", "192.168.1.35:41000", "192.168.1.40:39000", "192.168.1.35:5555"] {
            ids.insert(s.to_string(), moto());
        }
        hw.insert("192.168.1.35:41000".to_string(), "ZYA".to_string());
        hw.insert("192.168.1.40:39000".to_string(), "ZYB".to_string());
        let list = vec![seen("192.168.1.40:39000", "moto e20", 30.0, None), seen("192.168.1.35:41000", "moto e20", 20.0, None), seen("ZYA", "moto e20", 10.0, None), seen("192.168.1.35:5555", "moto e20", 5.0, None)];
        let known = Identities { ids: &ids, hardware: &hw };
        let g = group(list, &known);
        // B, A (USB and Wi-Fi), and the old port: it could be either.
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].serials, vec!["192.168.1.40:39000".to_string()]);
        assert_eq!(g[1].serials.len(), 2);
        assert!(g[1].usb);
        // Forgetting B does not touch A.
        assert_eq!(all_serials(&g[0], &known), vec!["192.168.1.40:39000".to_string()]);
    }

    #[test]
    fn an_old_port_joins_the_only_phone_of_its_model() {
        let mut ids = BTreeMap::new();
        let mut hw = BTreeMap::new();
        ids.insert("192.168.1.35:41000".to_string(), moto());
        ids.insert("192.168.1.35:5555".to_string(), moto());
        hw.insert("192.168.1.35:41000".to_string(), "ZYA".to_string());
        let known = Identities { ids: &ids, hardware: &hw };
        let g = group(vec![seen("192.168.1.35:41000", "moto e20", 20.0, None), seen("192.168.1.35:5555", "moto e20", 10.0, None)], &known);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].serials.len(), 2);
    }
}
