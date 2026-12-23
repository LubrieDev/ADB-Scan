//! Icons with meaningful motion, in the style of the Design icons (1.65-unit
//! stroke on a 28 × 24 canvas, round caps and joins).
//!
//! GTK 4 paints symbolic icons as a texture: CSS cannot reach the strokes
//! inside the SVG. That is why:
//!
//! - [`PackageIcon`] draws the box with Cairo and animates its flaps.
//! - [`TerminalIcon`] stacks two SVGs (frame with `>` and cursor `_`) and CSS
//!   only blinks the cursor layer.
//! - [`set_busy`] spins a button's icon (`-gtk-icon-transform`).
//! - [`SectionIcon`]: when a section opens, its icon switches to the active
//!   variant if there is one (folder → open folder, shield → shield with
//!   check…) and plays a gesture once that says what it is (the phone vibrates,
//!   the pulse beats, the USB plugs in…). The Wi-Fi arcs light up one after
//!   another.
//!
//! The light that follows the pointer and the click ripple ([`glow_button`],
//! [`light_layer`]) have their own switch, “Light under the pointer” ([`set_pointer_glow`]), off by
//! default.
//!
//! No animation moves on its own: all of them respond to a state change
//! (selection, active page, reload in progress). With “Animations” turned off
//! or the system's reduced motion (`gtk-enable-animations`), libadwaita jumps
//! to the final state and GTK does not run CSS animations.

use adw::prelude::*;
use gtk::cairo;
use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

// ---------------------------------------------------------------------------
// App box (Design's “package”) that opens when selected
// ---------------------------------------------------------------------------

type Pt = (f64, f64);

// Geometry of Design's “package” on its 28 × 24 canvas.
const TOP: Pt = (14.0, 3.5);
const RIGHT: Pt = (22.0, 7.7);
const RIGHT_LOW: Pt = (22.0, 16.3);
const BOTTOM: Pt = (14.0, 20.5);
const LEFT_LOW: Pt = (6.0, 16.3);
const LEFT: Pt = (6.0, 7.7);
const FRONT: Pt = (14.0, 12.0);
/// Seam between the two flaps (halves of the back-left and front-right edges).
const SEAM_A: Pt = (10.0, 5.6);
const SEAM_B: Pt = (18.0, 9.85);
/// End of the tape that hangs from the seam while the box is closed.
const TAPE: Pt = (18.0, 13.0);
const STROKE: f64 = 1.65;
/// Middle of the canvas and side of the square the icons are cut to (`SIDE` in
/// scripts/import-icons.py).
const CENTER: Pt = (14.0, 12.0);
const SIDE: f64 = 21.0;
/// On-screen height of an upright flap (its projected side).
const FLAP_UP: f64 = 4.1;
/// Maximum opening of each flap. The front flap turns almost edge-on to the
/// isometric view: past vertical its projection narrows (at 115° it keeps 39 %
/// of its area), so it stays raised (100°, ~70 %). The back flap reads well
/// when opened further.
const FRONT_MAX: f64 = 100.0 * PI / 180.0;
const BACK_MAX: f64 = 120.0 * PI / 180.0;

