//! Procedural fixed-wing aircraft and tactical UAV meshes.
//! Noses point to +Z; +Y is up. Each airframe stands on its landing gear at y = 0.
//! `plane_propeller()` is centered at the origin and spins about +Z.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Nose propeller hub position in `light_plane_2` local space.
pub const LIGHT_PLANE_PROP_HUB: Vec3 = Vec3::new(0.0, 1.48, 3.42);
/// Nose propeller hub position in `utility_plane_8` local space.
pub const UTILITY_PLANE_PROP_HUB: Vec3 = Vec3::new(0.0, 1.88, 5.92);
/// Four engine propeller hub positions in `ac130_gunship` local space (port outer to starboard outer).
pub const AC130_ENGINE_PROP_HUBS: [Vec3; 4] = [
    Vec3::new(-9.20, 4.18, 4.65),
    Vec3::new(-4.60, 4.18, 5.05),
    Vec3::new(4.60, 4.18, 5.05),
    Vec3::new(9.20, 4.18, 4.65),
];
/// Left-side AC-130 gunship weapon muzzle reference points (25 mm, 40 mm, 105 mm).
pub const AC130_LEFT_GUN_MOUNTS: [Vec3; 3] = [
    Vec3::new(-2.85, 2.02, 2.80),
    Vec3::new(-3.05, 1.98, -1.20),
    Vec3::new(-3.35, 1.94, -5.20),
];
/// Aft pusher propeller hub position in `military_drone` local space.
pub const DRONE_PROP_HUB: Vec3 = Vec3::new(0.0, 1.56, -5.36);

/// Shared three-blade aircraft propeller centered at the origin, spinning about +Z.
pub fn plane_propeller() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let hub_col = srgb(0.20, 0.22, 0.24);
    let spinner_tip = srgb(0.84, 0.66, 0.14);
    let blade_col = srgb(0.11, 0.12, 0.13);
    let tip_col = srgb(0.88, 0.68, 0.12);

    // Conical nose spinner along +Z
    b.cyl(v3(0.0, 0.0, -0.10), v3(0.0, 0.0, 0.10), 0.18, 0.16, 10, hub_col);
    b.cyl(v3(0.0, 0.0, 0.10), v3(0.0, 0.0, 0.30), 0.16, 0.08, 10, hub_col);
    b.cyl(v3(0.0, 0.0, 0.30), v3(0.0, 0.0, 0.40), 0.08, 0.02, 8, spinner_tip);

    // Three pitched blades spaced 120 deg apart in the XY plane
    for k in 0..3 {
        let q = Quat::from_rotation_z(k as f32 * (TAU / 3.0));
        let pitch = Quat::from_rotation_y(0.26);
        let rq = q * pitch;

        b.mat(MAT_GUNMETAL);
        b.cyl(q * v3(0.0, 0.08, 0.0), q * v3(0.0, 0.28, 0.0), 0.055, 0.042, 6, hub_col);

        b.mat(MAT_PLAIN);
        b.bx_rot(q * v3(0.0, 0.56, 0.0), v3(0.15, 0.58, 0.028), rq, blade_col);
        b.bx_rot(q * v3(0.0, 0.96, 0.0), v3(0.12, 0.28, 0.022), rq, blade_col);
        b.bx_rot(q * v3(0.0, 1.15, 0.0), v3(0.10, 0.12, 0.018), rq, tip_col);
    }

    b.finish_raw()
}

