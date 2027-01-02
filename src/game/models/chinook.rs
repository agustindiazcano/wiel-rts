//! Heavy twin-rotor Chinook (CH-47) transport helicopter and lateral pintle door minigun (M134).
//! Noses and barrels point to +Z; +Y is up. The Chinook stands on its wheels at y = 0.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Forward main rotor mast hub position in Chinook local space.
pub const CHINOOK_FRONT_ROTOR: Vec3 = Vec3::new(0.0, 5.15, 4.65);
/// Rear (taller) main rotor mast hub position in Chinook local space.
pub const CHINOOK_REAR_ROTOR: Vec3 = Vec3::new(0.0, 5.80, -6.70);
/// Rear cargo ramp hinge pivot in Chinook local space (ramp extends along -Z).
pub const CHINOOK_RAMP_HINGE: Vec3 = Vec3::new(0.0, 0.96, -7.20);
/// Radius of each Chinook 3-blade rotor disc.
pub const CHINOOK_ROTOR_RADIUS: f32 = 7.80;

/// Left lateral door MG pintle pivot in Black Hawk (`vehicles::helicopter`) local space.
pub const BLACKHAWK_LEFT_MG: Vec3 = Vec3::new(-1.58, 1.56, 1.15);
/// Right lateral door MG pintle pivot in Black Hawk (`vehicles::helicopter`) local space.
pub const BLACKHAWK_RIGHT_MG: Vec3 = Vec3::new(1.58, 1.56, 1.15);

