// The pack goat. A small jointed model, posed frame by frame and shrunk to big pixels
// like the forest, so both belong to the same picture.
import * as THREE from 'three';
import { tex, rng, shade, valueNoise, crateTex } from './scene.js';

const fur = (seed, base, spread = 0.3) => { const r = rng(seed), n = valueNoise(seed + 1, 6);
  return tex(24, 24, (x, y) => shade(base, 1 - spread / 2 + spread * n(x / 24, y / 24) + (r() - 0.5) * 0.16)); };
const blanketTex = () => tex(16, 16, (x, y) => { const s = y % 16; if (s === 3 || s === 12) return [226, 196, 128]; if (s > 5 && s < 10) return (x + s) % 4 < 2 ? [226, 196, 128] : [96, 34, 26]; return [150, 50, 32]; });

// a box with its corners pulled in, left faceted
function chunk(w, h, d, round = 0.5, seg = 3) {
  const g = new THREE.BoxGeometry(w, h, d, seg, seg, seg), p = g.attributes.position, v = new THREE.Vector3();
  for (let i = 0; i < p.count; i++) { v.set(p.getX(i) / w * 2, p.getY(i) / h * 2, p.getZ(i) / d * 2); const l = v.length() || 1, m = Math.max(Math.abs(v.x), Math.abs(v.y), Math.abs(v.z)), k = 1 + (m / l * 1.12 - 1) * round; p.setXYZ(i, v.x * k * w / 2, v.y * k * h / 2, v.z * k * d / 2); }
  g.computeVertexNormals(); return g;
}

