# PcPiper

Shows what every app on this computer uses, and who it talks to. Windows 10 and 11, 64-bit.

## What it does now

- **Traffic:** a live graph, received above and sent below, from 5 minutes to a month. Pull the slider or click a moment to see the apps, servers, types and countries of that time.
- **Map:** the countries your apps talk to, live or over a period, as a dotted map or as lines from each app to each country. Every country has its flag and its own colour; a switch colours by protocol instead (HTTPS, HTTP/3, HTTP, DNS). Your own network stands there as a router. A web socket looks like HTTPS or HTTP from outside, so it is not told apart.
- **Apps:** every app with its use. One app opens its own network log, resources and processes. Each process has its last minute, command line, user, rights, parent, times, memory, open connections, and a way to end it.
- **Log:** every connection and event as a diary, with search.
- **System:** processor, memory, graphics, disk, network, temperatures, every processor thread, and the drives with their speed, volumes on the same disk together. "Who uses it" shows which apps have the memory, processor, graphics, disk or network. Click or drag on any chart, also of last week, to see which apps used the computer at that time.
- **Firewall:** a switch for every app, one button that stops all traffic, and the devices of your own network. While traffic is stopped, a red button in the title bar starts it again.
- **VPN:** profiles for Tor, WireGuard, OpenVPN, SOCKS5, SOCKS4, HTTP and HTTPS proxies. Pick a kind, press Connect, choose the apps. Several can be on together. Everything rarely needed is behind the settings button of a profile.
- **Disk space:** every folder and file of a drive as a tree with sizes, and the same as a map. Known files say what they are and carry the logo of their program, such as Docker's disk. The last scan of each drive is kept; "Scan again" makes a new one while the old one stays in view. "Largest" lists the largest files, "Clean up" removes temporary files, crash dumps, caches and the Recycle Bin.
- **Small window:** speeds, processor, memory, graphics, temperatures, on top of other windows, in the same theme. Choose what it shows; its graph has its own style, colours, height and time. With it open, the counting goes on after the big one is closed.

**More** lists every section. Drag to change the order, use the pin to put one in the bar or take it out. The first pinned one opens when the program starts. `Ctrl+1` to `Ctrl+9` open the pinned ones, `Ctrl+K` finds sections, apps and countries.

The palette in the title bar has four themes (Ash, Coal, Paper, Sand), seven pairs of colours, how charts are drawn, and what the small window shows.

The first start asks how you want it and whether it may use administrator rights. Delete the `data` folder to see that again.

The bar can be dragged to any side; the page makes room for it. A double click on its grip puts it back.

Not there yet: speed limits for each app, ad and tracker blocking, looking into requests, the temperature of the processor, an installer, and Linux, macOS and Android.

## Build and start

```powershell
.\build.ps1
```

This needs Rust. It puts `whoisthere.exe` in `output`. That one file is the whole program.

## Administrator rights

Windows only tells administrators how much each app sends and receives, and only lets them block apps or start a tunnel. "Show bytes" on Traffic and "Show traffic of each app" on Apps ask for this. The same program then runs a second time with these rights, without a window, until you close it. Without it, everything else works.

While it runs, any program of a person signed in at this computer can ask it for data and also change blocks and the VPN.

