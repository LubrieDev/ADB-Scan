#!/usr/bin/env python3
"""Imports the interface icons from the Design repository into assets/icons.

GTK colours symbolic icons through their fill only, so every stroke becomes the
outline it paints. Each piece of a stroke is a closed shape with round ends, all
turning the same way: with the nonzero rule their union is exactly the stroke
with round caps and joins. The 28 x 24 canvas becomes a square.

Usage: scripts/import-icons.py <path to Design>
"""
import math
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ASSETS = Path(__file__).resolve().parent.parent / "assets/icons"
OUT = ASSETS / "hicolor/scalable/actions"
# An icon theme of its own, before the desktop's (theme.rs).
GTK_OUT = ASSETS / "ADB-Scan/scalable/actions"
SVG = "{http://www.w3.org/2000/svg}"
# Side of the square, in units of the drawing: it gives the sizes that Design
# asks for (a height of 20 looks like a regular icon of 16). The few wider
# drawings get the square they need.
SIDE = 21.0

# Icon of ADB Scan -> drawing of Design. With numbers, only those strokes of it
# (the layers that move on their own, see crates/app/src/anim.rs).
ICONS = {
    "activity": "performance", "airplane-mode": "airplane", "alarm": "alarm", "arrow-left": "back",
    "arrow-up": "arrow_up", "audio-volume-high": "volume", "audio-volume-low": "volume_low",
    "battery": "battery", "battery-full": "battery", "battery-warning": "battery_low", "battery-charging": "battery_charging",
    "battery-medium": "battery", "bell-ring": "bell", "bluetooth": "bluetooth", "call-start": "call",
    "call-stop": "call_end", "channel-secure": "lock", "camera-photo": "camera", "camera-video": "video", "chart-line": "chart",
    "chevron-down": "chevron_down", "circle-x": "error", "copy": "copy", "cpu": "cpu",
    "dialog-information": "info", "dialog-warning": "warning", "display-brightness": "sun", "document-edit": "edit",
    "document-save": "save", "edit-clear": "eraser",
    "edit-delete": "trash", "edit-find": "search", "edit-paste": "clipboard", "ellipsis-vertical": "more",
    "emblem-ok": "check", "eye-off": "eye_off",
    "file-text": "file_text", "folder": "folder", "folder-open": "folder_open", "globe": "globe",
    "go-home": "home", "go-next": "chevron", "go-previous": "back", "go-up": "arrow_up",
    "hard-drive": "storage", "heart-pulse": "stability", "history": "history", "house": "home",
    "images": "image", "info": "info", "input-keyboard": "keyboard", "key-round": "key",
    "layout-dashboard": "dashboard", "layout-grid": "grid", "link": "link", "list": "list",
    "list-add": "zoom_in", "log-out": "logout", "mark-location": "location",
    "media-playback-pause": "pause", "media-playback-start": "play", "media-playback-stop": "stop", "media-record": "record",
    "media-skip-backward": "skip_previous", "media-skip-forward": "skip_next", "memory-stick": "memory",
    "monitor": "monitor", "monitor-play": "mirror", "monitor-smartphone": "devices", "network": "network", "network-wired": "network",
    "night-light": "moon", "package": "package", "palette": "palette",
    "panel-left": "panel_left", "power-profile-performance": "rocket", "refresh-cw": "refresh",
    "save": "save", "screen-shared": "cast", "scroll": "log", "scroll-text": "file_text", "search": "search",
    "security-high": "shield_check", "security-low": "shield", "security-medium": "shield", "send-to": "send", "settings": "settings", "shield": "shield",
    "shield-check": "shield_check", "sliders-horizontal": "sliders", "smartphone": "smartphone",
    "smartphone-lock": "lock", "software-update-available": "update", "square-terminal": "terminal",
    "square-terminal-cursor": ("terminal", 2), "square-terminal-frame": ("terminal", 0, 1),
    "star": "star", "starred": "star_on", "system-lock-screen": "lock", "system-reboot": "restore",
    "system-shutdown": "power", "system-software-install": "download", "tablet-smartphone": "devices",
    "thermometer": "thermometer", "triangle-alert": "warning", "usb": "usb", "vibrate": "vibrate",
    "video-display": "mirror", "view-more": "more", "view-reveal": "eye",
    "timer": "timer", "upload": "upload",
    "wifi": "wifi", "wifi-arc1": ("wifi", 0), "wifi-arc2": ("wifi", 1), "wifi-arc3": ("wifi", 2),
    "wifi-dot": ("wifi", 3), "wrench": "wrench",
    # Named after their drawing; "night-light" was already the moon.
    "accessibility": "accessibility", "archive": "archive", "auto-rotate": "auto_rotate", "automation": "automation", "autoscroll": "autoscroll",
    "battery-saver": "battery_saver", "block": "block", "brightness-auto": "brightness_auto", "calendar": "calendar", "chat-text": "chat_text",
    "clear-cache": "clear_cache", "clear-data": "clear_data", "close-all": "close_all", "code": "code", "contact": "contact", "critical": "critical",
    "data-saver": "data_saver", "default-apps": "default_apps", "device-unauthorized": "device_unauthorized", "diagnosis": "diagnosis", "diff":
    "diff", "do-not-disturb": "do_not_disturb", "fastboot": "fastboot", "flash-image": "flash_image", "flashlight": "flashlight", "folder-add":
    "folder_add", "frame-rate": "frame_rate", "frequency": "frequency", "gauge": "gauge", "gpu": "gpu", "hotspot": "hotspot", "layers": "layers",
    "link-off": "link_off", "microphone": "microphone", "mobile-data": "mobile_data", "music": "music", "nfc": "nfc", "night-light-warm":
    "night_light", "overlay": "overlay", "package-extract": "package_extract", "package-install": "package_install", "package-remove":
    "package_remove", "processes": "processes", "recents": "recents", "recovery": "recovery", "remote-control": "remote_control", "screen-off":
    "screen_off", "screen-timeout": "screen_timeout", "screen-wake": "screen_wake", "send-to-device": "send_to_device", "sensors": "sensors",
    "superuser": "superuser", "text-size": "text_size", "touch-hold": "touch_hold",
}

