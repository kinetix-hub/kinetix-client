# Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
# SPDX-License-Identifier: GPL-3.0-only

"""Builds the client and puts it in a folder and a .zip with all that a player needs, in target/package/.

The files of the original game are not ours to publish. Without --things, the package says where to put them.
"""

import argparse
import hashlib
import json
import os
import platform
import shlex
import shutil
import subprocess
import sys
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCE = "https://github.com/kinetix-hub/kinetix-client"
SYSTEMS = {"Windows": ("windows-x64", "x86_64-pc-windows-msvc", "Kinetix.exe"), "Linux": ("linux-x64", "x86_64-unknown-linux-gnu", "kinetix")}
# What a player can change, and that a new version does not take away without a copy.
CHANGEABLE = ("interface", "locales", "addons", "config")
# What the interface starts with is in the last one.
FOLDERS = ["interface", "locales", "addons"]
FILES = ["LICENSE", "config/client.example.toml", "tests/screens/simulated.toml"]
OWN_ASSETS = ["spells.json", "spell-previews.json"]
NOTICES = ("license", "licence", "copying", "notice", "copyright", "unlicense")
README = """Kinetix {version}

Open {program}.

{missing}What you choose is kept in your own folder of the system, and not here. Changing a file of `interface/` or `locales/` changes
the client; what each of them can have is explained in {source}/tree/main/docs.

This program is free software, under the GPL-3.0 (LICENSE). Its source code is in {source}, commit
{commit}. What it uses from others is in THIRD-PARTY-LICENSES.txt.
"""


def run(*command):
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8").stdout


def build(target):
    """Apart from the other builds, because it is made in another way. Returns the folder where it is."""
    home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    # The program would tell the folders of this computer, which have the name of its user.
    flags = [f"--remap-path-prefix={ROOT}=kinetix-client", f"--remap-path-prefix={home}=cargo"]
    if "windows" in target:
        # Without the first one, the player would have to install the libraries of Microsoft.
        flags += ["-Ctarget-feature=+crt-static", "-Clink-arg=/PDBALTPATH:%_PDB%"]
    told = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
    # The same in what is written in C++.
    told["CXXFLAGS"] = f"/d1trimfile:{home}\\" if "windows" in target else f"-ffile-prefix-map={home}=cargo"
    if " " in told["CXXFLAGS"]:
        told |= {"CC_SHELL_ESCAPED_FLAGS": "1", "CXXFLAGS": shlex.quote(told["CXXFLAGS"])}
    command = ["cargo", "build", "--release", "--locked", "--target", target, "-p", "kinetix-client", "--features", "packaged"]
    subprocess.run(command, cwd=ROOT, check=True, env=told)
    folder = json.loads(run("cargo", "metadata", "--format-version", "1", "--no-deps"))["target_directory"]
    return Path(folder) / target / "release"


def packages(target):
    """What ends up inside the program, and not what only helps to build it."""
    told = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target))
    known = {package["id"]: package for package in told["packages"]}
    nodes = {node["id"]: node for node in told["resolve"]["nodes"]}
    waiting = [package["id"] for package in told["packages"] if package["name"] == "kinetix-client"]
    found = set()
    while waiting:
        one = waiting.pop()
        if one in found:
            continue
        found.add(one)
        waiting += [use["pkg"] for use in nodes[one]["deps"] if any(kind["kind"] is None for kind in use["dep_kinds"])]
    return sorted((known[one] for one in found if known[one]["source"]), key=lambda package: (package["name"], package["version"]))


def licenses(target):
    """Each text once, below everyone who uses it."""
    texts, without = {}, []
    for package in packages(target):
        folder = Path(package["manifest_path"]).parent
        name = f"{package['name']} {package['version']} ({package['license']}) {package['repository'] or ''}".strip()
        files = [file for file in folder.rglob("*") if file.is_file() and file.name.lower().startswith(NOTICES) and file.suffix.lower() in {"", ".txt", ".md", ".mit", ".apache"}]
        for file in sorted(files):
            text = file.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
            users = texts.setdefault(text, [])
            if name not in users:
                users.append(name)
        if not files:
            without.append(name)
    parts = ["\n".join(users) + "\n\n" + text for text, users in texts.items()]
    if without:
        parts.append("These came without the text of their license, which is named beside each one:\n\n" + "\n".join(without))
    return ("\n\n" + "=" * 100 + "\n\n").join(parts) + "\n"


def prints(folder):
    files = sorted(file for name in CHANGEABLE for file in (folder / name).rglob("*") if file.is_file())
    return "".join(f"{hashlib.sha256(file.read_bytes()).hexdigest()}  {file.relative_to(folder).as_posix()}\n" for file in files)