fn sub(a: Pt, b: Pt) -> Pt {
    (a.0 - b.0, a.1 - b.1)
}
fn lerp(a: Pt, b: Pt, t: f64) -> Pt {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// Position of the free edge of a flap rotating `angle` about its hinge: lying
/// flat (`d`) to upright (`up`) and beyond.
fn rotate(hinge: Pt, d: Pt, angle: f64) -> Pt {
    let (c, s) = (angle.cos(), angle.sin());
    (hinge.0 + c * d.0, hinge.1 + c * d.1 - s * FLAP_UP)
}

/// Corners of the two flaps for a pair of angles: (front, back).
fn flaps(a: f64, b: f64) -> ([Pt; 4], [Pt; 4]) {
    // Front left: hinge LEFT→FRONT, opens forwards.
    let fa = [LEFT, FRONT, rotate(FRONT, sub(SEAM_B, FRONT), a), rotate(LEFT, sub(SEAM_A, LEFT), a)];
    // Back right: hinge TOP→RIGHT, opens backwards.
    let fb = [TOP, RIGHT, rotate(RIGHT, sub(SEAM_B, RIGHT), b), rotate(TOP, sub(SEAM_A, TOP), b)];
    (fa, fb)
}

fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Angles of each flap for a progress of 0..1: the back flap opens first.
fn angles(p: f64) -> (f64, f64) {
    let back = ease_out_cubic(p * 1.25) * BACK_MAX;
    let front = ease_out_cubic((p - 0.2) * 1.25) * FRONT_MAX;
    (front, back)
}

/// Framing (centre, side) in canvas units. Closed is that of the other icons;
/// open zooms out just enough for the flaps to fit.
fn view(p: f64) -> (Pt, f64) {
    static OPEN: std::sync::LazyLock<(Pt, f64)> = std::sync::LazyLock::new(|| {
        let (a, b) = angles(1.0);
        let (fa, fb) = flaps(a, b);
        let pts: Vec<Pt> = fa.iter().chain(fb.iter()).copied().chain([TOP, RIGHT, RIGHT_LOW, BOTTOM, LEFT_LOW, LEFT]).collect();
        // Half a stroke + half a pixel of margin.
        let m = 1.3;
        let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.0 - m), hi.max(p.0 + m)));
        let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.1 - m), hi.max(p.1 + m)));
        let side = (x1 - x0).max(y1 - y0).max(SIDE);
        (((x0 + x1) / 2.0, (y0 + y1) / 2.0), side)
    });
    let t = ease_out_cubic(p);
    let (c, side) = *OPEN;
    (lerp(CENTER, c, t), SIDE + (side - SIDE) * t)
}

fn polygon(cr: &cairo::Context, pts: &[Pt]) {
    cr.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        cr.line_to(p.0, p.1);
    }
    cr.close_path();
}

fn draw_box(cr: &cairo::Context, p: f64) {
    cr.set_line_width(STROKE);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    // Body: outline, front edges of the lid and centre edge.
    polygon(cr, &[TOP, RIGHT, RIGHT_LOW, BOTTOM, LEFT_LOW, LEFT]);
    cr.move_to(LEFT.0, LEFT.1);
    cr.line_to(FRONT.0, FRONT.1);
    cr.line_to(RIGHT.0, RIGHT.1);
    cr.move_to(FRONT.0, FRONT.1);
    cr.line_to(BOTTOM.0, BOTTOM.1);
    if p <= 0.001 {
        // Closed: exactly the icon (the seam between the flaps and its tape).
        cr.move_to(SEAM_A.0, SEAM_A.1);
        cr.line_to(SEAM_B.0, SEAM_B.1);
        cr.line_to(TAPE.0, TAPE.1);
        let _ = cr.stroke();
        return;
    }
    let _ = cr.stroke();
    let (a, b) = angles(p);
    let (fa, fb) = flaps(a, b);
    // Each flap covers what lies behind it: its inside is cleared and its edge
    // is stroked. Order: back flap, then front flap.
    for flap in [fb, fa] {
        cr.save().ok();
        cr.set_operator(cairo::Operator::Clear);
        polygon(cr, &flap);
        let _ = cr.fill();
        cr.restore().ok();
        polygon(cr, &flap);
        let _ = cr.stroke();
    }
}

struct BoxState {
    progress: Cell<f64>,
    open: Cell<bool>,
    anim: RefCell<Option<adw::TimedAnimation>>,
}

/// Box that opens when its app is selected.
#[derive(Clone)]
pub struct PackageIcon {
    pub widget: gtk::DrawingArea,
    state: Rc<BoxState>,
}

impl PackageIcon {
    pub fn new(pixel_size: i32) -> Self {
        let widget = gtk::DrawingArea::builder().content_width(pixel_size).content_height(pixel_size).valign(gtk::Align::Center).build();
        widget.add_css_class("box-icon");
        let state = Rc::new(BoxState { progress: Cell::new(0.0), open: Cell::new(false), anim: RefCell::new(None) });
        let s = state.clone();
        widget.set_draw_func(move |w, cr, width, height| {
            let p = s.progress.get();
            let (center, side) = view(p);
            let scale = f64::from(width.min(height)) / side;
            cr.translate(f64::from(width) / 2.0, f64::from(height) / 2.0);
            cr.scale(scale, scale);
            cr.translate(-center.0, -center.1);
            let c = w.color();
            cr.set_source_rgba(c.red().into(), c.green().into(), c.blue().into(), c.alpha().into());
            draw_box(cr, p);
        });
        Self { widget, state }
    }

