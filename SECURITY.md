# Security

PraxelOS controls a whole server, so please tell us about a weakness in private first. Write to us with the [private form on GitHub](https://github.com/O-FALLEN-ANGEL-O/praxel-os/security/advisories/new). You also find it there under **Security, Report a vulnerability**. Do not write a public issue about it.

Say which version you have (**Settings, About**), what you did, and what happened. A few lines are enough. This is a volunteer project, so an answer can take some days, and there is no reward money.

Only the newest version gets fixes. Updating is the same command as installing.

## What counts

- Getting in without the password, or past the second step
- Another website, an app from the store or an add-on that makes PraxelOS do something
- A file, an icon pack or a name that runs as code
- Reading stored passwords or keys without being signed in
- The installer running something other than the release it belongs to

## What does not

Whoever is signed in controls the server. That is what PraxelOS is for, so an owner who breaks their own server is not a weakness. The same goes for someone who is already root there.

What was tried, and what held, is in the [launch checklist](docs/LAUNCH_CHECKLIST.md). `bash tests/server.sh attack` repeats it on a throwaway server. [How to start one](CONTRIBUTING.md#test-it).
