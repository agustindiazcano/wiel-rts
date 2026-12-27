//! VANGUARD: 100% code-sculpted cyber-tactical blade operator.
//! Built with lofted anatomical forms, beveled exo-armor plates, a sweeping holographic visor,
//! curved drapery cloth segments for spring-physics cape & scarf tails, and a high-frequency
//! plasma-edged katana. Facing +Z, +Y up; anatomical right side is -X.

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

pub const UPPER_ARM: f32 = 0.29;
pub const FOREARM: f32 = 0.27;
pub const THIGH: f32 = 0.44;
pub const SHIN: f32 = 0.43;
pub const BOOT: f32 = 0.09;
pub const HIP_HEIGHT: f32 = THIGH + SHIN + BOOT;

fn carbon() -> Rgb {
    srgb(0.11, 0.125, 0.15)
}
fn ceramic() -> Rgb {
    srgb(0.84, 0.87, 0.90)
}
fn slate() -> Rgb {
    srgb(0.24, 0.28, 0.34)
}
fn trim_gold() -> Rgb {
    srgb(0.86, 0.64, 0.22)
}
fn cyan_glow() -> Rgb {
    [0.16, 0.92, 1.0]
}
fn crimson_cloth() -> Rgb {
    srgb(0.56, 0.11, 0.14)
}
fn dark_cloth() -> Rgb {
    srgb(0.14, 0.16, 0.21)
}

/// Sculpted cyber-tactical torso, beveled ceramic chest armor, articulated spine, glowing core
/// and sweeping armored collar. Origin at hip center.
pub fn body() -> MeshData {
    let mut b = MeshBuilder::new(MAT_MOLDED);
    let c = carbon();
    let w = ceramic();
    let s = slate();

    // Athletic tapered undersuit torso
    b.loft(
        &[
            ry(0.0, -0.12, -0.005, 0.100, 0.088, c),
            ry(0.0, -0.04, 0.000, 0.148, 0.106, c),
            ry(0.0, 0.06, 0.004, 0.132, 0.096, c),
            ry(0.0, 0.16, 0.008, 0.138, 0.102, c),
            ry(0.0, 0.28, 0.012, 0.172, 0.116, c),
            ry(0.0, 0.40, 0.006, 0.194, 0.118, c),
            ry(0.0, 0.47, -0.004, 0.162, 0.098, c),
            ry(0.0, 0.53, -0.008, 0.088, 0.074, c),
            ry(0.0, 0.57, -0.006, 0.064, 0.064, c),
        ],
        20,
        true,
        false,
    );

    // Sculpted ceramic exo-chestplate (front + angled pec plates + high flared collar)
    b.mat(MAT_ANODIZED);
    let chest = b.mark();
    b.blob(v3(0.0, 0.34, 0.115), v3(0.165, 0.135, 0.052), 3.6, Quat::IDENTITY, 20, w);
    b.sculpt(chest, |p, _| {
        let v_cut = (p.x.abs() * 1.8).min(0.16);
        let taper = 1.0 - smooth(0.24, 0.46, p.y) * 0.14;
        v3(p.x * taper, p.y + v_cut * 0.12, p.z - p.x * p.x * 1.35)
    });
    // Sculpted abdominal armor ribs
    for k in 0..3 {
        let y = 0.10 + k as f32 * 0.056;
        let rx = 0.122 + k as f32 * 0.012;
        b.blob(v3(0.0, y, 0.096), v3(rx, 0.025, 0.032), 4.0, Quat::from_rotation_x(-0.10), 14, s);
    }
    // Sweeping back exo-pack & spine vertebrae
    b.blob(v3(0.0, 0.33, -0.118), v3(0.145, 0.155, 0.055), 3.4, Quat::IDENTITY, 18, w);
    for k in 0..5 {
        let y = 0.11 + k as f32 * 0.072;
        b.rbox_rot(v3(0.0, y, -0.135 - (k as f32 * 0.004)), v3(0.048, 0.042, 0.045), Quat::from_rotation_x(0.28), 0.008, s);
    }
    // High swept tactical collar around the neck
    b.loft(
        &[
            ry(0.0, 0.47, -0.012, 0.122, 0.108, w),
            ry(0.0, 0.54, -0.020, 0.116, 0.106, s),
            ry(0.0, 0.58, -0.024, 0.104, 0.098, w),
        ],
        18,
        false,
        false,
    );
    // Angular shoulder pauldrons
    for side in [-1.0_f32, 1.0] {
        let q = Quat::from_rotation_z(-side * 0.38) * Quat::from_rotation_y(side * 0.12);
        b.blob(v3(side * 0.215, 0.445, 0.0), v3(0.082, 0.058, 0.098), 3.2, q, 14, w);
        b.rbox_rot(v3(side * 0.238, 0.465, -0.015), v3(0.030, 0.016, 0.088), q, 0.005, trim_gold());
    }
    // Sleek belt + hip thruster pods
    b.loft(
        &[
            ry(0.0, -0.01, 0.0, 0.156, 0.116, s).p(2.6),
            ry(0.0, 0.04, 0.0, 0.158, 0.118, s).p(2.6),
        ],
        18,
        true,
        true,
    );
    for side in [-1.0_f32, 1.0] {
        b.blob(v3(side * 0.162, 0.01, -0.04), v3(0.036, 0.048, 0.068), 3.0, Quat::from_rotation_x(0.20), 12, w);
    }

    // Glowing cyan chest core, collar strip & back thruster vents
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, 0.355, 0.156), v3(0.042, 0.022, 0.014), 3.0, Quat::IDENTITY, 12, cyan_glow());
    for side in [-1.0_f32, 1.0] {
        b.rbox_rot(v3(side * 0.068, 0.32, -0.168), v3(0.018, 0.085, 0.012), Quat::from_rotation_z(side * 0.18), 0.004, cyan_glow());
        b.rbox_rot(v3(side * 0.168, 0.01, -0.095), v3(0.020, 0.028, 0.012), Quat::IDENTITY, 0.004, cyan_glow());
    }
    b.finish_raw()
}

