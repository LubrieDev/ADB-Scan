# Releasing a new version

Pushing a tag `vX.Y.Z` runs [`.github/workflows/release.yml`](.github/workflows/release.yml):
it checks that the tag matches the version in `Cargo.toml`, builds the `.deb`
on Ubuntu 24.04 with `cargo-deb`, packs the same binary into the `.rpm` for
Fedora with `cargo-generate-rpm`, installs that `.rpm` with dnf in a
`fedora:latest` container (a dependency Fedora does not have stops the release
there), and publishes a GitHub Release with both packages attached. A second job then
builds the Flatpak (see [Flatpak](#flatpak) below) and attaches
`ADB-Scan-<version>-x86_64.flatpak` to the same release. Installed copies of ADB Scan see the new release the next
time they start, with an **Update now** button that downloads and installs
it. That button needs the SHA-256 sum GitHub computes when a file is uploaded
to a release: upload the files with the workflows (or by hand on the release
page), never by renaming or replacing them some other way.

The same tag runs [`.github/workflows/windows.yml`](.github/workflows/windows.yml),
which builds the installer `ADB-Scan-<version>-setup-x64.exe` (it also checks
the tag against `Cargo.toml`, and installs and uninstalls it once) and
attaches it to that release. Both workflows add to the same
release: whichever finishes first creates it. If one of them fails, re-run it
from the Actions tab; the other's file stays.

1. Set the new version in the root `Cargo.toml`, `[workspace.package]`:

   ```toml
   version = "1.1.0"
   ```

2. Build once so `Cargo.lock` picks up the new version. The workflow builds
   with `--locked`, so an outdated `Cargo.lock` makes it fail.

   ```sh
   cargo build
   ```

3. Optional: add a `<release>` entry to
   `packaging/io.github.LubrieDev.ADB-Scan.metainfo.xml`.

4. Commit and push to `main`, and wait for the **Windows** workflow of that
   push to finish green in the Actions tab (it builds and tests the installer
   on every push to `main`). Linux has no workflow on `main`: build and test
   it locally first (`cargo test --workspace`, `scripts/build-deb.sh`).

   ```sh
   git commit -am "Release 1.1.0"
   git push
   ```

5. Only then tag and push the tag, which publishes the release. Tagging
   before Windows is green can publish a release with the Linux packages
   alone.

   ```sh
   git tag v1.1.0
   git push origin v1.1.0
   ```

6. Follow the run in the repository's **Actions** tab. When it finishes, the
   release is under **Releases**, with notes generated from the commits
   (they can be edited there).

Tags with a suffix, such as `v1.2.0-beta.1`, are published as pre-releases:
the app's update check ignores them. RPM versions cannot contain `-`, so the
`.rpm` of `v1.2.0-beta.1` is version `1.2.0~beta.1` (rpm sorts it before
`1.2.0`).

If the tag and `Cargo.toml` do not match, the workflow stops with an error
and nothing is published. Delete the tag, fix the version and tag again:

```sh
git tag -d v1.1.0
git push origin :refs/tags/v1.1.0
```

## Building the .deb locally

```sh
cargo install cargo-deb   # once
cargo deb -p adb-scan     # → target/debian/adb-scan_<version>-1_amd64.deb
```

The package metadata (maintainer, description, dependencies, files) is in
`[package.metadata.deb]` of `crates/app/Cargo.toml`.

## Building the .rpm locally

It packs the binary of the release build, so build it first (`cargo deb`
does, or `cargo build --release -p adb-scan`):

```sh
cargo install cargo-generate-rpm   # once
cargo generate-rpm -p crates/app   # → target/generate-rpm/adb-scan-<version>-1.x86_64.rpm
```

The package metadata (dependencies, files, the udev scriptlets) is in
`[package.metadata.generate-rpm]` of `crates/app/Cargo.toml`. Its
dependencies are Fedora package names, written by hand: the binary is linked
on Ubuntu, so reading its libraries there would name Ubuntu's.

## AppImage

The **appimage** job of `release.yml` starts once the `.deb` and the `.rpm`
are published. `scripts/build-appimage.sh` builds the binary with a relative
library path, copies GTK 4, libadwaita, VTE and what they need from the
system (Ubuntu 24.04, the oldest supported), and joins them with AppImage's
runtime, pinned by its SHA-256 sum. The job starts the result in a Fedora
container without GTK 4 before attaching it.

```sh
scripts/build-appimage.sh   # → dist/ADB-Scan-<version>-x86_64.AppImage
```

It needs `squashfs-tools` and downloads the runtime (~1 MB) the first time.
Publish the one the workflow builds: one built at home has your folder names
inside the binary.

## Flatpak

The **flatpak** job of `release.yml` starts once the `.deb` and the `.rpm`
are published. It builds `packaging/flatpak/io.github.LubrieDev.ADB-Scan.yml`
at the tag in a container with flatpak-builder (adb, fastboot, protobuf and
VTE are built from source: it takes a while), packs the `.flatpak` file,
installs it once, and attaches it to the release. If it fails, the release
keeps its other files: re-run the job from the Actions tab.

The build has no network: before tagging, run
`python3 scripts/flatpak-cargo-sources.py` if `Cargo.lock` changed, and
commit `packaging/flatpak/cargo-sources.json` with the release. To try it
locally, see [packaging/flatpak](packaging/flatpak/README.md).

The screenshots in the metainfo point to `docs/screenshots/` at the release's
tag: if they change, update the tag in their URLs. They are taken from an
Android emulator in capture mode (see `docs/ARCHITECTURE.md`), at twice the
size (`ADB_SCAN_SHOT_SCALE=2`), so they show no personal data.

The pictures of the README and the social preview are in `docs/images/`. They
are plates (`scripts/showcase/plates.html`) over captures of an emulator. To
take them again: `python3 scripts/showcase/capture.py`, then
`python3 scripts/showcase/render.py` (each script says what it needs).
`docs/images/social-preview.png` is uploaded by hand, in the repository
settings on GitHub.
