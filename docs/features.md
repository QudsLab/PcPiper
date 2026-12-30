# Everything PcPiper does

The short version is in the [README](../README.md). How it works inside, and what is sent when: [how-it-works.md](how-it-works.md).

## What it does

- **Traffic:** a live graph of what is received and sent, from 5 minutes to a month. Pull the slider or click a moment to see the apps, servers, types and countries of that time.
- **Map:** the countries your apps talk to, live or over a period, as a dotted map or as lines from each app to each country. Every country has its flag and its own colour; a switch colours by protocol instead, in shades of green (HTTPS, HTTP/3, HTTP, DNS). Your own network stands there as a router. Your place comes from Windows; choose another one, or press "Hide me" and it is gone. A web socket looks like HTTPS or HTTP from outside, so it is not told apart.
- **Apps:** every app with its use. One app opens its own network log, resources and processes. Each process has its last minute, command line, user, rights, parent, times, memory, open connections, and a way to end it. How long an app was open in front and in the background is counted too. The usage map shows all apps by size, and what is not used; a click on "smaller apps" opens them on a map of their own.
- **Log:** every connection and event as a diary, with search. "Addresses" lists every address your computer talked to, each once, with name, country, owner, network, kind and the apps that used it. "Why this connection?" tells which app asked for which name, who owns the address and where it stands, and administrators can watch its packets.
- **System:** everything on one page, or one part by itself: processor, memory, graphics, disk, network, temperatures, every processor thread, and the drives with their speed, volumes on the same disk together. "Who uses it" shows which apps have the memory, processor, graphics, disk or network. Every chart can be paused, zoomed with the wheel and saved as a table, and shows lines, bars or dots as you like. Click or drag on any chart, also of last week, to see which apps used the computer at that time.
- **Firewall:** a switch for every app, sorted into daily, games, work, system and advanced, also for programs you add yourself, one button that stops all traffic, and the devices of your own network: what each is, its maker's words about itself, its open doors, what it did today and in the weeks before. You can give each a name and a kind. Under "Websites" you block one domain while its subdomains stay open, for every app, or one page such as `example.com/news` while the rest of the website stays open, in browsers. "Keep blocking without PcPiper" lets blocks stay when it is closed. Up to five profiles, such as Home and Café, each with its own blocked apps. It warns when another device answers as your router (ARP spoofing) and, if you turn it on, when your Wi-Fi may have a copy (evil twin). While traffic is stopped, a red button in the title bar starts it again. A data limit, for the whole computer or one app, by day or month, tells you when it is reached and can block until the next one. "Block ads and trackers" does that for every app, with a list that is renewed each week.
- **VPN:** profiles for Tor, WireGuard, OpenVPN, SOCKS5, SOCKS4, HTTP and HTTPS proxies, and "VPN on this PC", which leads chosen apps through a VPN that its own program has connected. Pick a kind and press Connect: all apps take it, or only those you choose. "Connected" is said only when the internet really comes through. Apps are sorted into daily, games, work, system and advanced. Several can be on together, one of them for all other apps. Everything rarely needed is behind the settings button of a profile. A profile can count for certain servers only, by address, network or name. It says which chosen apps go around Tor, and can stop them. "Free servers", with an account, looks for some that work now, to connect or only to save; strangers run those servers, so do not trust them with anything private.
- **Tunnels:** a program of this PC gets an address in the internet, without opening the router. Pick the port it waits on, press Open the tunnel, send the address. For everyone who has it, or only for the e-mail addresses you write. You see who opened what, from which country, and how much. It uses cloudflared of Cloudflare, for quick addresses or for your own domain. Everything closes with PcPiper.
- **Disk:** every folder and file of a drive as a tree with sizes, and the same as a map, down to files of about one point; hold the pointer on one to see its name, and press it to see where it is. "Full view" gives the map the whole page under the menu. Known files say what they are and carry the logo of their program, such as Docker's disk. The last scan of each drive is kept; "Scan again" makes a new one while the old one stays in view. A search looks through the whole scan, and "Export" saves it for Excel (.xlsx) or as CSV. The right mouse button can overwrite a file and delete it for good, which nothing brings back. "Large" lists the largest files, "Copies" finds files that are there twice, by what is in them, and deletes nothing. "Clean" removes temporary files, crash dumps, caches and the Recycle Bin, and if you tick them the list of opened files and the history and cookies of Chrome, Edge and Brave. "Health" shows what the disk writes down about itself, such as the life that is left, hours, bytes written and bad places, and measures how fast it reads and writes, with 256 MB, 1 GB or 4 GB of random data or zeros.
- **Packets:** every packet as it passes, in plain words, for administrators. Turn on "Keep packets" and those of the last 30 minutes stay on this computer, or as long as you want, up to a year. You choose how much room they may take, 1 to 500 GB, and keeping only their beginnings makes them last much longer. Look through them by app, server, kind, conversation, time, readable or encrypted, or with a filter such as `app:chrome port:443 not dns`. A packet opens beside the list with every field and its bytes, and with the whole conversation, put together in order even when parts came twice, which can be saved. "Timeline" draws who said what and when. "Files" lists pages, pictures and downloads that came without encryption, to save them. "Answer times" shows how long finding an address, connecting, encryption and the first answer took, and the slowest of each. The right mouse button lists only an app or server, or leaves it out. "Check" finds what was lost, broken off, slow, not answered, or could be read by others. Files of Wireshark, tcpdump and routers (pcap, pcapng) open here too, and yours can be saved as pcap or as a table (CSV). It understands Ethernet to TLS hello, IPv4 and IPv6, DNS, HTTP, HTTP/2, QUIC with the name of its server, DHCP, mDNS, SSDP, NTP, SMB, NetBIOS and SSH, not the hundreds of protocols Wireshark knows. What is encrypted stays unread, and packets below the internet, such as ARP, are not shown.
- **Screens:** brightness, contrast, colours, sharpness, loudspeaker, preset and input of each screen, as far as it takes them. "Evening light" makes all of them warmer when the sun goes down in your country, or at your own hours. With "Stay beside the clock", an icon there has a slider for each screen. Warmth and "darker than the screen can" work on every one. The screen needs DDC/CI for the others; most have it.
- **Speed test:** Cloudflare, Speedtest and Fast, one after another or only one of them. The average is your speed. It also tells ping, jitter, lost packets, the ping while the line is full, how even the speed is, and what the line is good enough for. It shows average and peak of all three, in Mbit/s or MB/s. The result can be copied as text, and a test can start when the page opens, if you turn that on. Every test is written down under "Past tests", with the result of each place by itself, and if you tick it also on our server, without an account. What it sends and receives stands in every list under "Internet speed test", not under PcPiper. It runs only when you ask for it, and uses up to 2 GB for each place on a fast line.
- **AI access:** lets AI tools on this computer ask for the numbers, over MCP or a plain local API with a key. Off until you turn it on. Who your apps talk to, with kept packets, is a switch of its own, and so is whether AI tools may change something: block an app, keep packets, performance mode and samples. They can not delete anything or end a program.
- **Profile:** the button at the top. An account is not needed for anything about this computer. Without one you are a guest; only the free servers are missing. What our server hears from a guest is [listed here](how-it-works.md#reports). You sign in on the website, which opens PcPiper by itself. With one, the list of free servers comes ready from the website.
- **Updates:** by themselves on Windows. PcPiper looks for a new version when it starts and when you open it, and installs it once its window is closed, without a question. A button at the top is there only when something is new, red when it fixes a security problem. It shows what is better and how far it is, and takes it at once. The file has to match its published SHA-256, and your history and settings stay. Settings has a switch for it. [How it works](how-it-works.md#updates).
- **Overlay:** speeds, processor, memory, graphics, temperatures, on top of other windows, in the same theme, and for games the FPS and 1% low of the game, film or browser in front, which go when there is none, ping, and the megahertz and fan of the graphics card. Choose what it shows, and drag each part to where you want it, as wide as the overlay or half of it. Hold its middle to move it. One button hides it, so that only the logo is left, and a click on the logo brings it back. Its graph is a line, bars or dots, with its own height and time, what stands below the values can be a bar, dots or nothing, and its colours can be others than those of the theme, also your own two. One click records the screen with the recorder you have already: the NVIDIA App, AMD Software or the Game Bar of Windows ([how](how-it-works.md#overlay)). It can also name the busiest app; a click opens that app. It is frosted glass, clear or solid, with the colour and opacity you like. It has a page of its own, where you see it change as you choose; with the switch there it comes when PcPiper is closed or minimized, at the top left of the main screen, and goes when you open it again.

**Keys:** `Ctrl+1` to `Ctrl+9` open the sections in the bar, `Ctrl+K` finds sections, apps and countries. Settings, Theme and Overlay wait under More until you pin them, and "Show me around" there starts the tour again. Drag the bar to any side of the window; a double click on its grip puts it back. The page Theme has six dark themes and six light ones, and makes one of your own out of any colour you choose. It also has twenty-four pairs of colours, one of them only grey, sixteen kinds of chrome for lines, and two colours of your own. Network, processor, memory, graphics, disk and heat can each have others. Behind everything lies one of sixteen patterns, a plain colour or a picture of your own, chosen apart for dark and light; your pictures stay in a list until you delete them. "Reset" puts all of it back. The look of the overlay is there too.

## Small, and yours

- **Small.** One program file and nothing beside it. Everything it keeps is in one folder of your own.
- **Light.** Measured on Windows: its own window without a browser inside: about 16 MB of memory in the background, 35 to 40 MB more for a new window at rest, and up to 119 MB for the window after a scan of a whole drive with every page opened. [How that was measured](how-it-works.md#memory).
- **Your history stays with you.** No account needed. What PcPiper writes down stays in its own folder.
- **Mistakes get fixed.** Unless you turn it off in the settings, PcPiper sends its own errors, at most three times a day, and once a day that it runs, with its version and the system. No folders, visited servers or names of your apps. The button in the bar sends a report of your own and shows every word of it before. [What exactly](how-it-works.md#reports).
- **Who your apps talk to.** The log shows whose address it is, and "Why this connection?" its network, host name, place, time zone, kind and whom to tell about abuse. Our server looks up the address; which app it was stays here. On from the start, with "Server details and tips" in the settings to turn it off. [What exactly](how-it-works.md#who-your-apps-talk-to).
- **A guest with a name.** No sign-in. The first page asks what PcPiper should call you, and as long as "Server details and tips" is on it sends the name once a day with numbers made from this computer's IDs, its hardware and the mode you use, so the server knows the computer again and can suggest what suits it. With it off none of that is sent.
- **It suggests, you decide.** A small card says when PcPiper could be set better for your computer: performance mode, fewer samples, less room for packets. Nothing changes until you press its button.
- **Free software,** under the GPL. Who changes it and passes it on keeps the credit to PcPiper and gives it a name of its own: [the terms](../NOTICE.md).

## Comparison

| | PcPiper | GlassWire | Task Manager |
| --- | --- | --- | --- |
| Price | Free | Free, Premium from $2.99 a month | Part of Windows |
| Source code | Open, GPL-3.0 | Closed | Closed |
| Processor, memory, graphics, disk | Yes | Yes | Yes |
| Live traffic graph with a history | Yes | Yes, 24 hours when free | No history of servers |
| How long the history goes back | As long as you want | 24 hours, unlimited with Premium | App history only |
| World map of connections | Yes | Premium | No |
| Block an app | Yes | Premium | No |
| Ask before a new app goes online | Yes | Premium | No |
| Tor, WireGuard, OpenVPN and proxies for each app | Yes | Not listed | No |
| What fills the drive, and clean up | Yes | Not listed | No |
| Blocks that stay when the program is closed | Yes, if you want | Not listed | No |
| Firewall profiles | Yes, up to five | Premium | No |
| Data limit for the computer and for each app | Yes | Data plan alerts | Metered connections in Windows settings |
| Block ads and trackers for every app | Yes | Not listed | No |
| Warning of ARP spoofing and evil twin networks | Yes | Premium | No |
| Packets, taken apart and checked for trouble | Yes | Not listed | No |
| Watching other computers | [Planned](#planned) | Yes | No |
| Installer | Yes | Yes | Part of Windows |
| Signed program | Not yet | Yes | Part of Windows |

GlassWire as listed on its [pricing](https://www.glasswire.com/pricing/) and [feature](https://www.glasswire.com/features/) pages in December 2026. Something wrong? [Tell us](https://github.com/QudsLab/PcPiper/issues).

## On Linux and macOS

The same program with the same look. What a system does not let it do yet has no page there, instead of one that does nothing.

| | Windows | Linux | macOS |
| --- | --- | --- | --- |
| Traffic of each app, map, log, history | Yes | Yes, [TCP best](how-it-works.md#on-linux) | Yes |
| Processor, memory, disks, processes | Yes | Yes | Yes |
| Graphics cards | Yes | Yes | Yes |
| Disk: folders, search, copies, clean up, speed | Yes | Yes | Yes |
| Speed test, AI access, themes, small window | Yes | Yes | Yes |
| Packets | Yes | After [one command](how-it-works.md#on-linux) | Not yet |
| Firewall, own network, VPN for each app | Yes | Not yet | Not yet |
| Tunnels with cloudflared | Yes | Yes | Yes |
| Screens and evening light, icon beside the clock | Yes | Not yet | Not yet |
| Health of a disk | Yes | Temperature only | Not yet |
| Updates | By itself | Shows the new version | Shows the new version |

### Graphics cards, processors and NPUs

PcPiper asks the system and the driver that is there; nothing has to be installed for it. What a driver does not tell is left out, and the rest works.

| | Windows | Linux | macOS |
| --- | --- | --- | --- |
| Processors of Intel, AMD and others | Load of each thread | Load of each thread, temperature | Load of each thread |
| NVIDIA | Load, memory, temperature, power, fan | Load, memory, temperature, power, fan, with NVIDIA's own driver | |
| AMD | Load, memory, temperature, and what else the driver tells | Load, memory, temperature, power, fan | Load, memory |
| Intel, also inside the processor | Load, memory, and what else the driver tells | Load; memory and temperature where the driver tells | Load, memory |
| Apple | | | Load, memory |
| NPU | Load and memory (Windows 11) | Load on Intel | Not told by macOS |

Tried on real hardware so far: an NVIDIA GeForce RTX 5060 Ti on Windows and Linux, with an Intel or AMD processor. For all others the code follows what the makers and systems describe, tested with made-up answers of their drivers. [Tell us](https://github.com/QudsLab/PcPiper/issues) what yours shows.

## Planned

**Remote monitoring:** see on the website, in your own account, whether your server or second computer is well. The website does not have it yet. The part inside PcPiper is already in the source code, so here is what it is and what it is not:

- **Off.** It works only after you sign in and turn it on with `pcpiper remote on`. No installation, no update and no server can turn it on. The window has no switch for it yet.
- **It only sends.** Nobody can control, open or change anything on your computer through it. It takes no orders.
- **Few numbers:** load, memory, disks, temperature, speed of the network, and the ten busiest apps by name. No servers your apps talk to, no packets, no files. `pcpiper remote show` prints all of it, [`remote.rs`](../native/src/remote.rs) is the whole code, and a test fails when somebody adds to it.

Not there yet: speed limits for each app, ad and tracker blocking, looking into encrypted requests, AI access from another computer, the temperature of the processor on Windows, a signed program, the missing pages on Linux and macOS, and Android. [The whole list, with a plan for each](../PCPIPER-GAPS.md).
