//! Trees and palms of PHOTOREAL, with their simple versions for the distance. TOASTER draws those of
//! `jungle.rs`. Same trunk and height, so colliders and cover do not depend on the graphics mode.
//! They go after the ground tiles in the list of the renderer.

use glam::Vec3;
use std::f32::consts::TAU;

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::{MeshKind, MeshTraits};
use wiel_engine::types::*;

use super::jungle::leaf;
use super::{city_meshes, ground_tiles, plants, town};
use crate::game::ids::MeshId;

const LEVELS: usize = 3;
/// Distance at which levels 1 and 2 start, in meters.
const SWITCH: [f32; 2] = [32.0, 60.0];

pub fn count() -> usize {
    // Tree, palm, the leaves close by, and the trees of `plants.rs`
    2 * LEVELS + 1 + plants::TREES.len() * LEVELS
}

/// Position of the first one in the list of the renderer.
pub fn first() -> usize {
    MeshId::ALL_COUNT + city_meshes::count() + town::count() + ground_tiles::count()
}

/// What PHOTOREAL draws instead of `mesh`, seen from the square root of `d2` meters.
pub fn detailed(mesh: MeshId, d2: f32, leaves: f32) -> Option<MeshIndex> {
    let kind = match mesh {
        MeshId::JungleTree if leaves > 0.0 && d2 <= leaves * leaves => return Some(MeshIndex(first() + LEVELS * 2)),
        MeshId::JungleTree => 0,
        MeshId::Palm => 1,
        _ => {
            let k = plants::TREES.iter().position(|&t| t == mesh)?;
            return Some(MeshIndex(first() + 2 * LEVELS + 1 + k * LEVELS + level(d2)));
        }
    };
    Some(MeshIndex(first() + kind * LEVELS + level(d2)))
}

fn level(d2: f32) -> usize {
    SWITCH.iter().filter(|&&d| d2 > d * d).count()
}

pub fn build(k: usize) -> MeshData {
    if let Some(k) = k.checked_sub(2 * LEVELS + 1) {
        return plants::tree(k / LEVELS, k % LEVELS);
    }
    match k / LEVELS {
        0 => tree(k % LEVELS, false),
        2 => tree(0, true),
        _ => palm(k % LEVELS),
    }
}

/// The last level casts the shadow of all of them: the cached shadow does not change with the distance.
pub fn traits(k: usize) -> MeshTraits {
    let last = match k.checked_sub(2 * LEVELS + 1) {
        Some(k) => first() + 2 * LEVELS + 1 + (k / LEVELS) * LEVELS + LEVELS - 1,
        None => first() + (k / LEVELS % 2) * LEVELS + LEVELS - 1,
    };
    MeshTraits { kind: MeshKind::Full, shadow_mesh: Some(MeshIndex(last)), ..Default::default() }
}

// Close-up sprigs by Lucas Diaz Cano (eba09fb).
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

/// Emergent tree, 13 m, at three levels: fewer and wider leaves with the distance.
fn tree(level: usize, dense: bool) -> MeshData {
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
            if dense {
                sprig(&mut b, stalk, direction, length, width, k * 29 + j, shade);
            } else {
                leaf(&mut b, stalk, direction, length, width, mul_rgb(shade, 0.73), shade, 22);
            }
        }
    }
    b.finish_raw()
}

