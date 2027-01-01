// Draws the forest pictures used on the site. Everything here is made from code:
// geometry, textures and light. See README.md in this folder for how to run it.
import * as THREE from 'three';

export function rng(seed) { let s = seed >>> 0; return () => ((s = (s * 1664525 + 1013904223) >>> 0) / 4294967296); }
const lerp = (a, b, t) => a + (b - a) * t;

// ---------- small textures, painted pixel by pixel ----------
export function tex(w, h, paint, repeat) {
  const data = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const c = paint(x, y); const i = ((h - 1 - y) * w + x) * 4;
    data[i] = c[0]; data[i + 1] = c[1]; data[i + 2] = c[2]; data[i + 3] = c[3] ?? 255;
  }
  const t = new THREE.DataTexture(data, w, h, THREE.RGBAFormat);
  t.colorSpace = THREE.SRGBColorSpace; t.magFilter = THREE.NearestFilter; t.minFilter = THREE.NearestFilter;
  t.wrapS = t.wrapT = THREE.RepeatWrapping; if (repeat) t.repeat.set(...repeat); t.needsUpdate = true; return t;
}
export function valueNoise(seed, n) {
  const r = rng(seed), g = Array.from({ length: n * n }, r);
  return (u, v) => { // u, v in 0..1, tiles
    const x = u * n, y = v * n, xi = Math.floor(x), yi = Math.floor(y), fx = x - xi, fy = y - yi;
    const at = (a, b) => g[((b % n + n) % n) * n + ((a % n + n) % n)];
    const sx = fx * fx * (3 - 2 * fx), sy = fy * fy * (3 - 2 * fy);
    return lerp(lerp(at(xi, yi), at(xi + 1, yi), sx), lerp(at(xi, yi + 1), at(xi + 1, yi + 1), sx), sy);
  };
}
export const shade = (c, k) => c.map((v, i) => (i < 3 ? Math.max(0, Math.min(255, v * k)) : v));

function woodTex(seed, base) {
  const r = rng(seed), W = 16, H = 64, n = valueNoise(seed + 1, 8), col = Array.from({ length: W }, () => 0.78 + r() * 0.4);
  return tex(W, H, (x, y) => {
    let k = col[x] * (0.84 + 0.3 * n(x / W, y / H * 0.5)) * (0.93 + r() * 0.14);
    if (x === 0) k *= 0.45;
    if (r() < 0.012) k *= 0.55;
    return shade(base, k);
  });
}
const barkTex = () => { const r = rng(5), n = valueNoise(6, 8);
  return tex(24, 48, (x, y) => { const ridge = (Math.sin(x * 1.57 + n(x / 24, y / 48) * 5) + 1) / 2; return shade([92, 78, 64], 0.5 + 0.55 * ridge + (r() - 0.5) * 0.22); }, [2, 10]); };
const groundTex = () => { const r = rng(9), a = valueNoise(10, 8), b = valueNoise(11, 20);
  return tex(128, 128, (x, y) => { const m = a(x / 128, y / 128) * 0.6 + b(x / 128, y / 128) * 0.4, j = 0.78 + r() * 0.44;
    return shade(m > 0.5 ? [76, 88, 48] : [84, 70, 50], j); }, [14, 14]); };
const stoneTex = () => { const r = rng(21), a = valueNoise(22, 6), b = valueNoise(23, 16);
  return tex(48, 48, (x, y) => { const m = a(x / 48, y / 48); const c = m > 0.62 ? [96, 108, 78] : [128, 130, 126]; return shade(c, 0.62 + 0.42 * b(x / 48, y / 48) + (r() - 0.5) * 0.18); }); };
const needleTex = () => { const r = rng(31), W = 32, H = 20;
  const len = Array.from({ length: W }, (_, x) => { const u = x / (W - 1); return (1 - u) * 8.5 * (0.6 + 0.6 * r()) + 1.2; });
  return tex(W, H, (x, y) => { const d = Math.abs(y - H / 2 + 0.5), on = d < len[x] && (d < 1 || r() < 0.86); const c = shade([58, 80, 56], 0.6 + r() * 0.55); return [...c.slice(0, 3), on ? 255 : 0]; }); };
