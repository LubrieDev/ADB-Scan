//! Devices: the ones connected now (choose which one ADB Scan shows,
//! disconnect the wireless ones), the ones seen before (reconnect the
//! wireless ones, see `adbscan_core::home`) and the ways to connect another.
//! The Overview's home screen reuses the last two while no device is selected.

use adbscan_core::home::{HomeDevice, Identities};
use adbscan_core::models::{AdbDevice, Transport};
use adbscan_core::usb::UsbMode;
use adbscan_core::{format, i18n::tr, t};
use adw::prelude::*;
use std::rc::Rc;

use crate::ctx::{Ctx, Event};
use crate::util;
use crate::window::Page;

pub struct Devices {
    ctx: Rc<Ctx>,
    root: gtk::ScrolledWindow,
    connected: gtk::ListBox,
    known: gtk::ListBox,
}

pub fn build(ctx: &Rc<Ctx>) -> Rc<dyn Page> {
    let content = util::vbox(18);

    let now = util::vbox(12);
    now.append(&util::label(tr("Connected now"), &["section-title"]));
    now.append(&description(tr("Choose the one ADB Scan shows. The wireless ones can be disconnected from here.")));
    let connected = boxed_list();
    now.append(&connected);
    content.append(&now);

    let (known_box, known) = known_section();
    content.append(&known_box);
    content.append(&connect_section(tr("Connect another device")));

    let this = Rc::new(Devices { ctx: ctx.clone(), root: util::page_scroller(&content, 1000), connected, known });
    this.refresh_connected();
    this
}

impl Devices {
    fn refresh_connected(&self) {
        fill_connected(&self.ctx, &self.connected);
    }
}

impl Page for Devices {
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }

    fn on_event(&self, ev: &Event) {
        if matches!(ev, Event::Devices | Event::Privacy) {
            self.refresh_connected();
            // The history is read only while the page is in view.
            if self.root.is_mapped() {
                load_known(&self.ctx, &self.known);
            }
        }
    }

    fn shown(&self) {
        self.refresh_connected();
        load_known(&self.ctx, &self.known);
    }
}

/// A section's description. It wraps: on one line it was wider than the window
/// and pushed the whole page out of it.
fn description(text: &str) -> gtk::Label {
    let l = util::label(text, &["dim"]);
    l.set_wrap(true);
    l
}

fn boxed_list() -> gtk::ListBox {
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    list
}

fn clear(list: &gtk::ListBox) {
    while let Some(c) = list.first_child() {
        list.remove(&c);
    }
}

fn escape(s: &str) -> String {
    gtk::glib::markup_escape_text(s).to_string()
}

fn pill(text: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    b.add_css_class("pill");
    b.set_valign(gtk::Align::Center);
    b
}

/// “In view” (the selected one) or a “View” button that selects it.
fn view_suffix(ctx: &Rc<Ctx>, row: &adw::ActionRow, serial: &str) {
    if ctx.selected_serial().as_deref() == Some(serial) {
        let l = util::label(tr("In view"), &["dim"]);
        l.set_valign(gtk::Align::Center);
        row.add_suffix(&l);
        row.add_suffix(&util::icon("adb-emblem-ok-symbolic"));
    } else {
        let b = pill(tr("View"));
        b.set_tooltip_text(Some(tr("Shows this device in ADB Scan")));
        let (ctx, serial) = (ctx.clone(), serial.to_string());
        b.connect_clicked(move |_| ctx.select(&serial));
        row.add_suffix(&b);
    }
}

fn fill_connected(ctx: &Rc<Ctx>, list: &gtk::ListBox) {
    clear(list);
    let devices = ctx.devices();
    // Phones on USB with debugging off: only the basic analysis.
    let basic: Vec<_> = ctx.usb_devices().into_iter().filter(|u| u.mode == UsbMode::Other).collect();
    if devices.is_empty() && basic.is_empty() {
        list.append(&adw::ActionRow::builder().title(tr("No device connected")).subtitle(tr("Reconnect one of yours below or connect another")).build());
        return;
    }
    for d in devices {
        list.append(&connected_row(ctx, &d));
    }
    for u in basic {
        let row = adw::ActionRow::builder().title(escape(&ctx.shown(&u.display_name()))).subtitle(tr("USB · debugging off")).build();
        row.add_prefix(&util::icon("adb-usb-symbolic"));
        let b = pill(tr("Basic analysis"));
        b.set_action_name(Some("win.go"));
        b.set_action_target_value(Some(&"basic".to_variant()));
        row.add_suffix(&b);
        list.append(&row);
    }
}

