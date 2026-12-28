//! Writes a person that the engine can move: the mesh with its bones and simpler levels (`.chr`) and its
//! textures (`.tex`). The layouts are those of `characters.rs` in the engine.

use std::collections::HashMap;
use std::path::Path;

use glam::{Mat3, Mat4, Vec2, Vec3};

use super::atlas::{self, Atlas};
use super::bvh::Bvh;
use super::expr::slots;
use super::field::tetra;
use super::mesher::{simplify, Rules};
use super::paint::display;
use super::shapes::Mesh;
use super::{parallel, Detail, Model, Part};

const BONES: usize = 13;
const BODY: usize = 0;
const HEAD: usize = 1;
const HIPS: usize = 2;
/// Right arm, its elbow and forearm; the same of the left; thigh and shin of the left and of the right
const RU: usize = 3;
const RFU: usize = 4;
const RF: usize = 5;
const LU: usize = 6;
const LFU: usize = 7;
const LF: usize = 8;
const LT: usize = 9;
const LS: usize = 10;
const RT: usize = 11;
const RS: usize = 12;
pub const UPPER_ARM: f32 = 0.29;
pub const THIGH: f32 = 0.42;
pub const SHIN: f32 = 0.41;
pub const BOOT: f32 = 0.09;
pub const HIP: f32 = THIGH + SHIN + BOOT;
/// Share of the triangles that each level keeps
const LEVELS: [f32; 3] = [1.0, 0.35, 0.10];
/// The engine takes 30,000
const MOST: usize = 29_800;

/// Axes of each bone while the person stands with the arms open.
pub fn frames(shoulder: Vec3, neck: Vec3) -> [Mat4; BONES] {
    let limb = |o: Vec3, d: Vec3, face: Vec3| {
        let y = -d.normalize();
        let z = (face - y * face.dot(y)).normalize();
        Mat4::from_translation(o) * Mat4::from_mat3(Mat3::from_cols(y.cross(z), y, z))
    };
    let hips = Mat4::from_translation(Vec3::Y * HIP);
    let mut out = [hips; BONES];
    out[HEAD] = hips * Mat4::from_translation(neck);
    let pole = Vec3::new(0.0, 0.86, -0.50);
    for (s, [u, fu, f, t, sh]) in [(-1.0, [RU, RFU, RF, RT, RS]), (1.0, [LU, LFU, LF, LT, LS])] {
        let at = Vec3::Y * HIP + shoulder * Vec3::new(s, 1.0, 1.0);
        let d = Vec3::X * s;
        out[u] = limb(at, d, pole);
        out[fu] = limb(at + d * UPPER_ARM, d, pole);
        out[f] = limb(at + d * UPPER_ARM, d, Vec3::NEG_Y);
        out[t] = hips * Mat4::from_rotation_y(s * 0.10) * Mat4::from_translation(Vec3::X * (s * 0.098)) * Mat4::from_rotation_z(s * 0.045);
        out[sh] = out[t] * Mat4::from_translation(Vec3::Y * -THIGH);
    }
    out
}