/// Sculpted aerodynamic cyber-pilot helmet with sweeping cyan holographic visor & aero-fins.
/// Origin at neck pivot.
pub fn head() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let c = carbon();
    let w = ceramic();
    let s = slate();

    // Sleek sculpted cranium shell
    let shell = b.mark();
    b.blob(v3(0.0, 0.125, -0.008), v3(0.104, 0.122, 0.126), 2.5, Quat::IDENTITY, 22, w);
    b.sculpt(shell, |p, _| {
        let jaw = smooth(0.06, -0.02, p.y);
        let back = smooth(-0.04, -0.13, p.z);
        v3(p.x * (1.0 - 0.24 * jaw), p.y + 0.022 * back, p.z + 0.024 * jaw * p.z.max(0.0) - 0.028 * back)
    });
    // Dark carbon chin guard & faceplate under-frame
    b.blob(v3(0.0, 0.055, 0.058), v3(0.072, 0.056, 0.072), 3.0, Quat::from_rotation_x(0.22), 16, c);
    // Top aerodynamic crest ridge
    b.rbox_rot(v3(0.0, 0.238, -0.018), v3(0.028, 0.024, 0.175), Quat::from_rotation_x(-0.14), 0.008, s);
    // Swept-back cyber-pilot aero fins / comms ears
    for side in [-1.0_f32, 1.0] {
        let q = Quat::from_rotation_x(-0.42) * Quat::from_rotation_z(-side * 0.16);
        b.rbox_rot(v3(side * 0.108, 0.145, -0.055), v3(0.016, 0.036, 0.165), q, 0.006, s);
        b.rbox_rot(v3(side * 0.114, 0.128, 0.008), v3(0.014, 0.026, 0.048), Quat::IDENTITY, 0.005, trim_gold());
    }

    // Sweeping curved glowing cyan holographic visor across the eyes
    b.mat(MAT_GLOW);
    let visor = b.mark();
    b.blob(v3(0.0, 0.125, 0.088), v3(0.094, 0.034, 0.044), 3.8, Quat::IDENTITY, 20, cyan_glow());
    b.sculpt(visor, |p, _| {
        let wrap = p.x * p.x * 3.8;
        v3(p.x, p.y + p.x.abs() * 0.14, p.z - wrap)
    });
    b.finish_raw()
}

/// Sculpted upper arm: shoulder -> elbow along -Y.
pub fn upper_arm() -> MeshData {
    let mut b = MeshBuilder::new(MAT_MOLDED);
    let c = carbon();
    let w = ceramic();
    b.loft(
        &[
            ry(0.0, 0.02, 0.0, 0.056, 0.056, c),
            ry(0.0, -0.08, 0.0, 0.052, 0.054, c),
            ry(0.0, -0.20, 0.0, 0.045, 0.046, c),
            ry(0.0, -UPPER_ARM, 0.0, 0.040, 0.042, c),
        ],
        14,
        true,
        true,
    );
    b.mat(MAT_ANODIZED);
    b.blob(v3(0.0, -0.13, -0.012), v3(0.052, 0.092, 0.042), 3.4, Quat::IDENTITY, 12, w);
    b.finish_raw()
}

