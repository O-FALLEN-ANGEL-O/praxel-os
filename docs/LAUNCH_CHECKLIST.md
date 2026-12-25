# Launch checklist

PraxelOS 0.6.0, checked on 25 December 2026 with the finished programs on disposable servers: Ubuntu 24.04, Oracle Linux 9 and Debian 13, where root is the only account. All three ran on an Intel processor and, at GitHub, on a real Arm one, the kind Oracle's free servers have.

- Every feature was tried on all six (`bash tests/server.sh test`): 342 to 345 checks on each, and 15 for signing in.
- On each of them, 51 checks stop the server in the middle of a task or an update.
- The installer has its own test (`bash tests/install.sh`), with 53 to 56 checks on each of the six.
- Moving to a new server, and getting everything back when the old one is gone, went by the lines of the guide: 42 checks.

All of them passed in the end. Some had to be repeated: now and then the computer they ran on lost a connection to its test server, and a few checks were wrong themselves.

✅ done, ➖ does not apply, ⏳ open

PraxelOS is a program that people run on a server of their own. Nobody signs up with us, nothing is sold and nobody is tracked, so much of the legal, search and payment part does not apply. Whoever runs it for other people or sells it goes through section 1 again with a lawyer. That includes letting people in who are not family or friends: then their data is in your hands.

## What each owner does

**First steps** in PraxelOS leads through most of this.

| | |
|---|---|
| ⏳ | Turn on two-step sign-in in **Settings, Security** right after the first sign-in. A passkey is handy, but the password alone still opens the server |
| ⏳ | Copy `/var/lib/praxel-os/secret.key` to a safe place. Backups leave it out on purpose, and without it saved passwords and keys cannot be read |
| ⏳ | Set a schedule in **Backups**, and copy one off the server now and then. All copies are on the same disk |
| ⏳ | If you use Cloudflare Tunnel, add an Access rule for your email address only |
| ⏳ | Try it on a real phone. It was tested at phone sizes and with touch in a computer's browser, not on a real phone, and not in Safari or Firefox |

## 1. Legal and trust

| | Item | Note |
|---|---|---|
| ➖ | Terms, privacy policy, cookie policy, data processing agreements, breach procedure | The project holds nobody's data. Each server belongs to its owner, and whoever lets other people in answers for what is kept about them. [The guide](people.md#what-is-kept-about-a-person) lists it |
| ✅ | The project itself | Apache License 2.0, which rules out liability as far as the law allows. `CONTRIBUTING.md` says that what people send in falls under it too, `CODE_OF_CONDUCT.md` how they treat each other, `SECURITY.md` how to report a weakness in private |
| ➖ | Marketing consent, payments, refunds, reviews | Nothing is sold or sent |
| ✅ | Cookies | Two, both only for signing in: `praxel_session` keeps you signed in, `praxel_device_` with your account tells a browser you have used before from a stranger's. No banner needed |
| ✅ | Where data is | In `/var/lib/praxel-os` on your server. PraxelOS sends nothing home |
| ✅ | Outside services | Only what you turn on: weather (Open-Meteo), news feeds, AI services, Cloudflare, message services, and the registries apps are installed from. The weather names its source, as its licence asks. It is free for private use only, and its settings say so |
| ✅ | Deleting and taking data with you | Everything can be removed in the app. Removing a person deletes their folder, with their settings, pictures, passkeys and devices. **Backups** packs apps and files, **Settings, Home, Export** saves how it looks, and the rest is plain files on your disk |
| ✅ | Licences | The server program holds 151 outside packages and the Windows widgets 42, all under permissive licences, plus the C libraries they are built with. `node deploy/licences.mjs` collects the texts. They are under **Settings, About** and in the menu of the widgets |
| ✅ | Pictures and typefaces | Wallpapers, icons and drawings were made for PraxelOS. Barlow, JetBrains Mono, Inter, Noto Sans and Roboto are under the Open Font License, Ubuntu Sans is under the Ubuntu Font Licence. The texts are in the program, under **Settings, About** |
| ✅ | Looks that resemble other systems | Drawn from nothing. No logo, icon or wallpaper of Microsoft, Apple, Canonical or anyone else is included, the typefaces are free ones, and the start button keeps the PraxelOS sign |
| ✅ | Names and logos of apps | From Simple Icons (CC0). They belong to their owners, as `NOTICE` says |

