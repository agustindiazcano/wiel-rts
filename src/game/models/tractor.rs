//! Utility agricultural tractor: high-torque chassis, rear/front deep-lug wheels,
//! vertical exhaust stack, open ROPS canopy, and rear three-point tow hitch.
//! Forward is +Z, up is +Y. The assembled tractor stands on its wheels at y = 0.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Outer radius of the large rear agricultural drive tires (meters).
pub const TRACTOR_REAR_RADIUS: f32 = 0.78;
/// Outer radius of the smaller steered front tires (meters).
pub const TRACTOR_FRONT_RADIUS: f32 = 0.44;
/// Width of each rear tire (meters).
pub const TRACTOR_REAR_WIDTH: f32 = 0.42;
/// Width of each front tire (meters).
pub const TRACTOR_FRONT_WIDTH: f32 = 0.26;

/// Rear-left wheel hub position in tractor local space.
pub const TRACTOR_REAR_WHEEL_L: Vec3 = Vec3::new(-0.92, TRACTOR_REAR_RADIUS, -0.82);
/// Rear-right wheel hub position in tractor local space.
pub const TRACTOR_REAR_WHEEL_R: Vec3 = Vec3::new(0.92, TRACTOR_REAR_RADIUS, -0.82);
/// Front-left wheel hub position in tractor local space.
pub const TRACTOR_FRONT_WHEEL_L: Vec3 = Vec3::new(-0.80, TRACTOR_FRONT_RADIUS, 1.38);
/// Front-right wheel hub position in tractor local space.
pub const TRACTOR_FRONT_WHEEL_R: Vec3 = Vec3::new(0.80, TRACTOR_FRONT_RADIUS, 1.38);

/// Drivetrain and off-road traction parameters for the utility tractor.
/// Emphasizes high low-end torque, mud/dirt grip, hill climbing, and towing capacity.
#[derive(Copy, Clone, Debug)]
pub struct TractorDriveSpec {
    /// Low-end wheel torque multiplier relative to a baseline road utility vehicle.
    pub low_end_torque_mult: f32,
    /// Traction multiplier on mud, dirt, and soft soil.
    pub mud_traction_mult: f32,
    /// Grade-climbing torque/traction boost factor for steep hills.
    pub hill_climb_factor: f32,
    /// Maximum rated towing mass in kilograms.
    pub tow_mass_kg: f32,
    /// Governed top forward speed in m/s (~34 km/h).
    pub max_speed_mps: f32,
    /// Governed top reverse speed in m/s.
    pub max_reverse_mps: f32,
    /// Whether low-range differential lock is fitted for muddy or steep ground.
    pub diff_lock_low_range: bool,
}

/// Default drivetrain specification for the utility tractor.
pub const TRACTOR_DRIVE: TractorDriveSpec = TractorDriveSpec {
    low_end_torque_mult: 2.35,
    mud_traction_mult: 1.45,
    hill_climb_factor: 1.60,
    tow_mass_kg: 5500.0,
    max_speed_mps: 9.5,
    max_reverse_mps: 4.0,
    diff_lock_low_range: true,
};