fn step(x: f32, a: f32, b: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// How much a point follows each bone, by where the joints are.
fn weights(p: Vec3, rig: &str, shoulder: Vec3, neck: Vec3) -> Result<[f32; BONES], String> {
    let mut w = [0.0; BONES];
    let (x, y, left) = (p.x.abs(), p.y, p.x > 0.0);
    let elbow = UPPER_ARM + shoulder.x;
    // The limits below are those of a marine
    let (high, up_neck) = (y + 0.53293 - shoulder.y, y + 0.65876 - neck.y);
    let side = |l: usize, r: usize| if left { l } else { r };
    let arm = |w: &mut [f32; BONES], k: f32| {
        let hinge = (1.0 - (x - elbow).abs() / 0.06).clamp(0.0, 1.0);
        w[side(LFU, RFU)] += k * hinge;
        w[if x < elbow { side(LU, RU) } else { side(LF, RF) }] += k * (1.0 - hinge);
    };
    match rig {
        "body" => w[BODY] = 1.0,
        "head" => w[HEAD] = 1.0,
        "hips" => w[HIPS] = 1.0,
        "neck" => {
            let k = step(up_neck, 1.545, 1.60);
            (w[HEAD], w[BODY]) = (k, 1.0 - k);
        }
        "jacket" => {
            let a = step(x + 0.21037 - shoulder.x, 0.150, 0.250) * step(high, 1.285, 1.375);
            arm(&mut w, a);
            let up = step(y, 0.955, 1.10);
            let skirt = 0.45 * step(-y, -0.955, -0.885);
            w[BODY] += (1.0 - a) * up;
            w[HIPS] += (1.0 - a) * (1.0 - up) * (1.0 - skirt);
            let share = step(p.x, -0.05, 0.05);
            w[LT] += (1.0 - a) * (1.0 - up) * skirt * share;
            w[RT] += (1.0 - a) * (1.0 - up) * skirt * (1.0 - share);
        }
        "arm" => arm(&mut w, 1.0),
        "hand" => w[side(LF, RF)] = 1.0,
        "legs" => {
            let (k, s, share) = (step(-y, -0.945, -0.800), step(-y, -0.565, -0.435), step(p.x, -0.03, 0.03));
            w[HIPS] = 1.0 - k;
            for (t, sh, q) in [(LT, LS, share), (RT, RS, 1.0 - share)] {
                w[t] += k * (1.0 - s) * q;
                w[sh] += k * s * q;
            }
        }
        "shin" => w[side(LS, RS)] = 1.0,
        "thigh" => w[side(LT, RT)] = 1.0,
        other => return Err(format!("nobody knows the rig `{other}`")),
    }
    let sum: f32 = w.iter().sum();
    Ok(w.map(|v| v / sum))
}

/// Everything in one mesh.
struct Whole {
    mesh: Mesh,
    /// Part of each triangle and of each point
    face_part: Vec<u32>,
    point_part: Vec<u32>,
}

fn assemble(parts: &[Part]) -> Whole {
    let mut w = Whole { mesh: Mesh::default(), face_part: Vec::new(), point_part: Vec::new() };
    for (i, p) in parts.iter().enumerate() {
        w.mesh.join(&p.mesh);
        w.face_part.extend(std::iter::repeat_n(i as u32, p.mesh.tris.len()));
        w.point_part.extend(std::iter::repeat_n(i as u32, p.mesh.points.len()));
    }
    w
}

/// Pixels without a triangle take the color of their neighbors.
fn spread(image: &mut [[f32; 4]], full: &mut [bool], size: usize, times: usize) {
    for _ in 0..times {
        let grown = parallel(size * size, |i| {
            if full[i] {
                return None;
            }
            let (x, y) = (i % size, i / size);
            let (mut sum, mut n) = ([0.0f32; 4], 0.0);
            for j in [(x > 0).then(|| i - 1), (x + 1 < size).then(|| i + 1), (y > 0).then(|| i - size), (y + 1 < size).then(|| i + size)].into_iter().flatten().filter(|&j| full[j]) {
                sum.iter_mut().zip(image[j]).for_each(|(a, b)| *a += b);
                n += 1.0;
            }
            (n > 0.0).then(|| sum.map(|v| v / n))
        });
        for (i, g) in grown.into_iter().enumerate() {
            if let Some(c) = g {
                image[i] = c;
                full[i] = true;
            }
        }
    }
    let (mut mean, mut n) = ([0.0f32; 4], 0.0);
    for (c, _) in image.iter().zip(full.iter()).filter(|f| *f.1) {
        mean.iter_mut().zip(c).for_each(|(a, b)| *a += b);
        n += 1.0;
    }
    let mean = mean.map(|v| v / f32::max(n, 1.0));
    image.iter_mut().zip(full.iter()).filter(|f| !*f.1).for_each(|(c, _)| *c = mean);
}

/// Four pixels by four in 8 bytes: two colors and the mixes between them.
fn bc1(block: &[[f32; 4]; 16]) -> [u8; 8] {
    let p: [Vec3; 16] = std::array::from_fn(|i| Vec3::new(block[i][0], block[i][1], block[i][2]));
    let mean = p.iter().sum::<Vec3>() / 16.0;
    let mut m = Mat3::ZERO;
    for q in &p {
        let d = *q - mean;
        m += Mat3::from_cols(d * d.x, d * d.y, d * d.z);
    }
    let mut axis = Vec3::new(0.6, 0.7, 0.4);
    for _ in 0..6 {
        axis = (m * axis).normalize_or(Vec3::splat(0.577));
    }
    let (lo, hi) = p.iter().map(|q| (*q - mean).dot(axis)).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let pack = |c: Vec3| {
        let c = c.clamp(Vec3::ZERO, Vec3::ONE);
        ((c.x * 31.0 + 0.5) as u16) << 11 | ((c.y * 63.0 + 0.5) as u16) << 5 | (c.z * 31.0 + 0.5) as u16
    };
    let open = |c: u16| Vec3::new((c >> 11) as f32 / 31.0, ((c >> 5) & 63) as f32 / 63.0, (c & 31) as f32 / 31.0);
    let mut best = (f32::MAX, [0u8; 8]);
    let mut ends = [mean + axis * hi, mean + axis * lo];
    for _ in 0..3 {
        let (mut a, mut b) = (pack(ends[0]), pack(ends[1]));
        if a < b {
            (a, b) = (b, a);
        }
        let (ca, cb) = (open(a), open(b));
        let list = [ca, cb, ca.lerp(cb, 1.0 / 3.0), ca.lerp(cb, 2.0 / 3.0)];
        let (mut bits, mut error) = (0u32, 0.0);
        // Least squares for the next try
        let (mut aa, mut ab, mut bb, mut va, mut vb) = (0.0f32, 0.0f32, 0.0f32, Vec3::ZERO, Vec3::ZERO);
        for (i, q) in p.iter().enumerate() {
            let k = if a == b { 0 } else { (0..4).min_by(|x, y| list[*x].distance_squared(*q).total_cmp(&list[*y].distance_squared(*q))).unwrap() };
            error += list[k].distance_squared(*q);
            bits |= (k as u32) << (i * 2);
            let w = [1.0, 0.0, 2.0 / 3.0, 1.0 / 3.0][k];
            aa += w * w;
            ab += w * (1.0 - w);
            bb += (1.0 - w) * (1.0 - w);
            va += *q * w;
            vb += *q * (1.0 - w);
        }
        if error < best.0 {
            let mut out = [0; 8];
            out[..2].copy_from_slice(&a.to_le_bytes());
            out[2..4].copy_from_slice(&b.to_le_bytes());
            out[4..].copy_from_slice(&bits.to_le_bytes());
            best = (error, out);
        }
        let det = aa * bb - ab * ab;
        if det.abs() < 1e-6 {
            break;
        }
        ends = [(va * bb - vb * ab) / det, (vb * aa - va * ab) / det];
    }
    best.1
}

/// The fourth channel, with eight steps between its ends, and then the other three.
fn bc3(block: &[[f32; 4]; 16]) -> [u8; 16] {
    let v: [f32; 16] = std::array::from_fn(|i| block[i][3].clamp(0.0, 1.0) * 255.0);
    let hi = v.iter().fold(0.0f32, |a, b| a.max(*b)).round();
    let lo = v.iter().fold(255.0f32, |a, b| a.min(*b)).round();
    let mut out = [0u8; 16];
    (out[0], out[1]) = (hi as u8, lo as u8);
    if hi > lo {
        let mut bits = 0u64;
        for (i, x) in v.iter().enumerate() {
            // Seven steps from `hi` to `lo`: 0 is `hi`, 1 is `lo`, and 2 to 7 the ones between
            let k = ((hi - x) / (hi - lo) * 7.0).round().clamp(0.0, 7.0) as u64;
            bits |= (match k { 0 => 0, 7 => 1, k => k + 1 }) << (i * 3);
        }
        out[2..8].copy_from_slice(&bits.to_le_bytes()[..6]);
    }
    out[8..].copy_from_slice(&bc1(block));
    out
}

/// Every size of an image, down to 4 pixels, one after the other.
fn sizes(image: &[[f32; 4]], mut size: usize, color: bool) -> Vec<u8> {
    const GAMMA: f32 = 2.2;
    let mut a: Vec<[f32; 4]> = image.to_vec();
    if color {
        a.iter_mut().for_each(|c| c[..3].iter_mut().for_each(|v| *v = v.max(0.0).powf(GAMMA)));
    }
    let mut out = Vec::new();
    loop {
        let side = size / 4;
        let blocks: Vec<Vec<u8>> = parallel(side, |by| {
            let mut row = Vec::with_capacity(side * 16);
            for bx in 0..side {
                let block: [[f32; 4]; 16] = std::array::from_fn(|i| {
                    let c = a[(by * 4 + i / 4) * size + bx * 4 + i % 4];
                    if color { [c[0].powf(1.0 / GAMMA), c[1].powf(1.0 / GAMMA), c[2].powf(1.0 / GAMMA), 1.0] } else { c }
                });
                if color { row.extend(bc1(&block)) } else { row.extend(bc3(&block)) }
            }
            row
        });
        out.extend(blocks.into_iter().flatten());
        if size == 4 {
            return out;
        }
        let half = size / 2;
        a = parallel(half * half, |i| {
            let (x, y) = (i % half * 2, i / half * 2);
            let four = [a[y * size + x], a[y * size + x + 1], a[(y + 1) * size + x], a[(y + 1) * size + x + 1]];
            std::array::from_fn(|k| four.iter().map(|c| c[k]).sum::<f32>() * 0.25)
        });
        size = half;
    }
}

/// What the paint and the fine surface say at each pixel.
struct Bake<'a> {
    model: &'a Model,
    whole: &'a Whole,
    normals: &'a [[Vec3; 3]],
    tree: &'a Bvh,
}

