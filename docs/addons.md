# Addons

An addon adds windows to the game. It is a folder with text files; nothing is compiled.

```
hello/
  addon.toml            who made it and what it asks for
  main.luau             what it does (optional)
  hello.ui              its window
  hello.css             how the window looks (optional)
  locales/en.toml       its texts (optional), one file for each language
```

The folder goes in `addons/`, inside the folder of the data of the player: "Open folder", in the page "Addons" of the
options (Ctrl+Shift+O), shows where it is. No addon is on until the player turns it on.

A bigger example, that keeps phrases and says them in the chat, is in [`addons/quick-phrases`](../addons/quick-phrases).

## A first addon

A window that counts, and remembers the number for the next time. The name of the folder is `hello`.

`addon.toml`

```toml
id = "hello"
name = "Hello"
version = "1.0.0"
author = "Your name"
about = "Counts how many times you press a button."
api = 1
```

`hello.ui`

```xml
<side-panel id="hello" title="{tr('hello.title')}" dock="right">
  <label class="count" text="{tr('hello.count', number: own.saved.count)}" />
  <button id="more" text="{tr('hello.more')}" />
</side-panel>
```

`hello.css`

```css
.count { text-align: center; color: var(--text-highlight); }
```

`main.luau`

```lua
local window = ui.window("hello")

if not state.get("own.saved.count") then
    state.set("own.saved.count", 0)
end

window:on("click", "#more", function()
    state.set("own.saved.count", state.get("own.saved.count") + 1)
end)
```

`locales/en.toml`

```toml
title = "Hello"
count = "Pressed: {number}"
more = "Press"
```

## `addon.toml`

| Key | What it is |
|---|---|
| `id` | the name of the folder: lowercase letters without accents, digits and `-`, beginning with a letter; up to 40 |
| `name` | what the player reads in the list; up to 40 letters |
| `version` | yours; up to 20 letters |
| `author` | who made it; up to 40 letters |
| `about` | optional: what it does, in up to 200 letters |
| `api` | the version of what this documentation describes: `1` |
| `permissions` | optional: what it asks the player for, such as `["read.chat"]` |

Any other key is refused, so that a word written wrong is noticed.

## Names

- The main window has the `id` of the addon. Other windows and components begin with it: `hello-list.ui`.
- The `id` of a window, or the `name` of a component, is the name of its file.
- `hello.css` only changes the window `hello`. Variables (`:root`) cannot be made, but those of the client can be used.
- `title` in `locales/en.toml` is `tr('hello.title')` in the window. A language without its file shows the English one, or
  the one that there is.
- Images are PNG files of the addon: `url(addons/hello/picture.png)`.

## Permissions

The player reads them before the addon is turned on, and can refuse. An update that asks for more waits for a new answer.

| Permission | What it opens |
|---|---|
| `read.player` | read `player`, `inventory`, `minimap` and what is around: level, skills, what it wears and where it is |
| `read.chat` | read `chat` and `messages`: what is said |
| `act.player` | make the character act, with the functions of [`game`](scripts.md#the-character) |
| `act.chat` | speak and change the channels, with the functions of [`chat`](scripts.md#chat) |

Without any of them an addon has its own windows, its own data, and `client.playing`. No permission opens the password,
the account, the options, the files of the computer or the data of another addon, and there is no internet.

What acts in the game works **once for each click or key** of the player. The second time in the same click is an error,
and so is acting when nobody pressed anything.

## Data

What an addon knows is in `own`, for its windows and for its script. What is in `own.saved` is written one second after it
changes and is there the next time, for every character. Turning the addon off does not erase it.

## Limits

| What | Most |
|---|---|
| Addons in the list | 64 |
| Files in one addon | 200 |
| Script | 1 MB, only as text |
| Memory of the script | 8 MB |
| Time of each answer | 20 ms, or 500 ms when it is the computer that is busy |
| `own` | 256 KB |
| `own.saved` | 60 KB |

An addon stops, with a warning, after 5 mistakes or after taking too long 3 times. It is back when the player turns it on
again. A file with a mistake keeps only its own addon out; the reason is in the list.

The windows of addons are closed at the login and at the list of characters. They cannot take the keyboard or the whole
screen: `main`, `modal` and `popup` are refused.

## The gallery

Players also find addons in the gallery of the client: options, "Addons", "Gallery". It shows the ones that whoever takes
care of the client has read before. To be there, the folder of your addon needs:

- only files that end in `.toml`, `.luau`, `.ui`, `.css`, `.png`, `.md` or `.txt`, and maybe a `LICENSE`;
- at most 200 files, 8 MB in all, and 4 MB packed;
- a new `version` for each change, as it is how the players get the "Update" button.

`gallery-about = "..."` in `locales/<language>.toml` is what the gallery says of the addon in that language; without it,
it is the `about` of `addon.toml`. An addon from the gallery also starts off, and the player still sees what it asks for.

Who takes care of the client signs the list with `packaging/announce_addons.py`; how is written at its top.
