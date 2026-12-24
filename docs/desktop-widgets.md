# Praxel Widgets for Windows

Live widgets on your Windows desktop, in the spirit of Rainmeter and written in Rust: one small program, nothing to install. They show this PC, your PraxelOS server and the weather. Each one is a short text file, so you can change it or make your own. Rainmeter's `.ini` skins do not load.

1. Download [praxel-widgets.exe](https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest/download/praxel-widgets.exe) from the [releases page](https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest). It is about 1.5 MB. Put it into a folder where it can stay.
2. Start it. Windows [warns you first](#windows-warns-about-it). Then a clock, this PC and the network appear on the right.
3. Click the purple **P** next to the Windows clock to switch widgets on and off, or to start them with Windows. Windows hides it at first: click the small arrow next to the clock, and drag the **P** out if you want to keep it in sight.
4. Drag a widget to move it. Right-click it for its size, opacity, **Keep above other windows**, or to edit it.

For a newer version, choose **Quit** in the menu of the **P** and put the new file in place of the old one. Your widgets stay as they are.

## Windows warns about it

The program has no signature that Microsoft knows, because such a signature costs money every year. So Windows is careful with it:

- Your browser may say that the file is not commonly downloaded. Choose **Keep**. In Edge it is behind the three dots.
- Then Windows says "Windows protected your PC". Click **More info**, and then **Run anyway**. It asks this once for each new version.
- **Smart App Control**, which some PCs with Windows 11 have switched on, blocks such a program without that choice. The widgets do not run on those PCs.

Do this only with the file from the releases page above. GitHub signs which source it was built from. With GitHub's command-line tool you can check that: `gh attestation verify praxel-widgets.exe --repo O-FALLEN-ANGEL-O/praxel-os`.

## Show your server

1. In PraxelOS open **Settings, Security, Widget devices** and choose **Add a device**. Copy the key.
2. In the menu of the **P** open **Server and weather**, then enter the server's address, as your browser shows it, and the key. `localhost:7700` works only while your `ssh` window is open. For the weather, enter your town.
3. Switch on **My server** or **All servers**.

The key can only read these numbers, and you can remove it in PraxelOS at any time. Windows stores it locked to your account.

## Make your own

The widgets are text files in **Documents, Praxel Widgets**. **Open the widgets folder** in the menu of the **P** shows them. Edit one and it changes on the desktop as soon as you save. Copy one to make a new widget.

```toml
name = "Processor"
width = 200
height = 80
every = 1                  # seconds between redraws
background = "#12151DD9"   # the last two digits are how solid it is
radius = 18

[[item]]
text = "Processor {cpu}%"
size = 16
x = 18
y = 14

[[item]]
type = "bar"
value = "cpu"
x = 18
y = 48
w = 164
```

| `type` | Takes | |
|---|---|---|
| `text` | `text`, `size`, `font`, `align`, `w` to shorten | `font` is light, regular, semibold, bold, icons, or a font file |
| `bar`, `ring` | `value`, `w`, `max`, `track` | Turns red from 90% |
| `graph` | `value`, `w`, `h`, `max` | The last 60 values |
| `list` | `of`, `rows`, `w` | `of` is `servers`, `alerts`, `disks` or `server.disks` |
| `box` | `w`, `h`, `radius` | |
| `image` | `file`, `w`, `h` | A PNG next to the skins |
| `calendar` | `w`, `size` | This month |

All of them take `x`, `y` and `color`. Any item with `w` and `h` can have `click`: a web address, a program, a `.txt` file next to the skins, or `server` to open PraxelOS. Only use skins from people you trust, since a click can start a program.

| Write in a text | Shows |
|---|---|
| `{time:HH:mm}`, `{time:dddd, d MMMM}`, `{utc+5.5:h:mm a}` | The time here, the date, the time elsewhere |
| `{cpu}` `{mem}` `{mem_used}` `{mem_total}` `{uptime}` | This PC |
| `{disk.c}` `{free.c}` | How full a disk is, and what is free |
| `{down}` `{up}` `{battery}` `{charging}` | Network and battery |
| `{server}` `{server.status}` `{server.cpu}` `{server.mem}` `{server.disk}` `{server.down}` `{server.up}` `{server.uptime}` `{server.apps}` `{server.alerts}` | Your server |
| `{weather.town}` `{weather.temp}` `{weather.text}` `{weather.feels}` `{weather.high}` `{weather.low}` `{weather.wind}` | The weather |
| `{file:notes.txt}` | A text file next to the skins |

`praxel-widgets --picture skin.toml out.png` draws a skin to a file.

## Remove it

In the menu of the **P** switch off **Start with Windows**, then choose **Quit**. Delete the program and two folders: **Documents, Praxel Widgets**, which also holds your notes and your own widgets, and `%LOCALAPPDATA%\Praxel Widgets` with the settings. In PraxelOS remove the device under **Settings, Security, Widget devices**.

## Build it

On Windows, with Rust from [rustup.rs](https://rustup.rs). This kind of Rust brings its own linker, so it needs nothing else:

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu build --release --manifest-path desktop-widgets/Cargo.toml
```

The program is then in `desktop-widgets/target/release`.