impl Bake<'_> {
    /// Point on the triangle, its normal there, the fine point, the fine normal and the shade of the fold
    fn surface(&self, t: usize, k: Vec2) -> (Vec3, Vec3, Vec3, f32) {
        let k = [1.0 - k.x - k.y, k.x, k.y];
        let c = self.whole.mesh.corners(t);
        let p: Vec3 = (0..3).map(|i| c[i] * k[i]).sum();
        let n = (0..3).map(|i| self.normals[t][i] * k[i]).sum::<Vec3>().normalize_or(Vec3::Y);
        let part = &self.model.parts[self.whole.face_part[t] as usize];
        let out = Mat3::from_mat4(part.inverse).transpose();
        let back = || part.inverse.inverse();
        match &part.detail {
            Detail::None => (n, p, n, 1.0),
            Detail::Field(f, cell) => {
                let mut q = p;
                for _ in 0..2 {
                    q -= n * f.at(part.inverse.transform_point3(q)).clamp(-0.006, 0.006);
                }
                let g = (out * f.normal(part.inverse.transform_point3(q), (cell * 0.25).min(0.0011))).normalize_or(n);
                (n, q, if g.dot(n) > 0.25 { g } else { n }, 1.0)
            }
            Detail::Fine(f) => match f.tree.nearest(part.inverse.transform_point3(p), 0.06) {
                Some(near) => {
                    let g = (out * f.tree.normal_at(&near)).normalize_or(n);
                    (n, back().transform_point3(near.at), if g.dot(n) > 0.2 { g } else { n }, f.tree.mixed(&near, &f.depth))
                }
                None => (n, p, n, 1.0),
            },
        }
    }

    fn part(&self, t: usize) -> &Part {
        &self.model.parts[self.whole.face_part[t] as usize]
    }

    fn color(&self, t: usize, k: Vec2, open: f32) -> [f32; 4] {
        let (_, q, g, depth) = self.surface(t, k);
        let part = self.part(t);
        let (c, _) = self.model.looks[part.look].at(&mut slots(q, g, part.inverse.transform_point3(q)));
        let ao = self.model.ir.parts[part.ir].ao;
        let c = c * depth * (1.0 - (1.0 - open) * 0.85 * ao);
        [display(c.x), display(c.y), display(c.z), 1.0]
    }

    /// Slope across the texture and down it, and how rough it is
    fn detail(&self, t: usize, k: Vec2, uv: [Vec2; 3]) -> [f32; 4] {
        let (n, q, mut g, _) = self.surface(t, k);
        let part = self.part(t);
        let local = |p: Vec3| part.inverse.transform_point3(p);
        if let Some(r) = &part.relief {
            let s = tetra(&|p| r.run(&mut slots(p, g, local(p))), q, 0.0008);
            g = (g - (s - g * g.dot(s))).normalize_or(g);
        }
        let c = self.whole.mesh.corners(t);
        let (e1, e2, d1, d2) = (c[1] - c[0], c[2] - c[0], uv[1] - uv[0], uv[2] - uv[0]);
        let sign = d1.perp_dot(d2).signum();
        // v grows down in the texture
        let (du, dv) = ((e1 * d2.y - e2 * d1.y) * sign, (e2 * d1.x - e1 * d2.x) * sign);
        let flat = |a: Vec3| (a - n * a.dot(n)).normalize_or_zero();
        let (_, rough) = self.model.looks[part.look].at(&mut slots(q, g, local(q)));
        // The shader takes its derivatives with y down, which turns both axes around
        [rough, 0.5 - 0.5 * g.dot(flat(dv)), 0.0, 0.5 - 0.5 * g.dot(flat(du))]
    }

    fn shade(&self, t: usize, k: Vec2) -> f32 {
        let (n, q, ..) = self.surface(t, k);
        self.tree.open(q + n * 0.003, n, 0.11, 32)
    }
}

