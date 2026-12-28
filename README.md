<div align="center">

<a href="https://pcpiper.qudslab.com"><img src="docs/pcpiper.gif" width="100%" alt="PcPiper. See what every app on your computer uses, and who it talks to."></a>

<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/github/v/release/QudsLab/PcPiper?include_prereleases&label=version&color=2ed991" alt="Version"></a>
<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/badge/Windows%20%C2%B7%20Linux%20%C2%B7%20macOS-1b221f" alt="Windows, Linux, macOS"></a>
<a href="https://pcpiper.qudslab.com"><img src="https://img.shields.io/badge/free-GPL--3.0-1b221f" alt="Free, GPL-3.0"></a>

**[Website](https://pcpiper.qudslab.com) · [Download](https://github.com/QudsLab/PcPiper/releases) · [Everything it does](docs/features.md) · [How it works](docs/how-it-works.md)**

</div>

Your computer talks to a dozen countries before breakfast. Which app was it? Why? And what else is it doing in there?

PcPiper is a task manager, a network map, a firewall and a VPN switch for each app. One small program, made in Rust, with no browser inside.

<a href="https://pcpiper.qudslab.com"><img src="docs/tour.gif" width="100%" alt="PcPiper at work: the map, traffic, a speed test, packets and the VPN page"></a>

| You ask | It answers |
| --- | --- |
| **Who is online right now?** | A live map and graph of every app, server and country, and a history as long as you want |
| **What made it slow at 3 o'clock?** | Click that moment: processor, memory, graphics, disk and network, app by app |
| **Why does this app talk to that server?** | The name it asked for, who owns the address, and the packets themselves in plain words |
| **Can I stop it?** | One switch for each app, one red button for everything |
| **Can only my browser use Tor?** | Yes. Tor, WireGuard, OpenVPN or a proxy, for the apps you choose |
| **Where did my disk go?** | The whole drive as a map, copies found, junk cleaned |
| **Is my internet slow, or is it me?** | Three speed tests in one, with average, peak, ping and lost packets |

It needs about 16 MB of memory in the background. It needs no account. What it writes down stays on your computer; [what can be sent, and when](docs/how-it-works.md#reports), is behind ticks of your own.

## Get it

| System | File |
| --- | --- |
| **Windows** 10, 11 | [`PcPiper-…-setup.exe`](https://github.com/QudsLab/PcPiper/releases), also for ARM |
| **Linux** | [`.deb` or `.rpm`](https://github.com/QudsLab/PcPiper/releases), x64 and ARM |
| **macOS** 11 and newer | [`.dmg`](https://github.com/QudsLab/PcPiper/releases), Apple chip and Intel |

**0.0.2, the version on this page, is not released yet.** Releases has 0.0.1, for Windows only. The newest build for every system lies in the last green run under [Actions](https://github.com/QudsLab/PcPiper/actions/workflows/build.yml?query=is%3Asuccess), for those signed in to GitHub, or [build it yourself](docs/install.md).

It is young and not signed yet, so Windows and macOS warn you: [what to do then](docs/install.md). The firewall and the VPN are only on Windows so far, and [these pages are where](docs/features.md#on-linux-and-macos). Next to come: [the open list](PCPIPER-GAPS.md).

<div align="center">

[Compared with GlassWire and Task Manager](docs/features.md#comparison) · [Changes](CHANGELOG.md) · [Contribute](CONTRIBUTING.md) · [Security](SECURITY.md) · [GPL-3.0](LICENSE) · [Parts by others](THIRD-PARTY.md)

</div>
