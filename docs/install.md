# Install PraxelOS

You need a Linux server with systemd and a 64-bit Intel, AMD or Arm processor: a rented one, a mini PC at home, or a Raspberry Pi with a 64-bit system.

## One command

**From your own computer.** This works the same in PowerShell on Windows and in the Terminal of a Mac or a Linux PC. Put in your server's user name and address:

```bash
ssh -t -L 7700:localhost:7700 ubuntu@YOUR_SERVER_IP "curl -fsSL https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest/download/install.sh | sudo bash -s -- --tunnel; bash -l"
```

Then open http://localhost:7700. The window shows the setup code the page asks for. Keep the window open while you use PraxelOS.

If your server wants a key file, add it behind `ssh`: `-i C:\keys\server.key`. On a Mac or a Linux PC run `chmod 600` on that file once, or ssh refuses it. If you sign in as `root`, leave out the word `sudo`.

**On the server itself**, if you are signed in there already:

```bash
curl -fsSL https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest/download/install.sh | sudo bash
```

At the end it shows the line that opens PraxelOS on your own computer. No curl on that server? `wget -qO- ADDRESS | sudo bash` does the same.

After the first sign-in the **First steps** window takes you through the rest: a second lock, the key file, nightly copies, your first app, and your phone.

## What the command does

It checks the system first and changes nothing if something does not fit. Then it

1. downloads the program for your processor, about 9 MB, and compares its checksum with the one of the release
2. installs Docker if it is missing, and `git`, `tmux`, `openssl`, `ssh`, `tar`, `gzip`, `unzip`, `curl`, `ps` and `cron` where one is missing. A Docker you already have stays, and gets the compose plugin if it lacks it
3. puts the program at `/usr/local/bin/praxel-os`, its data in `/var/lib/praxel-os`, and starts it now and whenever the server starts

It contacts GitHub and your system's own package servers. Docker comes from those on Ubuntu, and from docker.com on other systems. Everything it did is in `/var/log/praxel-os-install.log`. To read the script before you run it:

```bash
curl -fsSLO https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest/download/install.sh
less install.sh
sudo bash install.sh
```

GitHub also signs which source a release was built from. With its command-line tool you can check a program: `gh attestation verify praxel-os-x86_64 --repo O-FALLEN-ANGEL-O/praxel-os`.

| Option | |
|---|---|
| `--user NAME` | The account PraxelOS runs as, chosen the first time. Otherwise yours if it may use sudo without a password, as on most cloud servers, or else `root`. If you sign in as `root`, it takes the usual account of a cloud server where there is one, such as `ubuntu`. As `root`, **Files** can read and change everything on the server |
| `--listen WHERE` | A port such as `7800`, or an address and port such as `192.168.1.20:7700`. Otherwise `127.0.0.1:7700`, which only the server itself can reach |
| `--no-docker` | Leave Docker alone. The App Store and Containers need it. Updates then leave it alone too |
| `--docker` | Get Docker with an update after all |
| `--tunnel` | For the command above that also connects your computer. It only changes what the installer says at the end |
| `--remove` | Take PraxelOS off again |

They go behind the command: `... | sudo bash -s -- --listen 7800`.

It was tested on Ubuntu 24.04, Debian 13 and Oracle Linux 9. Other systems with `apt` or `dnf`, such as Linux Mint, Raspberry Pi OS, Fedora or Rocky Linux, should work the same way, but nobody has tried them yet. On anything else, install Docker with its compose plugin and the tools of step 2 yourself first.

## Open it again

```bash
ssh -L 7700:localhost:7700 ubuntu@YOUR_SERVER_IP
```

Leave that window open and go to http://localhost:7700.

## Open it from your phone and from anywhere

PraxelOS controls the whole server, so it does not open a port to the internet. **First steps, Open it on your phone** walks you through both of these ways.

**Tailscale** is a private network of your own devices. Nobody else can even see the server. On the server:

