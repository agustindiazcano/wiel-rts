//! What can be built: walls, wire, turrets, lamps and the shells of the buildings, in two styles.
//! Fronts look to +Z, and long pieces run along X.

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const TAU: f32 = std::f32::consts::TAU;

/// Who makes it: army engineers, androids of the colony, or the people of the desert town.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Style {
    Army,
    Colony,
    Adobe,
}

const CYAN: Rgb = [0.10, 0.75, 1.0];
const AMBER: Rgb = [1.0, 0.55, 0.12];

fn steel(k: f32) -> Rgb {
    mul_rgb(srgb(0.52, 0.53, 0.54), k)
}

fn white(k: f32) -> Rgb {
    mul_rgb(srgb(0.80, 0.81, 0.80), k)
}

fn olive(k: f32) -> Rgb {
    mul_rgb(srgb(0.42, 0.42, 0.29), k)
}

/// Slab of concrete with a wide foot, or armored panels with a lit seam. 6 x 2.6 m.
pub fn wall(style: Style) -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    if style == Style::Colony {
        b.mat(MAT_PAINT);
        b.rbox(v3(0.0, 0.28, 0.0), v3(5.98, 0.56, 0.90), 0.06, steel(0.55));
        for k in 0..3 {
            let x = -2.0 + k as f32 * 2.0;
            b.rbox(v3(x, 1.50, 0.0), v3(1.92, 1.95, 0.52), 0.10, white(1.0));
            b.rbox(v3(x, 1.55, 0.0), v3(1.30, 1.15, 0.60), 0.06, white(0.74));
        }
        b.rbox(v3(0.0, 2.52, 0.0), v3(5.98, 0.18, 0.62), 0.05, steel(0.6));
        b.mat(MAT_GLOW);
        for s in [-1.0f32, 1.0] {
            b.bx(v3(0.0, 0.60, s * 0.30), v3(5.7, 0.05, 0.04), CYAN);
        }
        return b.finish_grounded();
    }
    let grey = srgb(0.60, 0.58, 0.54);
    let m = b.mark();
    for k in 0..3 {
        let x = -2.0 + k as f32 * 2.0;
        b.rbox(v3(x, 0.20, 0.0), v3(1.96, 0.40, 0.90), 0.05, grey);
        b.rbox(v3(x, 1.45, 0.0), v3(1.96, 2.30, 0.34), 0.04, grey);
        b.rbox(v3(x, 0.55, 0.0), v3(1.96, 0.40, 0.56), 0.10, grey);
    }
    b.paint(m, |p, _, c| lerp_rgb(mul_rgb(c, 0.80 + 0.40 * fbm3(p * 1.7, 3)), srgb(0.55, 0.38, 0.26), smooth(0.7, 0.0, p.y) * 0.45));
    b.mat(MAT_GUNMETAL);
    for k in 0..3 {
        for s in [-0.45f32, 0.45] {
            let x = -2.0 + k as f32 * 2.0 + s;
            b.tube(&[v3(x - 0.09, 2.58, 0.0), v3(x - 0.09, 2.70, 0.0), v3(x + 0.09, 2.70, 0.0), v3(x + 0.09, 2.58, 0.0)], 0.018, 0.018, 5, steel(0.5));
        }
    }
    b.finish_grounded()
}

/// Sharpened trunks tied together, or posts with a curtain of energy. 4 x 2.5 m.
pub fn palisade(style: Style) -> MeshData {
    let mut b = MeshBuilder::new(MAT_BARK);
    if style == Style::Colony {
        b.mat(MAT_PAINT);
        for s in [-1.0f32, 1.0] {
            b.rbox(v3(s * 1.86, 1.25, 0.0), v3(0.26, 2.50, 0.34), 0.05, white(0.95));
            b.rbox(v3(s * 1.86, 0.10, 0.0), v3(0.50, 0.20, 0.60), 0.04, steel(0.5));
        }
        b.mat(MAT_GLOW);
        for k in 0..9 {
            b.bx(v3(0.0, 0.32 + k as f32 * 0.25, 0.0), v3(3.5, 0.045, 0.045), [0.06, 0.50, 0.95]);
        }
        for s in [-1.0f32, 1.0] {
            b.bx(v3(s * 1.72, 1.30, 0.0), v3(0.03, 2.10, 0.12), CYAN);
        }
        return b.finish();
    }
    for k in 0..13 {
        let x = -1.85 + k as f32 * 0.308;
        let h = 2.05 + 0.28 * hash2(k, 3);
        let r = 0.150 + 0.02 * hash2(k, 5);
        let col = mul_rgb(srgb(0.50, 0.37, 0.25), 0.75 + 0.5 * hash2(k, 7));
        let lean = (hash2(k, 9) - 0.5) * 0.08;
        b.cyl(v3(x, -0.05, 0.0), v3(x + lean, h, lean), r, r * 0.92, 9, col);
        b.cyl(v3(x + lean, h, lean), v3(x + lean, h + 0.36, lean), r * 0.92, 0.012, 9, srgb(0.68, 0.53, 0.36));
    }
    let beam = srgb(0.44, 0.32, 0.22);
    for y in [0.65f32, 1.65] {
        b.cyl(v3(-1.95, y, -0.20), v3(1.95, y, -0.20), 0.075, 0.07, 7, beam);
    }
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 1.3, -0.05, -1.0), v3(s * 1.3, 1.65, -0.18), 0.07, 0.07, 7, beam);
    }
    b.finish_grounded()
}