/// Tractor hull mesh without wheels: narrow louvered engine hood, front grille,
/// vertical exhaust stack with rain cap, open ROPS roll-bar cab with roof canopy,
/// high-back driver seat, fender rider step, headlights, and rear three-point tow hitch.
pub fn tractor_hull() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let body_red = srgb(0.72, 0.14, 0.11);
    let body_dark = mul_rgb(body_red, 0.72);
    let stripe_cream = srgb(0.88, 0.84, 0.74);
    let cast_iron = srgb(0.14, 0.15, 0.16);
    let gunmetal = srgb(0.22, 0.23, 0.25);
    let exhaust_steel = srgb(0.18, 0.17, 0.16);
    let seat_vinyl = srgb(0.08, 0.08, 0.09);
    let floor_dark = srgb(0.11, 0.11, 0.12);
    let headlight = srgb(0.98, 0.94, 0.76);
    let amber = srgb(0.95, 0.62, 0.12);
    let taillight = srgb(0.92, 0.12, 0.10);

    // -------------------------------------------------------------------------
    // Cast-iron chassis, engine block, transmission tunnel, and axles
    // -------------------------------------------------------------------------
    b.mat(MAT_GUNMETAL);
    // Lower main frame rail / crankcase & transmission tunnel
    b.bx(v3(0.0, 0.78, 0.24), v3(0.54, 0.42, 2.52), cast_iron);
    // Engine oil pan sump
    b.bx(v3(0.0, 0.56, 0.82), v3(0.42, 0.18, 0.96), cast_iron);
    // Rear differential housing / final drive casing
    b.bx(v3(0.0, 0.82, -0.82), v3(0.68, 0.52, 0.68), cast_iron);
    // Rear axle tubes out to inner wheel mounts
    b.cyl(v3(-0.74, TRACTOR_REAR_RADIUS, -0.82), v3(0.74, TRACTOR_REAR_RADIUS, -0.82), 0.11, 0.11, 8, cast_iron);
    // Front pivoted axle beam & kingpin knuckles
    b.bx(v3(0.0, TRACTOR_FRONT_RADIUS + 0.06, 1.38), v3(1.34, 0.10, 0.14), cast_iron);
    for s in [-1.0f32, 1.0] {
        b.cyl(
            v3(s * 0.64, TRACTOR_FRONT_RADIUS - 0.02, 1.38),
            v3(s * 0.64, TRACTOR_FRONT_RADIUS + 0.20, 1.38),
            0.05,
            0.045,
            6,
            gunmetal,
        );
    }
    // Front ballast weight bracket & cast bumper block
    b.bx(v3(0.0, 0.68, 1.66), v3(0.62, 0.16, 0.26), cast_iron);
    for k in -2i32..=2 {
        b.bx(v3(k as f32 * 0.11, 0.68, 1.80), v3(0.085, 0.28, 0.14), gunmetal);
    }

    // -------------------------------------------------------------------------
    // Long narrow engine hood, side louvers, and front radiator grille
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    // Main hood body
    b.bx(v3(0.0, 1.24, 0.82), v3(0.68, 0.52, 1.56), body_red);
    // Crowned top hood cap
    b.bx(v3(0.0, 1.53, 0.80), v3(0.58, 0.09, 1.52), mul_rgb(body_red, 1.08));
    // Slight front nose cowl
    b.bx(v3(0.0, 1.22, 1.61), v3(0.62, 0.50, 0.10), body_dark);
    // Accent side trim stripes
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.345, 1.36, 0.80), v3(0.02, 0.06, 1.46), stripe_cream);
    }

    // Side cooling louvers
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        for z in [0.46f32, 0.62, 0.78, 0.94, 1.10, 1.26] {
            b.bx(v3(s * 0.346, 1.18, z), v3(0.02, 0.24, 0.055), cast_iron);
        }
    }
    // Front radiator grille frame & horizontal slats
    b.bx(v3(0.0, 1.22, 1.665), v3(0.50, 0.42, 0.03), cast_iron);
    for y in [1.07f32, 1.14, 1.21, 1.28, 1.35] {
        b.bx(v3(0.0, y, 1.682), v3(0.44, 0.026, 0.02), gunmetal);
    }

    // Headlights mounted beside the front grille
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.34, 1.18, 1.56), v3(s * 0.46, 1.18, 1.56), 0.022, 0.022, 6, cast_iron);
        b.cyl(v3(s * 0.46, 1.18, 1.50), v3(s * 0.46, 1.18, 1.63), 0.075, 0.082, 8, gunmetal);
    }
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.46, 1.18, 1.628), v3(s * 0.46, 1.18, 1.642), 0.068, 0.062, 8, headlight);
    }

    // -------------------------------------------------------------------------
    // Vertical exhaust stack with muffler sleeve and hinged rain cap
    // -------------------------------------------------------------------------
    b.mat(MAT_GUNMETAL);
    // Manifold elbow emerging from right side of hood
    b.cyl(v3(0.28, 1.28, 0.96), v3(0.44, 1.36, 0.96), 0.042, 0.040, 6, exhaust_steel);
    // Vertical riser pipe
    b.cyl(v3(0.44, 1.34, 0.96), v3(0.44, 2.40, 0.96), 0.040, 0.038, 8, exhaust_steel);
    // Muffler drum sleeve
    b.cyl(v3(0.44, 1.66, 0.96), v3(0.44, 2.12, 0.96), 0.078, 0.078, 8, cast_iron);
    // Slightly tilted rain flapper cap at top of stack
    b.bx_rot(
        v3(0.44, 2.42, 0.95),
        v3(0.11, 0.018, 0.12),
        Quat::from_rotation_x(-0.32),
        gunmetal,
    );

    // -------------------------------------------------------------------------
    // Operator deck, rear curved fenders, and left-side rider/boarding step
    // -------------------------------------------------------------------------
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 0.94, -0.26), v3(1.16, 0.07, 0.94), floor_dark);
    // Left boarding step ladder
    b.mat(MAT_GUNMETAL);
    for z in [-0.18f32, -0.44] {
        b.bx(v3(-0.60, 0.72, z), v3(0.04, 0.44, 0.04), cast_iron);
    }
    b.bx(v3(-0.64, 0.56, -0.31), v3(0.18, 0.04, 0.34), gunmetal);
    b.bx(v3(-0.62, 0.76, -0.31), v3(0.16, 0.04, 0.34), gunmetal);

    // Heavy flat-top curved rear fenders over the large drive wheels
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        // Horizontal top plate
        b.bx(v3(s * 0.88, 1.62, -0.82), v3(0.46, 0.08, 0.86), body_red);
        // Sloped front apron
        b.bx_rot(
            v3(s * 0.88, 1.40, -0.24),
            v3(0.46, 0.07, 0.56),
            Quat::from_rotation_x(0.82),
            body_red,
        );
        // Sloped rear apron
        b.bx_rot(
            v3(s * 0.88, 1.40, -1.40),
            v3(0.46, 0.07, 0.56),
            Quat::from_rotation_x(-0.82),
            body_red,
        );
        // Inner splash guard wall
        b.bx(v3(s * 0.66, 1.32, -0.82), v3(0.05, 0.58, 0.88), body_dark);
    }
    // Left rear rider grab rail / fender step bar
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-0.78, 1.66, -0.58), v3(-0.78, 1.78, -0.58), 0.02, 0.02, 6, gunmetal);
    b.cyl(v3(-0.78, 1.66, -1.04), v3(-0.78, 1.78, -1.04), 0.02, 0.02, 6, gunmetal);
    b.cyl(v3(-0.78, 1.78, -0.58), v3(-0.78, 1.78, -1.04), 0.02, 0.02, 6, gunmetal);

    // -------------------------------------------------------------------------
    // Dashboard cowl, steering column, wheel, control levers, and driver seat
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    b.bx(v3(0.0, 1.30, 0.04), v3(0.64, 0.44, 0.24), body_dark);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 1.42, -0.02), v3(0.0, 1.68, -0.34), 0.032, 0.028, 6, cast_iron);
    // Steering wheel rim built as a 10-segment polygon ring
    let wheel_center = v3(0.0, 1.69, -0.35);
    let wheel_tilt = Quat::from_rotation_x(-0.68);
    let rim_r = 0.20f32;
    let segs = 10usize;
    for k in 0..segs {
        let a0 = k as f32 * (TAU / segs as f32);
        let a1 = (k + 1) as f32 * (TAU / segs as f32);
        let p0 = wheel_center + wheel_tilt * v3(a0.cos() * rim_r, 0.0, a0.sin() * rim_r);
        let p1 = wheel_center + wheel_tilt * v3(a1.cos() * rim_r, 0.0, a1.sin() * rim_r);
        b.cyl(p0, p1, 0.018, 0.018, 5, seat_vinyl);
    }
    // 3 steering spokes
    for k in 0..3 {
        let a = k as f32 * (TAU / 3.0);
        let p = wheel_center + wheel_tilt * v3(a.cos() * rim_r, 0.0, a.sin() * rim_r);
        b.cyl(wheel_center, p, 0.014, 0.014, 5, cast_iron);
    }
    // Gear shift & hydraulic levers on right side of operator platform
    b.cyl(v3(0.32, 0.96, -0.18), v3(0.36, 1.38, -0.24), 0.014, 0.014, 5, cast_iron);
    b.cyl(v3(0.42, 0.96, -0.46), v3(0.44, 1.32, -0.40), 0.014, 0.014, 5, cast_iron);

    // High-back driver seat on suspension pedestal
    b.bx(v3(0.0, 1.09, -0.78), v3(0.24, 0.22, 0.24), cast_iron);
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 1.24, -0.74), v3(0.48, 0.11, 0.46), seat_vinyl);
    b.bx_rot(
        v3(0.0, 1.54, -0.94),
        v3(0.46, 0.52, 0.10),
        Quat::from_rotation_x(-0.14),
        seat_vinyl,
    );
    // Armrests
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.27, 1.44, -0.78), v3(0.07, 0.05, 0.30), seat_vinyl);
    }

    // -------------------------------------------------------------------------
    // Open ROPS roll-bar cab frame and protective roof canopy
    // -------------------------------------------------------------------------
    b.mat(MAT_GUNMETAL);
    // Rear heavy ROPS posts
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.64, 1.88, -1.16), v3(0.08, 1.34, 0.08), cast_iron);
        // Forward ROPS posts rising from fender front/deck edge
        b.bx(v3(s * 0.64, 1.90, -0.02), v3(0.065, 1.30, 0.065), cast_iron);
        // Upper side rails
        b.bx(v3(s * 0.64, 2.53, -0.59), v3(0.07, 0.07, 1.22), cast_iron);
    }
    // Front and rear upper cross-bars
    b.bx(v3(0.0, 2.53, -0.02), v3(1.36, 0.07, 0.07), cast_iron);
    b.bx(v3(0.0, 2.53, -1.16), v3(1.36, 0.08, 0.08), cast_iron);
    // Mid-height rear cross-brace behind driver seat
    b.bx(v3(0.0, 1.86, -1.16), v3(1.26, 0.06, 0.06), cast_iron);

    // Painted roof canopy panel
    b.mat(MAT_PAINT);
    b.bx(v3(0.0, 2.60, -0.59), v3(1.48, 0.09, 1.34), body_red);
    b.bx(v3(0.0, 2.65, -0.59), v3(1.30, 0.04, 1.16), stripe_cream);

    // Roof hazard/work lights & rear fender taillights
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.58, 2.56, 0.09), v3(0.11, 0.07, 0.04), amber);
        b.bx(v3(s * 0.90, 1.50, -1.60), v3(0.12, 0.07, 0.04), taillight);
    }

    // -------------------------------------------------------------------------
    // Rear three-point tow hitch, drawbar, and PTO shaft housing
    // -------------------------------------------------------------------------
    b.mat(MAT_GUNMETAL);
    // PTO stub shield on rear differential face
    b.cyl(v3(0.0, 0.80, -1.16), v3(0.0, 0.80, -1.32), 0.075, 0.065, 8, gunmetal);
    // Lower heavy tow drawbar + clevis jaw
    b.bx(v3(0.0, 0.56, -1.42), v3(0.14, 0.06, 0.62), cast_iron);
    b.bx(v3(0.0, 0.61, -1.70), v3(0.16, 0.04, 0.14), gunmetal);
    b.bx(v3(0.0, 0.51, -1.70), v3(0.16, 0.04, 0.14), gunmetal);
    b.cyl(v3(0.0, 0.48, -1.72), v3(0.0, 0.65, -1.72), 0.022, 0.022, 6, gunmetal);
    // Three-point hitch lower lift arms, vertical lift rods, and top link
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.34, 0.68, -1.14), v3(s * 0.42, 0.64, -1.66), 0.032, 0.028, 6, gunmetal);
        b.cyl(v3(s * 0.34, 1.02, -1.12), v3(s * 0.39, 0.66, -1.44), 0.022, 0.022, 6, cast_iron);
    }
    b.cyl(v3(0.0, 1.08, -1.14), v3(0.0, 1.04, -1.62), 0.028, 0.026, 6, gunmetal);

    b.finish()
}

