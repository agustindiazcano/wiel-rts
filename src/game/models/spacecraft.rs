//! Armed spacecraft meshes and static armament specifications:
//! single-seat 6-DoF space fighter (`space_fighter`) and multi-crew orbital/atmospheric
//! transport shuttle (`space_shuttle`).
//! Noses and barrels point to +Z; +Y is up. Landing pads rest on y = 0.

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Left nose autocannon muzzle position in `space_fighter` local space.
pub const FIGHTER_LEFT_CANNON: Vec3 = Vec3::new(-0.62, 1.12, 4.95);
/// Right nose autocannon muzzle position in `space_fighter` local space.
pub const FIGHTER_RIGHT_CANNON: Vec3 = Vec3::new(0.62, 1.12, 4.95);

/// Dorsal turret pivot position in `space_shuttle` local space.
pub const SHUTTLE_TURRET_PIVOT: Vec3 = Vec3::new(0.0, 3.62, -0.80);
/// Rear airlock ramp hinge position in `space_shuttle` local space (extends along -Z).
pub const SHUTTLE_RAMP_HINGE: Vec3 = Vec3::new(0.0, 0.85, -6.40);

const DROPSHIP_MUZZLES: [Vec3; 2] = [
    Vec3::new(-0.85, 1.05, 6.40),
    Vec3::new(0.85, 1.05, 6.40),
];
const FIGHTER_MUZZLES: [Vec3; 2] = [FIGHTER_LEFT_CANNON, FIGHTER_RIGHT_CANNON];
const SHUTTLE_MUZZLES: [Vec3; 2] = [
    Vec3::new(-0.34, 3.84, 0.72),
    Vec3::new(0.34, 3.84, 0.72),
];

/// Armed spacecraft variants in the unified vehicle roster.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SpacecraftKind {
    /// Marine Dropship (12-seat atmospheric/space assault transport).
    Dropship,
    /// Single-seat high-agility 6-DoF space interceptor.
    SpaceFighter,
    /// Multi-crew armed orbital/atmospheric transport shuttle.
    SpaceShuttle,
}

/// Static weapon and flight-envelope specification for an armed spacecraft.
#[derive(Copy, Clone, Debug)]
pub struct SpacecraftArmament {
    /// Local-space muzzle offsets for primary cannon barrels (+Z forward, +Y up).
    pub cannon_muzzles: &'static [Vec3],
    /// Number of missile/rocket pods mounted on the hull or wings.
    pub missile_pod_count: u8,
    /// Primary cannon fire rate in rounds per second.
    pub cannon_rof: f32,
    /// Time in seconds to reload a missile salvo.
    pub missile_reload_s: f32,
    /// Whether the craft supports aerodynamic atmospheric flight.
    pub supports_atmosphere: bool,
    /// Whether the craft supports full zero-G 6-DoF thruster flight.
    pub supports_zero_g_6dof: bool,
}

const DROPSHIP_ARMAMENT: SpacecraftArmament = SpacecraftArmament {
    cannon_muzzles: &DROPSHIP_MUZZLES,
    missile_pod_count: 2,
    cannon_rof: 10.0,
    missile_reload_s: 6.0,
    supports_atmosphere: true,
    supports_zero_g_6dof: true,
};

const FIGHTER_ARMAMENT: SpacecraftArmament = SpacecraftArmament {
    cannon_muzzles: &FIGHTER_MUZZLES,
    missile_pod_count: 2,
    cannon_rof: 14.0,
    missile_reload_s: 5.0,
    supports_atmosphere: true,
    supports_zero_g_6dof: true,
};

const SHUTTLE_ARMAMENT: SpacecraftArmament = SpacecraftArmament {
    cannon_muzzles: &SHUTTLE_MUZZLES,
    missile_pod_count: 2,
    cannon_rof: 8.0,
    missile_reload_s: 7.5,
    supports_atmosphere: true,
    supports_zero_g_6dof: true,
};

/// Returns the static armament and flight-envelope specification for `kind`.
pub fn armament(kind: SpacecraftKind) -> &'static SpacecraftArmament {
    match kind {
        SpacecraftKind::Dropship => &DROPSHIP_ARMAMENT,
        SpacecraftKind::SpaceFighter => &FIGHTER_ARMAMENT,
        SpacecraftKind::SpaceShuttle => &SHUTTLE_ARMAMENT,
    }
}

