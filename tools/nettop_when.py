"""macOS only: shows when each round of nettop arrives, through a pipe and through a terminal, and what a slow download adds up to."""
import os, pty, subprocess, time
CMD = ["/usr/bin/nettop", "-L", "0", "-n", "-x", "-s", "1", "-J", "bytes_in,bytes_out"]
load = subprocess.Popen(["curl", "-s", "--limit-rate", "300k", "-o", "/dev/null", "https://speed.cloudflare.com/__down?bytes=40000000"])
def look(name, fd, p):
    t = time.time(); rest = b""; print("==", name)
    while time.time() - t < 14:
        b = os.read(fd, 65536)
        if not b: break
        rest += b; *lines, rest = rest.split(b"\n"); at = time.time() - t
        heads = sum(b"bytes_in" in l for l in lines); mine = []; on = False
        for l in lines:
            if b"<->" not in l: on = l.startswith(b"curl.") or b",curl." in l
            elif on: mine.append(l.decode(errors="replace").strip())
        print(f"{at:6.2f} s  {len(b):6} bytes  {len(lines):4} lines  {heads} rounds  {mine}", flush=True)
    p.kill()
p = subprocess.Popen(CMD, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL); look("pipe", p.stdout.fileno(), p)
m, s = pty.openpty(); p = subprocess.Popen(CMD, stdout=s, stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL); os.close(s); look("terminal", m, p); load.kill()
