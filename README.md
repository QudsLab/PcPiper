<div align="center">

<a href="https://pcpiper.qudslab.com"><img src="docs/logo.webp" width="180" alt="The PcPiper mushroom looks left, then right"></a>

# PcPiper

**See what every app on your computer uses, and who it talks to.**

<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/github/v/release/QudsLab/PcPiper?include_prereleases&label=version&color=1fae74&labelColor=1b221f" alt="Version"></a>
<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/github/actions/workflow/status/QudsLab/PcPiper/build.yml?branch=main&label=build&logo=githubactions&logoColor=white&labelColor=1b221f" alt="Build"></a>
<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/github/downloads/QudsLab/PcPiper/total?label=downloads&color=1fae74&labelColor=1b221f" alt="Downloads"></a>
<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/github/stars/QudsLab/PcPiper?label=stars&logo=github&color=1fae74&labelColor=1b221f" alt="Stars"></a>
<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/badge/free-GPL--3.0-1fae74?labelColor=1b221f" alt="Free, GPL-3.0"></a>

<a href="https://github.com/QudsLab/PcPiper/tree/badges"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FQudsLab%2FPcPiper%2Fbadges%2Fvirustotal.json" alt="VirusTotal, all files of the release"></a>
<a href="https://scorecard.dev/viewer/?uri=github.com/QudsLab/PcPiper"><img src="https://api.scorecard.dev/projects/github.com/QudsLab/PcPiper/badge" alt="OpenSSF Scorecard"></a>
  <a href="https://www.bestpractices.dev/projects/19049"><img src="https://www.bestpractices.dev/projects/19049/badge" alt="OpenSSF Best Practices"></a>
<a href="https://github.com/QudsLab/PcPiper/actions/workflows/codeql.yml"><img src="https://github.com/QudsLab/PcPiper/actions/workflows/codeql.yml/badge.svg?branch=main" alt="CodeQL"></a>
<a href="https://github.com/QudsLab/PcPiper/attestations"><img src="https://img.shields.io/badge/build-signed%20by%20GitHub-1fae74?logo=githubactions&logoColor=white&labelColor=1b221f" alt="Every package says which build made it"></a>

<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/badge/Windows-10%20%C2%B7%2011-1b221f?logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0iI2ZmZiI%2BPHBhdGggZD0iTTIgM2g5LjUwMHY5SDJ6TTEyLjUwMCAzSDIydjloLTkuNTAwek0yIDEzaDkuNTAwdjlIMnpNMTIuNTAwIDEzSDIydjloLTkuNTAweiIvPjwvc3ZnPg%3D%3D&labelColor=1b221f" alt="Windows 10 and 11"></a>
<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/badge/Linux-x64%20%C2%B7%20ARM-1b221f?logo=linux&logoColor=white&labelColor=1b221f" alt="Linux, x64 and ARM"></a>
<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/badge/macOS-11%2B-1b221f?logo=apple&logoColor=white&labelColor=1b221f" alt="macOS 11 and newer"></a>
<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/badge/made%20in-Rust-1b221f?logo=rust&logoColor=white&labelColor=1b221f" alt="Made in Rust"></a>
<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/badge/history%20in-SQLite-1b221f?logo=sqlite&logoColor=white&labelColor=1b221f" alt="History in SQLite"></a>