fn connected_row(ctx: &Rc<Ctx>, d: &AdbDevice) -> adw::ActionRow {
    let via = match d.transport {
        Transport::Usb => "USB",
        Transport::Tcp => "Wi-Fi",
        Transport::Emulator => tr("Emulator"),
    };
    let row = adw::ActionRow::builder()
        .title(escape(&ctx.device_label(d)))
        .subtitle(escape(&format!("{via} · {} · {}", d.state_label(), ctx.shown_value(&d.serial))))
        .build();
    row.add_prefix(&util::icon(if d.is_wireless() { "adb-wifi-symbolic" } else { "adb-smartphone-symbolic" }));
    view_suffix(ctx, &row, &d.serial);
    if d.is_wireless() {
        let b = util::icon_button("adb-circle-x-symbolic", tr("Disconnect"));
        b.add_css_class("flat");
        b.set_valign(gtk::Align::Center);
        let (ctx, serial) = (ctx.clone(), d.serial.clone());
        b.connect_clicked(move |b| {
            let Some(adb) = ctx.adb() else {
                return;
            };
            b.set_sensitive(false);
            let (ctx, s, serial) = (ctx.clone(), serial.clone(), serial.clone());
            util::run_bg(
                move || adb.disconnect(&s),
                move |r| {
                    ctx.audit("adb_disconnect", Some(&serial), r.is_ok(), r.as_ref().err().map(|e| e.to_string()).as_deref());
                    ctx.refresh_devices();
                },
            );
        });
        row.add_suffix(&b);
    }
    row
}

/// “Connect a device”: USB, Wi-Fi (QR) and, where USB is read directly, the
/// basic analysis.
pub fn connect_section(title: &str) -> gtk::Box {
    let section = util::vbox(12);
    section.append(&util::label(title, &["section-title"]));
    let ways = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).min_children_per_line(1).max_children_per_line(3).column_spacing(12).row_spacing(12).build();
    let mut cards = vec![
        (
            "adb-usb-symbolic",
            tr("With a USB cable"),
            tr("Turn on Developer options → USB debugging on the device, plug it in and accept the prompt on its screen."),
            tr("Step by step"),
            "win.connect",
            "usb",
        ),
        (
            "adb-wifi-symbolic",
            tr("Over Wi-Fi"),
            tr("Android 11 or later: pair it once with a QR code; then it connects without cables on the same network."),
            tr("Pair with a QR code"),
            "win.connect",
            "qr",
        ),
    ];
    // The basic analysis reads USB directly: not on Windows.
    if adbscan_core::usb::HOST_USB {
        cards.push((
            "adb-search-symbolic",
            tr("Without debugging"),
            tr("Plug it in with “File transfer” on: model, battery and storage without turning anything on in the device."),
            tr("Basic analysis"),
            "win.go",
            "basic",
        ));
    }
    for (icon, title, desc, button, action, target) in cards {
        let card = util::vbox(8);
        card.add_css_class("card");
        card.add_css_class("stat-card");
        let head = util::hbox(8);
        let i = util::icon(icon);
        i.add_css_class("stat-icon");
        head.append(&i);
        let t = util::label(title, &["heading"]);
        t.set_wrap(true);
        head.append(&t);
        card.append(&head);
        let d = util::label(desc, &["dim"]);
        d.set_wrap(true);
        // A small natural width lets the three cards share a row.
        d.set_width_chars(24);
        d.set_max_width_chars(32);
        d.set_vexpand(true);
        d.set_valign(gtk::Align::Start);
        card.append(&d);
        let b = gtk::Button::with_label(button);
        b.add_css_class("pill");
        b.set_halign(gtk::Align::Start);
        b.set_action_name(Some(action));
        b.set_action_target_value(Some(&target.to_variant()));
        card.append(&b);
        ways.append(&card);
    }
    section.append(&ways);
    section
}

/// “Your devices”: its title, description and the list to fill with
/// [`load_known`].
pub fn known_section() -> (gtk::Box, gtk::ListBox) {
    let section = util::vbox(12);
    section.append(&util::label(tr("Your devices"), &["section-title"]));
    section.append(&description(tr("Devices connected to ADB Scan before. The ones that were on Wi-Fi can be reconnected from here.")));
    let list = boxed_list();
    section.append(&list);
    (section, list)
}