/// Heavy tandem-rotor CH-47 Chinook fuselage (~15.8 m long) with open rear ramp bay,
/// side fuel sponsons, twin turbine pods, staggered rotor pylons, and four-wheel gear.
pub fn chinook_hull() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let olive = srgb(0.28, 0.31, 0.24);
    let olive_dark = mul_rgb(olive, 0.84);
    let olive_top = mul_rgb(olive, 1.06);
    let metal = srgb(0.18, 0.19, 0.19);
    let inside = srgb(0.14, 0.15, 0.14);
    let tire = srgb(0.08, 0.08, 0.09);
    let soot = srgb(0.07, 0.07, 0.07);
    let glass = srgb(0.10, 0.16, 0.20);
    let yellow = srgb(0.84, 0.65, 0.14);
    let alloy = srgb(0.45, 0.46, 0.44);

    // -------------------------------------------------------------------------
    // Main boxy cargo fuselage with open rear ramp bay (z = -7.20 to +5.10)
    // -------------------------------------------------------------------------
    // Belly pan
    b.rbox(v3(0.0, 0.84, -1.05), v3(2.96, 0.26, 12.20), 0.09, olive_dark);
    // Walk-in cabin floor
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 0.94, -1.10), v3(2.68, 0.08, 12.20), inside);
    b.mat(MAT_PAINT);

    // Upper roof deck / spine tunnel
    b.rbox(v3(0.0, 3.36, -1.05), v3(2.98, 0.42, 12.20), 0.14, olive_top);
    b.rbox(v3(0.0, 3.66, -1.00), v3(1.18, 0.34, 10.90), 0.10, olive_dark);

    // Side fuselage walls (leaving rear ramp bay open at z = -7.20)
    for s in [-1.0f32, 1.0] {
        // Lower side wall
        b.rbox(v3(s * 1.44, 1.62, -1.05), v3(0.18, 1.38, 12.20), 0.05, olive);
        // Upper side wall
        b.rbox(v3(s * 1.44, 2.84, -1.05), v3(0.18, 0.78, 12.20), 0.05, olive);
        // Inner cabin wall liner
        b.mat(MAT_PLAIN);
        b.bx(v3(s * 1.32, 2.15, -1.10), v3(0.06, 2.25, 11.90), inside);
        // Side troop windows along the fuselage
        b.mat(MAT_GUNMETAL);
        for z in [-4.80f32, -3.15, -1.50, 0.15, 1.80, 3.45] {
            b.rbox(v3(s * 1.54, 2.38, z), v3(0.04, 0.42, 0.62), 0.08, glass);
        }
        b.mat(MAT_PAINT);
        // Window frame ribs / structural pilasters
        for z in [-5.65f32, -3.95, -2.30, -0.65, 1.00, 2.65, 4.30] {
            b.bx(v3(s * 1.53, 2.38, z), v3(0.05, 0.50, 0.14), olive_dark);
        }
        // Starboard/port rear rescue-door surround & step rail
        b.bx(v3(s * 1.55, 1.12, -5.95), v3(0.08, 0.06, 1.65), yellow);
    }

    // Forward cockpit bulkhead inside cabin
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 2.10, 4.95), v3(2.64, 2.22, 0.12), inside);
    // Rear open ramp bay upper lintel & bevelled frame
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, 3.06, -7.12), v3(2.86, 0.28, 0.36), 0.06, olive_dark);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 1.38, 1.98, -7.12), v3(0.24, 2.10, 0.36), 0.05, olive_dark);
    }

    // Interior cargo tie-down strips & side benches
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 1.02, 1.38, -1.60), v3(0.52, 0.09, 9.60), srgb(0.22, 0.21, 0.16));
        for z in [-5.6f32, -3.6, -1.6, 0.4, 2.4] {
            b.cyl(v3(s * 1.05, 0.96, z), v3(s * 1.05, 1.36, z), 0.03, 0.03, 6, metal);
        }
    }

    // -------------------------------------------------------------------------
    // Iconic wide side fuel sponsons
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.loft(
            &[
                rz(s * 1.56, 1.24, -5.85, 0.22, 0.32, olive_dark).p(3.0),
                rz(s * 1.78, 1.28, -4.60, 0.48, 0.50, olive).p(3.2),
                rz(s * 1.82, 1.28, 2.80, 0.48, 0.50, olive).p(3.2),
                rz(s * 1.62, 1.24, 4.15, 0.24, 0.34, olive_dark).p(3.0),
            ],
            14,
            true,
            true,
        );
        // Sponson anti-collision step trim
        b.bx(v3(s * 1.84, 1.74, -0.90), v3(0.32, 0.05, 6.80), olive_dark);
    }

    // -------------------------------------------------------------------------
    // Rounded cockpit nose & dark tinted windshield panes
    // -------------------------------------------------------------------------
    b.loft(
        &[
            rz(0.0, 1.98, 4.95, 1.48, 1.22, olive).p(4.0),
            rz(0.0, 1.88, 6.05, 1.44, 1.14, olive).p(3.6),
            rz(0.0, 1.68, 7.05, 1.22, 0.96, olive).p(3.0),
            rz(0.0, 1.52, 7.80, 0.88, 0.72, olive).p(2.5),
            rz(0.0, 1.46, 8.32, 0.44, 0.40, olive_dark),
            rz(0.0, 1.44, 8.50, 0.10, 0.10, metal),
        ],
        18,
        true,
        true,
    );
    // Chin weather radar pod
    b.blob(v3(0.0, 1.24, 7.98), v3(0.54, 0.38, 0.56), 2.4, Quat::IDENTITY, 12, metal);
    // Pitot boom
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 1.44, 8.46), v3(0.0, 1.44, 8.95), 0.032, 0.016, 6, alloy);

    // Multi-pane cockpit windscreen
    b.loft(
        &[
            rz(0.0, 2.26, 5.15, 1.42, 0.88, glass).p(3.2),
            rz(0.0, 2.22, 6.18, 1.32, 0.78, glass).p(3.0),
            rz(0.0, 2.02, 7.12, 1.04, 0.54, glass).p(2.6),
        ],
        16,
        false,
        false,
    );
    // Cockpit frame mullions
    b.mat(MAT_PAINT);
    b.bx_rot(v3(0.0, 2.74, 6.38), v3(0.09, 0.12, 1.75), Quat::from_rotation_x(0.28), olive_dark);
    for s in [-1.0f32, 1.0] {
        b.bx_rot(v3(s * 0.68, 2.66, 6.26), v3(0.08, 0.12, 1.70), Quat::from_rotation_x(0.28), olive_dark);
        b.bx_rot(v3(s * 1.22, 2.48, 5.95), v3(0.10, 0.16, 1.65), Quat::from_rotation_x(0.18), olive_dark);
        // Side lower chin bubble window
        b.mat(MAT_GUNMETAL);
        b.rbox(v3(s * 1.24, 1.70, 6.52), v3(0.06, 0.42, 0.78), 0.08, glass);
        b.mat(MAT_PAINT);
    }

    // -------------------------------------------------------------------------
    // Forward rotor pylon & mast
    // -------------------------------------------------------------------------
    b.loft(
        &[
            rz(0.0, 3.68, 4.65, 1.02, 0.42, olive).p(3.0),
            rz(0.0, 4.28, 4.65, 0.80, 0.46, olive).p(2.8),
            rz(0.0, 4.78, 4.65, 0.58, 0.36, olive_dark),
        ],
        14,
        true,
        true,
    );
    b.rbox_rot(v3(0.0, 4.18, 4.62), v3(1.18, 1.38, 1.88), Quat::from_rotation_x(0.08), 0.14, olive);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 4.68, CHINOOK_FRONT_ROTOR.z), v3(0.0, CHINOOK_FRONT_ROTOR.y + 0.08, CHINOOK_FRONT_ROTOR.z), 0.22, 0.17, 12, metal);

    // -------------------------------------------------------------------------
    // Rear (taller) rotor pylon & mast
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    b.rbox_rot(v3(0.0, 4.42, -6.58), v3(1.24, 2.38, 2.25), Quat::from_rotation_x(-0.18), 0.16, olive);
    b.rbox_rot(v3(0.0, 4.28, -5.65), v3(1.06, 1.55, 1.50), Quat::from_rotation_x(-0.42), 0.14, olive_top);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 5.20, CHINOOK_REAR_ROTOR.z), v3(0.0, CHINOOK_REAR_ROTOR.y + 0.08, CHINOOK_REAR_ROTOR.z), 0.24, 0.18, 12, metal);

    // -------------------------------------------------------------------------
    // Twin rear turbine engine pods (flanking rear pylon)
    // -------------------------------------------------------------------------
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_PAINT);
        b.loft(
            &[
                rz(s * 1.46, 3.38, -4.35, 0.34, 0.34, metal),
                rz(s * 1.50, 3.44, -5.15, 0.56, 0.54, olive).p(2.6),
                rz(s * 1.50, 3.44, -6.65, 0.56, 0.54, olive).p(2.6),
                rz(s * 1.46, 3.40, -7.45, 0.42, 0.42, metal),
            ],
            14,
            true,
            true,
        );
        // Pylon strut attaching pod to rear fuselage
        b.rbox(v3(s * 0.96, 3.46, -5.95), v3(0.76, 0.52, 1.95), 0.06, olive_dark);
        // Intake screen & exhaust nozzle
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 1.46, 3.38, -4.30), v3(s * 1.46, 3.38, -4.42), 0.31, 0.31, 10, soot);
        b.cyl(v3(s * 1.46, 3.40, -7.38), v3(s * 1.46, 3.40, -7.76), 0.36, 0.33, 10, soot);
    }

    // -------------------------------------------------------------------------
    // Four-wheel undercarriage (2 dual forward wheels + 2 aft wheels, on y = 0)
    // -------------------------------------------------------------------------
    for s in [-1.0f32, 1.0] {
        // Forward dual-wheel landing gear
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 1.62, 1.06, 2.60), v3(s * 1.92, 0.42, 2.60), 0.09, 0.075, 8, metal);
        b.cyl(v3(s * 1.45, 0.98, 3.32), v3(s * 1.90, 0.44, 2.62), 0.055, 0.05, 6, alloy);
        // Axle bar
        b.cyl(v3(s * 1.68, 0.42, 2.60), v3(s * 2.16, 0.42, 2.60), 0.06, 0.06, 8, metal);
        for dx in [-0.18f32, 0.18] {
            let wx = s * 1.92 + dx;
            b.mat(MAT_PLAIN);
            b.cyl(v3(wx - 0.10, 0.42, 2.60), v3(wx + 0.10, 0.42, 2.60), 0.42, 0.42, 14, tire);
            b.mat(MAT_GUNMETAL);
            b.cyl(v3(wx - 0.11, 0.42, 2.60), v3(wx + 0.11, 0.42, 2.60), 0.18, 0.18, 8, alloy);
        }

        // Aft landing gear
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 1.56, 1.02, -5.60), v3(s * 1.84, 0.38, -5.60), 0.08, 0.065, 8, metal);
        b.cyl(v3(s * 1.44, 0.94, -4.95), v3(s * 1.82, 0.40, -5.58), 0.05, 0.045, 6, alloy);
        b.mat(MAT_PLAIN);
        b.cyl(v3(s * 1.72, 0.38, -5.60), v3(s * 1.96, 0.38, -5.60), 0.38, 0.38, 12, tire);
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 1.71, 0.38, -5.60), v3(s * 1.97, 0.38, -5.60), 0.16, 0.16, 8, alloy);
    }

    // -------------------------------------------------------------------------
    // Navigation, beacon, landing, and interior cargo bay lights
    // -------------------------------------------------------------------------
    b.mat(MAT_GLOW);
    // Port (green) and starboard (red) nav lights on rear sponsons
    b.bx(v3(-2.14, 1.32, -4.60), v3(0.08, 0.08, 0.16), [0.10, 1.0, 0.25]);
    b.bx(v3(2.14, 1.32, -4.60), v3(0.08, 0.08, 0.16), [1.0, 0.06, 0.04]);
    // Anti-collision beacon on top of rear pylon
    b.cyl(v3(0.0, 5.60, -7.52), v3(0.0, 5.74, -7.52), 0.08, 0.06, 8, [1.0, 0.12, 0.05]);
    // Nose landing light
    b.cyl(v3(0.0, 0.92, 7.62), v3(0.0, 0.94, 7.78), 0.14, 0.14, 10, [1.0, 0.95, 0.80]);
    // Interior cabin strip light
    b.bx(v3(0.0, 3.08, -1.60), v3(0.16, 0.04, 8.60), [0.95, 0.42, 0.22]);

    b.finish()
}

