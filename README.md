<div align="center">

<img src="docs/logo.webp" width="116" alt="The logo of PcPiper, a mushroom that jumps">

# PcPiper

**See what every app on your computer uses, and who it talks to.**

Resource monitor and network map for Windows, Linux and macOS. On Windows also a firewall and a VPN for each app.

[![Build](https://github.com/QudsLab/PcPiper/actions/workflows/build.yml/badge.svg)](https://github.com/QudsLab/PcPiper/actions/workflows/build.yml)
[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20and%2011-0a78d1)
![Linux](https://img.shields.io/badge/Linux-deb%20and%20rpm-2b8a3e)
![macOS 11 and newer](https://img.shields.io/badge/macOS-11%20and%20newer-555555)
![Rust](https://img.shields.io/badge/made%20with-Rust-c25a06)
[![Version](https://img.shields.io/github/v/release/QudsLab/PcPiper?include_prereleases&label=version)](https://github.com/QudsLab/PcPiper/releases)

[Pictures](#pictures) · [Comparison](#comparison) · [Still missing](PCPIPER-GAPS.md) · [Start](#start) · [How it works](docs/how-it-works.md) · [Contribute](CONTRIBUTING.md)

<img src="docs/map.png" alt="The map: countries your apps talk to">

</div>

- **Small.** One program file and nothing beside it. Everything it keeps is in one folder of your own.
- **Light.** Measured on Windows: its own window without a browser inside: about 16 MB of memory in the background, 35 to 40 MB more for a new window at rest, and up to 119 MB for the window after a scan of a whole drive with every page opened. [How that was measured](docs/how-it-works.md#memory).
- **Your history stays with you.** No account needed. What PcPiper writes down stays in its own folder.
- **Mistakes are sent only if you allow it.** Two ticks in the installer and in the settings, one for each: PcPiper sends its own errors, at most three times a day, and once a day that it runs, with its version and the system. No folders, visited servers or names of your apps. The button in the bar sends a report of your own and shows every word of it before. [What exactly](docs/how-it-works.md#reports).
- **A guest with a name.** No sign-in. If you choose a name, or a random one, PcPiper sends it once a day with numbers made from this computer's IDs, its hardware and the mode you use, so the server knows the computer again and can suggest what suits it. Each part has its own tick, and without a name none of that is sent. The window shows every word of it.
- **It suggests, you decide.** A small card says when PcPiper could be set better for your computer: performance mode, fewer samples, less room for packets. Nothing changes until you press its button.
- **Free software,** under the GPL.

> PcPiper is young, and its Linux and macOS versions are new in 0.0.2. They have [fewer pages](#on-linux-and-macos) than Windows. Please tell us where something does not work.

## Pictures

| Traffic | From each app to each country |
| --- | --- |
| ![Traffic, live](docs/traffic.png) | ![Apps and countries as lines](docs/lines.png) |
| **System** | **VPN and proxies for chosen apps** |
| ![Processor, memory, graphics, disk and network](docs/system.png) | ![VPN page](docs/vpn.png) |
| **Firewall** | **Disk** |
| ![Firewall](docs/firewall.png) | ![Folders and files of a drive](docs/disk.png) |
| **Speed test at three places** | **Every connection, written down** |
| ![Download, upload and delay of three places](docs/speed.png) | ![The log](docs/log.png) |
| **Packets, kept and readable** | **Each screen, as far as it takes orders** |
| ![Packets of the last half hour](docs/packets.png) | ![Brightness and colours of each screen](docs/screens.png) |
| **Twelve themes, eight kinds of chrome for the lines** | **Light, too** |
| ![The panel for themes and colours](docs/looks.png) | ![Traffic in a light theme](docs/light.png) |

The real program with example data. The small window stays on top of others:

<img src="docs/small.png" width="250" alt="Small window">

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
| Traffic of each app, map, log, history | Yes | Yes, [TCP best](docs/how-it-works.md#on-linux) | Yes |
| Processor, memory, disks, processes | Yes | Yes | Yes |
| Graphics cards | Yes | Yes | Yes |
| Disk: folders, search, copies, clean up, speed | Yes | Yes | Yes |
| Speed test, AI access, themes, small window | Yes | Yes | Yes |
| Packets | Yes | After [one command](docs/how-it-works.md#on-linux) | Not yet |
| Firewall, own network, VPN for each app | Yes | Not yet | Not yet |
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

## Features at a glance

| | |
| --- | --- |
| **Watch** | Live and past traffic by app, server, protocol and country; world map; processor, memory, graphics, disk, temperatures; who used it at any moment; time each app was open |
| **Look inside** | Packets of each app over IPv4 and IPv6, live or kept for up to a year; filters, every field and byte, whole conversations, a check for what went wrong, pcap and pcapng files; why an app talks to a server, and who owns its address |
| **Control** | Block apps, also while PcPiper is closed; firewall profiles; a warning when your router or Wi-Fi may be a fake; stop all traffic with one button, end processes, Tor, WireGuard, OpenVPN, proxies or a VPN you already have for chosen apps, and only for chosen servers |
| **Look after** | What fills a drive, search, files that are there twice, clean up, disk health and speed; speed test at three places with ping, jitter and lost packets; brightness and colours of each screen, warmer light in the evening, sliders beside the clock |
| **Keep** | A history as long as you want in one SQLite file of your own, tables and drive scans as CSV, packets as pcap |
| **Connect** | Local API and MCP for AI tools, off until you turn them on; sign-in on the website, never needed (the website is not open yet) |
| **Yours** | Twelve themes, chrome lines, own colours for each kind of graph, sixteen backgrounds, a plain colour or your own pictures, movable bar, small window on top, updates by itself |

## What it does

- **Traffic:** a live graph of what is received and sent, from 5 minutes to a month. Pull the slider or click a moment to see the apps, servers, types and countries of that time.
- **Map:** the countries your apps talk to, live or over a period, as a dotted map or as lines from each app to each country. Every country has its flag and its own colour; a switch colours by protocol instead, in shades of green (HTTPS, HTTP/3, HTTP, DNS). Your own network stands there as a router. Your place comes from Windows; choose another one, or press "Hide me" and it is gone. A web socket looks like HTTPS or HTTP from outside, so it is not told apart.
- **Apps:** every app with its use. One app opens its own network log, resources and processes. Each process has its last minute, command line, user, rights, parent, times, memory, open connections, and a way to end it. How long an app was open in front and in the background is counted too. The usage map shows all apps by size, and what is not used; a click on "smaller apps" opens them on a map of their own.
- **Log:** every connection and event as a diary, with search. "Why this connection?" tells which app asked for which name, who owns the address and where it stands, and administrators can watch its packets.
- **System:** everything on one page, or one part by itself: processor, memory, graphics, disk, network, temperatures, every processor thread, and the drives with their speed, volumes on the same disk together. "Who uses it" shows which apps have the memory, processor, graphics, disk or network. Every chart can be paused, zoomed with the wheel and saved as a table, and shows lines, bars or dots as you like. Click or drag on any chart, also of last week, to see which apps used the computer at that time.
- **Firewall:** a switch for every app, sorted into daily, games, work, system and advanced, also for programs you add yourself, one button that stops all traffic, and the devices of your own network. "Keep blocking without PcPiper" lets blocks stay when it is closed. Up to five profiles, such as Home and Café, each with its own blocked apps. It warns when another device answers as your router (ARP spoofing) and, if you turn it on, when your Wi-Fi may have a copy (evil twin). While traffic is stopped, a red button in the title bar starts it again.
- **VPN:** profiles for Tor, WireGuard, OpenVPN, SOCKS5, SOCKS4, HTTP and HTTPS proxies, and "VPN on this PC", which leads chosen apps through a VPN that its own program has connected. Pick a kind, press Connect, choose the apps; they are sorted into daily, games, work, system and advanced. Several can be on together. Everything rarely needed is behind the settings button of a profile. A profile can count for certain servers only, by address, network or name. It says which chosen apps go around Tor, and can stop them. "Free servers", with an account, looks for some that work now, to connect or only to save; strangers run those servers, so do not trust them with anything private.
- **Disk:** every folder and file of a drive as a tree with sizes, and the same as a map. Known files say what they are and carry the logo of their program, such as Docker's disk. The last scan of each drive is kept; "Scan again" makes a new one while the old one stays in view. A search looks through the whole scan, and "Export" saves it as CSV. "Large" lists the largest files, "Copies" finds files that are there twice, by what is in them, and deletes nothing. "Clean" removes temporary files, crash dumps, caches and the Recycle Bin. "Health" shows what the disk writes down about itself, such as the life that is left, hours, bytes written and bad places, and measures how fast it reads and writes, with 256 MB, 1 GB or 4 GB of random data or zeros.
- **Packets:** every packet as it passes, in plain words, for administrators. Turn on "Keep packets" and those of the last 30 minutes stay on this computer, or as long as you want, up to a year. You choose how much room they may take, 1 to 500 GB, and keeping only their beginnings makes them last much longer. Look through them by app, server, kind, conversation, time, readable or encrypted, or with a filter such as `app:chrome port:443 not dns`. A packet opens beside the list with every field and its bytes, and with the whole conversation. "Check" finds what was lost, broken off, slow, not answered, or could be read by others. Files of Wireshark, tcpdump and routers (pcap, pcapng) open here too, and yours can be saved as pcap. It understands Ethernet to TLS hello, IPv4 and IPv6, DNS, HTTP, HTTP/2, QUIC with the name of its server, DHCP, mDNS, SSDP, NTP, SMB, NetBIOS and SSH, not the hundreds of protocols Wireshark knows. What is encrypted stays unread.
- **Screens:** brightness, contrast, colours, sharpness, loudspeaker, preset and input of each screen, as far as it takes them. "Evening light" makes all of them warmer when the sun goes down in your country, or at your own hours. With "Stay beside the clock", an icon there has a slider for each screen. Warmth and "darker than the screen can" work on every one. The screen needs DDC/CI for the others; most have it.
- **Speed test:** Cloudflare, Speedtest and Fast, one after another or only one of them. The average is your speed. It also tells ping, jitter, lost packets, the ping while the line is full, how even the speed is, and what the line is good enough for. It shows average and peak of all three, in Mbit/s or MB/s. Every test is written down under "Past tests", and if you tick it also on our server, without an account. It runs only when you press Start, and uses up to 2 GB for each place on a fast line.
- **AI access:** lets AI tools on this computer ask for the numbers, over MCP or a plain local API with a key. Off until you turn it on. Who your apps talk to, with kept packets, is a switch of its own, and so is whether AI tools may change something: block an app, keep packets, performance mode and samples. They can not delete anything or end a program.
- **Account:** not needed for anything about this computer. Without one you are a guest; only the free servers are missing. Our server hears from a guest only what you allowed, [listed here](docs/how-it-works.md#reports). You sign in on the website, which opens PcPiper by itself. With one, the list of free servers comes ready from the website.
- **Updates:** PcPiper looks at the releases here now and then. A button at the top shows a new version, says what is better, fetches and installs it; Windows asks you to allow it. The file has to match its published SHA-256, and your history and settings stay. A version with a known problem replaces itself on Windows without being asked, [like this](docs/how-it-works.md#updates).
- **Small window:** speeds, processor, memory, graphics, temperatures, on top of other windows, in the same theme. Choose what it shows; its graph has its own style, colours, height and time. It can also name the busiest app; a click opens that app. It can stay open when the big one is closed.

## Planned

**Remote monitoring:** see on the website, in your own account, whether your server or second computer is well. The website does not have it yet. The part inside PcPiper is already in the source code, so here is what it is and what it is not:

- **Off.** It works only after you sign in and turn it on with `pcpiper remote on`. No installation, no update and no server can turn it on. The window has no switch for it yet.
- **It only sends.** Nobody can control, open or change anything on your computer through it. It takes no orders.
- **Few numbers:** load, memory, disks, temperature, speed of the network, and the ten busiest apps by name. No servers your apps talk to, no packets, no files. `pcpiper remote show` prints all of it, [`remote.rs`](native/src/remote.rs) is the whole code, and a test fails when somebody adds to it.

Not there yet: speed limits for each app, ad and tracker blocking, looking into encrypted requests, AI access from another computer, the temperature of the processor on Windows, a signed program, the missing pages on Linux and macOS, and Android. [The whole list, with a plan for each](PCPIPER-GAPS.md).

## Start

Take the newest file for your computer from [Releases](https://github.com/QudsLab/PcPiper/releases). All are 64-bit.

| Computer | File |
| --- | --- |
| Windows 10 and 11, Intel or AMD | `PcPiper-…-setup.exe` |
| Windows 11 on ARM | `PcPiper-…-arm64-setup.exe` |
| Debian 12, Ubuntu 22.04, Mint 21 and newer | `PcPiper-…-linux-x64.deb`, on ARM `…-arm64.deb` |
| Fedora, openSUSE and others with RPM | `PcPiper-…-linux-x64.rpm`, on ARM `…-arm64.rpm` |
| Mac with Apple chip, macOS 11 and newer | `PcPiper-…-macos-arm64.dmg` |
| Mac with Intel processor, macOS 11 and newer | `PcPiper-…-macos-x64.dmg` |

### Linux

```bash
sudo apt install ./PcPiper-0.0.2-linux-x64.deb      # Debian, Ubuntu, Mint
sudo dnf install ./PcPiper-0.0.2-linux-x64.rpm      # Fedora
```

It is then among your programs, and `pcpiper` opens it too. On a computer without a screen, `pcpiper headless` counts and keeps the history without a window; `systemctl --user enable --now pcpiper` does that at every start. [More](docs/how-it-works.md#without-a-window). It needs no administrator rights to run. A newer package goes over the old one; `sudo apt remove pcpiper` takes it away and leaves your history in `~/.local/share/PcPiper`.

### macOS

Open the file and pull PcPiper into Applications. The program is not signed with an Apple account yet, so macOS stops it the first time: open System Settings, Privacy & Security, and press "Open Anyway" at the bottom. Your history is in `~/Library/Application Support/PcPiper`.

### Windows

Open the setup file. It asks whether PcPiper may run in the background and start with Windows. Then Windows asks once for administrator access, and PcPiper opens. It does not ask again until an update or its removal. If you refused, a button in the title bar stays until PcPiper has the access.

A newer installer updates what is there, and PcPiper can also update itself. Windows removes it under Settings, Apps, Installed apps; you choose whether the history goes too. The history of a 0.0.1 comes along when it was installed.

The program is not signed yet, so Windows may show "Windows protected your PC". The release lists the SHA-256 of the file. Compare it before you choose "Run anyway", or build it yourself with [Rust](https://rustup.rs):

```powershell
git clone https://github.com/QudsLab/PcPiper
cd PcPiper
.\build.ps1
```

The installer is then in `output`. That one file is the installer and the whole program. On Linux it is `packaging/linux/build.sh`, on macOS `packaging/macos/build.sh`.

Windows only lets administrators see the bytes of each app, block apps and start tunnels, so one part of PcPiper has these rights and no window. Settings, General turns off its work in the background and its start with Windows. [What it does with these rights](docs/how-it-works.md#administrator-rights).

**Keys:** `Ctrl+1` to `Ctrl+9` open the sections in the bar, `Ctrl+K` finds sections, apps and countries. Drag the bar to any side of the window; a double click on its grip puts it back. The palette in the title bar has twelve themes, seven pairs of colours, eight kinds of chrome for lines, and two colours of your own. Network, processor, memory, graphics, disk and heat can each have others. Behind everything lies one of sixteen patterns, a plain colour or a picture of your own, chosen apart for dark and light; your pictures stay in a list until you delete them. "Reset" puts all of it back. The look of the small window is there too.

## Help

- [How it works](docs/how-it-works.md): rights, proxies, where each number comes from, what is kept
- [Contributing](CONTRIBUTING.md) and [how it should look](DESIGN.md)
- [Report a security problem](SECURITY.md)
- [Changes](CHANGELOG.md)

## License

[GPL-3.0](LICENSE). Fonts and pictures by others: [THIRD-PARTY.md](THIRD-PARTY.md).
