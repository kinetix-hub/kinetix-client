# Components

The pieces that every window can use. To see all of them, in each of their states, run the client with
`--open components`. Their files are in [`interface/components`](../interface/components), and each one has an example
beside it.

"Path" is the place of a value that the component changes, such as `{own.name}`.

| Component | What it is | What it is given |
|---|---|---|
| `button` | a button | `text` |
| `get-coins` | the green button of the coins; it opens the page `get-coins` of `config/client.toml` | |
| `icon-button` | a small button with a picture | `icon`: `add`, `edit`, `erase`, `less`, `more`, `least`, `most`, `up`, `down`, `first`, `last`, `top` or `bottom`; `covers`: it is covered when it is disabled |
| `checkbox` | something to mark | `text`, `value`: path |
| `option` | a `checkbox` that can have a `help` beside it | `text`, `value`: path, `help` |
| `radio` | one choice among others | `text`, `value`: path, `option`: what it chooses |
| `select` | a list that opens | `value`: path, `items`: list of names, or `choices`: list of things with `name`, `hint` and `is-locked`, `texts`: where their texts are, `none`: the text of an empty name, `each`: a text of the language that goes around each name, as `{name}` |
| `tabs` | one button for each page | `value`: path, `items`: list of names, `texts`: where their texts are |
| `marked-tabs` | tabs that may be closed, or have something waiting in them | `value`, `items` and `texts` as in `tabs`, but each of the items has `name` and may have `why`, when it cannot be opened, and `notice`, what waits in it. The window gives the pictures, as `marked-tabs .icon.<name>` |
| `icon-tabs` | tabs with a picture, of which only the one that is seen has its name | `value`: path, `items`: path of a list, each with `name` and, when something waits in it, `calls`; with `why` it is darker and cannot be opened; `texts` and `hints`: where their texts are. The window gives the pictures, as `icon-tabs .picture.<name>` |
| `slider` | a number from 0 to 100, by dragging | `value`: path |
| `amount-slider` | a number from one to another | `value`: path; `least` and `most`: numbers |
| `place-slider` | how many of something that can be thousands: one by one in the first half, and then faster | `place`: path of a number from 0 to 1000; `steps`: path that gets `-1` or `1` from the buttons at its ends, or up to `1000` with Shift and Ctrl held |
| `large-thing` | a thing of the game twice as large, with the mark of its tier | `of`: path of the thing, with `large-tier` (from 0) beside its `tier` |
| `imbuement-icon` | the picture of the magic that was put in a thing | `of`: path of `{sheet, cell}`, as in `inspect` |
| `inspect-turn` | goes from what a player wears to its outfit, and back | `shows-outfit`: which one is seen now; `value`: made true when it is pressed |
| `perk-icon` | a perk of a weapon, which is grey until it is picked | `of`: path, as one of `proficiency.levels`; `step`: of the light that moves behind the picked ones, from 0 to 26; `pressed`: it can be chosen; `chooses`: path that gets its `code` then |
| `weapon-button` | opens what is learned with the weapon in the hand, with how much of the level was done around it | `of`: path of `proficiency.held` |
| `show-wheel` | opens the Wheel of Destiny of a player | `of`: the number of the player, or 0 for the own one |
| `item-slot` | the place of a thing of the game | `of`: path of the thing; `picture`: `head`, `neck`, `back`, `torso`, `right-hand`, `left-hand`, `legs`, `feet`, `finger` or `hip`, seen while it is empty; `valued`: whether it also shows what its loot is worth, as the player chose in the options |
| `stepper` | a number, typed or by its buttons | `value`: path, `least` and `most`: `least="{1}"` |
| `pager` | the buttons that turn the pages of a list | `value`: path of the page, from 0 to `last`; `page` and `pages`: what is read between the buttons |
| `search` | a field with a button that erases it | `value`: path |
| `text-area` | a long text that scrolls | `text` |
| `text-edit` | a long text that is written, and scrolls | `value`: path, `most`: `most="{200}"`, `fixed`: only to read and copy |
| `link` | a text to press | `text` |
| `help` | the small "i" that explains something | `text` |
| `progress-bar` | a bar that fills | `percent`: from 0 to 100 |
| `coin` | the picture of something that is paid or given, with its name under the pointer | `of`: `gold`, `bank`, `guild`, `tibia-coin`, `transferable`, `cosmetic-token`, `prey-wildcards`, `charm-points`, `charm-echoes`, `bounty-points`, `elite-bounty-points`, `hunting-task-points`, `soulseals`, `task-rerolls`, `dust`, `slivers`, `exalted-cores`, `lesser-fragments`, `greater-fragments`, `daily-reward-jokers` or `instant-access` |
| `value-row` | what something is, and how much | `text`, `value`; `coin` when it is money; `sign`: `gain` or `loss` |
| `kill-progress` | how many creatures were killed, in a bar with a part for each stage | `of`: path of something with `done`, `is-done` and `parts`, each with `filled`, from 0 to 100, and `goal`; `small`: lower |
| `large-bar` | a bar with a text over it | `percent`: from 0 to 100; `text`; `full`, when it is as full as it gets, which makes it green |
| `gauge` | how far a number is from what the player wants | `of`: path of something with `at`, from 0 to 100, `current` and `target`; `less` when it is good to be below it |
| `graph` | a line of what there was in the last minutes | `title`; `of`: path of something with `points`, from 0 to 1, `rows`, each with `text` and `place`: `lowest` for the last one, and `columns`, the texts below it |
| `damage-kinds` | how much of each kind there was in a damage | `of`: path of a list, each with `element`, `amount` and `percent` |
| `catalogue` | where a thing of the game is chosen, by its kind or its name. Only for windows of the client, which fills it | `data` and `choice`: paths; `traders`: whether it can also be by who buys it; `plain`: whether what the character has does not matter, as in the Cyclopedia |
| `task-prize` | what the points of the tasks buy, in its frame | `of`: path of something with `item`, and `second` for the other half of a bed, or `look`, or `own`: `promotion-point`, `elite-promotion-point`, `weekly-talisman` or `more-rerolls` |
| `premium-button` | opens the store where the Premium time is, or tells that the account has it | `has`: whether it has |
| `balance` | an amount of money | `amount`; `coin`: a name of `coin`; `all`, how much there was before some was used; `short`, when it is not enough; `usual`, the price without the sale; `free`, when it costs nothing; `most`, how much there can be; `unknown`, when it is not known yet; `text`, what is written in the place of `amount`, as a shorter form of it |
| `separator`, `vertical-separator` | a line between things | nothing |
| `frame` | a frame with a title | `caption`, and what is inside it |
| `folding-frame` | a frame that opens and closes | `caption`, `open`: path, and what is inside it |
| `addon-card` | who made an addon, what it does and what it asks for | `of`: path, as one of `addon-list`; its buttons go inside it |
| `dialog` | a window over the game | `title`, and what is inside it |
| `dragon-header` | the dragon over the edge of a dialog, as the first thing inside it; the dialog has a `margin-top` of 68 for it | `picture`: from 0 to 6; the client gives the ones of its own windows |
| `side-panel` | a window for the bars at the sides | `title`, `menu` for a button that opens a menu, with its `menu-hint`, `thing` for the icon, `up` for a button to what is around, `add` for one that opens another like it, with its `add-hint`, `expands` for one that shows more, pressed while `expanded`, `searches` for one that looks for something, with its `search-hint`, and what is inside it |
| `element-icon` | the icon of a kind of damage, as `fire` | `element` |
| `condition-icon` | something the character is under, as `poisoned` | `condition` |
| `condition-bar` | the frame with an image for each one, and what each means | `conditions` |
| `combat-controls` | how the character fights, beside the inventory | `small`: in one line |
| `account-badge` | what an account got in the game | `picture`: from `n1` to `n27`; `name` |
| `character-page` | everything that is told of a character: who it is, a menu, and the page that was chosen. Only one window can have it at a time, because what is chosen in it has one place, `cyclopedia-choice`. Its parts are `character-section` of the menu, the pages `character-general`, `character-offence`, `character-defence`, `character-misc`, `character-history`, `character-achievements`, `character-belongings`, `character-looks`, `character-bought`, `character-titles` and `character-worn`, and `character-stat` and `worn-slot` inside them | `of`: path, as `cyclopedia.character`. The history has `cause`, when it also tells it; the slot has `name` and `chosen` |
| `character-lines` | the numbers of a character, from its level to its training | `of`: path of them, as `player`; `hidden`: path of what is not shown, by the names of the bars; it is always given, and may have nothing |
| `ability-lines` | the eight skills of a character | `of`: path of them, as `player.skills`; `hidden`: as above |
| `ability-line` | one skill | `name`: as `sword`; `of`: path of it; `less`: whether it has no bar |
| `skill-line` | a number of the character, maybe with a bar and an icon | `text`, `value`, `hint`; `change`: `better` or `worse`; `percent`, `kind`, `icon`, `less` |
| `spell-icon` | the picture of a spell, or of a kind of spell with `class="group"` | `icon`: its number |
| `passive-icon` | the picture of what helps the character by itself | `icon`: its place in the image, from 0 |
| `emblem` | the emblem of a guild, half as large with `class="small"` | `of`: path of an emblem |
| `guild-mark` | a small picture of what happens in a guild | `of`: `calendar`, `coins`, `deposit`, `down`, `flag`, `hourglass`, `leader`, `letter`, `member`, `minus`, `no`, `peace`, `pencil`, `plus`, `search`, `skull`, `sword`, `up`, `vice` or `yes` |
| `guild-head` | what everybody can know of a guild | `of`: path of a guild, as `guild.own.page` |
| `calendar-day` | a day of a calendar. Its class is `near`, `away` (another month) or `marked`; the window gives its size | `day`: path of a map with `number`, `line` (a line at the right), `marks` (each with `name`, `season` or `reward`, and `about`), `events` (each with `text` and `color`), `about`, `has-top` and `is-alone` |
| `calendar-caption` | the name of a column of days | `text`; `line` |
| `figure-stand` | somebody seen twice as large, with buttons that turn it | `picture`: name of the picture; `turn`: path that gets `left` or `right` |
| `look-card` | somebody that can be chosen. The picture goes inside | `name`, `unnamed` for when there is no name, `chosen` |
| `dialog-frame` | the frame of a dialog, for what stays in its place. It has no margins inside | `title` |
| `compass` | the sides where a map can go, around the time of the day. The window does it, by the classes `n`, `ne`, `e`, `se`, `s`, `sw`, `w`, `nw` and `c` | `time`: how far the picture of the day goes, in pixels |
| `floor-bar` | the sixteen floors of a map, and the one that is seen | `pull`: path; `floor`: the one that is seen; `picture`: the name of another picture of them |
| `zoom-button` | makes a map larger or smaller. The window does it, by the classes `zoom-in` and `zoom-out` | `way`: `in` or `out` |
| `map-mark-icon` | the picture of a mark of the small map | `icon`: its number, from 0 to 39; `new`: with a light behind it |
| `action-bar` | a bar with buttons that do something | `of`: path of the bar; `side`; `back`, `forward`, `start` and `end`: the icons of its ends |
| `action-button` | one of those buttons | `of`: path of the button |
| `action-face` | what is over such a button, for when it is seen elsewhere | `of`: path of the button |
| `action-list` | the three actions of a button that has many | `of`: path of the list; `side`: where the bar is |
| `action-lock` | the lock of the bars of one side | `value`: path |
| `waiting-icon` | a spell that waits, with the icon inside of it | `percent`: how much is left; `text` |
| `amount-box` | a number of the character under its name, as the capacity in the inventory | `caption`; `value`; `state`: `worse` or `same` |

`items` with `texts="hello.page"` shows the text `hello.page.<name>` of each name. `select` without `texts` shows the
names themselves.

A component may also have a `.luau` in its folder, for what it does in every window that uses it. It says the names of
those windows, as `floor-bar.luau` does.

## Table

```xml
<table>
  <table-head>
    <table-title class="name" text="{tr('hello.name')}" />
    <table-title class="amount" text="{tr('hello.amount')}" />
  </table-head>
  <table-rows>
    <table-row for="one in own.list" set="{own.chosen}" to="{one.name}" checked="{one.name == own.chosen}">
      <table-cell class="name" text="{one.name}" />
      <table-cell class="amount" text="{number(one.amount)}" />
    </table-row>
  </table-rows>
</table>
```

`table`, `table-head`, `table-rows` and `table-row` hold what is inside them. Without titles, it is
`<table-rows class="untitled">`. `table-title` is given `text` and `order`
(`up` or `down` in the column that decides the order), and `table-cell` is given `text`. The width of each column is in the
style of the window, by its class.
