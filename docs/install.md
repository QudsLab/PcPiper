# Install PcPiper

Take the newest file from [Releases](https://github.com/QudsLab/PcPiper/releases). 0.0.2, with Linux and macOS, is not released yet; until then its files are in the last green run under [Actions](https://github.com/QudsLab/PcPiper/actions/workflows/build.yml?query=is%3Asuccess), for those signed in to GitHub.

## Linux

```bash
sudo apt install ./PcPiper-0.0.2-linux-x64.deb      # Debian, Ubuntu, Mint
sudo dnf install ./PcPiper-0.0.2-linux-x64.rpm      # Fedora
```

It is then among your programs, and `pcpiper` opens it too. On a computer without a screen, `pcpiper headless` counts and keeps the history without a window; `systemctl --user enable --now pcpiper` does that at every start. [More](how-it-works.md#without-a-window). It needs no administrator rights to run. A newer package goes over the old one; `sudo apt remove pcpiper` takes it away and leaves your history in `~/.local/share/PcPiper`.

## macOS

Open the file and pull PcPiper into Applications. The program is not signed with an Apple account yet, so macOS stops it the first time: open System Settings, Privacy & Security, and press "Open Anyway" at the bottom. Your history is in `~/Library/Application Support/PcPiper`.

## Windows

Open the setup file. It asks whether PcPiper may run in the background and start with Windows, and what it may send: error reports, and once a day its version and system when it looks for a fix. Then Windows asks once for administrator access, and PcPiper opens. It does not ask again until an update or its removal. If you refused, a button in the title bar stays until PcPiper has the access.

A newer installer updates what is there, and PcPiper can also update itself. Windows removes it under Settings, Apps, Installed apps; you choose whether the history goes too. The history of a 0.0.1 comes along when it was installed.

The program is not signed yet, so Windows may show "Windows protected your PC". The release lists the SHA-256 of the file. Compare it before you choose "Run anyway", or build it yourself with [Rust](https://rustup.rs):

```powershell
git clone https://github.com/QudsLab/PcPiper
cd PcPiper
.\build.ps1
```

The installer is then in `output`. That one file is the installer and the whole program. On Linux it is `packaging/linux/build.sh`, on macOS `packaging/macos/build.sh`.

Windows only lets administrators see the bytes of each app, block apps and start tunnels, so one part of PcPiper has these rights and no window. Settings, General turns off its work in the background and its start with Windows. [What it does with these rights](how-it-works.md#administrator-rights).