```bash
curl -fsSL https://tailscale.com/install.sh | sh && sudo tailscale up && sudo tailscale serve --bg 7700
```

It shows a link to sign in, for a new account also one that switches on https, and then an address that ends in `.ts.net`. Install Tailscale on your phone, sign in with the same account and open that address. It has https, so passkeys work and **Add to Home Screen** makes it an app.

**Cloudflare Tunnel** gives it a normal web address. Your domain has to be at Cloudflare.

1. In the Cloudflare dashboard open Networking, Tunnels. Create a tunnel for this server, open it, and copy the Tunnel token on its Overview tab.
2. In PraxelOS install **Cloudflare Tunnel** from the App Store and paste the token.
3. On the tunnel's Routes tab add a route, choose Published application, and let a name such as `server.example.com` lead to `http://localhost:7700`.
4. Under Zero Trust, Access controls, Applications let in only your email address. Without that everybody reaches your sign-in page.

A passkey belongs to one address, so add it again once you use the new one.

**Only at home:** `--listen 192.168.1.20:7700`, with the server's own address, opens it to your home network. There is no https then, so passkeys do not work and others in that network could read along. The server itself still reaches it at `localhost`, so `ssh -L` and the two ways above work as well. If the server has a firewall that is on, as on Fedora, Rocky Linux and Oracle Linux, the installer shows the command that opens the port.

## Update

Run the same command again, or open **Settings, About, A newer version**, which has it with a button that runs it in the Terminal. Settings, apps and data stay. If the new version does not start, the one before comes back by itself.

