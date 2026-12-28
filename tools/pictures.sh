#!/usr/bin/env bash
# Pictures of every page for the website, in the dark and in the light theme, with made up numbers only. Twice as fine as
# a usual screen. Needs a debug build (cargo build -p pcpiper-native) and Python with Pillow: bash tools/pictures.sh
cd "$(dirname "$0")/.." || exit 1
T=$(mktemp -d); command -v cygpath > /dev/null && T=$(cygpath -m "$T")
tour() {
  mkdir -p "$T/$1" "$T/tmp-$1"
  TMP="$T/tmp-$1" TEMP="$T/tmp-$1" PCPIPER_DATA="$T/data-$1" PCPIPER_DEMO=1 PCPIPER_DEMO_SIZE=2560x1600 SLINT_SCALE_FACTOR=2 \
  PCPIPER_DEMO_LOOK="{\"dark\":\"moss\",\"light\":\"rose\",\"isDark\":$2,\"pair\":\"$3\",\"small\":\"line\",\"graph\":\"line\",\"moves\":false}" target/debug/pcpiper-native tour "$T/$1" > "$T/$1.txt" 2>&1
}
tour dark-mint true aurora & tour white-rose false holo & wait
python - "$T" <<'P'
import pathlib, sys
from PIL import Image
for theme in ("dark-mint", "white-rose"):
    to = pathlib.Path("docs/site", theme); to.mkdir(parents=True, exist_ok=True); all = sorted(pathlib.Path(sys.argv[1], theme).glob("*.png"))
    for p in all: Image.open(p).convert("RGB").save(to / (p.stem + ".webp"), quality=90, method=6)
    print(theme, len(all), "pictures", sum(p.stat().st_size for p in to.glob("*.webp")) // 1024, "KB")
P
rm -rf "$T"
