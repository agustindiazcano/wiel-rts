//! Dedicated vehicle crew outfits (`TankCrew`, `HeliPilot`, `JetPilot`).
//!
//! Coordinates and materials match `game::models::soldier`:
//! - Facing `+Z`, `+Y` up, anatomical right side is `-X`.
//! - Head/helmet meshes share the origin of `soldier::face()` / `soldier::helmet()`
//!   (neck base at `y = 0.0`, skull center at `y = 0.13`).
//! - Torso meshes share the origin of `soldier::body()`
//!   (hip center at `y = 0.0`, pelvis at `y = -0.13`, collar at `y = 0.565`).

use glam::Quat;

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use crate::game::vehicles::VehicleKind;

/// Specialized crew outfit role assigned to military vehicle operators.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CrewRole {
    /// Armored vehicle crew (CVC helmet, goggles, fire-resistant coveralls).
    TankCrew,
    /// Helicopter / tiltrotor pilot (flight helmet, tinted visor, survival vest).
    HeliPilot,
    /// Fixed-wing / spacecraft pilot (high-altitude helmet, oxygen mask, G-suit).
    JetPilot,
}

impl CrewRole {
    /// Human-readable display label for HUD and editor UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::TankCrew => "Tank Crew",
            Self::HeliPilot => "Heli Pilot",
            Self::JetPilot => "Jet Pilot",
        }
    }

    /// Maps a vehicle kind to its dedicated crew role, or `None` for civilian/non-crew vehicles.
    pub fn for_vehicle(kind: VehicleKind) -> Option<Self> {
        match kind {
            VehicleKind::Tank | VehicleKind::MediumTank => Some(Self::TankCrew),
            VehicleKind::BlackHawk | VehicleKind::LittleBird | VehicleKind::Osprey => {
                Some(Self::HeliPilot)
            }
            VehicleKind::Dropship => Some(Self::JetPilot),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Palette helpers
// ---------------------------------------------------------------------------

fn black() -> Rgb {
    srgb(0.14, 0.14, 0.15)
}

fn dark_rubber() -> Rgb {
    srgb(0.18, 0.18, 0.19)
}

fn tank_coverall() -> Rgb {
    srgb(0.42, 0.41, 0.29)
}

fn tank_tan() -> Rgb {
    srgb(0.55, 0.49, 0.36)
}

fn cvc_olive() -> Rgb {
    srgb(0.32, 0.34, 0.24)
}

fn flight_suit() -> Rgb {
    srgb(0.28, 0.33, 0.26)
}

fn survival_vest() -> Rgb {
    srgb(0.24, 0.26, 0.22)
}

fn harness_gray() -> Rgb {
    srgb(0.36, 0.36, 0.34)
}

fn gsuit_slate() -> Rgb {
    srgb(0.26, 0.30, 0.33)
}

fn patch_gold() -> Rgb {
    srgb(0.68, 0.56, 0.24)
}

fn patch_teal() -> Rgb {
    srgb(0.24, 0.44, 0.48)
}

fn visor_tint() -> Rgb {
    srgb(0.08, 0.10, 0.12)
}

fn goggle_lens() -> Rgb {
    srgb(0.18, 0.20, 0.22)
}

fn buckle_metal() -> Rgb {
    srgb(0.52, 0.53, 0.55)
}

// ---------------------------------------------------------------------------
// Shared structural helpers
// ---------------------------------------------------------------------------

/// Base torso loft matching `soldier::body()` dimensions (pelvis to neck collar).
fn torso_base(b: &mut MeshBuilder, suit: Rgb, collar: Rgb) {
    b.loft(
        &[
            ry(0.0, -0.13, -0.005, 0.110, 0.095, suit),
            ry(0.0, -0.06, -0.005, 0.162, 0.118, suit),
            ry(0.0, 0.03, 0.0, 0.156, 0.112, suit),
            ry(0.0, 0.14, 0.004, 0.146, 0.104, suit),
            ry(0.0, 0.26, 0.008, 0.166, 0.116, suit),
            ry(0.0, 0.38, 0.004, 0.186, 0.118, suit),
            ry(0.0, 0.46, -0.004, 0.172, 0.102, suit),
            ry(0.0, 0.515, -0.010, 0.112, 0.080, suit),
            ry(0.0, 0.545, -0.010, 0.070, 0.068, suit),
        ],
        16,
        true,
        false,
    );
    // Collar
    b.loft(
        &[
            ry(0.0, 0.52, -0.008, 0.078, 0.076, collar),
            ry(0.0, 0.565, 0.0, 0.070, 0.072, collar),
            ry(0.0, 0.560, 0.0, 0.058, 0.060, mul_rgb(collar, 0.45)),
        ],
        12,
        false,
        false,
    );
}

/// Shared shoulder-to-waist harness straps (front and back).
fn shoulder_harness(b: &mut MeshBuilder, strap: Rgb, buckle: Rgb) {
    b.mat(MAT_CLOTH);
    for s in [-1.0f32, 1.0] {
        let path = [
            v3(s * 0.086, 0.14, 0.132),
            v3(s * 0.092, 0.31, 0.142),
            v3(s * 0.096, 0.46, 0.118),
            v3(s * 0.100, 0.52, 0.010),
            v3(s * 0.096, 0.46, -0.105),
            v3(s * 0.088, 0.28, -0.132),
            v3(s * 0.082, 0.12, -0.118),
        ];
        for k in 0..path.len() - 1 {
            let (a, e) = (path[k], path[k + 1]);
            let d = e - a;
            let q = Quat::from_rotation_arc(glam::Vec3::Z, d.normalize());
            b.rbox_rot((a + e) * 0.5, v3(0.044, 0.016, d.length() + 0.010), q, 0.005, strap);
        }
        b.mat(MAT_GUNMETAL);
        b.rbox(v3(s * 0.091, 0.355, 0.148), v3(0.036, 0.024, 0.012), 0.003, buckle);
        b.mat(MAT_CLOTH);
    }
    // Chest cross-strap and central quick-release buckle
    b.rbox(v3(0.0, 0.285, 0.142), v3(0.185, 0.026, 0.012), 0.004, strap);
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.285, 0.150), v3(0.048, 0.038, 0.014), 0.004, buckle);
    b.mat(MAT_CLOTH);
}