/// 2-seat high-wing bush/trainer light propeller aircraft (~7.6 m long, 10.8 m wingspan).
pub fn light_plane_2() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let body = srgb(0.84, 0.83, 0.78);
    let body_dark = mul_rgb(body, 0.86);
    let accent = srgb(0.68, 0.18, 0.14);
    let metal = srgb(0.20, 0.22, 0.24);
    let alloy = srgb(0.50, 0.52, 0.54);
    let tire = srgb(0.08, 0.08, 0.09);
    let glass = srgb(0.10, 0.18, 0.24);

    // -------------------------------------------------------------------------
    // Fuselage loft (+Z forward, from tail cone to engine cowling)
    // -------------------------------------------------------------------------
    b.loft(
        &[
            rz(0.0, 1.56, -4.10, 0.10, 0.20, body_dark),
            rz(0.0, 1.54, -2.50, 0.28, 0.42, body).p(2.6),
            rz(0.0, 1.58, -0.95, 0.58, 0.68, body).p(3.0),
            rz(0.0, 1.62, 0.45, 0.66, 0.72, body).p(3.0),
            rz(0.0, 1.56, 1.65, 0.60, 0.64, body).p(2.8),
            rz(0.0, 1.48, 2.75, 0.50, 0.46, body_dark).p(2.4),
            rz(0.0, 1.46, 3.36, 0.34, 0.32, metal),
        ],
        12,
        true,
        true,
    );

    // Engine cowling side intake vents & exhaust stub
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.24, 1.48, 3.34), v3(0.18, 0.14, 0.08), srgb(0.07, 0.07, 0.08));
    }
    b.cyl(v3(0.14, 1.06, 2.25), v3(0.14, 0.88, 2.02), 0.04, 0.036, 6, metal);

    // Side accent stripe along fuselage
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.665, 1.38, 0.35), v3(0.03, 0.14, 2.55), accent);
        b.bx_rot(
            v3(s * 0.44, 1.46, -2.05),
            v3(0.03, 0.11, 2.40),
            Quat::from_rotation_y(-s * 0.16),
            accent,
        );
    }

    // -------------------------------------------------------------------------
    // Cabin windscreen & side windows
    // -------------------------------------------------------------------------
    b.mat(MAT_GUNMETAL);
    // Raked front windshield
    b.bx_rot(v3(0.0, 1.94, 1.28), v3(1.14, 0.56, 0.08), Quat::from_rotation_x(-0.62), glass);
    // Side cockpit glazing
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.65, 1.88, 0.42), v3(0.05, 0.42, 1.28), glass);
        // Center door mullion
        b.mat(MAT_PAINT);
        b.bx(v3(s * 0.66, 1.88, 0.42), v3(0.06, 0.46, 0.07), body_dark);
        // Wing-root cabin door handle
        b.bx(v3(s * 0.68, 1.54, 0.12), v3(0.04, 0.05, 0.16), metal);
        b.mat(MAT_GUNMETAL);
    }

    // -------------------------------------------------------------------------
    // High wing with slight dihedral & diagonal lift struts
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        let dihedral = Quat::from_rotation_z(s * 0.04);
        // Inner wing panel
        b.bx_rot(v3(s * 1.85, 2.26, 0.35), v3(3.40, 0.18, 1.52), dihedral, body);
        // Outer tapered wing panel
        b.bx_rot(v3(s * 4.45, 2.38, 0.28), v3(2.05, 0.13, 1.24), dihedral, body);
        // Wingtip fairing & red stripe
        b.bx_rot(v3(s * 5.48, 2.42, 0.26), v3(0.18, 0.11, 1.08), dihedral, accent);
        // Wing diagonal brace strut
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 0.56, 1.02, 0.32), v3(s * 2.85, 2.22, 0.36), 0.042, 0.042, 6, alloy);
        b.mat(MAT_PAINT);
    }
    // Center wing carry-through box
    b.bx(v3(0.0, 2.21, 0.35), v3(1.18, 0.19, 1.54), body_dark);

    // -------------------------------------------------------------------------
    // Empennage (vertical fin + rudder, horizontal tailplane)
    // -------------------------------------------------------------------------
    // Vertical stabilizer swept aft
    b.bx_rot(v3(0.0, 2.32, -3.55), v3(0.14, 1.58, 1.05), Quat::from_rotation_x(-0.34), body);
    b.bx_rot(v3(0.0, 2.98, -3.82), v3(0.12, 0.38, 0.68), Quat::from_rotation_x(-0.20), accent);
    // Horizontal stabilizer
    b.bx(v3(0.0, 1.66, -3.72), v3(3.46, 0.11, 0.88), body);
    // Rudder hinge trim
    b.bx(v3(0.0, 2.22, -4.10), v3(0.08, 1.32, 0.24), body_dark);

    // -------------------------------------------------------------------------
    // Fixed tricycle landing gear (all tires resting on y = 0)
    // -------------------------------------------------------------------------
    b.mat(MAT_GUNMETAL);
    // Nose gear strut & wheel (r = 0.28)
    b.cyl(v3(0.0, 1.08, 2.36), v3(0.0, 0.28, 2.52), 0.055, 0.048, 8, alloy);
    b.mat(MAT_PLAIN);
    b.cyl(v3(-0.09, 0.28, 2.52), v3(0.09, 0.28, 2.52), 0.28, 0.28, 12, tire);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-0.10, 0.28, 2.52), v3(0.10, 0.28, 2.52), 0.12, 0.12, 8, alloy);

    // Main spring-steel gear legs & wheels (r = 0.34)
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 0.56, 0.96, 0.18), v3(s * 1.28, 0.34, 0.12), 0.068, 0.058, 8, alloy);
        b.mat(MAT_PLAIN);
        b.cyl(v3(s * 1.16, 0.34, 0.12), v3(s * 1.40, 0.34, 0.12), 0.34, 0.34, 12, tire);
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 1.15, 0.34, 0.12), v3(s * 1.41, 0.34, 0.12), 0.14, 0.14, 8, alloy);
    }

    // -------------------------------------------------------------------------
    // Navigation & beacon lights (port = red on -X, starboard = green on +X)
    // -------------------------------------------------------------------------
    b.mat(MAT_GLOW);
    b.bx(v3(-5.58, 2.43, 0.58), v3(0.08, 0.07, 0.14), [1.0, 0.08, 0.06]);
    b.bx(v3(5.58, 2.43, 0.58), v3(0.08, 0.07, 0.14), [0.10, 1.0, 0.26]);
    b.cyl(v3(0.0, 3.16, -3.76), v3(0.0, 3.28, -3.76), 0.06, 0.05, 6, [1.0, 0.18, 0.06]);
    b.cyl(v3(0.0, 1.16, 3.36), v3(0.0, 1.16, 3.44), 0.09, 0.09, 8, [1.0, 0.96, 0.84]);

    b.finish()
}