**[Website](https://pcpiper.qudslab.com) · [Download](https://github.com/QudsLab/PcPiper/releases) · [Everything it does](docs/features.md) · [How it works](docs/how-it-works.md)**

</div>

Your computer talks to a dozen countries before breakfast. Which app was it? Why? And what else is it doing in there?

PcPiper is a task manager, a network map, a firewall and a VPN switch for each app. One small program, made in Rust, with no browser inside.

https://github.com/user-attachments/assets/96ac62a5-440d-4b49-8a09-91e73f02d297

<sub>[The film in full quality](https://github.com/QudsLab/PcPiper/raw/main/brand/pcpiper-promo.mp4), 17.5 MB</sub>

| | You ask | It answers |
| :---: | --- | --- |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/map.svg" width="22" height="22" alt=""></a> | **Who is online right now?** | A live map and graph of every app, server and country, and a history as long as you want |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/traffic.svg" width="22" height="22" alt=""></a> | **What made it slow at 3 o'clock?** | Click that moment: processor, memory, graphics, disk and network, app by app |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/packets.svg" width="22" height="22" alt=""></a> | **Why does this app talk to that server?** | The name it asked for, who owns the address, and the packets themselves in plain words, with the files and answer times in them |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/firewall.svg" width="22" height="22" alt=""></a> | **Can I stop it?** | One switch for each app, one red button for everything |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/vpn.svg" width="22" height="22" alt=""></a> | **Can only my browser use Tor?** | Yes. Tor, WireGuard, OpenVPN or a proxy, for the apps you choose |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/tunnel.svg" width="22" height="22" alt=""></a> | **Can a friend see the website on my PC?** | Yes. A tunnel gives it an address in seconds, and shows who opened it |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/disk.svg" width="22" height="22" alt=""></a> | **Where did my disk go?** | The whole drive as a map, copies found, junk cleaned |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/speed.svg" width="22" height="22" alt=""></a> | **Is my internet slow, or is it me?** | Three speed tests in one, with average, peak, ping and lost packets |

## Small, and yours

| | |
| :---: | --- |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/small.svg" width="22" height="22" alt=""></a> | **About 16 MB** of memory in the background |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/program.svg" width="22" height="22" alt=""></a> | **One small program,** no browser inside |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/record.svg" width="22" height="22" alt=""></a> | **Your history stays with you,** as long as you want |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/lock.svg" width="22" height="22" alt=""></a> | **No account needed.** Your files are never sent |
| <a href="https://pcpiper.qudslab.com"><img src="docs/icons/ai.svg" width="22" height="22" alt=""></a> | **AI tools can ask it,** over MCP, when you turn that on |

What it writes down stays on your computer; [what can be sent, and when](docs/how-it-works.md#reports), has its switches in the settings.

## Get it

| System | Intel, AMD | ARM, Apple chip |
| --- | --- | --- |
| **Windows** 10, 11 | [`PcPiper-win-0.0.7-x64.exe`](https://github.com/QudsLab/PcPiper/releases/download/v0.0.7/PcPiper-win-0.0.7-x64.exe)<br>[![VirusTotal](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FQudsLab%2FPcPiper%2Fbadges%2Fvirustotal-win-x64-exe.json)](https://www.virustotal.com/gui/file/82af4404dd0ef370f0c07cd75726ee301607564bb92a615cb8028ae657653125) | [`PcPiper-win-0.0.7-arm64.exe`](https://github.com/QudsLab/PcPiper/releases/download/v0.0.7/PcPiper-win-0.0.7-arm64.exe)<br>[![VirusTotal](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FQudsLab%2FPcPiper%2Fbadges%2Fvirustotal-win-arm64-exe.json)](https://www.virustotal.com/gui/file/9040c83bf68bc85eade7aca1277d088e2df5908dd0a335c16204246ffaa305e6) |
| **macOS** 11 and newer | [`PcPiper-mac-0.0.7-x64.dmg`](https://github.com/QudsLab/PcPiper/releases/download/v0.0.7/PcPiper-mac-0.0.7-x64.dmg)<br>[![VirusTotal](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FQudsLab%2FPcPiper%2Fbadges%2Fvirustotal-mac-x64-dmg.json)](https://www.virustotal.com/gui/file/c1068bfcd9309b963da7c686e1f82f6738710785965be20f903183caaede1720) | [`PcPiper-mac-0.0.7-arm64.dmg`](https://github.com/QudsLab/PcPiper/releases/download/v0.0.7/PcPiper-mac-0.0.7-arm64.dmg)<br>[![VirusTotal](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FQudsLab%2FPcPiper%2Fbadges%2Fvirustotal-mac-arm64-dmg.json)](https://www.virustotal.com/gui/file/d054b25d9e8bfdd732dff9a2d11f2bc5aca60138a8f36599bdeaeaa27c6d6786) |
| **Debian, Ubuntu, Mint** | [`PcPiper-linux-0.0.7-x64.deb`](https://github.com/QudsLab/PcPiper/releases/download/v0.0.7/PcPiper-linux-0.0.7-x64.deb)<br>[![VirusTotal](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FQudsLab%2FPcPiper%2Fbadges%2Fvirustotal-linux-x64-deb.json)](https://www.virustotal.com/gui/file/e44b572929df66d53b4fafab6fe96bf404b3767a2b8d4e4537fcc13a7ac3e645) | [`PcPiper-linux-0.0.7-arm64.deb`](https://github.com/QudsLab/PcPiper/releases/download/v0.0.7/PcPiper-linux-0.0.7-arm64.deb)<br>[![VirusTotal](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FQudsLab%2FPcPiper%2Fbadges%2Fvirustotal-linux-arm64-deb.json)](https://www.virustotal.com/gui/file/1e1dff45b072682c531709452f673c68b20f4ba5624a161b243cc2fab8c36a11) |
| **Fedora, openSUSE** | [`PcPiper-linux-0.0.7-x64.rpm`](https://github.com/QudsLab/PcPiper/releases/download/v0.0.7/PcPiper-linux-0.0.7-x64.rpm)<br>[![VirusTotal](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FQudsLab%2FPcPiper%2Fbadges%2Fvirustotal-linux-x64-rpm.json)](https://www.virustotal.com/gui/file/7d3bb3d83ab934736222254420aa62263adafb38ab4f8c0ea71ec7187e81c2d4) | [`PcPiper-linux-0.0.7-arm64.rpm`](https://github.com/QudsLab/PcPiper/releases/download/v0.0.7/PcPiper-linux-0.0.7-arm64.rpm)<br>[![VirusTotal](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FQudsLab%2FPcPiper%2Fbadges%2Fvirustotal-linux-arm64-rpm.json)](https://www.virustotal.com/gui/file/a956d33b2e3b4248e0b184d8ca9e727af5ad8cdcdf1fb394b71edbbc56c82918) |

On Windows it keeps itself up to date after that.

About 70 antivirus programs look at every file, and [the list](https://github.com/QudsLab/PcPiper/tree/badges) shows what they say, a false alarm too. [Check a file yourself](docs/install.md#check-the-file). Every file is under [Releases](https://github.com/QudsLab/PcPiper/releases), with its SHA-256. Or [build it yourself](docs/install.md).

It is young and not signed yet, so Windows and macOS warn you: [what to do then](docs/install.md). The firewall and the VPN are only on Windows so far, and [these pages are where](docs/features.md#on-linux-and-macos). Next to come: [the open list](PCPIPER-GAPS.md).

<div align="center">

[Compared with GlassWire and Task Manager](docs/features.md#comparison) · [Changes](CHANGELOG.md) · [Contribute](CONTRIBUTING.md) · [Security](SECURITY.md) · [GPL-3.0](LICENSE) · [The name PcPiper](NOTICE.md) · [Parts by others](THIRD-PARTY.md)

</div>