/// Bytes of the `.chr` and of the `.tex`.
pub fn pack(model: &Model) -> Result<(Vec<u8>, Vec<u8>), String> {
    let ir = &model.ir;
    let (size, shoulder, neck) = (ir.size, Vec3::from(ir.shoulder), Vec3::from(ir.neck));
    if !size.is_power_of_two() || size < 64 {
        return Err(format!("the size of the texture is {size}, and it has to be a power of two"));
    }
    let whole = assemble(&model.parts);
    let count = whole.mesh.tris.len();
    eprintln!("[sculpt] {count} triangles in {} parts", model.parts.len());
    if count > MOST {
        let mut list: Vec<_> = model.parts.iter().map(|p| (p.mesh.tris.len(), ir.parts[p.ir].look.as_str())).collect();
        list.sort_by(|a, b| b.0.cmp(&a.0));
        return Err(format!("{count} triangles, and the engine takes {MOST}. The largest parts: {:?}", &list[..list.len().min(12)]));
    }
    let layer = |t: usize| ir.parts[model.parts[whole.face_part[t] as usize].ir].layer;
    let normals: Vec<[Vec3; 3]> = whole.mesh.corner_normals(60.0);
    let tree = Bvh::new(&whole.mesh);
    let bake = Bake { model, whole: &whole, normals: &normals, tree: &tree };

    let half = size / 2;
    let (mut colors, mut details, mut atlases) = (Vec::new(), Vec::new(), Vec::new());
    for l in 0..2 {
        let keep: Vec<bool> = (0..count).map(|t| layer(t) == l).collect();
        let dense: Vec<f32> = (0..count).map(|t| ir.parts[model.parts[whole.face_part[t] as usize].ir].dense).collect();
        let mut a = atlas::unfold(&whole.mesh, &keep, &dense, size, 2.5 * size as f32 / 1024.0);
        // The pieces of both layers do not share numbers
        let first = (l as u32) << 24;
        a.chart.iter_mut().for_each(|c| *c = c.wrapping_add(first));
        a.uv = a.uv.into_iter().map(|((c, i), p)| ((c + first, i), p)).collect();

        let small = atlas::raster(&whole.mesh, &a, &keep, half);
        let mut full: Vec<bool> = small.iter().map(|p| p.0 != u32::MAX).collect();
        let used = full.iter().filter(|f| **f).count() as f32 / full.len() as f32;
        let mut shade: Vec<[f32; 4]> = parallel(small.len(), |i| if small[i].0 == u32::MAX { [1.0; 4] } else { [bake.shade(small[i].0 as usize, small[i].1), 0.0, 0.0, 0.0] });
        spread(&mut shade, &mut full.clone(), half, 3);
        let mut detail = parallel(small.len(), |i| if small[i].0 == u32::MAX { [0.8, 0.5, 0.0, 0.5] } else { bake.detail(small[i].0 as usize, small[i].1, a.corners(&whole.mesh, small[i].0 as usize)) });
        spread(&mut detail, &mut full, half, 8);
        drop(small);

        let large = atlas::raster(&whole.mesh, &a, &keep, size);
        let open = |x: usize, y: usize| {
            let at = |x: i32, y: i32| shade[y.clamp(0, half as i32 - 1) as usize * half + x.clamp(0, half as i32 - 1) as usize][0];
            let (fx, fy) = (x as f32 * 0.5 - 0.25, y as f32 * 0.5 - 0.25);
            let (ix, iy, tx, ty) = (fx.floor() as i32, fy.floor() as i32, fx.rem_euclid(1.0), fy.rem_euclid(1.0));
            (at(ix, iy) * (1.0 - tx) + at(ix + 1, iy) * tx) * (1.0 - ty) + (at(ix, iy + 1) * (1.0 - tx) + at(ix + 1, iy + 1) * tx) * ty
        };
        let mut color = parallel(large.len(), |i| if large[i].0 == u32::MAX { [0.0; 4] } else { bake.color(large[i].0 as usize, large[i].1, open(i % size, i / size)) });
        let mut full: Vec<bool> = large.iter().map(|p| p.0 != u32::MAX).collect();
        spread(&mut color, &mut full, size, 12);
        eprintln!("[sculpt] layer {l}: {:.0}% of the texture is used", used * 100.0);
        colors.push(color);
        details.push(detail);
        atlases.push(a);
    }
    let mut tex = Vec::new();
    colors.iter().for_each(|c| tex.extend(sizes(c, size, true)));
    details.iter().for_each(|d| tex.extend(sizes(d, half, false)));

    let merged = Atlas {
        chart: (0..count).map(|t| atlases[layer(t)].chart[t]).collect(),
        uv: atlases.iter().flat_map(|a| a.uv.iter().map(|(k, v)| (*k, *v))).collect(),
    };
    Ok((mesh_bytes(model, &whole, &merged, shoulder, neck)?, tex))
}

