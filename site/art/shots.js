// Framing for each picture. W x H is the size in (big) pixels.
const near = [[-7.6, -9.2, 17, 0.3], [-4.6, -13.5, 16, 0.22], [8.7, -12.2, 17, 0.25], [-9.8, -13, 19, 0.2], [10.6, -12.5, 17, 0.2], [-1.6, -16.5, 15, 0.2]];
export const SHOTS = {
  gate: { W: 640, H: 320, fov: 36, cam: [0, 1.9, 0], shift: [0, 0.27], light: 'night', seed: 77, trees: 140, pathTo: 2.0,
    board: { x: 2.05, z: -10.7, w: 4.35, h: 2.9, y: 0.95, pitch: 0.27 }, clear: [[2.0, -11.6, 4.6], [-2, -11, 1.5]], near, stones: [[-1.75, -12.3, 1.75, 0.28]] },
  gatePhone: { W: 240, H: 760, fov: 77.4, cam: [0, 1.9, 0], shift: [0, 0.4105], light: 'night', seed: 31, trees: 120, pathTo: 0,
    board: { x: 0, z: -11.2, w: 4.2, h: 2.8, y: 1.02, torchOut: 0.02, torchUp: 0.6 }, clear: [[0, -12, 4.2]], near: [[-4.4, -13.5, 17, 0.25], [4.5, -14.5, 19, 0.25]] },
  // where the goat sleeps while the agent works
  camp: { W: 640, H: 320, fov: 36, cam: [0, 1.9, 0], shift: [0, 0.27], light: 'night', seed: 205, trees: 150, pathTo: -9, grass: 2600,
    camp: { x: 2.35, z: -9.6 }, clear: [[3.2, -10.6, 5.4]], near: [[-7.4, -10.2, 17, 0.28], [-3.2, -14.5, 16, 0.2], [10.4, -14.2, 18, 0.24], [7.6, -17, 17, 0.2]] },
  // the gate in first light, shut and open
  shut: { W: 640, H: 320, fov: 36, cam: [0, 1.9, 0], shift: [0, 0.27], light: 'early', seed: 311, trees: 130, pathTo: 2.0,
    wall: { x: 2.1, z: -12.2, open: false }, clear: [[2.1, -15, 3.2]], treesFrom: -14, near: [[-5.4, -15.5, 17, 0.2], [8.2, -15, 18, 0.2]] },
  open: { W: 640, H: 320, fov: 36, cam: [0, 1.9, 0], shift: [0, 0.27], light: 'early', seed: 311, trees: 130, pathTo: 2.0,
    wall: { x: 2.1, z: -12.2, open: true }, clear: [[2.1, -15, 3.2]], treesFrom: -14, near: [[-5.4, -15.5, 17, 0.2], [8.2, -15, 18, 0.2]] },
  // the same place in the morning, for the end of the page
  morning: { W: 640, H: 320, fov: 36, cam: [0, 1.9, 0], shift: [0, 0.27], light: 'dawn', seed: 77, trees: 140, pathTo: 2.0,
    board: { x: 2.05, z: -10.7, w: 4.35, h: 2.9, y: 0.95, pitch: 0.27 }, clear: [[2.0, -11.6, 4.6], [-2, -11, 1.5]], near, stones: [[-1.75, -12.3, 1.75, 0.28]] },
};
// The goat's strips. Each is a row of frames, 84 x 76 big pixels per frame.
export const GOATS = {
  'goat-idle': { pose: 'idle', frames: 10, light: 'torch' },
  'goat-load': { pose: 'idle', frames: 10, light: 'torch', load: true },
  'goat-walk': { pose: 'walk', frames: 8, light: 'torch', load: true },
  'goat-pink': { pose: 'idle', frames: 10, light: 'torch', pink: true },
  'goat-sleep': { pose: 'sleep', frames: 8, light: 'fire' },
  'goat-butt': { pose: 'butt', frames: 14, light: 'early', load: true, span: 2.5, W: 108, cx: 0.12, yaw: -0.62 },
  'goat-wait': { pose: 'idle', frames: 10, light: 'early', load: true },
  'goat-graze': { pose: 'graze', frames: 12, light: 'dawn' },
};