/// 8-seat commuter/skydiving utility high-wing turboprop (~12.4 m long, 16.2 m wingspan).
pub fn utility_plane_8() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let body = srgb(0.42, 0.46, 0.48);
    let body_dark = mul_rgb(body, 0.82);
    let belly = srgb(0.28, 0.30, 0.32);
    let stripe = srgb(0.86, 0.44, 0.12);
    let metal = srgb(0.18, 0.19, 0.20);
    let alloy = srgb(0.50, 0.52, 0.54);
    let tire = srgb(0.08, 0.08, 0.09);
    let glass = srgb(0.10, 0.18, 0.24);

    // -------------------------------------------------------------------------
    // High-volume boxy utility fuselage
    // -------------------------------------------------------------------------
    b.loft(
        &[
            rz(0.0, 2.18, -6.55, 0.18, 0.34, body_dark),
            rz(0.0, 2.12, -4.45, 0.54, 0.72, body).p(2.8),
            rz(0.0, 1.98, -2.85, 0.92, 0.96, body).p(3.4),
            rz(0.0, 1.98, 2.45, 0.96, 1.00, body).p(3.6),
            rz(0.0, 1.92, 3.95, 0.78, 0.82, body).p(3.0),
            rz(0.0, 1.88, 5.15, 0.54, 0.50, body_dark).p(2.4),
            rz(0.0, 1.88, 5.84, 0.34, 0.32, metal),
        ],
        14,
        true,
        true,
    );

    // Under-belly cargo pannier pod (signature skydiving Caravan feature)
    b.loft(
        &[
            rz(0.0, 0.92, -2.35, 0.34, 0.20, belly),
            rz(0.0, 0.88, -1.20, 0.68, 0.34, belly).p(2.8),
            rz(0.0, 0.88, 1.75, 0.68, 0.34, belly).p(2.8),
            rz(0.0, 0.92, 2.85, 0.30, 0.18, belly),
        ],
        10,
        true,
        true,
    );

    // Turboprop nose exhaust stacks (side stubs)
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.44, 1.76, 4.45), v3(s * 0.62, 1.68, 4.18), 0.10, 0.085, 8, metal);
    }

    // Side rescue/utility stripe
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.97, 1.62, 0.10), v3(0.04, 0.18, 5.45), stripe);
    }

    // -------------------------------------------------------------------------
    // Cockpit glazing, cabin windows & paratrooper side jump door (port/-X)
    // -------------------------------------------------------------------------
    b.mat(MAT_GUNMETAL);
    b.bx_rot(v3(0.0, 2.52, 3.22), v3(1.48, 0.68, 0.10), Quat::from_rotation_x(-0.68), glass);
    for s in [-1.0f32, 1.0] {
        // Side cockpit window
        b.bx(v3(s * 0.88, 2.38, 2.55), v3(0.06, 0.48, 0.95), glass);
        // Passenger cabin windows
        for z in [1.35f32, 0.25, -0.85, -1.95] {
            b.bx(v3(s * 0.96, 2.26, z), v3(0.06, 0.46, 0.72), glass);
            b.mat(MAT_PAINT);
            b.bx(v3(s * 0.97, 2.26, z - 0.52), v3(0.05, 0.54, 0.12), body_dark);
            b.mat(MAT_GUNMETAL);
        }
    }

    // Port-side (-X) paratrooper jump door frame & boarding step
    b.mat(MAT_PAINT);
    b.bx(v3(-0.98, 1.98, -2.72), v3(0.06, 1.48, 0.08), stripe);
    b.bx(v3(-0.98, 1.98, -1.80), v3(0.06, 1.48, 0.08), stripe);
    b.bx(v3(-0.98, 2.70, -2.26), v3(0.06, 0.08, 1.00), stripe);
    b.bx(v3(-0.98, 1.26, -2.26), v3(0.06, 0.08, 1.00), stripe);
    // Boarding step & grab rail outside jump door
    b.mat(MAT_GUNMETAL);
    b.bx(v3(-1.14, 1.08, -2.26), v3(0.28, 0.05, 0.88), metal);
    b.cyl(v3(-1.03, 1.56, -2.76), v3(-1.03, 2.38, -2.76), 0.03, 0.03, 6, alloy);

    // -------------------------------------------------------------------------
    // High constant-chord wing with lift struts & flap fairings
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    b.bx(v3(0.0, 2.98, 0.25), v3(2.05, 0.26, 2.15), body_dark);
    for s in [-1.0f32, 1.0] {
        let dihedral = Quat::from_rotation_z(s * 0.03);
        b.bx_rot(v3(s * 3.15, 3.06, 0.25), v3(4.50, 0.24, 2.08), dihedral, body);
        b.bx_rot(v3(s * 6.75, 3.18, 0.18), v3(2.80, 0.17, 1.62), dihedral, body);
        b.bx_rot(v3(s * 8.12, 3.22, 0.14), v3(0.24, 0.14, 1.38), dihedral, stripe);

        // Wing bracing strut down to lower fuselage
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 0.86, 1.28, 0.35), v3(s * 3.85, 2.98, 0.32), 0.058, 0.058, 6, alloy);

        // Underwing flap track fairings
        b.mat(MAT_PAINT);
        for x_off in [2.35f32, 4.10] {
            b.bx(v3(s * x_off, 2.86, -0.58), v3(0.14, 0.14, 0.72), belly);
        }
    }

    // -------------------------------------------------------------------------
    // Large swept vertical tail fin & horizontal stabilizer
    // -------------------------------------------------------------------------
    b.bx_rot(v3(0.0, 3.45, -5.85), v3(0.20, 2.48, 1.62), Quat::from_rotation_x(-0.28), body);
    b.bx_rot(v3(0.0, 4.52, -6.22), v3(0.18, 0.42, 1.08), Quat::from_rotation_x(-0.18), stripe);
    b.bx_rot(v3(0.0, 2.74, -4.65), v3(0.16, 0.56, 1.55), Quat::from_rotation_x(-0.72), body_dark);
    b.bx(v3(0.0, 2.28, -5.95), v3(5.68, 0.15, 1.28), body);

    // -------------------------------------------------------------------------
    // Fixed rugged tricycle landing gear (all wheels resting on y = 0)
    // -------------------------------------------------------------------------
    // Nose gear (r = 0.36)
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 1.38, 4.18), v3(0.0, 0.36, 4.38), 0.08, 0.07, 8, alloy);
    b.mat(MAT_PLAIN);
    b.cyl(v3(-0.13, 0.36, 4.38), v3(0.13, 0.36, 4.38), 0.36, 0.36, 12, tire);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-0.14, 0.36, 4.38), v3(0.14, 0.36, 4.38), 0.16, 0.16, 8, alloy);

    // Wide bush main wheels (r = 0.44)
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 0.88, 1.28, -0.35), v3(s * 1.88, 0.44, -0.35), 0.10, 0.085, 8, alloy);
        b.mat(MAT_PLAIN);
        b.cyl(v3(s * 1.74, 0.44, -0.35), v3(s * 2.04, 0.44, -0.35), 0.44, 0.44, 12, tire);
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 1.73, 0.44, -0.35), v3(s * 2.05, 0.44, -0.35), 0.19, 0.19, 8, alloy);
    }

    // -------------------------------------------------------------------------
    // Navigation & beacon lights
    // -------------------------------------------------------------------------
    b.mat(MAT_GLOW);
    b.bx(v3(-8.26, 3.22, 0.48), v3(0.10, 0.08, 0.18), [1.0, 0.08, 0.06]);
    b.bx(v3(8.26, 3.22, 0.48), v3(0.10, 0.08, 0.18), [0.10, 1.0, 0.26]);
    b.cyl(v3(0.0, 4.74, -6.18), v3(0.0, 4.90, -6.18), 0.08, 0.06, 6, [1.0, 0.16, 0.06]);
    b.cyl(v3(0.0, 1.48, 5.78), v3(0.0, 1.48, 5.88), 0.12, 0.12, 8, [1.0, 0.96, 0.84]);

    b.finish()
}