    /// Opens or closes the box. Without `animate` (recycled list rows) it
    /// changes instantly.
    pub fn set_open(&self, open: bool, animate: bool) {
        if self.state.open.replace(open) == open && self.state.anim.borrow().is_none() {
            return;
        }
        if let Some(a) = self.state.anim.take() {
            a.pause();
        }
        let target = if open { 1.0 } else { 0.0 };
        if !animate || !self.widget.is_mapped() {
            self.state.progress.set(target);
            self.widget.queue_draw();
            return;
        }
        let s = self.state.clone();
        let w = self.widget.clone();
        let cb = adw::CallbackAnimationTarget::new(move |v| {
            s.progress.set(v);
            w.queue_draw();
        });
        let from = self.state.progress.get();
        // Opening takes a little longer than closing: the flaps travel further.
        let ms = ((if open { 320.0 } else { 220.0 }) * (target - from).abs()).max(60.0) as u32;
        let anim = adw::TimedAnimation::builder().widget(&self.widget).value_from(from).value_to(target).duration(ms).easing(adw::Easing::Linear).target(&cb).build();
        let s = self.state.clone();
        anim.connect_done(move |_| {
            s.anim.take();
        });
        anim.play();
        *self.state.anim.borrow_mut() = Some(anim);
    }
}

// ---------------------------------------------------------------------------
// Terminal with a blinking cursor
// ---------------------------------------------------------------------------

/// Two-layer terminal icon: the frame with a fixed `>` and the `_` cursor,
/// which blinks only while the Terminal section is open.
#[derive(Clone)]
pub struct TerminalIcon {
    pub widget: gtk::Overlay,
    cursor: gtk::Image,
}

impl TerminalIcon {
    pub fn new() -> Self {
        let frame = gtk::Image::from_icon_name("adb-square-terminal-frame-symbolic");
        let cursor = gtk::Image::from_icon_name("adb-square-terminal-cursor-symbolic");
        cursor.add_css_class("terminal-cursor");
        // The cursor must not receive events or take up space of its own.
        cursor.set_can_target(false);
        let widget = gtk::Overlay::builder().child(&frame).build();
        widget.add_overlay(&cursor);
        Self { widget, cursor }
    }

    /// Starts blinking. When the class is removed, GTK stops the animation and
    /// the cursor instantly returns to its normal opacity.
    pub fn set_active(&self, active: bool) {
        if active {
            self.cursor.add_css_class("blinking");
        } else {
            self.cursor.remove_css_class("blinking");
        }
    }
}

// ---------------------------------------------------------------------------
// Gesture of each sidebar section
// ---------------------------------------------------------------------------

/// Icon of the “active” variant for a section: the sidebar icon switches
/// to it while the section is open (the folder opens, the shield shows the
/// check…).
fn active_icon(section: &str) -> Option<&'static str> {
    Some(match section {
        "dashboard" => "adb-layout-grid-symbolic",
        "device" => "adb-vibrate-symbolic",
        "performance" => "adb-heart-pulse-symbolic",
        "battery" => "adb-battery-charging-symbolic",
        "files" => "adb-folder-open-symbolic",
        "mirror" => "adb-monitor-play-symbolic",
        "logcat" => "adb-scroll-text-symbolic",
        "security" => "adb-shield-check-symbolic",
        _ => return None,
    })
}

/// Icon of a sidebar section. With the section open (class `play`): if it has
/// an active variant, it crossfades to it and stays that way for the visit;
/// it also plays its CSS gesture once (`anim-<section>` in style.css). Network
/// is layered: the Wi-Fi arcs light up one after another.
#[derive(Clone)]
pub struct SectionIcon {
    pub widget: gtk::Widget,
}

impl SectionIcon {
    pub fn new(section: &str, icon_name: &str) -> Self {
        let overlay = |base: &gtk::Image, layers: &[gtk::Image]| {
            let o = gtk::Overlay::builder().child(base).build();
            for l in layers {
                l.set_can_target(false);
                o.add_overlay(l);
            }
            o.upcast::<gtk::Widget>()
        };
        let widget = if section == "network" {
            let img = |name: &str, class: &str| {
                let i = gtk::Image::from_icon_name(name);
                i.add_css_class(class);
                i
            };
            let base = img("adb-wifi-dot-symbolic", "l0");
            overlay(&base, &[img("adb-wifi-arc1-symbolic", "l1"), img("adb-wifi-arc2-symbolic", "l2"), img("adb-wifi-arc3-symbolic", "l3")])
        } else if let Some(active) = active_icon(section) {
            let off = gtk::Image::from_icon_name(icon_name);
            off.add_css_class("off");
            let on = gtk::Image::from_icon_name(active);
            on.add_css_class("on");
            let w = overlay(&off, &[on]);
            w.add_css_class("swap");
            w
        } else {
            gtk::Image::from_icon_name(icon_name).upcast()
        };
        widget.add_css_class("section-icon");
        widget.add_css_class(&format!("anim-{section}"));
        Self { widget }
    }

