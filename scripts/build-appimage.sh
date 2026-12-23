#!/bin/sh
# Builds dist/ADB-Scan-<version>-x86_64.AppImage: the release binary with GTK 4,
# libadwaita, VTE and the libraries they need, taken from this system. Build it
# on Ubuntu 24.04 / Linux Mint 22: it then runs on any distribution with
# glibc 2.39 or newer.
#
# Usage: scripts/build-appimage.sh           (needs squashfs-tools and curl)
#        scripts/build-appimage.sh --appdir  (only target/appimage/AppDir)
set -eu
cd "$(dirname "$0")/.."
. scripts/env-no-dev.sh

# The small program at the start of the file that mounts the rest (static, it
# does not need FUSE 2). Pinned: whatever does not match is not used.
RUNTIME_URL=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
RUNTIME_SHA256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

# Left to the system: the C library, the graphics drivers' side and the
# libraries that must match the system's files (fonts, X11, Wayland). From
# AppImage's list: https://github.com/AppImageCommunity/pkg2appimage/blob/master/excludelist
EXCLUDE='^(linux-vdso|ld-linux.*|libc|libm|libmvec|libdl|libpthread|librt|libresolv|libutil|libanl|libnss_.*|libstdc\+\+|libgcc_s|libGL|libEGL|libGLdispatch|libGLX|libOpenGL|libdrm|libglapi|libgbm|libxcb|libxcb-dri[23]|libX11|libX11-xcb|libwayland-client|libfontconfig|libfreetype|libharfbuzz|libfribidi|libcom_err|libexpat|libgpg-error|libgmp|libz|libICE|libSM|libuuid)\.so'

APP_ID=io.github.LubrieDev.ADB-Scan
MULTIARCH=/usr/lib/x86_64-linux-gnu
WORK=target/appimage
APPDIR=$WORK/AppDir
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)

# DT_RPATH and not the newer DT_RUNPATH: it also counts for the libraries of
# the libraries and for the image loaders, so no LD_LIBRARY_PATH is needed
# (the programs ADB Scan starts would inherit it).
# shellcheck disable=SC2016
cargo rustc -p adb-scan --release --locked --target-dir "$WORK/build" -- \
    -C 'link-arg=-Wl,--disable-new-dtags,-rpath,$ORIGIN/../lib'

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/lib/gdk-pixbuf" "$APPDIR/usr/lib/gio/modules" \
         "$APPDIR/usr/share/glib-2.0/schemas" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/metainfo" \
         "$APPDIR/usr/share/icons/hicolor/scalable/apps" "$APPDIR/usr/share/doc/adb-scan"
install -m 755 "$WORK/build/release/adb-scan" "$APPDIR/usr/bin/adb-scan"
ln -s usr/bin/adb-scan "$APPDIR/AppRun"

# What GTK loads by name while it runs: image formats and the desktop's settings.
LOADERS="svg webp gif bmp"
for l in $LOADERS; do
    install -m 644 "$MULTIARCH/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-$l.so" "$APPDIR/usr/lib/"
done
if [ -f "$MULTIARCH/gio/modules/libdconfsettings.so" ]; then
    install -m 644 "$MULTIARCH/gio/modules/libdconfsettings.so" "$APPDIR/usr/lib/gio/modules/"
fi
# Only the file names: the loaders are found next to the other libraries.
(cd "$APPDIR/usr/lib" && "$MULTIARCH/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders" "$PWD"/libpixbufloader-*.so) \
    | sed -E 's|^".*/(libpixbufloader-[a-z]+\.so)"|"\1"|' | grep -v '^#' > "$APPDIR/usr/lib/gdk-pixbuf/loaders.cache"

# ldd lists the libraries of the libraries too.
for f in "$APPDIR/usr/bin/adb-scan" "$APPDIR"/usr/lib/*.so "$APPDIR"/usr/lib/gio/modules/*.so; do
    [ -e "$f" ] && ldd "$f"
done > "$WORK/ldd.txt"
if grep 'not found' "$WORK/ldd.txt"; then
    echo "Libraries are missing on this system" >&2
    exit 1
fi
awk '$2 == "=>" && $3 ~ /^\// {print $1, $3}' "$WORK/ldd.txt" | sort -u | while read -r name path; do
    if printf '%s' "$name" | grep -qE "$EXCLUDE"; then continue; fi
    if [ -e "$APPDIR/usr/lib/$name" ]; then continue; fi
    install -m 644 "$(readlink -f "$path")" "$APPDIR/usr/lib/$name"
done

install -m 644 /usr/share/glib-2.0/schemas/org.gtk.gtk4.*.gschema.xml "$APPDIR/usr/share/glib-2.0/schemas/"
glib-compile-schemas --strict "$APPDIR/usr/share/glib-2.0/schemas"

install -m 644 "packaging/$APP_ID.desktop" "$APPDIR/usr/share/applications/"
install -m 644 "packaging/$APP_ID.metainfo.xml" "$APPDIR/usr/share/metainfo/$APP_ID.appdata.xml"
install -m 644 assets/icons/hicolor/scalable/apps/*.svg "$APPDIR/usr/share/icons/hicolor/scalable/apps/"
install -m 644 LICENSE README.md docs/USAGE.md docs/LIMITATIONS.md "$APPDIR/usr/share/doc/adb-scan/"
ln -s "usr/share/applications/$APP_ID.desktop" "$APPDIR/$APP_ID.desktop"
ln -s "usr/share/icons/hicolor/scalable/apps/$APP_ID.svg" "$APPDIR/$APP_ID.svg"
ln -s "$APP_ID.svg" "$APPDIR/.DirIcon"
# The licences of the libraries, as their packages ship them.
for lib in "$APPDIR"/usr/lib/*.so*; do
    dpkg -S "*/$(basename "$lib")" 2>/dev/null | cut -d: -f1
done | sort -u | while read -r pkg; do
    if [ -f "/usr/share/doc/$pkg/copyright" ]; then
        install -D -m 644 "/usr/share/doc/$pkg/copyright" "$APPDIR/usr/share/doc/$pkg/copyright"
    fi
done
echo "AppDir: $APPDIR ($(du -sh "$APPDIR" | cut -f1))"
if [ "${1:-}" = "--appdir" ]; then exit 0; fi

RUNTIME=$WORK/runtime-x86_64
if ! echo "$RUNTIME_SHA256  $RUNTIME" | sha256sum -c --status 2>/dev/null; then
    curl -fsSL --proto '=https' --retry 3 -o "$RUNTIME" "$RUNTIME_URL"
    echo "$RUNTIME_SHA256  $RUNTIME" | sha256sum -c --quiet
fi
mkdir -p dist
OUT="dist/ADB-Scan-$VERSION-x86_64.AppImage"
mksquashfs "$APPDIR" "$WORK/contents.squashfs" -root-owned -noappend -comp zstd -Xcompression-level 19 -quiet -no-progress
# Moved into place at the end: the previous one may be running.
cat "$RUNTIME" "$WORK/contents.squashfs" > "$OUT.new"
chmod 755 "$OUT.new"
mv -f "$OUT.new" "$OUT"
echo "AppImage: $OUT ($(du -h "$OUT" | cut -f1))"