/// Shared helmet dome centered at `(0.0, 0.150, -0.008)` matching `soldier::helmet()`.
fn helmet_dome(b: &mut MeshBuilder, color: Rgb, radius_x: f32, radius_z: f32) {
    let center = v3(0.0, 0.150, -0.008);
    let prof = [
        (0.000f32, 0.955f32),
        (0.000, 1.030),
        (0.016, 1.030),
        (0.042, 1.00),
        (0.074, 0.93),
        (0.102, 0.80),
        (0.124, 0.58),
        (0.136, 0.30),
        (0.140, 0.04),
    ];
    let m = b.mark();
    let rings: Vec<Ring> = prof
        .iter()
        .map(|&(y, s)| ry(center.x, center.y + y, center.z, radius_x * s, radius_z * s, color))
        .collect();
    b.loft(&rings, 20, false, true);
    b.sculpt(m, |p, _| {
        let low = smooth(0.220, 0.150, p.y);
        let back = smooth(0.02, -0.09, p.z);
        let brow = smooth(0.08, 0.115, p.z);
        v3(p.x, p.y - low * back * 0.045 + low * brow * 0.005, p.z + low * brow * 0.005)
    });
}

// ---------------------------------------------------------------------------
// 1. Tank Crewman
// ---------------------------------------------------------------------------

