# Make windows and addons

Everything on the screen of Kinetix Client is made of text files: what a window has, how it looks and what it does. The
windows of the client and those of addons are made in the same way.

| Page | What is there |
|---|---|
| [Addons](addons.md) | the files of an addon, a first one to copy, permissions and limits |
| [Windows](windows.md) | the `.ui` files: elements, attributes and values |
| [Components](components.md) | buttons, lists, fields and the other pieces that are ready |
| [Styles](styles.md) | the `.css` files: selectors and properties |
| [Scripts](scripts.md) | the `.luau` files: functions, events and the data |

## Try it

1. Run the client. Open the options with Ctrl+Shift+O and, in "Addons", press "Open folder".
2. Make the folder of your addon there. The [first addon](addons.md#a-first-addon) is a good start.
3. Turn it on in the same page. From then on, save a file and the window changes at once.

A mistake is shown with its file and line, and what was on the screen stays.

## The inspector

Ctrl+Shift+I opens it. Point at anything on the screen: a line goes around it and the inspector shows

- the file and the line where it was written, and those of its component;
- its size and its place in the window;
- the data that it shows or changes, with what it has now;
- its styles, the strongest first, with the file and the line of each one. What another style replaced is grey.

The first click only chooses: it does not press the button under it. After it the window works as always, and what the
inspector shows follows it. "Choose" looks for another element; the names at the top go to the ones around it and to the
ones inside it. What is typed in a password is never shown.