/// Leaning palm, 7 m, at the same three levels.
fn palm(level: usize) -> MeshData {
    let fronds = [8, 7, 5][level];
    let pairs = [4, 5, 4][level];
    let cover = [1.0, 1.22, 1.44][level];
    let mut b = MeshBuilder::new(MAT_BARK);
    let bark = srgb(0.46, 0.39, 0.30);
    b.tube_c(&[(v3(0.0, -0.3, 0.0), 0.26, bark), (v3(0.15, 1.8, 0.0), 0.17, bark), (v3(0.55, 4.2, 0.0), 0.14, bark), (v3(1.15, 6.6, 0.0), 0.11, bark)], 8, true);
    let top = v3(1.15, 6.6, 0.0);
    b.mat(MAT_FOLIAGE);
    let (deep, lit) = (srgb(0.16, 0.27, 0.09), srgb(0.40, 0.50, 0.18));
    // Curved rachises with narrower pinnae. Far levels retain the
    // crown envelope with fewer, slightly wider leaflets.
    for k in 0..fronds {
        let a = k as f32 * 2.3999631;
        let lift = 0.76 - 0.64 * k as f32 / (fronds-1) as f32;
        let d = v3(a.cos(), 0.0, a.sin());
        let side = v3(-d.z, 0.0, d.x);
        let len = 3.15 + hash2(k, 3) * 0.55;
        let curve = 0.94 + hash2(k, 19) * 0.24;
        let spine = |s: f32| top + d * (len * s) + Vec3::Y * (lift * len * s - curve * len * s * s);
        if level == 0 {
            // Piecewise-linear, tapered rachis. Leaflet bases attach to
            // this exact visible spine rather than the unsampled curve.
            let nodes = [spine(0.0), spine(0.5), spine(1.0)];
            let wind = |s: f32| (48.0 * s.clamp(0.0, 1.0)).round() as i8;
            let rachis = |s: f32| {
                let u = s.clamp(0.0, 1.0) * 2.0;
                let i = (u.floor() as usize).min(1);
                nodes[i].lerp(nodes[i+1], u - i as f32)
            };
            // Two triangles (both windings) per segment. Matching shared
            // vertex wind weights prevent tears as the crown flexes.
            let rib = lerp_rgb(deep, lit, 0.47);
            for j in 0..2 {
                let u = j as f32/2.0;
                let v = (j+1) as f32/2.0;
                let w0 = 0.047*(1.0-u)+0.009;
                let w1 = 0.047*(1.0-v)+0.009;
                let a = nodes[j]-side*w0;
                let b0 = nodes[j]+side*w0;
                let c = nodes[j+1]+side*w1;
                let e = nodes[j+1]-side*w1;
                let n = (Vec3::Y + d * 0.18).normalize();
                b.part(wind(u)).blade(a,b0,c,n,rib,rib,wind(v));
                b.part(wind(v)).blade(c,e,a,n,rib,rib,wind(u));
            }
            for i in 0..pairs {
                let s = 0.16 + i as f32 * (0.70 / pairs as f32);
                let shape = (std::f32::consts::PI * (s*0.94+0.06)).sin().max(0.12);
                for sg in [-1.0f32, 1.0] {
                    let h = hash2(k*12+i*2+if sg>0.0 {1} else {0},51);
                    // Palm leaflets have a narrow insertion, a broad
                    // middle and an elongated hanging point. Vary the
                    // angle and length along the rachis, not at runtime.
                    let u = s + sg*0.008*(0.5+h);
                    let root = rachis(u);
                    let span = (0.39+0.58*shape)*(1.0-0.29*s)*(0.92+0.16*h);
                    let end = rachis((u+0.20+0.07*h).min(1.0)) +
                        side*sg*span - Vec3::Y*(0.18+0.38*shape);
                    let axis = end-root;
                    let chord = axis.cross(Vec3::Y).normalize_or(d);
                    let mid = root + axis*0.42 + Vec3::Y*(0.10+0.07*shape);
                    let width = (0.13+0.085*shape)*(0.86+0.22*h);
                    let left = mid-chord*width;
                    let right = mid+chord*width;
                    let n0 = (left-root).cross(right-root).normalize_or(Vec3::Y);
                    let n1 = (right-end).cross(left-end).normalize_or(Vec3::Y);
                    let up = |n: Vec3| if n.y < 0.0 {-n} else {n};
                    let base = lerp_rgb(deep,lit,0.23+s*0.40);
                    let mid_col = lerp_rgb(base,lit,0.34+0.20*h);
                    let wroot=wind(u);
                    let wmid=(wroot+8).min(56);
                    let wtip=(wmid+10).min(66);
                    if i == 0 || i+1 == pairs {
                        // Small basal and terminal leaflets use one triangle;
                        // spend the extra topology on the broader middle.
                        let back = rachis((u+0.07).min(1.0));
                        b.part(wroot).blade(root,back,end,up(n1),base,lerp_rgb(base,lit,0.65),wtip);
                    } else {
                        b.part(wmid).blade(left,right,root,up(n0),mid_col,mul_rgb(base,0.78),wroot);
                        b.part(wmid).blade(right,left,end,up(n1),mid_col,lerp_rgb(base,lit,0.65),wtip);
                    }
                }
            }
            b.part(wind(0.90)).blade(rachis(0.90)-side*0.10,rachis(0.90)+side*0.10,
                spine(1.04),(Vec3::Y-d*0.24).normalize(),deep,lit,50);
            b.part(0);
            continue;
        }
        for i in 0..pairs {
            let s = 0.10 + i as f32 * (0.72 / pairs as f32);
            let shape = (std::f32::consts::PI * (s * 0.94 + 0.06)).sin().max(0.12);
            let wide = (0.31 + 0.52 * shape) * (1.0 - 0.40 * s) * cover;
            let base = lerp_rgb(deep, lit, 0.23 + s * 0.38);
            for sg in [-1.0f32, 1.0] {
                let skew = 0.12 + 0.055 * hash2(k * 12 + i * 2 + if sg>0.0 {1} else {0}, 51);
                let tip = spine((s + skew).min(1.02)) + side * sg * wide - Vec3::Y * (0.18 + 0.24 * shape);
                // Narrower overlap along the rachis; distinct pinnae in silhouette.
                b.blade(spine(s), spine((s + (0.54 / pairs as f32)).min(1.0)), tip,
                    (Vec3::Y + side * sg * 0.45 + d * 0.12).normalize(),
                    mul_rgb(base, 0.78), lerp_rgb(base, lit, 0.62), (12.0 + 38.0 * s) as i8);
            }
        }
        if level>0 || k<4 {
            b.blade(spine(0.85) - side * 0.13, spine(0.85) + side * 0.13, spine(1.04),
                (Vec3::Y - d * 0.24).normalize(), deep, lit, 48);
        }
    }
    b.finish_raw()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::jungle;

    fn top(m: &MeshData) -> f32 {
        m.vertices.iter().map(|v| v.position[1]).fold(0.0, f32::max)
    }

    #[test]
    fn detailed_leaves_only_replace_nearby_trees() {
        let dense = 2 * LEVELS;
        assert_eq!(build(dense).indices.len() / 3, 5464);
        assert_eq!(traits(dense).shadow_mesh, traits(0).shadow_mesh);
        assert_eq!(detailed(MeshId::JungleTree, 121.0, 12.0), Some(MeshIndex(first() + dense)));
        assert_eq!(detailed(MeshId::JungleTree, 169.0, 12.0), detailed(MeshId::JungleTree, 169.0, 0.0));
        assert_eq!(detailed(MeshId::Palm, 1.0, 32.0), detailed(MeshId::Palm, 1.0, 0.0));
    }

    #[test]
    fn detailed_plants_stay_within_budget_and_size() {
        for (kind, old) in [jungle::tree(), jungle::palm()].iter().enumerate() {
            let tris: Vec<usize> = (0..LEVELS).map(|l| build(kind * LEVELS + l).indices.len() / 3).collect();
            println!("{tris:?} against {}", old.indices.len() / 3);
            assert!(tris[0] <= old.indices.len() / 3 * 21 / 20);
            assert!(tris.windows(2).all(|w| w[1] < w[0]));
            for l in 0..LEVELS {
                let (new, old) = (top(&build(kind * LEVELS + l)), top(old));
                println!("level {l}: {new:.2} m against {old:.2} m");
                assert!((new - old).abs() < 1.5);
            }
        }
    }

    #[test]
    fn the_level_goes_with_the_distance() {
        let at = |d: f32| detailed(MeshId::Palm, d * d, 0.0).unwrap().0 - first();
        assert_eq!([at(5.0), at(40.0), at(90.0)], [3, 4, 5]);
        assert!(detailed(MeshId::Fern, 0.0, 0.0).is_none());
        assert_eq!(first() + count(), crate::game::models::custom_tile(0).0);
    }
}
