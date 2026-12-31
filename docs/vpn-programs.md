# The programs for the VPN

PcPiper brings four free programs along, so a VPN works with one press. They come by themselves at the first start, straight from their makers. The page that shows it links to each licence. What is on your computer already is not fetched again.

| Program | What it does | Made by | Licence |
| --- | --- | --- | --- |
| [WireGuard](https://www.wireguard.com) | opens `.conf` files | WireGuard LLC | [MIT](https://github.com/WireGuard/wireguard-windows/blob/master/COPYING) |
| [OpenVPN Community](https://openvpn.net/community/) | opens `.ovpn` files and free servers | OpenVPN Inc. | [GPL 2](https://github.com/OpenVPN/openvpn/blob/master/COPYING) |
| [ProxiFyre](https://github.com/wiresock/proxifyre) | takes along apps that ignore a VPN | NTKernel / WireSock | [AGPL 3](https://github.com/wiresock/proxifyre/blob/main/LICENSE) |
| [Tor](https://www.torproject.org) | hides you in the Tor network | The Tor Project | [BSD](https://gitlab.torproject.org/tpo/core/tor/-/blob/main/LICENSE) |

ProxiFyre needs two more things: [Windows Packet Filter](https://www.ntkernel.com/windows-packet-filter/), a network driver of the same makers that is free for personal use and not open source, and the [Visual C++ files](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist) of Microsoft if Windows does not have them yet. A company should ask NTKernel about a licence for the driver.

## How each file is checked

PcPiper uses a file only when it is the one of its maker, and shows how it knows that.

| Program | From | Checked by |
| --- | --- | --- |
| WireGuard | download.wireguard.com | the published BLAKE2b checksum, and the signature of WireGuard LLC |
| OpenVPN | swupdate.openvpn.org | the signature of OpenVPN Inc. |
| Windows Packet Filter | github.com/wiresock | the SHA-256 that GitHub lists, and a valid signature |
| Visual C++ files | aka.ms | the signature of Microsoft |
| ProxiFyre | github.com/wiresock | the SHA-256 that GitHub lists. The program itself has no signature |
| Tor | dist.torproject.org | the SHA-256 of the Tor Project |

## Taking one away

Settings, "VPN programs", Remove. It stays away until you press "Get it". A program that was on your computer before PcPiper is marked "Yours", and PcPiper does not remove it.

On Linux and macOS only Tor is fetched. OpenVPN is used when your system has it.
