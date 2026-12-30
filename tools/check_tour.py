"""Looks at what `pcpiper tour <folder>` left: every page has a picture, and the numbers make sense. Usage: check_tour.py <folder>"""
import json, pathlib, sys
d = pathlib.Path(sys.argv[1]); r = json.loads((d / "report.json").read_text(encoding="utf8")); bad = []
def want(ok, what):
    print("ok  " if ok else "BAD ", what)
    if not ok: bad.append(what)
pages = {"Windows": 15, "Linux": 12, "macOS": 11}[r["system"]] + 1
pictures = list(d.glob("*.png")); want(len(pictures) == pages, f"{len(pictures)} of {pages} pictures")
for p in pictures: want(p.stat().st_size > 5000, f"{p.name} is not empty ({p.stat().st_size} bytes)")
want(r["traffic"] == "On" or r["system"] == "Windows", f"traffic of each app: {r['traffic']}")
want(0 <= r["cpu"] <= 100 and r["threads"] > 0, f"processor {r['cpu']:.1f} % on {r['threads']} threads")
want(0 < r["ram"][0] < r["ram"][1], f"memory {r['ram'][0] >> 20} of {r['ram'][1] >> 20} MB")
want(r["processes"] > 5 and r["with memory"] > 3 and r["with cpu"] > 0 and r["with path"] > 0, f"{r['processes']} processes, {r['with memory']} with memory, {r['with cpu']} at work, {r['with path']} with a path")
want(r["connections"] > 0 and r["connections with app"] > 0, f"{r['connections']} connections, {r['connections with app']} with their app")
want(r["host rx tx"][0] > 0, f"network {r['host rx tx']}"); print("     of the apps", r["apps rx tx"])
if "--traffic" in sys.argv: want(r["apps rx tx"][0] > 10000, "the download of the test was seen at its app")
want(len(r["volumes"]) > 0 and all(0 < v["used"] <= v["total"] for v in r["volumes"]), f"volumes {[v['name'] for v in r['volumes']]}")
s = r["scan"]["shown"] or r["scan"]["fresh"]; want(bool(s) and s["files"] > 100, f"scan of {r['scanned']}: {s and s['files']} files, ready: {s and s['done']}")
print("     cards", r["cards"]); print("     disks", [x["name"] for x in r["disks"]]); print("     heat", r["heat"], "battery", r["battery"], "country", r["country"], "computer", r["computer"])
sys.exit(1 if bad else 0)