    pub fn set_active(&self, active: bool) {
        if active {
            self.widget.add_css_class("play");
        } else {
            self.widget.remove_css_class("play");
        }
    }
}

// ---------------------------------------------------------------------------
// Refresh buttons that spin while they work
// ---------------------------------------------------------------------------

/// Spins the button's icon while a reload lasts.
pub fn set_busy(button: &impl IsA<gtk::Widget>, busy: bool) {
    let b = button.as_ref();
    if busy {
        b.add_css_class("busy");
    } else {
        b.remove_css_class("busy");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_flaps_match_the_top_face() {
        let (fa, fb) = flaps(0.0, 0.0);
        let close = |a: Pt, b: Pt| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9;
        // Lying flat, their free edges match the seam.
        assert!(close(fa[2], SEAM_B) && close(fa[3], SEAM_A));
        assert!(close(fb[2], SEAM_B) && close(fb[3], SEAM_A));
    }

    #[test]
    fn open_box_fits_its_view() {
        let (center, side) = view(1.0);
        let (a, b) = angles(1.0);
        let (fa, fb) = flaps(a, b);
        for p in fa.iter().chain(fb.iter()) {
            assert!((p.0 - center.0).abs() + 1.0 <= side / 2.0 && (p.1 - center.1).abs() + 1.0 <= side / 2.0, "{p:?} outside {center:?}/{side}");
        }
        // Closed does not zoom out at all: same size as the other icons.
        assert_eq!(view(0.0), (CENTER, SIDE));
        // Zoom out just enough: less than 25 %.
        assert!(side < SIDE * 1.25);
    }

    #[test]
    fn back_flap_opens_first() {
        let (front, back) = angles(0.3);
        assert!(back > front);
        assert_eq!(angles(1.0), (FRONT_MAX, BACK_MAX));
        assert_eq!(angles(0.0), (0.0, 0.0));
    }
}

// ---------------------------------------------------------------------------
// The “Light under the pointer” switch
// ---------------------------------------------------------------------------

thread_local! {
    static POINTER_GLOW: Cell<bool> = const { Cell::new(false) };
}

/// Whether cards, buttons and header icons light up under the pointer, and
/// clicks send a ripple.
fn pointer_glow() -> bool {
    POINTER_GLOW.get()
}

/// Turns the light under the pointer on or off. Open windows carry the
/// `pointer-glow` class while it is on: style.css drops the header icons' own
/// hover background then, since the glow replaces it. Lights already shown
/// fade out on the next pointer move.
pub fn set_pointer_glow(on: bool) {
    POINTER_GLOW.set(on);
    for w in gtk::Window::list_toplevels() {
        if on {
            w.add_css_class("pointer-glow");
        } else {
            w.remove_css_class("pointer-glow");
        }
    }
}

// ---------------------------------------------------------------------------
// Header icon buttons: a soft light that follows the pointer
// ---------------------------------------------------------------------------

/// Wraps a header icon button (plain icon, no chip) in an overlay that, on
/// hover, shows a faint circle and a radial glow centred on the pointer. Only
/// the area around the cursor lights up, and the glow moves with it.
///
/// The glow is drawn on top with the foreground colour, so it lightens on the
/// dark theme and shades on the light one. It fades in and out with a
/// libadwaita animation (instant with animations turned off) and takes no
/// input: clicks, tooltips and accessibility stay on the button.
pub fn glow_button(button: &impl IsA<gtk::Widget>) -> gtk::Overlay {
    let button = button.as_ref();
    button.add_css_class("glow-button");
    if let Some(b) = button.downcast_ref::<gtk::Button>() {
        b.set_has_frame(false);
    } else if let Some(m) = button.downcast_ref::<gtk::MenuButton>() {
        m.set_has_frame(false);
    }
    button.set_valign(gtk::Align::Center);

    let area = gtk::DrawingArea::new();
    area.set_can_target(false);
    area.set_can_focus(false);
    // Pointer position (in the button's coordinates) and glow strength 0..=1.
    let pos = Rc::new(Cell::new((0.0f64, 0.0f64)));
    let level = Rc::new(Cell::new(0.0f64));
    {
        let (pos, level) = (pos.clone(), level.clone());
        area.set_draw_func(move |area, cr, w, h| {
            let k = level.get();
            if k <= 0.0 {
                return;
            }
            let (w, h) = (w as f64, h as f64);
            let r = w.min(h) / 2.0;
            let c = area.color();
            let (fr, fg, fb) = (c.red() as f64, c.green() as f64, c.blue() as f64);
            cr.arc(w / 2.0, h / 2.0, r, 0.0, 2.0 * PI);
            cr.clip();
            // The shape: a faint disc over the whole button.
            cr.set_source_rgba(fr, fg, fb, 0.05 * k);
            let _ = cr.paint();
            // The light: brightest under the pointer, gone a little past the edge.
            let (x, y) = pos.get();
            let glow = cairo::RadialGradient::new(x, y, 0.0, x, y, r * 1.5);
            glow.add_color_stop_rgba(0.0, fr, fg, fb, 0.20 * k);
            glow.add_color_stop_rgba(0.45, fr, fg, fb, 0.08 * k);
            glow.add_color_stop_rgba(1.0, fr, fg, fb, 0.0);
            let _ = cr.set_source(&glow);
            let _ = cr.paint();
        });
    }

    let anim: Rc<RefCell<Option<adw::TimedAnimation>>> = Rc::new(RefCell::new(None));
    let fade = {
        let (area, level, anim) = (area.clone(), level.clone(), anim.clone());
        move |to: f64, ms: u32| {
            if let Some(a) = anim.borrow_mut().take() {
                a.pause();
            }
            let (a2, l2) = (area.clone(), level.clone());
            let cb = adw::CallbackAnimationTarget::new(move |v| {
                l2.set(v);
                a2.queue_draw();
            });
            let a = adw::TimedAnimation::builder().widget(&area).value_from(level.get()).value_to(to).duration(ms).easing(adw::Easing::EaseOutCubic).target(&cb).build();
            a.play();
            *anim.borrow_mut() = Some(a);
        }
    };
    let motion = gtk::EventControllerMotion::new();
    {
        let (pos, fade) = (pos.clone(), fade.clone());
        motion.connect_enter(move |_, x, y| {
            pos.set((x, y));
            if pointer_glow() {
                fade(1.0, 90);
            }
        });
    }
    {
        let (pos, area) = (pos.clone(), area.clone());
        motion.connect_motion(move |_, x, y| {
            pos.set((x, y));
            area.queue_draw();
        });
    }
    motion.connect_leave(move |_| fade(0.0, 260));
    button.add_controller(motion);

    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(button));
    overlay.add_overlay(&area);
    overlay.set_valign(gtk::Align::Center);
    overlay
}

