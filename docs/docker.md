# Run PraxelOS as a Docker container

The normal way is [the installer](install.md): one command, and every feature works. Use the container to try PraxelOS, or on a server where you may only use Docker.

There is no finished image to download. These lines get the project and the newest program, and make the image on your server:

```bash
git clone --depth 1 https://github.com/O-FALLEN-ANGEL-O/praxel-os.git && cd praxel-os
mkdir -p dist
curl -fL https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest/download/praxel-os-$(uname -m) -o dist/praxel-os-$(uname -m)
docker build -f deploy/Dockerfile -t praxel-os .
docker run -d --name praxel-os --restart unless-stopped \
  --network host --pid host \
  -v /var/run/docker.sock:/var/run/docker.sock \
  -v /var/lib/praxel-os:/var/lib/praxel-os \
  -v /home:/home \
  praxel-os
docker exec praxel-os praxel-os setup-code
```

Then open http://localhost:7700 on that server, or [through ssh from your own computer](install.md#open-it-again). The last line shows the setup code the page asks for. The data folder must have the same path inside and outside, because Docker itself reads the app files there.

For a newer version, go into that folder and run `git pull` and `docker rm -f praxel-os`. Then run the commands from `curl` to `docker run` again. Your data stays in `/var/lib/praxel-os`.

Forgot the password? Run `docker exec praxel-os praxel-os reset-login`, then `docker restart praxel-os`, and `docker exec praxel-os praxel-os setup-code` shows a new setup code.

**Works:** the App Store, containers, projects, database backups, monitoring, other servers, AI, notifications, passkeys, add-ons and the files under `/home`.

**Does not work in a container:** services, system updates, the firewall, people and keys, the schedule, the name and time zone of the machine, and restarting it. Those belong to the server itself. The terminal opens inside the container.

The owner and every administrator control Docker, and with it the whole server, exactly as with the normal install. [Guests](people.md) do not.
