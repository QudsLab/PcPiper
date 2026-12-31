# How PcPiper works

## Administrator rights

Windows only tells administrators how much each app sends and receives, and only lets them block apps or start a tunnel. So the installer asks for these rights once, and makes a task named PcPiper in the Task Scheduler of Windows. The task starts the same program without a window when you sign in, with these rights. The window you see runs without them and asks the other part, so Windows has no reason to ask again.

- "Run in the background" in the settings: off, the part without a window ends a few seconds after you close the window.
- "Start with Windows" also puts PcPiper into the list "Startup apps" of Windows. Turned off there, it is off here too. If the task is missing, PcPiper asks for administrator access once and makes it again.
- "Start with Windows": off, it ends at once when Windows starts it, and works again when you open PcPiper.
- The program lies in `C:\Program Files\PcPiper`, where only administrators can change it. The task can only be changed by administrators too. Other programs may read numbers from the part with the rights, but only PcPiper itself may change blocks, tunnels or settings through it.
- Tunnels, Tor and proxies end when you close the window. Blocks, stopped traffic and "Keep packets" go on in the background.
- Someone whose account is no administrator is asked each time instead, and nothing runs in the background.

While it runs, any program of a person signed in at this computer can ask it for data and also change blocks and the VPN.

- **Firewall:** uses the Windows Filtering Platform. Blocks hold as long as PcPiper runs, also in the background, and come back when it starts. With "Keep blocking without PcPiper", Windows itself keeps a rule for each blocked app, also after a restart; turning it off or removing PcPiper takes all of them away. "Stop all traffic" always ends with PcPiper. A block belongs to the program's path, so an app that updates into a new folder has to be blocked again. Windows services can not be blocked one by one.
- **Ask before new apps go online:** a new app is noticed by its first connection, so its first packets may get out before it is blocked. Programs in the Windows folder are left alone.
- **Profiles:** each has its own blocked apps and its own "ask before new apps go online". A new one begins as a copy of the one in use.
- **Your router:** every 5 seconds PcPiper compares the hardware address of the router with the one it had before, from the list Windows keeps. Another one while you stay in the same network gives a warning, because that is how ARP spoofing looks; a new router looks the same. Nothing is sent for it.
- **Your own devices:** every third minute each device that is known gets one small question whether it is still there, so its times are right. Only "Look for devices" and "Ask again" ask more: what the device calls itself, and which of a few usual doors are open. Nothing about them leaves your network.
- **Copies of your Wi-Fi:** off until you turn it on. Every 30 seconds it looks whether a network with the name of yours has no password, or whether yours comes from a device that was not there before. Windows counts this as knowing your location and may ask for it. A copy that also imitates the number of the device is not found.
- **WireGuard:** takes a WireGuard `.conf` file and uses the official [WireGuard](https://www.wireguard.com) for Windows. For all apps Windows sends everything through the tunnel, and nothing gets around it. For chosen apps, or all except some, the way below is used, over IPv4. The keys lie in a folder only administrators can read for the moment the tunnel starts. The tunnel ends with the window, and one that was left behind by a crash is removed at the next start.

## Tor and proxies

**Which apps take it:** a new profile takes only the apps you select, and does not connect without one. "All except selected" is for the whole computer. Two profiles may hold the same app but not run together, and PcPiper ends neither by itself, because its other apps would go on without it. Tor Browser is never led anywhere, except when WireGuard carries the whole computer.

**"Connected" means that the internet really comes through.** After connecting, PcPiper asks for the front pages of Wikipedia, GitHub, ipify and Microsoft through the VPN itself, and then every 30 seconds. Two of them have to come: some proxies only open the well-known test pages and refuse the rest. Until it comes, the profile says "Checking the internet". Of the free proxies one is taken that brings several pages at once. When a proxy loses a connection before anything came back, it is asked again, by the name of the site and by its address. An OpenVPN server that is full is asked again for up to a minute. When a server never brings any, it is turned off again after about 15 seconds, with Tor after a minute, so your computer does not stay offline. When one stops that worked before, the profile says so and stays on, so nothing goes around it without your word. A profile that is "Only for these servers" is not checked.

While a profile is on, the program listens on `127.0.0.1` and points the proxy setting of Windows to itself. It sees which app each connection comes from and sends it straight on, to your proxy, or into Tor. When the profile or the program is turned off, the old setting comes back.

- Only apps that follow the proxy setting of Windows come through. Browsers and most programs do; games and many command line tools do not. For those ProxiFyre is on in each new profile; "Apps that ignore proxies" in its settings turns that off. The app list marks an app that is seen going around it.
- If the proxy or Tor does not answer, the connection fails. It is never sent directly instead.
- Tor needs `tor.exe`. The program can fetch the official one (see below); one in Tor Browser, or in a folder named `tor` next to the program, is used too. Another browser through Tor hides your address, but can still be recognised in other ways. To stay unknown, use Tor Browser.
- The first start of Tor uses the list of relays that Tor Browser already has, if there is one. In tests it took 5 to 12 seconds. Choosing a country makes it slower, and few countries have many exits.
- **OpenVPN** needs administrator rights and the free [OpenVPN Community](https://openvpn.net/community/) program; OpenVPN Connect is not enough. Its tunnel only carries the apps that come through the proxy setting as above. A file for an older server names an older cipher; PcPiper offers that one too. Scripts in the `.ovpn` file are left out.
- **VPN on this PC:** connections of the chosen apps begin at the address of the adapter you choose, so Windows sends them through it. It needs no administrator rights, but its program has to be connected and must have a way to the internet through that adapter. Names are looked up through it first, and by Windows if that finds nothing. IPv4 only.
- **Only for these servers:** addresses, networks and names, such as `10.0.0.0/8, example.com, -192.168.1.4`. A name counts for everything under it, a minus leaves it out. Everything else goes straight. An app that asks by name is compared by name, not by address.
- **Apps that ignore the proxy setting:** ProxiFyre can bring them in, for each profile that you choose. It holds back UDP, because the relay only carries TCP, but when such an app looks up a name itself, the question goes through the profile, to Cloudflare. Names that Windows looks up for apps still go the normal way, and apps that run as administrator may go around it.
- **Proxifier, ProxyCap and others** can lead apps here too: SOCKS5 with the login that "Copy login" gives. The user name picks the profile, and a profile that is off refuses. Leave out `PcPiper.exe` and `tor.exe` in their rules, or connections go in circles.

## Programs of others

None of them is part of PcPiper or of its build. WireGuard, OpenVPN, ProxiFyre and Tor come by themselves at the first start, each from its maker, checked, and with its progress shown. The part with administrator rights installs what goes into Windows, so no other installer opens. While it does, the files lie in a folder that only administrators can change. Remove one under "VPN programs" in the settings and it stays away. Who made them, their licences and how each is checked: [The programs for the VPN](vpn-programs.md).

cloudflared, for the page Tunnels, is fetched from github.com/cloudflare only after you press Download, and checked by the SHA-256 that GitHub lists.

## Tunnels

A tunnel goes out from cloudflared on this computer to Cloudflare, so no port of the router is opened. Whoever has the address reaches the one program you chose, and nothing else. It can only lead to this computer or to a device of your own network. "Only these" lets Cloudflare ask each visitor for a code it sends to their e-mail address. What goes through is encrypted on the way, but Cloudflare itself could read it, as with every website behind it.

No tunnel opens by itself, and all of them close with PcPiper, also when it is ended by force. A quick address is new each time. For your own domain you make the tunnel in your Cloudflare account and paste its token; it is kept locked for your Windows account and given to cloudflared without appearing in its command line. Who opened what is only in memory and gone when the tunnel closes. Cookies, keys and what stands after a question mark in an address are not taken. A settings file of cloudflared you have for other things is left alone.

## Free servers

Only with an account. The list comes from the PcPiper website, already tested, one part after the other until all that your account has are here: when you sign in, and again every minute while the VPN page is open. The times beside the servers were measured by the website. A server that fails here is marked red for half an hour, and PcPiper reports it to the website: its kind, address, port and one word for the reason, with the key of your account. Sites you opened are never in it, and servers you added yourself or that come from public lists are not reported. The website tests it again and puts another one in your list. Before one is connected, PcPiper tries it from this computer: 32 at a time have to bring an answer from an encrypted page of Cloudflare, with its real certificate, twice, and the first that does is taken. When none of your list does, proxies of eight public lists on GitHub are tried the same way. When those fail too, a Tor profile is made and connected. Of an OpenVPN server only its first answer can be tried before connecting, and many send nothing on into the internet, so one is only taken when you choose it. Servers that fail stay in the list, marked and at its end, for 15 minutes. Click one server and it is tried first. "All" is without the OpenVPN servers; choose their kind to see them. When the server of a free profile stops working, the profile gets another one up to two times by itself, and then Tor takes over. When the website has none and you press "Search public lists" or "Look again", the program reads public lists itself and tries up to 600 addresses, 16 at a time, until 24 work. The log shows these connections under the name "Free servers". A server is offered only when it leaves encrypted connections alone. Whoever runs it still sees which sites you visit and everything that is not encrypted.

## Packets

"Why this connection?" can show the packets of one connection while you watch. It needs administrator rights and works for IPv4 and IPv6. The Packets page shows those of all apps.

**Keep packets** writes them to `%LocalAppData%\PcPiper\packets`, off until you turn it on. This is what your apps send and receive, so anybody who can read that folder can read whatever was not encrypted. They stay for 30 minutes, or as long as you choose, up to a year, and never take more room than you allow: 2 GB, or anything from 1 to 500 GB. When it is full the oldest go first. When keeping is off, what is older than your choice, and than a day, is deleted once an hour. Searching looks through the newest 128 MB of the lists at once; for older ones draw over a part of the time. "Save" writes them as pcap, which Wireshark and others open, or as a table. Encrypted content can not be read, so only the first 64 bytes of it are kept, with the real size; what names the server, and everything readable, is kept whole. That makes the files several times smaller. "Save space on packets" does the same with everything else, except the names of servers. Nobody looking, they are written every 20 seconds in one piece.

**Files of other programs** (pcap, pcapng) are copied into `%LocalAppData%\PcPiper\opened` while they are open and deleted when you close them. Packets that are neither IPv4 nor IPv6 are counted and left out. Such a file does not know the apps.

**Conversations, files and answer times** are made from what was kept, on this computer. A conversation takes the TCP numbers to put its parts in order; what was not kept is said. Files are looked for in web traffic without encryption, up to 192 MB of it at once, and unpacked when they came as gzip or deflate. What was cut off by "Save space on packets" is missing in them.

**Words for the filter:** `app:`, `server:` or `ip:`, `port:`, `size>1000`, `size<100`, `tcp`, `udp`, `in`, `out`, `readable`, `encrypted`, `empty`, `syn`, `fin`, `rst`, `dns`, `http`, `tls`, `quic`, `ping`, `ssh`, `smb`, `ntp`, `rdp`, `dhcp`, `mdns`, `ssdp`, `ipv4`, `ipv6`. Several words must all fit; `or` and `not` work too. Any other word is looked for in the app, the server and the text inside.

## AI access

Off until you turn it on. The program then listens on `127.0.0.1`, port 41878, and answers only programs that know the key; web pages are refused. Which servers apps talk to, and what was found in kept packets, is told only when you allow that too; what is inside of packets is never told. A third switch lets AI tools block an app or let it in again, begin or stop keeping packets, and change performance mode, the sample rate and "Save space on packets". They can not delete anything or end a program. `PcPiper.exe mcp` is the same for tools that start a program themselves.

## Updates

Shortly after its start, when you open its window, and every 15 minutes the program asks our server, `pcpiper.qudslab.com/api/version`, whether there is something newer. It sends its version, the system and the kind of processor, nothing else. The answer can also say that this version has a security problem; then the button turns red and says what it is. The notes and the file come from the releases of this repository on `api.github.com`, which is also asked when our server does not answer. When GitHub does not give its list, the word of our server is enough, and the file still comes from GitHub and has to match the sums published there. A new version opens a notice once by itself; after that the Update button stays at the top until it is done.

**On Windows it then updates by itself.** The part with administrator rights fetches the file from the releases here, compares it with `SHA256SUMS.txt` and with the sum GitHub lists, and keeps it in Program Files, where only administrators can write. When the large window has been closed for ten seconds and no VPN, Tor or proxy of PcPiper is on, it starts it. That file is an installer: it closes PcPiper, takes its place and begins to count again. Windows does not ask, because that part has the rights already. Only the program changes: the history, settings and profiles lie in another folder. Without a match nothing is changed. "Update now" does the same at once and opens the window again. "Update automatically" in the settings turns it off; then only the button is left. Without the administrator rights the button asks Windows for them, and on Linux and macOS it opens the page with the file.

**A version with a known problem does not wait for the window to be closed.** When the notes of a newer release say `Every version before 0.0.4 updates itself to this one.`, older ones do that on Windows. An open window says so and gets five minutes; while a VPN, Tor or a proxy of PcPiper is on, it waits. Then the window and the counting begin again. With the switch off, without the administrator rights, and on Linux and macOS, the window asks you to update instead.

## Speed test

Only when you press Start. PcPiper measures at each place you chose: the delay with 12 small requests, the time for the name and the connection, 40 pings to see how many get lost, then 7 seconds of download over 6 connections and 6 seconds of upload over 4, with the delay measured again while the line is full. The first second and a half does not count, because connections start slowly. No part takes more than 1.2 GB. What is sent are bytes without a meaning. "Your speed" is the average of all places that answered.

| Place | Asked for the way | Measures with |
|---|---|---|
| Cloudflare | `speed.cloudflare.com` | the same address |
| Speedtest | `www.speedtest.net`, a list of servers near you | the one of five that answers first |
| Fast | `fast.com` and `api.fast.com` | servers of Netflix (`nflxvideo.net`) |

These places see your address, as with any page you open. PcPiper is not made or approved by them.

The average leaves out the first moments, the peak is the best second after them, and the graph shows exactly those seconds: at first only the memory of the computer fills, which looks faster than any line. Graph and bars have one scale for all places and both ways, so the same speed is as high everywhere.

Each test is kept on this computer, under "Past tests", with the average and with what every place said by itself: its server, average and peak of both ways, ping with its lowest and highest, jitter, lost packets, the ping while the line is full, evenness, finding a name, connecting, the first answer and the data used. Of older tests there is only the average.

"Keep my tests on the server too" is off until you tick it there. Then each finished test goes to our server: the time, average and peak of both ways, ping, jitter, lost packets, and at which of the three places it was measured, not what each place said by itself. It works without an account: a key made for this, encrypted on this computer, shows which tests are yours. "Load from the server" fetches them again. With an account, or as a guest, they can be found again on a newly installed computer too. The website does not have its part yet; until then PcPiper says so and sends the tests later.

## Health and speed of a disk

The health is what the disk counts itself: the NVMe health page, or SMART on SATA disks. For SATA, Windows tells it only to an administrator. Disks behind some USB cases say nothing.

The speed test writes a file of up to 1 GB on the drive (or up to 256 MB or 4 GB, in its options), reads it, and does both again in pieces of 4 KB, past the memory of Windows. That takes about 15 seconds. Windows deletes the file as soon as it is closed, also when PcPiper ends in the middle. Each part ends after a few seconds, or once it has written four times the size of the file (at most 8 GB), which does not matter for an SSD now and then.

## Account

Not needed. Without one you are a guest, and only what stands under [Reports](#reports) can go to our server. You sign in on the website in your own browser, and the server gives the program a token, which it keeps encrypted for this person. So you know the computer again in your account, its name, its system, the version of PcPiper and a sum that stands for this installation of the system go along when you sign in, and once a day after that. When the website does not answer, PcPiper tries again every hour. The sum can not be turned back into the number it was made of. One computer may be in several accounts. The website can open PcPiper for that with a `pcpiper:` link. The link holds a code that works once and for a short time, never the token. PcPiper hands the code to the server together with a secret that only the program which began the sign-in knows, so there is nothing to read or type. When the sign-in did not begin in PcPiper, it asks you first, because any page could open such a link. Only a token that the server knows counts. It is asked now and then whether that is still so; if not, you are a guest again.

## Overlay

- **FPS:** Windows itself says when an app shows a picture (DirectX 9 to 12, Vulkan and OpenGL). PcPiper listens to that only while FPS or 1% low are in the overlay, puts nothing into the game, and needs administrator access. They are those of the game, film or browser in front, also when it draws more pictures than the screen can show. With anything else in front they are not in the overlay. Some players hand their film to Windows without telling, and then there is nothing to count. "1% low" is the speed of its slowest pictures.
- **Ping:** every two seconds one to `1.1.1.1`, only while it is in the overlay.
- **Recording:** PcPiper records nothing itself. It presses the keys of the recorder that runs already, those you set in the NVIDIA App, `Ctrl+Shift+E` of AMD Software, or `Win+Alt+R` of the Game Bar, and then looks whether a new film appears in its folder. Without one it says that recording did not start. The film stays where that program keeps its films.
- **Opacity:** "Frosted" does not need the transparency effects of Windows. PcPiper asks Windows for the small part of the screen below the overlay, up to seven times a second and only while the overlay is there, blurs it in memory and draws it. That picture is never kept or sent. However low the opacity is, what shines through stays far enough from the colour of the words. While Windows does not hand it over, the overlay is nearly solid instead.
- A game in exclusive full screen draws over every other window, so choose "borderless" there to see the overlay.

## Screens

Brightness, contrast, colours, sharpness, loudspeaker and input are set in the screen itself, over DDC/CI. Only what a screen answers to is shown. Warmth and "darker than the screen can" change the picture that the graphics card sends; that ends when PcPiper is closed. "Evening light" does the same for all screens between sunset and sunrise, worked out from the middle of your country, or between your own hours, and changes slowly over 45 minutes. "Stay beside the clock" keeps a small part of PcPiper open for it and starts it with Windows.

## Data limits

What an app or the computer used comes from the history that is kept anyway. It is compared with your limits twice a minute. A limit that blocks is an ordinary block in the firewall, so it needs administrator rights on Windows; it ends by itself with the next day or month, or when you raise the limit.

## Ads and trackers

Off until you turn it on. PcPiper then fetches the list of Peter Lowe from `pgl.yoyo.org`, about 3,500 servers, and writes them between two marked lines into the hosts file of Windows, so their names lead nowhere, in every app. What stood in that file stays. Turning it off, or uninstalling PcPiper, takes out only what is between those lines. It is renewed once a week. A browser with its own secure DNS does not ask the hosts file, and ads from the same server as the page stay.

## Blocked domains and pages

A domain you block stands in the hosts file of Windows, between two marked lines of its own, so exactly this name leads nowhere: `example.com` is blocked, `www.example.com` is not.

Which page of a website is opened is encrypted, and PcPiper does not open that encryption. So it gives the address to the browsers, which refuse it themselves: the lists `URLBlocklist` of Chrome, Edge, Brave, Vivaldi and Chromium, and `WebsiteFilter` of Firefox, under `HKLM\SOFTWARE\Policies`. Blocked domains stand there too, for browsers with their own secure DNS. An address counts with everything that begins like it, and capital letters matter behind the domain. Other browsers and other apps still reach a blocked page. A page that a website shows without opening a new address is not noticed.

As long as something is blocked there, a browser may say that it is managed by your organization. A browser that was open already does not know a new list at once. Chrome and those like it read it again within about 15 minutes, or when you open `chrome://policy` and press "Reload policies"; Firefox reads it when it starts. PcPiper tells you when this is so. Both kinds stay blocked while PcPiper is closed. Allowing them again, or uninstalling PcPiper, takes away only what PcPiper wrote. Domains Windows itself needs can not be blocked.

## Overwrite and delete

The file is written over once with random data, renamed and deleted. On an SSD the disk itself may keep an old copy in places no program reaches; only encryption helps against that. Folders of Windows and programs, links and open files are refused.

## Clean up

It only touches the places in `crates/core/src/junk.rs`: your own temporary files older than 3 days, crash dumps, error reports, shader caches, browser caches, and downloads of npm, pip, Yarn, Cargo and Go. Links are not followed, files in use stay, and the cache of a browser is left alone while it runs. Only the first three are chosen from the start. Cleaning asks once more and can not be undone.

## Files that are there twice

"Copies" looks at files from 1 MB on: first the size, then the beginning and the end, then all of it by SHA-256. Folders of Windows, files that only lie in a cloud, and second names of the same file are left out. PcPiper only shows them; you decide in File Explorer.

## Memory

Measured on 28 December 2026 on Windows 11 with a window of 1920 by 1080, as Task Manager counts it (private working set), four times a second:

| | Memory of the window |
| --- | --- |
| Open, at rest | 34 MB, at most 40 MB |
| A full scan of a drive with 1.4 million files while every page is opened | 96 MB, at most 112 MB |
| After the scan, on the Disk page, with the small window too | 118 MB, at most 119 MB |

The part in the background takes another 16 MB. The history was new, so a long one can take more. Not measured: capturing packets, Tor and other tunnels, looking for copies, a picture of your own, a 4K screen, larger drives, Linux and macOS.

The jumping logo takes about a tenth of one processor core while PcPiper is the window in use. "Motion" on the page Theme turns it off, together with the way pages come and go.

## On Linux

PcPiper runs with your own rights, without a part for administrators.

- **Traffic of each app:** the kernel counts the bytes of every TCP connection, and tells which of your programs has it open. Programs of other users stand together without a name. UDP, such as HTTP/3 and calls, is missing in this count, and so are connections shorter than half a second.
- **More of it, and the Packets page:** both need the right to see packets. Give it once, and again after each update of the package:

  ```bash
  sudo setcap cap_net_raw+ep /usr/bin/pcpiper
  ```

  Then open PcPiper again. It counts UDP and short connections too, and finds the names of servers in the answers of your name server. Every user who may start PcPiper can then see the packets of this computer.
- **Graphics:** AMD and Intel through the kernel (`/sys/class/drm`), NVIDIA through the library that comes with its own driver. With the free nouveau driver only little is told.
- **Temperatures:** whatever has a sensor in `/sys/class/hwmon`, the processor too.

## On macOS

PcPiper runs with your own rights. macOS counts the traffic of each app itself, and its program `nettop` tells it. The numbers of graphics and disks come from the system's list of devices (IOKit). Programs of other users only tell their memory and processor time.

## What is kept

One SQLite file, `whoisthere.db`, in `%LocalAppData%\PcPiper` (Linux `~/.local/share/PcPiper`, macOS `~/Library/Application Support/PcPiper`): two samples a second of the whole computer for 2 days, every minute for 2 days, every ten minutes and the contacted servers by the hour for as long as you want: 30 days, 90 days, a year, or always, which is how it begins. A year of a busy computer takes about 260 MB. VPN profiles and proxy passwords in it are encrypted for this computer. The last scan of each drive is a file of its own in `%LocalAppData%\PcPiper\disk` (about 16 MB for 3.5 million files). Removing PcPiper in Windows asks whether the history goes too. A picture of your own behind the window is kept as a smaller copy, `ground.jpg`. The history is never sent anywhere; what can be is under [Reports](#reports).

## How the numbers are made

| Number | Where it comes from |
|---|---|
| CPU | Processor time of each process, as a share of all cores together |
| Memory | The private working set, as in Task Manager |
| GPU | The busiest engine of the card, as in Task Manager |
| Files (one app) | What really went to and from a disk, as in Task Manager. Without administrator rights Windows only tells all bytes a program read and wrote, also from memory and to other programs, so then it can be more |
| Disk (whole computer) | What the disks really read and wrote |
| Traffic (one app) | Windows' event stream (ETW). Traffic inside this computer is left out |
| Network (whole computer) | The counters of the real network cards, so it includes packet headers and is a little higher than all apps together |
| Temperatures | Windows' own graphics interface for cards of every maker, the program that comes with NVIDIA's driver, once, for how many watts a card may take, the library of that driver only where Windows is told too little, and disks that tell it. Windows has no way to ask for the temperature of most processors without a driver |
| Disk space | The room files take on the drive. Folders are read one by one, so the first look at a slow drive takes minutes. Folders closed to you are not counted; files with several names count more than once |
| Server names | The name Windows looked up. Browsers with their own secure DNS do not ask Windows, so for them the address is shown |

Apps that are idle and use less than 50 MB are not written to the history.

## Reports

PcPiper writes its own mistakes into `problems.log`, beside the history: what broke, in which file and line of the program, and what a person was told when something did not work. The file never grows over 200 KB, and one older one is kept. Before a line is written, these are taken out: the name of the person and of the computer, folders, addresses of any kind, names of servers, e-mail addresses, keys, and everything in quotes, because that is where names of apps and networks stand. So they are not in the file either.

These can go to `https://pcpiper.qudslab.com`:

| What | When | With what |
| --- | --- | --- |
| A report of your own, `/api/error` | You press the button in the bar and then "Yes, send it" | What you chose and wrote, the version, the system, the kind of processor and how many threads, how much memory, the graphics cards by model, the theme, and the end of `problems.log`, at most 48 KB. "See what is sent" shows all of it |
| Mistakes of PcPiper, `/api/error` | Unless you turn off "Error reports", and only when there is a new one, at most three times a day | The same without your words |
| That it runs, `/api/alive` | Unless you turn off "Daily security update", once a day. PcPiper then looks for a new version too | Version, system, kind of processor, and how many mistakes there were since yesterday |
| You as a guest, along with it | Only with a name, and while "Server details and tips" is on | See below |
| The first word, `/api/v1/init` | At each start, every 15 minutes while it is open, and when your name changes. Only while "Daily security update" or "Server details and tips" is on | Version, system and kind of processor; with a name also what stands under [Your name as a guest](#your-name-as-a-guest). The server notes the computer and gives a pass |
| Is the server there, `/api/v1/ready` | Only while it did not answer the first word: every minute for 10 minutes, every 5 minutes up to an hour, every 10 minutes up to a day, then once an hour | Nothing |
| Addresses that apps connect to, `/api/v1/ip` | Only while "Server details and tips" is on. One address at a time, by itself, while the window of PcPiper runs | See [Who your apps talk to](#who-your-apps-talk-to) |
| Which computer this is, `/api/v1/device/facts` | Only with a name and while "Server details and tips" is on, only when the server asks for it, and once a day at most | The computer's own name, your name, the version and the system, the numbers, the record and the hardware |
| Your speed tests, `/api/v1/speed` | Only while "Keep my tests on the server too" is ticked, or when you press "Load from the server" | See [Speed test](#speed-test) |
| Remote monitoring, `/api/v1/remote` | Planned, and off. Only after you signed in and turned it on | See [Remote monitoring](#remote-monitoring-planned) |

Every word is signed, so nobody else can write in your name and the server can turn away programs that only pretend to be PcPiper. Reports, mistakes, addresses and the daily word without a name are signed with a key that is made for that one word and thrown away. Only a guest who agreed, and who keeps speed tests on the server, has a key that stays, encrypted on this computer.

Reports and mistakes have no name or number that would tell two of them come from the same computer. Like every website, the server sees the address the connection comes from. Error reports and the daily security update are on from the start, and each has its switch in the settings. None of it goes by itself before "Continue" was pressed on that page. When the server does not answer, a report of your own waits in `unsent.json` for up to 14 days.

## Who your apps talk to

This is about the servers on the other side, never about your own address. Whose a server's address is, its network, place and kind stand beside it in the log, in the list of all addresses and under "Why this connection?". Our server looks that up, because it has the lists; the country alone comes from a table inside PcPiper and needs nobody.

- **What goes:** one address, and that this computer may be counted as one in use. Not which app it was, not the name it asked for, not the port, and not your name or number. The pass from the first word goes along: the server gave it to this computer, so it can tell which one asks, and it keeps the addresses that were asked about with that computer. Each message is signed with a key of its own that is thrown away. The server still sees the address your own connection comes from, as with every website.
- **What does not go:** addresses of your own network and others that are not on the open net.
- **How often:** what came back is kept in the history file, so an address is asked about once a month at most. When the server was not done with it, the rest is asked for some seconds later, and one with nothing but a country again after 15 minutes at the earliest. PcPiper asks by itself about every address your apps talked to in the last 30 days, the newest first, one every two seconds, as long as its window runs. What you open or have on the screen comes at once. It is forgotten after 90 days without that.
- **Counting:** an empty message without any address goes once a day, so the server knows how many computers use PcPiper.

This is on from the start. "Server details and tips" in the settings turns it off; then no address is sent, and only the country is shown.

## Your name as a guest

The first time its window opens, PcPiper asks what it should call you, before anything else. Your name from the system stands there already; it is only read on this computer, and you can write another. A line below it says that server details and tips use your name and PC details. "Server details and tips" in the settings turns them off; then nothing listed here is sent, and the server is not told that you said no. Who used PcPiper before there was this page sees it once after the update. After "Continue", and as long as that is on, the word that goes once a day has these too:

- **The name.**
- **Numbers for this computer:** of the system's machine ID, the mainboard and its firmware, the network cards (MAC), the built-in disks and the graphics cards, a random one made for this guest, and when that was. The IDs themselves are not sent, only a SHA-256 of each, made 5000 times over. The same computer gives the same numbers after a new installation.
- **The computer:** model of the processor and graphics cards, threads, memory, size of the drives, whether it has a battery.
- **How it is set:** performance mode and who chose it, the sample rate, how long things are kept, and how much PcPiper and the whole computer used in the last hour.
- **The record** that the server signed the last time. With it the server sees that it is the same computer, or that parts of it changed, and signs a new one.

"Remove" beside your name, in your profile, deletes name, random number, key and record on this computer. What the server has already is not deleted by that.

## Remote monitoring (planned)

To see on the website, in your own account, whether a server or a second computer is well. The website does not have it yet; the part in PcPiper is `native/src/remote.rs`, and it is off.

- **On** only by you: sign in, then `pcpiper remote on`. For now these words are only in the Linux version. `pcpiper remote off` or signing out ends it.
- **What goes,** about once a minute: the time, the name of the computer in your account, version and system; load of processor, graphics and disk, memory, speed of the network, the highest temperature, battery, how long it runs; name, size and free room of each volume; and the ten busiest apps with their name, processor, memory and network speed. `pcpiper remote show` prints it.
- **What never goes this way:** servers and addresses that apps talk to, packets, files, folders, command lines, users.
- **Nothing comes back** but the seconds until the next time, between 10 and 3600. There are no orders the server could give.

The server can read these numbers. They are not encrypted from end to end.

## Without a window

On Linux, `pcpiper headless` counts and writes the history down without a window and without a display. It keeps AI access as it was set.

```bash
systemctl --user enable --now pcpiper   # at every start; the package brings it, but turned off
loginctl enable-linger                  # also while you are not signed in
pcpiper signin                          # shows a page and a code to enter there
```

Opening the window on the same computer ends the one without a window, which writes everything down first; `systemctl --user start pcpiper` brings it back.

## Suggestions

A card in the corner says when something could be set better, at most one a day unless it is about what you just changed: performance mode is off on a small computer, PcPiper needs much of the processor, many samples are kept for long, or packets may take more than the drive has free. The server may suggest something out of what helped on computers like yours, but only performance mode, the sample rate, and "Save space on packets"; anything else is thrown away. Nothing changes before you press the button. "Not now" is quiet for 14 days, "Never" for good.

## Samples

Two samples a second of the whole computer are kept for two days, about 5.3 MB a day. The settings can make that one a second, one every 5 or every 30 seconds, and keep them for up to a year: about 2 GB at two a second, 200 MB at one every 5 seconds. After that the averages stay.

## Performance mode

By itself it is on where the computer has less than 9 GB of memory or no more than 4 threads; the settings can turn it on or off anywhere. The background is plain, the glass does not blur what lies behind it, nothing moves on its own, and at rest there are at most ten pictures a second. Measured on the Traffic page of an open window: 3.5 % of one core instead of 11 to 15 %, and 3 to 5 MB less memory. What is counted and kept is the same.
