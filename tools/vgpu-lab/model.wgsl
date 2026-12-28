struct Cam { viewProj: mat4x4f, eye: vec4f }
@group(0) @binding(0) var<uniform> cam: Cam;

struct VOut {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) normal: vec3f,
  @location(2) color: vec3f,
  @location(3) gloss: vec2f,
}

@vertex fn vs_main(@location(0) position: vec3f, @location(1) normal: vec3f, @location(2) color: vec3f, @location(3) gloss: vec2f) -> VOut {
  var o: VOut;
  o.clip = cam.viewProj * vec4f(position, 1.0);
  o.world = position;
  o.normal = normal;
  o.color = color;
  o.gloss = gloss;
  return o;
}

fn lamp(n: vec3f, v: vec3f, l: vec3f, tint: vec3f, base: vec3f, rough: f32, metal: f32) -> vec3f {
  let h = normalize(l + v);
  let nl = max(dot(n, l), 0.0);
  let a = rough * rough;
  let nh = max(dot(n, h), 0.0);
  let d = nh * nh * (a * a - 1.0) + 1.0;
  let spec = a * a / (3.1416 * d * d + 1e-5) * 0.25 / max(0.15, max(dot(n, v), 0.0) + 0.1);
  let f0 = mix(vec3f(0.04), base, metal);
  let f = f0 + (1.0 - f0) * pow(1.0 - max(dot(h, v), 0.0), 5.0);
  return tint * nl * (base * (1.0 - metal) + min(spec, 6.0) * f);
}

@fragment fn fs_main(i: VOut) -> @location(0) vec4f {
  let n = normalize(i.normal);
  let v = normalize(cam.eye.xyz - i.world);
  let base = i.color;
  if (i.gloss.x < 0.0) { return vec4f(pow(base, vec3f(1.0 / 2.2)), 1.0); }
  let sky = mix(vec3f(0.20, 0.18, 0.16), vec3f(0.46, 0.52, 0.60), n.y * 0.5 + 0.5);
  let r = reflect(-v, n);
  let mirror = mix(vec3f(0.12), vec3f(0.75, 0.82, 0.92), smoothstep(-0.1, 0.7, r.y)) * (1.0 - i.gloss.x);
  let f0 = mix(vec3f(0.04), base, i.gloss.y);
  var c = base * sky * (1.0 - 0.6 * i.gloss.y) + mirror * f0 * 1.6;
  c += lamp(n, v, normalize(vec3f(-0.55, 0.75, 0.70)), vec3f(1.75, 1.65, 1.5), base, i.gloss.x, i.gloss.y);
  c += lamp(n, v, normalize(vec3f(0.85, 0.25, 0.35)), vec3f(0.30, 0.36, 0.45), base, i.gloss.x, i.gloss.y);
  c += lamp(n, v, normalize(vec3f(0.3, 0.5, -0.9)), vec3f(0.6, 0.65, 0.75), base, i.gloss.x, i.gloss.y);
  c = c * (2.2 * c + 0.03) / (c * (2.1 * c + 0.55) + 0.14);
  return vec4f(pow(c, vec3f(1.0 / 2.2)), 1.0);
}
