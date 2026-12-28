# Makes every form of the logo from three see-through films of a mushroom: logo.webm (it jumps on the spot), logo-hop.webm
# (it hops to the right) and logo-turn.webm (it turns round and hops back). Out come app/icon.ico for Windows,
# crates/ui/icons/logo.bin with all the pictures for the window and the installer, docs/logo.webp, a small one that moves,
# and the folder brand with files for a website. Needs Pillow, numpy, opencv and ffmpeg.
import io, math, pathlib, shutil, subprocess, tempfile
import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
HERE = pathlib.Path(__file__).parent; ROOT = HERE.parent
EACH, SIDE = 200, 600  # points of one picture in logo.bin, and of the square of the film that it shows
JUMP = (365, 846); TURN = (950, 702) # where the middle of the square stands and where it ends
STAGE = (30, 72, 1250, 702) # the part of the film on which it walks; its middle is the middle of the film, so left and right can be changed
STILL, LOOK, LAND = 5, 28, 70 # the pictures of the turn: until here it stands, from here it hops, from here it stands again

def pictures(film):
    with tempfile.TemporaryDirectory() as d:
        subprocess.run(['ffmpeg', '-v', 'error', '-c:v', 'libvpx-vp9', '-i', str(HERE / film), '-pix_fmt', 'rgba', f'{d}/%02d.png'], check=True)
        return [Image.open(p).convert('RGBA').copy() for p in sorted(pathlib.Path(d).glob('*.png'))]
def small(im, size):
    """Made smaller with the colours weighed by what is seen of them, so no dark or light rim comes up."""
    return im.convert('RGBa').resize((size, size), Image.LANCZOS).convert('RGBA')
