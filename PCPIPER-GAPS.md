# Where PcPiper is behind other programs

Taken on 27 December 2026 from the README, the docs and the pages of 17 other programs, then checked against the code and worked on the same day. All of it belongs to 0.0.2.

`[x]` done · `[~]` in part · `[ ]` open. A star marks what the README and docs did not name when the list was made.

What is ticked was tested with example data and unit tests. What still wants a try on a real computer is said beside it.

## Basics

- [ ] **The program is not signed.** Needs a certificate from the owner of the project. [Plan](#signing)
- [x] **Blocks last only while PcPiper runs.** Firewall, "Keep blocking without PcPiper": blocked apps stay blocked after it ends and after a restart. Off at first. Turning it off, or removing PcPiper, takes every such rule away. "Stop all traffic" and the VPN guard still end with PcPiper, so nobody is locked out. *To try: with administrator rights.*
- [x] **Packets are IPv4 only.** IPv6 is captured, kept, filtered, taken apart, opened from files and saved. *To try: live capture with administrator rights.*
- [ ] **No processor temperature.** Windows does not tell it without a driver. [Plan](#temperature-of-the-processor)
- [x] **README says 40 to 75 MB.** Measured again; the README has the new numbers and how they were taken.

## Firewall

- [x] **Profiles.** Up to five, each with its own blocked apps and its own "ask before".
- [x] **Warning of ARP spoofing.** When the router's hardware address changes while you stay in the same network. In the log, as a bubble, and in Firewall, Own network.
- [x] **Warning of evil twin Wi-Fi.** A network of the same name without a password, or from a device that was not there before. Off at first, because Windows counts it as knowing your location. *To try: on a real Wi-Fi.*
- [ ] **Watching other computers.** [Plan](#other-computers-and-ai-from-another-computer)
- [ ] **Speed limit per app.** [Plan](#speed-limit-per-app)
- [x] **Ad and tracker blocking.** One switch in Firewall, over the hosts file, for every app. [How](docs/how-it-works.md#ads-and-trackers). *To try: with administrator rights, for some days.*
- [x] **Data limit.** For the computer or one app, by day or month, with a notice and a block if wanted. *To try: a block at a real limit.*

## VPN and proxy

- [ ] **Apps that ignore proxies need ProxiFyre or WireGuard.** [Plan](#own-redirect)
- [ ] **WireGuard needs WireSock.** [Plan](#own-redirect)
- [x] **An already installed VPN adapter for an app.\*** New kind "VPN on this PC". It was not there before. IPv4 and TCP only, for apps that follow the proxy setting of Windows or come in through ProxiFyre. *To try: with a real VPN.*
- [x] **Rules by address or network per app.\*** In the settings of a profile, For experts, "Only for these servers". It was not there before. Not for WireGuard, whose own file has `AllowedIPs` for that.

## Packets

- [x] **Few protocols.** Added: QUIC with the name of the server, HTTP/2, DHCP, DHCPv6, mDNS, SSDP, NTP, SMB, NetBIOS, SSH, ICMPv6. Still far fewer than Wireshark.
- [ ] **Looking into encrypted requests.** [Plan](#encrypted-requests)

## Disk

- [x] **Duplicate files.** Tab "Copies": from 1 MB on, compared to the last byte by SHA-256. It deletes nothing.
- [x] **Search in a scan.\*** It was not there before.
- [x] **Export of a scan.\*** For Excel and as CSV. It was not there before.
- [x] **Privacy traces and secure delete.** List of opened files, history and cookies of Chrome, Edge and Brave under "Clean", off at first; one file overwritten and deleted with the right mouse button. Firefox is not covered.
- [~] **Health of USB, Intel RAID and special NVMe drives.\*** Ordinary NVMe and SATA disks work; these three were not covered. [Plan](#health-of-more-disks)
- [x] **Test size and pattern in the speed test.\*** 256 MB, 1 GB or 4 GB, with random data or zeros. It was not there before.

## Screens

- [x] **Warmer light by time of day.\*** By the sun of your country or your own hours. It was not there before.
- [x] **Brightness sliders in the tray.\*** For each screen, with a switch for the evening light. It was not there before.

## Platforms

- [~] **Linux and macOS.** Traffic, map, log, processes, graphics, disks, speed test and history work there. Firewall, VPN, settings of screens, and packets on macOS are missing. [Plan](#linux-and-macos)
- [ ] **A version that runs without installing.\*** There was one; it was taken out on purpose in 0.0.2. No plan to bring it back.
- [ ] **AI access from another computer.** [Plan](#other-computers-and-ai-from-another-computer)

# Plans for the large ones

### Signing
A certificate can only be given to a person or an organisation that proves who it is. The build is ready: `build.ps1` signs the installer as soon as Windows knows a certificate for signing programs, and `tools/sign.ps1 -Must` signs the files of a release, stamps the time and refuses to go on without. Only the certificate is missing. Windows shows its name at once, but warns until enough people have installed the program. macOS needs a membership at Apple. Waits for the owner.

### Temperature of the processor
It stands in registers that only a driver may read. A driver of our own must be signed by Microsoft; known ready-made ones have been used by attackers and are blocked by Windows. So: read it from LibreHardwareMonitor or HWiNFO when one of them runs, and say so when none does.

### Speed limit per app
For apps that come through the relay: a bucket of bytes per app in `relay.rs`, up and down. Small, and a first step. For all others Windows can only slow down sending (its QoS policies); receiving needs a driver.

### Own redirect
Taking in apps that ignore proxies needs a driver that changes where a connection goes. Same signing question as above. WinDivert is signed and open, but some games and virus scanners refuse it. WireGuard without WireSock: the official WireGuardNT driver makes an adapter, and the new kind "VPN on this PC" already leads chosen apps into an adapter. That is the shortest way and does not need WireSock.

### Encrypted requests
Only for apps the person chooses: a certificate made on this computer, never leaving it, trusted only while the page is open. Apps that pin their certificates stay closed. Anybody who gets the key could read along, so this waits until the program is signed and somebody else has looked at it.

### Health of more disks
USB: the SAT and vendor commands for the common bridge chips (JMicron, ASMedia, Realtek), tried one after another, reading only. Intel RAID: its own request to the driver. Both need such disks to test with.

### Other computers, and AI from another computer
**Begun:** `native/src/remote.rs` can send a few numbers of a computer to the account of its owner, and `pcpiper headless` runs on a Linux server without a screen. It is off, only sends and takes no orders. Still missing: the page on the website, and a switch in the window.

For more than these few numbers, and for AI: first a way through that is encrypted from end to end: both computers make keys and show the same short number to compare. Then the same numbers as the local API, reading only, for a second PcPiper or an AI tool. Needs the account on the website.

### Linux and macOS
The two systems have their own parts in `crates/core/src/unix`, with the same names as those of Windows. Next on Linux: blocking with nftables, which needs a helper with administrator rights, then the proxy for chosen apps, then brightness over DDC/CI. On macOS, blocking and packets of each app need a network extension, which needs a paid Apple account; a signed program needs the same.