/// Heavy four-engine C-130 / AC-130 gunship hull (~26.6 m long, 34.0 m wingspan)
/// with rear cargo ramp, four engine nacelles, landing gear sponsons, and left-side
/// 25 mm, 40 mm, and 105 mm weapon blisters.
pub fn ac130_gunship() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let hull = srgb(0.29, 0.31, 0.33);
    let hull_dark = mul_rgb(hull, 0.78);
    let belly = srgb(0.21, 0.23, 0.25);
    let gunmetal = srgb(0.14, 0.15, 0.16);
    let soot = srgb(0.07, 0.07, 0.08);
    let tire = srgb(0.08, 0.08, 0.09);
    let alloy = srgb(0.46, 0.48, 0.50);
    let glass = srgb(0.09, 0.15, 0.20);

    // -------------------------------------------------------------------------
    // Main heavy fuselage loft (from upswept rear tailcone to radome nose)
    // -------------------------------------------------------------------------
    b.loft(
        &[
            rz(0.0, 4.18, -13.40, 0.34, 0.44, hull_dark),
            rz(0.0, 3.68, -10.40, 1.18, 1.24, hull_dark).p(2.6),
            rz(0.0, 2.94, -7.20, 2.02, 2.02, hull).p(3.0),
            rz(0.0, 2.94, 7.60, 2.04, 2.04, hull).p(3.2),
            rz(0.0, 2.74, 10.60, 1.66, 1.62, hull).p(2.8),
            rz(0.0, 2.48, 12.20, 1.06, 0.96, hull_dark),
            rz(0.0, 2.40, 13.10, 0.48, 0.44, soot),
        ],
        14,
        true,
        true,
    );

    // Rear cargo ramp door (closed/bevelled under upswept tail)
    b.bx_rot(v3(0.0, 1.98, -9.25), v3(2.96, 0.26, 4.45), Quat::from_rotation_x(0.32), belly);
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.bx_rot(v3(s * 1.22, 1.88, -9.25), v3(0.18, 0.16, 4.10), Quat::from_rotation_x(0.32), gunmetal);
    }

    // Flight deck wrap-around windows
    b.bx_rot(v3(0.0, 3.88, 10.12), v3(2.42, 0.72, 0.16), Quat::from_rotation_x(-0.62), glass);
    for s in [-1.0f32, 1.0] {
        b.bx_rot(
            v3(s * 1.56, 3.74, 9.52),
            v3(0.16, 0.62, 1.38),
            Quat::from_rotation_y(-s * 0.22),
            glass,
        );
    }

    // Chin EO/IR FLIR sensor turret
    b.cyl(v3(0.0, 1.08, 11.45), v3(0.0, 0.72, 11.45), 0.30, 0.28, 10, gunmetal);
    b.blob(v3(0.0, 0.62, 11.45), v3(0.28, 0.24, 0.28), 2.0, Quat::IDENTITY, 10, soot);

    // -------------------------------------------------------------------------
    // High heavy wing + 4 turboprop engine nacelles + external tanks
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    b.bx(v3(0.0, 4.58, 1.15), v3(4.30, 0.68, 4.45), hull_dark);
    for s in [-1.0f32, 1.0] {
        let sweep = Quat::from_rotation_y(-s * 0.04);
        // Inner wing box
        b.bx_rot(v3(s * 6.45, 4.62, 1.02), v3(8.80, 0.58, 4.10), sweep, hull);
        // Outer tapered wing box
        b.bx_rot(v3(s * 13.85, 4.66, 0.65), v3(6.40, 0.40, 2.95), sweep, hull);
        // Wingtip ECM / fuel pod
        b.cyl(v3(s * 17.05, 4.58, -1.05), v3(s * 17.05, 4.58, 2.35), 0.32, 0.26, 10, hull_dark);

        // Two turboprop engine nacelles per wing
        for (ex, ez) in [(4.60f32, 2.35f32), (9.20f32, 1.95f32)] {
            b.mat(MAT_PAINT);
            b.cyl(v3(s * ex, 4.18, ez - 2.35), v3(s * ex, 4.18, ez + 2.45), 0.48, 0.56, 10, hull_dark);
            b.mat(MAT_GUNMETAL);
            // Air intake scoop & rear exhaust pipe
            b.bx(v3(s * ex, 3.68, ez + 1.85), v3(0.56, 0.32, 0.92), gunmetal);
            b.cyl(v3(s * ex, 4.18, ez - 2.30), v3(s * ex, 4.18, ez - 2.75), 0.34, 0.30, 8, soot);
            // Propeller shaft stub
            b.cyl(v3(s * ex, 4.18, ez + 2.42), v3(s * ex, 4.18, ez + 2.72), 0.16, 0.12, 8, alloy);
        }
    }

    // -------------------------------------------------------------------------
    // Tall swept C-130 vertical stabilizer & horizontal tailplanes
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    b.bx_rot(v3(0.0, 6.85, -11.45), v3(0.46, 6.65, 3.85), Quat::from_rotation_x(-0.22), hull);
    b.bx_rot(v3(0.0, 5.12, -8.55), v3(0.38, 1.55, 3.25), Quat::from_rotation_x(-0.68), hull_dark);
    b.bx(v3(0.0, 4.35, -11.65), v3(13.20, 0.36, 2.85), hull);

    // -------------------------------------------------------------------------
    // Side landing gear sponsons & heavy multi-wheel gear (resting on y = 0)
    // -------------------------------------------------------------------------
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_PAINT);
        b.loft(
            &[
                rz(s * 2.15, 1.48, -3.95, 0.28, 0.34, belly),
                rz(s * 2.32, 1.48, -2.10, 0.68, 0.72, hull_dark).p(2.8),
                rz(s * 2.32, 1.48, 2.10, 0.68, 0.72, hull_dark).p(2.8),
                rz(s * 2.15, 1.48, 3.95, 0.28, 0.34, belly),
            ],
            10,
            true,
            true,
        );

        // Tandem heavy main tires inside each sponson (r = 0.62, resting on y = 0)
        for wz in [-1.15f32, 0.85f32] {
            b.mat(MAT_PLAIN);
            b.cyl(v3(s * 2.12, 0.62, wz), v3(s * 2.54, 0.62, wz), 0.62, 0.62, 12, tire);
            b.mat(MAT_GUNMETAL);
            b.cyl(v3(s * 2.10, 0.62, wz), v3(s * 2.56, 0.62, wz), 0.26, 0.26, 8, alloy);
        }
    }

    // Dual nose landing gear (r = 0.48, resting on y = 0)
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 1.52, 9.35), v3(0.0, 0.48, 9.40), 0.14, 0.12, 8, alloy);
    for dx in [-0.26f32, 0.26f32] {
        b.mat(MAT_PLAIN);
        b.cyl(v3(dx - 0.12, 0.48, 9.40), v3(dx + 0.12, 0.48, 9.40), 0.48, 0.48, 12, tire);
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(dx - 0.13, 0.48, 9.40), v3(dx + 0.13, 0.48, 9.40), 0.20, 0.20, 8, alloy);
    }

    // -------------------------------------------------------------------------
    // Left-side (-X) AC-130 gunship weapon blisters & barrels
    // -------------------------------------------------------------------------
    // Forward 25 mm GAU-12 Equalizer rotary cannon blister
    b.mat(MAT_PAINT);
    b.blob(v3(-1.98, 2.02, 2.80), v3(0.46, 0.42, 0.78), 2.2, Quat::IDENTITY, 10, hull_dark);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-2.12, 2.02, 2.80), v3(-2.90, 2.02, 2.80), 0.11, 0.085, 8, gunmetal);

    // Mid 40 mm Bofors autocannon blister & barrel
    b.mat(MAT_PAINT);
    b.blob(v3(-2.02, 1.98, -1.20), v3(0.52, 0.48, 0.88), 2.2, Quat::IDENTITY, 10, hull_dark);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-2.18, 1.98, -1.20), v3(-3.16, 1.98, -1.20), 0.13, 0.095, 8, gunmetal);

    // Aft 105 mm M102 howitzer armored blister & long thick barrel
    b.mat(MAT_PAINT);
    b.blob(v3(-2.08, 1.94, -5.20), v3(0.62, 0.56, 1.08), 2.2, Quat::IDENTITY, 10, hull_dark);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-2.22, 1.94, -5.20), v3(-3.55, 1.94, -5.20), 0.19, 0.14, 10, gunmetal);
    // 105 mm recoil collar
    b.cyl(v3(-2.45, 1.94, -5.20), v3(-2.72, 1.94, -5.20), 0.25, 0.25, 8, alloy);

    // -------------------------------------------------------------------------
    // Navigation, beacon, and wingtip lights
    // -------------------------------------------------------------------------
    b.mat(MAT_GLOW);
    b.bx(v3(-17.32, 4.58, 1.65), v3(0.16, 0.14, 0.26), [1.0, 0.08, 0.06]);
    b.bx(v3(17.32, 4.58, 1.65), v3(0.16, 0.14, 0.26), [0.10, 1.0, 0.26]);
    b.cyl(v3(0.0, 10.18, -11.95), v3(0.0, 10.42, -11.95), 0.14, 0.10, 6, [1.0, 0.16, 0.06]);

    b.finish()
}