const grassTex = () => { const r = rng(41), W = 24, H = 16, tip = Array.from({ length: W }, () => r() < 0.62 ? 3 + r() * 13 : 0);
  return tex(W, H, (x, y) => { const h = H - 1 - y; const c = shade([96, 104, 54], 0.45 + 0.6 * h / H + (r() - 0.5) * 0.2); return [...c.slice(0, 3), h < tip[x] ? 255 : 0]; }); };
const shingleTex = () => { const r = rng(51); const k = Array.from({ length: 64 }, () => 0.7 + r() * 0.5);
  return tex(32, 32, (x, y) => { const row = Math.floor(y / 8), xx = (x + (row % 2) * 4) % 32, i = Math.floor(xx / 8) + row * 4; const edge = (y % 8 === 7 || xx % 8 === 0) ? 0.42 : 1; return shade([88, 74, 60], k[i] * edge * (0.88 + r() * 0.24)); }); };

export const crateTex = () => { const r = rng(70), k = Array.from({ length: 16 }, () => 0.82 + r() * 0.36);
  return tex(16, 16, (x, y) => { const edge = x < 2 || x > 13 || y < 2 || y > 13; return shade(edge ? [104, 74, 46] : [158, 116, 72], (edge ? 1 : k[Math.floor(y / 4)]) * (y % 4 === 3 && !edge ? 0.6 : 1) * (0.92 + r() * 0.16)); }); };

// a serpent band with rune marks between two lines, in red ochre
function carving() {
  const W = 44, H = 66, on = new Uint8Array(W * H), put = (x, y) => { x = Math.round(x); y = Math.round(y); if (x >= 0 && y >= 0 && x < W && y < H) on[y * W + x] = 1; };
  const path = t => { // t 0..1 along the serpent: up the left side, over the top, down the right, curling in
    if (t < 0.3) return [8, lerp(60, 20, t / 0.3)]; if (t < 0.55) { const a = Math.PI - (t - 0.3) / 0.25 * Math.PI; return [22 + 14 * Math.cos(a), 20 - 12 * Math.sin(a)]; }
    if (t < 0.75) return [36, lerp(20, 46, (t - 0.55) / 0.2)]; const a = (t - 0.75) / 0.25 * 4.6, rr = 14 - a * 1.9; return [22 + rr * Math.cos(a), 46 + rr * Math.sin(a) * 0.9]; };
  for (let i = 0; i < 1600; i++) { const t = i / 1600, [x, y] = path(t), [x2, y2] = path(Math.min(1, t + 0.004)); const l = Math.hypot(x2 - x, y2 - y) || 1, nx = -(y2 - y) / l, ny = (x2 - x) / l, w = 3.2 * (t > 0.92 ? 1 - (t - 0.92) * 9 : 1);
    put(x + nx * w, y + ny * w); put(x - nx * w, y - ny * w); if (i % 64 < 3 && t < 0.86) for (let k = -w; k <= w; k += 0.5) put(x + nx * k, y + ny * k); if (i % 128 > 20 && i % 128 < 44 && t < 0.86) { const k = lerp(w, -0.5, (i % 128 - 20) / 24); put(x + nx * k, y + ny * k); } }
  return tex(W, H, (x, y) => [176, 62, 38, on[y * W + x] ? 255 : 0]);
}