fn mesh_bytes(model: &Model, whole: &Whole, atlas: &Atlas, shoulder: Vec3, neck: Vec3) -> Result<Vec<u8>, String> {
    let ir = &model.ir;
    let rig = |i: u32| ir.parts[model.parts[whole.point_part[i as usize] as usize].ir].rig.as_str();
    let (mut vertices, mut total, mut indices, mut ranges) = (Vec::<u8>::new(), 0usize, Vec::<u16>::new(), Vec::new());
    for ratio in LEVELS {
        // Each triangle keeps its number, to know its piece of texture
        let mut mesh = whole.mesh.clone();
        let mut source: Vec<u32> = (0..mesh.tris.len() as u32).collect();
        if ratio < 1.0 {
            let charts = |a: u32, around: &[Vec<u32>]| {
                let mut c: Vec<u32> = around[a as usize].iter().map(|&t| atlas.chart[t as usize]).collect();
                c.sort_unstable();
                c.dedup();
                c
            };
            let ok = |a: u32, b: u32, around: &[Vec<u32>]| {
                let mine = charts(a, around);
                if mine.len() == 1 {
                    return atlas.uv.contains_key(&(mine[0], b));
                }
                // A point of a seam only goes along the seam
                let both: Vec<u32> = around[a as usize].iter().copied().filter(|t| around[b as usize].contains(t)).collect();
                mine.len() == 2 && both.len() == 2 && atlas.chart[both[0] as usize] != atlas.chart[both[1] as usize] && mine.iter().all(|c| atlas.uv.contains_key(&(*c, b)))
            };
            let want = (mesh.tris.len() as f32 * ratio) as usize;
            let (few, went) = simplify(&mesh, &Rules { faces: want, error: 1.0, free: 0.0, only: Some(&ok), fixed: None });
            // The triangles that are left, with the number they had
            source = (0..whole.mesh.tris.len() as u32).filter(|&t| { let [a, b, c] = whole.mesh.tris[t as usize].map(|i| went[i as usize]); a != b && b != c && a != c }).collect();
            mesh = Mesh { points: few.points, tris: source.iter().map(|&t| whole.mesh.tris[t as usize].map(|i| went[i as usize])).collect() };
        }
        let normals = mesh.corner_normals(60.0);
        let mut seen: HashMap<(u32, u32, [i32; 3]), u32> = HashMap::new();
        let (mut arm, mut tris) = (Vec::new(), Vec::with_capacity(mesh.tris.len()));
        for (t, tri) in mesh.tris.iter().enumerate() {
            let old = source[t] as usize;
            let (chart, sheet) = (atlas.chart[old], ir.parts[model.parts[whole.face_part[old] as usize].ir].layer);
            let mut out = [0u32; 3];
            for k in 0..3 {
                let (i, n) = (tri[k], normals[t][k]);
                let key = (i, chart, (n * 40.0).round().as_ivec3().to_array());
                if let Some(&v) = seen.get(&key) {
                    out[k] = v;
                    continue;
                }
                let p = mesh.points[i as usize];
                let w = weights(p, rig(i), shoulder, neck)?;
                let mut top: [usize; BONES] = std::array::from_fn(|b| b);
                top.sort_by(|a, b| w[*b].total_cmp(&w[*a]));
                let sum: f32 = top[..4].iter().map(|&b| w[b]).sum();
                let mut q = [0, 1, 2, 3].map(|j| (w[top[j]] / sum * 255.0).round() as i32);
                q[0] += 255 - q.iter().sum::<i32>();
                let uv = (atlas.uv[&(chart, i)].clamp(Vec2::ZERO, Vec2::ONE) * 65_535.0).round();
                p.to_array().iter().for_each(|v| vertices.extend(v.to_le_bytes()));
                vertices.extend((n * 127.0).round().to_array().map(|v| v as i8 as u8));
                vertices.push(sheet as u8);
                vertices.extend((uv.x as u16).to_le_bytes());
                vertices.extend((uv.y as u16).to_le_bytes());
                vertices.extend(top[..4].iter().map(|&b| b as u8));
                vertices.extend(q.map(|v| v as u8));
                arm.push(w[RU..=LF].iter().sum::<f32>() > 0.98);
                let id = arm.len() as u32 - 1;
                seen.insert(key, id);
                out[k] = id;
            }
            tris.push(out);
        }
        // The triangles of the arms go first: the first person draws only those
        tris.sort_by_key(|t| !t.iter().all(|&i| arm[i as usize]));
        let arms = tris.iter().filter(|t| t.iter().all(|&i| arm[i as usize])).count();
        ranges.push([indices.len() as u32, tris.len() as u32 * 3, arms as u32 * 3]);
        if total + arm.len() > 65_535 {
            return Err(format!("{} vertices among all the levels, and the engine takes 65535", total + arm.len()));
        }
        indices.extend(tris.iter().flatten().map(|&i| (i as usize + total) as u16));
        eprintln!("[sculpt] level {ratio}: {} triangles, {} vertices, {arms} of the arms", tris.len(), arm.len());
        total += arm.len();
    }
    let mut out = b"WCH1".to_vec();
    out.extend((total as u32).to_le_bytes());
    out.extend((indices.len() as u32).to_le_bytes());
    ranges.iter().flatten().for_each(|v| out.extend(v.to_le_bytes()));
    [shoulder, neck].iter().flat_map(|v| v.to_array()).for_each(|v| out.extend(v.to_le_bytes()));
    frames(shoulder, neck).iter().flat_map(|m| m.inverse().to_cols_array()).for_each(|v| out.extend(v.to_le_bytes()));
    out.extend(vertices);
    indices.iter().for_each(|i| out.extend(i.to_le_bytes()));
    Ok(out)
}

