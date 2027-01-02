# Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
# SPDX-License-Identifier: GPL-3.0-only

"""Refuses files out of place, too long, badly named, without a license, and crates that use what they should not."""

import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

ROOT_FOLDERS = {".github", "addons", "assets", "config", "crates", "docs", "interface", "locales", "packaging", "tests", "tools"}
ROOT_FILES = {
    ".editorconfig", ".gitattributes", ".gitignore", "CHANGELOG.md", "Cargo.lock", "Cargo.toml", "LICENSE",
    "README.md", "clippy.toml", "deny.toml", "rust-toolchain.toml", "rustfmt.toml",
}
MOST_LINES = {".rs": 600, ".luau": 400, ".ui": 300, ".css": 300}
FORBIDDEN_NAMES = {"utils", "util", "helpers", "helper", "misc", "manager", "new", "old", "v2", "final"}
AUTHOR = "Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)"
LICENSED = {".rs", ".luau", ".ui", ".css", ".wgsl", ".py", ".yml", ".iss"}
# What each crate can use of ours. A crate that is not here is refused, so that its place is decided first.
USES = {
    "kinetix-core": set(),
    "kinetix-assets": {"kinetix-core"},
    "kinetix-audio": {"kinetix-assets", "kinetix-core"},
    "kinetix-protocol": {"kinetix-core"},
    "kinetix-explored": {"kinetix-assets", "kinetix-core"},
    "kinetix-state": {"kinetix-core", "kinetix-protocol"},
    "kinetix-actions": {"kinetix-core", "kinetix-protocol"},
    "kinetix-bot": {"kinetix-assets", "kinetix-core"},
    "kinetix-net": {"kinetix-protocol"},
    "kinetix-render": set(),
    "kinetix-ui": {"kinetix-render"},
    "kinetix-script": {"kinetix-ui"},
    "kinetix-client": {"kinetix-actions", "kinetix-assets", "kinetix-audio", "kinetix-bot", "kinetix-core", "kinetix-explored", "kinetix-net", "kinetix-protocol", "kinetix-render", "kinetix-script", "kinetix-state", "kinetix-ui"},
}


def files():
    listed = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"],
        cwd=ROOT, capture_output=True, check=True,
    )
    return [Path(name) for name in listed.stdout.decode().split("\0") if name and (ROOT / name).exists()]


def file_problems(path):
    if len(path.parts) == 1:
        if path.name not in ROOT_FILES:
            yield "is loose in the root"
    elif path.parts[0] not in ROOT_FOLDERS:
        yield f"is in '{path.parts[0]}', a folder that was not planned"
    bad = {part.split(".")[0].lower() for part in path.parts} & FORBIDDEN_NAMES
    # An image named 'new' is the mark that says it.
    if bad and path.parts[0] != "assets":
        yield f"is named '{bad.pop()}', which does not say what it is"
    if path.suffix not in LICENSED and path.suffix not in MOST_LINES:
        return
    lines = (ROOT / path).read_text(encoding="utf-8").splitlines()
    if path.suffix in LICENSED and not any("SPDX-License-Identifier" in line for line in lines[:3]):
        yield "does not say its license"
    if path.suffix in LICENSED and not any(AUTHOR in line for line in lines[:3]):
        yield f"does not say '{AUTHOR}' at the top"
    # Tests at the end of a file are not counted.
    code = next((index for index, line in enumerate(lines) if line == "#[cfg(test)]"), len(lines))
    limit = MOST_LINES.get(path.suffix)
    if limit and code > limit:
        yield f"has {code} lines, and the most is {limit}: divide it by what each part does"


def image_problems():
    """Images follow the folders of the interface: what a piece shows is in the folder with its name."""
    images = ROOT / "assets/images"
    used = set()
    for sheet in sorted((ROOT / "interface").rglob("*.css")):
        for name in re.findall(r"url\(([^)]*)\)", sheet.read_text(encoding="utf-8")):
            used.add(name)
            place = sheet.relative_to(ROOT).as_posix()
            if not re.fullmatch(r"(foundation|components|shell|windows)(/[a-z0-9-]+)+\.png", name):
                yield f"{place}: the image '{name}' must be in a folder, in lowercase and with '-' between words"
            elif not name.startswith("foundation/") and not (ROOT / "interface" / name).parent.is_dir():
                yield f"{place}: the image '{name}' is in a folder that does not exist in interface/"
            elif images.is_dir() and not (images / name).is_file():
                yield f"{place}: the image '{name}' does not exist"
    # The ones that the client opens by itself, such as the pointers of the mouse.
    for source in ROOT.glob("crates/*/src/**/*.rs"):
        used.update(re.findall(r'"((?:foundation|components|windows)/[a-z0-9/-]+\.png)"', source.read_text(encoding="utf-8")))
    for path in sorted(images.rglob("*")):
        if path.is_file() and path.relative_to(images).as_posix() not in used:
            yield f"{path.relative_to(ROOT).as_posix()}: nothing uses this image"


def style_problems():
    """The sheets in the folder of a window are all for that window, so what one says of a name also changes the other."""
    told = {}
    for sheet in sorted((ROOT / "interface/windows").rglob("*.css")):
        text = re.sub(r"/\*.*?\*/", "", sheet.read_text(encoding="utf-8"), flags=re.DOTALL)
        for selectors in re.findall(r"([^{}]+)\{", text):
            for selector in selectors.split(","):
                told.setdefault((sheet.parent, selector.strip()), set()).add(sheet.name)
    for (folder, selector), sheets in told.items():
        if len(sheets) > 1:
            yield f"{folder.relative_to(ROOT).as_posix()}: '{selector}' is in {' and '.join(sorted(sheets))}, and one changes the other"


def crate_problems():
    for manifest in sorted(ROOT.glob("crates/*/Cargo.toml")):
        crate = tomllib.loads(manifest.read_text(encoding="utf-8"))
        name = crate["package"]["name"]
        used = {used for used in crate.get("dependencies", {}) if used.startswith("kinetix-")}
        if name not in USES:
            yield f"{name}: is not in the list of crates of this check"
        elif used - USES[name]:
            yield f"{name}: cannot use {', '.join(sorted(used - USES[name]))}"


def main():
    problems = [f"{path.as_posix()}: {problem}" for path in files() for problem in file_problems(path)]
    problems += image_problems()
    problems += style_problems()
    problems += crate_problems()
    print("\n".join(problems) or "structure: nothing out of place")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
