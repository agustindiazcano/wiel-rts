//! Rotary machine gun, plasma rifle and smart gun. Same axes as `weapons`: grip at the origin,
//! barrel along +Z.

use glam::Quat;

use super::weapons::*;
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const TAU: f32 = std::f32::consts::TAU;
/// Axis of the barrels of the rotary gun, over the grip.
pub const BARREL_AXIS: f32 = 0.030;

/// Rotary machine gun without its barrels, which spin (muzzle z = 0.86).
pub fn gatling() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, p) = (steel(), steel_dark(), poly());
    let y = BARREL_AXIS;
    let r = |z: f32, r: f32, c: Rgb| rz(0.0, y, z, r, r, c);
    // Motor and receiver, with cooling fins
    b.loft(&[r(-0.170, 0.034, sd), r(-0.160, 0.050, sd), r(-0.060, 0.054, s), r(0.060, 0.062, s), r(0.170, 0.066, s), r(0.200, 0.058, sd), r(0.205, 0.030, void())], 24, true, true);
    for k in 0..5 {
        let z = -0.140 + k as f32 * 0.018;
        b.cyl(v3(0.0, y, z), v3(0.0, y, z + 0.007), 0.0585, 0.0585, 24, sd);
    }
    b.rbox(v3(0.0, y + 0.062, 0.080), v3(0.030, 0.026, 0.200), 0.006, sd);
    // Feeder on the left, with the belt that comes out of the drum
    b.rbox(v3(0.072, y - 0.012, 0.090), v3(0.046, 0.060, 0.090), 0.008, sd);
    b.mat(MAT_PAINT);
    let olive = srgb(0.30, 0.33, 0.21);
    b.cyl(v3(0.050, -0.128, 0.020), v3(0.050, -0.128, 0.160), 0.074, 0.074, 26, olive);
    for z in [0.018f32, 0.150] {
        b.cyl(v3(0.050, -0.128, z), v3(0.050, -0.128, z + 0.012), 0.078, 0.078, 26, mul_rgb(olive, 0.7));
    }
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.050, -0.128, 0.160), v3(0.050, -0.128, 0.166), 0.022, 0.018, 14, sd);
    for k in 0..7 {
        let t = k as f32 / 6.0;
        let q = v3(0.098 + 0.020 * (t * 3.1).sin(), -0.070 + 0.070 * t, 0.066);
        b.cyl(q, q + v3(0.0, 0.0, 0.050), 0.0058, 0.0058, 7, srgb(0.72, 0.56, 0.28));
        b.cyl(q + v3(0.0, 0.0, 0.050), q + v3(0.0, 0.0, 0.066), 0.0038, 0.0010, 7, srgb(0.62, 0.36, 0.22));
    }
    trigger_guard(&mut b, -0.026, 0.006, 0.074, sd);
    grip(&mut b, -0.020, 0.110, 0.0165, 0.0250, p);
    // Carry handle over the receiver, where the left hand holds it
    b.mat(MAT_GUNMETAL);
    b.tube(&[v3(0.0, y + 0.058, 0.010), v3(0.0, y + 0.115, 0.030), v3(0.0, y + 0.122, 0.090), v3(0.0, y + 0.115, 0.150), v3(0.0, y + 0.058, 0.170)], 0.0095, 0.0095, 10, sd);
    b.mat(MAT_PLAIN);
    b.cyl(v3(0.0, y + 0.122, 0.050), v3(0.0, y + 0.122, 0.130), 0.0145, 0.0145, 12, p);
    b.loft(&[ry(0.0, -0.028, 0.250, 0.016, 0.020, p).p(2.6), ry(0.0, -0.070, 0.248, 0.016, 0.018, p).p(2.6), ry(0.0, -0.126, 0.241, 0.015, 0.017, p).p(2.6)], 12, true, true);
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, -0.024, 0.215), v3(0.026, 0.014, 0.090), 0.003, sd);
    b.finish()
}

