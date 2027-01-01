# Styles

A `.css` file says how a window looks. It is a small part of the CSS of the web, with the same names and the same meaning;
what is not in this page is a mistake, shown with its file and line. The file of a window only changes that window.

```css
#hello { width: 200px; }
.name { flex: 1; color: var(--text-dialog); }
.name:hover { color: var(--text-highlight); }

@container (max-width: 180px) {
  .amount { display: none; }
}
```

## Selectors

| Written | What it chooses |
|---|---|
| `button` | by the element or the component |
| `#more` | by the `id` |
| `.name` | by the class |
| `*` | anything |
| `.list .name` | inside, at any depth |
| `.list > .name` | directly inside |
| `.name, .amount` | one or the other |
| `:hover` | the pointer is over it |
| `:active` | it is being pressed |
| `:disabled` | it is off, or something around it is |
| `:checked` | it is marked, or it is the chosen one |
| `:focus` | it receives what is typed |
| `:receives` | the thing that the player carries would go into this `item` |
| `:receives-inside` | it would go into an `item` that is inside this one |
| `:new` | the panel just opened |
| `:even` | the second, the fourth and so on of a `for` |
| `:last` | the last one that is seen of what it is in |

An `id` is stronger than any number of classes, and a class or a state is stronger than any number of elements. Between
equals, the last one wins. The [inspector](README.md#the-inspector) (Ctrl+Shift+I) shows which styles reached an element.

`@container (min-width: 300px)` and `(max-width: 300px)` ask about the width of the window that the style belongs to.

## Values

Sizes are in `px` or `%`, or `auto`. Colors are `#rrggbb` or `#rrggbbaa`. Images are `url(...)`: of the client, such as
`url(foundation/frames/raised.png)`, or of the addon, `url(addons/hello/picture.png)`.

The colors and sizes of the client are variables, used with `var(--text-dialog)`. They are all in
[`tokens.css`](../interface/foundation/tokens.css). Using them keeps an addon the same as the rest when they change.

## Size and place

| Property | What it takes |
|---|---|
| `width`, `height` | a size |
| `min-width`, `min-height`, `max-width`, `max-height` | a size |
| `margin` | one to four sizes, as in the web |
| `margin-top`, `margin-right`, `margin-bottom`, `margin-left` | a size |
| `padding` | one to four sizes; the parts have no name of their own |
| `border-width` | one to four sizes |
| `position` | `relative` or `absolute`, which is measured from the element it is written in |
| `top`, `right`, `bottom`, `left` | a size |
| `z-index` | a number; over 0 it is painted over everything else and is not cut |
| `overflow` | `visible` or `hidden` |
| `overflow-y` | `visible`, `auto` (a bar when it is needed) or `scroll` (always) |

## What is inside

| Property | What it takes |
|---|---|
| `display` | `flex`, `grid`, `block` or `none` |
| `flex-direction` | `row` or `column` |
| `flex-wrap` | `nowrap` or `wrap` |
| `flex` | a number: the share of the space that is left |
| `flex-grow`, `flex-shrink` | a number |
| `flex-basis` | a size |
| `align-items`, `align-self` | `start`, `center`, `end` or `stretch` |
| `justify-content` | `start`, `center`, `end` or `space-between` |
| `gap`, `row-gap`, `column-gap` | a size |
| `grid-template-columns` | sizes, or shares such as `1fr 2fr` |

## Text

The elements inside have the same, unless they say otherwise. Only `text-overflow` is just for the element where it is.

| Property | What it takes |
|---|---|
| `color` | a color |
| `text-outline` | the color of a line around the letters |
| `text-mark` | the color of what is between two `*`, which are not seen then, and of the words to press of `lines`. Without it they are letters as the others. With `own`, the words say it: `{#f0f000|these}` are yellow |
| `font-family` | names, separated by commas |
| `font-size`, `line-height` | a size in `px` |
| `font-weight` | `normal`, `bold` or a number |
| `text-align` | `left`, `center` or `right` |
| `white-space` | `normal` or `nowrap` |
| `writing-mode` | `horizontal-tb`, or `sideways-lr` for a line that is read from below to above |
| `text-overflow` | `clip` or `ellipsis`; a text that was cut is shown whole when the pointer rests on it |

## Look

| Property | What it takes |
|---|---|
| `background-color`, `border-color` | a color |
| `background-image` | an image or `none` |
| `background-position` | two sizes in `px` |
| `background-repeat` | `repeat` or `no-repeat` |
| `background-grey` | `yes` or `no`: the image is seen without any color. Not of the web |
| `background-scale` | a whole number from 1 to 4: how many times larger the image is seen, with sharp pixels |
| `background-tint` | a color that the image is painted with, for white images. Not of the web |
| `border-image-source` | the image of a frame, or `none` |
| `border-image-slice` | one to four numbers: how much of the image is its edge |
| `border-image-repeat` | `repeat`, or `stretch` for a middle that is made as large as the element |
| `opacity` | from 0 to 1 |
| `mix-blend-mode` | `normal`, or `plus-lighter` for the background, a color or a picture, to be added as light to what is behind it |
| `cursor` | `default` or `ns-resize` |
| `scroll-padding-top` | with `overflow-y`, how far from the top what is inside begins; only the bar is there, as beside the titles of a table |
| `scrollbar-images` | `var(--scrollbar)`, or six images: track, handle, up, down, and the two buttons while pressed |
| `click-sounds` | `var(--button-sounds)`, `none`, or two sounds: when it is pressed and when it is let go |
| `open-sound` | of a window: `var(--window-sound)`, `none`, or the sound of when it opens |
| `scrollbar-sounds` | as `click-sounds`, for the two buttons of the scroll bars inside. They already have them |
| `selection-color`, `prompt-color` | of an `input`: a color |

A sound is the number it has in the sounds of the game. How loud it is, the player chooses.
