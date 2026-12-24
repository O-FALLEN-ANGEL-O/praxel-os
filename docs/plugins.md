# Make an add-on for PraxelOS

An add-on is a folder with a `plugin.json` and an `index.html`. PraxelOS opens it in its own window, locked in a frame that cannot see your session, the rest of PraxelOS or the internet. It gets only what it asks for in `needs`.

```json
{ "id": "word-count", "name": "Word count", "about": "Counts words", "version": "1.0.0",
  "icon": "file-text", "needs": [], "wasm": "count.wasm" }
```

`icon` is the name of a [Lucide](https://lucide.dev/icons) sign that PraxelOS brings along: [ui/js/icons.js](../ui/js/icons.js) has the list, and any other name gives a parcel. PraxelOS draws it on a painted plate, so it looks like the other icons and changes with the icon pack. Add `"colors": ["#23607E", "#17465D"]`, and the plate gets the PraxelOS ink that comes closest to the first one.

Copy the folder to your server, then **App Store, Add-ons, Install your own**.

```html
<link rel="stylesheet" href="sdk.css"> <!-- the PraxelOS look, following your theme -->
<script src="sdk.js"></script>
<script src="app.js"></script>         <!-- scripts must be files, not inside the page -->
```

| In `app.js` | Needs | |
|---|---|---|
| `await praxel.files()` | `files` | The folder you chose when installing, and the files in it and below, at most 5,000 and none whose name begins with a dot: `{ folder, files: [{ path, size, when }] }` |
| `praxel.url(path)` | `files` | Its address, for `<img>`, `<audio>`, `<video>` or `fetch` |
| `await praxel.load()`, `await praxel.save(data)` | | Its own saved data, up to 2 MB |
| `praxel.pages(element)` | | Makes a list or grid fit the screen: what does not fit goes on a next page |
| `praxel.inks(name)` | | Three printing inks for a name, always the same ones: colour, shade, and text on it. For covers and labels |
| `await praxel.notify(text)` | `notify` | A message in PraxelOS |
| `await praxel.call(input)` | | Runs `handle` in its WebAssembly file on the server, and gives you the bytes it answers |

## The look

`sdk.css` brings the typefaces and these pieces. They follow the look of the desktop: in the Windows 11 look your buttons, fields and letters are those of Windows 11, without a line from you. `<html data-os="windows">` tells your own CSS which look is on.

| | |
|---|---|
| `.btn`, `.btn.main` | A key that goes in when pressed, and the one main key of a screen |
| `.seg` with `<button aria-pressed="true">` | A few choices side by side |
| `.empty` | What to show while there is nothing yet |
| `.muted`, `.num`, `.cut` | Quieter text, figures that line up, one line that ends in dots |
| `var(--font)`, `var(--plate)`, `var(--mono)` | Text, headings and signs, code |
| `var(--surface-1)`, `var(--text)`, `var(--muted)`, `var(--accent)`, `var(--paint)` | The colours of your theme |

The three add-ons in `plugins/` are written this way.

## WebAssembly

The file exports `memory`, `alloc(length) -> address` and `handle(address, length) -> address << 32 | length`. It can only compute: no files, no network, 64 MB of memory and a fixed amount of work for each call. `examples/word-count` is a complete one in Rust.