/// Six barrels with their clamps, spinning around Z at `BARREL_AXIS`. The origin is on the axis.
pub fn gatling_barrels() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd) = (steel(), steel_dark());
    b.cyl(v3(0.0, 0.0, 0.195), v3(0.0, 0.0, 0.800), 0.012, 0.012, 10, sd);
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU;
        let c = v3(a.sin() * 0.036, a.cos() * 0.036, 0.0);
        b.cyl(c + v3(0.0, 0.0, 0.195), c + v3(0.0, 0.0, 0.858), 0.0112, 0.0100, 10, s);
        b.cyl(c + v3(0.0, 0.0, 0.858), c + v3(0.0, 0.0, 0.8595), 0.0062, 0.0062, 8, void());
    }
    for (z, w) in [(0.200f32, 0.022f32), (0.480, 0.016), (0.770, 0.026)] {
        b.cyl(v3(0.0, 0.0, z), v3(0.0, 0.0, z + w), 0.0525, 0.0525, 22, sd);
    }
    b.finish()
}

/// Plasma rifle: coils around a glowing tube (muzzle z = 0.70).
pub fn plasma() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (sd, p) = (steel_dark(), poly());
    let shell = srgb(0.62, 0.65, 0.68);
    let hot = [0.10, 0.75, 1.0];
    let y = 0.050;
    b.loft(
        &[rz(0.0, 0.040, -0.250, 0.018, 0.046, p).p(3.4), rz(0.0, 0.046, -0.200, 0.024, 0.052, shell).p(3.4), rz(0.0, 0.050, -0.040, 0.030, 0.050, shell).p(3.4), rz(0.0, 0.050, 0.150, 0.034, 0.052, shell).p(3.4), rz(0.0, 0.050, 0.200, 0.026, 0.040, sd).p(3.4)],
        18,
        true,
        true,
    );
    b.rbox(v3(0.0, 0.106, 0.040), v3(0.022, 0.016, 0.210), 0.004, sd);
    // Tube and coils
    b.mat(MAT_GLOW);
    b.cyl(v3(0.0, y, 0.190), v3(0.0, y, 0.640), 0.0145, 0.0145, 14, hot);
    for x in [-1.0f32, 1.0] {
        b.rbox(v3(x * 0.0335, 0.062, 0.070), v3(0.004, 0.010, 0.120), 0.001, hot);
    }
    b.mat(MAT_GUNMETAL);
    for k in 0..7 {
        let z = 0.225 + k as f32 * 0.058;
        b.cyl(v3(0.0, y, z), v3(0.0, y, z + 0.020), 0.0300 - 0.0012 * k as f32, 0.0300 - 0.0012 * k as f32, 18, if k % 2 == 0 { sd } else { srgb(0.46, 0.27, 0.13) });
    }
    for a in [0.6f32, 2.54, 4.71] {
        let c = v3(a.cos() * 0.030, y + a.sin() * 0.030, 0.0);
        b.cyl(c + v3(0.0, 0.0, 0.190), c + v3(0.0, 0.0, 0.650), 0.0052, 0.0052, 8, sd);
    }
    // Three prongs at the mouth
    for k in 0..3 {
        let q = Quat::from_rotation_z(k as f32 / 3.0 * TAU);
        b.rbox_rot(v3(0.0, y, 0.0) + q * v3(0.0, 0.026, 0.668), v3(0.014, 0.012, 0.062), q, 0.003, steel());
    }
    b.cyl(v3(0.0, y, 0.630), v3(0.0, y, 0.646), 0.0340, 0.0310, 18, sd);
    // Power cell under the receiver
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, -0.040, 0.112), v3(0.046, 0.094, 0.074), 0.010, mul_rgb(shell, 0.7));
    b.mat(MAT_GLOW);
    for k in 0..3 {
        b.rbox(v3(0.0, -0.066 + k as f32 * 0.024, 0.112), v3(0.0475, 0.008, 0.050), 0.001, hot);
    }
    b.mat(MAT_GUNMETAL);
    trigger_guard(&mut b, -0.002, 0.008, 0.070, sd);
    grip(&mut b, 0.004, 0.104, 0.0160, 0.0245, p);
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.020, 0.262), v3(0.036, 0.024, 0.120), 0.008, p);
    b.rbox(v3(0.0, 0.034, -0.258), v3(0.040, 0.112, 0.020), 0.007, srgb(0.10, 0.10, 0.10));
    red_dot(&mut b, 0.114, 0.060);
    b.finish()
}

