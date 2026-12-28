// Draws textured characters of the engine (.chr and .tex) side by side, in their T-pose:
//   node character.mjs out.png a/marine b/marine_desert [--views "0:5 35:15:3:0,1.7,0"] [--cell 700x700] [--cols 2] [--lod 0]
import { readFileSync, writeFileSync } from 'node:fs';
import { PNG } from 'pngjs';
import { init, draw, frame, geometry, sampler, target, texture } from 'vgpu/node';
import { prepareShader } from '@vgpu/wgsl/prepare';
import { camera, option } from './camera.mjs';

const args = process.argv.slice(2);
const names = args.slice(1, args.findIndex((a) => a.startsWith('--')) < 0 ? undefined : args.findIndex((a) => a.startsWith('--')));
const [W, H] = option(args, '--cell', '700x700').split('x').map(Number);
const views = option(args, '--views', '0:5 40:10').split(' ').map((v) => v.split(':'));
const cols = Number(option(args, '--cols', names.length)), lod = Number(option(args, '--lod', 0));

const rgb565 = (c) => [((c >> 11) * 255) / 31, (((c >> 5) & 63) * 255) / 63, ((c & 31) * 255) / 31];
// First level of a BC1 or BC3 image
function decode(b, at, size, alpha) {
  const out = new Uint8Array(size * size * 4), stride = alpha ? 16 : 8;
  for (let by = 0; by < size / 4; by++) for (let bx = 0; bx < size / 4; bx++) {
    let p = at + (by * (size / 4) + bx) * stride;
    const a = new Array(16).fill(255);
    if (alpha) {
      const [a0, a1] = [b[p], b[p + 1]], bits = b.readUIntLE(p + 2, 6);
      const ramp = a0 > a1 ? [a0, a1, ...[1, 2, 3, 4, 5, 6].map((k) => ((7 - k) * a0 + k * a1) / 7)] : [a0, a1, ...[1, 2, 3, 4].map((k) => ((5 - k) * a0 + k * a1) / 5), 0, 255];
      for (let i = 0; i < 16; i++) a[i] = ramp[Math.floor(bits / 2 ** (3 * i)) & 7];
      p += 8;
    }
    const [c0, c1, bits] = [b.readUInt16LE(p), b.readUInt16LE(p + 2), b.readUInt32LE(p + 4)], [x, y] = [rgb565(c0), rgb565(c1)];
    const ramp = c0 > c1 || alpha ? [x, y, x.map((v, i) => (2 * v + y[i]) / 3), x.map((v, i) => (v + 2 * y[i]) / 3)] : [x, y, x.map((v, i) => (v + y[i]) / 2), [0, 0, 0]];
    for (let i = 0; i < 16; i++) {
      const o = ((by * 4 + (i >> 2)) * size + bx * 4 + (i & 3)) * 4;
      out.set(ramp[(bits >>> (2 * i)) & 3], o);
      out[o + 3] = a[i];
    }
  }
  return out;
}

const gpu = await init(), shader = prepareShader(readFileSync(new URL('./character.wgsl', import.meta.url), 'utf8'));
const smooth = sampler(gpu, { minFilter: 'linear', magFilter: 'linear' });
const models = names.map((name) => {
  const c = readFileSync(`${name}.chr`), tex = readFileSync(`${name}.tex`);
  const count = c.readUInt32LE(4), [first, len] = [c.readUInt32LE(12 + lod * 12), c.readUInt32LE(16 + lod * 12)];
  const at = 12 + 36 + 24 + 13 * 64, v = new Float32Array(count * 9);
  for (let i = 0; i < count; i++) {
    const p = at + i * 28;
    for (let k = 0; k < 3; k++) { v[i * 9 + k] = c.readFloatLE(p + k * 4); v[i * 9 + 3 + k] = c.readInt8(p + 12 + k) / 127; }
    v[i * 9 + 6] = c.readUInt16LE(p + 16) / 65535; v[i * 9 + 7] = c.readUInt16LE(p + 18) / 65535; v[i * 9 + 8] = c.readInt8(p + 15);
  }
  const indices = new Uint32Array(len);
  for (let i = 0; i < len; i++) indices[i] = c.readUInt16LE(at + count * 28 + (first + i) * 2);
  const chain = (s, block) => { let n = 0; for (; s >= 4; s /= 2) n += (s / 4) ** 2 * block; return n; };
  const size = [2048, 1024].find((s) => 2 * chain(s, 8) + 2 * chain(s / 2, 16) === tex.length);
  const upload = (offset, s, alpha) => {
    const t = texture(gpu, { kind: '2d', size: [s, s], format: 'rgba8unorm', usage: ['copy_dst', 'texture_binding'] });
    gpu.device.gpu.queue.writeTexture({ texture: t.gpu }, decode(tex, offset, s, alpha), { bytesPerRow: s * 4 }, [s, s]);
    return t;
  };
  const [a, d] = [chain(size, 8), chain(size / 2, 16)];
  const geo = geometry(gpu, { buffers: [{ attributes: { position: 'float32x3', normal: 'float32x3', uv: 'float32x3' }, data: v }], indices });
  console.log(`${name}: ${len / 3} triangles, textures of ${size}`);
  return draw(gpu, { shader, geometry: geo, cull: 'back', set: { color0: upload(0, size), color1: upload(a, size), detail0: upload(2 * a, size / 2, true), detail1: upload(2 * a + d, size / 2, true), linear_: smooth } });
});

const SS = 2, t = target(gpu, { size: [W * SS, H * SS], format: 'rgba8unorm', depth: 'depth32float' });
const shots = views.flatMap((v) => models.map((m) => [v, m])), png = new PNG({ width: W * cols, height: H * Math.ceil(shots.length / cols) });
for (const [n, [[yaw, pitch = 5, zoom = 1, point = '0,0.95,0'], model]] of shots.entries()) {
  const c = camera(Number(yaw), Number(pitch), Number(zoom), point.split(',').map(Number), 1.02, W / H);
  model.set({ cam: c });
  frame(gpu, (f) => f.pass({ target: t, clear: [0.42, 0.45, 0.48, 1] }, model));
  const px = await t.color.read({ mipLevel: 0, region: 'all' }), X = (n % cols) * W, Y = Math.floor(n / cols) * H;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) for (let k = 0; k < 4; k++) {
    let s = 0;
    for (let j = 0; j < SS; j++) for (let i = 0; i < SS; i++) s += px[((y * SS + j) * W * SS + x * SS + i) * 4 + k];
    png.data[((Y + y) * W * cols + X + x) * 4 + k] = s / SS ** 2;
  }
}
writeFileSync(args[0], PNG.sync.write(png));
gpu.dispose();