# Icons that GTK and libadwaita ask for by name: arrows of the lists, search
# fields, number fields, menus, dialogs.
# libadwaita turns the arrow of the expandable rows: its drawing points up.
GTK_ICONS = {
    "adw-entry-apply": "check", "adw-expander-arrow": "chevron_up", "adw-external-link": "external",
    "adw-mail-send": "send", "audio-volume-high": "volume", "audio-volume-low": "volume_low",
    "audio-volume-medium": "volume_low", "audio-volume-muted": "volume_off", "avatar-default": "user",
    "bookmark-new": "bookmark", "caps-lock": "caps_lock", "check": "check", "dialog-error": "error",
    "dialog-information": "info", "dialog-password": "key", "dialog-question": "help",
    "dialog-warning": "warning", "document-edit": "edit", "document-open": "folder_open",
    "document-open-recent": "clock", "document-save": "save", "drive-harddisk": "storage",
    "edit-clear": "close_small", "edit-clear-all": "eraser", "edit-copy": "copy", "edit-cut": "cut",
    "edit-delete": "trash", "edit-find": "search", "edit-paste": "clipboard", "edit-redo": "redo",
    "edit-select-all": "select_all", "edit-undo": "undo", "emblem-important": "warning",
    "find-location": "location", "folder": "folder", "folder-new": "folder_add", "go-down": "arrow_down",
    "go-next": "chevron", "go-previous": "back", "go-up": "arrow_up", "insert-image": "image",
    "list-add": "zoom_in", "list-remove": "zoom_out", "media-playback-pause": "pause",
    "media-playback-start": "play", "media-playback-stop": "stop", "media-record": "record",
    "network-server": "server", "network-workgroup": "network", "object-select": "check",
    "open-menu": "more", "pan-down": "chevron_down", "pan-end": "chevron", "pan-up": "chevron_up",
    "printer": "print", "starred": "star_on", "system-search": "search", "text-x-generic": "file",
    "user-home": "home", "user-trash": "trash", "value-decrease": "zoom_out", "value-increase": "zoom_in",
    "view-conceal": "eye_off", "view-grid": "grid", "view-list": "list", "view-more": "more",
    "view-refresh": "refresh", "view-reveal": "eye", "window-close": "close",
}
# Design has the arrow to the right only.
GTK_MIRRORED = {"pan-start": "chevron"}


def subpaths(d):
    """Subpaths of a path as pieces: ("L", a, b), ("A", a, b, centre, radius, start,
    sweep) or ("P", points) for the other curves."""
    toks = re.findall(r"[A-Za-z]|-?(?:\d+\.?\d*|\.\d+)", d)
    i, cur, start, cmd, last_q, out = 0, (0.0, 0.0), (0.0, 0.0), None, None, []

    def num():
        nonlocal i
        i += 1
        return float(toks[i - 1])

    def point(rel):
        x, y = num(), num()
        return (cur[0] + x, cur[1] + y) if rel else (x, y)

    while i < len(toks):
        if toks[i].isalpha():
            cmd = toks[i]
            i += 1
        rel, up, before, quad = cmd.islower(), cmd.upper(), cur, None
        if up == "M":
            cur = start = point(rel)
            out.append([])
            cmd = "l" if rel else "L"
        elif up == "Z":
            if math.dist(cur, start) > 1e-6:
                out[-1].append(("L", cur, start))
            cur = start
        elif up in "LHV":
            if up == "L":
                cur = point(rel)
            elif up == "H":
                cur = (num() + (cur[0] if rel else 0), cur[1])
            else:
                cur = (cur[0], num() + (cur[1] if rel else 0))
            out[-1].append(("L", before, cur))
        elif up == "A":
            rx, ry, rot, large, sweep = num(), num(), num(), num(), num()
            cur = point(rel)
            out[-1].append(arc(before, rx, ry, rot, large, sweep, cur))
        elif up in "QTC":
            if up == "C":
                ctrl = [point(rel), point(rel)]
            elif up == "Q":
                ctrl = [point(rel)]
            else:
                ctrl = [(2 * cur[0] - last_q[0], 2 * cur[1] - last_q[1]) if last_q else cur]
            quad = ctrl[0] if up != "C" else None
            cur = point(rel)
            out[-1].append(("P", bezier([before, *ctrl, cur])))
        else:
            raise SystemExit(f"command {cmd} is not supported")
        last_q = quad
    return [s for s in out if s]


