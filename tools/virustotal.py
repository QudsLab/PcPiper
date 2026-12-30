# PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
"""Has every file of a release looked at by VirusTotal and writes down what it says, as it is.

  python tools/virustotal.py check <tag> <folder>   needs VIRUSTOTAL_KEY; writes badges and a table into the folder
  python tools/virustotal.py readme <tag>           points the links in README.md to the files of that release
"""
import hashlib, json, os, re, sys, time, urllib.error, urllib.request, uuid

REPO, API, GUI = os.environ.get("GITHUB_REPOSITORY", "QudsLab/PcPiper"), "https://www.virustotal.com/api/v3", "https://www.virustotal.com/gui/file/"
KEY, last = os.environ.get("VIRUSTOTAL_KEY", ""), 0.0

def get(url, data=None, head=None, tries=4):
    for i in range(tries):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, data, head or {}), timeout=600) as r: return r.read()
        except urllib.error.HTTPError as e:
            if e.code not in (429, 500, 502, 503, 504) or i + 1 == tries: raise
            print(f"  answered {e.code}, once more in a minute"); time.sleep(60)

def vt(path, data=None, head=None):
    """A free key may ask four times a minute."""
    global last
    time.sleep(max(0.0, last + 15.5 - time.time())); last = time.time()
    return json.loads(get(path if path.startswith("https://") else API + path, data, {"x-apikey": KEY, "accept": "application/json", **(head or {})}))

def files(tag):
    """The files of a release. The same file under an older name is left out."""
    head = {"Authorization": "Bearer " + os.environ["GITHUB_TOKEN"]} if os.environ.get("GITHUB_TOKEN") else {}
    r = json.loads(get(f"https://api.github.com/repos/{REPO}/releases/tags/{tag}", head=head)); out = {}
    for a in r["assets"]:
        m = re.fullmatch(r"PcPiper-(win|mac|linux)-[\w.]+-(x64|arm64)\.(exe|dmg|deb|rpm)", a["name"])
        if m: out[f"{m[1]}-{m[2]}-{m[3]}"] = {"name": a["name"], "url": a["browser_download_url"], "sum": (a.get("digest") or "").removeprefix("sha256:")}
    if not out: sys.exit(f"{tag} has no files that could be looked at.")
    return dict(sorted(out.items(), key=lambda f: (["win", "mac", "linux"].index(f[0].split("-")[0]), f[0])))

def send(f):
    """What VirusTotal does not know yet is sent to it."""
    body = get(f["url"])
    if hashlib.sha256(body).hexdigest() != f["sum"]: sys.exit(f"{f['name']} is not the file GitHub lists.")
    line = uuid.uuid4().hex
    form = f'--{line}\r\nContent-Disposition: form-data; name="file"; filename="{f["name"]}"\r\nContent-Type: application/octet-stream\r\n\r\n'.encode() + body + f"\r\n--{line}--\r\n".encode()
    return vt(vt("/files/upload_url")["data"], form, {"content-type": f"multipart/form-data; boundary={line}"})["data"]["id"]

def verdict(f):
    a = vt("/files/" + f["sum"])["data"]["attributes"]; s = a.get("last_analysis_stats") or {}
    f["bad"], f["all"] = s.get("malicious", 0) + s.get("suspicious", 0), sum(s.get(k, 0) for k in ("malicious", "suspicious", "undetected", "harmless"))
    f["at"] = time.strftime("%Y-%m-%d", time.gmtime(a.get("last_analysis_date", 0)))
    f["who"] = sorted(f"{k}: {v.get('result')}" for k, v in (a.get("last_analysis_results") or {}).items() if v.get("category") in ("malicious", "suspicious"))

def colour(bad): return "1fae74" if bad == 0 else "d9a514" if bad <= 3 else "e06c1f" if bad <= 9 else "c92a3a"
def badge(label, text, bad): return json.dumps({"schemaVersion": 1, "label": label, "message": text, "color": colour(bad), "labelColor": "1b221f", "namedLogo": "virustotal", "logoColor": "white", "cacheSeconds": 3600})