- **Firewall:** uses the Windows Filtering Platform. Blocks end with this program and come back when it starts with these rights. A block belongs to the program's path, so an app that updates into a new folder has to be blocked again. Windows services can not be blocked one by one.
- **Ask before a new app goes online:** a new app is noticed by its first connection, so its first packets may get out before it is blocked. Programs in the Windows folder are left alone.
- **WireGuard for chosen apps:** takes a WireGuard `.conf` file and needs [WireSock](https://www.wiresock.net), which is free for personal use only. It will not start while another WireSock tunnel runs.

## Tor and proxies

These need no administrator rights and no driver. While a profile is on, the program listens on `127.0.0.1` and points the proxy setting of Windows to itself. It sees which app each connection comes from and sends it straight on, to your proxy, or into Tor. When the profile or the program is turned off, the old setting comes back.

- Only apps that follow the proxy setting of Windows come through. Browsers and most programs do; games, many command line tools and UDP do not. The app list marks a chosen app that is seen going around it. For those, use a WireGuard profile, or turn on "Apps that ignore proxies" in the settings of the profile.
- If the proxy or Tor does not answer, the connection fails. It is never sent directly instead.
- Tor needs `tor.exe`. The program can fetch the official one (see below); one in Tor Browser, or in a folder named `tor` next to the program, is used too. Another browser through Tor hides your address, but can still be recognised in other ways. To stay unknown, use Tor Browser.
- The first start of Tor uses the list of relays that Tor Browser already has, if there is one. In tests it took 5 to 12 seconds. Choosing a country makes it slower, and few countries have many exits.
- **OpenVPN** needs administrator rights and the free [OpenVPN Community](https://openvpn.net/community/) program; OpenVPN Connect is not enough. Its tunnel only carries the chosen apps, which come through the proxy setting as above. Scripts in the `.ovpn` file are left out.
- **Apps that ignore the proxy setting:** ProxiFyre can bring them in, for each profile that you choose. It holds back UDP, because the relay only carries TCP. Names of websites are still looked up the normal way, and apps that run as administrator may go around it.
- **Proxifier, ProxyCap and others** can lead apps here too: SOCKS5 with the login that "Copy login" gives. The user name picks the profile, and a profile that is off refuses. Leave out `whoisthere.exe` and `tor.exe` in their rules, or connections go in circles.

## Programs of others

None of them is part of PcPiper or of its build. When a profile needs one, the page says who makes it, its licence, where it comes from and what it changes. Only after you press Download is the newest official file fetched, checked and used. Where the makers have no file for your kind of computer, it says that it is not officially supported.

| Program | From | Checked by | Then |
| --- | --- | --- | --- |
| Tor | dist.torproject.org | SHA-256 of the Tor Project | unpacked into `data\programs`, no administrator rights |
| OpenVPN Community | swupdate.openvpn.org | signature of OpenVPN Inc. | Windows installs the tunnel and its drivers, without the OpenVPN window |
| WireSock | wiresock.net | a valid signature, whose name is shown | its own installer opens |
| ProxiFyre and its driver | github.com/wiresock | SHA-256 that GitHub lists, and the signature of the driver | driver installer opens, the rest is unpacked into `data\programs` |

## Clean up

It only touches the places in `crates/core/src/junk.rs`: your own temporary files older than 3 days, crash dumps, error reports, shader caches, browser caches, and downloads of npm, pip, Yarn, Cargo and Go. Links are not followed, files in use stay, and the cache of a browser is left alone while it runs. Only the first three are chosen from the start. Cleaning asks once more and can not be undone.

## What is kept

One SQLite file, `data\whoisthere.db`, in the folder of the program: two samples a second of the whole computer for 2 days, every minute for 2 days, every ten minutes for 90 days, contacted servers for 90 days. VPN profiles and proxy passwords in it are encrypted for this computer. The last scan of each drive is a file of its own in `data\disk` (about 30 MB for 3.5 million files). To remove everything, delete the folder. Nothing is sent anywhere, and the content of packets is never read.

## How the numbers are made

| Number | Where it comes from |
|---|---|
| CPU | Processor time of each process, as a share of all cores together |
| Memory | The private working set, as in Task Manager |
| GPU | The busiest engine of the card, as in Task Manager |
| Files (one app) | Bytes the app read and wrote. Files that Windows still has in memory count too, so this can be more than the disk did |
| Disk (whole computer) | What the disks really read and wrote |
| Traffic (one app) | Windows' event stream (ETW). Traffic inside this computer is left out |
| Network (whole computer) | The counters of the real network cards, so it includes packet headers and is a little higher than all apps together |
| Temperatures | Windows' own graphics interface for cards of every maker, the driver of NVIDIA for more, and disks that tell it. Windows has no way to ask for the temperature of most processors without a driver |
| Disk space | The room files take on the drive. Folders are read one by one, so the first look at a slow drive takes minutes. Folders closed to you are not counted; files with several names count more than once |
| Server names | The name Windows looked up. Browsers with their own secure DNS do not ask Windows, so for them the address is shown |

Apps that are idle and use less than 50 MB are not written to the history.

## The code

- `crates/core`: `win` asks Windows (`wall` blocks apps, `lan` finds devices), `engine` makes rates and history, `store` is the database, `vpn` runs WireSock, `relay`, `tor` and `ovpn` send apps through proxies, `fyre` runs ProxiFyre, `parts` fetches programs of others, `disk` measures drives, `ipc` is the pipe between window and collector.
- `app`: the window (wry), and in `helper.rs` the part that runs with administrator rights, with the page in `app/ui`: plain JavaScript and CSS, no framework. See `DESIGN.md`.

```powershell
cargo test --workspace
```

The test that blocks a program skips itself without administrator rights.

## Pictures by others

File and folder pictures: [Material Icon Theme](https://github.com/material-extensions/vscode-material-icon-theme) (MIT). Flags: [flag-icons](https://github.com/lipis/flag-icons) (MIT). The logos of Tor, WireGuard and OpenVPN belong to their owners. `tools/art.mjs` packs them into `app/ui/art.pack`.