// ---------------------------------------------------------------------------
// Cards and buttons: one light that follows the pointer, window-wide
// ---------------------------------------------------------------------------

/// Classes of the surfaces that light up under the pointer.
const LIGHT_CARDS: &[&str] = &["card", "stat-card", "hero", "boxed-list", "rowlist-frame", "data-choice", "advanced-invite", "privacy-note", "sidebar-device", "panel-hero"];
/// Ancestors whose content keeps its own look (the terminal, the header).
const LIGHT_SKIP: &[&str] = &["term-frame", "glow-button"];

fn is_light_card(w: &gtk::Widget) -> bool {
    LIGHT_CARDS.iter().any(|c| w.has_css_class(c))
}

fn is_light_button(w: &gtk::Widget) -> bool {
    w.is::<gtk::Button>() && !w.has_css_class("flat") && w.is_sensitive()
}

/// Corner radius of a lit surface, as style.css draws it.
fn corner_radius(w: &gtk::Widget, width: f64, height: f64) -> f64 {
    if w.has_css_class("circular") {
        width.min(height) / 2.0
    } else if w.has_css_class("hero") {
        14.0
    } else if w.has_css_class("compact") {
        10.0
    } else if is_light_card(w) {
        12.0
    } else if w.has_css_class("pill") {
        6.0
    } else {
        8.0
    }
}