/// Sculpted cyber-gauntlet forearm + armored bracer + gloved hand: elbow -> wrist along -Y.
pub fn forearm() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let c = carbon();
    let w = ceramic();
    let s = slate();
    b.loft(
        &[
            ry(0.0, 0.02, 0.0, 0.044, 0.046, s),
            ry(0.0, -0.08, 0.0, 0.048, 0.050, w).p(2.6),
            ry(0.0, -0.19, 0.0, 0.038, 0.040, w).p(2.6),
            ry(0.0, -FOREARM, 0.0, 0.032, 0.034, c),
        ],
        14,
        true,
        true,
    );
    // Sculpted forearm bracer fin
    b.rbox_rot(v3(0.0, -0.13, -0.046), v3(0.024, 0.145, 0.018), Quat::from_rotation_x(0.08), 0.005, s);
    // Gloved hand / fist
    b.mat(MAT_MOLDED);
    b.blob(v3(0.0, -FOREARM - 0.042, 0.008), v3(0.034, 0.048, 0.038), 3.2, Quat::IDENTITY, 12, c);
    // Subtle glowing wrist cuff
    b.mat(MAT_GLOW);
    b.loft(&[ry(0.0, -0.225, 0.0, 0.038, 0.040, cyan_glow()), ry(0.0, -0.242, 0.0, 0.037, 0.039, cyan_glow())], 12, false, false);
    b.finish_raw()
}

/// Sculpted athletic thigh with beveled ceramic thigh armor: hip -> knee along -Y.
pub fn thigh() -> MeshData {
    let mut b = MeshBuilder::new(MAT_MOLDED);
    let c = carbon();
    let w = ceramic();
    b.loft(
        &[
            ry(0.0, 0.04, 0.0, 0.076, 0.078, c),
            ry(0.0, -0.12, 0.004, 0.074, 0.076, c),
            ry(0.0, -0.28, 0.002, 0.062, 0.064, c),
            ry(0.0, -THIGH, 0.0, 0.052, 0.054, c),
        ],
        16,
        true,
        true,
    );
    b.mat(MAT_ANODIZED);
    b.blob(v3(0.0, -0.20, 0.028), v3(0.062, 0.155, 0.048), 3.2, Quat::from_rotation_x(0.05), 14, w);
    b.mat(MAT_GLOW);
    b.rbox_rot(v3(0.0, -0.21, 0.076), v3(0.012, 0.115, 0.008), Quat::IDENTITY, 0.003, cyan_glow());
    b.finish_raw()
}

/// Sculpted cyber-greave, angular knee shield & aerodynamic boot: knee -> sole along -Y.
pub fn shin() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let c = carbon();
    let w = ceramic();
    let s = slate();

    // Knee shield
    b.blob(v3(0.0, -0.02, 0.052), v3(0.048, 0.068, 0.032), 3.5, Quat::from_rotation_x(-0.18), 14, w);
    // Tapered cyber-greave
    b.loft(
        &[
            ry(0.0, -0.04, 0.0, 0.056, 0.060, w).p(2.6),
            ry(0.0, -0.16, -0.008, 0.054, 0.064, w).p(2.6),
            ry(0.0, -0.32, -0.004, 0.042, 0.046, s),
            ry(0.0, -SHIN, 0.0, 0.040, 0.044, c),
        ],
        16,
        true,
        true,
    );
    // Sleek armored combat boot
    b.mat(MAT_MOLDED);
    let sole = -(SHIN + BOOT);
    b.blob(v3(0.0, sole + 0.048, 0.055), v3(0.050, 0.046, 0.128), 3.6, Quat::IDENTITY, 16, c);
    b.mat(MAT_ANODIZED);
    b.blob(v3(0.0, sole + 0.056, 0.095), v3(0.044, 0.032, 0.064), 3.2, Quat::from_rotation_x(0.15), 12, w);
    b.mat(MAT_GLOW);
    b.rbox_rot(v3(0.0, sole + 0.044, -0.072), v3(0.034, 0.016, 0.014), Quat::IDENTITY, 0.004, cyan_glow());
    b.finish_raw()
}