def bezier(p):
    n = max(6, min(24, int(sum(math.dist(a, b) for a, b in zip(p, p[1:])) * 2.5)))
    pts = []
    for k in range(n + 1):
        q, t = p, k / n
        while len(q) > 1:
            q = [(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) for a, b in zip(q, q[1:])]
        pts.append(q[0])
    return pts


def arc(p0, rx, ry, rot, large, sweep, p1):
    """Centre form of an SVG arc (SVG 1.1, F.6.5)."""
    phi = math.radians(rot)
    c, s = math.cos(phi), math.sin(phi)
    dx, dy = (p0[0] - p1[0]) / 2, (p0[1] - p1[1]) / 2
    x, y = c * dx + s * dy, -s * dx + c * dy
    k = math.sqrt(max(1.0, (x / rx) ** 2 + (y / ry) ** 2))
    rx, ry = rx * k, ry * k
    den = (rx * y) ** 2 + (ry * x) ** 2
    f = math.sqrt(max(0.0, ((rx * ry) ** 2 - den) / den)) * (-1 if large == sweep else 1)
    ex, ey = f * rx * y / ry, -f * ry * x / rx
    centre = (c * ex - s * ey + (p0[0] + p1[0]) / 2, s * ex + c * ey + (p0[1] + p1[1]) / 2)
    a0 = math.atan2((y - ey) / ry, (x - ex) / rx)
    da = math.atan2((-y - ey) / ry, (-x - ex) / rx) - a0
    da += 2 * math.pi if sweep and da < 0 else -2 * math.pi if not sweep and da > 0 else 0
    if abs(rx - ry) < 1e-9:
        return ("A", p0, p1, centre, rx, a0 + phi, da)
    n = max(8, int(abs(da) * max(rx, ry) * 2.5))
    pts = [(rx * math.cos(a0 + da * j / n), ry * math.sin(a0 + da * j / n)) for j in range(n + 1)]
    return ("P", [(centre[0] + c * u - s * v, centre[1] + s * u + c * v) for u, v in pts])


def fmt(v):
    return f"{v:.3f}".rstrip("0").rstrip(".") if abs(v) > 5e-4 else "0"


def pt(p):
    return f"{fmt(p[0])},{fmt(p[1])}"


def capsule(a, b, r):
    """The stroke of a straight piece, with its two round ends."""
    length = math.dist(a, b)
    ux, uy = ((b[0] - a[0]) / length, (b[1] - a[1]) / length) if length > 1e-9 else (1.0, 0.0)
    nx, ny = uy * r, -ux * r
    turn = f"A{fmt(r)},{fmt(r)} 0 0 1 "
    return (f"M{pt((a[0] + nx, a[1] + ny))}L{pt((b[0] + nx, b[1] + ny))}{turn}{pt((b[0] - nx, b[1] - ny))}"
            f"L{pt((a[0] - nx, a[1] - ny))}{turn}{pt((a[0] + nx, a[1] + ny))}Z")


def ring(centre, radius, start, sweep, r):
    """The stroke of an arc: outer edge, round end, inner edge, round end."""
    if sweep < 0:
        start, sweep = start + sweep, -sweep
    at = lambda rad, ang: (centre[0] + rad * math.cos(ang), centre[1] + rad * math.sin(ang))
    end, out, inn = start + sweep, radius + r, radius - r
    parts = max(1, math.ceil(sweep / 3))
    d = f"M{pt(at(out, start))}"
    for k in range(1, parts + 1):
        d += f"A{fmt(out)},{fmt(out)} 0 0 1 {pt(at(out, start + sweep * k / parts))}"
    d += f"A{fmt(r)},{fmt(r)} 0 0 1 {pt(at(inn, end))}"
    for k in range(parts - 1, -1, -1):
        d += f"A{fmt(inn)},{fmt(inn)} 0 0 0 {pt(at(inn, start + sweep * k / parts))}"
    return d + f"A{fmt(r)},{fmt(r)} 0 0 1 {pt(at(out, start))}Z"


