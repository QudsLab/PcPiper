<div align="center">

<img src="tools/logo.svg" width="116" alt="PcPiper logo">

# PcPiper

**See what every app on your computer uses, and who it talks to.**

Resource monitor, network map, firewall and per-app VPN for Windows, in one file.

[![Build](https://github.com/QudsLab/PcPiper/actions/workflows/build.yml/badge.svg)](https://github.com/QudsLab/PcPiper/actions/workflows/build.yml)
[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20and%2011-0a78d1)
![Rust](https://img.shields.io/badge/made%20with-Rust-c25a06)
[![Version](https://img.shields.io/github/v/release/QudsLab/PcPiper?include_prereleases&label=version)](https://github.com/QudsLab/PcPiper/releases)

[Pictures](#pictures) · [Comparison](#comparison) · [Start](#start) · [How it works](docs/how-it-works.md) · [Contribute](CONTRIBUTING.md)

<img src="docs/map.png" alt="The map: countries your apps talk to">

</div>

- **One file.** Install it, or run it as it is. Everything it keeps is in one folder beside it.
- **Light.** Its own window without a browser inside: about 45 to 65 MB of memory, about 100 with a drive open in Disk space.
- **Nothing is sent anywhere.** No account, no telemetry. The content of packets is never read.
- **Free software,** under the GPL.

> PcPiper is young: 0.0.1 is a development version. It works on the computers it was made on; please tell us where it does not.

## Pictures

| Traffic | From each app to each country |
| --- | --- |
| ![Traffic, live](docs/traffic.png) | ![Apps and countries as lines](docs/lines.png) |
| **System** | **VPN and proxies for chosen apps** |
| ![Processor, memory, graphics, disk and network](docs/system.png) | ![VPN page](docs/vpn.png) |
| **Firewall** | **Disk space** |
| ![Firewall](docs/firewall.png) | ![Folders and files of a drive](docs/disk.png) |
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
| How long the history goes back | 90 days | 24 hours, unlimited with Premium | App history only |
| World map of connections | Yes | Premium | No |
| Block an app | Yes | Premium | No |
| Ask before a new app goes online | Yes | Premium | No |
| Tor, WireGuard, OpenVPN and proxies for each app | Yes | Not listed | No |
| What fills the drive, and clean up | Yes | Not listed | No |
| Firewall profiles | Not yet | Premium | No |
| Warning of ARP spoofing and evil twin networks | Not yet | Premium | No |
| Watching other computers | No | Yes | No |
| Installer | Yes | Yes | Part of Windows |
| Signed program | Not yet | Yes | Part of Windows |

GlassWire as listed on its [pricing](https://www.glasswire.com/pricing/) and [feature](https://www.glasswire.com/features/) pages in December 2026. Something wrong? [Tell us](https://github.com/QudsLab/PcPiper/issues).

## What it does

- **Traffic:** a live graph of what is received and sent, from 5 minutes to a month. Pull the slider or click a moment to see the apps, servers, types and countries of that time.
- **Map:** the countries your apps talk to, live or over a period, as a dotted map or as lines from each app to each country. Every country has its flag and its own colour; a switch colours by protocol instead (HTTPS, HTTP/3, HTTP, DNS). Your own network stands there as a router. A web socket looks like HTTPS or HTTP from outside, so it is not told apart.
- **Apps:** every app with its use. One app opens its own network log, resources and processes. Each process has its last minute, command line, user, rights, parent, times, memory, open connections, and a way to end it.
- **Log:** every connection and event as a diary, with search.
- **System:** processor, memory, graphics, disk, network, temperatures, every processor thread, and the drives with their speed, volumes on the same disk together. "Who uses it" shows which apps have the memory, processor, graphics, disk or network. Click or drag on any chart, also of last week, to see which apps used the computer at that time.
- **Firewall:** a switch for every app, one button that stops all traffic, and the devices of your own network. While traffic is stopped, a red button in the title bar starts it again.
- **VPN:** profiles for Tor, WireGuard, OpenVPN, SOCKS5, SOCKS4, HTTP and HTTPS proxies. Pick a kind, press Connect, choose the apps. Several can be on together. Everything rarely needed is behind the settings button of a profile.
- **Disk space:** every folder and file of a drive as a tree with sizes, and the same as a map. Known files say what they are and carry the logo of their program, such as Docker's disk. The last scan of each drive is kept; "Scan again" makes a new one while the old one stays in view. "Largest" lists the largest files, "Clean up" removes temporary files, crash dumps, caches and the Recycle Bin.
- **Small window:** speeds, processor, memory, graphics, temperatures, on top of other windows, in the same theme. Choose what it shows; its graph has its own style, colours, height and time. With it open, the counting goes on after the big one is closed.

Not there yet: speed limits for each app, ad and tracker blocking, looking into requests, the temperature of the processor, and Linux, macOS and Android.

## Start

You need Windows 10 or 11 (64-bit). Take one of the two files from [Releases](https://github.com/QudsLab/PcPiper/releases):

- **PcPiper-0.0.1-setup.exe** installs it for you, without administrator rights. It stands in the Start menu, and Windows removes it again under Settings, Apps, Installed apps. Removing asks whether the history goes too.
- **PcPiper-0.0.1-portable.zip** needs no installing. Unpack it anywhere; to remove it, delete the folder.

The program is not signed yet, so Windows may show "Windows protected your PC". The release lists the SHA-256 of both files. Compare it before you choose "Run anyway", or build it yourself with [Rust](https://rustup.rs):

```powershell
git clone https://github.com/QudsLab/PcPiper
cd PcPiper
.\build.ps1
.\output\PcPiper.exe
```

That one file is the whole program, and its own installer when it has "setup" in its name.

Most of it works as a normal user. Windows only lets administrators see the bytes of each app, block apps and start tunnels; PcPiper asks when you first need that. [What it does with these rights](docs/how-it-works.md#administrator-rights).

**Keys:** `Ctrl+1` to `Ctrl+9` open the sections in the bar, `Ctrl+K` finds sections, apps and countries. Drag the bar to any side of the window; a double click on its grip puts it back. The palette in the title bar has twelve themes, seven pairs of colours, eight kinds of chrome for lines, and the look of the small window.

## Help

- [How it works](docs/how-it-works.md): rights, proxies, where each number comes from, what is kept
- [Contributing](CONTRIBUTING.md) and [how it should look](DESIGN.md)
- [Report a security problem](SECURITY.md)
- [Changes](CHANGELOG.md)

## License

[GPL-3.0](LICENSE). Fonts and pictures by others: [THIRD-PARTY.md](THIRD-PARTY.md).
