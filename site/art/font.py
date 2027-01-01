"""Builds fonts/macheim-carve.woff2, the lettering used for headings.

Every letter is a few straight cuts, drawn here as lines. Each cut becomes a ridge with
flat faces, and the faces are sorted into eight directions. Each direction is one color
layer, so the page can light the letters from any side with font-palette.

  python3 -m venv venv && venv/bin/pip install fonttools brotli shapely scipy
  venv/bin/python font.py ../fonts/macheim-carve.woff2
"""
import math, random, sys
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from scipy.spatial import Voronoi
from shapely.geometry import LineString, Point, Polygon
from shapely.ops import unary_union

CAP, W = 700, 108
# x runs right, y runs up. A letter is (width, [line, line, ...]).
L = {
 'A': (430, [[(40, 0), (215, 700), (390, 0)], [(110, 170), (318, 262)]]),
 'B': (400, [[(75, 0), (75, 700)], [(75, 672), (325, 535), (75, 372)], [(75, 372), (350, 190), (75, 30)]]),
 'C': (385, [[(345, 565), (215, 680), (75, 520), (75, 180), (215, 20), (345, 135)]]),
 'D': (420, [[(75, 0), (75, 700)], [(75, 672), (350, 460), (350, 240), (75, 28)]]),
 'E': (355, [[(75, 0), (75, 700)], [(75, 665), (320, 610)], [(75, 385), (285, 335)], [(75, 40), (325, 92)]]),
 'F': (345, [[(75, 0), (75, 700)], [(75, 665), (325, 605)], [(75, 380), (285, 328)]]),
 'G': (415, [[(345, 575), (215, 680), (75, 520), (75, 180), (215, 20), (350, 150), (350, 330), (225, 300)]]),
 'H': (440, [[(75, 0), (75, 700)], [(365, 0), (365, 700)], [(75, 405), (365, 300)]]),
 'I': (150, [[(75, 0), (75, 700)]]),
 'J': (290, [[(215, 700), (215, 150), (125, 25), (30, 110)]]),
 'K': (405, [[(75, 0), (75, 700)], [(350, 690), (85, 330)], [(155, 425), (365, 0)]]),
 'L': (330, [[(75, 0), (75, 700)], [(75, 40), (305, 95)]]),
 'M': (520, [[(75, 0), (75, 672), (260, 330), (445, 672), (445, 0)]]),
 'N': (440, [[(75, 0), (75, 672), (365, 28), (365, 700)]]),
 'O': (440, [[(220, 680), (75, 510), (75, 190), (220, 20), (365, 190), (365, 510), (220, 680), (75, 510)]]),
 'P': (385, [[(75, 0), (75, 700)], [(75, 672), (335, 510), (75, 315)]]),
 'Q': (440, [[(220, 680), (75, 510), (75, 190), (220, 20), (365, 190), (365, 510), (220, 680), (75, 510)], [(235, 190), (400, -40)]]),
 'R': (400, [[(75, 0), (75, 700)], [(75, 672), (335, 520), (75, 345)], [(165, 390), (365, 0)]]),
 'S': (375, [[(325, 580), (205, 678), (75, 545), (315, 195), (190, 22), (50, 125)]]),
 'T': (390, [[(195, 0), (195, 700)], [(20, 605), (195, 678), (370, 605)]]),
 'U': (430, [[(75, 700), (75, 170), (215, 22), (355, 170), (355, 700)]]),
 'V': (410, [[(35, 700), (205, 20), (375, 700)]]),
 'W': (560, [[(35, 700), (165, 25), (280, 470), (395, 25), (525, 700)]]),
 'X': (400, [[(45, 700), (355, 0)], [(355, 700), (45, 0)]]),
 'Y': (390, [[(30, 700), (195, 345), (360, 700)], [(195, 345), (195, 0)]]),
 'Z': (380, [[(45, 640), (330, 672), (55, 28), (345, 62)]]),
 '0': (400, [[(200, 680), (72, 520), (72, 180), (200, 20), (328, 180), (328, 520), (200, 680), (72, 520)]]),
 '1': (240, [[(150, 0), (150, 680), (30, 560)]]),
 '2': (370, [[(50, 560), (180, 678), (310, 540), (55, 34), (335, 62)]]),
 '3': (365, [[(50, 640), (300, 672), (150, 420), (310, 235), (180, 22), (40, 120)]]),
 '4': (400, [[(265, 0), (265, 672), (45, 215), (370, 255)]]),
 '5': (365, [[(300, 672), (85, 640), (75, 385), (215, 420), (315, 230), (190, 22), (45, 110)]]),
 '6': (385, [[(290, 675), (75, 330), (75, 170), (195, 22), (318, 175), (215, 370), (85, 290)]]),
 '7': (350, [[(40, 640), (315, 672), (120, 0)]]),
 '8': (390, [[(195, 678), (75, 545), (315, 180), (195, 22), (75, 180), (315, 545), (195, 678), (75, 545)]]),
 '9': (385, [[(95, 25), (310, 370), (310, 530), (190, 678), (68, 525), (170, 330), (300, 410)]]),
 '.': (150, [[(75, 0), (75, 74)]]), ',': (150, [[(85, 80), (45, -80)]]), ':': (150, [[(75, 60), (75, 134)], [(75, 400), (75, 474)]]),
 "'": (140, [[(80, 700), (60, 520)]]), '\u2019': (140, [[(80, 700), (60, 520)]]), '-': (290, [[(45, 285), (245, 325)]]),
 '?': (345, [[(45, 575), (170, 678), (295, 545), (165, 330), (165, 205)], [(165, 0), (165, 70)]]), '!': (150, [[(75, 210), (75, 700)], [(75, 0), (75, 74)]]),
 '/': (330, [[(40, -40), (290, 720)]]), '&': (450, [[(400, 0), (110, 560), (215, 678), (310, 560), (75, 210), (190, 22), (390, 300)]]), '+': (360, [[(180, 160), (180, 520)], [(20, 320), (340, 360)]]),
}
# Younger Futhark, long-branch
R = {
 '\u16A0': (330, [[(75, 0), (75, 700)], [(75, 330), (240, 480), (240, 700)], [(75, 160), (320, 380), (320, 620)]]), '\u16A2': (360, [[(75, 0), (75, 690), (300, 420), (300, 0)]]),
 '\u16A6': (300, [[(75, 0), (75, 700)], [(75, 530), (255, 350), (75, 170)]]), '\u16AC': (300, [[(150, 0), (150, 700)], [(40, 500), (260, 400)], [(40, 330), (260, 230)]]),
 '\u16B1': (330, [[(75, 0), (75, 690), (275, 540), (90, 370), (290, 0)]]), '\u16B4': (330, [[(75, 0), (75, 700)], [(75, 280), (280, 640)]]),
 '\u16BC': (400, [[(200, 0), (200, 700)], [(60, 520), (340, 180)], [(340, 520), (60, 180)]]), '\u16BE': (300, [[(150, 0), (150, 700)], [(40, 430), (260, 270)]]),
 '\u16C1': (150, [[(75, 0), (75, 700)]]), '\u16C5': (300, [[(150, 0), (150, 700)], [(40, 270), (260, 430)]]), '\u16CB': (330, [[(75, 700), (75, 300), (255, 420), (255, 0)]]),
 '\u16CF': (340, [[(170, 0), (170, 690)], [(30, 500), (170, 690), (310, 500)]]), '\u16D2': (330, [[(75, 0), (75, 700)], [(75, 680), (280, 530), (75, 365), (280, 180), (75, 20)]]),
 '\u16D8': (360, [[(180, 0), (180, 700)], [(40, 700), (180, 400), (320, 700)]]), '\u16DA': (280, [[(75, 0), (75, 690), (250, 480)]]), '\u16E6': (360, [[(180, 0), (180, 700)], [(40, 0), (180, 300), (320, 0)]]),
 '\u16EB': (170, [[(85, 310), (85, 380)]]), '\u16EC': (170, [[(85, 180), (85, 250)], [(85, 450), (85, 520)]]),
}