/// Sleek 1-seat 6-DoF space interceptor (~10.2 m long, ~9.2 m wingspan) with
/// forward-canted swept wings, bubble canopy, twin thruster nozzles, nose twin
/// autocannons, and underwing missile pods.
pub fn space_fighter() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let hull = srgb(0.29, 0.32, 0.36);
    let hull_dark = mul_rgb(hull, 0.72);
    let accent = srgb(0.16, 0.42, 0.56);
    let metal = srgb(0.17, 0.18, 0.20);
    let steel = srgb(0.42, 0.44, 0.47);
    let glass = srgb(0.08, 0.18, 0.26);
    let soot = srgb(0.06, 0.06, 0.07);
    let missile = srgb(0.76, 0.77, 0.74);
    let nose_tip = srgb(0.78, 0.22, 0.16);
    let plasma = [0.22, 0.78, 1.0];

    // -------------------------------------------------------------------------
    // Main sculpted interceptor fuselage (z = -4.35 to +5.55)
    // -------------------------------------------------------------------------
    b.loft(
        &[
            rz(0.0, 1.38, -4.35, 0.92, 0.54, hull_dark).p(2.6),
            rz(0.0, 1.44, -2.85, 1.24, 0.68, hull).p(2.8),
            rz(0.0, 1.48, -0.40, 1.18, 0.72, hull).p(2.8),
            rz(0.0, 1.42, 1.95, 0.96, 0.64, hull).p(2.6),
            rz(0.0, 1.28, 3.85, 0.56, 0.40, hull_dark).p(2.4),
            rz(0.0, 1.22, 5.20, 0.24, 0.18, metal),
            rz(0.0, 1.20, 5.58, 0.06, 0.06, metal),
        ],
        12,
        true,
        true,
    );

    // Ventral keel / avionics spine
    b.bx(v3(0.0, 0.86, 0.40), v3(0.92, 0.24, 5.40), hull_dark);
    // Dorsal spine fairing behind canopy
    b.bx_rot(
        v3(0.0, 2.02, -1.75),
        v3(0.62, 0.46, 3.60),
        Quat::from_rotation_x(0.07),
        accent,
    );

    // -------------------------------------------------------------------------
    // Bubble canopy & framed sills
    // -------------------------------------------------------------------------
    b.mat(MAT_GUNMETAL);
    b.blob(
        v3(0.0, 1.96, 1.15),
        v3(0.64, 0.52, 1.62),
        2.2,
        Quat::from_rotation_x(-0.08),
        10,
        glass,
    );
    b.mat(MAT_PAINT);
    // Canopy rim and bow frame
    b.bx_rot(
        v3(0.0, 1.80, 1.10),
        v3(1.18, 0.14, 2.85),
        Quat::from_rotation_x(-0.05),
        hull_dark,
    );
    b.bx_rot(
        v3(0.0, 2.28, 1.82),
        v3(0.10, 0.10, 1.12),
        Quat::from_rotation_x(0.38),
        metal,
    );

    // -------------------------------------------------------------------------
    // Swept forward-canted wings, wingtip fins & twin canted tail stabilizers
    // -------------------------------------------------------------------------
    for s in [-1.0f32, 1.0] {
        // Wing root strake
        b.bx_rot(
            v3(s * 1.48, 1.32, -0.75),
            v3(1.10, 0.20, 2.65),
            Quat::from_rotation_y(s * -0.18),
            hull_dark,
        );
        // Forward-swept main wing panel (canted forward along +Z, slight anhedral)
        let wing_q = Quat::from_rotation_y(s * 0.38) * Quat::from_rotation_z(s * -0.06);
        b.bx_rot(v3(s * 2.95, 1.18, -0.10), v3(2.90, 0.12, 1.65), wing_q, hull);
        // Leading-edge trim strip
        b.bx_rot(v3(s * 2.98, 1.18, 0.68), v3(2.85, 0.10, 0.22), wing_q, accent);
        // Wingtip vertical sensor blade
        b.bx_rot(
            v3(s * 4.38, 1.24, 0.45),
            v3(0.10, 0.72, 1.32),
            Quat::from_rotation_x(0.16),
            hull_dark,
        );

        // Twin canted rear tail stabilizers
        let tail_q = Quat::from_rotation_z(s * -0.44) * Quat::from_rotation_x(-0.22);
        b.bx_rot(v3(s * 1.32, 2.18, -3.55), v3(0.10, 1.45, 1.40), tail_q, hull);
        b.bx_rot(v3(s * 1.56, 2.74, -3.82), v3(0.09, 0.24, 1.10), tail_q, accent);

        // Side thruster nacelle & twin rear exhaust nozzles
        b.mat(MAT_PAINT);
        b.loft(
            &[
                rz(s * 0.92, 1.34, -0.35, 0.34, 0.32, metal),
                rz(s * 0.88, 1.34, -1.85, 0.46, 0.42, hull).p(2.2),
                rz(s * 0.82, 1.34, -3.85, 0.44, 0.42, hull_dark).p(2.2),
                rz(s * 0.82, 1.34, -4.55, 0.38, 0.38, metal),
            ],
            10,
            true,
            true,
        );
        // Intake lip & exhaust nozzle ring
        b.mat(MAT_GUNMETAL);
        b.cyl(
            v3(s * 0.92, 1.34, -0.30),
            v3(s * 0.92, 1.34, -0.48),
            0.28,
            0.28,
            10,
            soot,
        );
        b.cyl(
            v3(s * 0.82, 1.34, -4.52),
            v3(s * 0.82, 1.34, -4.96),
            0.40,
            0.34,
            10,
            metal,
        );
        // Thruster plasma core
        b.mat(MAT_GLOW);
        b.cyl(
            v3(s * 0.82, 1.34, -4.86),
            v3(s * 0.82, 1.34, -4.98),
            0.27,
            0.22,
            10,
            plasma,
        );

        // Nose twin autocannons (muzzles match FIGHTER_LEFT_CANNON / FIGHTER_RIGHT_CANNON)
        b.mat(MAT_GUNMETAL);
        let mx = s * 0.62;
        b.bx(v3(mx, 1.12, 3.05), v3(0.22, 0.20, 1.55), metal);
        b.cyl(v3(mx, 1.12, 3.70), v3(mx, 1.12, 4.95), 0.055, 0.042, 8, steel);
        b.cyl(v3(mx, 1.12, 4.78), v3(mx, 1.12, 4.96), 0.068, 0.062, 8, soot);

        // Underwing missile pods (2 pods total, 3 visible warheads each)
        let px = s * 2.42;
        b.mat(MAT_GUNMETAL);
        b.bx(v3(px, 1.04, 0.10), v3(0.14, 0.28, 1.25), metal);
        b.cyl(v3(px, 0.82, -0.78), v3(px, 0.82, 1.02), 0.24, 0.24, 10, hull_dark);
        for (dx, dy) in [(-0.09f32, -0.05f32), (0.09, -0.05), (0.0, 0.09)] {
            b.mat(MAT_PLAIN);
            b.cyl(
                v3(px + dx, 0.82 + dy, 0.88),
                v3(px + dx, 0.82 + dy, 1.16),
                0.055,
                0.015,
                6,
                missile,
            );
            b.cyl(
                v3(px + dx, 0.82 + dy, 1.10),
                v3(px + dx, 0.82 + dy, 1.20),
                0.032,
                0.008,
                6,
                nose_tip,
            );
        }

        // Aft landing skid strut & pad (resting on y = 0)
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 1.12, 1.05, -2.10), v3(s * 1.38, 0.08, -2.10), 0.065, 0.055, 6, metal);
        b.bx(v3(s * 1.38, 0.04, -2.10), v3(0.28, 0.08, 0.56), metal);
    }

    // Nose landing strut & pad (resting on y = 0)
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.84, 2.75), v3(0.0, 0.08, 2.85), 0.06, 0.05, 6, metal);
    b.bx(v3(0.0, 0.04, 2.85), v3(0.26, 0.08, 0.44), metal);

    // Navigation & anti-collision lights
    b.mat(MAT_GLOW);
    b.bx(v3(-4.42, 1.24, 0.92), v3(0.08, 0.08, 0.16), [0.10, 1.0, 0.25]);
    b.bx(v3(4.42, 1.24, 0.92), v3(0.08, 0.08, 0.16), [1.0, 0.06, 0.04]);
    b.bx(v3(0.0, 2.28, -3.45), v3(0.10, 0.08, 0.12), [1.0, 0.18, 0.06]);

    b.finish()
}