/// Low posts with crossed beams that cut what goes through.
pub fn laser_wire() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    for k in 0..3 {
        let x = -1.9 + k as f32 * 1.9;
        b.cyl(v3(x, 0.0, 0.0), v3(x, 0.95, 0.0), 0.07, 0.05, 10, white(0.9));
        b.cyl(v3(x, 0.0, 0.0), v3(x, 0.07, 0.0), 0.22, 0.20, 12, steel(0.5));
    }
    b.mat(MAT_GLOW);
    for k in 0..2 {
        let x = -1.9 + k as f32 * 1.9;
        for (a, c) in [(0.18f32, 0.18f32), (0.82, 0.82), (0.18, 0.82), (0.82, 0.18)] {
            b.cyl(v3(x, a, 0.0), v3(x + 1.9, c, 0.0), 0.012, 0.012, 4, [1.0, 0.10, 0.06]);
        }
    }
    b.finish()
}

/// Frame of a gate, 8 m wide. Its two leaves are apart, since they slide.
pub fn gate_frame(style: Style) -> MeshData {
    let colony = style == Style::Colony;
    let mut b = MeshBuilder::new(if colony { MAT_PAINT } else { MAT_CONCRETE });
    let col = if colony { white(0.95) } else { srgb(0.58, 0.56, 0.52) };
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 3.6, 1.70, 0.0), v3(0.80, 3.40, 0.90), 0.07, col);
        b.rbox(v3(s * 3.6, 0.15, 0.0), v3(0.98, 0.30, 1.10), 0.05, mul_rgb(col, 0.7));
    }
    b.mat(MAT_PAINT);
    for k in 0..12 {
        let c = if k % 2 == 0 { srgb(0.86, 0.66, 0.12) } else { [0.02, 0.02, 0.02] };
        b.bx(v3(-3.03 + k as f32 * 0.55, 0.015, 0.0), v3(0.54, 0.03, 0.22), c);
    }
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 3.6, 3.46, 0.0), v3(0.30, 0.12, 0.30), if colony { CYAN } else { AMBER });
    }
    b.finish_grounded()
}

/// Leaf of a gate, 3.2 m wide, around its middle.
pub fn gate_leaf(style: Style) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let col = if style == Style::Colony { white(0.82) } else { olive(1.0) };
    b.rbox(v3(0.0, 1.45, 0.0), v3(3.18, 2.75, 0.22), 0.04, col);
    for k in 0..4 {
        b.rbox(v3(-1.18 + k as f32 * 0.79, 1.45, 0.0), v3(0.12, 2.55, 0.34), 0.03, mul_rgb(col, 0.72));
    }
    for y in [0.45f32, 2.45] {
        b.rbox(v3(0.0, y, 0.0), v3(3.10, 0.14, 0.32), 0.03, mul_rgb(col, 0.72));
    }
    b.finish()
}