def done(i):
    try: return vt("/analyses/" + i)["data"]["attributes"]["status"] == "completed"
    except urllib.error.HTTPError as e:
        if e.code != 404: raise
        return False # just sent, and not known everywhere yet

def check(tag, to):
    if not KEY: sys.exit("VIRUSTOTAL_KEY is not set.")
    l, waits = files(tag), {}
    for f in l.values():
        try: waits[f["name"]] = vt(f"/files/{f['sum']}/analyse", b"")["data"]["id"]; print(f"{f['name']}: known, looked at again")
        except urllib.error.HTTPError as e:
            if e.code != 404: raise
            print(f"{f['name']}: new, sent"); waits[f["name"]] = send(f)
    end = time.time() + 45 * 60
    for name, i in waits.items():
        while not done(i):
            if time.time() > end: sys.exit(f"{name} took too long.")
            time.sleep(15)
    for f in l.values():
        verdict(f); print(f"{f['name']}: {f['bad']} of {f['all']} {f['who']}")
        if f["all"] == 0: sys.exit(f"No scanner has looked at {f['name']}.")
    os.makedirs(to, exist_ok=True); put = lambda n, t: open(os.path.join(to, n), "w", encoding="utf-8", newline="\n").write(t)
    for k, f in l.items(): put(f"virustotal-{k}.json", badge("VirusTotal", f"{f['bad']} of {f['all']}", f["bad"]))
    asked, clean = sum(f["all"] for f in l.values()), sum(f["all"] - f["bad"] for f in l.values())
    # Cut and never rounded up: 100% is there only when nobody found anything.
    part = "100%" if clean == asked else f"{clean * 10000 // asked / 100:.2f}%"
    put("virustotal.json", badge("VirusTotal", f"{part} clean, {clean} of {asked} scans", 0 if clean * 100 >= asked * 99 else asked - clean)); print(part, clean, asked)
    rows = "".join(f"| [{f['name']}]({f['url']}) | [{f['bad']} of {f['all']}]({GUI}{f['sum']}) | {f['at']} | {'<br>'.join(w.replace('|', '/') for w in f['who']) or 'nobody'} | `{f['sum']}` |\n" for f in l.values())
    put("README.md", f"# What VirusTotal says about PcPiper {tag}\n\nWritten by [a workflow](https://github.com/{REPO}/blob/main/.github/workflows/virustotal.yml) after each release and once a week. All files together: {clean} of {asked} scans found nothing, that is {part}. Nothing is left out: when a scanner flags a file, it stands here. The second column opens the report.\n\n| File | Flagged by | Looked at | Who | SHA-256 |\n| --- | --- | --- | --- | --- |\n{rows}")
    if os.environ.get("GITHUB_STEP_SUMMARY"): open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8").write(open(os.path.join(to, "README.md"), encoding="utf-8").read())

def readme(tag):
    s = open("README.md", encoding="utf-8", newline="").read()
    for k, f in files(tag).items():
        s, n = re.subn(rf"(virustotal-{k}\.json\)\]\({re.escape(GUI)})[0-9a-f]*", rf"\g<1>{f['sum']}", s)
        if n != 1: sys.exit(f"README.md has no place for {k}.")
    v = tag.lstrip("v"); s = re.sub(r"(PcPiper-(?:win|mac|linux)-)[0-9.]+(-(?:x64|arm64)\.)", rf"\g<1>{v}\2", s); s = re.sub(r"(/releases/download/v)[0-9.]+/", rf"\g<1>{v}/", s)
    open("README.md", "w", encoding="utf-8", newline="").write(s)

if __name__ == "__main__":
    a = sys.argv[1:]
    if len(a) == 3 and a[0] == "check": check(a[1], a[2])
    elif len(a) == 2 and a[0] == "readme": readme(a[1])
    else: sys.exit(__doc__)