// ---------- geometry helpers ----------
class Quads { // collects quads into one mesh
  constructor() { this.p = []; this.n = []; this.u = []; this.i = []; }
  add(a, b, c, d, n) { const k = this.p.length / 3; this.p.push(...a, ...b, ...c, ...d); for (let j = 0; j < 4; j++) this.n.push(...n); this.u.push(0, 0, 1, 0, 1, 1, 0, 1); this.i.push(k, k + 1, k + 2, k, k + 2, k + 3); }
  mesh(mat) { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(this.p, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(this.n, 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute(this.u, 2)); g.setIndex(this.i); const m = new THREE.Mesh(g, mat); m.castShadow = m.receiveShadow = true; return m; }
}
export function ground(x, z) { return 0.32 * Math.sin(x * 0.31 + 1.3) * Math.cos(z * 0.23) + 0.12 * Math.sin(x * 0.9 + z * 0.7) + Math.max(0, -z - 26) * 0.09; }

export function buildScene(opt) {
  const scene = new THREE.Scene(), r = rng(opt.seed ?? 77);
  const lam = (map, extra = {}) => new THREE.MeshLambertMaterial({ map, ...extra });
  const M = { bark: lam(barkTex()), wood: lam(woodTex(3, [122, 100, 74])), wood2: lam(woodTex(4, [102, 82, 60])), dark: lam(woodTex(8, [72, 58, 46])),
    ground: lam(groundTex()), stone: lam(stoneTex(), { flatShading: true }), shingle: lam(shingleTex(), { side: THREE.DoubleSide }),
    needle: lam(needleTex(), { alphaTest: 0.5, side: THREE.DoubleSide }), grass: lam(grassTex(), { alphaTest: 0.5, side: THREE.DoubleSide }) };
  const add = m => { m.castShadow = m.receiveShadow = true; scene.add(m); return m; };

  // ground
  const gg = new THREE.PlaneGeometry(120, 110, 120, 110); gg.rotateX(-Math.PI / 2); gg.translate(0, 0, -40);
  const gp = gg.attributes.position; for (let i = 0; i < gp.count; i++) gp.setY(i, ground(gp.getX(i), gp.getZ(i))); gg.computeVertexNormals(); add(new THREE.Mesh(gg, M.ground));

  // spruces
  const needles = new Quads();
  const spruce = (x, z, h, bare = 0.16) => {
    const y0 = ground(x, z) - 0.2, tr = h * 0.021 + 0.05; const g = new THREE.CylinderGeometry(tr * 0.15, tr, h, 7, 6); g.translate(0, h / 2, 0);
    const t = add(new THREE.Mesh(g, M.bark)); t.position.set(x, y0, z); t.rotation.set((r() - 0.5) * 0.03, r() * 6, (r() - 0.5) * 0.03);
    const tiers = Math.round(h * 1.35);
    for (let k = 0; k < tiers; k++) { const f = lerp(bare, 0.985, k / (tiers - 1)), y = y0 + h * f, R = (1 - f) * h * 0.25 + 0.22, N = 6 + (r() * 3 | 0), off = r() * 6;
      for (let j = 0; j < N; j++) { const a = off + j / N * 6.283 + (r() - 0.5) * 0.5, L = R * (0.75 + r() * 0.45), w = 0.34 + L * 0.27, dx = Math.cos(a), dz = Math.sin(a), droop = L * (0.32 + r() * 0.25);
        const sx = -dz * w, sz = dx * w, tilt = (r() - 0.5) * w * 0.9; const X = x, Z = z;
        needles.add([X - sx, y - tilt, Z - sz], [X + dx * L - sx, y - droop - tilt, Z + dz * L - sz], [X + dx * L + sx, y - droop + tilt, Z + dz * L + sz], [X + sx, y + tilt, Z + sz], [dx * 0.55, 0.8, dz * 0.55]); } }
  };
  const board = opt.board, clear = opt.clear ?? [];
  const blocked = (x, z) => clear.some(([cx, cz, rad]) => Math.hypot(x - cx, z - cz) < rad);
  let placed = 0, guard = 0;
  while (placed < (opt.trees ?? 120) && guard++ < 4000) { const z = lerp(opt.treesFrom ?? -9, -58, Math.pow(r(), 0.8)), x = (r() - 0.5) * (18 + -z * 1.25); if (blocked(x, z)) continue; spruce(x, z, 9 + r() * 9); placed++; }
  for (const [x, z, h, bare] of opt.near ?? []) spruce(x, z, h, bare);
  scene.add(needles.mesh(M.needle));

  // grass and rocks
  const grass = new Quads();
  for (let i = 0; i < (opt.grass ?? 2600); i++) { const z = lerp(-2.4, -26, Math.pow(r(), 1.5)), x = (r() - 0.5) * (5 + -z * 1.7); if (Math.abs(x - pathX(z)) < 0.75 + r() * 0.5 && opt.path !== false) continue; if (opt.camp && Math.hypot((x - opt.camp.x - 0.2) / 2.1, (z - opt.camp.z - 0.5) / 1.7) < 0.8 + r() * 0.3) continue;
    const y = ground(x, z) - 0.03, a = r() * 3.14, w = 0.16 + r() * 0.2, h = 0.14 + r() * 0.3, dx = Math.cos(a) * w, dz = Math.sin(a) * w; grass.add([x - dx, y, z - dz], [x + dx, y, z + dz], [x + dx, y + h, z + dz], [x - dx, y + h, z - dz], [0, 1, 0.15]); }
  function pathX(z) { return (opt.pathTo ?? 0) + Math.sin(z * 0.35) * 0.5 - (z + 8) * 0.05; }
  scene.add(grass.mesh(M.grass));
  const rock = (x, z, s, sy = 0.7) => { const g = new THREE.IcosahedronGeometry(s, 1), p = g.attributes.position; for (let i = 0; i < p.count; i++) { const k = 1 + 0.22 * Math.sin(p.getX(i) * 7 / s + z) * Math.cos(p.getZ(i) * 5 / s + x); p.setXYZ(i, p.getX(i) * k, p.getY(i) * k * sy, p.getZ(i) * k); } g.computeVertexNormals(); const m = add(new THREE.Mesh(g, M.stone)); m.position.set(x, ground(x, z) + s * 0.12, z); m.rotation.y = x * 3; };
  for (let i = 0; i < 34; i++) { const z = lerp(-4.5, -24, r()), x = (r() - 0.5) * (8 + -z * 1.4); if (blocked(x, z) || Math.abs(x - pathX(z)) < 1) continue; rock(x, z, 0.12 + r() * r() * 0.55); }

  // standing stone with a carved band
  for (const s of opt.stones ?? []) { const [x, z, h, rot] = s; const sh = new THREE.Shape(); const w = h * 0.3; sh.moveTo(-w, 0); sh.lineTo(-w * 1.05, h * 0.55); sh.lineTo(-w * 0.72, h * 0.9); sh.lineTo(-w * 0.1, h); sh.lineTo(w * 0.62, h * 0.93); sh.lineTo(w * 0.98, h * 0.6); sh.lineTo(w * 1.02, 0); sh.closePath();
    const g = new THREE.ExtrudeGeometry(sh, { depth: 0.26, bevelSize: 0.06, bevelThickness: 0.06, bevelSegments: 1 }); const m = add(new THREE.Mesh(g, M.stone)); m.position.set(x, ground(x, z) - 0.1, z); m.rotation.set(-0.04, rot, 0.03);
    const d = new THREE.Mesh(new THREE.PlaneGeometry(w * 1.9, h * 0.9), new THREE.MeshLambertMaterial({ map: carving(), alphaTest: 0.5, polygonOffset: true, polygonOffsetFactor: -2 })); d.receiveShadow = true; d.position.set(0, h * 0.49, 0.335); m.add(d); }

  // the notice board that holds the app window
  const torches = [];
  if (board) {
    const { x, z, w, h, y } = board, base = ground(x, z), P = 0.2;
    const box = (sx, sy, sz, px, py, pz, mat = M.wood, rz = 0) => { const g = new THREE.BoxGeometry(sx, sy, sz), uv = g.attributes.uv, long = sx > sy; for (let i = 0; i < uv.count; i++) { const u = uv.getX(i), v = uv.getY(i); long ? uv.setXY(i, v * Math.max(1, sy / 0.5), u * sx / 2) : uv.setXY(i, u * Math.max(1, sx / 0.5), v * sy / 2); } const m = add(new THREE.Mesh(g, mat)); m.position.set(px, py, pz); m.rotation.z = rz; return m; };
    const L = x - w / 2, R = x + w / 2, top = y + h;
    for (const [px, s] of [[L - P, -1], [R + P, 1]]) { box(0.4, top + 0.75 - base + 0.4, 0.42, px, (top + 0.75 + base - 0.4) / 2, z, M.wood); box(0.52, 0.16, 0.54, px, y - 0.32, z, M.dark); box(0.52, 0.16, 0.54, px, top + 0.42, z, M.dark);
      box(0.16, 1.25, 0.16, px - s * 0.62, y - 0.72, z - 0.02, M.wood2, s * 0.72);
      const t = new THREE.Vector3(px + s * (board.torchOut ?? 0.42), y + h * (board.torchUp ?? 0.56), z + 0.36); torches.push(t);
      box(0.1, 0.95, 0.1, t.x - s * 0.08, t.y - 0.5, t.z - 0.06, M.dark, -s * 0.2); box(0.34, 0.07, 0.07, px + s * 0.2, t.y - 0.62, t.z - 0.14, M.dark); box(0.2, 0.2, 0.2, t.x, t.y - 0.05, t.z, M.dark); }
    box(w + 1.5, 0.34, 0.36, x, top + 0.2, z, M.wood); box(w + 0.1, 0.3, 0.34, x, y - 0.17, z, M.wood);
    const n = 9; for (let i = 0; i < n; i++) box(w / n - 0.02, h + 0.1, 0.08, L + (i + 0.5) * w / n, y + h / 2, z - 0.12, i % 2 ? M.wood2 : M.wood);
    // roof with crossed gable boards
    const rise = (w / 2 + 1.05) * (board.pitch ?? 0.31), ey = top + 0.52, half = w / 2 + 1.05, dep = 0.95;
    for (const s of [-1, 1]) { const g = new THREE.BufferGeometry(); const a = [x + s * half, ey - 0.1, z + dep], b = [x + s * half, ey - 0.1, z - dep], c = [x, ey + rise, z - dep], d = [x, ey + rise, z + dep]; const l = Math.hypot(half, rise);
      g.setAttribute('position', new THREE.Float32BufferAttribute([...a, ...b, ...c, ...d], 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute([0, 0, dep * 1.2, 0, dep * 1.2, l * 0.7, 0, l * 0.7], 2)); g.setIndex(s > 0 ? [0, 1, 2, 0, 2, 3] : [0, 2, 1, 0, 3, 2]); g.computeVertexNormals(); add(new THREE.Mesh(g, M.shingle));
      const len = l + 0.95, ang = Math.atan2(rise + 0.1, half); const bd = box(len, 0.26, 0.12, x + s * (half / 2 - 0.38 * Math.cos(ang)), ey - 0.05 + rise / 2 + 0.38 * Math.sin(ang), z + dep + (s > 0 ? 0.02 : 0.1), M.wood, -s * ang);
      // beast head at the end of each gable board
      const hx = x - s * 0.86 * Math.cos(ang), hy = ey + rise + 0.86 * Math.sin(ang); const zf = z + dep + (s > 0 ? 0.02 : 0.1);
      box(0.34, 0.3, 0.12, hx - s * 0.1, hy + 0.05, zf, M.wood, -s * (ang + 0.5)); box(0.34, 0.12, 0.12, hx - s * 0.32, hy + 0.02, zf, M.wood, -s * (ang - 0.35)); box(0.1, 0.3, 0.1, hx + s * 0.06, hy + 0.28, zf, M.wood, -s * (ang - 0.5)); }
    box(0.2, rise + 0.3, 0.2, x, ey + rise / 2 - 0.1, z + 0.1, M.wood2);
    const gable = new THREE.Shape(); gable.moveTo(-half + 0.5, 0); gable.lineTo(half - 0.5, 0); gable.lineTo(0, rise - 0.18); gable.closePath(); const gm = add(new THREE.Mesh(new THREE.ShapeGeometry(gable), M.wood2)); gm.position.set(x, ey - 0.02, z - 0.08);
  }
  // a camp: ring of stones, logs, and what the goat carried
  if (opt.camp) {
    const { x, z } = opt.camp, y = ground(x, z);
    const log = (len, rad, px, py, pz, ry, rz = 0) => { const g = new THREE.CylinderGeometry(rad, rad * 1.1, len, 7); g.rotateZ(Math.PI / 2); const m = add(new THREE.Mesh(g, M.bark)); m.position.set(px, py, pz); m.rotation.set(0, ry, rz); };
    for (let i = 0; i < 9; i++) { const a = i / 9 * 6.283; rock(x + Math.cos(a) * 0.62, z + Math.sin(a) * 0.5, 0.13 + (i % 3) * 0.03); }
    log(0.95, 0.075, x, y + 0.14, z, 0.4, 0.12); log(0.95, 0.075, x, y + 0.17, z, -0.7, -0.14); log(0.8, 0.07, x, y + 0.1, z + 0.1, 1.4);
    log(2.3, 0.2, x + 0.35, ground(x, z - 1.7) + 0.18, z - 1.7, 0.08);
    const wood = lam(crateTex()), crate = (w, h, px, py, pz, ry) => { const m = add(new THREE.Mesh(new THREE.BoxGeometry(w, h, w * 0.75), wood)); m.position.set(px, py, pz); m.rotation.y = ry; };
    const cx = x + 1.85, cz = z - 0.9, cy = ground(cx, cz); crate(0.62, 0.54, cx, cy + 0.26, cz, 0.35); crate(0.62, 0.54, cx + 0.72, cy + 0.26, cz - 0.1, -0.2); crate(0.54, 0.44, cx + 0.3, cy + 0.75, cz - 0.05, 0.12);
    torches.push(new THREE.Vector3(x, y + 0.42, z));
  }

  // a palisade with a gate that is shut or open
  if (opt.wall) {
    const { x, z, open } = opt.wall, W = 1.25, H = 2.75; const tip = new THREE.ConeGeometry(0.17, 0.42, 7);
    const post = (w, h, px, pz, mat = M.wood) => { const m = add(new THREE.Mesh(new THREE.BoxGeometry(w, h, w), mat)); m.position.set(px, ground(px, pz) + h / 2 - 0.1, pz); return m; };
    for (let px = -17; px < 19; px += 0.315) { if (Math.abs(px - x) < W + 0.32) continue; const h = 2.75 + r() * 0.42, y = ground(px, z), g = new THREE.CylinderGeometry(0.15, 0.17, h, 7, 4); const m = add(new THREE.Mesh(g, M.bark)); m.position.set(px, y + h / 2 - 0.1, z + (r() - 0.5) * 0.08); m.rotation.set((r() - 0.5) * 0.04, r() * 6, (r() - 0.5) * 0.035); const t = add(new THREE.Mesh(tip, M.wood)); t.position.set(px + m.rotation.z * -h / 2, y + h + 0.1, m.position.z); }
    for (const s of [-1, 1]) for (const hy of [0.8, 2.1]) { const m = add(new THREE.Mesh(new THREE.BoxGeometry(14, 0.17, 0.12), M.wood2)); m.position.set(x + s * (W + 7.1), ground(x, z) + hy, z + 0.2); }
    const by = ground(x, z); for (const s of [-1, 1]) { post(0.42, H + 1.0, x + s * (W + 0.2), z + 0.05); const d = new THREE.Group(); d.position.set(x + s * W, by, z + 0.08); d.rotation.y = open ? s * 1.9 : 0; scene.add(d);
      const leaf = (w, h, dx, dy, dz, mat, rz = 0) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, 0.09), mat); m.position.set(dx, dy, dz); m.rotation.z = rz; m.castShadow = m.receiveShadow = true; d.add(m); };
      for (let i = 0; i < 5; i++) leaf(W / 5 - 0.015, H - 0.12 - (i % 2) * 0.08, -s * (i + 0.5) * W / 5, H / 2 - 0.05, 0, i % 2 ? M.wood2 : M.wood);
      leaf(W - 0.06, 0.2, -s * W / 2, 0.55, 0.08, M.dark); leaf(W - 0.06, 0.2, -s * W / 2, 2.05, 0.08, M.dark); leaf(1.82, 0.16, -s * W / 2, 1.3, 0.07, M.dark, -s * 0.92); if (!open) leaf(0.5, 0.24, -s * (W - 0.24), 1.3, 0.2, M.wood); }
    const beam = add(new THREE.Mesh(new THREE.BoxGeometry(2 * W + 1.7, 0.36, 0.46), M.wood)); beam.position.set(x, by + H + 0.3, z + 0.05);
    for (const s of [-1, 1]) { const h1 = add(new THREE.Mesh(new THREE.BoxGeometry(0.62, 0.3, 0.3), M.wood)); h1.position.set(x + s * (W + 1.0), by + H + 0.46, z + 0.05); h1.rotation.z = s * 0.5; }
  }
  for (const t of opt.torches ?? []) torches.push(new THREE.Vector3(...t));
  return { scene, torches };
}