/// Padded CVC tanker helmet with comms earcups, boom microphone, and forehead dust goggles.
pub fn tank_crew_head() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let olive = cvc_olive();
    let k = black();

    // Rounded padded CVC shell
    helmet_dome(&mut b, olive, 0.110, 0.128);

    // Subtle forehead brow ridge pad
    b.rbox_rot(
        v3(0.0, 0.168, 0.118),
        v3(0.140, 0.026, 0.024),
        Quat::from_rotation_x(-0.14),
        0.009,
        mul_rgb(olive, 0.86),
    );

    // Comms earcups & boom microphone
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.blob(
            v3(s * 0.104, 0.122, -0.006),
            v3(0.028, 0.048, 0.038),
            2.8,
            Quat::IDENTITY,
            12,
            k,
        );
        b.blob(
            v3(s * 0.124, 0.122, -0.006),
            v3(0.010, 0.030, 0.024),
            2.8,
            Quat::IDENTITY,
            10,
            mul_rgb(olive, 0.78),
        );
        // Chin strap
        b.mat(MAT_CLOTH);
        b.tube(
            &[
                v3(s * 0.095, 0.142, 0.038),
                v3(s * 0.072, 0.088, 0.048),
                v3(s * 0.040, 0.038, 0.062),
                v3(0.0, 0.030, 0.076),
            ],
            0.006,
            0.006,
            6,
            k,
        );
        b.mat(MAT_PLAIN);
    }
    // Boom mic extending from left earcup (+X) across chin
    b.tube(
        &[
            v3(0.106, 0.098, 0.020),
            v3(0.086, 0.076, 0.072),
            v3(0.044, 0.066, 0.102),
            v3(0.020, 0.064, 0.108),
        ],
        0.0038,
        0.0032,
        6,
        k,
    );
    b.blob(v3(0.014, 0.064, 0.110), v3(0.012, 0.008, 0.008), 2.0, Quat::IDENTITY, 8, k);

    // Elastic dust goggle strap wrapping helmet
    b.mat(MAT_CLOTH);
    b.loft(
        &[
            ry(0.0, 0.194, -0.008, 0.114, 0.132, tank_tan()),
            ry(0.0, 0.214, -0.008, 0.112, 0.130, tank_tan()),
        ],
        18,
        false,
        false,
    );

    // Dust goggles resting on forehead
    b.mat(MAT_PLAIN);
    b.rbox_rot(
        v3(0.0, 0.208, 0.122),
        v3(0.132, 0.042, 0.028),
        Quat::from_rotation_x(-0.22),
        0.010,
        dark_rubber(),
    );
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.rbox_rot(
            v3(s * 0.032, 0.209, 0.135),
            v3(0.052, 0.028, 0.008),
            Quat::from_rotation_x(-0.22),
            0.005,
            goggle_lens(),
        );
    }

    b.finish()
}

/// Fire-resistant olive/tan tanker coveralls with chest harness and waist belt.
pub fn tank_crew_torso() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let suit = tank_coverall();
    let trim = tank_tan();

    torso_base(&mut b, suit, mul_rgb(suit, 0.88));

    // Reinforced shoulder yoke panels
    b.rbox(v3(0.0, 0.440, 0.002), v3(0.320, 0.072, 0.192), 0.022, mul_rgb(suit, 0.90));

    // Center zipper flap
    b.rbox(v3(0.0, 0.260, 0.122), v3(0.028, 0.440, 0.012), 0.004, trim);

    // Angled chest pockets (Nomex coverall style)
    for s in [-1.0f32, 1.0] {
        b.rbox_rot(
            v3(s * 0.095, 0.340, 0.124),
            v3(0.088, 0.095, 0.022),
            Quat::from_rotation_y(s * 0.18),
            0.007,
            mul_rgb(suit, 0.94),
        );
        b.rbox_rot(
            v3(s * 0.095, 0.382, 0.134),
            v3(0.088, 0.016, 0.008),
            Quat::from_rotation_y(s * 0.18),
            0.002,
            trim,
        );
    }

    // Chest extraction / crew harness
    shoulder_harness(&mut b, mul_rgb(trim, 0.72), buckle_metal());

    // Waist belt with holster-ready utility pouch
    b.mat(MAT_CLOTH);
    b.loft(
        &[
            ry(0.0, -0.042, -0.004, 0.168, 0.124, mul_rgb(trim, 0.72)),
            ry(0.0, 0.008, -0.002, 0.172, 0.128, mul_rgb(trim, 0.72)),
        ],
        16,
        false,
        false,
    );
    b.rbox(v3(0.155, -0.030, 0.055), v3(0.052, 0.088, 0.068), 0.010, trim);
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, -0.016, 0.128), v3(0.052, 0.034, 0.012), 0.004, black());

    b.finish()
}

// ---------------------------------------------------------------------------
// 2. Helicopter Pilot
// ---------------------------------------------------------------------------

