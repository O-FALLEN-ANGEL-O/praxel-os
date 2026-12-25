# PraxelOS

Your own Linux server as a desktop in the browser: files, terminal, an app store, backups and everything else, on a computer, a tablet and a phone. It is one program written in Rust, with no database and nothing else to run.

```bash
curl -fsSL https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest/download/install.sh | sudo bash
```

Run it on the server, without the word `sudo` if you sign in as `root`. It takes a minute or two, shows how to open PraxelOS, and later brings newer versions the same way. Or do all of it [from your own computer in one line](docs/install.md), on Windows, a Mac or Linux.

![PraxelOS on a computer, a tablet and a phone](docs/screens.png)

## What it does

Everything works on phones, tablets and computers, and every app fits one screen: what does not fit goes on a next page (swipe, mouse wheel, Page Down or the arrows) instead of running off the bottom. Only text without an end, such as logs, chats and the editor, scrolls inside its own frame. Phones get full-screen apps with Back, touch-sized buttons and a terminal key row. Larger screens get windows, snapping and a shelf for your apps.

| App | |
|---|---|
| **App Store** | 30 apps in one click: Nextcloud, Jellyfin, n8n, Vaultwarden, Ollama, WordPress, databases and more. Or add your own from a Compose file |
| **Servers** | Add other Linux servers with a password or key, test the connection, and see them all at once. Files, terminal, programs and services work on each |
| **Files** | Upload, download, edit, preview, search, compress, permissions, and a Trash you can restore from |
| **Terminal** | Tabs, split view, saved snippets, and sessions that go on after you close the window or restart PraxelOS |
| **Monitor** | Processor, memory, disk and network for the last 5 minutes and 24 hours, and programs |
| **Backups** | Apps, databases, folders and settings, now or on a schedule, keeping as many copies as you choose |
| **AI** | Chat with OpenAI, Anthropic, OpenRouter, Groq, your own Ollama or any compatible service, with a cost counter and a monthly limit |
| **Projects** | Build your own code from Git to staging, release it, go back. A version that does not answer is never put live |
| **Domains** | Cloudflare DNS records, and a warning before a certificate ends |
| **People and keys** | Accounts, sudo and SSH keys on the server |
| **Settings** | Your look, people, lock, notifications, the name and time zone of the machine, and restarts planned for the night |
| **Containers, Services, Updates, Schedule, Network** | Docker, systemd, system updates, cron and the firewall without commands |
| **Add-ons** | Music, a book Reader and a video Library, or [your own](docs/plugins.md), each locked in its own frame |

**More people.** Give your family or your team a way in of their own, with their own desktop and only [the apps you choose](docs/people.md). Lock the screen when you leave, and find your windows as they were.

**First steps** takes a new owner through the rest: a second lock, a copy of the key, nightly copies, the first app, and the way to open it on a phone.

Problems reach you in PraxelOS and through ntfy, Telegram, email, WhatsApp or a webhook. Ctrl+K searches everything.

## Make it yours

![Six of the ten looks: Windows 11, macOS, Ubuntu, KDE Plasma, Windows XP and Windows 95](docs/looks.jpg)

| | |
|---|---|
| **The whole look** | One click makes everything look [like Windows 11, macOS, Ubuntu, Fedora, KDE Plasma, Linux Mint, Android, Windows XP or Windows 95](docs/looks.md): bars, menus, windows, icons, typeface, colours and wallpaper. Then change any part of it, or stay with PraxelOS' own |
| **Wallpaper** | Ten scenes, such as a harbour, tea hills, folded paper or a campfire at dusk. The server draws them in Rust, for the exact size of each screen and in the light of the hour. Or use your own pictures |
| **Icons** | Drawn objects, tiles, stickers, painted plates, plain lines or large pixels. Or drop [an icon pack](docs/icons.md) on the desktop, such as one for Android, Material icons or a Linux theme, and everything it has an icon for changes at once. Right-click any icon to choose another for it |
| **Widgets** | 26 kinds with 42 faces, such as needle gauges, flip cards, a station clock or a till roll. Each has its own size, panel, ink, title and icon, and five sets dress them all alike |
| **Layout** | Home, Desktop, Taskbar or Dashboard, with the shelf where you want it. All apps open as a Start menu, a list, a whole screen or boards |
| **Colours** | Paper, slate, black, high contrast, or follow the device. Any colour for the paint and for the buttons |
| **The rest** | Text size, window frames, your own CSS, and one file that carries these settings to another server. Your own pictures and icon packs you add there again |