/// Large deep-lug agricultural rear drive tire and painted steel rim centered at origin.
/// Axle runs along the X axis.
pub fn tractor_rear_wheel() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let rubber = srgb(0.045, 0.045, 0.048);
    let rubber_lug = srgb(0.055, 0.055, 0.058);
    let rim_yellow = srgb(0.86, 0.68, 0.14);
    let hub_dark = srgb(0.16, 0.16, 0.18);

    let r = TRACTOR_REAR_RADIUS;
    let lug_h = 0.055f32;
    let core_r = r - lug_h * 0.65;
    let half_w = TRACTOR_REAR_WIDTH * 0.5;

    // Tire carcass
    b.cyl(v3(-half_w, 0.0, 0.0), v3(half_w, 0.0, 0.0), core_r, core_r, 18, rubber);
    // Sidewall cheek rings
    b.cyl(v3(-half_w * 0.92, 0.0, 0.0), v3(-half_w, 0.0, 0.0), r * 0.78, core_r * 0.94, 18, rubber);
    b.cyl(v3(half_w * 0.92, 0.0, 0.0), v3(half_w, 0.0, 0.0), r * 0.78, core_r * 0.94, 18, rubber);

    // 14 pairs of angled deep agricultural chevron lugs
    let lug_pairs = 14usize;
    for k in 0..lug_pairs {
        let a = k as f32 * (TAU / lug_pairs as f32);
        let dir = v3(0.0, a.sin(), a.cos());
        let pos = dir * (core_r + lug_h * 0.25);
        for s in [-1.0f32, 1.0] {
            let lug_pos = pos + v3(s * (half_w * 0.44), 0.0, 0.0);
            let rot = Quat::from_rotation_x(FRAC_PI_2 - a) * Quat::from_rotation_y(s * 0.42);
            b.bx_rot(lug_pos, v3(half_w * 0.78, lug_h, 0.068), rot, rubber_lug);
        }
    }

    // Yellow painted steel rim dish and hub
    b.mat(MAT_PAINT);
    let rim_r = r * 0.54;
    b.cyl(v3(-half_w * 0.80, 0.0, 0.0), v3(half_w * 0.80, 0.0, 0.0), rim_r, rim_r, 16, rim_yellow);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-half_w * 0.94, 0.0, 0.0), v3(half_w * 0.94, 0.0, 0.0), r * 0.16, r * 0.16, 10, hub_dark);
    // Lug bolts on both faces
    for s in [-1.0f32, 1.0] {
        for k in 0..6 {
            let a = k as f32 * (TAU / 6.0);
            let p = v3(s * (half_w * 0.84), a.sin() * rim_r * 0.52, a.cos() * rim_r * 0.52);
            b.bx(p, v3(0.04, 0.045, 0.045), hub_dark);
        }
    }

    b.finish()
}

