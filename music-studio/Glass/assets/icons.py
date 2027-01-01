"""Convert the bundled Lucide SVG strokes to normalized egui paths at design time."""
from pathlib import Path
from fontTools.svgLib.path import parse_path
from fontTools.pens.basePen import BasePen
from xml.etree import ElementTree as ET
import math

class Curves(BasePen):
    def __init__(self):
        super().__init__(None)
        self.lines = []
    def _moveTo(self, p): self.lines.append([p])
    def _lineTo(self, p): self.lines[-1].append(p)
    def _curveToOne(self, a,b,c):
        start = self.lines[-1][-1]
        for j in range(1,9):
            t = j/8
            u = 1-t
            self._lineTo(tuple(u**3*x+3*u*u*t*y+3*u*t*t*z+t**3*w for x,y,z,w in zip(start,a,b,c)))
    def _closePath(self):
        if self.lines[-1][-1] != self.lines[-1][0]:
            self._lineTo(self.lines[-1][0])

root = Path(__file__).parent
with (root.parent/'src'/'icons.rs').open('w') as out:
    print('// Generated from Lucide SVG files by assets/icons.py. See assets/Lucide-LICENSE.txt.',file=out)
    print('pub type Paths = &\'static [&\'static [(f32,f32)]];',file=out)
    for svg in sorted(root.glob('*.svg')):
        pen=Curves()
        for element in ET.parse(svg).getroot():
            tag = element.tag.split('}')[-1]
            attrs = element.attrib
            if tag == 'path': parse_path(attrs['d'],pen)
            elif tag == 'line': parse_path('M{x1} {y1} L{x2} {y2}'.format(**attrs),pen)
            elif tag == 'circle':
                x,y,r=[float(attrs[k]) for k in ('cx','cy','r')]
                pen.lines.append([(x+r*math.cos(i*math.pi/16),y+r*math.sin(i*math.pi/16)) for i in range(33)])
            elif tag == 'rect':
                x,y,w,h,r=[float(attrs[k]) for k in ('x','y','width','height','rx')]
                arc = f'a{r} {r} 0 0 1 '
                parse_path(f'M{x+r} {y}h{w-2*r}{arc}{r} {r}v{h-2*r}{arc}{-r} {r}h{2*r-w}{arc}{-r} {-r}v{2*r-h}{arc}{r} {-r}z',pen)
            else: raise ValueError(tag)
        print('pub const '+svg.stem.upper().replace('-','_')+': Paths = &[',file=out)
        for line in pen.lines:
            print('    &['+','.join(f'({(x-12)/24:.5f},{(y-12)/24:.5f})' for x,y in line)+'],',file=out)
        print('];',file=out)
