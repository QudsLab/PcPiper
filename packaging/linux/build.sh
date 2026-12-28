#!/bin/bash
# Builds PcPiper-<version>-linux-<x64|arm64>.deb and .rpm into ./output, on the kind of computer they are for.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
case "$(uname -m)" in x86_64) chip=x64 deb=amd64 rpm=x86_64 ;; aarch64) chip=arm64 deb=arm64 rpm=aarch64 ;; *) echo "Only 64-bit Intel, AMD and ARM."; exit 1 ;; esac
# Paths of this computer have no place in a program for others.
RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$HOME=home --remap-path-prefix=$PWD=pcpiper" cargo build --release --locked -p pcpiper-native
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT; root="$work/root"; mkdir -p output
install -Dm755 target/release/pcpiper-native "$root/usr/bin/pcpiper"
install -Dm644 packaging/linux/pcpiper.desktop "$root/usr/share/applications/pcpiper.desktop"
install -Dm644 packaging/linux/pcpiper.service "$root/usr/lib/systemd/user/pcpiper.service"
for n in 192 512; do install -Dm644 "brand/icon-$n.png" "$root/usr/share/icons/hicolor/${n}x$n/apps/pcpiper.png"; done
for n in 128 256; do install -Dm644 "native/assets/icon-$n.png" "$root/usr/share/icons/hicolor/${n}x$n/apps/pcpiper.png"; done
install -Dm644 LICENSE "$root/usr/share/doc/pcpiper/copyright"
install -Dm644 THIRD-PARTY.md "$root/usr/share/doc/pcpiper/THIRD-PARTY.md"
install -Dm644 NOTICE.md "$root/usr/share/doc/pcpiper/NOTICE.md"
text="See what your computer does and which app talks to whom"
more="Traffic of each app, a map of its connections, processor, memory, graphics and disks, with a history that stays on this computer."

deb_root="$work/deb"; cp -a "$root" "$deb_root"; mkdir "$deb_root/DEBIAN"
cat > "$deb_root/DEBIAN/control" <<C
Package: pcpiper
Version: $version
Section: utils
Priority: optional
Architecture: $deb
Installed-Size: $(du -sk "$root" | cut -f1)
Depends: libc6 (>= 2.35), libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libxkbcommon-x11-0, libfontconfig1
Recommends: xdg-utils, zenity | kdialog, libwayland-client0
Maintainer: QudsLab <noreply@github.com>
Homepage: https://github.com/QudsLab/PcPiper
Description: $text
 $more
C
dpkg-deb --root-owner-group --build "$deb_root" "output/PcPiper-$version-linux-$chip.deb"

cat > "$work/pcpiper.spec" <<C
Name: pcpiper
Version: $version
Release: 1
Summary: $text
License: GPL-3.0-only
URL: https://github.com/QudsLab/PcPiper
AutoReqProv: no
Requires: glibc >= 2.35, libX11.so.6()(64bit), libX11-xcb.so.1()(64bit), libxcb.so.1()(64bit), libXcursor.so.1()(64bit), libXi.so.6()(64bit), libXrandr.so.2()(64bit), libxkbcommon.so.0()(64bit), libxkbcommon-x11.so.0()(64bit), libfontconfig.so.1()(64bit)
Recommends: xdg-utils
%description
$more
%install
cp -a $root/. %{buildroot}/
%files
/usr/bin/pcpiper
/usr/share/applications/pcpiper.desktop
/usr/lib/systemd/user/pcpiper.service
/usr/share/icons/hicolor/*/apps/pcpiper.png
%doc /usr/share/doc/pcpiper
C
rpmbuild -bb --target "$rpm" --define "_topdir $work/rpm" --define "_build_id_links none" --define "__strip /bin/true" --buildroot "$work/rpmroot" "$work/pcpiper.spec" > "$work/rpm.log" 2>&1 || { cat "$work/rpm.log"; exit 1; }
cp "$work"/rpm/RPMS/*/*.rpm "output/PcPiper-$version-linux-$chip.rpm"
ls -l output