/// The surface the light falls on for a pointer over `picked`: the outermost
/// card around it (inner cards and buttons share its light), else a framed
/// button on its own. None in the header and the terminal.
fn light_target(picked: &gtk::Widget) -> Option<gtk::Widget> {
    let (mut card, mut button) = (None, None);
    let mut w = Some(picked.clone());
    while let Some(cur) = w {
        if cur.css_name() == "headerbar" || LIGHT_SKIP.iter().any(|c| cur.has_css_class(c)) {
            return None;
        }
        if is_light_card(&cur) {
            card = Some(cur.clone());
        } else if button.is_none() && is_light_button(&cur) {
            button = Some(cur.clone());
        }
        w = cur.parent();
    }
    card.or(button)
}

/// `target` and the cards and buttons inside it: their borders catch the light.
fn light_borders(target: &gtk::Widget) -> Vec<gtk::glib::WeakRef<gtk::Widget>> {
    let mut out = vec![target.downgrade()];
    let mut stack: Vec<gtk::Widget> = target.first_child().into_iter().collect();
    let mut visited = 0;
    while let Some(w) = stack.pop() {
        visited += 1;
        if visited > 4000 || out.len() > 400 {
            break;
        }
        if let Some(next) = w.next_sibling() {
            stack.push(next);
        }
        if !w.is_visible() || LIGHT_SKIP.iter().any(|c| w.has_css_class(c)) {
            continue;
        }
        if is_light_card(&w) || is_light_button(&w) {
            out.push(w.downgrade());
        }
        if let Some(child) = w.first_child() {
            stack.push(child);
        }
    }
    out
}

struct Light {
    target: gtk::glib::WeakRef<gtk::Widget>,
    borders: Vec<gtk::glib::WeakRef<gtk::Widget>>,
    /// 0..=1: rises while the pointer is on the surface, falls after.
    level: f64,
    rising: bool,
    /// Last pointer position, in the layer's coordinates.
    pos: (f64, f64),
    strength: f64,
}

struct Ripple {
    target: gtk::glib::WeakRef<gtk::Widget>,
    pos: (f64, f64),
    /// 0..=1 over the ripple's life.
    t: f64,
}

#[derive(Default)]
struct LightState {
    lights: Vec<Light>,
    ripples: Vec<Ripple>,
    ticking: bool,
    last_frame: i64,
}

const LIGHT_RISE_S: f64 = 0.07;
const LIGHT_FALL_S: f64 = 0.28;
const RIPPLE_S: f64 = 0.6;

/// How far a click's ripple spreads: the same on every card, whatever its
/// size (about the size of an Overview stat card).
const RIPPLE_RADIUS: f64 = 170.0;

fn rgba(c: &gtk::gdk::RGBA, a: f64) -> gtk::gdk::RGBA {
    gtk::gdk::RGBA::new(c.red(), c.green(), c.blue(), a.clamp(0.0, 1.0) as f32)
}

