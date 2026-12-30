# Install PcPiper

Take the newest file from [Releases](https://github.com/QudsLab/PcPiper/releases). The name says for which system it is, `win`, `mac` or `linux`, and for which processor: `x64` for Intel and AMD, `arm64` for ARM and for Macs with an Apple chip.

## Check the file

The release has the SHA-256 of each file, and [this list](https://github.com/QudsLab/PcPiper/tree/badges) what about 70 antivirus programs at VirusTotal say about it. From 0.0.4 on, GitHub signs which build made a package, so you can ask with the [GitHub program](https://cli.github.com):

```bash
gh attestation verify PcPiper-win-0.0.6-x64.exe -R QudsLab/PcPiper
```

## Linux

```bash
sudo apt install ./PcPiper-linux-0.0.6-x64.deb      # Debian, Ubuntu, Mint
sudo dnf install ./PcPiper-linux-0.0.6-x64.rpm      # Fedora
```

It is then among your programs, and `pcpiper` opens it too. On a computer without a screen, `pcpiper headless` counts and keeps the history without a window; `systemctl --user enable --now pcpiper` does that at every start. [More](how-it-works.md#without-a-window). It needs no administrator rights to run. A newer package goes over the old one; `sudo apt remove pcpiper` takes it away and leaves your history in `~/.local/share/PcPiper`.

## macOS

Open the file and pull PcPiper into Applications. The program is not signed with an Apple account yet, so macOS stops it the first time: open System Settings, Privacy & Security, and press "Open Anyway" at the bottom. Your history is in `~/Library/Application Support/PcPiper`.

## Windows

Open the file. It asks whether PcPiper may run in the background and start with Windows. Error reports and the daily look for a fix are on; Settings, General has a switch for each. Then Windows asks once for administrator access, and PcPiper opens. It does not ask again until an update or its removal. If you refused, a button in the title bar stays until PcPiper has the access.

PcPiper keeps itself up to date: a new version installs while its window is closed. Settings has a switch for that. A newer installer updates what is there too. Windows removes it under Settings, Apps, Installed apps; you choose whether the history goes too. The history of a 0.0.1 comes along when it was installed.

The program is not signed yet, so Windows may show "Windows protected your PC". The release lists the SHA-256 of the file. Compare it before you choose "Run anyway", or build it yourself with [Rust](https://rustup.rs):

```powershell
git clone https://github.com/QudsLab/PcPiper
cd PcPiper
.\build.ps1
```

The installer is then in `output`. That one file is the installer and the whole program. On Linux it is `packaging/linux/build.sh`, on macOS `packaging/macos/build.sh`.

Windows only lets administrators see the bytes of each app, block apps and start tunnels, so one part of PcPiper has these rights and no window. Settings, General turns off its work in the background and its start with Windows. [What it does with these rights](how-it-works.md#administrator-rights).
