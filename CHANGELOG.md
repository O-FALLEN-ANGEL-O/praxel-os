# What changed

## 0.5.0

The first version for everybody.

- One command installs PraxelOS, on a server or from your own computer. The same command updates it. If a new version does not start, the one before comes back by itself.
- It also runs on servers where root is the only account, and on home servers where sudo asks for a password.
- **First steps** shows a new owner what to do: a second lock, the key file, nightly copies, the first app, and the phone.
- **Open it on your phone** sets up Tailscale or Cloudflare Tunnel step by step and shows a code to scan.
- Two-step sign-in shows a code to scan.
- The key for stored passwords is made at the first start, and can be downloaded in **Backups** and **First steps**.
- Terminals that are kept go on while PraxelOS restarts.
- Loading the page again no longer types a few odd letters into an open terminal.
- An update waits for a backup that is under way. If the server stops in the middle of one, the app that stood still for it starts again, and a message says so.
- **Cancel** stops all of a task, not only the part you see. Installing updates and bringing data back always run to their end.
- An app whose restore did not finish stays off, instead of starting with half its data.
- A copy of an app that is off leaves it off.
- Restoring an app also brings back the files in folders beside its Compose file, such as `./data`, and the passwords PraxelOS made up for it. A file that is no copy of an app is refused before anything changes.
- **Settings, About** shows how to get a newer version, and an open page notices when the server was updated.
- The installer looks before it changes anything: at a `docker` command that is really Podman, at a system Docker has no packages for, and at an address the server does not have. When a firewall keeps the port closed, it shows the line that opens it.
- It brings cron to servers that come without it, because **Schedule** needs it, and says so when PraxelOS runs as root.
- What you do in a dialog is answered in the dialog. News from the server waits until it is closed, and no message goes away under the mouse or while the keyboard is in it.
- Copying text works on plain http addresses too.
- The widgets for Windows take an address the way people type it, with or without `https://`.
- Your own apps can borrow a drawing with `like`.

Everything before was never published: the desktop with its 30 apps, ten looks, icon packs, widgets, add-ons and the Windows widgets.
