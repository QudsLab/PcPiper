# Draws the logo of PcPiper: tools/logo.svg for documents and app/icon.ico for Windows. Needs Pillow.
# The same outline stands in app/ui/kit.js, where the P takes the colour of the text.
import math, pathlib
from PIL import Image, ImageDraw
HERE = pathlib.Path(__file__).parent
W, H, BLUE, WHITE, DARK = 159, 125, '#1290ff', '#f8f8fa', '#0a0c10'
P = 'M68 1h46.5a44 44 0 0 1 0 88H82.5L72.5 124.5H44L61.5 61h53a16 16 0 0 0 0-32H68z'
SQUARES = [(32, .5, 19, 18.5), (.5, 19, 24.5, 23.5), (26, 42.5, 25, 24.5)]
def arc(cx, cy, r, a, b): return [(cx + r * math.cos(math.radians(a + (b - a) * i / 90)), cy + r * math.sin(math.radians(a + (b - a) * i / 90))) for i in range(91)]
OUTLINE = [(68, 1), *arc(114.5, 45, 44, -90, 90), (82.5, 89), (72.5, 124.5), (44, 124.5), (61.5, 61), *arc(114.5, 45, 16, 90, -90), (68, 29)]
def icon(size):
    n = size * 8; im = Image.new('RGBA', (n, n)); d = ImageDraw.Draw(im)
    d.rounded_rectangle((0, 0, n - 1, n - 1), n * .2, fill=DARK)
    k = n * (.8 if size < 32 else .7) / W; dx, dy = (n - W * k) / 2, (n - H * k) / 2
    d.polygon([(x * k + dx, y * k + dy) for x, y in OUTLINE], fill=WHITE)
    for x, y, w, h in SQUARES: d.rounded_rectangle((x * k + dx, y * k + dy, (x + w) * k + dx, (y + h) * k + dy), 2 * k, fill=BLUE)
    return im.resize((size, size), Image.LANCZOS)
if __name__ == '__main__':
    marks = ''.join(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2"/>' for x, y, w, h in SQUARES)
    (HERE / 'logo.svg').write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}"><style>path{{fill:#101418}}@media(prefers-color-scheme:dark){{path{{fill:{WHITE}}}}}</style><path d="{P}"/><g fill="{BLUE}">{marks}</g></svg>\n')
    sizes = [16, 20, 24, 32, 40, 48, 64, 256]; all_ = [icon(s) for s in sizes]
    all_[-1].save(HERE.parent / 'app' / 'icon.ico', sizes=[(s, s) for s in sizes], append_images=all_[:-1])