def ribbon(pts, r):
    """The stroke of a curve in one shape, or None where it bends too tightly
    for its inner edge."""
    pts = [p for k, p in enumerate(pts) if k == 0 or math.dist(p, pts[k - 1]) > 1e-6]
    if len(pts) < 3:
        return None
    angles = [math.atan2(b[1] - a[1], b[0] - a[0]) for a, b in zip(pts, pts[1:])]
    turns = [math.remainder(b - a, 2 * math.pi) for a, b in zip(angles, angles[1:])]
    for k, t in enumerate(turns):
        if abs(t) * r * 1.15 > min(math.dist(pts[k], pts[k + 1]), math.dist(pts[k + 1], pts[k + 2])):
            return None
    normals = [angles[0], *(a + t / 2 for a, t in zip(angles, turns)), angles[-1]]
    side = lambda s: [(x + s * r * math.sin(a), y - s * r * math.cos(a)) for (x, y), a in zip(pts, normals)]
    left, right = side(1), side(-1)[::-1]
    turn = f"A{fmt(r)},{fmt(r)} 0 0 1 "
    return f"M{'L'.join(map(pt, left))}{turn}{'L'.join(map(pt, right))}{turn}{pt(left[0])}Z"


def outline(piece, r):
    if piece[0] == "L":
        return capsule(piece[1], piece[2], r)
    if piece[0] == "A":
        _, a, b, centre, radius, start, sweep = piece
        if radius > r + 0.05:
            return ring(centre, radius, start, sweep, r)
        n = max(4, int(abs(sweep) * 4))
        pts = [(centre[0] + radius * math.cos(start + sweep * k / n), centre[1] + radius * math.sin(start + sweep * k / n)) for k in range(n + 1)]
        return outline(("P", pts), r)
    return ribbon(piece[1], r) or "".join(capsule(a, b, r) for a, b in zip(piece[1], piece[1][1:]))


def points(piece):
    if piece[0] == "L":
        return piece[1:]
    if piece[0] == "P":
        return piece[1]
    _, _, _, centre, radius, start, sweep = piece
    return [(centre[0] + radius * math.cos(start + sweep * k / 24), centre[1] + radius * math.sin(start + sweep * k / 24)) for k in range(25)]


def convert(source, only=(), mirror=False):
    root = ET.parse(source).getroot()
    _, _, w, h = map(float, root.get("viewBox").split())
    r = float(root.get("stroke-width", 0)) / 2
    shapes, n, reach = [], 0, SIDE / 2
    for p in root.iter(SVG + "path"):
        d = p.get("d")
        subs = subpaths(d)
        for x, y in (q for s in subs for piece in s for q in points(piece)):
            reach = max(reach, abs(x - w / 2) + r, abs(y - h / 2) + r)
        numbers, n = range(n, n + len(subs)), n + len(subs)
        if p.get("fill") == "currentColor" and not only:
            shapes.append(d)
        if root.get("stroke") and p.get("stroke") != "none":
            pieces = [x for k, s in zip(numbers, subs) if not only or k in only for x in s]
            if pieces:
                shapes.append("".join(outline(x, r) for x in pieces))
    box = f"{fmt(w / 2 - reach)} {fmt(h / 2 - reach)} {fmt(2 * reach)} {fmt(2 * reach)}"
    flip = f' transform="matrix(-1 0 0 1 {fmt(w)} 0)"' if mirror else ""
    paths = "".join(f'  <path fill="#bebebe"{flip} d="{d}"/>\n' for d in shapes)
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="{box}">\n{paths}</svg>\n'


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    icons = Path(sys.argv[1]) / "icons"
    for name, drawing in ICONS.items():
        drawing, *only = (drawing,) if isinstance(drawing, str) else drawing
        (OUT / f"adb-{name}-symbolic.svg").write_text(convert(icons / "svg" / f"{drawing}.svg", only))
    for name in ("close", "maximize", "minimize", "restore"):
        glyph = (icons / "window" / f"ds-window-{name}-symbolic.svg").read_text()
        (OUT / f"adb-window-{name}-symbolic.svg").write_text(glyph)
    GTK_OUT.mkdir(parents=True, exist_ok=True)
    for table, mirror in ((GTK_ICONS, False), (GTK_MIRRORED, True)):
        for name, drawing in table.items():
            (GTK_OUT / f"{name}-symbolic.svg").write_text(convert(icons / "svg" / f"{drawing}.svg", mirror=mirror))
    print(f"{len(ICONS) + 4} icons of ADB Scan, {len(GTK_ICONS) + len(GTK_MIRRORED)} of GTK")


if __name__ == "__main__":
    main()