/// Fills “Your devices” from the local history (in the background).
pub fn load_known(ctx: &Rc<Ctx>, list: &gtk::ListBox) {
    let Some(history) = ctx.history.clone() else {
        fill_known(ctx, list, Vec::new());
        return;
    };
    let (ids, hardware) = {
        let s = ctx.settings.borrow();
        (s.device_ids.clone(), s.hardware_serials.clone())
    };
    let (ctx, list) = (ctx.clone(), list.clone());
    util::run_bg(
        move || history.seen_devices(50).map(|s| adbscan_core::home::group(s, &adbscan_core::home::Identities { ids: &ids, hardware: &hardware })).unwrap_or_default(),
        move |devices| fill_known(&ctx, &list, devices),
    );
}

/// The connected serial of a known device: one of its serials, the same
/// phone under another serial (its serial number, see `home`), or, while a
/// new wireless connection is not identified yet, the same IP on another port.
fn connected_serial(d: &HomeDevice, connected: &[AdbDevice], known: &Identities) -> Option<String> {
    let keys: Vec<String> = d.serials.iter().map(|s| known.key(s)).collect();
    let ip = |s: &str| s.rsplit_once(':').map(|(ip, _)| ip.to_string());
    let known_ip = d.wireless_address.as_deref().and_then(ip);
    connected
        .iter()
        .find(|c| {
            if d.serials.contains(&c.serial) {
                return true;
            }
            let k = known.key(&c.serial);
            if k.starts_with("hw|") {
                // Identified: another phone may have been given that IP.
                return keys.contains(&k);
            }
            adbscan_core::home::is_address(&c.serial) && known_ip.is_some() && ip(&c.serial) == known_ip
        })
        .map(|c| c.serial.clone())
}

fn fill_known(ctx: &Rc<Ctx>, list: &gtk::ListBox, devices: Vec<HomeDevice>) {
    clear(list);
    if devices.is_empty() {
        list.append(&adw::ActionRow::builder().title(tr("None yet: the ones you connect will appear here.")).build());
        return;
    }
    let connected = ctx.devices();
    let (ids, hardware) = {
        let s = ctx.settings.borrow();
        (s.device_ids.clone(), s.hardware_serials.clone())
    };
    let known = Identities { ids: &ids, hardware: &hardware };
    for d in devices {
        let nickname = {
            let s = ctx.settings.borrow();
            d.serials.iter().find_map(|serial| s.nickname(serial).map(String::from))
        };
        let name = ctx.shown_device_name(&nickname.unwrap_or_else(|| d.name.clone()));
        let now = connected_serial(&d, &connected, &known);
        let mut sub: Vec<String> = Vec::new();
        let mut how = Vec::new();
        if d.usb {
            how.push("USB");
        }
        if d.wireless_address.is_some() {
            how.push("Wi-Fi");
        }
        if d.emulator {
            how.push(tr("Emulator"));
        }
        if !how.is_empty() {
            sub.push(how.join(" · "));
        }
        if now.is_some() {
            sub.push(tr("connected now").to_string());
        } else {
            sub.push(t!("seen {}", format::relative_time(d.last_seen)));
            if let Some(b) = d.last_battery {
                sub.push(t!("battery then {}", format::percent(Some(b))));
            }
        }
        let row = adw::ActionRow::builder().title(escape(&name)).subtitle(escape(&sub.join(" · "))).build();
        row.add_prefix(&util::icon("adb-smartphone-symbolic"));
        if let Some(serial) = now {
            view_suffix(ctx, &row, &serial);
        } else {
            if let Some(address) = d.wireless_address.clone() {
                let b = pill(tr("Reconnect"));
                b.set_tooltip_text(Some(tr("Connects again over Wi-Fi. Wireless debugging must be on in the device.")));
                let (ctx, name) = (ctx.clone(), name.clone());
                b.connect_clicked(move |b| reconnect(&ctx, b, &address, &name));
                row.add_suffix(&b);
            } else if !d.emulator {
                row.set_tooltip_text(Some(tr("Connect it with the cable")));
            }
            // Only when it is not connected: its open session would be left
            // half deleted.
            let b = util::icon_button("adb-edit-delete-symbolic", tr("Forget this device"));
            b.add_css_class("flat");
            b.set_valign(gtk::Align::Center);
            let (ctx, list) = (ctx.clone(), list.clone());
            b.connect_clicked(move |b| forget(&ctx, b, &list, &d, &name));
            row.add_suffix(&b);
        }
        list.append(&row);
    }
}

