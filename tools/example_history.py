"""Fills the history of an installed PcPiper with example days, to see how it looks after weeks of use.

    python tools/example_history.py              the last history comes in, and 45 example days before it
    python tools/example_history.py --days 80    more of them (90 is as long as PcPiper keeps anything)
    python tools/example_history.py --undo       takes all example days out again

Each example moment is the average of two real ones from about the same time of day, made a little larger or
smaller. They lie only before the first real moment, so nothing real is changed, and a copy of the history is
made first. PcPiper may stay open. This file is not part of the program.
"""
import argparse, json, math, os, random, sqlite3, sys, time
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
OLD = HERE / "output" / "data" / "whoisthere.db"
OWN = Path(os.environ.get("LOCALAPPDATA", ".")) / "PcPiper" / "whoisthere.db"
FINE, COARSE, HOUR, DAY = 60, 600, 3600, 86400
MARK = "exampleUntil"  # everything before this moment is made up
TIMES = {"host_use": "ts", "app_use": "ts", "talk": "ts", "app_time": "ts", "part": "ts", "event": "ts"}


def bring(db, old):
    """What the older history has from before the first moment of this one."""
    db.execute("ATTACH ? AS old", (f"file:{old.as_posix()}?mode=ro",))
    if db.execute("SELECT COUNT(*) FROM old.sqlite_master WHERE name = 'host_use'").fetchone()[0] == 0:
        return 0
    first = db.execute("SELECT COALESCE(MIN(ts), 1e12) FROM main.host_use").fetchone()[0]
    db.execute("INSERT OR IGNORE INTO main.app(key, title, path, publisher, version, stamp, first_net, ports) SELECT key, title, path, publisher, version, stamp, first_net, ports FROM old.app")
    ids = "(SELECT n.id FROM old.app o JOIN main.app n ON n.key = o.key WHERE o.id = t.app)"
    n = 0
    for table in TIMES:
        cols = [r[1] for r in db.execute(f"PRAGMA main.table_info({table})") if not (table == "event" and r[1] == "id")]
        take = ", ".join(ids if c == "app" else f"t.{c}" for c in cols)
        also = f" AND {ids} IS NOT NULL" if "app" in cols else ""
        n += db.execute(f"INSERT OR IGNORE INTO main.{table}({', '.join(cols)}) SELECT {take} FROM old.{table} t WHERE t.ts < ?{also}", (first,)).rowcount
    return n


