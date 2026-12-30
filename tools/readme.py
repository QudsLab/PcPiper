# Makes what moves in the README, and its signs.
#   docs/logo.webp    the mushroom looks to the left, and to the right again. See-through.
#   docs/icons        the signs of the program in its green, seen on a light and on a dark page.
#   docs/pcpiper.mp4  the real program with made up numbers, from the film a debug build wrote (state `film` in native/src/tour.rs):
#                     python tools/readme.py <film.mkv>
# Needs what logo.py needs.
import pathlib, re, subprocess, sys
import logo
ROOT = pathlib.Path(__file__).parent.parent; DOCS = ROOT / 'docs'
SIGNS = 'traffic map apps log system firewall vpn tunnel disk packets screen speed ai lock record heat all small windows down file program'.split()

def looks():
    turn = [logo.small(logo.cut(p, logo.TURN), 360) for p in logo.pictures('logo-turn.webm')[logo.STILL - 1:logo.LOOK]]
    # It stands and looks to the right, turns to the left, stays a while, and turns back.
    way = turn + turn[-2:0:-1]; times = [1800] + [36] * (len(turn) - 2) + [1300] + [36] * (len(turn) - 2)
    way[0].save(DOCS / 'logo.webp', save_all=True, append_images=way[1:], duration=times, loop=0, quality=84, method=6); print('logo.webp', len(way), 'pictures', (DOCS / 'logo.webp').stat().st_size // 1024, 'KB')
def signs():
    (DOCS / 'icons').mkdir(exist_ok=True)
    for n in SIGNS: s = (ROOT / 'crates' / 'ui' / 'icons' / f'{n}.svg').read_text(encoding='utf-8'); (DOCS / 'icons' / f'{n}.svg').write_text(re.sub(r'(stroke|fill)="(?!none)[^"]+"', r'\1="#1fae74"', s), encoding='utf-8', newline='\n')
def film(src):
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-i', src, '-vf', 'fps=30,scale=1920:1200:flags=lanczos,format=yuv420p', '-c:v', 'libx264', '-preset', 'slow', '-crf', '21', '-maxrate', '3M', '-bufsize', '6M', '-movflags', '+faststart', '-an', str(DOCS / 'pcpiper.mp4')], check=True); print('pcpiper.mp4', (DOCS / 'pcpiper.mp4').stat().st_size // 1024, 'KB')
if __name__ == '__main__':
    looks(); signs()
    if len(sys.argv) > 1: film(sys.argv[1])