/// Deletes what ADB Scan saved of a device, after confirming. Nothing changes
/// in the device itself.
fn forget(ctx: &Rc<Ctx>, button: &gtk::Button, list: &gtk::ListBox, d: &HomeDevice, name: &str) {
    let serials = {
        let s = ctx.settings.borrow();
        adbscan_core::home::all_serials(d, &adbscan_core::home::Identities { ids: &s.device_ids, hardware: &s.hardware_serials })
    };
    let (ctx, list) = (ctx.clone(), list.clone());
    util::confirm(
        button,
        &t!("Forget {}?", name),
        tr("ADB Scan deletes what it saved of this device on this computer: its connections, battery history, security reports, settings snapshots, operations log, nickname and remembered addresses. Logcat captures saved on disk are kept. Nothing changes in the device; if you connect it again it appears again."),
        tr("Forget"),
        true,
        move || {
            ctx.settings.borrow_mut().forget_device(&serials);
            ctx.save_settings();
            let history = ctx.history.clone();
            util::run_bg(
                move || {
                    for s in &serials {
                        let _ = adbscan_core::settings_snapshot::delete(s);
                    }
                    history.map(|h| h.forget_serials(&serials))
                },
                move |r| {
                    match r {
                        Some(Err(e)) => ctx.toast(&t!("Could not delete its history: {}", e)),
                        _ => ctx.toast(tr("Device forgotten")),
                    }
                    load_known(&ctx, &list);
                },
            );
        },
    );
}

fn reconnect(ctx: &Rc<Ctx>, button: &gtk::Button, address: &str, name: &str) {
    let Some(adb) = ctx.adb() else {
        ctx.toast(tr("ADB not found"));
        return;
    };
    button.set_sensitive(false);
    button.set_label(tr("Connecting…"));
    let (ctx, b, addr, name) = (ctx.clone(), button.clone(), address.to_string(), name.to_string());
    util::run_bg(
        move || adbscan_core::home::reconnect(&adb, &addr),
        move |r| {
            b.set_sensitive(true);
            b.set_label(tr("Reconnect"));
            match r {
                Ok(addr) => {
                    {
                        let mut s = ctx.settings.borrow_mut();
                        s.wireless_history.retain(|a| *a != addr);
                        s.wireless_history.insert(0, addr.clone());
                        s.wireless_history.truncate(8);
                    }
                    ctx.save_settings();
                    ctx.audit("adb_wifi", Some(&addr), true, Some("reconnect"));
                    ctx.toast(&t!("{} connected over Wi-Fi", name));
                    ctx.refresh_devices();
                }
                Err(e) => {
                    ctx.audit("adb_wifi", None, false, Some(&e.to_string()));
                    ctx.toast(&e.to_string());
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use adbscan_core::models::DeviceState;
    use std::collections::BTreeMap;

    fn known(serials: &[&str], wireless: Option<&str>) -> HomeDevice {
        HomeDevice { serials: serials.iter().map(|s| s.to_string()).collect(), name: "x".into(), usb: false, emulator: false, wireless_address: wireless.map(String::from), last_seen: None, last_battery: None }
    }

    #[test]
    fn known_device_connected_on_a_new_port() {
        let (ids, mut hardware) = (BTreeMap::new(), BTreeMap::new());
        let moto = known(&["192.168.1.35:38343"], Some("192.168.1.35:38343"));
        let now = vec![AdbDevice::new("SERIAL1", DeviceState::Device), AdbDevice::new("192.168.1.35:41000", DeviceState::Device)];
        let ids_only = Identities { ids: &ids, hardware: &hardware };
        // Not identified yet: the same IP.
        assert_eq!(connected_serial(&moto, &now, &ids_only).as_deref(), Some("192.168.1.35:41000"));
        let usb = known(&["SERIAL1"], None);
        assert_eq!(connected_serial(&usb, &now, &ids_only).as_deref(), Some("SERIAL1"));
        let other = known(&["R92X"], Some("192.168.1.50:5555"));
        assert_eq!(connected_serial(&other, &now, &ids_only), None);
        // The router gave the moto's old IP to another phone.
        hardware.insert("192.168.1.35:38343".to_string(), "ZY22".to_string());
        hardware.insert("192.168.1.35:41000".to_string(), "OTHER".to_string());
        let both = Identities { ids: &ids, hardware: &hardware };
        assert_eq!(connected_serial(&moto, &now, &both), None);
        hardware.insert("192.168.1.35:41000".to_string(), "ZY22".to_string());
        let same = Identities { ids: &ids, hardware: &hardware };
        assert_eq!(connected_serial(&moto, &now, &same).as_deref(), Some("192.168.1.35:41000"));
    }
}
