#!/usr/bin/env python3
"""Writes packaging/flatpak/cargo-sources.json from Cargo.lock.

The Flatpak builds without network access: flatpak-builder downloads every crate
listed here (from crates.io, checked with the SHA-256 sum Cargo.lock already
has) and cargo then builds from that vendored copy. Run it again whenever
Cargo.lock changes:

    python3 scripts/flatpak-cargo-sources.py

The output follows flatpak-builder-tools' cargo generator. Only the
standard library is used; git dependencies are not supported (the project
has none).
"""

import json
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
VENDOR = "cargo/vendor"


def main() -> int:
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    sources = []
    for pkg in lock.get("package", []):
        source = pkg.get("source")
        if source is None:
            continue  # A member of the workspace.
        if source != CRATES_IO:
            print(f"unsupported source for {pkg['name']}: {source}", file=sys.stderr)
            return 1
        name, version, checksum = pkg["name"], pkg["version"], pkg["checksum"]
        dest = f"{VENDOR}/{name}-{version}"
        sources.append({
            "type": "archive",
            "archive-type": "tar-gzip",
            "url": f"https://static.crates.io/crates/{name}/{name}-{version}.crate",
            "sha256": checksum,
            "dest": dest,
        })
        sources.append({
            "type": "inline",
            "contents": json.dumps({"package": checksum, "files": {}}),
            "dest": dest,
            "dest-filename": ".cargo-checksum.json",
        })
    sources.append({
        "type": "inline",
        "contents": f'[source.vendored-sources]\ndirectory = "{VENDOR}"\n\n[source.crates-io]\nreplace-with = "vendored-sources"\n',
        "dest": "cargo",
        "dest-filename": "config.toml",
    })
    out = ROOT / "packaging" / "flatpak" / "cargo-sources.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(sources, indent=4) + "\n", encoding="utf-8")
    print(f"{out.relative_to(ROOT)}: {(len(sources) - 1) // 2} crates")
    return 0


if __name__ == "__main__":
    sys.exit(main())