/// Mast of the colony with an armored cabin on top. The deck is at the height of the army tower.
pub fn colony_tower() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.loft(
        &[
            ry(0.0, 0.0, 0.0, 1.55, 1.55, steel(0.6)).p(4.0),
            ry(0.0, 0.4, 0.0, 1.45, 1.45, white(0.9)).p(4.0),
            ry(0.0, 1.6, 0.0, 0.85, 0.85, white(0.95)).p(4.0),
            ry(0.0, 2.9, 0.0, 1.05, 1.05, white(0.95)).p(4.0),
            ry(0.0, 3.25, 0.0, 1.95, 1.95, steel(0.7)).p(5.0),
        ],
        28,
        true,
        true,
    );
    for s in 0..4 {
        let q = Quat::from_rotation_y(s as f32 * TAU / 4.0);
        b.rbox_rot(q * v3(0.0, 3.70, 1.62), v3(3.2, 0.90, 0.18), q, 0.05, white(1.0));
        b.rbox_rot(q * v3(1.62, 4.45, 1.62), v3(0.20, 2.3, 0.20), q, 0.04, steel(0.6));
        b.mat(MAT_GLOW);
        b.bx_rot(q * v3(0.0, 4.10, 1.73), v3(2.6, 0.05, 0.03), q, CYAN);
        b.mat(MAT_PAINT);
    }
    b.loft(&[ry(0.0, 5.55, 0.0, 2.05, 2.05, white(0.9)).p(5.0), ry(0.0, 5.80, 0.0, 1.95, 1.95, white(1.0)).p(5.0), ry(0.0, 6.05, 0.0, 0.9, 0.9, white(0.9)).p(5.0)], 28, true, true);
    b.cyl(v3(0.7, 6.0, 0.7), v3(0.7, 7.6, 0.7), 0.03, 0.015, 6, steel(0.4));
    b.finish_grounded()
}

/// Height of the hinge of the turrets over the ground: they fire over the walls.
pub const TURRET_H: f32 = 2.95;

pub fn turret_base(style: Style) -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    if style == Style::Colony {
        b.mat(MAT_PAINT);
        b.loft(
            &[ry(0.0, 0.0, 0.0, 1.05, 1.05, steel(0.55)), ry(0.0, 0.25, 0.0, 1.0, 1.0, white(0.9)), ry(0.0, 0.8, 0.0, 0.55, 0.55, white(0.95)), ry(0.0, 2.3, 0.0, 0.48, 0.48, white(0.95)), ry(0.0, 2.55, 0.0, 0.72, 0.72, steel(0.65))],
            24,
            true,
            true,
        );
        b.mat(MAT_GLOW);
        b.cyl(v3(0.0, 2.10, 0.0), v3(0.0, 2.18, 0.0), 0.52, 0.52, 24, CYAN);
        return b.finish_grounded();
    }
    b.rbox(v3(0.0, 0.75, 0.0), v3(1.9, 1.5, 1.9), 0.08, srgb(0.58, 0.56, 0.52));
    b.rbox(v3(0.0, 0.12, 0.0), v3(2.2, 0.24, 2.2), 0.05, srgb(0.50, 0.48, 0.45));
    b.mat(MAT_PAINT);
    b.cyl(v3(0.0, 1.5, 0.0), v3(0.0, 2.35, 0.0), 0.52, 0.46, 18, olive(0.8));
    b.cyl(v3(0.0, 2.35, 0.0), v3(0.0, 2.55, 0.0), 0.78, 0.78, 22, olive(0.65));
    b.finish_grounded()
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Head {
    Gun,
    Cannon,
    Flame,
    Missile,
}

impl Head {
    /// Distance from the hinge to the muzzle.
    pub fn reach(self) -> f32 {
        match self {
            Self::Gun => 1.75,
            Self::Cannon => 2.7,
            Self::Flame => 1.5,
            Self::Missile => 1.1,
        }
    }
}