class Life:
    """How busy the computer is at a moment: the hour, the day of the week and the mood of the day."""

    def __init__(self, seed):
        self.seed = seed

    def dice(self, *what):
        return random.Random(f"{self.seed} {what}").random()

    def smooth(self, t, every, what):
        i, f = divmod(t / every, 1.0)
        f = f * f * (3 - 2 * f)
        return self.dice(what, int(i)) * (1 - f) + self.dice(what, int(i) + 1) * f

    def off(self, ts):
        """The computer is turned off: most nights, and now and then a whole day."""
        t = time.localtime(ts)
        day = ts // DAY
        start, end = 1 + 2.5 * self.dice("bed", day), 7 + 2.5 * self.dice("up", day)
        return self.dice("away", day) < 0.06 or (self.dice("night", day) < 0.7 and start <= t.tm_hour + t.tm_min / 60 < end)

    def busy(self, ts, kind):
        t = time.localtime(ts)
        h = t.tm_hour + t.tm_min / 60
        hour = 0.55 + 0.75 * math.exp(-((h - 21) / 3.2) ** 2) + 0.5 * math.exp(-((h - 14) / 3.5) ** 2)
        week = 1.25 if t.tm_wday in (4, 5) else 1.0
        mood = 0.5 + 1.1 * self.dice(kind, "day", ts // DAY)
        wave = 0.55 + 0.9 * self.smooth(ts, 5400, kind)
        burst = 1 + 3.5 * max(0.0, self.smooth(ts, 2700, kind + " burst") - 0.8) / 0.2
        return hour * week * mood * wave * burst


def near(real, ts, rnd):
    """Two real moments from about the same hour of the day."""
    h = time.localtime(ts).tm_hour
    for wide in range(0, 13):
        l = [m for d in {(h + wide) % 24, (h - wide) % 24} for m in real.get(d, ())]
        if len(l) > 3 or wide == 12 and l:
            return rnd.choice(l), rnd.choice(l)
    return None


def by_hour(moments):
    out = defaultdict(list)
    for ts in moments:
        out[time.localtime(ts).tm_hour].append(ts)
    return out


def mean(a, b, keys):
    """The rows of two moments, averaged. What only one of them has counts half, or is left out by chance."""
    for k in keys:
        x, y = a.get(k), b.get(k)
        yield k, [((p or 0) + (q or 0)) / 2 for p, q in zip(x or [0] * len(y), y or [0] * len(x))]


def fill(db, days, seed):
    now = int(time.time())
    life, rnd = Life(seed), random.Random(seed)
    first = db.execute("SELECT MIN(ts) FROM host_use").fetchone()[0]
    if first is None:
        sys.exit("There is no history yet. Let PcPiper run for some minutes first.")
    first = first // HOUR * HOUR
    begin = (now - min(days, 89) * DAY) // HOUR * HOUR
    counts = defaultdict(int)

    def put(table, rows):
        if rows:
            db.executemany(f"INSERT OR IGNORE INTO {table} VALUES({','.join('?' * len(rows[0]))})", rows)
            counts[table] += len(rows)

    # What everything used. The fine rows are kept for two days, the coarse ones for all of them.
    for step, start in ((COARSE, begin), (FINE, max(begin, now - 2 * DAY) // HOUR * HOUR)):
        hosts, apps = {}, defaultdict(dict)
        for ts, secs, top, *v in db.execute("SELECT ts, secs, cpu_max, cpu, ram, gpu, read, write, rx, tx FROM host_use WHERE step = ? AND secs > ?", (step, step * 0.5)):
            hosts[ts] = [top] + [x / secs for x in v]
        secs = dict(db.execute("SELECT ts, secs FROM host_use WHERE step = ?", (step,)))
        for ts, app, *v in db.execute("SELECT ts, app, cpu, ram, gpu, read, write, rx, tx FROM app_use WHERE step = ?", (step,)):
            if ts in hosts:
                apps[ts][app] = [x / secs[ts] for x in v]
        real = by_hour(hosts)
        host_rows, app_rows = [], []
        for ts in range(start // step * step, first, step):
            two = None if life.off(ts) else near(real, ts, rnd)
            if not two:
                continue
            a, b = two
            work, net, disk = life.busy(ts, "work"), life.busy(ts, "net"), life.busy(ts, "disk")
            h = [(p + q) / 2 for p, q in zip(hosts[a], hosts[b])]
            work = min(work, 92 / max(h[1], 0.1))
            scale = [work, 0.93 + 0.14 * life.smooth(ts, 20000, "ram"), min(work, 96 / max(h[3], 0.1)), disk, disk, net, net]
            v = [x * s * step for x, s in zip(h[1:], scale)]
            host_rows.append((step, ts, step, min(100.0, max(h[0] * work, v[0] / step * 1.15)), *v, 0.0))
            for app, x in mean(apps[a], apps[b], set(apps[a]) | set(apps[b])):
                # Not every app runs on every day.
                if (app in apps[a]) != (app in apps[b]) and life.dice("runs", app, ts // DAY) < 0.35:
                    continue
                own = 0.6 + 0.8 * life.dice("app", app, ts // (3 * HOUR))
                app_rows.append((step, ts, app, *[q * s * (1 if i == 1 else own) * step for i, (q, s) in enumerate(zip(x, scale))]))
            if len(app_rows) > 50000:
                put("app_use", app_rows); app_rows = []
        put("host_use", host_rows); put("app_use", app_rows)

    # Who talked with whom, by the hour, and by the minute for the last two days.
    for step, start in ((HOUR, begin), (FINE, max(begin, now - 2 * DAY) // HOUR * HOUR)):
        talks = defaultdict(dict)
        for ts, app, remote, ip, port, udp, rx, tx in db.execute("SELECT ts, app, remote, ip, port, udp, rx, tx FROM talk WHERE step = ?", (step,)):
            talks[ts][(app, remote, ip, port, udp)] = [rx, tx]
        real, rows = by_hour(talks), []
        for ts in range(start // step * step, first, step):
            two = None if life.off(ts) else near(real, ts, rnd)
            if not two:
                continue
            a, b = talks[two[0]], talks[two[1]]
            net = life.busy(ts, "net")
            for k, x in mean(a, b, set(a) | set(b)):
                if rnd.random() < 0.3:
                    continue
                own = net * math.exp(rnd.gauss(0, 0.5))
                rows.append((step, ts, *k, ts + int(step * 0.2 * rnd.random()), ts + int(step * (0.6 + 0.39 * rnd.random())), x[0] * own, x[1] * own))
            if len(rows) > 50000:
                put("talk", rows); rows = []
        put("talk", rows)

    # In front and in the background.
    times = defaultdict(dict)
    for ts, app, front, back in db.execute("SELECT ts, app, front, back FROM app_time"):
        times[ts][app] = [front, back]
    real, rows = by_hour(times), []
    for ts in range(begin, first, HOUR):
        two = None if life.off(ts) else near(real, ts, rnd)
        if not two:
            continue
        l = [(app, x[0] * (0.3 + 1.4 * rnd.random()), min(3600.0, x[1] * (0.8 + 0.4 * rnd.random()))) for app, x in mean(times[two[0]], times[two[1]], set(times[two[0]]) | set(times[two[1]]))]
        fit = min(1.0, 3500 / max(1.0, sum(x[1] for x in l)))
        rows += [(ts, app, f * fit, min(b, 3600 - f * fit)) for app, f, b in l]
    put("app_time", rows)

    # Each part of the computer: cards, disks, temperatures.
    parts = {ts: json.loads(d) for ts, d in db.execute("SELECT ts, data FROM part")}
    real, rows = by_hour(parts), []
    for ts in range(begin, first, COARSE):
        two = None if life.off(ts) else near(real, ts, rnd)
        if two:
            work = life.busy(ts, "work")
            rows.append((ts, json.dumps(blend(parts[two[0]], parts[two[1]], work), separators=(",", ":"))))
    put("part", rows)

    # The log.
    seen = db.execute("SELECT kind, app, detail FROM event").fetchall()
    rows = []
    for ts in range(begin, first, HOUR):
        if seen and not life.off(ts) and rnd.random() < 0.3:
            rows.append((ts + rnd.randrange(HOUR), *rnd.choice(seen)))
    db.executemany("INSERT INTO event(ts, kind, app, detail) VALUES(?, ?, ?, ?)", rows)
    counts["event"] += len(rows)
    # The made up lines are not news.
    db.execute("UPDATE setting SET value = (SELECT MAX(id) FROM event) WHERE key = 'seen'")
    db.execute("INSERT OR REPLACE INTO setting(key, value) VALUES(?, ?)", (MARK, str(first)))
    return counts, begin, first


def blend(a, b, work):
    """Averages two readings of any shape. Loads go up and down with the work, temperatures only a little."""
    def number(name, x, y):
        v = (x + y) / 2
        if name.startswith(("heat", "warm")):
            return round(v * (0.92 + 0.08 * min(work, 2.5)), 1)
        if name.startswith("vram"):
            return v
        v *= work
        return min(v, 100.0) if name.startswith(("busy", "load", "fan", "level", "core")) else v

    def go(name, x, y):
        if isinstance(x, dict) and isinstance(y, dict):
            return {k: go(k, x[k], y[k]) for k in x if k in y}
        if isinstance(x, list) and isinstance(y, list):
            # A list of whole numbers holds the cores, and must stay whole.
            whole = bool(x) and all(isinstance(v, int) for v in x + y)
            return [min(100, round((p + q) / 2 * work)) if whole else go(name, p, q) for p, q in zip(x, y)]
        return number(name, x, y) if isinstance(x, (int, float)) and isinstance(y, (int, float)) else x
    return go("", a, b)


def undo(db):
    mark = db.execute("SELECT value FROM setting WHERE key = ?", (MARK,)).fetchone()
    if not mark:
        return None
    n = sum(db.execute(f"DELETE FROM {t} WHERE ts < ?", (int(mark[0]),)).rowcount for t in TIMES)
    db.execute("DELETE FROM setting WHERE key = ?", (MARK,))
    return n


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--days", type=int, default=45)
    p.add_argument("--undo", action="store_true", help="take the example days out again")
    p.add_argument("--from", dest="old", type=Path, default=OLD, help="the older history")
    p.add_argument("--to", type=Path, default=OWN, help="the history of the installed PcPiper")
    p.add_argument("--seed", type=int, default=7, help="another number makes other days")
    a = p.parse_args()
    if not a.to.exists():
        sys.exit(f"{a.to} is not there. Install PcPiper and open it once.")
    db = sqlite3.connect(a.to.resolve().as_uri(), uri=True, timeout=20, isolation_level=None)
    # A copy of its own, also of what is not in the main file yet.
    if not a.undo:
        safe = a.to.with_name(f"whoisthere-before-example-{time.strftime('%Y%m%d-%H%M%S')}.db")
        copy = sqlite3.connect(safe); db.backup(copy); copy.close()
        print(f"Copy of the history: {safe}")
    try:
        db.execute("PRAGMA synchronous = NORMAL")
        old = a.old.exists() and a.old.resolve() != a.to.resolve()
        db.execute("BEGIN IMMEDIATE") if a.undo else None
        if a.undo:
            n = undo(db)
            db.execute("COMMIT")
            print("There are no example days." if n is None else f"{n:,} example rows are gone.")
            return
        if old:
            n = bring_in(db, a.old)
            print(f"From the older history: {n:,} rows")
        db.execute("BEGIN IMMEDIATE")
        undo(db)
        counts, begin, first = fill(db, a.days, a.seed)
        db.execute("COMMIT")
        day = lambda t: time.strftime("%d %b %Y, %H:%M", time.localtime(t))
        print(f"Example from {day(begin)} to {day(first)}: " + ", ".join(f"{n:,} {t}" for t, n in counts.items()))
        print("Look at it in PcPiper with Week, Month or a span you choose. --undo takes it out again.")
    except sqlite3.OperationalError as e:
        if db.in_transaction:
            db.execute("ROLLBACK")
        sys.exit(f"Nothing was changed: {e}. Close PcPiper and try again.")


def bring_in(db, old):
    # Example days of an earlier run must not count as the first real moment.
    mark = db.execute("SELECT value FROM setting WHERE key = ?", (MARK,)).fetchone()
    if mark:
        db.execute("BEGIN IMMEDIATE"); undo(db); db.execute("COMMIT")
    try:
        n = bring(db, old)
    finally:
        try:
            db.execute("DETACH old")
        except sqlite3.OperationalError:
            pass
    return n


if __name__ == "__main__":
    main()
