# Kinetix Client

A game client written in Rust for the Kinetix server, protocol 15.40.

**State:** it logs in through the website, shows the map that the server sends, and one walks with the keyboard or by
clicking. There is a chat with channels and private messages, inventory, open bags, battle list, spell list, action bars and a
minimap. Every key can be chosen, in presets with two keys for each action, and the options are kept. Music,
places, spells and the chat are heard, each as loud as the player wants.

## Run

You need [Rust](https://rustup.rs) and a C++ compiler. The version of Rust is chosen by the project.

```
cargo run --release
cargo run --release -- --help
```

Copy `config/client.example.toml` to `config/client.toml` and write there where the server is. The pages that the buttons
open are in the same file: a new account, buying coins, the manual and the others. `--config` uses another file.

The files of the game are read from `assets/things/`, or from the folder given with `--things`, and its
sounds from `assets/sounds/`, or the one given with `--sounds`. They are not here either, and without the sounds the client is only silent.

The images of the interface come with the project, in `assets/images/`. They belong to the original game, and the license of
the client does not cover them. Their folders are the same as those of `interface/`: the images of the button are in
`assets/images/components/button/`. The list of spells, `assets/spells.json`, and their
scenes, `assets/spell-previews.json`, are there and belong to the original game too.

## Change the interface

| Folder | What is there |
|---|---|
| `interface/foundation/` | colors, sizes and fonts |
| `interface/components/` | button, checkbox, list and other pieces used by the windows |
| `interface/windows/` | the windows, by area of the game |
| `locales/` | texts, one folder for each language |

A window has a `.ui` file (what is in it), a `.css` file (how it looks) and a `.luau` file (what it does). Save any of
them with the client open and the window changes. A mistake is shown with its file and line, and what was on the screen
stays. Ctrl+Shift+I opens the inspector: point at anything to see its files, its data and its styles.

[`docs/`](docs/README.md) has everything that these files can have, and how to make an addon: a folder with a window of
your own, that the player turns on in the options.

## Check a change

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
python tools/check_structure.py
```

## Make a package

```
python packaging/build_package.py --config <your client.toml> --things <files of the game> --sounds <its sounds>
```

It builds what a player needs in `target/package/`, with the licenses of everything that the client uses. The files of
the game are not ours to publish: without `--things`, the package says where the player puts them.

`--installer` makes an installer for Windows too, with [Inno Setup](https://jrsoftware.org) 6.
`packaging/announce_update.py` signs what tells the installed clients about it, and `packaging/announce_addons.py` the list
of the gallery of addons; how is written at their tops.

The client of a package has no black window. What it writes goes to `logs/`, beside the settings of the player, and the ten
last ones stay. If it ends by itself, the next time it shows a report, which is only sent if the player wants to and
`config/client.toml` says where.

## License

[GPL-3.0-only](LICENSE).
