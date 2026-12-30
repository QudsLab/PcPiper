#!/bin/bash
# Builds PcPiper-mac-<version>-<x64|arm64>.dmg into ./output: for the kind of Mac it runs on, or for the one named, "x64" or "arm64".
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
case "$(uname -m)" in x86_64) mine=x64 ;; arm64) mine=arm64 ;; *) exit 1 ;; esac; chip=${1:-$mine}
case "$chip" in x64) target=x86_64-apple-darwin ;; arm64) target=aarch64-apple-darwin ;; *) exit 1 ;; esac
if [ "$chip" = "$mine" ]; then made=target/release; other=(); else made=target/$target/release; other=(--target "$target"); fi
export MACOSX_DEPLOYMENT_TARGET=11.0
# Paths of this computer have no place in a program for others.
RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$HOME=home --remap-path-prefix=$PWD=pcpiper" cargo build --release --locked -p pcpiper-native ${other[@]+"${other[@]}"}
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT; app="$work/PcPiper/PcPiper.app/Contents"; mkdir -p "$app/MacOS" "$app/Resources" "$work/PcPiper.iconset" output
cp "$made/pcpiper-native" "$app/MacOS/PcPiper"
sed "s/VERSION/$version/" packaging/macos/Info.plist > "$app/Info.plist"; plutil -lint "$app/Info.plist"
cp LICENSE NOTICE.md THIRD-PARTY.md "$app/Resources/"
for n in 16 32 128 256 512; do
  sips -z $n $n brand/icon-1024.png --out "$work/PcPiper.iconset/icon_${n}x$n.png" > /dev/null
  sips -z $((n * 2)) $((n * 2)) brand/icon-1024.png --out "$work/PcPiper.iconset/icon_${n}x$n@2x.png" > /dev/null
done
iconutil -c icns "$work/PcPiper.iconset" -o "$app/Resources/PcPiper.icns"
# A signature without a name: Apple Silicon starts nothing without one. It does not tell macOS who made it.
codesign --force --sign - "$work/PcPiper/PcPiper.app"; codesign --verify --strict "$work/PcPiper/PcPiper.app"
ln -s /Applications "$work/PcPiper/Applications"
for try in 1 2 3; do hdiutil create -volname PcPiper -srcfolder "$work/PcPiper" -ov -format UDZO "output/PcPiper-mac-$version-$chip.dmg" && break; sleep 5; done
ls -l output