/// Multi-crew armed orbital/atmospheric transport shuttle (~14.4 m long, ~11.6 m delta span)
/// with delta wings, dorsal turret mount, rear airlock ramp, twin main engines,
/// RCS thruster pods, and underwing missile pods.
pub fn space_shuttle() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let hull = srgb(0.68, 0.70, 0.72);
    let hull_dark = srgb(0.32, 0.34, 0.37);
    let thermal = srgb(0.11, 0.11, 0.12);
    let accent = srgb(0.76, 0.38, 0.14);
    let metal = srgb(0.19, 0.20, 0.22);
    let steel = srgb(0.45, 0.47, 0.50);
    let glass = srgb(0.08, 0.15, 0.22);
    let soot = srgb(0.06, 0.06, 0.07);
    let yellow = srgb(0.86, 0.68, 0.14);
    let plasma = [0.28, 0.72, 1.0];

    // -------------------------------------------------------------------------
    // Main lifting-body cargo fuselage (z = -6.40 to +7.25)
    // -------------------------------------------------------------------------
    b.loft(
        &[
            rz(0.0, 2.12, -6.40, 2.12, 1.32, hull_dark).p(3.6),
            rz(0.0, 2.18, -3.20, 2.26, 1.40, hull).p(3.6),
            rz(0.0, 2.16, 1.60, 2.18, 1.36, hull).p(3.4),
            rz(0.0, 1.98, 4.40, 1.68, 1.12, hull).p(3.0),
            rz(0.0, 1.68, 6.25, 1.06, 0.76, hull_dark).p(2.6),
            rz(0.0, 1.56, 7.20, 0.42, 0.36, thermal),
        ],
        12,
        true,
        true,
    );

    // Thermal-tile belly plate
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 0.80, -0.60), v3(3.92, 0.18, 10.60), thermal);

    // Orange orbital stripe along fuselage flanks
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 2.22, 1.92, -0.80), v3(0.08, 0.24, 9.20), accent);
        // Side viewport windows along passenger/cargo bay
        b.mat(MAT_GUNMETAL);
        for z in [-3.40f32, -1.80, -0.20, 1.40] {
            b.bx(v3(s * 2.24, 2.48, z), v3(0.06, 0.34, 0.56), glass);
        }
        b.mat(MAT_PAINT);
    }

    // -------------------------------------------------------------------------
    // Flight-deck multi-pane windscreen
    // -------------------------------------------------------------------------
    b.mat(MAT_GUNMETAL);
    b.bx_rot(
        v3(0.0, 2.86, 4.55),
        v3(2.42, 0.62, 1.45),
        Quat::from_rotation_x(0.46),
        glass,
    );
    b.mat(MAT_PAINT);
    for dx in [-0.62f32, 0.0, 0.62] {
        b.bx_rot(
            v3(dx, 2.90, 4.62),
            v3(0.09, 0.68, 1.46),
            Quat::from_rotation_x(0.46),
            hull_dark,
        );
    }

    // -------------------------------------------------------------------------
    // Broad delta wings, leading-edge thermal strips & twin wingtip fins
    // -------------------------------------------------------------------------
    for s in [-1.0f32, 1.0] {
        // Inner delta wing section
        let inner_q = Quat::from_rotation_y(s * -0.44) * Quat::from_rotation_z(s * 0.03);
        b.bx_rot(v3(s * 3.10, 1.18, -2.55), v3(3.10, 0.24, 4.90), inner_q, hull);
        // Outer swept delta wing tip
        let outer_q = Quat::from_rotation_y(s * -0.58) * Quat::from_rotation_z(s * 0.05);
        b.bx_rot(v3(s * 4.80, 1.24, -4.35), v3(2.40, 0.16, 2.85), outer_q, hull);
        // Dark leading-edge thermal protection strip
        b.mat(MAT_PLAIN);
        b.bx_rot(v3(s * 3.85, 1.16, -2.10), v3(4.95, 0.22, 0.34), outer_q, thermal);
        // Canted wingtip vertical stabilizer fin
        b.mat(MAT_PAINT);
        b.bx_rot(
            v3(s * 5.65, 2.02, -5.05),
            v3(0.14, 1.56, 1.95),
            Quat::from_rotation_z(s * -0.20) * Quat::from_rotation_x(-0.24),
            hull,
        );
        b.bx_rot(
            v3(s * 5.76, 2.52, -5.30),
            v3(0.15, 0.28, 1.40),
            Quat::from_rotation_z(s * -0.20) * Quat::from_rotation_x(-0.24),
            accent,
        );

        // Underwing missile pods (2 pods total)
        let px = s * 3.35;
        b.mat(MAT_GUNMETAL);
        b.bx(v3(px, 0.98, -2.20), v3(0.18, 0.28, 1.45), metal);
        b.cyl(v3(px, 0.72, -3.15), v3(px, 0.72, -1.15), 0.28, 0.28, 10, hull_dark);
        for (dx, dy) in [(-0.10f32, -0.06f32), (0.10, -0.06), (0.0, 0.11)] {
            b.mat(MAT_PLAIN);
            b.cyl(
                v3(px + dx, 0.72 + dy, -1.30),
                v3(px + dx, 0.72 + dy, -0.96),
                0.062,
                0.018,
                6,
                accent,
            );
        }
    }

    // -------------------------------------------------------------------------
    // Dorsal turret mount (pivot matches SHUTTLE_TURRET_PIVOT)
    // -------------------------------------------------------------------------
    let tp = SHUTTLE_TURRET_PIVOT;
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(tp.x, tp.y - 0.18, tp.z), v3(tp.x, tp.y + 0.04, tp.z), 0.86, 0.82, 12, metal);
    b.bx(v3(tp.x, tp.y + 0.24, tp.z), v3(1.12, 0.44, 1.24), hull_dark);
    for s in [-1.0f32, 1.0] {
        b.cyl(
            v3(tp.x + s * 0.34, tp.y + 0.22, tp.z + 0.42),
            v3(tp.x + s * 0.34, tp.y + 0.22, tp.z + 1.52),
            0.075,
            0.058,
            8,
            steel,
        );
    }

    // -------------------------------------------------------------------------
    // Rear airlock ramp assembly (hinge matches SHUTTLE_RAMP_HINGE)
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    b.bx(v3(0.0, 3.12, -6.48), v3(2.86, 0.26, 0.34), hull_dark);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 1.32, 1.98, -6.48), v3(0.24, 2.28, 0.34), hull_dark);
    }
    // Lowered/partially-angled rear airlock ramp door
    let ramp_q = Quat::from_rotation_x(-0.34);
    b.bx_rot(
        v3(0.0, SHUTTLE_RAMP_HINGE.y - 0.10, SHUTTLE_RAMP_HINGE.z - 0.85),
        v3(2.40, 0.16, 1.90),
        ramp_q,
        metal,
    );
    // Airlock hazard stripes on ramp sides
    for s in [-1.0f32, 1.0] {
        b.bx_rot(
            v3(s * 1.12, SHUTTLE_RAMP_HINGE.y - 0.02, SHUTTLE_RAMP_HINGE.z - 0.85),
            v3(0.14, 0.05, 1.76),
            ramp_q,
            yellow,
        );
    }

    // -------------------------------------------------------------------------
    // Twin main rear engines & 4 corner RCS thruster pods
    // -------------------------------------------------------------------------
    for s in [-1.0f32, 1.0] {
        // Upper main engine nacelle
        b.mat(MAT_PAINT);
        b.cyl(
            v3(s * 1.48, 2.48, -3.65),
            v3(s * 1.48, 2.48, -6.28),
            0.74,
            0.70,
            10,
            hull,
        );
        // Bell nozzle
        b.mat(MAT_GUNMETAL);
        b.cyl(
            v3(s * 1.48, 2.48, -6.26),
            v3(s * 1.48, 2.48, -7.08),
            0.66,
            0.56,
            12,
            soot,
        );
        b.mat(MAT_GLOW);
        b.cyl(
            v3(s * 1.48, 2.48, -6.96),
            v3(s * 1.48, 2.48, -7.10),
            0.48,
            0.40,
            10,
            plasma,
        );

        // Forward and aft RCS thruster pods
        for z_rcs in [3.20f32, -4.60] {
            b.mat(MAT_GUNMETAL);
            b.bx(v3(s * 2.26, 2.02, z_rcs), v3(0.42, 0.36, 0.82), metal);
            b.cyl(
                v3(s * 2.44, 2.02, z_rcs),
                v3(s * 2.60, 2.02, z_rcs),
                0.08,
                0.12,
                6,
                soot,
            );
            b.cyl(
                v3(s * 2.26, 2.18, z_rcs),
                v3(s * 2.26, 2.34, z_rcs),
                0.07,
                0.10,
                6,
                soot,
            );
        }

        // Aft landing gear strut & pad (resting on y = 0)
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 1.92, 0.86, -3.20), v3(s * 2.22, 0.10, -3.20), 0.11, 0.09, 6, metal);
        b.bx(v3(s * 2.22, 0.05, -3.20), v3(0.44, 0.10, 0.88), metal);
    }

    // Forward landing gear strut & pad (resting on y = 0)
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.82, 3.85), v3(0.0, 0.10, 4.00), 0.10, 0.085, 6, metal);
    b.bx(v3(0.0, 0.05, 4.00), v3(0.40, 0.10, 0.70), metal);

    // Navigation, beacon, and airlock indicator lights
    b.mat(MAT_GLOW);
    b.bx(v3(-5.78, 1.48, -4.60), v3(0.10, 0.10, 0.18), [0.10, 1.0, 0.25]);
    b.bx(v3(5.78, 1.48, -4.60), v3(0.10, 0.10, 0.18), [1.0, 0.06, 0.04]);
    b.bx(v3(0.0, 3.22, -6.58), v3(0.95, 0.08, 0.08), [1.0, 0.56, 0.12]);
    b.cyl(v3(0.0, 3.92, -0.80), v3(0.0, 4.04, -0.80), 0.07, 0.05, 8, [1.0, 0.16, 0.06]);

    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_mesh(name: &str, mesh: &MeshData, max_tris: usize) {
        assert!(!mesh.vertices.is_empty(), "{name}: vertices should not be empty");
        assert!(!mesh.indices.is_empty(), "{name}: indices should not be empty");
        assert_eq!(
            mesh.indices.len() % 3,
            0,
            "{name}: index count must be divisible by 3"
        );

        let tri_count = mesh.indices.len() / 3;
        assert!(
            tri_count <= max_tris,
            "{name}: triangle count {tri_count} exceeds budget {max_tris}"
        );

        let vert_count = mesh.vertices.len() as u32;
        for (i, &idx) in mesh.indices.iter().enumerate() {
            assert!(
                u32::from(idx) < vert_count,
                "{name}: index[{i}]={idx} out of bounds ({vert_count})"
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
    fn spacecraft_meshes_are_valid() {
        assert_valid_mesh("space_fighter", &space_fighter(), 2999);
        assert_valid_mesh("space_shuttle", &space_shuttle(), 3499);
    }

    #[test]
    fn spacecraft_armament_specs_are_valid() {
        for kind in [
            SpacecraftKind::Dropship,
            SpacecraftKind::SpaceFighter,
            SpacecraftKind::SpaceShuttle,
        ] {
            let spec = armament(kind);
            assert!(
                !spec.cannon_muzzles.is_empty(),
                "{kind:?}: must have at least one cannon muzzle"
            );
            for muzzle in spec.cannon_muzzles {
                assert!(
                    muzzle.is_finite(),
                    "{kind:?}: muzzle offset must be finite: {muzzle:?}"
                );
            }
            assert!(
                spec.missile_pod_count > 0,
                "{kind:?}: must have at least one missile pod"
            );
            assert!(
                spec.cannon_rof > 0.0 && spec.cannon_rof.is_finite(),
                "{kind:?}: cannon_rof must be positive and finite"
            );
            assert!(
                spec.missile_reload_s > 0.0 && spec.missile_reload_s.is_finite(),
                "{kind:?}: missile_reload_s must be positive and finite"
            );
            assert!(
                spec.supports_atmosphere,
                "{kind:?}: must support atmospheric flight"
            );
            assert!(
                spec.supports_zero_g_6dof,
                "{kind:?}: must support zero-G 6-DoF flight"
            );
        }
    }
}
