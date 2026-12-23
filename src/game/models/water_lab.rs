//! WATER LAB: a deep basin with a beach and a jetty, and the mesh of its moving surface.

use glam::Vec2;

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

const FLOOR: f32 = -8.0;
/// Top of the jetty, and its rectangle: half width, far end and where it joins the beach.
pub const JETTY_H: f32 = 1.7;
const JETTY: (f32, f32, f32) = (2.6, -2.0, 34.0);
/// The beach rises from here towards +Z.
const TOE: f32 = 12.0;
const SLOPE: f32 = 0.45;
/// Water this deep stops who walks.
const WADE: f32 = 0.6;
pub const MAX_HEIGHT: f32 = JETTY_H;

fn beach(z: f32) -> f32 {
    let up = FLOOR + (z - TOE).max(0.0) * SLOPE;
    // Behind the arena the land ends as well.
    let down = JETTY_H - (z - 62.0).max(0.0) * 0.8;
    up.min(down).clamp(FLOOR, JETTY_H)
}

pub fn height(x: f32, z: f32) -> f32 {
    let q = Vec2::new((x.abs() - JETTY.0).max(0.0), (JETTY.1 - z).max(z - JETTY.2).max(0.0));
    beach(z).max(JETTY_H - 1.5 * q.length())
}

/// Closest place to `p` where somebody can stand.
pub fn footing(p: Vec2, margin: f32) -> Vec2 {
    let beach = Vec2::new(p.x, p.y.max(TOE + (-WADE - FLOOR) / SLOPE + margin));
    let half = JETTY.0 + (JETTY_H + WADE) / 1.5 * 0.7 - margin;
    let jetty = Vec2::new(p.x.clamp(-half, half), p.y.max(JETTY.1 - 0.9 + margin));
    if p.distance_squared(beach) < p.distance_squared(jetty) { beach } else { jetty }
}

pub fn ground() -> MeshData {
    let (sand, wet, stone, deep) = (srgb(0.80, 0.72, 0.54), srgb(0.55, 0.47, 0.34), srgb(0.50, 0.50, 0.48), srgb(0.60, 0.56, 0.42));
    grid(160.0, MAT_TERRAIN, height, |x, y, z, _| {
        let c = if y > beach(z) + 0.05 {
            stone
        } else if y > 0.0 {
            lerp_rgb(wet, sand, (y / 0.7).clamp(0.0, 1.0))
        } else {
            lerp_rgb(wet, deep, (-y / 3.0).clamp(0.0, 1.0))
        };
        mul_rgb(c, 0.86 + 0.28 * fbm3(glam::Vec3::new(x * 0.25, 0.0, z * 0.25), 3))
    })
}

/// Surface with a line per meter in the arena, where the waves need them, and ever fewer outside.
pub fn surface() -> MeshData {
    let mut lines: Vec<f32> = (-50..=50).map(|k| k as f32).collect();
    let (mut at, mut step) = (50.0f32, 1.0f32);
    while at < 900.0 {
        step *= 1.45;
        at += step;
        lines.push(at);
        lines.insert(0, -at);
    }
    let n = lines.len();
    let color = srgb(0.10, 0.27, 0.33);
    let mut mesh = MeshData { vertices: Vec::with_capacity(n * n), indices: Vec::with_capacity(n * n * 6) };
    for &z in &lines {
        mesh.vertices.extend(lines.iter().map(|&x| Vertex::pack_full([x, 0.0, z], [0.0, 1.0, 0.0], color, 0, MAT_WATER)));
    }
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let k = (j * n + i) as u16;
            let below = k + n as u16;
            mesh.indices.extend([k, below, below + 1, k, below + 1, k + 1]);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footing_is_on_the_beach_or_the_jetty() {
        for x in -20..=20 {
            for z in -20..=20 {
                let p = Vec2::new(x as f32 * 2.1, z as f32 * 2.1);
                let q = footing(p, 0.4);
                assert!(height(q.x, q.y) > -WADE - 0.05, "{p} -> {q}: {}", height(q.x, q.y));
                assert!(footing(q, 0.4).distance(q) < 1e-3);
            }
        }
        assert_eq!(footing(Vec2::ZERO, 0.4), Vec2::ZERO);
        assert_eq!(height(20.0, -10.0), FLOOR);
    }
}