/// Turning part of a turret: the origin is its hinge, `TURRET_H` over the ground.
pub fn turret_head(head: Head, style: Style) -> MeshData {
    let colony = style == Style::Colony;
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (body, dark) = if colony { (white(0.95), steel(0.5)) } else { (olive(1.0), olive(0.6)) };
    let glow = if colony { CYAN } else { AMBER };
    b.cyl(v3(0.0, -0.40, 0.0), v3(0.0, -0.24, 0.0), 0.60, 0.56, 20, dark);
    let barrel = |b: &mut MeshBuilder, x: f32, y: f32, z0: f32, z1: f32, r: f32| {
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(x, y, z0), v3(x, y, z1), r, r * 0.9, 12, steel(0.38));
        b.cyl(v3(x, y, z1 - r * 3.0), v3(x, y, z1), r * 1.35, r * 1.35, 12, steel(0.3));
        b.mat(MAT_PAINT);
    };
    match head {
        Head::Gun => {
            b.rbox(v3(0.0, 0.0, -0.10), v3(0.85, 0.56, 1.20), 0.10, body);
            b.rbox(v3(0.62, -0.05, -0.15), v3(0.34, 0.42, 0.62), 0.05, dark);
            for s in [-0.16f32, 0.16] {
                barrel(&mut b, s, 0.02, 0.4, 1.75, 0.055);
            }
        }
        Head::Cannon if colony => {
            b.rbox(v3(0.0, 0.0, -0.25), v3(1.15, 0.80, 1.60), 0.18, body);
            barrel(&mut b, 0.0, 0.0, 0.5, 2.1, 0.15);
            b.mat(MAT_GLOW);
            for k in 0..4 {
                b.cyl(v3(0.0, 0.0, 0.85 + k as f32 * 0.32), v3(0.0, 0.0, 0.92 + k as f32 * 0.32), 0.20, 0.20, 16, glow);
            }
            b.mat(MAT_PAINT);
            for s in [-1.0f32, 1.0] {
                b.rbox(v3(s * 0.20, 0.0, 2.05), v3(0.10, 0.30, 1.25), 0.03, white(0.8));
            }
        }
        Head::Cannon => {
            b.loft(
                &[rz(0.0, 0.02, -1.05, 0.55, 0.32, body).p(4.0), rz(0.0, 0.04, -0.8, 0.78, 0.42, body).p(4.0), rz(0.0, 0.04, 0.35, 0.74, 0.42, body).p(4.0), rz(0.0, 0.02, 0.75, 0.42, 0.28, body).p(3.0)],
                24,
                true,
                true,
            );
            barrel(&mut b, 0.0, 0.02, 0.6, 2.7, 0.10);
            b.rbox(v3(0.35, 0.47, -0.30), v3(0.45, 0.14, 0.50), 0.05, dark);
        }
        Head::Flame if colony => {
            // Coil that throws arcs
            for k in 0..6 {
                let (y, r) = (-0.15 + k as f32 * 0.20, 0.42 - k as f32 * 0.035);
                b.cyl(v3(0.0, y, 0.0), v3(0.0, y + 0.10, 0.0), r, r, 20, steel(0.75));
            }
            b.cyl(v3(0.0, -0.2, 0.0), v3(0.0, 1.15, 0.0), 0.16, 0.14, 12, srgb(0.62, 0.40, 0.22));
            b.mat(MAT_GLOW);
            b.blob(v3(0.0, 1.32, 0.0), Vec3::splat(0.30), 2.0, Quat::IDENTITY, 16, [0.45, 0.60, 1.0]);
        }
        Head::Flame => {
            b.rbox(v3(0.0, 0.0, -0.05), v3(0.60, 0.50, 0.95), 0.08, body);
            for s in [-1.0f32, 1.0] {
                b.cyl(v3(s * 0.50, -0.20, -0.45), v3(s * 0.50, 0.55, -0.45), 0.20, 0.20, 16, srgb(0.62, 0.20, 0.12));
            }
            barrel(&mut b, 0.0, 0.0, 0.4, 1.45, 0.075);
            b.mat(MAT_GLOW);
            b.blob(v3(0.0, -0.10, 1.48), Vec3::splat(0.045), 2.0, Quat::IDENTITY, 6, AMBER);
        }
        Head::Missile => {
            let tip = if colony { srgb(0.25, 0.60, 0.80) } else { srgb(0.70, 0.18, 0.10) };
            b.rbox(v3(0.0, 0.0, -0.1), v3(0.40, 0.50, 0.70), 0.06, dark);
            for s in [-1.0f32, 1.0] {
                b.rbox(v3(s * 0.62, 0.14, 0.05), v3(0.72, 0.72, 1.90), 0.06, body);
                for (x, y) in [(-0.17f32, -0.17f32), (0.17, -0.17), (-0.17, 0.17), (0.17, 0.17)] {
                    let at = |z: f32| v3(s * 0.62 + x, 0.14 + y, z);
                    b.cyl(at(1.0), at(1.012), 0.135, 0.135, 14, [0.012; 3]);
                    b.cyl(at(1.012), at(1.10), 0.085, 0.015, 12, tip);
                }
            }
        }
    }
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, 0.30, 0.42), v3(0.06, 0.05, 0.05), 2.0, Quat::IDENTITY, 8, [1.0, 0.12, 0.06]);
    b.finish()
}