/// Smart gun: a machine gun with a camera, a screen and the arm that steadies it (muzzle z = 0.80).
pub fn smart_gun() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, p) = (steel(), steel_dark(), poly());
    let y = 0.045;
    b.rbox(v3(0.0, 0.040, 0.040), v3(0.062, 0.084, 0.340), 0.009, s);
    b.rbox(v3(0.0, 0.092, 0.050), v3(0.046, 0.026, 0.240), 0.006, sd);
    b.mat(MAT_PAINT);
    let olive = srgb(0.33, 0.36, 0.27);
    b.loft(&[rz(0.0, 0.030, 0.205, 0.038, 0.042, olive).p(3.4), rz(0.0, 0.032, 0.240, 0.042, 0.046, olive).p(3.4), rz(0.0, 0.038, 0.440, 0.034, 0.036, olive).p(3.4), rz(0.0, 0.042, 0.460, 0.024, 0.026, sd).p(3.4)], 18, true, true);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, y, 0.440), v3(0.0, y, 0.740), 0.0150, 0.0140, 16, sd);
    for k in 0..6 {
        let z = 0.480 + k as f32 * 0.036;
        b.cyl(v3(0.0, y, z), v3(0.0, y, z + 0.010), 0.0205, 0.0205, 16, s);
    }
    b.loft(&[rz(0.0, y, 0.725, 0.016, 0.016, sd), rz(0.0, y, 0.732, 0.023, 0.023, sd), rz(0.0, y, 0.794, 0.021, 0.021, sd)], 16, true, false);
    bore(&mut b, y, 0.800, 0.0210, 0.0066, sd);
    // Camera on the right side, with its red eye
    b.rbox(v3(-0.054, 0.070, 0.150), v3(0.046, 0.056, 0.150), 0.008, sd);
    b.cyl(v3(-0.054, 0.072, 0.222), v3(-0.054, 0.072, 0.242), 0.020, 0.022, 18, s);
    b.mat(MAT_GLOW);
    b.cyl(v3(-0.054, 0.072, 0.242), v3(-0.054, 0.072, 0.2435), 0.0145, 0.0145, 16, [1.0, 0.06, 0.03]);
    // Screen that faces the shooter
    b.rbox_rot(v3(0.0, 0.142, -0.060), v3(0.066, 0.044, 0.003), Quat::from_rotation_x(-0.25), 0.001, [0.55, 0.05, 0.03]);
    b.mat(MAT_PLAIN);
    b.rbox_rot(v3(0.0, 0.141, -0.054), v3(0.078, 0.056, 0.010), Quat::from_rotation_x(-0.25), 0.003, p);
    b.rbox(v3(0.0, 0.112, -0.046), v3(0.020, 0.028, 0.016), 0.003, p);
    // Drum
    b.mat(MAT_PAINT);
    b.cyl(v3(0.026, -0.064, 0.062), v3(0.026, -0.064, 0.160), 0.062, 0.062, 24, olive);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.026, -0.064, 0.160), v3(0.026, -0.064, 0.166), 0.020, 0.016, 12, sd);
    // Padded arm that goes back to the harness
    b.tube(&[v3(-0.030, 0.010, -0.110), v3(-0.052, -0.030, -0.170), v3(-0.044, -0.050, -0.240)], 0.0110, 0.0100, 10, s);
    b.blob(v3(-0.052, -0.030, -0.170), v3(0.019, 0.019, 0.019), 2.0, Quat::IDENTITY, 14, sd);
    trigger_guard(&mut b, -0.004, 0.006, 0.050, sd);
    grip(&mut b, 0.000, 0.106, 0.0165, 0.0250, p);
    b.mat(MAT_PLAIN);
    b.loft(&[ry(0.0, -0.006, 0.300, 0.016, 0.020, p).p(2.6), ry(0.0, -0.050, 0.297, 0.016, 0.018, p).p(2.6), ry(0.0, -0.104, 0.290, 0.015, 0.017, p).p(2.6)], 12, true, true);
    b.finish()
}