/// `folder/<file>.chr` and `folder/<file>.tex`.
pub fn write(model: &Model, folder: &Path, file: &str) -> Result<(), String> {
    let (chr, tex) = pack(model)?;
    let put = |ext: &str, b: &[u8]| std::fs::write(folder.join(format!("{file}.{ext}")), b).map_err(|e| format!("{file}.{ext}: {e}"));
    put("chr", &chr)?;
    put("tex", &tex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_keep_their_colors() {
        let two: [[f32; 4]; 16] = std::array::from_fn(|i| if i % 4 < 2 { [1.0, 0.0, 0.0, 1.0] } else { [0.0, 0.0, 1.0, 0.0] });
        let b = bc3(&two);
        assert_eq!((b[0], b[1]), (255, 0));
        let (c0, c1) = (u16::from_le_bytes([b[8], b[9]]), u16::from_le_bytes([b[10], b[11]]));
        assert_eq!((c0, c1), (0xF800, 0x001F));
        let bits = u32::from_le_bytes([b[12], b[13], b[14], b[15]]);
        assert_eq!(bits & 0xFF, 0b0101_0000);
    }

    #[test]
    fn a_small_person_has_every_level_and_weights_that_add_up() {
        let ir = serde_json::from_str(
            r##"{"name":"p","kind":"person","shoulder":[0.21,0.53,-0.02],"neck":[0,0.66,0],"size":64,"looks":{"skin":{"base":"#C08060"}},"parts":[
            {"source":{"from":"field","cell":0.03,"sharp":false,"shape":{"op":"limb","a":[0.1,1.45,0],"b":[0.7,1.45,0],"ra":0.06,"rb":0.04}},"look":"skin","rig":"arm","mirror":true,"faces":600},
            {"source":{"from":"field","cell":0.03,"sharp":false,"shape":{"op":"ball","at":[0,1.2,0],"r":0.2}},"look":"skin","rig":"body","layer":0,"faces":500}]}"##,
        )
        .unwrap();
        let (chr, tex) = pack(&super::super::model(ir, Path::new("."), &super::super::Cache::none()).unwrap()).unwrap();
        let u = |i: usize| u32::from_le_bytes(chr[i..i + 4].try_into().unwrap()) as usize;
        let (n, k) = (u(4), u(8));
        assert_eq!(chr.len(), 12 + 36 + 24 + 13 * 64 + n * 28 + k * 2);
        assert!(u(16) > u(28) && u(28) > u(40) && u(40) > 0, "{} {} {}", u(16), u(28), u(40));
        assert!(u(20) > 0 && u(20) < u(16));
        let first = 12 + 36 + 24 + 13 * 64;
        assert!((0..n).all(|v| chr[first + v * 28 + 24..first + v * 28 + 28].iter().map(|w| *w as u32).sum::<u32>() == 255));
        // Two sheets of 64 with 8 bytes a block, and two of 32 with 16
        let blocks = |s: usize| (2..=s.ilog2()).map(|p| (1usize << (p - 2)).pow(2)).sum::<usize>();
        assert_eq!(tex.len(), 2 * blocks(64) * 8 + 2 * blocks(32) * 16);
        assert!((frames(Vec3::new(0.21, 0.53, 0.0), Vec3::Y)[LF].w_axis.x - 0.50).abs() < 1e-5);
    }
}