/// Mast with two lamps that point down to +Z.
pub fn flood_lamp(style: Style) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let col = if style == Style::Colony { white(0.95) } else { olive(0.9) };
    b.rbox(v3(0.0, 0.30, 0.0), v3(0.9, 0.6, 0.7), 0.06, col);
    b.cyl(v3(0.0, 0.5, 0.0), v3(0.0, 5.2, 0.0), 0.075, 0.055, 10, steel(0.55));
    b.bx(v3(0.0, 5.2, 0.0), v3(1.7, 0.08, 0.08), steel(0.5));
    let q = Quat::from_rotation_x(0.65);
    for s in [-0.55f32, 0.55] {
        b.rbox_rot(v3(s, 5.25, 0.12), v3(0.62, 0.42, 0.20), q, 0.04, mul_rgb(col, 0.7));
        b.mat(MAT_GLOW);
        b.bx_rot(v3(s, 5.25, 0.12) + q * v3(0.0, 0.0, 0.11), v3(0.52, 0.32, 0.02), q, [1.0, 0.93, 0.78]);
        b.mat(MAT_PAINT);
    }
    b.finish_grounded()
}

/// Four mines, half buried.
pub fn mines(style: Style) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let col = if style == Style::Colony { steel(0.9) } else { olive(0.85) };
    for (x, z) in [(-0.75f32, -0.7f32), (0.8, -0.6), (-0.6, 0.75), (0.7, 0.8)] {
        b.cyl(v3(x, 0.0, z), v3(x, 0.09, z), 0.24, 0.21, 18, col);
        b.cyl(v3(x, 0.09, z), v3(x, 0.13, z), 0.09, 0.08, 12, mul_rgb(col, 0.6));
        b.mat(MAT_GLOW);
        b.blob(v3(x, 0.135, z), v3(0.03, 0.02, 0.03), 2.0, Quat::IDENTITY, 6, [1.0, 0.08, 0.04]);
        b.mat(MAT_PAINT);
    }
    b.finish()
}

/// Diesel generator with its tank, or a small reactor.
pub fn generator(style: Style) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    if style == Style::Colony {
        b.cyl(v3(0.0, 0.0, 0.0), v3(0.0, 0.4, 0.0), 1.5, 1.45, 28, steel(0.55));
        b.mat(MAT_GLOW);
        b.cyl(v3(0.0, 0.4, 0.0), v3(0.0, 2.3, 0.0), 0.62, 0.62, 24, [0.10, 0.70, 0.95]);
        b.mat(MAT_PAINT);
        for k in 0..6 {
            let q = Quat::from_rotation_y(k as f32 * TAU / 6.0);
            b.rbox_rot(q * v3(0.0, 1.35, 0.92), v3(0.34, 2.0, 0.40), q, 0.06, white(0.95));
        }
        b.cyl(v3(0.0, 2.3, 0.0), v3(0.0, 2.7, 0.0), 1.25, 0.8, 28, white(0.9));
        return b.finish_grounded();
    }
    b.rbox(v3(0.0, 1.0, 0.0), v3(3.0, 1.6, 1.4), 0.06, srgb(0.74, 0.58, 0.20));
    b.rbox(v3(0.0, 0.12, 0.0), v3(3.2, 0.24, 1.6), 0.03, steel(0.35));
    for k in 0..9 {
        b.bx(v3(-1.0 + k as f32 * 0.14, 1.1, 0.705), v3(0.07, 0.9, 0.02), [0.02; 3]);
    }
    b.rbox(v3(0.85, 1.25, 0.71), v3(0.7, 0.5, 0.04), 0.02, steel(0.4));
    b.cyl(v3(1.1, 1.8, -0.3), v3(1.1, 2.5, -0.3), 0.09, 0.09, 10, steel(0.4));
    b.cyl(v3(-0.7, 1.95, -0.1), v3(0.4, 1.95, -0.1), 0.24, 0.24, 16, srgb(0.52, 0.18, 0.12));
    b.finish_grounded()
}

/// Half size of the two shells of the buildings (x, z), thickness of the walls and width of the door.
pub const SMALL: (f32, f32) = (4.5, 3.5);
pub const LARGE: (f32, f32) = (7.5, 5.0);
pub const THICK: f32 = 0.36;
pub const DOOR: f32 = 2.0;
pub const STOREY: f32 = 3.2;