/// Flight helmet with dark tinted visor housing, comms boom, and chin strap.
pub fn heli_pilot_head() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let shell = srgb(0.24, 0.27, 0.24);
    let k = black();

    // Smooth composite flight helmet shell
    helmet_dome(&mut b, shell, 0.109, 0.128);

    // Dual-visor brow housing
    b.rbox_rot(
        v3(0.0, 0.222, 0.096),
        v3(0.172, 0.062, 0.056),
        Quat::from_rotation_x(-0.24),
        0.016,
        mul_rgb(shell, 0.85),
    );
    // Center visor track slider
    b.mat(MAT_GUNMETAL);
    b.rbox_rot(
        v3(0.0, 0.246, 0.118),
        v3(0.022, 0.058, 0.014),
        Quat::from_rotation_x(-0.24),
        0.003,
        buckle_metal(),
    );

    // Dark tinted curved visor shield (lowered over eyes)
    let visor_q = Quat::from_rotation_x(-0.08);
    b.blob(v3(0.0, 0.154, 0.088), v3(0.088, 0.044, 0.042), 2.4, visor_q, 16, visor_tint());

    // Low-profile side ear domes
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.blob(
            v3(s * 0.103, 0.130, -0.008),
            v3(0.022, 0.044, 0.036),
            2.6,
            Quat::IDENTITY,
            12,
            shell,
        );
        // Chin strap
        b.mat(MAT_CLOTH);
        b.tube(
            &[
                v3(s * 0.094, 0.140, 0.040),
                v3(s * 0.072, 0.086, 0.050),
                v3(s * 0.040, 0.036, 0.064),
                v3(0.0, 0.028, 0.076),
            ],
            0.0055,
            0.0055,
            6,
            k,
        );
        b.mat(MAT_PAINT);
    }

    // Swivel boom microphone
    b.mat(MAT_PLAIN);
    b.tube(
        &[
            v3(0.102, 0.104, 0.018),
            v3(0.080, 0.082, 0.072),
            v3(0.036, 0.072, 0.104),
            v3(0.014, 0.070, 0.110),
        ],
        0.0035,
        0.0030,
        6,
        k,
    );
    b.blob(v3(0.010, 0.070, 0.112), v3(0.011, 0.007, 0.007), 2.0, Quat::IDENTITY, 8, k);

    b.finish()
}

/// Olive flight suit torso with tactical survival vest, pouches, and extraction harness.
pub fn heli_pilot_torso() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let suit = flight_suit();
    let vest = survival_vest();
    let strap = harness_gray();

    torso_base(&mut b, suit, mul_rgb(suit, 0.85));

    // Tactical aircrew survival vest shell
    b.loft(
        &[
            ry(0.0, 0.105, 0.004, 0.160, 0.118, vest),
            ry(0.0, 0.250, 0.008, 0.178, 0.130, vest).p(2.4),
            ry(0.0, 0.425, 0.004, 0.184, 0.124, vest).p(2.2),
            ry(0.0, 0.470, -0.004, 0.168, 0.108, vest),
        ],
        16,
        false,
        false,
    );

    // Front radio, beacon, and survival pouches
    b.rbox(v3(0.118, 0.220, 0.138), v3(0.068, 0.118, 0.038), 0.009, mul_rgb(vest, 0.90));
    b.rbox(v3(-0.118, 0.220, 0.138), v3(0.068, 0.118, 0.038), 0.009, mul_rgb(vest, 0.90));
    b.rbox(v3(0.095, 0.360, 0.138), v3(0.056, 0.072, 0.028), 0.007, mul_rgb(vest, 1.08));
    // Comms cable up toward left shoulder
    b.mat(MAT_PLAIN);
    b.tube(
        &[
            v3(0.118, 0.285, 0.145),
            v3(0.108, 0.385, 0.142),
            v3(0.092, 0.485, 0.092),
            v3(0.084, 0.545, 0.048),
        ],
        0.0038,
        0.0035,
        6,
        black(),
    );

    // Extraction harness + waist belt
    shoulder_harness(&mut b, strap, buckle_metal());
    b.mat(MAT_CLOTH);
    b.loft(
        &[
            ry(0.0, -0.042, -0.004, 0.166, 0.122, strap),
            ry(0.0, 0.008, -0.002, 0.172, 0.128, strap),
        ],
        16,
        false,
        false,
    );
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, -0.016, 0.128), v3(0.052, 0.034, 0.012), 0.004, buckle_metal());

    b.finish()
}

