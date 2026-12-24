# PraxelOS on an Oracle Cloud server

About 10 minutes. You need three things:

- the server's **public IP address** (Oracle console, Compute, Instances)
- its **user name**: `ubuntu` on Ubuntu images, `opc` on Oracle Linux
- the **SSH key** you downloaded when you created the server, a file that usually ends in `.key`

## Install it

In PowerShell on Windows, or in the Terminal of a Mac or a Linux PC. Put in your user name, address and key file:

```powershell
ssh -t -i C:\keys\oracle.key -L 7700:localhost:7700 ubuntu@YOUR_SERVER_IP "curl -fsSL https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest/download/install.sh | sudo bash -s -- --tunnel; bash -l"
```

Open http://localhost:7700, type the setup code that the window shows, and choose a password. Keep that window open while you use it.

It finds out what kind of processor the server has and installs Docker, git and tmux if they are missing. On Oracle Linux the first time can take longer, because its package lists are large. The same command later brings a newer version.

To open it again:

```powershell
ssh -i C:\keys\oracle.key -L 7700:localhost:7700 ubuntu@YOUR_SERVER_IP
```

Everything else is the same as on any server: [your phone, updates, moving, removing](install.md).

## Things to know about Oracle Cloud

- **Two firewalls.** To open a port to the internet, open it in **PraxelOS, Network** and also add an ingress rule in your VCN's security list. Tunnels and Tailscale need neither.
- **Free servers.** Oracle's free Arm allowance was cut in 2026 to 2 processors and 12 GB of memory in total. If your server is larger, check what you are billed.
- **Idle servers.** Oracle may stop free servers that do almost nothing for a week. Upgrading the account to Pay As You Go avoids that, and usage inside the free allowance still costs nothing.
- **Shut down** in PraxelOS turns the server off for real. Start it again from the Oracle console.
- **Backups.** The copies PraxelOS makes stay on the same disk, so download them now and then, or take a boot volume backup in the Oracle console.

## If something goes wrong

| Problem | What to do |
|---|---|
| "Permission denied" | The user or the key is not the right one. Oracle Linux servers use `opc` |
| "UNPROTECTED PRIVATE KEY FILE" | Other accounts on your PC can read the key. In PowerShell: `icacls C:\keys\oracle.key /inheritance:r /grant:r "$($env:USERNAME):R"`. On a Mac or a Linux PC: `chmod 600 FILE` |
| "Connection timed out" | Check the address, and that port 22 is open in the VCN's security list |
| "HOST IDENTIFICATION HAS CHANGED" | Normal after you re-created the server at the same address. Then run `ssh-keygen -R YOUR_SERVER_IP` and try again |

More answers are in [the install guide](install.md#if-something-goes-wrong).

## Without GitHub

If the server cannot reach GitHub, or you built PraxelOS yourself, a Windows PC can send it. Get the project first: on [its GitHub page](https://github.com/O-FALLEN-ANGEL-O/praxel-os) choose **Code, Download ZIP** and unpack it. Make a folder `dist` in it, and fill that in one of two ways:

- From the [releases page](https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest) download `install.sh` and the program for your server: `praxel-os-aarch64` for Arm, `praxel-os-x86_64` for Intel and AMD.
- Or build them: `bash deploy/release.sh O-FALLEN-ANGEL-O/praxel-os`. Windows runs that in Git Bash. [What you need for it](../CONTRIBUTING.md#build-it).

Then, in PowerShell inside the project's folder:

```powershell
powershell -ExecutionPolicy Bypass -File deploy\to-server.ps1 -Server ubuntu@YOUR_SERVER_IP -Key C:\keys\oracle.key -Open
```

It sends the right program, runs the same installer on the server, and opens PraxelOS in your browser.