**[Praxel Widgets](docs/desktop-widgets.md)** puts the server's numbers on your Windows desktop, like Rainmeter. It is one small program on the [releases page](https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest).

## Security

- It listens only on the server itself until you decide otherwise, so a new install is not on the internet.
- Setup needs a one-time code that only someone on the server can read.
- Passwords are stored with Argon2. You can sign in with a passkey or a two-step code, wrong tries slow down without shutting you out of a browser you use, and Settings can end any session.
- A session has two halves: a cookie, and a key that only the page of PraxelOS holds. An app on another port of the same address gets the cookie too, and the cookie alone opens nothing.
- Saved passwords, keys and tokens are encrypted with AES-256-GCM. The key is `/var/lib/praxel-os/secret.key`: keep a copy, because backups leave it out.
- Other websites cannot trigger actions. Names, paths and other text reach a program as text, never as part of a command.
- The installer compares the program with the checksum of its release, and GitHub signs which source it was built from.
- `tests/attack.mjs` tries to break in. What it tried, and what held, is in the [launch checklist](docs/LAUNCH_CHECKLIST.md).
- Guests reach only the apps you chose and their own settings. Everything else is closed to them on the server, not just hidden on the page.
- **The owner and administrators control the whole server.** Use a long password and two-step sign-in. Found a weakness? [Tell us in private](SECURITY.md).

## What it contacts

PraxelOS sends nothing home, counts nobody and does not look for newer versions of itself. The pages load nothing from other websites. The server contacts others only for what you use: the registries your apps come from, your system's package servers for updates, and the services you turn on yourself, such as the weather, news feeds, an AI provider, Cloudflare or a messenger. At Oracle Cloud it also asks the cloud itself, at 169.254.169.254, for the size and region of the server.

## Build and test

```bash
node tests/demo.mjs 7800      # the desktop with made-up data, on any computer, without a server
rustup target add x86_64-unknown-linux-musl   # once, or aarch64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
bash tests/server.sh up target/x86_64-unknown-linux-musl/release/praxel-os   # puts it on a throwaway server in Docker
bash tests/server.sh test     # tries the features there
bash tests/server.sh attack   # tries to break in there
```

[CONTRIBUTING.md](CONTRIBUTING.md) has the rest, and what we keep to.

## Add your own apps

**App Store, Add your own** takes any Compose file. For an app with its own questions and picture, put a folder with `app.json` and `compose.yaml` into `/var/lib/praxel-os/catalog` on the server, like the ones in [catalog/](catalog). `"like": "typewriter"` in `app.json` gives it one of the drawings of PraxelOS, by its name in [objects.js](ui/js/art/objects.js) or [things.js](ui/js/art/things.js).

| Setting in `/etc/praxel-os.env` | |
|---|---|
| `PRAXEL_LISTEN` | Where PraxelOS listens. Otherwise `127.0.0.1:7700` |
| `PRAXEL_KEY` | The text of `secret.key`, if you do not want that file next to the data |

That file is there once you used `--listen`. If you make it yourself, keep other accounts out with `sudo chmod 600 /etc/praxel-os.env`. After a change run `sudo systemctl restart praxel-os`. Once PraxelOS runs with `PRAXEL_KEY`, delete `secret.key` yourself, and keep its text somewhere else too.

## Built from

axum, tokio, aes-gcm, argon2, p256 and rsa (passkeys), wasmi (WebAssembly add-ons) and tiny-skia (wallpapers). Other servers are reached with the system's OpenSSH, containers with the Docker command, and web services with curl, so their security fixes arrive with your normal system updates. Data is kept in plain JSON files in `/var/lib/praxel-os`.

PraxelOS was inspired by [ServerUI](https://github.com/rakhechashubham/serverui) and is new code in Rust, not a copy. It is under the [Apache License 2.0](LICENSE), and [these are the licences](ui/licences.txt) of everything inside it.

Windows, macOS, Ubuntu, Android and the other names belong to their owners. PraxelOS is not connected with them. The looks only resemble these systems and contain none of their logos, icons or wallpapers. The typefaces are free ones, such as Ubuntu Sans and Roboto. More is in [NOTICE](NOTICE).

It also runs [as a Docker container](docs/docker.md), with fewer features.

## What could come next

1. Copying backups to another server or to object storage by itself
2. Other languages
3. Certificates without Cloudflare
