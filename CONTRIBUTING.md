# Working on PraxelOS

Small fixes: open a pull request. For anything larger, open an issue first and say what you want to change, so nobody works for nothing.

## Look at it without a server

You need Node 24 or newer. This runs the whole desktop with made-up data, on any computer:

```bash
node tests/demo.mjs 7800
```

Then open http://localhost:7800. Change a file in `ui/`, reload the page, and you see it. The wallpaper is one plain colour there, because Rust draws the real ones. The first lines of `tests/demo.mjs` say how to switch those on, and icon packs.

## Build it

You need Rust from [rustup.rs](https://rustup.rs), with the tools its setup asks for. A Windows PC or a Mac builds the Linux program too, without another compiler:

```bash
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

| Folder | |
|---|---|
| `src/` | The server |
| `ui/` | The desktop: plain JavaScript and CSS, with no build step |
| `art/` | Draws the wallpapers |
| `icons/` | Reads icon packs |
| `catalog/` | The apps of the store |
| `plugins/`, `examples/` | Add-ons. [How they work](docs/plugins.md) |
| `desktop-widgets/` | The widgets for a Windows desktop |
| `deploy/` | The installer and the release |
| `tests/` | Everything below |
| `.github/` | What GitHub tests and publishes by itself |

## Test it

The first two need nothing else. The others make a throwaway server in Docker, and may break it. On Windows, run them in Git Bash, which comes with [Git](https://git-scm.com).

```bash
cargo test --target x86_64-unknown-linux-musl   # on Linux
node tests/join.mjs           # two devices change the settings at the same time

mkdir -p dist && cp target/x86_64-unknown-linux-musl/release/praxel-os dist/praxel-os-x86_64
bash tests/install.sh         # installs, updates and removes it with the one line from the README
bash tests/server.sh up       # a server with PraxelOS on it
bash tests/server.sh test     # tries every feature there, except these two:
bash tests/server.sh test account   # the password and two-step sign-in
bash tests/server.sh fresh    # forgets the wrong passwords of that test. Also before you repeat one of these
bash tests/server.sh test update    # what is left when the server stops in the middle of something
bash tests/server.sh attack   # tries to break in there
bash tests/server.sh down     # takes it away
```

On an Arm computer, such as a newer Mac, write `aarch64` in place of `x86_64`. With `LINUX=oracle` or `LINUX=debian` in front they use Oracle Linux 9 or a Debian 13 that has only root. GitHub runs all of this for every pull request, on Intel and on Arm processors, and the tests of the Windows widgets.

## What we keep to

- **Nothing runs off the screen.** Every app fits a phone of 320 by 568 pixels and any larger screen without scrolling the page. What does not fit goes on a next page by itself (`ui/js/pages.js`).
- **Everybody can use it.** Everything works by keyboard and by touch, text has a contrast of 4.5 to 1 in every theme, and movement stops for people who turned it off.
- **Nothing is sent anywhere** unless the owner turned that service on.
- **Text never becomes a command.** Programs are started with a list of arguments. Where a step needs a few lines of shell, those lines are fixed, and names and paths reach them as arguments. `tests/attack.mjs` attacks a new address in `src/main.rs` without anyone having to add it there.
- **Our own drawings.** No logo, icon or wallpaper of Microsoft, Apple or anyone else, also not in the looks that resemble their systems. Typefaces only under a free licence.
- **Plain words.** Say what happened and what to do next, without jargon.

## Add an app to the store

Make a folder in `catalog/` with `app.json` and `compose.yaml`. The easiest way is to copy one that is alike.

- `${BIND}`, `${PORT}`, `${TZ}` and `${APP_URL}` are always there. Everything else in `${...}` needs an entry under `fields`.
- Give images a version that keeps getting fixes, such as `postgres:17-alpine`, and `latest` only if the app offers nothing better.
- `"like": "typewriter"` borrows a drawing of PraxelOS, by its name in `ui/js/art/objects.js` or `things.js`, until your app has one of its own there, under the name of its folder.
- `node tests/images.mjs` checks that everything can be downloaded, for Arm too.

## Packages and licences

Run `cargo fmt --all` before you send something in, and `cargo fmt` in `desktop-widgets/` if you changed that. After a change in `Cargo.toml`, also run `node deploy/licences.mjs` and `node tests/advisories.mjs`. Only packages under permissive licences go in.

What you send in is licensed under the [Apache License 2.0](LICENSE), like the rest.

## Make a release

1. Write the new version into `Cargo.toml` and run `cargo update --workspace`, so that `Cargo.lock` has it too.
2. Say in `CHANGELOG.md` what is new, under a heading with that version, such as `## 0.6.0`.
3. When GitHub has tested all of it, make a tag, `git tag v0.6.0`, and push it, `git push origin v0.6.0`.

GitHub then builds the programs and the Windows widgets, signs which source they come from, and publishes them. It signs only for a public project: in a private one that step fails, and nothing is published. From that moment the install command brings the new version. A version such as `0.6.0-beta.1` is published to try, and the install command leaves it alone.
