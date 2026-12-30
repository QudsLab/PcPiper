# The second half of pictures.sh: makes the pictures small and writes down which there are.
import hashlib, json, pathlib, re, sys
from PIL import Image, ImageFilter
ROOT = pathlib.Path(__file__).parent.parent; SITE = ROOT / 'docs' / 'site'; FROM = pathlib.Path(sys.argv[1])
ALL = [
    ('traffic', 'Traffic', 'What is received and sent, and who does it: apps, servers, kinds and countries.'),
    ('map', 'Map', 'Every country your apps talk to, right now or over a year.'),
    ('map-hidden', 'Map, hidden place', 'One press on "Hide me" and your own place is gone from the map.'),
    ('lines', 'Lines', 'Which app talks to which country, line by line.'),
    ('apps', 'Apps', 'Every app with its processor, memory, graphics, disk and network.'),
    ('app', 'One app', 'Its traffic, data limit, servers and processes in one place.'),
    ('log', 'Log', 'Every connection and event as a diary, with search.'),
    ('system', 'System', 'Processor, memory, graphics, disks, heat and network on one page.'),
    ('firewall', 'Firewall', 'A switch for each app, ads and trackers blocked, data limits and profiles.'),
    ('vpn', 'VPN', 'Tor, WireGuard, OpenVPN or a proxy, for the apps you choose.'),
    ('tunnel', 'Tunnels', 'A program of your PC gets an address in the internet, and you see who opens it.'),
    ('disk', 'Disk', 'Where the room went: the whole drive as a tree and as a map.'),
    ('packets', 'Packets', 'Every packet in plain words, kept as long as you want.'),
    ('screens', 'Screens', 'Brightness, colours and evening light of every screen.'),
    ('speed', 'Speed test', 'Cloudflare, Speedtest and Fast, one after another.'),
    ('settings', 'Settings', 'How long the history stays, updates, your place and AI access.'),
    ('small', 'Overlay', 'Speeds and temperatures on top of everything, as frosted glass.'),
    ('report', 'Report', 'Tells us what went wrong, and shows every word before it goes.'),
]
out = []
for name, title, about in ALL:
    one = {'name': name, 'title': title, 'about': about, 'sha256': {}}
    for theme in ('dark', 'light'):
        p = Image.open(FROM / theme / f'{name}.png').convert('RGBA')
        if name == 'small':
            # It is glass: here lies what would be behind it.
            w, h = p.width + 320, p.height + 240; g = Image.open(FROM / f'data-{theme}' / 'grounds' / '1.jpg').convert('RGBA'); k = max(w / g.width, h / g.height) * 2.2; g = g.resize((round(g.width * k), round(g.height * k)), 3); x, y = (g.width - w) // 2, (g.height - h) // 3; g = g.crop((x, y, x + w, y + h))
            at = (160, 120, 160 + p.width, 120 + p.height); soft = g.filter(ImageFilter.GaussianBlur(26)).crop(at); mask = Image.new('L', p.size, 0)
            from PIL import ImageDraw
            ImageDraw.Draw(mask).rounded_rectangle((0, 0, p.width - 1, p.height - 1), 16, fill=255); g.paste(soft, at[:2], mask); q = Image.new('RGBA', p.size, 0); q.paste(p, (0, 0), mask); g.alpha_composite(q, at[:2]); p = g
        to = SITE / theme / f'{name}.webp'; to.parent.mkdir(parents=True, exist_ok=True); p.convert('RGB').save(to, quality=88, method=6)
        one[theme] = f'{theme}/{name}.webp'; one['width'], one['height'] = p.size; one['sha256'][theme] = hashlib.sha256(to.read_bytes()).hexdigest()
    out.append(one)
version = re.search(r'^version = "([^"]+)"', (ROOT / 'Cargo.toml').read_text(encoding='utf-8'), re.M)[1]
(SITE / 'pictures.json').write_text(json.dumps({'version': version, 'pictures': out}, indent=1, ensure_ascii=False) + '\n', encoding='utf-8', newline='\n')
print(len(out), 'pictures twice,', sum(p.stat().st_size for p in SITE.rglob('*.webp')) // 1024, 'KB')