/// Three-blade heavy main rotor hub and blades centered at the origin, turning about +Y.
/// Reused for both forward and rear Chinook rotor masts.
pub fn chinook_rotor() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let hub_col = srgb(0.24, 0.25, 0.25);
    let arm_col = srgb(0.30, 0.31, 0.30);
    let blade_col = srgb(0.13, 0.14, 0.14);
    let tip_col = srgb(0.84, 0.65, 0.14);

    // Central rotor head & swashplate
    b.cyl(v3(0.0, -0.26, 0.0), v3(0.0, -0.14, 0.0), 0.42, 0.40, 14, hub_col);
    b.cyl(v3(0.0, -0.14, 0.0), v3(0.0, 0.20, 0.0), 0.48, 0.36, 14, hub_col);
    b.cyl(v3(0.0, 0.20, 0.0), v3(0.0, 0.36, 0.0), 0.26, 0.18, 12, arm_col);

    for k in 0..3 {
        let q = Quat::from_rotation_y(k as f32 * (TAU / 3.0));
        // Pitch link rod from swashplate to blade grip
        b.mat(MAT_GUNMETAL);
        b.cyl(q * v3(0.19, -0.20, 0.28), q * v3(0.18, 0.08, 1.05), 0.036, 0.032, 6, arm_col);
        // Heavy articulated blade grip & cuff
        b.cyl(q * v3(0.0, 0.04, 0.30), q * v3(0.0, 0.05, 1.38), 0.13, 0.11, 8, hub_col);
        b.bx_rot(q * v3(0.0, 0.05, 0.88), v3(0.28, 0.11, 0.92), q, arm_col);

        // Main airfoil blade (two tapered segments + high-vis yellow tip)
        b.mat(MAT_PLAIN);
        let twist = Quat::from_rotation_z(0.09);
        b.bx_rot(q * v3(0.0, 0.06, 2.95), v3(0.56, 0.055, 3.20), q * twist, blade_col);
        b.bx_rot(q * v3(0.0, 0.06, 5.85), v3(0.52, 0.048, 2.60), q * Quat::from_rotation_z(0.06), blade_col);
        b.bx_rot(q * v3(0.0, 0.06, 7.48), v3(0.50, 0.044, 0.66), q * Quat::from_rotation_z(0.06), tip_col);
    }

    b.finish_raw()
}

