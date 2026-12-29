#!/usr/bin/env bash
# Pictures of every page for the website, in a dark and a light theme without colours, with made up numbers only. Twice as
# fine as a usual screen. Needs a debug build (cargo build -p pcpiper-native) and Python with Pillow. The two pictures for the
# background are not kept here, only what they look like behind the program:
#   bash tools/pictures.sh <for the light ones> <for the dark ones>
# What there is, with a title and a sum for each, is written to docs/site/pictures.json: the website reads that.
cd "$(dirname "$0")/.." || exit 1
[ -f "$1" ] && [ -f "$2" ] || { echo "Which pictures? bash tools/pictures.sh light.jpg dark.jpg"; exit 1; }
T=$(mktemp -d); command -v cygpath > /dev/null && T=$(cygpath -m "$T")
python - "$T" "$1" "$2" <<'P2'
import pathlib, sys
from PIL import Image
for name, file in zip(("light", "dark"), sys.argv[2:]):
    to = pathlib.Path(sys.argv[1], "data-" + name, "grounds"); to.mkdir(parents=True); Image.open(file).convert("L").convert("RGB").save(to / "1.jpg", quality=93)
P2
tour() {
  mkdir -p "$T/$1" "$T/tmp-$1"
  TMP="$T/tmp-$1" TEMP="$T/tmp-$1" PCPIPER_DATA="$T/data-$1" PCPIPER_PICTURE=1 PCPIPER_DEMO=1 PCPIPER_DEMO_LINKED=1 PCPIPER_DEMO_SIZE=2560x1600 SLINT_SCALE_FACTOR=2 \
  PCPIPER_DEMO_LOOK="{\"dark\":\"coal\",\"light\":\"paper\",\"isDark\":$2,\"pair\":\"grey\",\"ground\":\"own 1 full\",\"groundLight\":\"own 1 half\",\"small\":\"line\",\"graph\":\"line\",\"moves\":false}" target/debug/pcpiper-native tour "$T/$1" > "$T/$1.txt" 2>&1
}
tour dark true & tour light false & wait
python tools/pictures.py "$T"
rm -rf "$T"
