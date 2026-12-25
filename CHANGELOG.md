# What changed

## 0.6.0

What a computer's own system has around its desktop: a first start, a door to lock, a restart you can watch, and people.

- **The first start** goes in five short steps: the setup code, your name, picture and password, the place and time, the look, and then the desktop gets ready in front of you. Loading the page again in the middle goes on where you were.
- **More than one person.** Give somebody a name, a first password and the apps they may open. Everybody has a desktop, a look and settings of their own, and [guests get nowhere else](docs/people.md). Administrators can do what you can, except change you or each other.
- **A picture for everybody**: one of the drawings, a photo of your own, or the first letter of your name.
- **Lock** with Ctrl+Alt+L or from the menu, or let it lock by itself in **Settings, You**. The windows stay open behind the door with everything you wrote. Until now PraxelOS signed you out after a while and closed them. When your sign-in ends in the middle of something, for example because of a new password on another device, the door comes down as well and nothing is lost.
- **Restarting, shutting down and updating** have a screen of their own that says what the server is doing. It ticks a step when it really happened, and your desktop comes back by itself.
- **Restart or shut down later**, for example at three in the morning, and call it off again.
- **Settings, Server** changes the name of the machine and its time zone, and says when its clock is wrong.
- **Windows, menus and messages move** the way they open and close, minimise to the shelf and snap into place. **Settings, Look, Movement** switches that off, and so does the setting of your device.
- An app that is being installed shows how far it is, in the App Store and on its icon.
- **All open windows at a glance** with Ctrl+Alt+W, and the desktop with Ctrl+Alt+D. **Settings, Keyboard** lists all shortcuts, and so does the question mark.
- A **Calculator**.
- **Activity, History** says who did what, once there is more than one person.
- Scheduled copies go by the time zone of the server also after it changed.
- Strangers who guess passwords can no longer keep you out. A browser you have signed in with before has tries of its own.
- A setting you change right before you close the page is kept. Until now it could get lost.

Updating keeps everything: you stay signed in, and the name you gave in Settings is now the name of your account. If you go back to 0.5.0, your own account works as before, and nobody else gets in.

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
