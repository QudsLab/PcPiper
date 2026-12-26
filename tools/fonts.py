"""Makes the fonts of the native windows from the variable ones of Google Fonts:
  python tools/fonts.py <folder with SpaceGrotesk[wght].ttf as g.ttf and JetBrainsMono[wght].ttf as m.ttf>
Text drawn without the browser is a little thinner, so the weights are a little higher than their names say."""
import sys
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

NEEDED = list(range(0x20, 0x180)) + list(range(0x2010, 0x2030)) + [0x2190, 0x2191, 0x2192, 0x2193]
for source, weight, out, name, style in (('g', 440, 'SpaceGrotesk-Regular', 'Space Grotesk', 'Regular'), ('g', 540, 'SpaceGrotesk-Medium', 'Space Grotesk', 'Medium'), ('m', 520, 'JetBrainsMono-Regular', 'JetBrains Mono', 'Regular')):
    f = instantiateVariableFont(TTFont(f'{sys.argv[1]}/{source}.ttf'), {'wght': weight})
    f['OS/2'].usWeightClass = 500 if style == 'Medium' else 400
    n = f['name']
    for i in (16, 17, 25): n.removeNames(nameID=i)
    n.setName(name, 1, 3, 1, 0x409); n.setName('Regular', 2, 3, 1, 0x409); n.setName(f'{name} {style}', 4, 3, 1, 0x409); n.setName(out, 6, 3, 1, 0x409)
    if style == 'Medium': n.setName(f'{name} Medium', 1, 3, 1, 0x409); n.setName(name, 16, 3, 1, 0x409); n.setName('Medium', 17, 3, 1, 0x409)
    o = subset.Options(); o.layout_features = ['*']; o.name_IDs = ['*']; o.hinting = False
    s = subset.Subsetter(o); s.populate(unicodes=NEEDED); s.subset(f)
    f.save(f'crates/ui/fonts/{out}.ttf')
