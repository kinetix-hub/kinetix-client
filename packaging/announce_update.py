# Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
# SPDX-License-Identifier: GPL-3.0-only
"""Writes what tells the clients about a new version, and signs it.

    cargo run -q -p kinetix-net --example sign_update -- new <file of the key>
    python packaging/announce_update.py --key <file of the key> --at <address of the folder> [--page <address>]

The first one is done once: the key is never published nor lost, and the line that it writes goes to the [update] of
the `client.toml` of the package. The second one is for each version, after `build_package.py --installer`. It puts
`update.json` and `update.json.sig` in `target/package/`, to be published beside the installer.

On GitHub, `--at` is https://github.com/<who>/<project>/releases/download/<name of the version>, and the address in the
`client.toml` is https://github.com/<who>/<project>/releases/latest/download/update.json.
"""

import argparse
import hashlib
import json
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PLACE = ROOT / "target/package"
# The client asks each system for one of these.
SYSTEMS = {"windows-x64": "-setup.exe"}


def main():
    asked = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument("--key", type=Path, required=True, help="the file with the key that signs")
    asked.add_argument("--at", required=True, help="address of the folder where the installer will be")
    asked.add_argument("--page", default="", help="address of the page of this version")
    asked.add_argument("--notes", type=Path, help="a .toml with what is new, by language: en = '...'")
    asked.add_argument("--version", help="when it is not the one of the project")
    asked = asked.parse_args()

    if ROOT in asked.key.resolve().parents:
        sys.exit("the key cannot be in the folder of the project, which is published")
    version = asked.version or tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    installers = {}
    for system, end in SYSTEMS.items():
        file = PLACE / f"Kinetix-{version}-{system}{end}"
        if file.is_file():
            with file.open("rb") as opened:
                sha256 = hashlib.file_digest(opened, "sha256").hexdigest()
            installers[system] = {"address": f"{asked.at.rstrip('/')}/{file.name}", "size": file.stat().st_size, "sha256": sha256}
    if not installers:
        sys.exit(f"there is no installer of the version {version} in {PLACE}")
    notes = tomllib.loads(asked.notes.read_text(encoding="utf-8")) if asked.notes else {}
    told = {"version": version, "page": asked.page, "notes": notes, "installers": installers}
    file = PLACE / "update.json"
    file.write_text(json.dumps(told, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    sign = ["cargo", "run", "-q", "-p", "kinetix-net", "--example", "sign_update", "--", "sign", asked.key.resolve(), file]
    key = subprocess.run(sign, cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()
    print(f"{file} and its .sig: {version}, for {', '.join(installers)}")
    print(f"only the clients with this key accept it: {key}")


if __name__ == "__main__":
    main()