/// Draws the lights and ripples as GTK render nodes (rounded clips and radial
/// gradients, done by the GPU), in `layer`'s coordinates.
fn snapshot_lights(layer: &gtk::Widget, snap: &gtk::Snapshot, st: &LightState) {
    use gtk::graphene::{Point, Rect, Size};
    use gtk::gsk::{ColorStop, MaskMode, RoundedRect};
    let c = layer.color();
    let bounds = |w: &gtk::Widget| w.compute_bounds(layer).filter(|b| b.width() >= 1.0 && b.height() >= 1.0);
    let rounded = |w: &gtk::Widget, b: &Rect| {
        let r = corner_radius(w, b.width() as f64, b.height() as f64) as f32;
        RoundedRect::new(*b, Size::new(r, r), Size::new(r, r), Size::new(r, r), Size::new(r, r))
    };
    let gradient = |snap: &gtk::Snapshot, area: &Rect, center: (f64, f64), reach: f64, stops: &[(f32, f64)]| {
        let stops: Vec<ColorStop> = stops.iter().map(|(o, a)| ColorStop::new(*o, rgba(&c, *a))).collect();
        snap.append_radial_gradient(area, &Point::new(center.0 as f32, center.1 as f32), reach as f32, reach as f32, 0.0, 1.0, &stops);
    };
    for l in &st.lights {
        let k = l.level;
        let Some(t) = l.target.upgrade() else { continue };
        let Some(b) = bounds(&t) else { continue };
        if k <= 0.0 {
            continue;
        }
        let (px, py) = l.pos;
        // The light scales with the surface: a small halo on a button, a wide
        // one on a large card.
        let reach = ((b.width() as f64 * b.height() as f64).sqrt() * 0.75).clamp(48.0, 320.0);
        let a = l.strength * k;
        snap.push_rounded_clip(&rounded(&t, &b));
        gradient(snap, &b, (px, py), reach, &[(0.0, a), (0.45, a * 0.4), (1.0, 0.0)]);
        snap.pop();
        // Borders: the same light, brighter, on the outline of the surface and
        // of the cards and buttons inside it that the light reaches.
        let edge_reach = reach * 0.9;
        for w in l.borders.iter().filter_map(|w| w.upgrade()) {
            if !w.is_drawable() {
                continue;
            }
            let Some(wb) = bounds(&w) else { continue };
            let dx = (wb.x() as f64 - px).max(0.0).max(px - (wb.x() + wb.width()) as f64);
            let dy = (wb.y() as f64 - py).max(0.0).max(py - (wb.y() + wb.height()) as f64);
            if dx * dx + dy * dy > edge_reach * edge_reach {
                continue;
            }
            let ring = wb.inset_r(-0.25, -0.25);
            snap.push_mask(MaskMode::Alpha);
            snap.append_border(&rounded(&w, &ring), &[1.5; 4], &[gtk::gdk::RGBA::WHITE; 4]);
            snap.pop();
            gradient(snap, &ring, (px, py), edge_reach, &[(0.0, 0.55 * k), (0.5, 0.18 * k), (1.0, 0.0)]);
            snap.pop();
        }
    }
    for r in &st.ripples {
        let Some(t) = r.target.upgrade() else { continue };
        let Some(b) = bounds(&t) else { continue };
        let grow = 1.0 - (1.0 - r.t).powi(3);
        let radius = (RIPPLE_RADIUS * grow).max(1.0);
        let a = 0.16 * (1.0 - r.t);
        snap.push_rounded_clip(&rounded(&t, &b));
        gradient(snap, &b, r.pos, radius, &[(0.0, a * 0.3), (0.8, a * 0.6), (0.96, a), (1.0, 0.0)]);
        snap.pop();
    }
}