// ---------------------------------------------------------------------------
// 3. Jet / Spacecraft Pilot
// ---------------------------------------------------------------------------

/// High-altitude flight helmet with tinted visor, oxygen mask, and front corrugated air hose.
pub fn jet_pilot_head() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let shell = srgb(0.32, 0.35, 0.37);
    let mask_col = dark_rubber();

    // Sleek high-altitude helmet dome
    helmet_dome(&mut b, shell, 0.108, 0.129);

    // Visor housing fairing
    b.rbox_rot(
        v3(0.0, 0.218, 0.096),
        v3(0.166, 0.058, 0.052),
        Quat::from_rotation_x(-0.22),
        0.015,
        mul_rgb(shell, 0.86),
    );
    // Dark reflective visor
    b.mat(MAT_GUNMETAL);
    b.blob(
        v3(0.0, 0.156, 0.088),
        v3(0.086, 0.048, 0.044),
        2.4,
        Quat::from_rotation_x(-0.08),
        16,
        visor_tint(),
    );

    // Oxygen mask cup covering nose, mouth, and chin
    b.mat(MAT_PLAIN);
    b.blob(
        v3(0.0, 0.086, 0.094),
        v3(0.054, 0.048, 0.050),
        2.3,
        Quat::from_rotation_x(0.24),
        14,
        mask_col,
    );
    // Bayonet retention straps to helmet sides
    for s in [-1.0f32, 1.0] {
        b.rbox_rot(
            v3(s * 0.074, 0.098, 0.054),
            v3(0.018, 0.022, 0.078),
            Quat::from_rotation_y(s * 0.42),
            0.005,
            black(),
        );
    }

    // Front oxygen hose descending toward chest manifold
    b.tube(
        &[
            v3(0.0, 0.062, 0.124),
            v3(0.0, 0.030, 0.132),
            v3(0.0, -0.008, 0.126),
            v3(-0.006, -0.042, 0.118),
        ],
        0.0145,
        0.0135,
        10,
        mask_col,
    );
    // Collar ribs along oxygen hose
    for k in 0..4 {
        let t = k as f32 / 3.0;
        let y = 0.052 - t * 0.080;
        let z = 0.126 + (t * std::f32::consts::PI).sin() * 0.005;
        b.cyl(
            v3(0.0, y + 0.004, z),
            v3(0.0, y - 0.004, z),
            0.0165,
            0.0165,
            10,
            mul_rgb(mask_col, 1.25),
        );
    }

    b.finish()
}