/// Smaller steered front tire and painted steel rim centered at origin.
/// Axle runs along the X axis.
pub fn tractor_front_wheel() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let rubber = srgb(0.045, 0.045, 0.048);
    let rubber_lug = srgb(0.058, 0.058, 0.062);
    let rim_yellow = srgb(0.86, 0.68, 0.14);
    let hub_dark = srgb(0.16, 0.16, 0.18);

    let r = TRACTOR_FRONT_RADIUS;
    let lug_h = 0.032f32;
    let core_r = r - lug_h * 0.6;
    let half_w = TRACTOR_FRONT_WIDTH * 0.5;

    // Tire carcass
    b.cyl(v3(-half_w, 0.0, 0.0), v3(half_w, 0.0, 0.0), core_r, core_r, 16, rubber);

    // 12 outer tread lugs around the front tire
    let lugs = 12usize;
    for k in 0..lugs {
        let a = k as f32 * (TAU / lugs as f32);
        let dir = v3(0.0, a.sin(), a.cos());
        let pos = dir * (core_r + lug_h * 0.2);
        let rot = Quat::from_rotation_x(FRAC_PI_2 - a);
        b.bx_rot(pos, v3(TRACTOR_FRONT_WIDTH * 0.88, lug_h, 0.055), rot, rubber_lug);
    }

    // Yellow painted steel rim dish and hub
    b.mat(MAT_PAINT);
    let rim_r = r * 0.56;
    b.cyl(v3(-half_w * 0.82, 0.0, 0.0), v3(half_w * 0.82, 0.0, 0.0), rim_r, rim_r, 14, rim_yellow);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-half_w * 0.96, 0.0, 0.0), v3(half_w * 0.96, 0.0, 0.0), r * 0.18, r * 0.18, 8, hub_dark);
    for s in [-1.0f32, 1.0] {
        for k in 0..5 {
            let a = k as f32 * (TAU / 5.0);
            let p = v3(s * (half_w * 0.86), a.sin() * rim_r * 0.54, a.cos() * rim_r * 0.54);
            b.bx(p, v3(0.032, 0.036, 0.036), hub_dark);
        }
    }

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
        assert!(
            tri_count < max_tris,
            "{name}: triangle count {tri_count} must be < {max_tris}"
        );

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
    fn tractor_meshes_are_valid() {
        assert_valid_mesh("tractor_hull", &tractor_hull(), 3000);
        assert_valid_mesh("tractor_rear_wheel", &tractor_rear_wheel(), 1200);
        assert_valid_mesh("tractor_front_wheel", &tractor_front_wheel(), 1200);
    }

    #[test]
    fn tractor_drive_spec_has_expected_values() {
        assert!((TRACTOR_DRIVE.mud_traction_mult - 1.45).abs() < 1e-6);
        assert!((TRACTOR_DRIVE.tow_mass_kg - 5500.0).abs() < 1e-6);
        assert!(TRACTOR_DRIVE.low_end_torque_mult > 1.5);
        assert!(TRACTOR_DRIVE.hill_climb_factor > 1.0);
    }
}