mod light_widget {
    use gtk::glib;
    use gtk::prelude::*;
    use gtk::subclass::prelude::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    pub struct Imp {
        pub(super) state: RefCell<Option<Rc<RefCell<super::LightState>>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Imp {
        const NAME: &'static str = "AdbScanLightLayer";
        type Type = LightLayer;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Imp {}

    impl WidgetImpl for Imp {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            if let Some(state) = self.state.borrow().as_ref() {
                super::snapshot_lights(self.obj().upcast_ref(), snapshot, &state.borrow());
            }
        }
    }

    glib::wrapper! {
        /// The transparent layer the lights and ripples are drawn on.
        pub struct LightLayer(ObjectSubclass<Imp>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
    }

    impl LightLayer {
        pub(super) fn new(state: Rc<RefCell<super::LightState>>) -> Self {
            let w: Self = glib::Object::new();
            w.imp().state.replace(Some(state));
            w
        }
    }
}

/// Advances the lights and ripples one frame; false once nothing moves.
fn step_lights(st: &mut LightState, dt: f64) -> bool {
    let animate = animations_enabled();
    for l in &mut st.lights {
        l.level = if !animate {
            if l.rising { 1.0 } else { 0.0 }
        } else if l.rising {
            (l.level + dt / LIGHT_RISE_S).min(1.0)
        } else {
            (l.level - dt / LIGHT_FALL_S).max(0.0)
        };
    }
    st.lights.retain(|l| (l.rising || l.level > 0.0) && l.target.upgrade().is_some());
    for r in &mut st.ripples {
        r.t += dt / RIPPLE_S;
    }
    st.ripples.retain(|r| r.t < 1.0);
    st.lights.iter().any(|l| (l.rising && l.level < 1.0) || (!l.rising && l.level > 0.0)) || !st.ripples.is_empty()
}

fn animations_enabled() -> bool {
    gtk::Settings::default().map_or(true, |s| s.is_gtk_enable_animations())
}

/// Wraps the window's `content` in an overlay with a light layer: cards and
/// framed buttons light up around the pointer (one light per card, shared by
/// the cards and buttons inside it, with their borders), and every click
/// sends one ripple of the same size on any card. The layer takes no input and is hidden
/// while nothing is lit.
pub fn light_layer(window: &impl IsA<gtk::Widget>, content: &impl IsA<gtk::Widget>) -> gtk::Overlay {
    let window = window.as_ref().clone();
    if pointer_glow() {
        window.add_css_class("pointer-glow");
    }
    let state = Rc::new(RefCell::new(LightState::default()));
    let area = light_widget::LightLayer::new(state.clone());
    area.set_can_target(false);
    area.set_can_focus(false);
    area.set_visible(false);

    // Keeps a frame callback running while something fades or ripples.
    let kick = {
        let (area, state) = (area.clone(), state.clone());
        move || {
            area.set_visible(true);
            area.queue_draw();
            let mut st = state.borrow_mut();
            if st.ticking {
                return;
            }
            st.ticking = true;
            st.last_frame = 0;
            let state = state.clone();
            area.add_tick_callback(move |area, clock| {
                let mut st = state.borrow_mut();
                let now = clock.frame_time();
                let dt = if st.last_frame == 0 { 1.0 / 60.0 } else { ((now - st.last_frame) as f64 / 1e6).clamp(0.0, 0.05) };
                st.last_frame = now;
                let busy = step_lights(&mut st, dt);
                area.queue_draw();
                if busy {
                    return gtk::glib::ControlFlow::Continue;
                }
                st.ticking = false;
                if st.lights.is_empty() && st.ripples.is_empty() {
                    area.set_visible(false);
                }
                gtk::glib::ControlFlow::Break
            });
        }
    };

    let to_layer = {
        let (window, area) = (window.clone(), area.clone());
        move |x: f64, y: f64| window.compute_point(&area, &gtk::graphene::Point::new(x as f32, y as f32)).map(|p| (p.x() as f64, p.y() as f64))
    };
    let pick = {
        let window = window.clone();
        move |x: f64, y: f64| window.pick(x, y, gtk::PickFlags::DEFAULT).and_then(|p| light_target(&p))
    };

    let motion = gtk::EventControllerMotion::new();
    {
        let (state, kick, to_layer, pick) = (state.clone(), kick.clone(), to_layer.clone(), pick.clone());
        motion.connect_motion(move |_, x, y| {
            let Some(pos) = to_layer(x, y) else { return };
            // Switched off: no new light, and the ones lit fade out.
            let target = if pointer_glow() { pick(x, y) } else { None };
            {
                let mut st = state.borrow_mut();
                let mut found = false;
                for l in &mut st.lights {
                    let on = target.as_ref().is_some_and(|t| l.target.upgrade().as_ref() == Some(t));
                    l.rising = on && !found;
                    if l.rising {
                        l.pos = pos;
                        found = true;
                    }
                }
                if let (Some(t), false) = (target.as_ref(), found) {
                    let strength = if is_light_card(t) { 0.09 } else { 0.13 };
                    st.lights.push(Light { target: t.downgrade(), borders: light_borders(t), level: 0.0, rising: true, pos, strength });
                }
                if st.lights.is_empty() {
                    return;
                }
            }
            kick();
        });
    }
    {
        let (state, kick) = (state.clone(), kick.clone());
        motion.connect_leave(move |_| {
            let mut st = state.borrow_mut();
            st.lights.iter_mut().for_each(|l| l.rising = false);
            let any = !st.lights.is_empty();
            drop(st);
            if any {
                kick();
            }
        });
    }
    window.add_controller(motion);

    // One ripple per click (primary button), without taking the click.
    let clicks = gtk::EventControllerLegacy::new();
    clicks.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let (state, kick, window) = (state.clone(), kick.clone(), window.clone());
        clicks.connect_event(move |_, ev| {
            if ev.event_type() == gtk::gdk::EventType::ButtonPress && pointer_glow() && animations_enabled() {
                if let (Some((sx, sy)), Some(b)) = (ev.position(), ev.downcast_ref::<gtk::gdk::ButtonEvent>()) {
                    // Raw events are in surface coordinates, which include the
                    // window's shadow margin: move them to the window's own.
                    let (ox, oy) = window.native().map(|n| n.surface_transform()).unwrap_or((0.0, 0.0));
                    let (x, y) = (sx - ox, sy - oy);
                    if b.button() == 1 {
                        if let (Some(pos), Some(t)) = (to_layer(x, y), pick(x, y)) {
                            state.borrow_mut().ripples.push(Ripple { target: t.downgrade(), pos, t: 0.0 });
                            kick();
                        }
                    }
                }
            }
            gtk::glib::Propagation::Proceed
        });
    }
    window.add_controller(clicks);

    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(content));
    overlay.add_overlay(&area);
    overlay
}
