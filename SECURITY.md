# Security

## Report a problem

Please do not open a public issue. Use [Report a vulnerability](https://github.com/QudsLab/PcPiper/security/advisories/new) on GitHub; only the maintainers see it. Say which version you use, what an attacker can do, and how to repeat it.

Only the newest version gets fixes.

## What to know

- **Rights.** With administrator rights PcPiper runs a second time without a window. While that runs, any program of a person signed in at this computer can ask it for data and also change blocks and the VPN.
- **Local proxy.** While a profile is on, PcPiper listens on `127.0.0.1` only.
- **What is kept.** Passwords and VPN profiles are encrypted for this computer. The history of apps and servers is not: whoever can read the folder can read it.
- **Programs of others** (Tor, OpenVPN, WireSock, ProxiFyre) are only fetched when you agree, from their makers, and are checked before use. [Details](docs/how-it-works.md#programs-of-others).
- **Firewall.** Blocks last as long as PcPiper runs. It does not replace the Windows firewall.
- **The program is not signed yet,** so Windows may warn about it. Build it yourself if you want to be sure.
