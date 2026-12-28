// Draws a .glb without a window, from several sides, into one PNG:
//   node view.mjs model.glb out.png [--views yaw:pitch[:zoom[:x,y,z]],...] [--cell 640x640] [--cols 3]
// --put "LabWheel:0.8,0.345,1.7 LabWheel:-0.8,0.345,1.7:180" draws a node there (turned) instead of at its place.
// Yaw 0 looks at the front (+Z), 90 at its left side (+X). `zoom` closes in; x,y,z is the point to look at.
import { readFileSync, writeFileSync } from 'node:fs';
import { PNG } from 'pngjs';
import { init, draw, frame, geometry, target } from 'vgpu/node';
import { prepareShader } from '@vgpu/wgsl/prepare';
import { camera, option, sub } from './camera.mjs';

const args = process.argv.slice(2);
const opt = (name, other) => option(args, name, other);
const [W, H] = opt('--cell', '640x640').split('x').map(Number);
const list = opt('--views', '0:5 35:15 90:5 180:5 215:15 0:60').split(' ').map((v) => v.split(':'));
const cols = Number(opt('--cols', Math.min(3, list.length)));

const puts = opt('--put', '').split(' ').filter(Boolean).map((p) => p.split(':'));

const GLOSS = { stone: [0.9, 0], wood: [0.55, 0], cloth: [0.95, 0], plain: [0.5, 0], paint: [0.25, 0], concrete: [0.95, 0], resin: [0.3, 0], skin: [0.6, 0], gunmetal: [0.38, 0.85], rock: [0.95, 0], camo: [0.95, 0], chitin: [0.4, 0] };

function loadGlb(path) {
  const b = readFileSync(path);
  const jl = b.readUInt32LE(12);
  const g = JSON.parse(b.subarray(20, 20 + jl).toString());
  const bin = b.subarray(20 + jl + 8);
  const read = (i) => {
    const a = g.accessors[i], v = g.bufferViews[a.bufferView];
    const n = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 }[a.type];
    const T = { 5126: Float32Array, 5125: Uint32Array, 5123: Uint16Array, 5121: Uint8Array }[a.componentType];
    const at = (v.byteOffset ?? 0) + (a.byteOffset ?? 0), len = a.count * n;
    const d = new T(bin.buffer.slice(bin.byteOffset + at, bin.byteOffset + at + len * T.BYTES_PER_ELEMENT));
    return { d, n, unit: a.normalized ? (T === Uint8Array ? 255 : 65535) : 1 };
  };
  const vert = [], idx = [];
  let tris = 0;
  for (const node of g.nodes) {
    if (node.mesh === undefined) continue;
    const copies = puts.filter((p) => p[0] === node.name.split('.')[0]).map((p) => [p[1].split(',').map(Number), (Number(p[2] ?? 0) * Math.PI) / 180]);
    for (const [t, turn] of copies.length ? copies : [[node.translation ?? [0, 0, 0], 0]]) for (const p of g.meshes[node.mesh].primitives) {
      const name = g.materials[p.material].name;
      let gl = GLOSS[name.split('.')[0]];
      if (name.includes('glow')) gl = [-1, 0];
      if (name.includes('glass')) gl = [0.06, 0];
      if (name.includes('chrome')) gl = [0.12, 1];
      if (name.includes('rubber')) gl = [0.8, 0];
      const [P, N, C] = ['POSITION', 'NORMAL', 'COLOR_0'].map((k) => read(p.attributes[k]));
      const first = vert.length / 11;
      for (let i = 0; i < P.d.length / 3; i++) {
        const [c, s] = [Math.cos(turn), Math.sin(turn)];
        for (const [a, o] of [[P.d, t], [N.d, [0, 0, 0]]]) {
          const [x, y, z] = [a[i * 3], a[i * 3 + 1], a[i * 3 + 2]];
          vert.push(x * c + z * s + o[0], y + o[1], z * c - x * s + o[2]);
        }
        for (let k = 0; k < 3; k++) vert.push(C.d[i * C.n + k] / C.unit);
        vert.push(...gl);
      }
      for (const i of read(p.indices).d) idx.push(first + i);
      tris += read(p.indices).d.length / 3;
    }
  }
  return { vert: new Float32Array(vert), idx: new Uint32Array(idx), tris };
}

const m = loadGlb(args[0]);
let lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9];
for (let i = 0; i < m.vert.length; i += 11) for (let k = 0; k < 3; k++) { lo[k] = Math.min(lo[k], m.vert[i + k]); hi[k] = Math.max(hi[k], m.vert[i + k]); }
const mid = lo.map((x, i) => (x + hi[i]) / 2), radius = Math.hypot(...sub(hi, lo)) / 2;

const gpu = await init();
const shader = prepareShader(readFileSync(new URL('./model.wgsl', import.meta.url), 'utf8'));
const geo = geometry(gpu, { buffers: [{ attributes: { position: 'float32x3', normal: 'float32x3', color: 'float32x3', gloss: 'float32x2' }, data: m.vert }], indices: m.idx });
const SS = 2;
const t = target(gpu, { size: [W * SS, H * SS], format: 'rgba8unorm', depth: 'depth32float' });
const model = draw(gpu, { shader, geometry: geo, cull: args.includes('--both') ? 'none' : 'back' });
const rows = Math.ceil(list.length / cols), png = new PNG({ width: W * cols, height: H * rows });
for (const [n, [yaw, pitch = 5, zoom = 1, point]] of list.entries()) {
  const at = point ? point.split(',').map(Number) : mid;
  model.set({ cam: camera(Number(yaw), Number(pitch), Number(zoom), at, radius, W / H) });
  frame(gpu, (f) => f.pass({ target: t, clear: [0.42, 0.45, 0.48, 1] }, model));
  const px = await t.color.read({ mipLevel: 0, region: "all" });
  const X = (n % cols) * W, Y = Math.floor(n / cols) * H;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) for (let c = 0; c < 4; c++) {
    let s = 0;
    for (let j = 0; j < SS; j++) for (let i = 0; i < SS; i++) s += px[((y * SS + j) * W * SS + x * SS + i) * 4 + c];
    png.data[((Y + y) * W * cols + X + x) * 4 + c] = s / (SS * SS);
  }
}
writeFileSync(args[1], PNG.sync.write(png));
console.log(`${m.tris} triangles, ${m.vert.length / 11} vertices, size ${sub(hi, lo).map((x) => x.toFixed(3))}`);
gpu.dispose();
