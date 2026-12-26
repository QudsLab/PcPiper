<div align="center">

<img src="tools/logo.svg" width="116" alt="PcPiper logo">

# PcPiper

**See what every app on your computer uses, and who it talks to.**

Resource monitor, network map, firewall and per-app VPN for Windows, in one file.

[![Build](https://github.com/QudsLab/PcPiper/actions/workflows/build.yml/badge.svg)](https://github.com/QudsLab/PcPiper/actions/workflows/build.yml)
[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20and%2011-0a78d1)
![Rust](https://img.shields.io/badge/made%20with-Rust-c25a06)
[![Version](https://img.shields.io/github/v/tag/QudsLab/PcPiper?label=version)](CHANGELOG.md)

[Pictures](#pictures) · [Comparison](#comparison) · [Start](#start) · [How it works](docs/how-it-works.md) · [Contribute](CONTRIBUTING.md)

<img src="docs/map.png" alt="The map: countries your apps talk to">

</div>

- **One file, nothing to install.** Everything it keeps is in one folder beside it.
- **Nothing is sent anywhere.** No account, no telemetry. The content of packets is never read.
- **Free software,** under the GPL.

> PcPiper is young (0.1). It works on the computers it was made on; please tell us where it does not.

## Pictures

| Traffic | From each app to each country |
| --- | --- |
| ![Traffic, live](docs/traffic.png) | ![Apps and countries as lines](docs/lines.png) |
| **System** | **VPN and proxies for chosen apps** |
| ![Processor, memory, graphics, disk and network](docs/system.png) | ![VPN page](docs/vpn.png) |
| **Firewall** | **Light theme** |
| ![Firewall](docs/firewall.png) | ![Traffic in the light theme](docs/light.png) |

Real pictures from a real computer; private apps and its place are left out. The small window stays on top of others:

<img src="docs/small.png" width="250" alt="Small window">

## Comparison

| | PcPiper | GlassWire | Task Manager |
| --- | --- | --- | --- |
| Price | Free | Free, Premium from $2.99 a month | Part of Windows |
| Source code | Open, GPL-3.0 | Closed | Closed |
| Processor, memory, graphics, disk | Yes | Yes | Yes |
| Live traffic graph with a history | Yes | Yes, 24 hours when free | No history of servers |
| How long the history goes back | 90 days | 24 hours, unlimited with Premium | App history only |
| World map of connections | Yes | Premium | No |
| Block an app | Yes | Premium | No |
| Ask before a new app goes online | Yes | Premium | No |
| Tor, WireGuard, OpenVPN and proxies for each app | Yes | Not listed | No |
| What fills the drive, and clean up | Yes | Not listed | No |
| Firewall profiles | Not yet | Premium | No |
| Warning of ARP spoofing and evil twin networks | Not yet | Premium | No |
| Watching other computers | No | Yes | No |
| Installer and signed program | Not yet | Yes | Part of Windows |

GlassWire as listed on its [pricing](https://www.glasswire.com/pricing/) and [feature](https://www.glasswire.com/features/) pages in December 2026. Something wrong? [Tell us](https://github.com/QudsLab/PcPiper/issues).

## What it does

- **Traffic:** a live graph, received above and sent below, from 5 minutes to a month. Pull the slider or click a moment to see the apps, servers, types and countries of that time.
- **Map:** the countries your apps talk to, live or over a period, as a dotted map or as lines from each app to each country. Every country has its flag and its own colour; a switch colours by protocol instead (HTTPS, HTTP/3, HTTP, DNS). Your own network stands there as a router. A web socket looks like HTTPS or HTTP from outside, so it is not told apart.
- **Apps:** every app with its use. One app opens its own network log, resources and processes. Each process has its last minute, command line, user, rights, parent, times, memory, open connections, and a way to end it.
- **Log:** every connection and event as a diary, with search.
- **System:** processor, memory, graphics, disk, network, temperatures, every processor thread, and the drives with their speed, volumes on the same disk together. "Who uses it" shows which apps have the memory, processor, graphics, disk or network. Click or drag on any chart, also of last week, to see which apps used the computer at that time.
- **Firewall:** a switch for every app, one button that stops all traffic, and the devices of your own network. While traffic is stopped, a red button in the title bar starts it again.
- **VPN:** profiles for Tor, WireGuard, OpenVPN, SOCKS5, SOCKS4, HTTP and HTTPS proxies. Pick a kind, press Connect, choose the apps. Several can be on together. Everything rarely needed is behind the settings button of a profile.
- **Disk space:** every folder and file of a drive as a tree with sizes, and the same as a map. Known files say what they are and carry the logo of their program, such as Docker's disk. The last scan of each drive is kept; "Scan again" makes a new one while the old one stays in view. "Largest" lists the largest files, "Clean up" removes temporary files, crash dumps, caches and the Recycle Bin.
- **Small window:** speeds, processor, memory, graphics, temperatures, on top of other windows, in the same theme. Choose what it shows; its graph has its own style, colours, height and time. With it open, the counting goes on after the big one is closed.

Not there yet: speed limits for each app, ad and tracker blocking, looking into requests, the temperature of the processor, an installer, and Linux, macOS and Android.

## Start

You need Windows 10 or 11 (64-bit) and [Rust](https://rustup.rs).

```powershell
git clone https://github.com/QudsLab/PcPiper
cd PcPiper
.\build.ps1
.\output\whoisthere.exe
```

That one file is the whole program (its file is still called `whoisthere.exe`, the first name of PcPiper). To remove it, delete the folder.

Most of it works as a normal user. Windows only lets administrators see the bytes of each app, block apps and start tunnels; PcPiper asks when you first need that. [What it does with these rights](docs/how-it-works.md#administrator-rights).

**Keys:** `Ctrl+1` to `Ctrl+9` open the sections in the bar, `Ctrl+K` finds sections, apps and countries. Drag the bar to any side of the window; a double click on its grip puts it back. The palette in the title bar has four themes, seven pairs of colours and the look of the small window.

## Help

- [How it works](docs/how-it-works.md): rights, proxies, where each number comes from, what is kept
- [Contributing](CONTRIBUTING.md) and [how it should look](DESIGN.md)
- [Report a security problem](SECURITY.md)
- [Changes](CHANGELOG.md)

## License

[GPL-3.0](LICENSE). Fonts and pictures by others: [THIRD-PARTY.md](THIRD-PARTY.md).