export function buildGoat({ load = false, pink = false } = {}) {
  const lam = (map, o = {}) => new THREE.MeshLambertMaterial({ map, flatShading: true, ...o });
  // a mod without a Mac shader: one flat pink, almost no light
  const broken = new THREE.MeshLambertMaterial({ color: 0x4a003c, emissive: 0xff1fd8, emissiveIntensity: 0.86, flatShading: true });
  const M = { wool: lam(fur(1, [226, 214, 190])), shag: lam(fur(2, [198, 184, 158])), face: lam(fur(3, [120, 96, 74])), leg: lam(fur(4, [104, 84, 66])), horn: lam(fur(5, [172, 150, 116], 0.5)), hoof: lam(fur(6, [52, 44, 40])), blanket: lam(blanketTex()), crate: lam(crateTex()), rope: lam(fur(7, [196, 168, 116])), white: new THREE.MeshBasicMaterial({ color: 0xf4e2ae }), black: new THREE.MeshBasicMaterial({ color: 0x17110d }) };
  if (pink) { for (const k of ['wool', 'face']) M[k] = broken; M.shag = M.leg = new THREE.MeshLambertMaterial({ color: 0x3a0030, emissive: 0xc814ac, emissiveIntensity: 0.8, flatShading: true }); }
  const put = (parent, geo, mat, x, y, z, rx = 0, ry = 0, rz = 0) => { const m = new THREE.Mesh(geo, mat); m.position.set(x, y, z); m.rotation.set(rx, ry, rz); m.castShadow = m.receiveShadow = true; parent.add(m); return m; };
  const box = (w, h, d) => new THREE.BoxGeometry(w, h, d), joint = (parent, x, y, z) => { const g = new THREE.Group(); g.position.set(x, y, z); parent.add(g); return g; };
  const root = new THREE.Group(), body = joint(root, 0, 0.78, 0), r = rng(12);
  put(body, chunk(1.06, 0.54, 0.46, 0.55, 4), M.wool, 0, 0, 0); put(body, chunk(0.42, 0.5, 0.44, 0.6), M.wool, 0.36, 0.05, 0); put(body, chunk(0.4, 0.46, 0.44, 0.6), M.wool, -0.36, 0.03, 0);
  for (const s of [-1, 1]) for (let i = 0; i < 13; i++) { const x = -0.48 + i * 0.08, h = 0.17 + r() * 0.15; put(body, box(0.085, h, 0.05), M.shag, x, -0.17 - h / 2, s * 0.185, s * 0.08, 0, (r() - 0.5) * 0.25); }
  const tail = joint(body, -0.52, 0.16, 0); put(tail, chunk(0.12, 0.24, 0.1), M.wool, -0.03, 0.09, 0, 0, 0, 0.4);
  // head and neck
  const neck = joint(body, 0.42, 0.1, 0); put(neck, chunk(0.3, 0.5, 0.28, 0.5), M.wool, 0.12, 0.12, 0, 0, 0, -0.8);
  for (let i = 0; i < 6; i++) put(neck, box(0.07, 0.2 + r() * 0.1, 0.07), M.shag, 0.1 + r() * 0.12, -0.02 - r() * 0.06, (i % 2 ? 1 : -1) * 0.07);
  const head = joint(neck, 0.31, 0.29, 0);
  put(head, chunk(0.32, 0.25, 0.24, 0.35), M.face, 0.06, 0.02, 0); put(head, chunk(0.2, 0.17, 0.17, 0.3), M.face, 0.24, -0.04, 0); put(head, box(0.04, 0.07, 0.12), M.hoof, 0.335, -0.01, 0); put(head, chunk(0.16, 0.1, 0.2, 0.4), M.wool, 0.0, 0.14, 0);
  const jaw = joint(head, 0.14, -0.09, 0); put(jaw, box(0.19, 0.06, 0.13), M.face, 0.08, -0.03, 0); put(jaw, box(0.08, 0.2, 0.07), M.shag, 0.06, -0.13, 0, 0, 0, 0.15); put(jaw, box(0.05, 0.12, 0.05), M.shag, 0.03, -0.25, 0, 0, 0, 0.25);
  const lids = [], ears = [];
  for (const s of [-1, 1]) { put(head, box(0.075, 0.07, 0.02), M.white, 0.125, 0.045, s * 0.118); put(head, box(0.055, 0.034, 0.03), M.black, 0.13, 0.045, s * 0.119); const lid = put(head, box(0.1, 0.085, 0.03), M.face, 0.125, 0.045, s * 0.122); lid.visible = false; lids.push(lid);
    const ear = joint(head, -0.03, 0.07, s * 0.12); put(ear, box(0.07, 0.035, 0.2), M.face, -0.01, 0, s * 0.09, s * 0.35); ears.push(ear);
    let h = joint(head, 0.0, 0.16, s * 0.07); h.rotation.set(s * 0.16, 0, 0.12); for (let i = 0; i < 8; i++) { const w = 0.1 - i * 0.009; put(h, box(w, 0.095, w), M.horn, 0, 0.04, 0); h = joint(h, 0, 0.076, 0); h.rotation.z = 0.36; h.rotation.x = s * 0.035; } }
  // legs: hip, knee
  const legs = [[0.36, 0.13], [0.36, -0.13], [-0.38, 0.13], [-0.38, -0.13]].map(([x, z]) => { const hip = joint(root, x, 0.62, z); put(hip, chunk(0.17, 0.36, 0.15, 0.4), M.wool, 0, -0.12, 0); const knee = joint(hip, 0, -0.29, 0); put(knee, box(0.085, 0.3, 0.085), M.leg, 0, -0.13, 0); put(knee, box(0.115, 0.07, 0.11), M.hoof, 0.01, -0.295, 0); return { hip, knee }; });
  // what it carries
  put(body, chunk(0.5, 0.5, 0.54, 0.3, 4), M.blanket, -0.03, 0.075, 0);
  if (load) { for (const s of [-1, 1]) { put(body, box(0.4, 0.36, 0.24), M.crate, -0.04, 0.08, s * 0.4); put(body, box(0.045, 0.38, 0.26), M.rope, 0.06, 0.08, s * 0.4); } put(body, box(0.36, 0.28, 0.34), M.crate, -0.05, 0.47, 0, 0, 0.18); put(body, box(0.05, 0.3, 0.36), M.rope, 0.0, 0.47, 0, 0, 0.18); }
  return { root, body, neck, head, jaw, tail, legs, lids, ears };
}