/// High-frequency tactical katana: curved dark anodized spine + glowing cyan plasma edge,
/// hexagonal guard & diamond-wrapped handle. Grip origin at (0, 0, 0), blade extends along +Z.
pub fn blade() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let c = carbon();
    let s = slate();

    // Wrapped handle extending back along -Z
    b.loft(
        &[
            ry(0.0, 0.0, -0.26, 0.014, 0.018, c),
            ry(0.0, 0.0, -0.02, 0.016, 0.021, c),
        ],
        10,
        true,
        true,
    );
    // Pommel & hexagonal tsuba guard
    b.rbox_rot(v3(0.0, 0.0, -0.27), v3(0.026, 0.034, 0.024), Quat::IDENTITY, 0.005, trim_gold());
    b.rbox_rot(v3(0.0, 0.0, 0.005), v3(0.068, 0.095, 0.016), Quat::IDENTITY, 0.006, trim_gold());

    // Curved dark metallic katana spine (1.12 m long along +Z, gentle upward sweep in +Y)
    let segs = 12;
    let len = 1.12_f32;
    let mut prev = v3(0.0, 0.010, 0.015);
    for i in 1..=segs {
        let t = i as f32 / segs as f32;
        let z = 0.015 + t * len;
        let curve_y = 0.010 + t * t * 0.075;
        let next = v3(0.0, curve_y, z);
        let thick = 0.008 * (1.0 - 0.55 * t);
        let h = 0.022 * (1.0 - 0.65 * t * t);
        let mid = (prev + next) * 0.5;
        let dir = (next - prev).normalize();
        let q = Quat::from_rotation_arc(Vec3::Z, dir);
        b.rbox_rot(mid, v3(thick, h, (next - prev).length() * 1.06), q, 0.002, s);
        prev = next;
    }

    // Glowing plasma razor edge along the bottom/leading edge of the curve
    b.mat(MAT_GLOW);
    let mut prev_e = v3(0.0, -0.008, 0.015);
    for i in 1..=segs {
        let t = i as f32 / segs as f32;
        let z = 0.015 + t * (len + 0.03);
        let curve_y = -0.008 + t * t * 0.088;
        let next_e = v3(0.0, curve_y, z);
        let mid = (prev_e + next_e) * 0.5;
        let dir = (next_e - prev_e).normalize();
        let q = Quat::from_rotation_arc(Vec3::Z, dir);
        let h = 0.014 * (1.0 - 0.72 * t * t);
        b.rbox_rot(mid, v3(0.0045, h, (next_e - prev_e).length() * 1.08), q, 0.001, cyan_glow());
        prev_e = next_e;
    }
    b.finish_raw()
}

/// Sculpted curved drapery cloth segment for the spring-physics cape/cloak (unit length along +Y,
/// curved C-profile across X with organic cloth ripples — zero flat box edges!).
pub fn cape_segment() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let outer = dark_cloth();
    let inner = crimson_cloth();
    let cols = 8;
    let rows = 3;
    let at = |c: usize, r: usize, off_z: f32| {
        let u = c as f32 / cols as f32 * 2.0 - 1.0; // -1..+1 across width
        let v = r as f32 / rows as f32 - 0.5;       // -0.5..+0.5 along segment length
        let flare = 1.0 + (v + 0.5) * 0.22;
        let arch = -0.18 * u * u;
        let ripple = 0.025 * (u * 5.0).cos() * (0.4 + 0.6 * (v + 0.5));
        v3(u * 0.5 * flare, v, arch + ripple + off_z)
    };
    for r in 0..rows {
        for c in 0..cols {
            let p00 = at(c, r, 0.012);
            let p10 = at(c + 1, r, 0.012);
            let p11 = at(c + 1, r + 1, 0.012);
            let p01 = at(c, r + 1, 0.012);
            let n = (p10 - p00).cross(p01 - p00).normalize_or(Vec3::Z);
            b.quad([p00, p10, p11, p01], outer, n);
            // Rich crimson inner lining (opposite winding)
            let q00 = at(c, r, -0.012);
            let q10 = at(c + 1, r, -0.012);
            let q11 = at(c + 1, r + 1, -0.012);
            let q01 = at(c, r + 1, -0.012);
            b.quad([q00, q01, q11, q10], inner, -n);
        }
    }
    b.finish_raw()
}

/// Sculpted tapered cyber-scarf / ribbon segment with glowing edge accent (unit length along +Y).
pub fn scarf_segment() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let col = crimson_cloth();
    b.loft(
        &[
            ry(0.0, -0.52, 0.0, 0.50, 0.14, col),
            ry(0.0, 0.0, 0.04, 0.46, 0.12, col),
            ry(0.0, 0.52, 0.0, 0.42, 0.10, col),
        ],
        10,
        true,
        true,
    );
    b.mat(MAT_GLOW);
    b.rbox_rot(v3(0.45, 0.0, 0.0), v3(0.06, 1.0, 0.06), Quat::IDENTITY, 0.01, cyan_glow());
    b.rbox_rot(v3(-0.45, 0.0, 0.0), v3(0.06, 1.0, 0.06), Quat::IDENTITY, 0.01, cyan_glow());
    b.finish_raw()
}
