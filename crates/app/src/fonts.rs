//! The interface typeface, Fluvent (<https://github.com/LubrieDev/Fluvent>,
//! SIL Open Font License): Fluvent Sans Serif for the interface and Fluvent
//! Mono for the terminal, Logcat and other fixed-width text (see style.css).
//!
//! The files travel inside the program and are added for this process only:
//! nothing is installed on the system. If that fails, the CSS falls back to
//! the system's fonts.

use adbscan_core::paths;
use std::path::{Path, PathBuf};

macro_rules! font {
    ($name:literal) => {
        ($name, include_bytes!(concat!("../../../assets/fonts/", $name)))
    };
}

/// The variable fonts: every weight, 600 included, in one file per family.
#[cfg(unix)]
const FONTS: &[(&str, &[u8])] = &[font!("FluventSansSerif-Variable.ttf"), font!("FluventMono-Variable.ttf")];

/// On Windows, one file per weight.
#[cfg(windows)]
const FONTS: &[(&str, &[u8])] = &[
    font!("FluventSansSerif-Regular.ttf"),
    font!("FluventSansSerif-Medium.ttf"),
    font!("FluventSansSerif-Bold.ttf"),
    font!("FluventMono-Regular.ttf"),
    font!("FluventMono-Medium.ttf"),
    font!("FluventMono-Bold.ttf"),
];

/// The license goes with the files.
const LICENSE: (&str, &[u8]) = font!("OFL.txt");

/// Fluvent has no hinting instructions. With the desktop's hinting on, FreeType
/// would fit each letter to whole pixels and leave uneven gaps in small text.
#[cfg(unix)]
const NO_HINTING: &std::ffi::CStr = c"<?xml version='1.0'?><!DOCTYPE fontconfig SYSTEM 'urn:fontconfig:fonts.dtd'><fontconfig>\
<match target='font'><test name='family'><string>Fluvent Sans Serif</string></test>\
<edit name='hinting' mode='assign'><bool>false</bool></edit><edit name='hintstyle' mode='assign'><const>hintnone</const></edit></match>\
<match target='font'><test name='family'><string>Fluvent Mono</string></test>\
<edit name='hinting' mode='assign'><bool>false</bool></edit><edit name='hintstyle' mode='assign'><const>hintnone</const></edit></match>\
</fontconfig>";

/// Writes the fonts to the cache (only if they change) and adds them to this
/// process. Called on the main thread before GTK draws any text.
pub fn install() {
    let dir = paths::cache_dir().join("fonts");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        log::warn!("fonts: {}: {e}", dir.display());
        return;
    }
    write(&dir, LICENSE);
    #[cfg(unix)]
    if !turn_off_hinting() {
        log::warn!("fonts: could not turn off hinting for Fluvent");
    }
    for font in FONTS {
        let path = write(&dir, *font);
        if !add(&path) {
            log::warn!("fonts: could not add {}", path.display());
        }
    }
}

fn write(dir: &Path, (name, bytes): (&str, &[u8])) -> PathBuf {
    let path = dir.join(name);
    if std::fs::read(&path).map(|b| b != bytes).unwrap_or(true) {
        if let Err(e) = std::fs::write(&path, bytes) {
            log::warn!("fonts: {}: {e}", path.display());
        }
    }
    path
}

/// Adds [`NO_HINTING`] to this process's Fontconfig rules.
#[cfg(unix)]
fn turn_off_hinting() -> bool {
    use std::ffi::{c_int, c_uchar, c_void};
    #[link(name = "fontconfig")]
    extern "C" {
        fn FcConfigGetCurrent() -> *mut c_void;
        fn FcConfigParseAndLoadFromMemory(config: *mut c_void, buffer: *const c_uchar, complain: c_int) -> c_int;
    }
    // Safety: this function does not take a null config, so it is checked; it
    // belongs to Fontconfig. The buffer is a C string that lives as long as the
    // program.
    unsafe {
        let config = FcConfigGetCurrent();
        !config.is_null() && FcConfigParseAndLoadFromMemory(config, NO_HINTING.as_ptr().cast(), 1) != 0
    }
}

#[cfg(unix)]
fn add(path: &Path) -> bool {
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::os::unix::ffi::OsStrExt;
    // The same Fontconfig that Pango uses.
    #[link(name = "fontconfig")]
    extern "C" {
        fn FcConfigAppFontAddFile(config: *mut c_void, file: *const c_char) -> c_int;
    }
    let Ok(file) = CString::new(path.as_os_str().as_bytes()) else { return false };
    // Safety: a null config means the current one, and the path is a valid C
    // string that Fontconfig copies.
    unsafe { FcConfigAppFontAddFile(std::ptr::null_mut(), file.as_ptr()) != 0 }
}

#[cfg(windows)]
fn add(path: &Path) -> bool {
    use gtk::glib::translate::ToGlibPtr;
    use gtk::prelude::*;
    use std::ffi::{c_char, c_int, c_void, CString};
    // Pango 1.56 or newer, which is what the Windows build ships.
    #[link(name = "pango-1.0")]
    extern "C" {
        fn pango_font_map_add_font_file(map: *mut c_void, file: *const c_char, error: *mut *mut c_void) -> c_int;
    }
    let Some(file) = path.to_str().and_then(|p| CString::new(p).ok()) else { return false };
    let map = pangocairo::FontMap::default().upcast::<gtk::pango::FontMap>();
    let ptr: *mut gtk::pango::ffi::PangoFontMap = map.to_glib_none().0;
    // Safety: the font map is alive during the call, the path is a valid UTF-8
    // C string and a null error pointer is allowed.
    unsafe { pango_font_map_add_font_file(ptr.cast(), file.as_ptr(), std::ptr::null_mut()) != 0 }
}
