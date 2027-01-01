# Windows

A `.ui` file has one window or one component. It looks like HTML, but only what is in this page exists; anything else is a
mistake, shown with its file and line.

```xml
<dialog id="hello" title="{tr('hello.title')}" dock="center">
  <label if="{!own.names}" text="{tr('hello.nobody')}" />
  <row for="person in own.names">
    <label class="name" text="{person.name}" />
    <button class="remove" text="{tr('hello.remove')}" />
  </row>
</dialog>
```

## Elements

| Element | What it is |
|---|---|
| `box` | an empty piece, for images and for what is painted by the style |
| `row` | puts what is inside it side by side |
| `column` | puts what is inside it one below the other |
| `label` | a text |
| `input` | a field to write in |
| `lines` | a long text that grows at its end, such as a chat; cheap with thousands of lines |
| `item` | a thing of the game, as what the character wears |
| `picture` | something that the client draws while the game goes on, as the small map |
| `plot` | a line that goes through numbers, for a graph |
| `slot` | in a component, the place of what the window puts inside it |

Every other element is a [component](components.md). What is not a `row` puts its content one below the other.

## Values

What is between `{` and `}` is worked out, and again each time that the data changes. Nobody writes code to update a window.

| Written | What it gives |
|---|---|
| `{own.name}` | a value of the [data](scripts.md#the-data) |
| `{'text'}` | a text |
| `{a == b}` | whether they are the same |
| `{!a}` | whether it is nothing, false or an empty text |
| `{'skill.' + id}` | one text after the other; `( )` groups |
| `{tr('hello.count', number: own.count)}` | `tr`: a text of the language, with what goes inside it |
| `{number(own.gold)}` | `number`: a number as the language writes it: 1,234 or 1.234 |
| `{server(text)}` | `server`: what the server said, in the language in use |
| `{percent(own.count, from: 0, to: 50)}` | `percent`: how far a number is between two others, from 0 to 100 |

Anything longer belongs in the script. Text and values can be mixed: `text="{own.count} of 10"`.

## Attributes

### Any element

| Attribute | What it does |
|---|---|
| `id` | its name, one in the window: `#name` in styles and scripts |
| `class` | words for styles and scripts, separated by spaces |
| `style` | styles that depend on a value: `style="width: {own.percent}%"` |
| `for` | one copy for each item of a list: `for="person in own.names"`. In a window, there is one window for each item, and the client opens them |
| `if` | is there only when it is true. An empty list is true; use nothing (`nil`) for "no items" |
| `disabled` | does not answer, and has the state `:disabled`. So does everything inside |
| `checked` | has the state `:checked` |
| `hint` | the text shown beside the pointer when it rests there |
| `soon` | shows the hint at once |
| `through` | presses go to what is behind it |
| `reveal` | the list scrolls until it is seen when this becomes true |
| `shows` | shows states that are not happening, for pages of examples: `shows="hover active"` |

### What a press does

They change the data without a script. The script is told of it with the event `change`.

| Attribute | What it does |
|---|---|
| `toggle` | turns a value on and off: `toggle="{own.open}"` |
| `set` | gives a value the one in `to`: `set="{own.page}" to="list"` |
| `to` | the new value of `set`, or how much `step` adds |
| `step` | adds to a number, inside `limits`: `step="{own.amount}" to="-1" limits="0 10"` |
| `drag` | the number follows the pointer from one side of the element to the other, inside `limits` |
| `limits` | the least and the most of `step`, `drag` and of an `input` with a number |
| `grip` | with `drag`: the width of the handle, in pixels |
| `pull` | while it is held, the value has `up` and `right` (how much it went up and to the right), and `x` and `y` (where the pointer is, from the corner). After that it is empty |
| `repeats` | goes on while the button of the mouse is held |
| `sweeps` | does it as soon as the button goes down, and also when the pointer passes over it with the button down, as in a table of colors |
| `dismiss` | makes a value false when something else is pressed, for lists that open |
| `closes` | closes the window |
| `moves` | carries a window that is over the game |
| `carries` | carries a side panel, by its title |
| `sizes` | changes the height of a side panel |
| `folds` | folds a side panel, and unfolds it |
| `cell` | which square of the `background-image` is seen, counted from 0. The image has lines of squares with the size of the element. Without a number, none is |
| `sector` | the element is only a part of a ring around its middle, as the slice of a wheel: `inner outer from to`, two radii and two angles in degrees, which go from the right side to below. With an empty text there is none. Only that part has the `background-color` and the border, drawn on its edge, and answers to the pointer |

### `input`, `lines`, `item`, `picture` and `plot`

| Attribute | What it does |
|---|---|
| `text` | of `label`: what it says |
| `value` | of `input`: where what is typed is kept: `value="{own.name}"` |
| `prompt` | of `input`: what it shows while it is empty |
| `secret` | of `input`: shows dots |
| `most` | of `input`: the most letters |
| `multiline` | of `input`: the text has many lines, and the field is as high as they need |
| `fixed` | of `input`: what it has can be read and copied, but not changed |
| `main` | of `input`: has the keyboard when no other field has it. Not for addons |
| `zoom` | of `item` and `picture`: how many times larger than its picture it may be drawn, from 1 to 8, when there is room for it: `zoom="2"`. Without it, a thing is only made larger from 64 pixels on |
| `valued` | of `item`: whether it also shows what its loot is worth, when the player chose to see it in the options |
| `of` | of `lines`: the list with the lines; each one has `number` (which only grows), `text` and `color`; with `colored`, the text says the color of some words, as in `{#f0f000|these}`; with `links`, what is between `{` and `}` in the text can be pressed, has the color `text-mark` and comes in `event.word`. Of `item`: where the thing is, as `of="{inventory.head}"`; it has `id` and `amount`, or `outfit` and `colors`, or `picture`, one of the store; with `is-shadow` only its shape is seen, and with `cover`, a color like `#ffffff`, it is covered by it as much as `covered` says, from 0 to 1. Of `picture`: `minimap`, or the path of its name. Of `plot`: a list of numbers from 0 (below) to 1 (above) |

With `limits="1 100"` an `input` only takes numbers.

A `picture` of the `minimap` has 106 by 109 pixels. A click on it walks there, with the button down it is carried, and
the other button opens the menu of its marks, also in the window of an addon.

What `inventory` has can be looked at, used and carried by the mouse, also from the window of an addon, exactly as in
the windows of the client. A thing that an addon keeps in `own` is only shown.

### The window

| Attribute | What it does |
|---|---|
| `dock` | where it opens: `left`, `right`, `top`, `bottom`, `map`, `center` or `pane`, over the first bar. Addons do not open in `top`, `bottom` and `pane` |
| `panel` | it lives in the bars at the sides; `side-panel` already has it |
| `behind` | is painted behind the map |
| `modal` | nothing else answers while it is open. Not for addons |
| `beside` | the name of a modal window; the pointer still reaches this one while that one is open. Not for addons |
| `escapes` | Esc reaches it as `cancel` while it is in the front, also when nobody types in it |
| `pages` | with `escapes`, Tab and Shift+Tab reach it as `next` and `previous` in the same way, for a window with pages |
| `popup` | opens at the pointer and closes with a press elsewhere. Not for addons |

An addon opens its windows in `left`, `right`, `map` or `center`.

## Components of your own

A component is a piece to use many times. Its file has the name of the component.

```xml
<component name="hello-line" props="name amount" local="open=false">
  <label class="name" text="{name}" toggle="{open}" />
  <label if="{open}" text="{number(amount)}" />
</component>
```

```xml
<hello-line for="person in own.names" name="{person.name}" amount="{person.amount}" />
```

| Attribute | What it does |
|---|---|
| `name` | what it is called |
| `props` | the values that it is given, by name |
| `local` | values of each copy, with how they begin |

Any other attribute can be given to a component too, as `class` or `if`, and it works on the whole of it.
