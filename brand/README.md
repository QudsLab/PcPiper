# The logo of PcPiper

| File | For |
| --- | --- |
| `favicon.ico` | the tab of the browser (16, 32 and 48 points) |
| `icon-32.png`, `icon-192.png`, `icon-512.png`, `icon-1024.png` | the icon on its black tile, with round corners |
| `apple-touch-icon.png` | iPhone and iPad, 180 points |
| `icon-maskable-512.png` | Android, `"purpose": "maskable"` in the web manifest |
| `mushroom-512.png`, `mushroom-1024.png` | the mushroom alone, see-through, for a header or a hero |
| `mushroom-jump.webp` | it jumps, see-through, 512 points, works as a normal picture |
| `mushroom-jump.webm`, `mushroom-hop.webm`, `mushroom-turn.webm` | the films, see-through. Safari does not show them see-through; use the WebP there |
| `pcpiper-promo.mp4` | the film about PcPiper, 1920 x 1080, with sound |

```html
<link rel="icon" href="/favicon.ico" sizes="48x48">
<link rel="icon" href="/icon-192.png" type="image/png" sizes="192x192">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
```

The films are 500 points wide where the mushroom is, so the 1024 files are made larger from them. `python tools/logo.py` makes this folder anew.
