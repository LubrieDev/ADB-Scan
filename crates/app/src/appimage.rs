//! Startup inside the AppImage (see `adbscan_core::appimage` and
//! `scripts/build-appimage.sh`).
//!
//! The AppImage brings its own GTK, whose data is not where GTK expects it.
//! The usual way is a start script that exports variables, but every program
//! ADB Scan opens (the browser, scrcpy, the terminal's shell) would inherit
//! them and load the wrong files. Here each variable is set only while the
//! library that reads it starts, and then put back. The bundled libraries
//! need no variable: the program carries their relative path (`DT_RPATH`).

use gtk::{gdk_pixbuf, gio};
use std::ffi::OsStr;

/// Points GLib and GdkPixbuf at the AppImage's files and clears the runtime's
/// variables. Nothing outside an AppImage. Called at the start of `main`,
/// before there are other threads.
pub fn prepare() {
    let Some(image) = adbscan_core::appimage::current() else { return };
    let lib = image.dir.join("usr/lib");
    // GTK's own settings: without its schemas the file chooser aborts.
    with_var("GSETTINGS_SCHEMA_DIR", image.dir.join("usr/share/glib-2.0/schemas").as_os_str(), || {
        gio::SettingsSchemaSource::default();
    });
    // The image loaders (SVG icons).
    with_var("GDK_PIXBUF_MODULE_FILE", lib.join("gdk-pixbuf/loaders.cache").as_os_str(), || {
        gdk_pixbuf::Pixbuf::formats();
    });
    // GIO's modules: the system's may need a newer GLib than the bundled one.
    with_var("GIO_MODULE_DIR", lib.join("gio/modules").as_os_str(), || {
        gio::Vfs::default();
    });
    for name in adbscan_core::appimage::RUNTIME_VARS {
        std::env::remove_var(name);
    }
}

fn with_var(name: &str, value: &OsStr, f: impl FnOnce()) {
    let before = std::env::var_os(name);
    std::env::set_var(name, value);
    f();
    match before {
        Some(v) => std::env::set_var(name, v),
        None => std::env::remove_var(name),
    }
}