/// Four walls with a door to +Z and windows, and the floor. The roof is apart.
pub fn shell(style: Style, large: bool) -> MeshData {
    let (hx, hz) = if large { LARGE } else { SMALL };
    let (mat, col, trim) = match style {
        Style::Army => (MAT_CONCRETE, srgb(0.60, 0.58, 0.52), olive(0.9)),
        Style::Colony => (MAT_PAINT, white(0.98), steel(0.6)),
        Style::Adobe => (MAT_STONE, srgb(0.78, 0.57, 0.42), srgb(0.44, 0.30, 0.20)),
    };
    let mut b = MeshBuilder::new(mat);
    let m = b.mark();
    let h = STOREY;
    // A stretch of wall from `u0` to `u1` with a window in the middle, or without one
    let mut wall = |q: Quat, at: f32, u0: f32, u1: f32, window: bool| {
        let (mid, len) = ((u0 + u1) * 0.5, u1 - u0);
        let mut slab = |u: f32, w: f32, y0: f32, y1: f32| b.rbox_rot(q * v3(u, (y0 + y1) * 0.5, at - THICK * 0.5), v3(w, y1 - y0, THICK), q, 0.03, col);
        if window && len > 2.6 {
            let w = 1.3f32;
            slab((u0 + mid - w * 0.5) * 0.5, mid - w * 0.5 - u0, 0.0, h);
            slab((u1 + mid + w * 0.5) * 0.5, u1 - mid - w * 0.5, 0.0, h);
            slab(mid, w, 0.0, 1.15);
            slab(mid, w, 2.15, h);
        } else {
            slab(mid, len, 0.0, h);
        }
    };
    let (front, back) = (Quat::IDENTITY, Quat::from_rotation_y(std::f32::consts::PI));
    let half_door = DOOR * 0.5;
    wall(front, hz, -hx, -half_door, true);
    wall(front, hz, half_door, hx, true);
    wall(back, hz, -hx, 0.0, false);
    wall(back, hz, 0.0, hx, large);
    for s in [-1.0f32, 1.0] {
        wall(Quat::from_rotation_y(s * TAU / 4.0), hx, -hz + THICK, hz - THICK, true);
    }
    b.rbox(v3(0.0, (2.35 + h) * 0.5, hz - THICK * 0.5), v3(DOOR + 0.04, h - 2.35, THICK), 0.03, col);
    let dirt = if style == Style::Colony { steel(0.7) } else { srgb(0.60, 0.42, 0.29) };
    b.paint(m, |p, _, c| lerp_rgb(mul_rgb(c, 0.84 + 0.32 * fbm3(p * 1.3, 3)), dirt, smooth(0.9, 0.0, p.y) * 0.5));
    // Frame of the door and floor
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * (half_door + 0.07), 1.2, hz), v3(0.16, 2.4, THICK + 0.10), 0.02, trim);
    }
    b.rbox(v3(0.0, 2.42, hz), v3(DOOR + 0.30, 0.16, THICK + 0.10), 0.02, trim);
    if style == Style::Colony {
        b.mat(MAT_GLOW);
        b.bx(v3(0.0, 2.56, hz + 0.20), v3(DOOR, 0.05, 0.04), CYAN);
        for s in [-1.0f32, 1.0] {
            b.bx(v3(s * (hx + 0.01), 2.85, 0.0), v3(0.03, 0.06, hz * 1.7), CYAN);
        }
    }
    b.mat(if style == Style::Adobe { MAT_WOOD } else { MAT_CONCRETE });
    b.bx(v3(0.0, 0.03, 0.0), v3(hx * 2.0 - 0.3, 0.06, hz * 2.0 - 0.3), if style == Style::Adobe { srgb(0.45, 0.32, 0.22) } else { srgb(0.44, 0.45, 0.45) });
    b.finish()
}