/// Articulated rear cargo loading ramp hinged at the origin, extending along -Z.
/// Rotating negatively around +X lowers the rear edge cleanly to the ground.
pub fn chinook_ramp() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let olive = srgb(0.26, 0.29, 0.22);
    let dark = srgb(0.16, 0.17, 0.16);
    let deck = srgb(0.18, 0.19, 0.18);
    let yellow = srgb(0.84, 0.65, 0.14);

    // Main structural ramp deck (origin at hinge z = 0, extending to z = -2.85)
    b.rbox(v3(0.0, -0.06, -1.42), v3(2.44, 0.12, 2.84), 0.03, olive);
    // Non-slip inner floor plate
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 0.015, -1.42), v3(2.26, 0.03, 2.74), deck);
    // Transverse anti-slip traction ribs
    for k in 0..7 {
        let z = -0.30 - k as f32 * 0.38;
        b.bx(v3(0.0, 0.035, z), v3(2.12, 0.025, 0.06), dark);
    }

    // Raised side guard curbs + warning stripes
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 1.18, 0.07, -1.42), v3(0.12, 0.16, 2.84), 0.02, olive);
        b.bx(v3(s * 1.18, 0.155, -1.42), v3(0.09, 0.02, 2.68), yellow);
        // Underside longitudinal I-beams
        b.mat(MAT_GUNMETAL);
        b.bx(v3(s * 0.82, -0.15, -1.35), v3(0.14, 0.10, 2.58), dark);
        // Hinge knuckle cylinders at z = 0
        b.cyl(v3(s * 0.90 - 0.14, -0.02, 0.0), v3(s * 0.90 + 0.14, -0.02, 0.0), 0.09, 0.09, 10, dark);
        b.mat(MAT_PAINT);
    }

    // Tapered loading toe flap at the aft tip
    b.rbox_rot(v3(0.0, -0.05, -2.98), v3(2.40, 0.08, 0.38), Quat::from_rotation_x(-0.18), 0.02, dark);

    b.finish()
}

