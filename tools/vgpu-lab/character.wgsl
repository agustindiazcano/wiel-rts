struct Cam { viewProj: mat4x4f, eye: vec4f }
@group(0) @binding(0) var<uniform> cam: Cam;
@group(0) @binding(1) var color0: texture_2d<f32>;
@group(0) @binding(2) var color1: texture_2d<f32>;
@group(0) @binding(3) var detail0: texture_2d<f32>;
@group(0) @binding(4) var detail1: texture_2d<f32>;
@group(0) @binding(5) var linear_: sampler;

struct VOut { @builtin(position) clip: vec4f, @location(0) world: vec3f, @location(1) normal: vec3f, @location(2) uv: vec3f }

@vertex fn vs_main(@location(0) position: vec3f, @location(1) normal: vec3f, @location(2) uv: vec3f) -> VOut {
  return VOut(cam.viewProj * vec4f(position, 1.0), position, normal, uv);
}

fn lamp(n: vec3f, v: vec3f, l: vec3f, tint: vec3f, base: vec3f, rough: f32) -> vec3f {
  let h = normalize(l + v);
  let a = rough * rough;
  let nh = max(dot(n, h), 0.0);
  let d = nh * nh * (a * a - 1.0) + 1.0;
  return tint * max(dot(n, l), 0.0) * (base + 0.04 * min(a * a / (3.1416 * d * d + 1e-5), 8.0));
}

@fragment fn fs_main(i: VOut) -> @location(0) vec4f {
  // The same frame as the shader of the engine, from the derivatives of the screen.
  let geo = normalize(i.normal);
  let dp1 = dpdx(i.world); let dp2 = dpdy(i.world);
  let uv1 = dpdx(i.uv.xy); let uv2 = dpdy(i.uv.xy);
  let c0 = textureSample(color0, linear_, i.uv.xy); let c1 = textureSample(color1, linear_, i.uv.xy);
  let d0 = textureSample(detail0, linear_, i.uv.xy); let d1 = textureSample(detail1, linear_, i.uv.xy);
  let top = i.uv.z > 0.5;
  let base = pow(select(c0, c1, top).rgb, vec3f(2.2));
  let detail = select(d0, d1, top);
  let p2 = cross(dp2, geo); let p1 = cross(geo, dp1);
  let t = p2 * uv1.x + p1 * uv2.x;
  let b = p2 * uv1.y + p1 * uv2.y;
  let inv = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-20));
  let xy = vec2f(detail.a, detail.g) * 2.0 - 1.0;
  let n = normalize((t * xy.x + b * xy.y) * inv + geo * sqrt(max(1.0 - dot(xy, xy), 0.01)));
  let v = normalize(cam.eye.xyz - i.world);
  var c = base * mix(vec3f(0.20, 0.18, 0.16), vec3f(0.46, 0.52, 0.60), n.y * 0.5 + 0.5);
  c += lamp(n, v, normalize(vec3f(-0.55, 0.75, 0.70)), vec3f(1.75, 1.65, 1.5), base, detail.r);
  c += lamp(n, v, normalize(vec3f(0.85, 0.25, 0.35)), vec3f(0.30, 0.36, 0.45), base, detail.r);
  c += lamp(n, v, normalize(vec3f(0.3, 0.5, -0.9)), vec3f(0.6, 0.65, 0.75), base, detail.r);
  c = c * (2.2 * c + 0.03) / (c * (2.1 * c + 0.55) + 0.14);
  return vec4f(pow(c, vec3f(1.0 / 2.2)), 1.0);
}