pub fn roof(style: Style, large: bool) -> MeshData {
    let (hx, hz) = if large { LARGE } else { SMALL };
    let y = STOREY;
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    match style {
        Style::Army => {
            b.rbox(v3(0.0, y + 0.15, 0.0), v3(hx * 2.0 + 0.5, 0.30, hz * 2.0 + 0.5), 0.05, srgb(0.55, 0.53, 0.48));
            // Sandbag parapet, vent and aerial
            b.mat(MAT_CLOTH);
            for k in 0..((hx * 2.0) / 0.75) as i32 {
                let x = -hx + 0.35 + k as f32 * 0.75;
                for s in [-1.0f32, 1.0] {
                    b.blob(v3(x, y + 0.43, s * (hz - 0.05)), v3(0.40, 0.15, 0.24), 2.8, Quat::IDENTITY, 8, mul_rgb(srgb(0.62, 0.52, 0.36), 0.8 + 0.4 * hash2(k, s as i32)));
                }
            }
            b.mat(MAT_PAINT);
            b.rbox(v3(-hx * 0.45, y + 0.65, 0.0), v3(1.2, 0.7, 1.0), 0.05, steel(0.7));
            b.cyl(v3(hx * 0.6, y + 0.3, -hz * 0.4), v3(hx * 0.6, y + 3.0, -hz * 0.4), 0.035, 0.015, 6, steel(0.4));
        }
        Style::Colony => {
            b.mat(MAT_PAINT);
            b.loft(
                &[ry(0.0, y, 0.0, hx + 0.18, hz + 0.18, steel(0.6)).p(8.0), ry(0.0, y + 0.3, 0.0, hx + 0.18, hz + 0.18, white(0.95)).p(8.0), ry(0.0, y + 0.95, 0.0, hx - 0.9, hz - 0.9, white(1.0)).p(6.0)],
                40,
                true,
                true,
            );
            b.rbox(v3(-hx * 0.4, y + 1.15, 0.0), v3(1.6, 0.5, 1.6), 0.08, steel(0.65));
            b.mat(MAT_ANODIZED);
            b.bx_rot(v3(hx * 0.35, y + 1.25, 0.0), v3(2.4, 0.06, 1.8), Quat::from_rotation_x(0.25), srgb(0.10, 0.16, 0.34));
        }
        Style::Adobe => {
            b.mat(MAT_STONE);
            let c = srgb(0.76, 0.55, 0.40);
            b.rbox(v3(0.0, y + 0.10, 0.0), v3(hx * 2.0, 0.20, hz * 2.0), 0.04, mul_rgb(c, 0.8));
            for s in [-1.0f32, 1.0] {
                b.rbox(v3(0.0, y + 0.35, s * (hz - 0.15)), v3(hx * 2.0, 0.55, 0.32), 0.10, c);
                b.rbox(v3(s * (hx - 0.15), y + 0.35, 0.0), v3(0.32, 0.55, hz * 2.0), 0.10, c);
            }
            b.mat(MAT_BARK);
            for k in 0..(hx * 1.6) as i32 {
                let x = -hx + 0.7 + k as f32 * 1.25;
                b.cyl(v3(x, y - 0.12, hz - 0.1), v3(x, y - 0.12, hz + 0.45), 0.09, 0.09, 8, srgb(0.42, 0.29, 0.19));
            }
        }
    }
    b.finish()
}

/// Furniture that only shows inside.
pub fn bunk() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    for (x, z) in [(-0.45f32, -0.95f32), (0.45, -0.95), (-0.45, 0.95), (0.45, 0.95)] {
        b.cyl(v3(x, 0.0, z), v3(x, 1.75, z), 0.028, 0.028, 8, steel(0.45));
    }
    for y in [0.45f32, 1.30] {
        b.rbox(v3(0.0, y, 0.0), v3(0.92, 0.06, 1.94), 0.02, steel(0.5));
        b.mat(MAT_CLOTH);
        b.rbox(v3(0.0, y + 0.10, 0.0), v3(0.86, 0.14, 1.86), 0.05, olive(1.1));
        b.rbox(v3(0.0, y + 0.21, -0.72), v3(0.60, 0.11, 0.34), 0.05, srgb(0.78, 0.76, 0.70));
        b.mat(MAT_PAINT);
    }
    b.finish_grounded()
}

pub fn shelf() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let boxes = [olive(1.0), srgb(0.52, 0.42, 0.28), steel(0.8), srgb(0.60, 0.24, 0.16)];
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.98, 1.0, 0.0), v3(0.05, 2.0, 0.50), steel(0.45));
    }
    for k in 0..4 {
        let y = 0.12 + k as f32 * 0.58;
        b.bx(v3(0.0, y, 0.0), v3(1.95, 0.04, 0.50), steel(0.5));
        for i in 0..4 {
            let h = hash2(i, k);
            if h > 0.2 && k < 3 {
                let s = 0.24 + 0.14 * h;
                b.rbox(v3(-0.70 + i as f32 * 0.46, y + 0.02 + s * 0.5, 0.0), v3(0.36, s, 0.34), 0.03, boxes[(h * 17.0) as usize % 4]);
            }
        }
    }
    b.finish_grounded()
}