// ---------- render: scene -> fog -> fewer, bigger pixels ----------
const FOG = `
precision highp float; uniform sampler2D tC, tD; uniform mat4 invP, camW; uniform vec3 cam, sunDir, fogA, fogB, skyT, torchCol; uniform vec3 T0, T1; uniform float torch, dens, hFall, expo, sunPow, seed; varying vec2 vUv;
float h3(vec3 p){ p=fract(p*.3183099+.1+seed); p*=17.; return fract(p.x*p.y*p.z*(p.x+p.y+p.z)); }
float n3(vec3 x){ vec3 i=floor(x), f=fract(x); f=f*f*(3.-2.*f); return mix(mix(mix(h3(i),h3(i+vec3(1,0,0)),f.x),mix(h3(i+vec3(0,1,0)),h3(i+vec3(1,1,0)),f.x),f.y),mix(mix(h3(i+vec3(0,0,1)),h3(i+vec3(1,0,1)),f.x),mix(h3(i+vec3(0,1,1)),h3(i+vec3(1,1,1)),f.x),f.y),f.z); }
float glow(vec3 L, vec3 D, float d){ vec3 q=cam-L; float b=dot(D,q), c=dot(q,q); float s=1./sqrt(max(c-b*b,.012)); return s*(atan((d+b)*s)-atan(b*s)); }
void main(){
  float z=texture2D(tD,vUv).x; vec4 v=invP*vec4(vUv*2.-1.,z*2.-1.,1.); v/=v.w; vec3 w=(camW*v).xyz; vec3 D=w-cam; float d=length(D); D/=d; bool sky=z>=.99999; if(sky) d=90.;
  vec3 c=texture2D(tC,vUv).rgb; float sd=max(dot(D,sunDir),0.); vec3 fog=mix(fogA,fogB,pow(sd,sunPow));
  if(sky) c=mix(fog,skyT,smoothstep(.0,.55,D.y));
  float tr=1., st=d/40.; for(int i=0;i<40;i++){ vec3 p=cam+D*st*(float(i)+.5); float den=dens*exp(-max(p.y,0.)*hFall)*(.45+1.1*n3(p*vec3(.22,.5,.22))); tr*=exp(-den*st); }
  c=c*tr+fog*(1.-tr);
  c+=torch*torchCol*.030*(glow(T0,D,d)+glow(T1,D,d));
  c*=expo; c=(c*(2.51*c+.03))/(c*(2.43*c+.59)+.14); c=pow(clamp(c,0.,1.),vec3(1./2.2)); gl_FragColor=vec4(c,1.);
}`;