## 2. Security

| | Item | Note |
|---|---|---|
| ✅ | No secrets in the page or the project | Checked. Test passwords are made on the spot and ignored by Git |
| ✅ | No default password | The first visit needs a one-time code that only someone on the server can read |
| ✅ | Password storage | Argon2id, at least 12 characters |
| ✅ | Guessing | Five wrong tries for a name, 15 from one address or 40 in all, and signing in waits for a while. A browser that was let in before has five tries of its own, so strangers cannot keep the owner out. Signed-in devices keep working |
| ✅ | Names of people | A name nobody has gets the same answer as a wrong password, after the same time and the same number of tries. The door shows only who signed in on this device before |
| ✅ | First passwords | Whoever makes an account knows its first password. It opens nothing but the step that replaces it. A new one from an administrator signs the person's devices out and takes their code and passkeys away |
| ✅ | Roles | Owner, administrators and guests, checked on the server for every call. A guest may only use what is on a short list, so a new call is closed to them until somebody opens it. What a person may do counts at once, also for a page or a terminal that is open |
| ✅ | Lock | Signs out on the server, so a locked page opens nothing. The windows stay in the memory of that browser, and [the guide](people.md#leaving-the-desk) says to sign out on a computer you do not trust |
| ✅ | Two-step codes and passkeys | Codes work once, and each server has a name of its own in the authenticator app. Passkey requests are signed by the server, end after five minutes and work once. A passkey does not count as a second lock, because the password alone still opens the server |
| ✅ | Sessions | 32 random bytes, stored only as a hash, `HttpOnly`, `SameSite=Strict`, `Secure` over https, end after 7 days without use or 30 days. Changing the password ends all others |
| ✅ | The cookie alone opens nothing | Browsers send cookies to every port of an address, so other apps on the server would get it. Each call also needs a key that only this page holds |
| ✅ | Every call checks the sign-in on the server | The attack script reads all calls from the source, so a new one cannot be forgotten |
| ✅ | Requests from other websites | Refused by header and by origin, terminals and sockets too |
| ✅ | Commands | No text from you or anyone else goes through a shell. Programs are started with a list of arguments |
| ✅ | Files | Names, archives, links and ranges are checked. Files shown in the browser are never run as pages |
| ✅ | Icon packs | A file you add is read, never run. Its drawings are written again without scripts, links or outside addresses, links inside an archive lead nowhere else, and an archive that grows out of proportion is refused |
| ✅ | Saved passwords, keys and tokens | AES-256-GCM. They never appear in answers, in the log or in the list of programs |
| ✅ | Headers | Content policy, no framing, `nosniff`, no referrer, no camera or location, HSTS over https |
| ✅ | Add-ons | They wear the look you choose, but learn nothing else about the desktop. Run in a locked frame with a pass for their own folder only, and end with the session |
| ✅ | Known problems in packages | `node tests/advisories.mjs`: two reports, about secret keys in `rsa` and `crypto-bigint`. PraxelOS only checks signatures there, with public keys |
| ✅ | History | Every change is written down in **Activity, History**, with who made it once there is more than one person |
| ✅ | AI | Chats have no power over the server. Monthly limit, cost counter |
| ✅ | Requests to private addresses | The news of a guest are fetched from public websites only. Each address is looked up and checked, also those a page sends on to. The owner and administrators have a terminal on the same server, so blocking them would protect nothing |
| ➖ | Database rules, tenants | No database. Each person has a folder of their own, and every call reads the one of whoever is signed in |

### Found and fixed before the first release

1. Any app on another port of the same address could have used your sign-in cookie.
2. A cookie planted by such an app could have signed you out.
3. Guesses sent at the same moment were counted too late.
4. Strangers could push out the owner's passkey request and lock passkeys.
5. Open terminals and add-ons outlived the session they belonged to.
6. Large requests were accepted before signing in.
7. One mistake inside a request could have stopped the whole program. Now it answers with an error and goes on.
8. Logs could be read by other accounts, if they got into the folder.
9. On a server without a settings file, which is every new one, the installer stopped without a word at its last step and never showed the setup code.
10. On Oracle Linux, opening a port and looking for updates took longer than PraxelOS waited.
11. A list that could not be read, such as the SSH keys, counted as empty, and the next change would have written over it. Now nothing is changed, and a damaged file is set aside.
12. A schedule changed over SSH while the Schedule app was open would have been written over.
13. When Windows refused the key file, the deploy command waited for a password without a word. Now it stops and shows the line that fixes it.
14. A small archive that unpacks into something enormous kept the server busy for 17 seconds before it was refused. Now it is refused at once.
15. If the icon pack in use was gone when the desktop opened, a pack added after that was said to fit nothing.
16. A backup counted as failed when a log grew while it was being copied, and compressing files that failed left half an archive behind.
17. Two changes to the same list at the same moment, such as two devices added at once, could undo each other. A backup schedule added in the second another one started was lost.
18. Installing an add-on that reads files again, to update it, threw away what it had saved.
19. With PraxelOS open on two devices, whichever saved last replaced all settings with its own, so a note, a to-do or a look from the other one was gone. Now the server refuses a save that is based on old settings, the page takes in what is new and sends both, and a desktop that is open elsewhere follows within seconds. What was typed just before the page closes, before signing out or without a connection is stored too.
20. Of two messages sent in the same AI chat at the same moment only the later talk was kept.
21. Turning two-step sign-in on or off while another device changed the password could have brought the old password back.
22. When the server restarted in the middle of a backup, the app that stood still for it stayed stopped.
23. **Cancel** stopped only the part of a task you could see. A cancelled backup went on in the background, and its copy, made while the app was running again, looked like a good one.
24. Terminals that were kept ended when PraxelOS was updated.
25. The setup page and the guides named a command that Oracle Linux does not find.
26. An app whose restore did not finish, because of a full disk or a crash, was started with half its data. One that syncs would have told your other devices that the rest was deleted. Now it stays off, says why, and is not copied either, so the good copies stay.
27. Cancelling a database restore would have left its tables cut short. It now runs to its end.
28. A copy that was cut off stayed on the list, and could be neither used nor deleted.
29. A nightly copy switched on an app that its owner had switched off.
30. If a copy was due just when the server started again, the app that stood still for the last one could stay off.
31. Cancelling a release in **Projects** left no version running, and a crash left its settings in a file.
32. Half an upload stayed in the folder when PraxelOS stopped.
33. A program in the Terminal that took all the memory ended PraxelOS with it.
34. An update installed Docker on a server that had been set up without it.
35. On a phone, the words in a message with two buttons fell apart.
36. A passkey was counted as a second lock.
37. A message that came while a dialog was open could be seen but not pressed.
38. An address that came later, such as the one from Tailscale, was not seen until PraxelOS restarted, and tunnels could not reach a PraxelOS that listens on an address of its own.
39. Importing settings from another server marked the key file as saved.
40. The authenticator app showed the same name for every server, and passkeys of two servers opened through the same private connection got in each other's way.
41. A page that waited at the sign-in while the server was updated kept the old desktop.
42. Restoring an app left out the files in folders such as `./data`, and an app with a database that was erased, installed again and restored could not open it, because its password was a new one.
43. Any archive could be "restored" over an app. Now it is looked at first, and refused when it is no copy of an app.
44. Erasing an app left folders behind that belonged to an account inside the app.
45. A copy of the settings failed when an app kept files that PraxelOS may not read.
46. The installer stopped halfway when `docker` was really Podman, when Docker came as a snap, or when the address asked for belonged to another machine. Now it looks first and changes nothing.
47. Every server asked Oracle's address for machine details, also those that are not at Oracle.
48. `praxel-os reset-login` said that it was done when it was not allowed to.
49. On a screen of 1366×768 the button of the setup page was cut off.
50. The Windows widgets stood still for a very long line or an answer that never ended, sent the key over an open connection to some IPv6 addresses, and replaced settings that had a typing mistake in them.
51. When the page was loaded again, the terminal answered old questions once more, and the answers landed in the command line as odd letters.
52. On servers without cron, such as a small Debian, **Schedule** could not do anything. The installer brings it now.
53. Whoever followed the guide after losing a server could be stopped by its second step, if there was more than one copy of the settings.

### Found and fixed before 0.6.0

The first two were in 0.5.0 as well.

1. Strangers who kept guessing could keep the owner's password sign-in shut for as long as they liked.
2. A setting changed less than half a second before the page closed was lost.
3. A guest could have had the server fetch addresses inside your network, through the news.
4. **Restart tonight at 3**, pressed on a page that was left open overnight, would have restarted the server a minute later.
5. The first password of a new person was never shown if the dialog was closed before the server had answered.
6. Locking one tab threw away what was written in another one.
7. A late answer to a question from before the lock brought the door down again.
8. An upload that was under way when the door came down did not go on.
9. A lock without a connection signed out only the page. Now the server hears of it as soon as it answers.
10. On Oracle's servers a new name would have been gone after the next restart.

### Attacks tried

`bash tests/server.sh attack` runs these against a disposable server, never a real one.

The finished programs were attacked on all six: 118 to 119 attempts each, none got in. One of them does not apply to the Debian server, because PraxelOS runs as root there, and root may read every file.

| Attack | Result |
| --- | --- |
| **Without an account** | |
| the list of calls is complete (151) | ✅ held |
| every call without a sign-in answers 401 | ✅ held |
| every call with an invented sign-in answers 401 | ✅ held |
| every call with a stolen cookie but not the page key answers 401 | ✅ held |
| every call with the page key but no cookie answers 401 | ✅ held |
| odd cookies are refused, not a crash | ✅ held |
| HEAD does not slip past the sign-in | ✅ held |
| a method override header is ignored | ✅ held |
| other spellings of an address open nothing | ✅ held |
| nothing tells a stranger the version | ✅ held |
| the sign-in page learns only how to look | ✅ held |
| a finished server cannot be set up again | ✅ held |
| a stranger cannot make the server draw what they like | ✅ held |
| and it draws them only a few sizes | ✅ held |
| **Other people here** | |
| an administrator with a first password gets nowhere before they changed it (135 calls) | ✅ held |
| neither does a guest | ✅ held |
| a guest is refused everything that is not for guests (111 calls) | ✅ held |
| what a guest is told about the server is little | ✅ held |
| a guest cannot write themselves another role or more apps | ✅ held |
| only real pictures count as one of a person | ✅ held |
| devices and pictures of the owner are out of reach for both | ✅ held |
| a guest cannot have the server fetch something from inside | ✅ held |
| the address of an add-on stays with the person who opened it | ✅ held |
| a guest cannot join a terminal of the owner | ✅ held |
| a cookie of one person and the page key of another open nothing | ✅ held |
| an administrator cannot make, change or remove administrators or the owner | ✅ held |
| an invented person leads to no file | ✅ held |
| nobody gets an empty name, or one that looks like somebody else | ✅ held |
| a wrong password tells nobody which names exist | ✅ held |
| nor does the time it takes | ✅ held |
| nor does being locked out | ✅ held |
| and the owner still gets in from the same address | ✅ held |
| one address cannot go on with ever new names | ✅ held |
| and locks out nobody elsewhere by that | ✅ held |
| someone who is no administrator any more loses the terminal that is open | ✅ held |
| and everything else | ✅ held |
| someone who is locked out is out on every device | ✅ held |
| and does not get back in with the right password | ✅ held |
| a stranger does not learn that an account is locked | ✅ held |
| someone who was removed is out, with their cookie and their password | ✅ held |
| and nothing of theirs stays on the server | ✅ held |
| **Other websites** | |
| a website cannot send a change with your cookie and key | ✅ held |
| nor from a sandboxed frame (Origin: null) | ✅ held |
| nor from a name that only starts like yours | ✅ held |
| nor from another port of this server | ✅ held |
| a plain form without our header is refused | ✅ held |
| the same as text/plain | ✅ held |
| no website is allowed to read an answer (no CORS) | ✅ held |
| a website cannot open your terminal | ✅ held |
| nor can something that hides where it comes from | ✅ held |
| a terminal needs the page key too | ✅ held |
| and the cookie | ✅ held |
| a planted second cookie does not sign you out | ✅ held |
| the cookie is HttpOnly, Strict and ends by itself | ✅ held |
| and Secure behind HTTPS | ✅ held |
| HTTPS stays on once used (HSTS) | ✅ held |
| every kind of answer carries the safety headers | ✅ held |
| a false Host name is never repeated or linked | ✅ held |
| **Files and paths** | |
| 22 path tricks reach no file outside the desktop | ✅ held |
| 48 false ids with paths inside answer plainly, never a crash | ✅ held |
| the server account limits what Files can read | ✅ held |
| a zero byte in a name is refused | ✅ held |
| names that leave the folder are refused | ✅ held |
| an uploaded web page never runs as part of the desktop | ✅ held |
| an archive cannot write outside its folder | ✅ held |
| only real pictures are kept as pictures | ✅ held |
| a thousand ranges at once are not served | ✅ held |
| **Icon packs** | |
| a script or an outside address inside an icon is left out | ✅ held |
| and an icon opened at its own address can run nothing | ✅ held |
| an icon pack cannot write a file, whatever its icons are called | ✅ held |
| nor give out a file of the server through a link | ✅ held |
| archives that grow to gigabytes and endless drawings end in a plain no | ✅ held |
| 48 damaged Android packs break nothing | ✅ held |
| false numbers and endless lists get a short plain answer | ✅ held |
| a pack above 400 MB is refused | ✅ held |
| nothing half-done stays on the disk | ✅ held |
| and the server ran on, with little memory | ✅ held |
| **Commands hidden in words** | |
| 330 hidden commands: none ran | ✅ held |
| and none of them broke a call | ✅ held |
| **What answers give away** | |
| no answer holds a password hash, a session or a key | ✅ held |
| errors speak plainly and show nothing from inside | ✅ held |
| broken requests get a short plain answer | ✅ held |
| an error page shows markup as words | ✅ held |
| its own files are for its account only | ✅ held |
| a copy of the session file cannot sign in | ✅ held |
| no secret shows in the list of programs | ✅ held |
| **Apps and add-ons** | |
| an add-on runs locked in, without your sign-in | ✅ held |
| an invented pass opens nothing | ✅ held |
| nor does it reach a file outside its folder, not even through a link | ✅ held |
| links to other places are not listed | ✅ held |
| its own frame cannot call the desktop | ✅ held |
| an app on another port gets a cookie that opens nothing | ✅ held |
| both work before signing out | ✅ held |
| after signing out, the same cookie and key open nothing | ✅ held |
| the add-on it had open is shut | ✅ held |
| and its terminal is cut within seconds | ✅ held |
| **Too much at once** | |
| strangers cannot send large requests | ✅ held |
| 1500 half-finished visitors do not stop the others | ✅ held |
| 200 visits at the same moment are all answered | ✅ held |
| within a few seconds | ✅ held |
| **Passkeys** | |
| 300 strangers asking and 30 wrong tries do not lock your passkey out | ✅ held |
| a recorded sign-in cannot be played again | ✅ held |
| nor signed again for the same request | ✅ held |
| an invented request is refused | ✅ held |
| a passkey answer meant for another site is refused | ✅ held |
| a wrong signature is refused | ✅ held |
| and the real one still works after that | ✅ held |
| **Guessing the password** | |
| 40 guesses at the same moment count as five | ✅ held |
| even the right password waits then | ✅ held |
| someone else can still sign in | ✅ held |
| changing address does not help: all of them share a limit, also with the help of a guest | ✅ held |
| a browser that was here before still gets in while strangers guess | ✅ held |
| what it is known by opens nothing, and only the sign-in sees it | ✅ held |
| nobody can make one up | ✅ held |
| the one of a guest does not help against the owner | ✅ held |
| a new password ends what browsers were known by, so nobody can collect it | ✅ held |
| and its own tries are limited too | ✅ held |
| the password question inside is limited too | ✅ held |
| a device that is signed in keeps working meanwhile | ✅ held |

## 3. Performance

Measured in a browser on an old, busy laptop, through an SSH tunnel as in the guide. "Slow phone" is that browser with 1.6 Mbit/s and a quarter of the processor.

| | Item | Note |
|---|---|---|
| ✅ | First visit | 58 files, 430 to 460 KB. The sign-in page does not wait for the desktop, whose files come while you type your password. The laptop it was measured on was short of memory this time, so these are long times: the page shows after 1.8 to 2.5 seconds, on the slow phone after 2.4, the middle of nine tries (limit: 2.5). 0.5.0 takes 2.4 there too |
| ✅ | Every visit after that | 12 KB, because the files and your icons stay in the browser until something changes. Shown after 0.4 seconds and complete after 0.9, on the slow phone 0.6 to 1.1 and 1.8 to 2.7. The desktop does not wait for Docker: it opens with the apps as they were and asks again right after |
| ✅ | Nothing jumps | Layout shift 0.015 at most (limit: 0.1) |
| ⏳ | Answer to a click | The first app that opens shows after 0.2 seconds on this laptop, and after 0.2 to 0.7 on the slow phone. The goal is 0.2, so on a phone an app that opens for the first time often misses it |
| ✅ | Wallpaper | Drawn for the size of the screen: 27 to 96 KB on a computer, 18 to 63 KB on a phone |
| ✅ | Packing | Everything is compressed. The terminal and the logos of the store's apps load when they are needed |
| ✅ | Adding an icon pack | 23,700 icons are read and in their places after 6 seconds |
| ✅ | On the server | One program of 9.9 MB (8.9 for Arm) that uses about 9 to 10 MB of memory, 15 while it works with a pack of 23,700 icons |
| ➖ | Database indexes, connection pools, a network of copies (CDN) | No database, a handful of people |

## 4. Search engines

| | Item | Note |
|---|---|---|
| ✅ | Kept out of search | `X-Robots-Tag: noindex` on every answer, `noindex` in the page and a `robots.txt` that closes everything |
| ➖ | Site map, descriptions, structured data, `llms.txt` | There is nothing public to find |

## 5. Product

| | Item | Note |
|---|---|---|
| ✅ | Installing | One command, on the server or from your own computer, and the same one brings a newer version. If a new version does not start, the one before comes back by itself. A damaged download is refused, and half a download does nothing |
| ✅ | First run | Five short steps: the setup code, your name, picture and password, the time zone, the look, and the desktop gets ready. Loading the page again goes on where you were. Then **First steps**: a second lock, the key file, nightly copies, the first app and the phone. In a container the page names the command that works there |
| ✅ | More people | Names, pictures, roles, first passwords, apps for guests, locking and removing an account. Whoever is new chooses their own password, picture and look |
| ✅ | Leaving the desk | Lock by hand or by itself. The windows stay open behind the door with what you wrote |
| ✅ | Restarting, switching off, updating | A screen says what the server is doing and ticks a step when it happened. It can be planned for later and called off |
| ✅ | In a container | The lines of [docker.md](docker.md) were typed one by one on a server without PraxelOS. Setup, apps, projects, backups, terminals, icon packs, add-ons and passkeys work there. What belongs to the server itself does not, as the guide says |
| ✅ | Work that is cut off | An update waits for a backup that is under way. If the server stops in the middle of one, the app that stood still for it starts again, the half copy goes, and a message says so |
| ✅ | Forgotten password | The owner or an administrator gives a new first password. For the owner: `sudo /usr/local/bin/praxel-os reset-login` on the server |
| ✅ | Empty, waiting and error states | Each app has its own, in plain words, with the next step |
| ✅ | Settings stay | On the server, the same on every device. Two devices that change them at the same time do not undo each other: `node tests/join.mjs` tries 4,000 such pairs |
| ✅ | Fits every screen | 57 views, and 27 pages and dialogs that are new in 0.6.0, at 320×568, 360×640, 390×844, 844×390, 768×1024, 820×1180, 1180×820, 1366×768 and 1920×1080: nothing is cut off and no page scrolls. In the other nine looks all of them were laid out again on a phone and on a computer. The sign-in page and the first start fit 320×460 too. Windows were also tried in a quarter of the screen and at the smallest size they can have, and a phone with its keyboard open |
| ✅ | Larger text | The same pages with everything at 140%, on a phone and on a computer, and the first start in ten looks: nothing is cut off. A small screen enlarges only as far as everything still fits, and the setting says so |
| ✅ | The look of the whole system | 62 steps clicked through by a script: every look puts on its bars, menus, window buttons, icons, typeface and wallpaper, keeps what you change in it, and **Undo** works. 120 mixes of look, layout and place of the shelf were laid out on five screens without anything covering anything else |
| ✅ | Icon packs | Tried as they are downloaded: Google's Material Symbols and Material Icons, Material Design Icons, Bootstrap Icons, a Gnome theme and a coloured file theme. The Android format was tried with a pack made for the test |
| ⏳ | An icon pack from an app store | Not tried. If one is refused or looks wrong, PraxelOS says why and **Undo** brings the old icons back |
| ✅ | Messages | In PraxelOS, and through ntfy, Telegram, email, WhatsApp or a webhook |
| ⏳ | Services with a real account | Cloudflare, Tailscale, Telegram, WhatsApp, email and paid AI services were only tried against stand-ins |
| ⏳ | A real Oracle server | The deploy command ran on both test servers, from nothing and as an update. With a copy of the firewall rules that Oracle's Ubuntu servers start with, an app installs, reaches the internet and is back after a restart. Oracle's own network and SELinux (which Oracle Linux has switched on) could not be tried |
| ⏳ | What projects of your own store | Files a project saves in `/data` stay between its versions, but **Backups** has no kind for them yet. The settings of a project say so |
| ⏳ | The apps in the store | All 30 definitions are valid for Docker, and `node tests/images.mjs` finds every image for Arm and for x86. Only Memos and an app from a Compose file of its own were really installed, stopped, backed up, restored and removed |

### When something goes wrong

| | Item | Note |
|---|---|---|
| ✅ | A page for each failure | Wrong address, not signed in, broken request, add-on pass ran out, server off. One drawing, one sentence, one next step |
| ✅ | Server off | The page is kept in the browser and tries again every 20 seconds. An open desktop says "No connection" and carries on by itself |
| ✅ | Errors never show code | Answers from the framework are put in plain words |
| ➖ | Maintenance page, captcha | Nobody can sign up. An open page follows a restart or an update by itself |

## 6. Accessibility

| | Item | Note |
|---|---|---|
| ✅ | Contrast | At least 4.5 to 1 for all text, measured in 54 views of each of the ten looks, light and dark, on the new pages of 0.6.0 in every look, and all 54 again in Black (Windows 11, KDE Plasma) and High contrast (macOS, Windows 95, Android). Windows' own high-contrast colours work in all of them too |
| ✅ | Keyboard | Everything can be reached, the focus is always visible and its ring is never cut off (checked in 54 views of five looks, and on the new pages in all ten), dialogs hold it and give it back. Ctrl+K opens anything |
| ✅ | Touch | Buttons, fields and lists are at least 44 pixels high on phones and tablets. A tick box counts together with its line. Rows inside a widget are 36, the list of categories in the App Store is 37 on a tablet, and links inside a sentence are as high as the text |
| ✅ | Screen readers | Labels on all fields and icon buttons, messages are announced |
| ✅ | Less movement | Follows the device's setting, and there is a switch |
| ➖ | Skip link | One page with windows, not a site with a long menu |
| ⏳ | A run with a real screen reader | Not done |

## 7. Design

PraxelOS can look like ten systems. Its own look, the one it starts with, is a screen print: flat inks, one light from the upper left, hatching for shadow, enamel signs and drawn tools.

| | Item | Note |
|---|---|---|
| ✅ | No soft gradients, glass, glow, purple, floating blobs or stock icon tiles | Checked in the style sheets, for the look of PraxelOS itself. The nine looks that resemble other systems have round corners, soft shadows and see-through bars on purpose, because those systems do. Where a device asks for less transparency, the bars are solid |
| ✅ | Type | Barlow with Barlow Condensed for signs, JetBrains Mono for code. Inter, Noto Sans, Roboto and Ubuntu Sans belong to the other looks and load only with them |
| ✅ | Own drawings | 58 drawn things in six kinds, 16 pictures for people, and ten wallpapers, each at dawn, by day, at dusk and by night |
| ✅ | Words | Short and specific, no slogans |