pub fn table() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    let wood = srgb(0.52, 0.39, 0.27);
    b.rbox(v3(0.0, 0.76, 0.0), v3(1.8, 0.06, 0.95), 0.015, wood);
    for (x, z) in [(-0.8f32, -0.38f32), (0.8, -0.38), (-0.8, 0.38), (0.8, 0.38)] {
        b.bx(v3(x, 0.37, z), v3(0.08, 0.74, 0.08), mul_rgb(wood, 0.8));
    }
    for (x, s) in [(-0.45f32, 1.0f32), (0.5, -1.0)] {
        b.bx(v3(x, 0.45, s * 0.85), v3(0.42, 0.05, 0.42), wood);
        b.bx(v3(x, 0.72, s * 1.05), v3(0.42, 0.50, 0.04), wood);
        for (i, k) in [(-0.17f32, -0.17f32), (0.17, -0.17), (-0.17, 0.17), (0.17, 0.17)] {
            b.bx(v3(x + i, 0.22, s * 0.85 + k), v3(0.04, 0.44, 0.04), mul_rgb(wood, 0.8));
        }
    }
    b.mat(MAT_PLAIN);
    b.bx(v3(0.2, 0.795, 0.05), v3(0.62, 0.006, 0.44), srgb(0.72, 0.68, 0.54));
    b.finish_grounded()
}

/// Desk with lit screens.
pub fn console() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.rbox(v3(0.0, 0.40, 0.0), v3(2.2, 0.80, 0.70), 0.05, steel(0.6));
    b.bx_rot(v3(0.0, 0.86, 0.12), v3(2.1, 0.05, 0.55), Quat::from_rotation_x(0.2), steel(0.35));
    for (k, light) in [[0.08, 0.45, 0.60], [0.10, 0.55, 0.25], [0.60, 0.35, 0.08]].into_iter().enumerate() {
        let x = -0.70 + k as f32 * 0.70;
        b.rbox(v3(x, 1.28, -0.20), v3(0.62, 0.42, 0.06), 0.02, steel(0.25));
        b.mat(MAT_GLOW);
        b.bx(v3(x, 1.28, -0.165), v3(0.54, 0.34, 0.01), light);
        b.mat(MAT_PAINT);
    }
    b.finish_grounded()
}

pub fn med_bed() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.rbox(v3(0.0, 0.40, 0.0), v3(0.80, 0.16, 2.0), 0.04, white(0.9));
    b.mat(MAT_CLOTH);
    b.rbox(v3(0.0, 0.55, 0.0), v3(0.76, 0.14, 1.94), 0.05, srgb(0.74, 0.82, 0.84));
    b.rbox(v3(0.0, 0.66, -0.75), v3(0.52, 0.10, 0.32), 0.04, white(1.05));
    b.mat(MAT_PAINT);
    for (x, z) in [(-0.34f32, -0.9f32), (0.34, -0.9), (-0.34, 0.9), (0.34, 0.9)] {
        b.cyl(v3(x, 0.0, z), v3(x, 0.36, z), 0.03, 0.03, 8, steel(0.6));
    }
    b.cyl(v3(0.62, 0.0, -0.8), v3(0.62, 1.8, -0.8), 0.018, 0.018, 6, steel(0.7));
    b.rbox(v3(0.62, 1.62, -0.8), v3(0.16, 0.26, 0.07), 0.03, srgb(0.66, 0.14, 0.12));
    b.rbox(v3(-0.70, 1.15, -0.85), v3(0.40, 0.32, 0.12), 0.03, steel(0.4));
    b.mat(MAT_GLOW);
    b.bx(v3(-0.70, 1.15, -0.785), v3(0.32, 0.22, 0.01), [0.08, 0.60, 0.28]);
    b.finish_grounded()
}

/// Rack with rifles.
pub fn gun_rack() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.rbox(v3(0.0, 0.95, -0.12), v3(2.0, 1.9, 0.08), 0.02, olive(0.8));
    b.rbox(v3(0.0, 0.12, 0.05), v3(2.0, 0.24, 0.34), 0.03, olive(0.65));
    b.mat(MAT_GUNMETAL);
    for k in 0..7 {
        let x = -0.84 + k as f32 * 0.28;
        b.rbox(v3(x, 0.52, 0.03), v3(0.05, 0.52, 0.15), 0.02, [0.03, 0.03, 0.03]);
        b.rbox(v3(x, 0.93, 0.02), v3(0.045, 0.36, 0.09), 0.015, steel(0.32));
        b.cyl(v3(x, 1.10, 0.02), v3(x, 1.58, 0.02), 0.012, 0.010, 7, steel(0.4));
    }
    b.finish_grounded()
}
