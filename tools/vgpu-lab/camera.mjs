// What both viewers share: the options of the command line and the camera.
export const option = (args, name, other) => { const i = args.indexOf(name); return i < 0 ? other : args[i + 1]; };

export const sub = (a, b) => a.map((x, i) => x - b[i]), dot = (a, b) => a.reduce((s, x, i) => s + x * b[i], 0);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a) => { const l = Math.hypot(...a) || 1; return a.map((x) => x / l); };
function matrix(eye, at, fov, aspect, near, far) {
  const z = unit(sub(eye, at)), x = unit(cross(Math.abs(z[1]) > 0.999 ? [0, 0, -1] : [0, 1, 0], z)), y = cross(z, x);
  const f = 1 / Math.tan(fov / 2), a = far / (near - far), b = near * a;
  const v = [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1];
  const p = [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, a, -1, 0, 0, b, 0];
  const m = new Float32Array(16);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) m[c * 4 + r] += p[k * 4 + r] * v[c * 4 + k];
  return m;
}

/** Camera around `at`: it frames a ball of `radius`, and `zoom` closes in. */
export function camera(yaw, pitch, zoom, at, radius, aspect) {
  const [a, e] = [yaw, pitch].map((d) => (d * Math.PI) / 180), fov = 0.5, dist = (radius * 1.02) / Math.sin(fov / 2) / zoom;
  const dir = [Math.sin(a) * Math.cos(e), Math.sin(e), Math.cos(a) * Math.cos(e)], eye = at.map((x, i) => x + dir[i] * dist);
  return { viewProj: matrix(eye, at, fov, aspect, dist / 50, dist * 4), eye: [...eye, 1] };
}