/// Warhammer 40k-inspired heavy thermal fusion Melta Gun: cowled armored body, underslung
/// promethium/pyrum fuel canister, slotted perforated barrel shroud over glowing fusion coils,
/// and flared wide thermal diffuser muzzle (muzzle z = 0.72, y = 0.052).
pub fn melta_gun() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, sb, p) = (steel(), steel_dark(), steel_bright(), poly());
    let brass = srgb(0.74, 0.56, 0.24);
    let casing = srgb(0.26, 0.22, 0.20);
    let crimson = srgb(0.58, 0.14, 0.10);
    let hazard = srgb(0.84, 0.64, 0.16);
    let core_glow = [1.0, 0.52, 0.10];
    let core_hot = [1.0, 0.82, 0.32];
    let y = 0.052;

    // Chunky armored cowled receiver with chamfered imperial silhouette
    b.mat(MAT_PAINT);
    b.loft(
        &[
            rz(0.0, 0.048, -0.110, 0.030, 0.048, casing).p(4.0),
            rz(0.0, 0.052, -0.070, 0.042, 0.058, casing).p(4.0),
            rz(0.0, 0.054, 0.210, 0.046, 0.060, casing).p(4.0),
            rz(0.0, 0.052, 0.255, 0.038, 0.048, sd).p(4.0),
        ],
        16,
        true,
        true,
    );
    // Side crimson armor plates & brass rivets
    for side in [-1.0f32, 1.0] {
        b.rbox(v3(side * 0.045, 0.056, 0.070), v3(0.008, 0.064, 0.220), 0.003, crimson);
        b.mat(MAT_GUNMETAL);
        for k in 0..4 {
            b.cyl(
                v3(side * 0.048, 0.080, -0.015 + k as f32 * 0.058),
                v3(side * 0.051, 0.080, -0.015 + k as f32 * 0.058),
                0.0042,
                0.0042,
                8,
                brass,
            );
        }
        b.mat(MAT_PAINT);
    }

    // Top carry handle / ribbed iron sight rail
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.118, 0.070), v3(0.032, 0.016, 0.250), 0.004, sd);
    b.rbox(v3(0.0, 0.136, -0.045), v3(0.024, 0.024, 0.022), 0.003, s);
    b.rbox(v3(0.0, 0.138, 0.185), v3(0.020, 0.026, 0.020), 0.003, s);
    b.cyl(v3(0.0, 0.145, -0.045), v3(0.0, 0.145, 0.185), 0.006, 0.006, 8, sd);

    // Glowing inner sub-atomic fusion chamber & coils (visible through shroud vents!)
    b.mat(MAT_GLOW);
    b.cyl(v3(0.0, y, 0.240), v3(0.0, y, 0.650), 0.022, 0.020, 14, core_glow);
    for k in 0..5 {
        let z = 0.285 + k as f32 * 0.072;
        b.cyl(v3(0.0, y, z), v3(0.0, y, z + 0.026), 0.0285, 0.0285, 16, core_hot);
    }
    // Side status glow strips on receiver
    for side in [-1.0f32, 1.0] {
        b.rbox(v3(side * 0.0495, 0.044, 0.115), v3(0.003, 0.012, 0.088), 0.001, core_hot);
    }

    // Iconic perforated slotted cylindrical thermal barrel shroud around the glowing core
    b.mat(MAT_GUNMETAL);
    for k in 0..6 {
        let z = 0.252 + k as f32 * 0.072;
        b.cyl(v3(0.0, y, z), v3(0.0, y, z + 0.022), 0.0365, 0.0365, 18, if k % 2 == 0 { sd } else { s });
    }
    // 4 heavy longitudinal structural ribs spanning the shroud
    for k in 0..4 {
        let a = (k as f32 + 0.5) * std::f32::consts::FRAC_PI_2;
        let c = v3(a.cos() * 0.034, y + a.sin() * 0.034, 0.0);
        b.cyl(c + v3(0.0, 0.0, 0.250), c + v3(0.0, 0.0, 0.640), 0.0068, 0.0068, 8, sd);
    }
    // Twin brass heat-exchange coolant pipes flanking the barrel
    for side in [-1.0f32, 1.0] {
        b.tube(
            &[
                v3(side * 0.040, y - 0.018, 0.175),
                v3(side * 0.046, y - 0.016, 0.260),
                v3(side * 0.044, y - 0.014, 0.580),
                v3(side * 0.034, y - 0.006, 0.635),
            ],
            0.0062,
            0.0056,
            8,
            brass,
        );
    }

    // Wide flared thermal diffuser muzzle nozzle (muzzle ends at z = 0.72)
    b.loft(
        &[
            rz(0.0, y, 0.625, 0.036, 0.036, sd),
            rz(0.0, y, 0.650, 0.032, 0.032, s),
            rz(0.0, y, 0.695, 0.043, 0.043, brass),
            rz(0.0, y, 0.720, 0.046, 0.046, sd),
            rz(0.0, y, 0.720, 0.033, 0.033, sb),
            rz(0.0, y, 0.675, 0.024, 0.024, void()),
        ],
        20,
        true,
        false,
    );
    // Glowing incandescent inner bore core right inside the diffuser
    b.mat(MAT_GLOW);
    b.cyl(v3(0.0, y, 0.675), v3(0.0, y, 0.706), 0.023, 0.019, 14, core_hot);

    // Underslung cylindrical promethium/pyrum fuel canister with hazard stripe & brass collars
    b.mat(MAT_PAINT);
    b.loft(
        &[
            rz(0.0, -0.056, 0.110, 0.014, 0.014, brass),
            rz(0.0, -0.056, 0.124, 0.036, 0.036, crimson),
            rz(0.0, -0.056, 0.145, 0.044, 0.044, crimson),
            rz(0.0, -0.056, 0.305, 0.044, 0.044, crimson),
            rz(0.0, -0.056, 0.326, 0.036, 0.036, crimson),
            rz(0.0, -0.056, 0.338, 0.014, 0.014, brass),
        ],
        20,
        true,
        true,
    );
    b.cyl(v3(0.0, -0.056, 0.205), v3(0.0, -0.056, 0.242), 0.0452, 0.0452, 20, hazard);
    b.mat(MAT_GUNMETAL);
    for z in [0.156f32, 0.282] {
        b.cyl(v3(0.0, -0.056, z), v3(0.0, -0.056, z + 0.012), 0.0468, 0.0468, 20, brass);
    }
    // Feed hose from canister into fusion chamber
    b.tube(
        &[
            v3(0.0, -0.056, 0.338),
            v3(0.0, -0.048, 0.362),
            v3(0.0, -0.008, 0.355),
            v3(0.0, 0.022, 0.310),
        ],
        0.0085,
        0.0075,
        10,
        brass,
    );

    // Trigger guard, ergonomic grip, heavy stock, and front handguard rest
    trigger_guard(&mut b, -0.004, 0.008, 0.074, sd);
    grip(&mut b, 0.004, 0.106, 0.0165, 0.0250, p);
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, -0.008, 0.270), v3(0.046, 0.026, 0.115), 0.008, p);
    b.loft(
        &[
            rz(0.0, 0.038, -0.108, 0.024, 0.038, p).p(3.4),
            rz(0.0, 0.030, -0.190, 0.022, 0.044, p).p(3.4),
            rz(0.0, 0.018, -0.275, 0.022, 0.062, p).p(3.4),
        ],
        14,
        true,
        true,
    );
    b.rbox(v3(0.0, 0.018, -0.284), v3(0.044, 0.128, 0.020), 0.007, srgb(0.10, 0.10, 0.10));
    b.finish()
}