/// Pintle-mounted M134 6-barrel rotary door minigun centered at the pintle pivot (0, 0, 0),
/// with barrels pointing along +Z so yaw around Y and pitch around X articulate cleanly.
pub fn door_minigun() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let gun = srgb(0.17, 0.18, 0.19);
    let dark = srgb(0.10, 0.11, 0.12);
    let steel = srgb(0.32, 0.33, 0.34);
    let olive = srgb(0.27, 0.30, 0.22);
    let brass = srgb(0.72, 0.58, 0.24);

    // Vertical pintle post descending from pivot (0, 0, 0)
    b.cyl(v3(0.0, -0.36, 0.0), v3(0.0, 0.02, 0.0), 0.028, 0.026, 8, dark);
    b.cyl(v3(0.0, -0.34, 0.0), v3(0.0, -0.28, 0.0), 0.048, 0.046, 10, steel);
    b.cyl(v3(0.0, -0.03, 0.0), v3(0.0, 0.03, 0.0), 0.044, 0.044, 10, steel);

    // Swivel cradle / U-yoke
    b.bx(v3(0.0, 0.03, 0.0), v3(0.22, 0.035, 0.06), dark);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.095, 0.10, 0.0), v3(0.028, 0.15, 0.055), dark);
    }

    // Main receiver / rotor housing
    b.rbox(v3(0.0, 0.16, 0.02), v3(0.15, 0.15, 0.36), 0.025, gun);
    // Electric drive motor cylinder mounted alongside receiver
    b.cyl(v3(0.11, 0.14, -0.10), v3(0.11, 0.14, 0.12), 0.052, 0.052, 10, dark);
    // Delinker / ammunition feed unit on left side
    b.rbox(v3(-0.11, 0.17, 0.04), v3(0.09, 0.11, 0.14), 0.015, gun);

    // Side-mounted 7.62mm ammo box & short feed chute
    b.mat(MAT_PAINT);
    b.rbox(v3(-0.22, 0.04, 0.02), v3(0.14, 0.18, 0.24), 0.015, olive);
    b.mat(MAT_PLAIN);
    b.bx_rot(v3(-0.17, 0.14, 0.03), v3(0.10, 0.035, 0.065), Quat::from_rotation_z(-0.55), brass);

    // 6-barrel rotary cluster (M134 style) pointing along +Z
    b.mat(MAT_GUNMETAL);
    let cluster_r = 0.038f32;
    let barrel_y = 0.165f32;
    for k in 0..6 {
        let a = k as f32 * (TAU / 6.0);
        let bx = a.cos() * cluster_r;
        let by = barrel_y + a.sin() * cluster_r;
        b.cyl(v3(bx, by, 0.18), v3(bx, by, 0.86), 0.011, 0.010, 6, steel);
    }

    // Barrel clamp rings + front muzzle flash suppressor ring
    b.cyl(v3(0.0, barrel_y, 0.44), v3(0.0, barrel_y, 0.48), 0.058, 0.058, 12, dark);
    b.cyl(v3(0.0, barrel_y, 0.72), v3(0.0, barrel_y, 0.76), 0.058, 0.058, 12, dark);
    b.cyl(v3(0.0, barrel_y, 0.82), v3(0.0, barrel_y, 0.90), 0.060, 0.054, 12, dark);

    // Rear spade grips & dual butterfly trigger bar
    b.bx(v3(0.0, 0.16, -0.19), v3(0.22, 0.032, 0.04), dark);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.10, 0.10, -0.22), v3(s * 0.10, 0.22, -0.22), 0.018, 0.018, 8, srgb(0.08, 0.08, 0.09));
    }
    b.bx(v3(0.0, 0.185, -0.22), v3(0.11, 0.022, 0.018), steel);
    // Top iron sight / optic rail
    b.bx(v3(0.0, 0.255, 0.02), v3(0.03, 0.035, 0.18), dark);

    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_mesh(name: &str, mesh: &MeshData, max_tris: usize) {
        assert!(!mesh.vertices.is_empty(), "{name}: vertices should not be empty");
        assert!(!mesh.indices.is_empty(), "{name}: indices should not be empty");
        assert_eq!(mesh.indices.len() % 3, 0, "{name}: index count must be divisible by 3");

        let tri_count = mesh.indices.len() / 3;
        assert!(tri_count <= max_tris, "{name}: triangle count {tri_count} exceeds budget {max_tris}");

        let vert_count = mesh.vertices.len() as u32;
        for (i, &idx) in mesh.indices.iter().enumerate() {
            assert!(u32::from(idx) < vert_count, "{name}: index[{i}]={idx} out of bounds ({vert_count})");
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
    fn chinook_and_door_mg_meshes_are_valid() {
        assert_valid_mesh("chinook_hull", &chinook_hull(), 4499);
        assert_valid_mesh("chinook_rotor", &chinook_rotor(), 1499);
        assert_valid_mesh("chinook_ramp", &chinook_ramp(), 1499);
        assert_valid_mesh("door_minigun", &door_minigun(), 1499);
    }
}
