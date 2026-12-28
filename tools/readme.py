# Makes the two moving pictures of the README. docs/pcpiper.gif: the mushroom hops to and fro over a line of traffic.
# docs/tour.gif: the real program with made up numbers, from pictures in a folder that is told:
#   python tools/readme.py <folder>    m01.png… the map, s01.png… a speed test, and traffic, packets and vpn.png, 1280x800 each.
# Without a folder only the first one is made. Needs what logo.py needs.
import math, pathlib, subprocess, sys, tempfile
import numpy as np
from PIL import Image, ImageDraw, ImageFont
import logo
ROOT = pathlib.Path(__file__).parent.parent; FONTS = ROOT / 'crates' / 'ui' / 'fonts'
W, H, X = 1000, 330, 2 # the banner, and how much larger it is drawn
GROUND, RAISED, INK, SOFT, HAIR = (20, 26, 23), (27, 34, 31), (240, 243, 241), (152, 163, 157), (48, 58, 53)
LINE = [(46, 217, 145), (75, 150, 255), (154, 107, 255), (240, 140, 210)] # received
SENT = (120, 132, 150)

def gif(frames, times, to, colours=255, dots='bayer:bayer_scale=4'):
    """`times`: hundredths of a second for each picture. Only what changes is written again."""
    with tempfile.TemporaryDirectory() as d:
        d = pathlib.Path(d); text = ''
        for i, (f, t) in enumerate(zip(frames, times)): f.save(d / f'{i:04}.png', compress_level=1); text += f"file '{i:04}.png'\nduration {t / 100}\n"
        (d / 'list.txt').write_text(text + f"file '{i:04}.png'\n")
        subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'concat', '-i', 'list.txt', '-filter_complex', f'settb=1/100,split[a][b];[a]palettegen=max_colors={colours}:reserve_transparent=1:stats_mode=full[p];[b][p]paletteuse=dither={dots}:diff_mode=rectangle', '-fps_mode', 'passthrough', '-loop', '0', str(to)], cwd=d, check=True)
    print(to.name, len(frames), 'pictures', to.stat().st_size // 1024, 'KB')
def font(name, size, bold=None): return ImageFont.truetype(str(FONTS / name), size * X)
def wave(x, by): # goes round after one time, so the picture has no seam
    u = 2 * math.pi * x; return .5 + .5 * (.42 * math.sin(u * 2 + by) + .3 * math.sin(u * 3 + 1.3 * by) + .2 * math.sin(u * 7 + 2.1 * by) + .08 * math.sin(u * 13 + by))
def mixed(l, u): u = (u % 1) * len(l); i = int(u); a, b = l[i % len(l)], l[(i + 1) % len(l)]; return tuple(round(p + (q - p) * (u - i)) for p, q in zip(a, b))
def ground():
    """Lines of the same height, like the ground of the window."""
    y, x = np.mgrid[0:H * X, 0:W * X] / X; h = np.sin(x / 95 + 1.1 * np.sin(y / 70)) + np.cos(y / 62 + .9 * np.sin(x / 130)) + .5 * np.sin((x + y) / 85); g = np.hypot(*np.gradient(h)); k = np.abs((h * 2.2 + .5) % 1 - .5) / 2.2 / np.maximum(g, 1e-4)
    on = np.clip(1.6 - k, 0, 1)[..., None] * .55; return Image.fromarray((np.array(GROUND) * (1 - on) + np.array(HAIR) * on).astype('uint8')).convert('RGBA')
def banner():
    way = logo.walk(logo.pictures('logo-turn.webm')); way += [logo.flip(p) for p in way]; way = way[::4]; n = len(way); back = ground(); d = ImageDraw.Draw(back)
    d.text((52 * X, 44 * X), 'PcPiper', INK, font('SpaceGrotesk-Medium.ttf', 68))
    for i, s in enumerate(['See what every app on your computer', 'uses, and who it talks to.']): d.text((55 * X, (136 + i * 30) * X), s, INK, font('SpaceGrotesk-Regular.ttf', 23))
    mask = Image.new('L', (W * X, H * X)); ImageDraw.Draw(mask).rounded_rectangle((0, 0, W * X - 1, H * X - 1), 20 * X, fill=255); mask = mask.resize((W, H), Image.LANCZOS).point(lambda v: 255 * (v > 127)); out = []
    x0, y0, x1, y1 = logo.STAGE; high = 208; wide = round(high * (x1 - x0) / (y1 - y0)); mono = font('JetBrainsMono-Regular.ttf', 15)
    for k, p in enumerate(way):
        im = back.copy(); d = ImageDraw.Draw(im); t = k / n; low, tall, end = 306, 62, W - 130
        for by, ink, width in ((4.2, None, 1.6), (.4, LINE, 2.6)):
            at = [(x * X, (low - tall * (.16 + .84 * wave(x / W + t, by) if ink else .1 + .4 * wave(x / W + t, by))) * X) for x in range(0, end + 1, 2)]
            for i in range(0, len(at) - 1, 6): d.line(at[i:i + 8], mixed(ink, at[i][0] / X / W + t) if ink else SENT, round(width * X), 'curve')
            if ink: px, py = at[-1]; v = wave(end / W + t, by); d.ellipse((px - 5 * X, py - 5 * X, px + 5 * X, py + 5 * X), INK)
        d.text(((end + 16) * X, (low - 50) * X), f'{.3 + 4.5 * v:.1f} MB/s', INK, mono); d.text(((end + 16) * X, (low - 26) * X), 'received', SOFT, font('SpaceGrotesk-Regular.ttf', 14))
        im.alpha_composite(p.crop(logo.STAGE).convert('RGBa').resize((wide * X, high * X), Image.LANCZOS).convert('RGBA'), ((W - wide - 36) * X, 26 * X))
        im = im.resize((W, H), Image.LANCZOS); im.putalpha(mask); out.append(im)
    gif(out, [7] * n, ROOT / 'docs' / 'pcpiper.gif', 160, 'none')
def tour(src):
    def of(p): return Image.open(p).convert('RGB').resize((960, 600), Image.LANCZOS).convert('RGBA')
    src = pathlib.Path(src); frames, times = [], []
    for name, each in (('m[0-9][0-9]', 12), ('traffic', 260), ('s[0-9][0-9]', 10), ('packets', 260), ('vpn', 260)):
        l = sorted(src.glob(name + '.png')); frames += [of(p) for p in l]; times += [each] * len(l)
        if len(l) > 1: times[-1] = 90
    gif(frames, times, ROOT / 'docs' / 'tour.gif')
if __name__ == '__main__':
    banner()
    if len(sys.argv) > 1: tour(sys.argv[1])
