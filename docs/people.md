# More people on one server

Several people can use one PraxelOS. Everybody has a name, a picture, a password and a desktop of their own, with their own look, wallpaper, widgets and notes.

## Let somebody in

1. **Settings, People, Add a person.** Type their name and choose what they may do.
2. Tick the apps they may open. PraxelOS suggests a first password that is easy to say on the phone.
3. Send them what the next window shows: the address, their name and the first password. The password is not shown again.

When they sign in for the first time they choose a password of their own, a picture and a look. Until then the first password opens nothing else.

The address has to work from where they are. [Tailscale or Cloudflare Tunnel](install.md#open-it-from-your-phone-and-from-anywhere) do that.

## What each of them may do

| | Owner | Administrator | Guest |
|---|---|---|---|
| Their own name, picture, password, code, passkeys, look and settings | yes | yes | yes |
| Apps from the App Store | all | all | the ones you choose |
| Install apps, files, terminal, backups, updates, restart, all settings of the server | yes | yes | no |
| Add, change and remove guests | yes | yes | no |
| Add, change and remove administrators | yes | no | no |

**An administrator is as good as the owner.** All of them use the same account of the server, so in the terminal an administrator can do and read everything you can. Choose it only for someone you would hand the server to.

**Choosing apps for a guest shows them the way, it does not lock the others.** Apps such as Nextcloud or Jellyfin have people and passwords of their own. Somebody who knows the address of an app reaches its sign-in page whether or not you ticked it here.

These people exist only in PraxelOS. Accounts of the server itself, for SSH, are in the app **People and keys**.

## Later

The three dots beside a person in **Settings, People** have the rest:

- **Choose their apps**, or make a guest an administrator and back. It counts at once, also on a page that is open.
- **New first password**, for somebody who forgot theirs or lost their phone. Their devices are signed out, and their two-step code and passkeys are taken away.
- **Lock the account**. They are out at once and cannot come back until you unlock it. Nothing is deleted.
- **Remove**. Their settings, pictures and devices are deleted for good. Apps and files on the server stay.

If the owner forgets the password, only somebody on the server can help: see [the installation guide](install.md#if-something-goes-wrong).

## Leaving the desk

**Ctrl+Alt+L**, or **Lock** in the menu, lets the door down, in every tab of that browser. PraxelOS signs you out, and your windows stay open behind it with everything you wrote. The password or a passkey brings you back to where you were. **Settings, You, Lock by itself** does it when nobody touches the page for a while.

On a computer you do not trust, choose **Sign out** instead. Behind a locked door the browser still remembers what the windows showed.

On a computer several of you use, the door shows the people who signed in there before. **Forget** takes a name off that computer. For a year the browser also keeps a cookie for each of you that says who signed in there. It opens nothing. It lets the server tell you from a stranger who guesses passwords, so a stranger cannot keep you out.

## What is kept about a person

In `/var/lib/praxel-os/people` each of them has a folder. In it are the name, the picture, the password as a hash that cannot be read back, the settings and own wallpapers, the passkeys, and the devices that are signed in, with the kind of browser and when it was last used. **Activity, History** also says who changed what. Removing a person deletes the folder. Old lines in the history keep the name.

Those who look after the server can read all of this, and what people keep in the apps. Tell them so before they put anything private there.
