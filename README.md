# Kinetix Client

A game client written in Rust for the Kinetix server, protocol 15.40.

**State:** it logs in through the website, shows the map that the server sends, and one walks with the keyboard or by
clicking. There is a chat with channels and private messages, inventory, open bags, battle list, action bars with hotkeys and
a minimap. Most of the options do nothing yet, and there is no sound.

## Run

You need [Rust](https://rustup.rs) and a C++ compiler. The version of Rust is chosen by the project.

```
cargo run --release
cargo run --release -- --help
```

The files of the game are read from `assets/things/`, or from the folder given with `--things`, and are not here either.

The images of the interface belong to the original game and are not here. They are read from `assets/images/`; without
them the windows open without frames. Their folders are the same as those of `interface/`: the images of the button are
in `assets/images/components/button/`.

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

## License

[GPL-3.0-only](LICENSE).
