# Flatpak

`io.github.LubrieDev.ADB-Scan.yml` builds ADB Scan as a Flatpak on the GNOME
runtime, with adb, fastboot (from [nmeum/android-tools]) and scrcpy built
from source inside it. The release workflow (`.github/workflows/release.yml`)
builds it at each version tag and attaches `ADB-Scan-<version>-x86_64.flatpak`
to the GitHub release.

## What changes in the Flatpak

- **adb, fastboot and scrcpy** come inside the package: the sandbox cannot
  run the system's. adb is built with its own mDNS, used instead of avahi to
  find devices for wireless debugging.
- **USB**: `--device=all` lets adb, fastboot and MTP open the device, but a
  Flatpak cannot install udev rules. When the system does not allow access,
  the app shows the command that installs ADB Scan's rule on the system
  (`crates/core/src/sandbox.rs`).
- **Updates**: this manifest sets `ADB_SCAN_FLATPAK_BUNDLE=1` when building
  ADB Scan, which keeps the update check. “Update now” downloads the
  release's `.flatpak` (checking its SHA-256 sum) into the app's cache and
  shows the `flatpak install` command to run outside the sandbox; the file is
  deleted at the next start. A build without that variable has no check of
  its own. The tools assistant is left out in both.
- **Network capture** needs TShark, which is not included: the Network page
  says so (it works with the `.deb` and `.rpm`).
- **Start with the session** goes through the Background portal.
- **The PC terminal** opens a shell inside the sandbox, with adb, fastboot and
  scrcpy in the `PATH`.
- **Data**: settings, history and cache live in `~/.var/app/io.github.LubrieDev.ADB-Scan/`,
  apart from a `.deb` or `.rpm` installation's.

## Building it locally

Needs only Flatpak; everything else is installed for the user, without root:

```sh
flatpak --user remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak --user install flathub org.flatpak.Builder org.gnome.Sdk//51 org.freedesktop.Sdk.Extension.rust-stable//26.08

cd packaging/flatpak
flatpak run org.flatpak.Builder --user --install --force-clean --install-deps-from=flathub \
    build io.github.LubrieDev.ADB-Scan.yml
flatpak run io.github.LubrieDev.ADB-Scan
```

The linter's checks, on the manifest and on the result:

```sh
flatpak run --command=flatpak-builder-lint org.flatpak.Builder manifest io.github.LubrieDev.ADB-Scan.yml
flatpak run --command=flatpak-builder-lint org.flatpak.Builder repo repo
```

(the second needs `--repo=repo` added to the build command).

The `.flatpak` file, as the release workflow makes it (`--runtime-repo` lets
`flatpak install` get the GNOME runtime from that remote):

```sh
flatpak run org.flatpak.Builder --user --force-clean --repo=repo --default-branch=stable \
    build io.github.LubrieDev.ADB-Scan.yml
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    repo ADB-Scan-<version>-x86_64.flatpak io.github.LubrieDev.ADB-Scan stable
```

## When Cargo.lock changes

The build has no network: cargo builds from the crates listed in
`cargo-sources.json`. Write it again after any change to `Cargo.lock`:

```sh
python3 scripts/flatpak-cargo-sources.py
```

## Updating adb, fastboot or scrcpy

Change the version in the URLs of the `android-tools` or `scrcpy` module and
the `sha256` of each file. GitHub publishes the sum of every release file
(`digest` in its API).

[nmeum/android-tools]: https://github.com/nmeum/android-tools