/// High-G flight suit torso with torso harness, oxygen regulator block, and flight patches.
pub fn jet_pilot_torso() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let suit = gsuit_slate();
    let pad = mul_rgb(suit, 0.78);
    let strap = harness_gray();

    torso_base(&mut b, suit, pad);

    // G-suit pressure bladders across lower torso and flanks
    b.loft(
        &[
            ry(0.0, -0.105, -0.004, 0.148, 0.112, pad),
            ry(0.0, -0.015, 0.002, 0.172, 0.126, pad).p(2.4),
            ry(0.0, 0.105, 0.005, 0.160, 0.118, pad).p(2.4),
        ],
        16,
        false,
        false,
    );

    // Flight patches on left/right chest
    b.rbox_rot(
        v3(0.088, 0.382, 0.126),
        v3(0.056, 0.028, 0.010),
        Quat::from_rotation_y(0.18),
        0.002,
        patch_gold(),
    );
    b.rbox_rot(
        v3(-0.088, 0.382, 0.126),
        v3(0.056, 0.028, 0.010),
        Quat::from_rotation_y(-0.18),
        0.002,
        patch_teal(),
    );

    // Parachute / ejection seat torso harness
    shoulder_harness(&mut b, strap, buckle_metal());

    // Front oxygen hose manifold fitting on chest
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.215, 0.142), v3(0.056, 0.064, 0.028), 0.006, black());
    b.cyl(v3(0.0, 0.246, 0.142), v3(0.0, 0.285, 0.138), 0.016, 0.015, 10, buckle_metal());

    // Life preserver collar lobes (LPU)
    b.mat(MAT_CLOTH);
    for s in [-1.0f32, 1.0] {
        b.blob(
            v3(s * 0.108, 0.488, 0.062),
            v3(0.038, 0.026, 0.072),
            2.4,
            Quat::from_rotation_y(s * 0.35),
            10,
            mul_rgb(strap, 0.85),
        );
    }

    b.finish()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const MAX_CREW_TRIS: usize = 2500;

    fn assert_valid_crew_mesh(name: &str, mesh: &MeshData) {
        assert!(!mesh.vertices.is_empty(), "{name}: vertices must be non-empty");
        assert!(!mesh.indices.is_empty(), "{name}: indices must be non-empty");
        assert_eq!(mesh.indices.len() % 3, 0, "{name}: index count must be divisible by 3");

        let tri_count = mesh.indices.len() / 3;
        assert!(
            tri_count < MAX_CREW_TRIS,
            "{name}: triangle count {tri_count} exceeds budget {MAX_CREW_TRIS}"
        );

        let vert_count = mesh.vertices.len();
        for (idx_pos, &vi) in mesh.indices.iter().enumerate() {
            assert!(
                (vi as usize) < vert_count,
                "{name}: index[{idx_pos}] = {vi} out of bounds ({vert_count} verts)"
            );
        }

        for (i, v) in mesh.vertices.iter().enumerate() {
            assert!(
                v.position.iter().all(|c| c.is_finite()),
                "{name}: vertex[{i}] has non-finite position {:?}",
                v.position
            );
            assert!(
                v.normal[0] != 0 || v.normal[1] != 0 || v.normal[2] != 0,
                "{name}: vertex[{i}] has zero normal {:?}",
                v.normal
            );
        }
    }

    #[test]
    fn crew_meshes_are_valid_and_within_budget() {
        assert_valid_crew_mesh("tank_crew_head", &tank_crew_head());
        assert_valid_crew_mesh("tank_crew_torso", &tank_crew_torso());
        assert_valid_crew_mesh("heli_pilot_head", &heli_pilot_head());
        assert_valid_crew_mesh("heli_pilot_torso", &heli_pilot_torso());
        assert_valid_crew_mesh("jet_pilot_head", &jet_pilot_head());
        assert_valid_crew_mesh("jet_pilot_torso", &jet_pilot_torso());
    }

    #[test]
    fn crew_role_maps_military_and_civilian_vehicles() {
        assert_eq!(CrewRole::for_vehicle(VehicleKind::Tank), Some(CrewRole::TankCrew));
        assert_eq!(CrewRole::for_vehicle(VehicleKind::MediumTank), Some(CrewRole::TankCrew));

        assert_eq!(CrewRole::for_vehicle(VehicleKind::BlackHawk), Some(CrewRole::HeliPilot));
        assert_eq!(CrewRole::for_vehicle(VehicleKind::LittleBird), Some(CrewRole::HeliPilot));
        assert_eq!(CrewRole::for_vehicle(VehicleKind::Osprey), Some(CrewRole::HeliPilot));

        assert_eq!(CrewRole::for_vehicle(VehicleKind::Dropship), Some(CrewRole::JetPilot));

        assert_eq!(CrewRole::for_vehicle(VehicleKind::Car), None);
        assert_eq!(CrewRole::for_vehicle(VehicleKind::Hatchback), None);
        assert_eq!(CrewRole::for_vehicle(VehicleKind::Suv), None);
        assert_eq!(CrewRole::for_vehicle(VehicleKind::Van), None);
        assert_eq!(CrewRole::for_vehicle(VehicleKind::Bus), None);
        assert_eq!(CrewRole::for_vehicle(VehicleKind::SchoolBus), None);
        assert_eq!(CrewRole::for_vehicle(VehicleKind::PanelVan), None);
        assert_eq!(CrewRole::for_vehicle(VehicleKind::Motorcycle), None);
    }

    #[test]
    fn crew_role_labels_are_non_empty() {
        for role in [CrewRole::TankCrew, CrewRole::HeliPilot, CrewRole::JetPilot] {
            assert!(!role.label().is_empty());
        }
    }
}
