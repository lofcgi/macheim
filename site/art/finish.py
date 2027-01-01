"""Turns the raw renders into the small pictures used on the page, and draws the fires,
the tiling plank and stone textures, a crate and the speckled edge between sections.

  venv/bin/pip install pillow numpy
  venv/bin/python finish.py RENDER_FOLDER ../img
"""
import sys
import numpy as np
from PIL import Image
src, out = sys.argv[1:3]

def save(name, img, colors=128):
    img.convert('RGB').quantize(colors, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).save(f'{out}/{name}.png', optimize=True)

r = np.random.default_rng(1)
for n in ('gate-dark', 'gate-lit', 'gate-phone-dark', 'gate-phone-lit', 'camp-dark', 'camp-lit', 'shut', 'open', 'morning'):
    a = np.asarray(Image.open(f'{src}/{n}.png').convert('RGB')).astype(float); a += r.uniform(-1.6, 1.6, a.shape[:2])[..., None]  # a little noise hides color steps
    if n == 'open': a = a[130:320, 336:500]  # only the gateway differs from 'shut'
    Image.fromarray(np.clip(a, 0, 255).astype('uint8')).save(f'{out}/{n}.webp', quality=88, method=6)

# the goat's strips keep their hard edges
for n in ('idle', 'load', 'walk', 'pink', 'sleep', 'butt', 'wait', 'graze'):
    im = Image.open(f'{src}/goat-{n}.png').convert('RGBA'); a = np.asarray(im); q = Image.fromarray(a[..., :3]).quantize(63, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    i = np.asarray(q).copy(); i[a[..., 3] < 128] = 63; p = Image.fromarray(i, 'P'); p.putpalette((q.getpalette()[:189] + [0] * 189)[:189] + [0, 0, 0]); p.save(f'{out}/goat-{n}.png', optimize=True, transparency=63)

# one of the crates it carries
r = np.random.default_rng(3); c = Image.new('RGB', (18, 16)); px = c.load()
for y in range(16):
    for x in range(18):
        edge = x < 2 or x > 15 or y < 2 or y > 13; k = r.uniform(0.9, 1.08) * (0.6 if y % 4 == 1 and not edge else 1) * (1.12 if y < 2 else 1) * (0.8 if x > 15 else 1); px[x, y] = tuple(int(v * k) for v in ((120, 80, 44) if edge else (176, 122, 66)))
        if x in (8, 9): px[x, y] = tuple(int(v * k) for v in (206, 168, 104))
c.save(f'{out}/crate.png', optimize=True)

# fire: heat rises, cools and drifts; each frame is one step
PAL = [(0, 0, 0, 0), (122, 34, 14, 200), (184, 58, 18, 235), (226, 98, 24, 255), (246, 150, 42, 255), (253, 203, 88, 255), (255, 240, 180, 255)]
def fire(name, W, H, N, wide, cool, seed_no):
    r = np.random.default_rng(seed_no); heat = np.zeros((H, W)); strip = Image.new('RGBA', (W * N, H)); seed = np.exp(-((np.arange(W) - W / 2 + 0.5) / wide) ** 2)
    def step(heat):
        heat[-2:] = seed * r.uniform(0.75, 1.15, W); new = heat.copy()
        for y in range(H - 2):
            for x in range(W):
                d = r.integers(-1, 2); new[y, x] = max(0, heat[y + 1, min(W - 1, max(0, x + d))] - r.uniform(0.0, cool) - abs(x - W / 2 + 0.5) * 0.008)
        return new
    for _ in range(60): heat = step(heat)
    for f in range(N):
        heat = step(step(heat)); im = Image.new('RGBA', (W, H)); im.putdata([PAL[min(6, int(v * 6.6))] for v in heat.flatten()]); strip.paste(im, (f * W, 0))
    strip.save(f'{out}/{name}.png', optimize=True)
fire('flame', 16, 26, 12, 3.6, 0.085, 4)  # a torch
fire('fire', 30, 38, 12, 7.0, 0.062, 5)   # the camp fire

# planks: eight boards, each with its own tone, grain and nails; tiles both ways
r = np.random.default_rng(12); PW, PH, B = 192, 128, 16
img = np.zeros((PH, PW, 3)); base = np.array([54, 43, 34.0])
for b in range(PH // B):
    tone, off = r.uniform(0.82, 1.14), r.integers(0, PW); grain = r.uniform(0.86, 1.1, B); knots = r.uniform(0, 1, (B, PW)); cut = r.integers(0, PW)
    smear = np.cumsum(r.normal(0, 1, (B, PW)), 1); smear -= np.linspace(0, 1, PW) * smear[:, -1:]; smear /= np.abs(smear).max()
    for y in range(B):
        k = tone * grain[y] * (1 + 0.10 * smear[y]) * np.where(knots[y] < 0.015, 0.72, 1)
        if y == 0: k = k * 1.22
        if y >= B - 1: k = k * 0.42
        line = base * k[:, None]; line[cut] *= 0.45; line[(cut + 1) % PW] *= 1.15
        if y in (4, 11): line[(cut + 4) % PW] *= 0.35; line[(cut - 4) % PW] *= 0.35
        img[b * B + y] = line
save('planks', Image.fromarray(np.clip(img, 0, 255).astype('uint8')), 32)

# stone: pale granite with specks, soft patches and a few cracks; tiles both ways
r = np.random.default_rng(30); S = 160
def soft(n):
    g = r.uniform(-1, 1, (n, n)); g = np.pad(g, (0, 1), mode='wrap'); t = np.linspace(0, n, S, endpoint=False); i = t.astype(int); f = t - i; f = f * f * (3 - 2 * f)
    rows = g[:, i] * (1 - f) + g[:, i + 1] * f; return rows[i] * (1 - f)[:, None] + rows[i + 1] * f[:, None]
k = 1 + 0.045 * soft(5) + 0.03 * soft(20) + r.uniform(-0.028, 0.028, (S, S)); k = np.where(r.uniform(0, 1, (S, S)) < 0.03, k * 0.90, k); k = np.where(r.uniform(0, 1, (S, S)) < 0.02, k * 1.06, k)
for _ in range(3):
    x, y = r.uniform(0, S, 2); a = r.uniform(0, 6.3)
    for _ in range(46): a += r.normal(0, 0.45); x += np.cos(a); y += np.sin(a); k[int(y) % S, int(x) % S] *= 0.86; k[int(y + 1) % S, int(x) % S] *= 1.04
save('stone', Image.fromarray(np.clip(np.array([190, 192, 178.0]) * k[..., None], 0, 255).astype('uint8')), 24)

# speckled edge: an ordered-dither ramp, solid at the bottom, used as a mask
B = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16
h = 20; ramp = np.array([[255 if (y + 0.5) / h > B[y % 4, x % 4] + 0.03 else 0 for x in range(4)] for y in range(h)], 'uint8')
Image.merge('LA', [Image.new('L', (4, h), 255), Image.fromarray(ramp)]).save(f'{out}/edge.png', optimize=True)
