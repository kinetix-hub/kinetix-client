# Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
# SPDX-License-Identifier: GPL-3.0-only
"""Packs addons and writes the list of the gallery, signed.

    python packaging/announce_addons.py --key <file of the key> --at <address of the folder> <folder of an addon>...

The key is the one of `announce_update.py`. The list only has the addons that are given, so give all of them each time,
and read the code of each one before. `target/gallery/` gets the packed addons, `addons.json` and `addons.json.sig`,
to be published in that address. The `[gallery]` of `client.toml` says where `addons.json` is.

`--code` is where the code of the addons can be read: `<address>/<id>` has to be a page.
"""

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PLACE = ROOT / "target/gallery"
# The same that the client accepts.
KINDS = {".toml", ".luau", ".ui", ".css", ".png", ".md", ".txt"}
LARGEST = 4 * 1024 * 1024


def pack(folder, file):
    """Always the same bytes for the same files, so that the list only changes with them."""
    files = sorted(path for path in folder.rglob("*") if path.is_file())
    for path in files:
        if path.suffix not in KINDS and path.name != "LICENSE":
            sys.exit(f"{path}: the client does not accept this kind of file")
    with zipfile.ZipFile(file, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for path in files:
            about = zipfile.ZipInfo(f"{folder.name}/{path.relative_to(folder).as_posix()}", (2026, 1, 1, 0, 0, 0))
            about.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(about, path.read_bytes())
    if file.stat().st_size > LARGEST:
        sys.exit(f"{folder}: larger than {LARGEST // 1024 // 1024} MB")


def described(folder, at, code):
    own = tomllib.loads((folder / "addon.toml").read_text(encoding="utf-8"))
    if own["id"] != folder.name:
        sys.exit(f"{folder}: the id has to be the name of the folder")
    file = PLACE / f"{own['id']}-{own['version']}.zip"
    pack(folder, file)
    about = {"en": own.get("about", "")}
    # The languages may have their own `gallery-about`.
    for texts in sorted(folder.glob("locales/*.toml")):
        if own_about := tomllib.loads(texts.read_text(encoding="utf-8")).get("gallery-about"):
            about[texts.stem] = own_about
    packed = file.read_bytes()
    return {
        "id": own["id"], "name": own["name"], "version": own["version"], "author": own["author"], "about": about,
        "permissions": own.get("permissions", []), "api": own["api"], "page": f"{code.rstrip('/')}/{own['id']}" if code else "",
        "file": {"address": f"{at.rstrip('/')}/{file.name}", "size": len(packed), "sha256": hashlib.sha256(packed).hexdigest()},
    }


def main():
    asked = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument("--key", type=Path, required=True, help="the file with the key that signs")
    asked.add_argument("--at", required=True, help="address of the folder where the files will be")
    asked.add_argument("--code", default="", help="address of the folder where the code can be read")
    asked.add_argument("addons", type=Path, nargs="+", help="folders of the addons")
    asked = asked.parse_args()

    if ROOT in asked.key.resolve().parents:
        sys.exit("the key cannot be in the folder of the project, which is published")
    shutil.rmtree(PLACE, ignore_errors=True)
    PLACE.mkdir(parents=True)
    addons = [described(folder.resolve(), asked.at, asked.code) for folder in asked.addons]
    file = PLACE / "addons.json"
    file.write_text(json.dumps({"addons": addons}, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    sign = ["cargo", "run", "-q", "-p", "kinetix-net", "--example", "sign_update", "--", "sign", asked.key.resolve(), file]
    key = subprocess.run(sign, cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()
    print(f"{file} and its .sig: {', '.join(one['name'] for one in addons)}")
    print(f"only the clients with this key accept it: {key}")


if __name__ == "__main__":
    main()