export const LIGHT = {
  early: { hemi: [0xb4c8cc, 0x4a4a3c, 1.25], sun: [0xf0c8a0, 1.3], sunDir: [-0.45, 0.2, -0.87], fogA: [0.085, 0.13, 0.145], fogB: [0.56, 0.47, 0.37], sky: [0.09, 0.135, 0.165], sunPow: 5, dens: 0.022, hFall: 0.10, expo: 1.05, torch: 0 },
  night: { hemi: [0x7fa3ac, 0x232c24, 0.42], sun: [0x9fc4cc, 0.8], sunDir: [-0.5, 0.34, -0.8], fogA: [0.017, 0.038, 0.046], fogB: [0.12, 0.215, 0.235], sky: [0.008, 0.019, 0.028], sunPow: 7, dens: 0.05, hFall: 0.10, expo: 1.18, torch: 1 },
  dawn: { hemi: [0xdfe3d6, 0x55594a, 1.5], sun: [0xffe2b4, 1.9], sunDir: [-0.45, 0.2, -0.87], fogA: [0.36, 0.42, 0.40], fogB: [0.92, 0.80, 0.60], sky: [0.42, 0.52, 0.53], sunPow: 4, dens: 0.026, hFall: 0.10, expo: 0.80, torch: 0 },
};

