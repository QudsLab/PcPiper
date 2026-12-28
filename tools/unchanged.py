"""Lets the build servers use again what was built from files that did not change.

Cargo compares times, and a fresh checkout gives every file a new one, so everything would be built again. This compares
what is in the files with what was in them when the kept parts were built. The same: the file gets an old time. Another
one: it keeps its new time, and everything that needs it is built. `target/files.json` goes into the cache with the parts.
"""
import hashlib, json, os, pathlib, subprocess

LONG_AGO = 1_600_000_000
kept = pathlib.Path("target/files.json")
was = json.loads(kept.read_text()) if kept.exists() else {}
now, same = {}, 0
for name in subprocess.run(["git", "ls-files", "-z"], capture_output=True, check=True, text=True, encoding="utf8").stdout.split("\0"):
    file = pathlib.Path(name)
    if not name or not file.is_file(): continue
    now[name] = hashlib.sha256(file.read_bytes()).hexdigest()
    if was.get(name) == now[name]: os.utime(file, (LONG_AGO, LONG_AGO)); same += 1
    else: os.utime(file)
# Cargo looks at the time of a folder too, where a build script asks for all of it.
if was:
    changed = {str(p) for n in now.keys() | was.keys() if was.get(n) != now.get(n) for p in pathlib.Path(n).parents}
    for folder in {p for n in now for p in pathlib.Path(n).parents}:
        if str(folder) not in changed and str(folder) != ".": os.utime(folder, (LONG_AGO, LONG_AGO))
kept.parent.mkdir(exist_ok=True)
kept.write_text(json.dumps(now))
print(f"{same} of {len(now)} files are as they were built the last time")
