//! Pure decorative tree mesh construction. No scene/game state, physics, collision, cover or shadow policy.
use glam::Vec3;
use std::f32::consts::TAU;
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

// Cambered lanceolate blade: shoulder + widest chord + tapered tip.
fn organic_leaf(b: &mut MeshBuilder, p: Vec3, d: Vec3, len: f32, width: f32, shade: Rgb, bend: i8) {
    let side = d.cross(Vec3::Y).normalize_or(Vec3::X) * width * 0.5;
    let a = p + d * len * 0.30 + Vec3::Y * len * 0.035;
    let m = p + d * len * 0.64 + Vec3::Y * len * 0.025;
    let end = p + d * len - Vec3::Y * len * 0.22;
    let al = a - side * 0.74; let ar = a + side * 0.74;
    let ml = m - side; let mr = m + side;
    let n = (Vec3::Y + d * 0.35).normalize();
    let deep = mul_rgb(shade, 0.78);
    b.blade(p, al, ar, n, deep, shade, bend / 2);
    b.blade(al, ml, ar, n, deep, shade, bend / 2);
    b.blade(ar, ml, mr, n, shade, shade, bend);
    b.blade(ml, end, mr, n, shade, mul_rgb(shade, 1.06), bend);
}

/// Close-view art experiment: replace each oversized blade with a connected sprig of smaller leaves.
/// This is the optional near-only experiment; all normal and distant LOD geometry stays identical.
fn sprig(b: &mut MeshBuilder, root: Vec3, axis: Vec3, length: f32, width: f32, seed: i32, shade: Rgb) {
    let side = axis.cross(Vec3::Y).normalize_or(Vec3::X);
    let tip = root + axis * length - Vec3::Y * length * 0.12;
    let mid = root.lerp(tip, 0.49) + Vec3::Y * length * 0.07;
    // Two thin two-sided segments of visible stem; avoid disconnected floating blades.
    let stem_col = mul_rgb(shade, 0.62);
    let radius = 0.012 * length;
    let stem_normal = (Vec3::Y + axis * 0.15).normalize();
    for (a, z, w) in [(root, mid, 8), (mid, tip, 18)] {
        b.blade(a - side * radius, a + side * radius, z, stem_normal, stem_col, shade, w);
    }
    for i in 0..5 {
        let g = hash2(seed * 13 + i, 171);
        let t = 0.07 + i as f32 * 0.183;
        let on_stem = if t < 0.49 { root.lerp(mid, t / 0.49) }
                      else { mid.lerp(tip, (t - 0.49) / 0.51) };
        let sign = if i % 2 == 0 { -1.0 } else { 1.0 };
        let d = if i == 4 { axis } else {
            (axis * (0.52 + 0.16 * g) + side * sign * (0.65 + g * 0.2)
             + Vec3::Y * ((g - 0.5) * 0.65)).normalize()
        };
        let l = length * (if i == 4 { 0.37 } else { 0.43 + 0.10 * g });
        let w = width * (0.57 + 0.12 * g);
        let c = mul_rgb(shade, 0.78 + 0.24 * g);
        organic_leaf(b, on_stem, d, l, w, c, (8.0 + t * 18.0) as i8);
    }
}

pub fn tree(level: usize, experimental: bool, leaf: fn(&mut MeshBuilder, Vec3, Vec3, f32, f32, Rgb, Rgb, i8)) -> MeshData {
    let leaves = [13, 8, 5][level];
    let coverage: f32 = [1.0, 1.18, 1.42][level];
    let mut b = MeshBuilder::new(MAT_BARK);
    let bark = srgb(0.40, 0.33, 0.26);
    b.tube_c(&[(v3(0.0, -0.4, 0.0), 0.62, bark), (v3(0.05, 1.2, 0.0), 0.40, bark), (v3(0.22, 5.0, 0.1), 0.30, bark), (v3(0.05, 9.0, 0.0), 0.22, bark), (v3(0.1, 11.6, 0.1), 0.08, bark)], 9, false);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU + 0.4;
        let d = v3(a.cos(), 0.0, a.sin());
        b.cyl(v3(0.0, 1.9, 0.0) + d * 0.22, v3(0.0, -0.3, 0.0) + d * 1.5, 0.10, 0.17, 5, mul_rgb(bark, 0.9));
    }
    // Botany-inspired hierarchical crown: use a folded-leaf crown with
    // independently authored lower detail levels.
    // Distribute leaves along curved
    // branches instead of fans at nine points. All geometry is built once.
    let (deep, lit) = (srgb(0.12, 0.23, 0.09), srgb(0.33, 0.47, 0.19));
    for k in 0..9 {
        let (h, a) = (hash2(k, 5), k as f32 * 2.3999631);
        let top = k == 8;
        let radial = v3(a.cos(), 0.0, a.sin());
        let side = v3(-radial.z, 0.0, radial.x);
        let out = if top { 0.55 } else { 2.7 + h * 1.15 };
        let crown_y = if top { 12.0 } else { 8.6 + h * 2.2 + (k % 3) as f32 * 0.6 };
        let root = v3(0.08, crown_y - 1.8, 0.0);
        let middle = root + radial * out * 0.48 + Vec3::Y * 1.15 + side * (h - 0.5) * 0.3;
        let tip = v3(radial.x * out, crown_y, radial.z * out);
        b.mat(MAT_BARK);
        // Two uncapped cylinder spans cost the same as the previous
        // single capped cylinder. Radius follows a taper, with no runtime work.
        b.tube_c(&[(root, 0.13, bark), (middle, 0.075, bark), (tip, 0.025, bark)], 4, false);
        b.mat(MAT_FOLIAGE);
        for j in 0..leaves {
            let g = hash2(k * 29 + j, 23);
            let u = 0.42 + 0.56 * (j as f32 + 0.4 * g) / leaves as f32;
            let attach = if u < 0.5 { root.lerp(middle, u * 2.0) }
                         else { middle.lerp(tip, u * 2.0 - 1.0) };
            let sign = if j % 2 == 0 { -1.0 } else { 1.0 };
            let angle = (j as f32 * 2.3999631 + h * 2.0).sin();
            let direction = (radial * (0.35 + 0.3 * g) + side * sign * (0.65 + 0.25 * angle)
                + Vec3::Y * (0.32 * angle - 0.16)).normalize();
            let stalk = attach + direction * (0.14 + 0.25 * g);
            let length = (1.45 + 0.60 * g) * coverage.sqrt();
            let width = (0.85 + 0.25 * g) * coverage;
            // Shade inner leaves more deeply and upper/outer tips slightly
            // brighter. This is a baked artistic cue, not a dynamic AO pass.
            let shade = lerp_rgb(deep, lit, (0.15 + 0.55 * u + 0.15 * angle).clamp(0.0,1.0));
            if experimental && level == 0 {
                sprig(&mut b, stalk, direction, length, width, k * 29 + j, shade);
            } else {
                leaf(&mut b, stalk, direction, length, width, mul_rgb(shade, 0.73), shade, 22);
            }
        }
    }
    b.finish_raw()
}