PraxelOS does not look for newer versions by itself. To hear of them, choose **Watch, Custom, Releases** on [its GitHub page](https://github.com/O-FALLEN-ANGEL-O/praxel-os).

An update waits for a backup that is under way. Afterwards an open page loads the new version by itself, or shows a **Reload** button if you have something open.

## Move to another server

Everything PraxelOS knows is in one folder, with its backups, the people who use it and the key for stored passwords.

1. In PraxelOS on the old server, stop each app in the App Store, so that nothing new comes in, and make a copy of it in **Backups**. If you came through Cloudflare Tunnel, open PraxelOS with the `ssh` line above first, because that is an app too.
2. In an SSH window on the old server, pack the folder:

   ```bash
   sudo systemctl stop praxel-os
   umask 077; sudo tar -cz -C /var/lib/praxel-os . > praxelos-all.tar.gz
   ```

3. On your own computer, send the file across. If the servers want key files, put both behind `scp`: `-i OLD_KEY -i NEW_KEY`.

   ```bash
   scp -3 ubuntu@OLD_SERVER_IP:praxelos-all.tar.gz ubuntu@NEW_SERVER_IP:
   ```

4. Install PraxelOS on the new server with the command above, and leave its setup page alone. Then unpack the file there:

   ```bash
   sudo systemctl stop praxel-os
   sudo tar -xzf praxelos-all.tar.gz -C /var/lib/praxel-os --no-same-owner
   sudo chown -R "$(systemctl show praxel-os -p User --value):" /var/lib/praxel-os
   sudo systemctl start praxel-os
   ```

5. Sign in with your old password. In the App Store start each app, and then restore its copy.

The file opens all your passwords, so delete it from both servers afterwards.

Five things are not in it. Bring them over before you give up the old server:

- Folders you gave an app, such as `/srv/media`. The app's page in the App Store names them under Backups.
- What your **Projects** saved in `/data`. It is in Docker volumes whose names end in `-data`.
- The tasks in **Schedule**: `sudo crontab -u "$(systemctl show praxel-os -p User --value)" -l` shows them.
- `/etc/praxel-os.env`, if there is one. It says where PraxelOS listens and may hold `PRAXEL_KEY`. Without that key, stored passwords cannot be read.
- Services and settings of the server itself that you changed.

## When the old server is gone

You need what you downloaded from it: `secret.key`, the copy of the PraxelOS settings, whose name starts with `praxelos-`, and the copies of your apps.

1. Install PraxelOS on the new server with the command above, and leave its setup page alone.
2. On your own computer, send the key and the newest copy of the settings across. Put its real name in the second line:

   ```bash
   scp secret.key ubuntu@NEW_SERVER_IP:
   scp praxelos-1767225600.tar.gz ubuntu@NEW_SERVER_IP:settings.tar.gz
   ```

3. On the new server, put them in place:

   ```bash
   sudo systemctl stop praxel-os
   sudo tar -xzf settings.tar.gz -C /var/lib/praxel-os --no-same-owner
   sudo cp secret.key /var/lib/praxel-os/secret.key
   sudo chmod 600 /var/lib/praxel-os/secret.key
   sudo chown -R "$(systemctl show praxel-os -p User --value):" /var/lib/praxel-os
   sudo systemctl start praxel-os
   ```

4. Sign in with your old password, and start each app in the App Store.
5. For each app, open `/var/lib/praxel-os/backups` in **Files**, make a folder with the name its copy begins with, such as `nextcloud` for `nextcloud-1767225600.tar.gz` and also for `nextcloud-auto-1767225600.tar.gz`, and upload the copy into it. Then restore it in **Backups**.

Without the settings or the key you can still get your apps back: install each one from the App Store again and restore its copy the same way. Its passwords are in there.

## Remove

```bash
curl -fsSL https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest/download/install.sh | sudo bash -s -- --remove
```

Your apps and Docker go on running. Settings, backups and the files your apps run from stay in `/var/lib/praxel-os`: their Compose files and passwords, and what your own apps keep in a folder such as `./data`. If you do not want your apps either, uninstall them in the App Store first. Delete the folder yourself once you are sure you need nothing from it. `/etc/praxel-os.env` and `/etc/sudoers.d/praxel-os` stay as well, if you have them.

## If something goes wrong

| Problem | What to do |
|---|---|
| "something else on this server already uses port 7700" | Choose another port with `--listen 7800`, and use that number in the `ssh` line too |
| "bind: Address already in use" from ssh | Something on your own computer uses 7700. Take `-L 7701:localhost:7700` and open http://localhost:7701 |
| "Permission denied" from ssh | The user name or the key is not the right one. If ssh also says "UNPROTECTED PRIVATE KEY FILE", other accounts of your computer can read the key: on a Mac or a Linux PC run `chmod 600 FILE`, and for Windows [see here](oracle.md#if-something-goes-wrong) |
| "The installer stopped at line ..." | The lines above it say why, and `/var/log/praxel-os-install.log` on the server has all of it. Once that is put right, run the same command again. If you cannot tell what is wrong, [ask us](https://github.com/O-FALLEN-ANGEL-O/praxel-os/issues/new/choose) and add the end of that file, without anything private |
| The page does not open | On the server: `sudo systemctl status praxel-os` and `sudo journalctl -u praxel-os -n 50` |
| Forgot the password or lost the phone | Somebody else on this server gets [a new first password](people.md#later) from you. If you are the owner, on the server: `sudo /usr/local/bin/praxel-os reset-login`, `sudo systemctl restart praxel-os`, then `sudo /usr/local/bin/praxel-os setup-code` |
| Services, updates or the firewall show errors about sudo | The account PraxelOS runs as needs a password for sudo. **Settings, About** names the account. On most cloud servers it needs none. To have it so here, put its name into this line: `echo 'NAME ALL=(ALL) NOPASSWD:ALL' \| sudo tee /etc/sudoers.d/praxel-os`. Whoever gets into that account then controls the server |
| "Some of its data is missing" when an app should start | Its last restore did not finish, for example because the disk was full. Make room, then restore a copy once more. If you have no copy, `sudo rm /var/lib/praxel-os/apps/NAME/half-restored` lets it start with what is left |
| Your own CSS broke the page | Add `?safe` to the address, then clear it in Settings |

An Oracle Cloud server has [a few things of its own](oracle.md). There is also [a Docker image to build yourself](docker.md), with fewer features.