export function render(renderer, { scene, torches }, cam, light, torchOn, W, H, SS) {
  const S = { ...light }, w = W * SS, h = H * SS;
  const hemi = new THREE.HemisphereLight(S.hemi[0], S.hemi[1], S.hemi[2]), sun = new THREE.DirectionalLight(S.sun[0], S.sun[1]);
  sun.position.set(S.sunDir[0] * 40, S.sunDir[1] * 40 + 6, S.sunDir[2] * 40 - 12); sun.target.position.set(0, 0, -12); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); Object.assign(sun.shadow.camera, { left: -26, right: 26, top: 22, bottom: -14, near: 1, far: 90 }); sun.shadow.bias = -0.002;
  const extra = [hemi, sun, sun.target];
  if (torchOn) for (const t of torches) { const p = new THREE.PointLight(0xffa552, 15, 26, 1.7); p.position.set(t.x, t.y + 0.28, t.z + 0.22); p.castShadow = true; p.shadow.mapSize.set(1024, 1024); p.shadow.bias = -0.004; extra.push(p); }
  extra.forEach(o => scene.add(o));
  const rt = new THREE.WebGLRenderTarget(w, h, { type: THREE.HalfFloatType, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter, depthTexture: new THREE.DepthTexture(w, h, THREE.FloatType) });
  renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFShadowMap; renderer.setSize(w, h, false); renderer.setRenderTarget(rt); renderer.setClearColor(0, 1); renderer.clear(); renderer.render(scene, cam); renderer.setRenderTarget(null);
  const far = new THREE.Vector3(0, -999, 0), sd = new THREE.Vector3(...S.sunDir).normalize();
  const mat = new THREE.ShaderMaterial({ vertexShader: 'varying vec2 vUv; void main(){ vUv=uv; gl_Position=vec4(position.xy,0.,1.); }', fragmentShader: FOG, depthTest: false, uniforms: {
    tC: { value: rt.texture }, tD: { value: rt.depthTexture }, invP: { value: cam.projectionMatrixInverse }, camW: { value: cam.matrixWorld }, cam: { value: cam.position }, sunDir: { value: sd }, fogA: { value: new THREE.Vector3(...S.fogA) }, fogB: { value: new THREE.Vector3(...S.fogB) }, skyT: { value: new THREE.Vector3(...S.sky) }, torchCol: { value: new THREE.Vector3(1.0, 0.46, 0.13) },
    T0: { value: torches[0] ? torches[0].clone().add(new THREE.Vector3(0, 0.2, 0)) : far }, T1: { value: torches[1] ? torches[1].clone().add(new THREE.Vector3(0, 0.2, 0)) : far }, torch: { value: torchOn ? 1 : 0 }, dens: { value: S.dens }, hFall: { value: S.hFall }, expo: { value: S.expo }, sunPow: { value: S.sunPow }, seed: { value: 0.0 } } });
  const q = new THREE.Scene(); q.add(new THREE.Mesh(new THREE.PlaneGeometry(2, 2), mat)); renderer.outputColorSpace = THREE.LinearSRGBColorSpace; renderer.render(q, new THREE.Camera());
  // average each SS x SS block into one pixel
  const out = document.createElement('canvas'); out.width = W; out.height = H; const o = out.getContext('2d', { willReadFrequently: true });
  const big = document.createElement('canvas'); big.width = w; big.height = h; const b = big.getContext('2d', { willReadFrequently: true }); b.drawImage(renderer.domElement, 0, 0); const src = b.getImageData(0, 0, w, h).data, dst = o.createImageData(W, H);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { let R = 0, G = 0, B = 0; for (let j = 0; j < SS; j++) for (let i = 0; i < SS; i++) { const k = ((y * SS + j) * w + x * SS + i) * 4; R += src[k]; G += src[k + 1]; B += src[k + 2]; } const n = SS * SS, k = (y * W + x) * 4; dst.data[k] = R / n; dst.data[k + 1] = G / n; dst.data[k + 2] = B / n; dst.data[k + 3] = 255; }
  o.putImageData(dst, 0, 0); extra.forEach(e => scene.remove(e)); rt.dispose(); return out;
}

// Straight-on camera with lens shift, so the board stays a true rectangle in the picture.
export function camera(W, H, fov, pos, shift) {
  const c = new THREE.PerspectiveCamera(fov, W / H, 0.1, 140); c.position.set(...pos); c.updateMatrixWorld(); c.updateProjectionMatrix();
  c.projectionMatrix.elements[8] += shift[0]; c.projectionMatrix.elements[9] += shift[1]; c.projectionMatrixInverse.copy(c.projectionMatrix).invert(); return c;
}
export function project(cam, x, y, z) { const v = new THREE.Vector3(x, y, z).applyMatrix4(cam.matrixWorldInverse.copy(cam.matrixWorld).invert()).applyMatrix4(cam.projectionMatrix); return [(v.x + 1) * 50, (1 - v.y) * 50]; }