def cut(line, rnd):
    """One tool cut: a bar with a pointed, slightly uneven end."""
    pts = [(x + rnd.uniform(-5, 5), y + rnd.uniform(-5, 5)) for x, y in line]
    body = LineString(pts).buffer(W / 2, cap_style='flat', join_style='mitre', mitre_limit=2.4)
    parts = [body]
    for (x, y), (a, b) in ((pts[0], pts[1]), (pts[-1], pts[-2])):
        d = math.hypot(x - a, y - b); ux, uy = (x - a) / d, (y - b) / d; k = W * 0.30; s = rnd.uniform(-0.14, 0.14) * W
        parts.append(Polygon([(x - uy * W / 2 - ux, y + ux * W / 2 - uy), (x + ux * k - uy * s, y + uy * k + ux * s), (x + uy * W / 2 - ux, y - ux * W / 2 - uy)]))
    return unary_union(parts)

def polys(g): return [p for p in getattr(g, 'geoms', [g]) if p.geom_type == 'Polygon' and p.area > 30]

def voronoi(pts):
    far = [(-9e3, -9e3), (9e3, -9e3), (-9e3, 9e3), (9e3, 9e3)]
    v = Voronoi(pts + far)
    for i in range(len(pts)): yield i, Polygon([v.vertices[k] for k in v.regions[v.point_region[i]]])