def compiler():
    """Inno Setup, from https://jrsoftware.org, which makes the installer of Windows. `ISCC` may say where it is."""
    places = [Path(os.environ[name]) for name in ("ProgramFiles(x86)", "ProgramFiles") if name in os.environ]
    places.append(Path(os.environ.get("LOCALAPPDATA", "")) / "Programs")
    found = shutil.which(os.environ.get("ISCC", "ISCC")) or next((place / "Inno Setup 6/ISCC.exe" for place in places if (place / "Inno Setup 6/ISCC.exe").is_file()), None)
    return found or sys.exit("the installer needs Inno Setup 6, from https://jrsoftware.org")


def copy(source, to):
    to.parent.mkdir(parents=True, exist_ok=True)
    if source.is_dir():
        shutil.copytree(source, to)
    else:
        shutil.copy2(source, to)


def main():
    asked = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument("--config", type=Path, help="where the server is; without it the player has to write one")
    asked.add_argument("--things", type=Path, help="files of the game, which go in with the images of the interface")
    asked.add_argument("--sounds", type=Path, help="sounds of the game")
    asked.add_argument("--folder-only", action="store_true", help="does not make the .zip")
    asked.add_argument("--installer", action="store_true", help="makes the installer of Windows too, with Inno Setup 6")
    asked = asked.parse_args()
    # Before the long work.
    installs = compiler() if asked.installer else None

    system, target, program = SYSTEMS.get(platform.system()) or sys.exit("there is no package for this system yet")
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    built = build(target)

    place = ROOT / "target/package"
    folder = place / f"Kinetix-{version}-{system}"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    copy(built / ("kinetix-client" + Path(program).suffix), folder / program)
    symbols = built / "kinetix_client.pdb"
    if symbols.is_file():
        # Not for the player: it tells where a client of this package was when it ended by itself.
        copy(symbols, place / f"{folder.name}.pdb")
    for name in FOLDERS + FILES:
        copy(ROOT / name, folder / name)
    for name in OWN_ASSETS:
        if (ROOT / "assets" / name).is_file():
            copy(ROOT / "assets" / name, folder / "assets" / name)
    if asked.config:
        # A mistake here would only be seen by who installs it.
        server = tomllib.loads(asked.config.read_text(encoding="utf-8"))["server"]
        if not server.get("login") or not server.get("key"):
            sys.exit(f"{asked.config} does not say the login or the key of the server")
        if any(own in server["login"] for own in ("localhost", "127.0.0.1")):
            print("warning: the server of this package is this computer")
        copy(asked.config, folder / "config/client.toml")
    missing = []
    if asked.things:
        copy(asked.things, folder / "assets/things")
        copy(ROOT / "assets/images", folder / "assets/images")
    else:
        missing.append("The files of the original game are not here: they go in `assets/things/`, and the images of the interface in\n`assets/images/`.\n\n")
    if asked.sounds:
        copy(asked.sounds, folder / "assets/sounds")
    if not asked.config:
        missing.append("Copy `config/client.example.toml` to `config/client.toml` and write there where the server is.\n\n")

    commit = run("git", "rev-parse", "HEAD").strip()
    if run("git", "status", "--porcelain").strip():
        commit += ", with changes that are not in it"
        print("warning: there are changes without a commit, and the source of this package is not published")
    told = README.format(version=version, program=program, missing="".join(missing), source=SOURCE, commit=commit)
    (folder / "README.txt").write_text(told, encoding="utf-8")
    (folder / "THIRD-PARTY-LICENSES.txt").write_text(licenses(target), encoding="utf-8")
    (folder / "files.sha256").write_text(prints(folder), encoding="utf-8", newline="\n")

    files = sorted(file for file in folder.rglob("*") if file.is_file())
    print(f"{folder}: {len(files)} files, {sum(file.stat().st_size for file in files) / 1e6:.1f} MB")
    if not asked.folder_only:
        packed = place / f"{folder.name}.zip"
        with zipfile.ZipFile(packed, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
            for file in files:
                archive.write(file, file.relative_to(place))
        print(f"{packed}: {packed.stat().st_size / 1e6:.1f} MB")
    if installs:
        name = f"{folder.name}-setup"
        given = [f"/DVersion={version}", f"/DPackage={folder}", f"/DName={name}", f"/O{place}", "/Qp"]
        subprocess.run([installs, *given, ROOT / "packaging/windows.iss"], check=True)
        print(f"{place / name}.exe: {(place / f'{name}.exe').stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
