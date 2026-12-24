# Use an icon pack

Drag the file from your computer onto the PraxelOS desktop. Every app, website and button the pack has an icon for changes at once, and **Undo** brings the old ones back.

On a phone, or if you would rather choose the file: **Settings, Look, Icons, Drop or choose a file**.

## Files that work

| | |
|---|---|
| **Android icon packs** | The `.apk` of a pack made for Nova, Lawnchair and other launchers, also as `.xapk` or `.apkm` |
| **Material and other icon sets** | The `.zip` or `.tgz` as you download it |
| **Linux themes** | `.zip`, `.tar`, `.tar.gz`, or the unpacked folder |
| **Any folder** | Drop the folder itself |
| **Single pictures** | SVG, PNG, JPEG, WebP, AVIF, GIF or ICO. Drop one on an icon to change only that icon |

Unpack `.7z`, `.rar` and `.tar.xz` files first and drop the folder. Icon fonts (`.ttf`, `.woff`) do not work. Look for the same icons as SVG files.

## Sets to try

These are free, and each was tested. Download one and drop it as it is.

| Set | Styles | File |
|---|---|---|
| [Material Symbols](https://fonts.google.com/icons) by Google, the newest | Outlined, Rounded and Sharp, each also filled | [svg-400-0.51.0.tgz](https://registry.npmjs.org/@material-symbols/svg-400/-/svg-400-0.51.0.tgz) (1.9 MB) |
| [Material Icons](https://fonts.google.com/icons?icon.set=Material+Icons) by Google, the classic | Filled, Outlined, Rounded, Sharp, Two-tone | [svg-0.14.15.tgz](https://registry.npmjs.org/@material-design-icons/svg/-/svg-0.14.15.tgz) (0.8 MB) |
| [Material Design Icons](https://pictogrammers.com/library/mdi/) by Pictogrammers, 7,400 icons | Filled and outlined | [svg-7.4.47.tgz](https://registry.npmjs.org/@mdi/svg/-/svg-7.4.47.tgz) (1.3 MB) |
| [Bootstrap Icons](https://icons.getbootstrap.com/) | Outlined and filled | [bootstrap-icons-1.13.2.tgz](https://registry.npmjs.org/bootstrap-icons/-/bootstrap-icons-1.13.2.tgz) (0.9 MB) |

## How it finds the right icon

An Android pack says which app each icon is for, so Jellyfin gets the Jellyfin icon. Otherwise the name decides, first the app's own, then what it does: Files takes `folder`, Schedule takes `clock`. An app you install later gets its icon by itself. What the pack does not have keeps its PraxelOS drawing, or stands on the background the Android pack brings for that.

To choose for yourself, right-click an icon (or press it for a moment), open **Change name and icon** and then **Pack**. There you can search all icons of your packs.

## What you can set

In **Settings, Look, Icons**, once a pack is in use:

- **Style**, when the pack has several
- **Print them** on plates or without, for icons in one colour. Icons in their own colours stay as they are
- **Small signs too**, in menus, buttons and lists
- **Files and folders too**, when the pack has those

## Good to know

- A file may have 400 MB, or 100 MB when you reach PraxelOS through Cloudflare. There is room for 12 packs with 40,000 icons each.
- Packs are only read, never run. Drawings are written again without scripts, links or anything from outside.
- They stay on your server in `/var/lib/praxel-os/icons`, and the **settings backup** includes them. The file from **Settings, Home, Export** does not, so add the packs again on another server.
- The rights to a pack belong to whoever made it. For your own desktop that is what packs are for. Ask before you show a paid one in something you publish.