def faces(shape):
    """Split a shape into the faces of a ridge: each point belongs to its nearest edge."""
    out = [[] for _ in range(8)]
    jig = random.Random(5)
    for poly in polys(shape.simplify(1.5)):
        edges = []
        for ring in [poly.exterior, *poly.interiors]:
            c = list(ring.coords)
            for a, b in zip(c, c[1:]): edges.append((a, b, ring is poly.exterior))
        ccw = poly.exterior.is_ccw; pts, own = [], []
        for i, (a, b, ext) in enumerate(edges):
            n = max(2, int(math.dist(a, b) / 9))
            for k in range(n):
                t = (k + 0.5) / n; pts.append((a[0] + (b[0] - a[0]) * t + jig.uniform(-.2, .2), a[1] + (b[1] - a[1]) * t + jig.uniform(-.2, .2))); own.append(i)
        cells = [[] for _ in edges]
        for i, cell in voronoi(pts): cells[own[i]].append(cell)
        for i, (a, b, ext) in enumerate(edges):
            if not cells[i]: continue
            mid, d = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2), math.dist(a, b)
            nx, ny = (b[1] - a[1]) / d, -(b[0] - a[0]) / d
            if poly.contains(Point(mid[0] + nx * 0.5, mid[1] + ny * 0.5)): nx, ny = -nx, -ny
            sector = round(math.atan2(ny, nx) / (math.pi / 4)) % 8
            out[sector] += polys(unary_union([c.buffer(0.05) for c in cells[i]]).intersection(poly).simplify(2.2))
    return [polys(unary_union(f)) if f else [] for f in out]

def glyph(ps):
    pen = TTGlyphPen(None)
    for p in ps:
        for ring, cw in [(p.exterior, True)] + [(r, False) for r in p.interiors]:
            c = [(round(x), round(y)) for x, y in ring.coords][:-1]
            if ring.is_ccw == cw: c = c[::-1]
            if len(c) < 3: continue
            pen.moveTo(c[0]); [pen.lineTo(q) for q in c[1:]]; pen.closePath()
    return pen.glyph()

def main(path):
    glyphs, metrics, cmap, layers = {'.notdef': glyph([]), 'space': glyph([])}, {'.notdef': (300, 0), 'space': (190, 0)}, {32: 'space', 160: 'space'}, {}
    for ch, (adv, lines) in {**L, **R}.items():
        rnd = random.Random(ord(ch) * 7 + 1); name = f'u{ord(ch):04X}'; shape = unary_union([cut(l, rnd) for l in lines])
        glyphs[name] = glyph(polys(shape)); metrics[name] = (adv, 0); cmap[ord(ch)] = name; stack = [(name, 8)]
        for s, f in enumerate(faces(shape)):
            if f: glyphs[f'{name}.f{s}'] = glyph(f); metrics[f'{name}.f{s}'] = (adv, 0); stack.append((f'{name}.f{s}', s))
        layers[name] = stack
        if 'A' <= ch <= 'Z': cmap[ord(ch.lower())] = name
    fb = FontBuilder(1000, isTTF=True); fb.setupGlyphOrder(list(glyphs)); fb.setupCharacterMap(cmap); fb.setupGlyf(glyphs)
    fb.setupHorizontalMetrics({k: (a, fb.font['glyf'][k].xMin if fb.font['glyf'][k].numberOfContours else 0) for k, (a, _) in metrics.items()})
    fb.setupHorizontalHeader(ascent=820, descent=-180); fb.setupOS2(sTypoAscender=820, sTypoDescender=-180, usWinAscent=820, usWinDescent=180, sCapHeight=CAP)
    fb.setupNameTable({'familyName': 'Macheim Carve', 'styleName': 'Regular', 'licenseDescription': 'MIT, part of Macheim'}); fb.setupPost()
    hexc = lambda h: tuple(int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)) + (1.0,)
    # palette entries: faces toward E, NE, N, NW, W, SW, S, SE, then the base under the seams
    night = ['FFC065', 'FFE3AE', 'E9E4D0', 'A9BDB8', '6C8B8C', '42605F', '5B4B38', 'C27A35', 'A98A5C']
    ink = ['4A3626', '6A4C33', '7A5A3E', '4A3A2E', '33291F', '1F1914', '241B14', '35271C', '3B2D21']
    fb.setupCOLR(layers); fb.setupCPAL([[hexc(c) for c in night], [hexc(c) for c in ink]])
    fb.font.flavor = 'woff2'; fb.save(path); print(path, len(glyphs), 'glyphs')

main(sys.argv[1])