def cut(im, at): x, y = at; return im.crop((x - SIDE // 2, y - SIDE, x + SIDE // 2, y))
def flip(im): return im.transpose(Image.FLIP_LEFT_RIGHT)
def pose(t):
    """How the film moves the mushroom at picture `t` of the hop: the same numbers it was made with, also between two pictures."""
    f = min(max(t - LOOK, 0), 42); keys = [(0, 0, 0), (9, .10, -4), (14, -.08, 7), (20, -.03, 3), (27, -.05, -4), (31, .11, 1), (36, -.025, 0), (42, 0, 0)]
    for a, b in zip(keys, keys[1:]):
        if f <= b[0]: u = (f - a[0]) / (b[0] - a[0]); u = u * u * (3 - 2 * u); flat, lean = (a[i] + (b[i] - a[i]) * u for i in (1, 2)); break
    u = min(1, max(0, (f - 13) / 15)); r = math.radians(-lean); c, s = math.cos(r), math.sin(r); m = np.array([[c, -s], [s, c]]) @ np.diag([1 + flat, 1 - flat])
    return m, np.array([950 - 620 * u, 690 - 340 * u * (1 - u)])
def moved(im, a, b):
    """The mushroom of picture `a` where it is at `b`."""
    (m, at), (n, to) = pose(a), pose(b); k = n @ np.linalg.inv(m); return cv2.warpAffine(np.asarray(im.convert('RGBa')).astype(np.float32), np.c_[k, to - k @ at], im.size, flags=cv2.INTER_CUBIC)
def between(a, b, t):
    """The picture in the middle of two: both are moved to where the mushroom is then, so nothing is seen twice."""
    x, y = (np.asarray(p.convert('RGBa')).astype(np.float32) for p in (a, b)) if t < LOOK else (moved(a, t, t + .5), moved(b, t + 1, t + .5))
    return Image.fromarray(np.clip((x + y) / 2, 0, 255).round().astype('uint8'), 'RGBa').convert('RGBA')
def walk(film):
    """It stands at the right, turns round, hops to the left and stands there: sixty pictures a second. The way back is the same with left and right changed."""
    film = [film[0]] * STILL + film[STILL:LAND] + [flip(film[0])] * (len(film) - LAND); out = []
    for t, p in enumerate(film): n = film[t + 1] if t + 1 < len(film) else p; out += [p, p if n is p else between(p, n, t)]
    return out
def box(v, r):
    for a in (0, 1): t = np.concatenate([np.zeros_like(v.take([0], a)), np.cumsum(v, a)], a); n = v.shape[a]; i = np.arange(n); v = (t.take(np.minimum(i + r + 1, n), a) - t.take(np.maximum(i - r, 0), a)) / (2 * r + 1)
    return v
def packed(im, size=(EACH, EACH)):
    """Colours above, what is seen of them below, in one JPEG: a tenth of a PNG. The colours run on outside, so the rim stays clean."""
    a = np.asarray(im.convert('RGBa').resize(size, Image.LANCZOS).convert('RGBA'), float); c, s = a[..., :3], a[..., 3:] / 255; k, w = c * s, s.copy()
    for r in (2, 4, 8, 16, 32):
        m, n = box(c * s, r), box(s, r); k, w = np.where(w > .5, k, m), np.where(w > .5, w, n)
    c = np.where(s > .5, c, k / np.maximum(w, 1e-4)); o = np.vstack([c, np.repeat(s * 255, 3, 2)]); b = io.BytesIO(); Image.fromarray(np.clip(o, 0, 255).astype('uint8')).save(b, 'JPEG', quality=86, optimize=True); return b.getvalue()
def square(im):
    x0, y0, x1, y1 = im.getchannel('A').point(lambda v: 255 * (v > 100)).getbbox(); n = max(x1 - x0, y1 - y0); x, y = (x0 + x1 - n) // 2, (y0 + y1 - n) // 2; return im.crop((x, y, x + n, y + n))
def tile(im, size):
    """The mushroom on a black ground, so it is seen on every taskbar."""
    n = size * max(4, 512 // size); yy = np.mgrid[0:n, 0:n][0] / n; mask = Image.new('L', (n, n)); e = max(n * .006, 1); ImageDraw.Draw(mask).rounded_rectangle((e, e, n - 1 - e, n - 1 - e), n * .235, fill=255)
    t = np.asarray(mask, float) / 255; soft = np.asarray(mask.filter(ImageFilter.GaussianBlur(n * (.008 if size > 48 else .02))), float) / 255
    edge = (np.clip((1 - soft) * 2, 0, 1) * t)[..., None]; back = (np.clip(.4 - yy, 0, 1) * 60)[..., None] + 6; back = np.repeat(back + (190 - back) * edge * .6, 3, 2)
    out = Image.fromarray(np.dstack([back, t * 255]).astype('uint8'), 'RGBA'); w = int(n * (.74 if size > 48 else .84)); m = square(im); m = m.convert('RGBa').resize((w, w), Image.LANCZOS).convert('RGBA')
    # Few points: brighter, else the face is lost.
    if size <= 48: a = np.asarray(m, float).copy(); up = 1.5 if size <= 24 else 1.3; c = a[..., :3]; a[..., :3] = np.where(c < 45, c * .4, np.clip(255 * (c / 255) ** (1 / up), 0, 255)); m = Image.fromarray(a.astype('uint8'), 'RGBA')
    out.alpha_composite(m, ((n - w) // 2, (n - w) // 2)); return small(out, size)
if __name__ == '__main__':
    all_ = pictures('logo.webm'); assert len(all_) == 48; still = all_[0]; to = ROOT / 'crates' / 'ui' / 'icons'
    # The jump and a look round, thirty pictures a second, then the way it walks while something loads. The first line says how long each picture is; 0: the same as the one before.
    turn = pictures('logo-turn.webm'); assert len(turn) == 76; way = walk(turn); size = tuple(round((STAGE[i + 2] - STAGE[i]) * EACH / SIDE) for i in (0, 1))
    parts = [packed(cut(p, JUMP)) for p in all_] + [packed(cut(p, TURN)) for p in turn[STILL - 1:LOOK]] + [b'' if n and p is way[n - 1] else packed(p.crop(STAGE), size) for n, p in enumerate(way)]
    (to / 'logo.bin').write_bytes((' '.join(str(len(b)) for b in parts) + '\n').encode() + b''.join(parts))
    sizes = [16, 20, 24, 32, 40, 48, 64, 256]; icons = [tile(still, s) for s in sizes]; icons[-1].save(ROOT / 'app' / 'icon.ico', sizes=[(s, s) for s in sizes], append_images=icons[:-1])
    # It rests for a moment between two jumps.
    show = [small(cut(p, JUMP), 256) for p in all_]; show[0].save(ROOT / 'docs' / 'logo.webp', save_all=True, append_images=show[1:], duration=[33] * (len(show) - 1) + [2500], loop=0, quality=80, method=6)
    # For a website.
    out = ROOT / 'brand'; out.mkdir(exist_ok=True); m = square(still)
    for n in (512, 1024): e = round(n * .92); i = Image.new('RGBA', (n, n)); i.alpha_composite(small(m, e), ((n - e) // 2, (n - e) // 2)); i.save(out / f'mushroom-{n}.png', optimize=True)
    for n in (32, 192, 512, 1024): tile(still, n).save(out / f'icon-{n}.png', optimize=True)
    # These two are cut round by the system itself, so the black reaches every edge.
    for name, n, part in (('apple-touch-icon', 180, .72), ('icon-maskable-512', 512, .60)): i = Image.new('RGBA', (n, n), (10, 10, 11, 255)); e = round(n * part); i.alpha_composite(small(m, e), ((n - e) // 2, (n - e) // 2)); i.convert('RGB').save(out / f'{name}.png', optimize=True)
    fav = [tile(still, s) for s in (16, 32, 48)]; fav[-1].save(out / 'favicon.ico', sizes=[(s, s) for s in (16, 32, 48)], append_images=fav[:-1])
    show = [small(cut(p, JUMP), 512) for p in all_]; show[0].save(out / 'mushroom-jump.webp', save_all=True, append_images=show[1:], duration=[33] * (len(show) - 1) + [2500], loop=0, quality=88, method=2)
    for a, b in (('logo.webm', 'mushroom-jump.webm'), ('logo-hop.webm', 'mushroom-hop.webm'), ('logo-turn.webm', 'mushroom-turn.webm')): shutil.copy(HERE / a, out / b)