/// Unmanned tactical MALE UAV (MQ-9 Reaper style, ~10.8 m long, 18.6 m wingspan)
/// with V-tail, long high-aspect wings, chin EO/IR sensor ball, and underwing missile pylons.
pub fn military_drone() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let hull = srgb(0.47, 0.49, 0.51);
    let hull_dark = mul_rgb(hull, 0.80);
    let metal = srgb(0.18, 0.20, 0.22);
    let soot = srgb(0.07, 0.07, 0.08);
    let alloy = srgb(0.54, 0.56, 0.58);
    let tire = srgb(0.08, 0.08, 0.09);
    let optic = srgb(0.08, 0.14, 0.18);

    // -------------------------------------------------------------------------
    // Slender fuselage loft with signature bulbous SATCOM nose dome
    // -------------------------------------------------------------------------
    b.loft(
        &[
            rz(0.0, 1.56, -5.20, 0.24, 0.24, metal),
            rz(0.0, 1.56, -3.55, 0.34, 0.34, hull).p(2.2),
            rz(0.0, 1.54, -1.25, 0.48, 0.46, hull).p(2.4),
            rz(0.0, 1.54, 1.25, 0.52, 0.48, hull).p(2.4),
            rz(0.0, 1.66, 3.15, 0.54, 0.52, hull).p(2.2),
            rz(0.0, 1.58, 4.65, 0.40, 0.38, hull_dark).p(2.0),
            rz(0.0, 1.48, 5.45, 0.14, 0.12, hull_dark),
        ],
        12,
        true,
        true,
    );

    // Dorsal air intake scoop ahead of aft pusher engine
    b.mat(MAT_GUNMETAL);
    b.bx_rot(v3(0.0, 2.02, -2.05), v3(0.48, 0.26, 1.48), Quat::from_rotation_x(-0.08), hull_dark);
    b.bx(v3(0.0, 2.00, -1.32), v3(0.40, 0.20, 0.08), soot);
    // Aft pusher exhaust ring
    b.cyl(v3(0.0, 1.56, -5.18), v3(0.0, 1.56, -5.36), 0.23, 0.20, 10, soot);

    // Chin EO/IR gimballed sensor ball turret
    b.cyl(v3(0.0, 1.18, 3.25), v3(0.0, 0.96, 3.25), 0.18, 0.16, 8, metal);
    b.blob(v3(0.0, 0.84, 3.25), v3(0.27, 0.25, 0.27), 2.0, Quat::IDENTITY, 10, metal);
    b.cyl(v3(-0.08, 0.84, 3.44), v3(-0.08, 0.84, 3.53), 0.09, 0.085, 8, optic);
    b.cyl(v3(0.10, 0.84, 3.44), v3(0.10, 0.84, 3.52), 0.06, 0.055, 8, optic);

    // -------------------------------------------------------------------------
    // High-aspect-ratio slender wings (18.6 m span)
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    b.bx(v3(0.0, 1.46, 0.15), v3(1.18, 0.20, 1.32), hull_dark);
    for s in [-1.0f32, 1.0] {
        let sweep = Quat::from_rotation_y(-s * 0.07);
        let dihedral = Quat::from_rotation_z(s * 0.04);
        let q = dihedral * sweep;
        // Inner wing
        b.bx_rot(v3(s * 2.85, 1.56, 0.02), v3(4.85, 0.16, 1.12), q, hull);
        // Outer slender wing
        b.bx_rot(v3(s * 7.25, 1.74, -0.32), v3(4.25, 0.11, 0.68), q, hull);
        // Wingtip cap
        b.bx_rot(v3(s * 9.32, 1.82, -0.46), v3(0.22, 0.09, 0.42), q, hull_dark);

        // Underwing weapon pylons + AGM-style missiles (inner & outer stations)
        for (px, pz) in [(2.40f32, 0.06f32), (4.20f32, -0.06f32)] {
            b.mat(MAT_GUNMETAL);
            b.bx(v3(s * px, 1.32, pz), v3(0.10, 0.34, 0.82), hull_dark);
            // Missile body
            b.cyl(v3(s * px, 1.12, pz - 0.78), v3(s * px, 1.12, pz + 0.74), 0.085, 0.085, 8, metal);
            // Seeker nose cone
            b.cyl(v3(s * px, 1.12, pz + 0.74), v3(s * px, 1.12, pz + 0.94), 0.085, 0.025, 8, optic);
            // Rear cruciform fins
            b.bx(v3(s * px, 1.12, pz - 0.66), v3(0.32, 0.03, 0.22), alloy);
            b.bx(v3(s * px, 1.12, pz - 0.66), v3(0.03, 0.32, 0.22), alloy);
        }
    }

    // -------------------------------------------------------------------------
    // Signature upturned V-tail + ventral guard fin
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        let q = Quat::from_rotation_z(s * 0.66) * Quat::from_rotation_x(-0.26);
        b.bx_rot(v3(s * 1.18, 2.52, -4.78), v3(2.85, 0.12, 0.92), q, hull);
    }
    // Downward ventral tail fin protecting the aft pusher prop
    b.bx_rot(v3(0.0, 0.92, -4.85), v3(0.10, 1.02, 0.72), Quat::from_rotation_x(0.24), hull_dark);

    // -------------------------------------------------------------------------
    // Slender tricycle landing gear (all tires resting on y = 0)
    // -------------------------------------------------------------------------
    // Nose gear (r = 0.20)
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 1.12, 4.15), v3(0.0, 0.20, 4.25), 0.04, 0.035, 6, alloy);
    b.mat(MAT_PLAIN);
    b.cyl(v3(-0.07, 0.20, 4.25), v3(0.07, 0.20, 4.25), 0.20, 0.20, 10, tire);

    // Main gear (r = 0.26)
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 0.42, 1.16, -0.55), v3(s * 1.32, 0.26, -0.60), 0.05, 0.042, 6, alloy);
        b.mat(MAT_PLAIN);
        b.cyl(v3(s * 1.24, 0.26, -0.60), v3(s * 1.40, 0.26, -0.60), 0.26, 0.26, 10, tire);
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 1.23, 0.26, -0.60), v3(s * 1.41, 0.26, -0.60), 0.11, 0.11, 6, alloy);
    }

    // Navigation strobes
    b.mat(MAT_GLOW);
    b.bx(v3(-9.40, 1.82, -0.32), v3(0.08, 0.06, 0.12), [1.0, 0.08, 0.06]);
    b.bx(v3(9.40, 1.82, -0.32), v3(0.08, 0.06, 0.12), [0.10, 1.0, 0.26]);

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
        assert!(tri_count < max_tris, "{name}: triangle count {tri_count} must be < {max_tris}");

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
    fn fixed_wing_and_uav_meshes_are_valid() {
        assert_valid_mesh("light_plane_2", &light_plane_2(), 3000);
        assert_valid_mesh("utility_plane_8", &utility_plane_8(), 3000);
        assert_valid_mesh("ac130_gunship", &ac130_gunship(), 4500);
        assert_valid_mesh("military_drone", &military_drone(), 3000);
        assert_valid_mesh("plane_propeller", &plane_propeller(), 800);
    }
}