const S = (t, k = 1, p = 0) => Math.sin((t * k + p) * Math.PI * 2);
// t runs 0..1 over one loop
export const POSES = {
  idle(g, t) { g.body.position.y = 0.78 + 0.008 * S(t); g.neck.rotation.z = 0.02 * S(t, 1, 0.2); g.jaw.rotation.z = -0.12 * Math.max(0, S(t, 3)); g.head.rotation.y = -0.22; g.tail.rotation.z = 0.35 * Math.max(0, S(t, 2)); if (t > 0.7 && t < 0.85) g.lids.forEach(l => { l.visible = true; }); if (t > 0.4 && t < 0.6) g.ears[0].rotation.x = -0.5; },
  walk(g, t) { g.legs.forEach((l, i) => { const p = [0, 0.5, 0.75, 0.25][i], s = S(t, 1, p), c = S(t, 1, p + 0.25); l.hip.rotation.z = (i < 2 ? 0.46 : 0.36) * s; l.knee.rotation.z = -0.7 * Math.max(0, c); }); g.body.position.y = 0.78 + 0.022 * S(t, 2); g.body.rotation.z = 0.02 * S(t, 2, 0.2); g.neck.rotation.z = -0.1 + 0.07 * S(t, 2, 0.1); g.tail.rotation.z = 0.3 * S(t, 2); },
  sleep(g, t) { g.root.position.y = -0.43; g.legs.forEach((l, i) => { l.hip.rotation.z = i < 2 ? 1.45 : 1.25; l.knee.rotation.z = i < 2 ? -2.5 : -2.3; }); g.body.scale.y = 1 + 0.03 * S(t); g.neck.rotation.z = -0.62 + 0.03 * S(t); g.head.rotation.z = 0.42; g.head.rotation.y = -0.75; g.neck.rotation.y = -0.25; g.lids.forEach(l => { l.visible = true; }); if (t > 0.55 && t < 0.68) g.ears[0].rotation.x = -0.6; },
  butt(g, t) { // step back, drop the head, run, hit, bounce
    const at = (a, b) => Math.min(1, Math.max(0, (t - a) / (b - a))), back = at(0, 0.3), run = at(0.38, 0.55), hit = at(0.55, 0.62), rest = at(0.68, 1);
    g.root.position.x = -0.42 * back + 0.62 * run - 0.12 * hit - 0.08 * rest; const low = Math.min(back, 1 - rest); g.neck.rotation.z = -0.72 * low; g.head.rotation.z = -0.5 * low; g.body.rotation.z = -0.1 * low + 0.14 * Math.sin(hit * Math.PI);
    const step = t < 0.3 ? t * 5 : t < 0.55 ? 1.5 + (t - 0.38) * 9 : 0, amp = t < 0.62 && step ? (t < 0.3 ? 0.28 : 0.62) : 0; g.legs.forEach((l, i) => { const p = [0, 0.5, 0.75, 0.25][i]; l.hip.rotation.z = amp * S(step, 1, p) + (t >= 0.55 && t < 0.7 ? (i < 2 ? 0.25 : -0.3) : 0); l.knee.rotation.z = -amp * Math.max(0, S(step, 1, p + 0.25)); }); if (t > 0.5 && t < 0.72) g.lids.forEach(l => { l.visible = true; }); },
  graze(g, t) { const up = t > 0.72 ? Math.sin((t - 0.72) / 0.28 * Math.PI) : 0; g.neck.rotation.z = -1.2 + 0.5 * up; g.head.rotation.z = 0.3 - 0.2 * up + 0.06 * S(t, 4); g.jaw.rotation.z = -0.16 * Math.max(0, S(t, 4)); g.legs[0].hip.rotation.z = 0.24; g.legs[1].hip.rotation.z = -0.14; g.body.rotation.z = -0.05; g.tail.rotation.z = 0.4 * Math.max(0, S(t, 3)); g.lids.forEach(l => { l.visible = up < 0.3 && S(t, 1) > 0.5; }); },
};

export const GOAT_LIGHT = {
  torch: { hemi: [0x8fb0b8, 0x30281e, 0.75], key: [0xffb060, 3.0, [2.4, 2.0, 2.2]], rim: [0x9fc8d4, 1.1, [-2, 2, -2]] },
  fire: { hemi: [0x86a6ae, 0x4a3020, 1.0], key: [0xff9f4c, 3.8, [2.6, 1.5, 2.6]], rim: [0x7fa8b8, 1.2, [-2, 2.4, -1.5]] },
  early: { hemi: [0xa9c4cc, 0x3c4440, 1.5], key: [0xcfe2ea, 1.6, [-1.4, 2.6, 2.0]], rim: [0xffc890, 0.9, [2, 1, -2]] },
  dawn: { hemi: [0xf0eee0, 0x6a6a52, 1.9], key: [0xffe6bc, 2.3, [-1.6, 2.4, 2.2]], rim: [0xffffff, 0.6, [2, 2, -2]] },
};

// one strip of frames, W x H big pixels each, transparent behind the goat
export function goatStrip(renderer, { pose, frames, light, load, pink, W = 84, H = 76, SS = 6, span = 1.95, cx = 0.08, yaw = 0.42, floor = -0.06 }) {
  const out = document.createElement('canvas'); out.width = W * frames; out.height = H; const o = out.getContext('2d');
  const cam = new THREE.OrthographicCamera(-span / 2 + cx, span / 2 + cx, floor + span * H / W, floor, 0.1, 20); cam.position.set(0, 0, 8);
  const tilt = new THREE.Group(); tilt.rotation.x = 0.13; const L = GOAT_LIGHT[light];
  for (let f = 0; f < frames; f++) {
    const scene = new THREE.Scene(), g = buildGoat({ load, pink }); POSES[pose](g, f / frames); const turn = new THREE.Group(); turn.rotation.y = -yaw; turn.add(g.root); tilt.clear(); tilt.add(turn); scene.add(tilt, new THREE.HemisphereLight(...L.hemi));
    for (const k of ['key', 'rim']) { const d = new THREE.DirectionalLight(L[k][0], L[k][1]); d.position.set(...L[k][2]); if (k === 'key') { d.castShadow = true; d.shadow.mapSize.set(1024, 1024); Object.assign(d.shadow.camera, { left: -2, right: 2, top: 2, bottom: -2, near: 0.1, far: 12 }); d.position.multiplyScalar(2); d.shadow.bias = -0.003; } scene.add(d); }
    renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFShadowMap; renderer.setRenderTarget(null); renderer.outputColorSpace = THREE.SRGBColorSpace; renderer.setSize(W * SS, H * SS, false); renderer.setClearColor(0, 0); renderer.clear(); renderer.render(scene, cam);
    const c = document.createElement('canvas'); c.width = W * SS; c.height = H * SS; const b = c.getContext('2d', { willReadFrequently: true }); b.drawImage(renderer.domElement, 0, 0); const src = b.getImageData(0, 0, W * SS, H * SS).data, dst = o.createImageData(W, H);
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { let R = 0, G = 0, B = 0, A = 0; for (let j = 0; j < SS; j++) for (let i = 0; i < SS; i++) { const k = ((y * SS + j) * W * SS + x * SS + i) * 4, a = src[k + 3]; R += src[k] * a; G += src[k + 1] * a; B += src[k + 2] * a; A += a; } const k = (y * W + x) * 4; if (A / (SS * SS * 255) > 0.42) { dst.data[k] = R / A; dst.data[k + 1] = G / A; dst.data[k + 2] = B / A; dst.data[k + 3] = 255; } }
    o.putImageData(dst, f * W, 0);
  }
  return out;
}
