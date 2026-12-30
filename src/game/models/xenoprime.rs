//! XENOMORPH PRIME: alien homeworld terrain and classic biomechanical Xenomorph models
//! (Drone, ridged Warrior, towering four-armed Queen, Ovomorph egg, and Facehugger).
//!
//! Creature part IDs match `shaders/anim_xeno.wgsl`:
//! - 0 torso, 1 head, 2/3 primary arms, 4/5 legs, 6 tail root, 7 tail tip
//! - 10/11 secondary inner chest arms (used by the Xenomorph Queen; animated by `anim_xeno.wgsl`)
//! Pivots: hip (0,0.76,0), neck (0,1.44,0.02), shoulders (+-0.30,1.32,0.04),
//! hips (+-0.16,0.76,-0.02), tail root (0,0.78,-0.18), mid (0,0.86,-1.15),
//! inner arms (+-0.115,1.12,0.06).

use std::f32::consts::TAU;

use glam::{Mat4, Quat, Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

/// Forward landing pad center on Xenomorph Prime (flat basalt plateau south of the colony).
pub const LZ_PAD: Vec2 = Vec2::new(0.0, -34.0);
/// Hadley's Hope-style Colony Operations Hall center ("The Marines Make Entry").
pub const COLONY_HALL: Vec2 = Vec2::new(0.0, 6.0);
/// Colossal hive citadel focal center to the north (+Z), encroaching on the colony rear.
pub const HIVE_CENTER: Vec2 = Vec2::new(0.0, 56.0);
pub const MAX_HEIGHT: f32 = 16.5;

/// Ground elevation of Xenomorph Prime: flat LZ & Colony Operations compound ringed by volcanic-chitin ridges.
pub fn height(x: f32, z: f32) -> f32 {
    // Keep the LZ, courtyard, and Colony Operations Complex completely level at y = 0.0.
    let compound = (x.abs() - 34.0).max((z + 8.0).abs() - 36.0);
    if compound <= 0.0 {
        return 0.0;
    }
    let flat_compound = smooth(0.0, 16.0, compound);

    // Subtle undulating volcanic floor outside the compound.
    let floor = ((x * 0.065).sin() * (z * 0.058 + 0.4).cos() * 0.48
        + (x * 0.14 - z * 0.11).sin() * 0.18)
        * flat_compound;

    // Canyon walls & jagged outer alien ridges rising beyond 58 m, leaving a clear approach valley along -Z.
    let approach = 1.0 - smooth(24.0, 52.0, x.abs()) * smooth(10.0, -40.0, z) * 0.65;
    let rim = smooth(56.0, 98.0, Vec2::new(x, z - 4.0).length()) * approach;
    let crag = (0.55 + 0.45 * (x * 0.045 + (z * 0.032).sin() * 1.4).sin().abs())
        * (0.6 + 0.4 * (z * 0.051 - x * 0.029).cos());
    let ridges = rim * (8.5 + crag * 7.5);

    // Slight elevated dais leading up to the Hive Citadel mouth at +Z.
    let hive_rise = smooth(44.0, 74.0, z) * (1.0 - smooth(18.0, 44.0, x.abs())) * 1.8;

    (floor + ridges + hive_rise).clamp(-0.6, MAX_HEIGHT)
}

/// Dark obsidian basalt, rain-slicked industrial compound concrete, and secreted hive-resin terrain.
pub fn terrain() -> MeshData {
    let dark_basalt = srgb(0.11, 0.13, 0.15);
    let wet_slate = srgb(0.19, 0.23, 0.26);
    let concrete = srgb(0.22, 0.24, 0.26);
    let resin = srgb(0.08, 0.13, 0.12);
    let chitin_vein = srgb(0.15, 0.28, 0.25);
    let acid_glow = srgb(0.18, 0.58, 0.42);
    let scorch = srgb(0.07, 0.08, 0.08);

    grid(260.0, MAT_ROCK, height, |x, y, z, n| {
        let p = Vec3::new(x, y * 0.4, z);
        let f1 = fbm3(p * 0.045 + Vec3::splat(13.0), 4);
        let f2 = fbm3(p * 0.18 + Vec3::splat(37.0), 3);
        let ridge_wear = (1.0 - n.y).clamp(0.0, 1.0);

        let mut col = lerp_rgb(dark_basalt, wet_slate, smooth(0.32, 0.70, f1 + ridge_wear * 0.45));

        // Wet dark concrete apron across the Colony Operations courtyard and LZ access road.
        let yard = (x.abs() - 28.0).max((z + 8.0).abs() - 28.0);
        let apron = smooth(6.0, -2.0, yard + (f2 - 0.5) * 3.0);
        col = lerp_rgb(col, concrete, apron * 0.78);

        // Secreted resin webbing creeping outward from the Hive Citadel (+Z) into the colony rear.
        let d_hive = Vec2::new(x - HIVE_CENTER.x, z - HIVE_CENTER.y).length();
        let creep = smooth(68.0, 18.0, d_hive + (f1 - 0.5) * 22.0);
        let warp = p + Vec3::new(fbm3(p * 0.09, 3), 0.0, fbm3(p * 0.09 + Vec3::splat(21.0), 3)) * 10.0;
        let rib = (1.0 - (fbm3(warp * 0.11, 3) - 0.5).abs() * 9.0).clamp(0.0, 1.0);
        let hive_col = lerp_rgb(resin, chitin_vein, rib * 0.75);
        col = lerp_rgb(col, hive_col, creep * (0.65 + 0.35 * rib));

        // Subtle glowing bioluminescent acid seams near the hive approaches.
        let seam = smooth(0.84, 0.96, rib) * creep * smooth(24.0, 68.0, z);
        col = lerp_rgb(col, acid_glow, seam * 0.55);

        // Scorched basalt blast ring around the dropship LZ pad.
        let d_lz = Vec2::new(x - LZ_PAD.x, z - LZ_PAD.y).length();
        let pad = smooth(16.0, 6.0, d_lz + (f2 - 0.5) * 5.0);
        col = lerp_rgb(col, scorch, pad * 0.65);

        mul_rgb(col, 0.76 + 0.48 * f2)
    })
}

// -----------------------------------------------------------------------------
// Classic Biomechanical Xenomorphs (Drone, Warrior, Queen)
// -----------------------------------------------------------------------------

const CHITIN_HI: Rgb = [0.94, 0.96, 1.00];
const CHITIN_MID: Rgb = [0.64, 0.68, 0.74];
const CHITIN_LOW: Rgb = [0.30, 0.33, 0.38];
const CHITIN_DEEP: Rgb = [0.14, 0.16, 0.19];
const METAL_TEETH: Rgb = [0.98, 0.99, 1.00];

/// Biomechanical limb spindle with raised sinew tendon and armored joint knuckles.
fn xeno_limb(b: &mut MeshBuilder, a: Vec3, e: Vec3, r0: f32, r1: f32, sides: usize) {
    let d = e - a;
    let at = |t: f32| a + d * t;
    b.tube_c(
        &[
            (at(-0.04), r0 * 0.55, CHITIN_MID),
            (at(0.05), r0 * 1.12, CHITIN_HI),
            (at(0.16), r0 * 0.84, CHITIN_LOW),
            (at(0.38), r0 * 1.14, CHITIN_HI),
            (at(0.68), (r0 + r1) * 0.42, CHITIN_MID),
            (at(0.89), r1 * 0.90, CHITIN_LOW),
            (at(0.96), r1 * 1.24, CHITIN_HI),
            (at(1.04), r1 * 0.60, CHITIN_MID),
        ],
        sides,
        true,
    );
    if b.detail() {
        let side = d.cross(Vec3::X).normalize_or(Vec3::Z);
        b.tube_c(
            &[
                (at(0.06) + side * r0 * 0.90, r0 * 0.18, CHITIN_HI),
                (at(0.46) + side * r0 * 1.12, r0 * 0.22, CHITIN_HI),
                (at(0.92) + side * r1 * 0.92, r1 * 0.18, CHITIN_MID),
            ],
            6,
            true,
        );
    }
}

/// Shared torso, limbs, and bladed whip-tail for Drone and Warrior.
fn build_xeno_body(b: &mut MeshBuilder, warrior: bool) {
    let bulk = if warrior { 1.08 } else { 0.98 };

    // --- Part 0: Wasp-waisted ribbed biomechanical thorax, sternum keel, dorsal air-tubes & spine.
    b.part(0);
    b.loft(
        &[
            ry(0.0, 0.655, -0.048, 0.052 * bulk, 0.056 * bulk, CHITIN_LOW),
            ry(0.0, 0.710, -0.042, 0.128 * bulk, 0.098 * bulk, CHITIN_MID),
            ry(0.0, 0.785, -0.036, 0.136 * bulk, 0.102 * bulk, CHITIN_HI),
            ry(0.0, 0.865, -0.022, 0.086 * bulk, 0.072 * bulk, CHITIN_LOW),
            ry(0.0, 0.965, -0.006, 0.080 * bulk, 0.074 * bulk, CHITIN_DEEP),
            ry(0.0, 1.065, 0.012, 0.124 * bulk, 0.106 * bulk, CHITIN_MID),
            ry(0.0, 1.185, 0.028, 0.164 * bulk, 0.130 * bulk, CHITIN_MID),
            ry(0.0, 1.305, 0.024, 0.184 * bulk, 0.122 * bulk, CHITIN_HI),
            ry(0.0, 1.385, 0.010, 0.144 * bulk, 0.094 * bulk, CHITIN_MID),
            ry(0.0, 1.438, 0.014, 0.072 * bulk, 0.064 * bulk, CHITIN_LOW),
        ],
        16,
        true,
        true,
    );

    // Sculpted biomechanical ribs wrapping the chest.
    let ribs = if b.detail() { 7 } else { 0 };
    for k in 0..ribs {
        let t = k as f32 / ribs as f32;
        let y = 1.025 + t * 0.305;
        let r = (0.122 + (t * 2.6).sin() * 0.068) * bulk;
        for s in [-1.0f32, 1.0] {
            let path: Vec<_> = (0..6)
                .map(|i| {
                    let a = 0.16 + i as f32 * 0.46;
                    (
                        v3(
                            s * a.sin() * r * 1.10,
                            y + 0.052 - (i as f32 - 2.0).abs() * 0.018,
                            a.cos() * r * 0.90 + 0.022,
                        ),
                        0.0145 - i as f32 * 0.0012,
                        CHITIN_HI,
                    )
                })
                .collect();
            b.tube_c(&path, 7, true);
        }
    }

    // Sternum keel, clavicle struts, shoulder armor, pelvic blades, and iconic 4 dorsal air-tubes.
    b.tube_c(
        &[
            (v3(0.0, 1.350, 0.122 * bulk), 0.019, CHITIN_HI),
            (v3(0.0, 1.225, 0.158 * bulk), 0.026, CHITIN_HI),
            (v3(0.0, 1.080, 0.132 * bulk), 0.017, CHITIN_MID),
            (v3(0.0, 0.975, 0.084 * bulk), 0.009, CHITIN_LOW),
        ],
        8,
        true,
    );
    for s in [-1.0f32, 1.0] {
        if b.detail() {
            b.tube_c(
                &[
                    (v3(s * 0.052, 1.040, 0.092), 0.016, CHITIN_MID),
                    (v3(s * 0.048, 0.925, 0.070), 0.015, CHITIN_LOW),
                    (v3(s * 0.062, 0.815, 0.062), 0.018, CHITIN_MID),
                ],
                7,
                true,
            );
        }
        b.blob(
            v3(s * 0.108, 0.780, -0.016),
            v3(0.052, 0.070, 0.080),
            2.6,
            Quat::from_rotation_z(s * 0.35),
            10,
            CHITIN_HI,
        );
        b.tube_c(
            &[
                (v3(s * 0.032, 1.370, 0.088), 0.021, CHITIN_MID),
                (v3(s * 0.165, 1.390, 0.082), 0.025, CHITIN_HI),
                (v3(s * 0.280, 1.348, 0.046), 0.032, CHITIN_HI),
            ],
            8,
            true,
        );
        b.blob(
            v3(s * 0.228, 1.334, 0.018),
            v3(0.092 * bulk, 0.060 * bulk, 0.068 * bulk),
            2.4,
            Quat::from_rotation_z(-s * 0.26),
            10,
            CHITIN_HI,
        );
        // Four curved biomechanical dorsal exhaust pipes (longer & bolder on Warrior).
        let pipe_scale = if warrior { 1.14 } else { 1.04 };
        for (x, len, up) in [(0.125f32, 0.44 * pipe_scale, 0.34 * pipe_scale), (0.062, 0.36 * pipe_scale, 0.22 * pipe_scale)] {
            let root = v3(s * x, 1.315, -0.072);
            let tip = root + v3(s * x * 0.78, up, -len);
            let mid = root + v3(s * x * 0.38, up * 0.76, -len * 0.38);
            b.tube_c(
                &[
                    (root, 0.042, CHITIN_LOW),
                    (root.lerp(mid, 0.55) + v3(0.0, 0.032, 0.0), 0.036, CHITIN_MID),
                    (mid, 0.038, CHITIN_HI),
                    (mid.lerp(tip, 0.52), 0.034, CHITIN_MID),
                    (tip, 0.038, CHITIN_HI),
                    (tip + (tip - mid) * 0.025, 0.022, [0.04; 3]),
                ],
                9,
                true,
            );
        }
    }

    // Serrated dorsal vertebral crest.
    let verts = if b.detail() { 9 } else { 0 };
    for k in 0..verts {
        let t = k as f32 / (verts - 1) as f32;
        let y = 0.795 + t * 0.565;
        let z = -0.122 - (t * 3.0).sin() * 0.020;
        let fin = if warrior { 1.35 } else { 1.0 };
        b.blob(
            v3(0.0, y, z),
            v3(0.025, 0.026 * fin, 0.048 * fin),
            2.5,
            Quat::from_rotation_x(0.55),
            8,
            CHITIN_HI,
        );
    }

    // --- Part 1: Classic elongated biomechanical skull, lipless jaws, fangs & inner pharyngeal jaw.
    b.part(1);
    b.tube_c(
        &[
            (v3(0.0, 1.355, 0.000), 0.068, CHITIN_LOW),
            (v3(0.0, 1.440, 0.040), 0.056, CHITIN_MID),
            (v3(0.0, 1.535, 0.082), 0.062, CHITIN_LOW),
        ],
        12,
        true,
    );

    // Long curved cranial carapace (extends far back to -0.62 m for the unmistakable silhouette).
    let dome = [
        (0.465f32, 1.545f32, 0.028f32, 0.024f32),
        (0.440, 1.560, 0.054, 0.048),
        (0.370, 1.584, 0.076, 0.072),
        (0.265, 1.612, 0.092, 0.090),
        (0.130, 1.646, 0.102, 0.100),
        (-0.020, 1.678, 0.106, 0.102),
        (-0.180, 1.702, 0.106, 0.100),
        (-0.340, 1.708, 0.098, 0.090),
        (-0.480, 1.692, 0.080, 0.072),
        (-0.580, 1.662, 0.050, 0.046),
        (-0.630, 1.642, 0.016, 0.016),
    ];
    let m = b.mark();
    let rings: Vec<Ring> = dome
        .iter()
        .map(|&(z, y, rx, ryy)| rz(0.0, y, z, rx, ryy, CHITIN_HI))
        .collect();
    b.loft(&rings, if b.detail() { 22 } else { 14 }, true, true);
    b.sculpt(m, |p, _| {
        let axis = 1.60 + smooth(0.4, -0.1, p.z) * 0.08;
        let under = smooth(axis, axis - 0.07, p.y);
        // Aliens (1986) Warrior has deep sculpted longitudinal biomechanical skull flutes!
        let ridge = if warrior {
            let top = smooth(1.60, 1.68, p.y) * smooth(0.38, 0.12, p.z) * smooth(-0.60, -0.34, p.z);
            let flute = (p.x * 85.0).cos() * (p.z * 26.0).sin().abs() * 0.013 * top;
            let keel = smooth(0.040, 0.0, p.x.abs()) * 0.018 * top;
            flute + keel
        } else {
            // Drone ("Big Chap"): smooth glossy dome with subtle recessed cranial contours.
            let brow = smooth(0.34, 0.24, p.z) * smooth(0.14, 0.24, p.z) * smooth(1.56, 1.63, p.y);
            -0.006 * brow
        };
        v3(p.x * (1.0 - 0.16 * under), p.y + under * 0.022 + ridge, p.z)
    });
    b.paint(m, |p, _, c| {
        let shade = 0.68 + 0.32 * smooth(1.55, 1.70, p.y);
        if warrior {
            let band = 0.85 + 0.15 * ((p.z * 32.0).sin() * 0.5 + 0.5);
            mul_rgb(c, shade * band)
        } else {
            // Glossy smooth dome sheen for the classic Drone.
            mul_rgb(c, shade * 1.04)
        }
    });

    // Lateral skull rails, Warrior armored brow ribs, and taut jaw tendons.
    for s in [-1.0f32, 1.0] {
        b.tube_c(
            &[
                (v3(s * 0.052, 1.548, 0.410), 0.013, CHITIN_HI),
                (v3(s * 0.090, 1.572, 0.230), 0.019, CHITIN_HI),
                (v3(s * 0.108, 1.620, -0.020), 0.021, CHITIN_MID),
                (v3(s * 0.098, 1.650, -0.300), 0.018, CHITIN_MID),
                (v3(s * 0.052, 1.640, -0.540), 0.010, CHITIN_LOW),
            ],
            8,
            true,
        );
        if b.detail() {
            if warrior {
                // Raised biomechanical cranial crest flutes along the Warrior's dome.
                for r in 0..4 {
                    let z = 0.18 - r as f32 * 0.16;
                    let y = 1.64 + (r as f32 * 0.7).sin() * 0.05;
                    b.tube_c(
                        &[
                            (v3(s * 0.095, y - 0.03, z), 0.010, CHITIN_MID),
                            (v3(s * 0.055, y + 0.06, z - 0.05), 0.012, CHITIN_HI),
                            (v3(0.0, y + 0.085, z - 0.08), 0.011, CHITIN_HI),
                        ],
                        6,
                        true,
                    );
                }
            }
            for k in 0..3 {
                let z = 0.215 + k as f32 * 0.042;
                b.tube_c(
                    &[
                        (v3(s * 0.072, 1.556, z), 0.008, CHITIN_MID),
                        (v3(s * 0.068, 1.512, z + 0.016), 0.0055, CHITIN_HI),
                        (v3(s * 0.052, 1.474, z + 0.010), 0.0075, CHITIN_MID),
                    ],
                    6,
                    true,
                );
            }
        }
    }

    // Open lipless lower jaw + metallic inner pharyngeal jaw poised to strike.
    b.loft(
        &[
            rz(0.0, 1.500, 0.115, 0.058, 0.033, CHITIN_LOW),
            rz(0.0, 1.476, 0.220, 0.058, 0.027, CHITIN_MID),
            rz(0.0, 1.458, 0.335, 0.048, 0.022, CHITIN_HI),
            rz(0.0, 1.458, 0.410, 0.031, 0.017, CHITIN_HI),
            rz(0.0, 1.466, 0.434, 0.010, 0.008, CHITIN_MID),
        ],
        12,
        true,
        true,
    );
    // Protruding inner pharyngeal jaw with silver mini-fangs!
    b.tube_c(
        &[
            (v3(0.0, 1.512, 0.200), 0.025, CHITIN_LOW),
            (v3(0.0, 1.506, 0.370), 0.020, CHITIN_MID),
            (v3(0.0, 1.506, 0.455), 0.024, METAL_TEETH),
        ],
        8,
        true,
    );
    let fangs = if b.detail() { 7 } else { 0 };
    for k in 0..fangs {
        let a = (k as f32 / (fangs - 1) as f32 - 0.5) * 2.1;
        let (x, z) = (a.sin() * 0.046, 0.388 + a.cos() * 0.054);
        let long = if k == 1 || k == fangs - 2 { 1.5 } else { 1.0 };
        b.cyl(v3(x, 1.535, z), v3(x * 0.94, 1.535 - 0.033 * long, z + 0.004), 0.0064, 0.0008, 6, METAL_TEETH);
        b.cyl(v3(x * 0.82, 1.466, z - 0.022), v3(x * 0.80, 1.466 + 0.026 * long, z - 0.018), 0.0056, 0.0008, 6, METAL_TEETH);
    }

    // --- Parts 2/3 (arms) and 4/5 (digitigrade legs)
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let k = k as i8;
        b.set_xf(if s > 0.0 { Mat4::IDENTITY } else { mirror_x() });
        b.part(2 + k);
        let (sh, el, wr) = (v3(0.300, 1.340, 0.040), v3(0.365, 1.005, -0.032), v3(0.342, 0.695, 0.048));
        xeno_limb(b, sh, el, 0.058 * bulk, 0.038 * bulk, 10);
        xeno_limb(b, el, wr, 0.044 * bulk, 0.030 * bulk, 10);
        // Swept biomechanical elbow blade spur.
        b.tube_c(
            &[
                (el, 0.030, CHITIN_HI),
                (el + v3(0.014, 0.034, -0.090), 0.017, CHITIN_MID),
                (el + v3(0.016, 0.088, -0.175), 0.002, CHITIN_HI),
            ],
            7,
            true,
        );
        b.blob(wr + v3(0.0, -0.035, 0.012), v3(0.028, 0.046, 0.044), 2.5, Quat::IDENTITY, 10, CHITIN_MID);
        for f in (0..4).step_by(if b.detail() { 1 } else { 3 }) {
            let z = -0.030 + f as f32 * 0.026;
            let p = wr + v3(0.0, -0.070, z + 0.008);
            let l = [0.88f32, 1.12, 1.04, 0.82][f];
            b.tube_c(
                &[
                    (p, 0.012, CHITIN_MID),
                    (p + v3(0.012, -0.062 * l, z * 0.35 + 0.012), 0.0125, CHITIN_HI),
                    (p + v3(0.002, -0.124 * l, z * 0.55 + 0.032), 0.0088, CHITIN_MID),
                    (p + v3(-0.022, -0.180 * l, z * 0.62 + 0.066), 0.0012, CHITIN_HI),
                ],
                7,
                true,
            );
        }

        b.part(4 + k);
        let (hip, kn, an, toe) = (
            v3(0.160, 0.760, -0.020),
            v3(0.200, 0.450, 0.172),
            v3(0.200, 0.170, -0.132),
            v3(0.192, 0.028, 0.062),
        );
        xeno_limb(b, hip + v3(0.0, 0.020, 0.0), kn, 0.085 * bulk, 0.048 * bulk, 12);
        xeno_limb(b, kn, an, 0.056 * bulk, 0.032 * bulk, 10);
        xeno_limb(b, an, toe, 0.038 * bulk, 0.029 * bulk, 9);
        b.blob(kn + v3(0.0, 0.012, 0.022), v3(0.046, 0.064, 0.042), 2.5, Quat::from_rotation_x(-0.5), 10, CHITIN_HI);
        // Heel spur and splayed talons.
        b.tube_c(
            &[
                (an, 0.027, CHITIN_MID),
                (an + v3(0.0, 0.042, -0.085), 0.015, CHITIN_HI),
                (an + v3(0.0, 0.112, -0.145), 0.002, CHITIN_HI),
            ],
            7,
            true,
        );
        for x in [-0.048f32, 0.048, 0.0].into_iter().take(if b.detail() { 3 } else { 2 }) {
            b.tube_c(
                &[
                    (toe, 0.023, CHITIN_MID),
                    (toe + v3(x * 0.7, 0.006, 0.052), 0.019, CHITIN_HI),
                    (toe + v3(x * 1.2, -0.010, 0.104), 0.013, CHITIN_MID),
                    (toe + v3(x * 1.48, -0.027, 0.156), 0.0015, CHITIN_HI),
                ],
                7,
                true,
            );
        }
    }
    b.set_xf(Mat4::IDENTITY);

    // --- Parts 6 & 7: Long segmented spined whip-tail with razor spade blade.
    let root = |t: f32| v3(0.0, 0.780 + 0.080 * t, -0.180 - 0.970 * t);
    let tip = |t: f32| v3(0.0, 0.860 + 0.240 * t.powf(1.2), -1.150 - 1.050 * t);
    for (part, r0, r1, n, curve) in [
        (6i8, 0.086f32, 0.052f32, 10usize, &root as &dyn Fn(f32) -> Vec3),
        (7, 0.052, 0.021, 11, &tip),
    ] {
        b.part(part);
        let n = if b.detail() { n } else { 3 };
        let mut pts = Vec::with_capacity(n * 2 + 2);
        if part == 6 {
            pts.push((v3(0.0, 0.775, -0.060), 0.072, CHITIN_LOW));
        }
        for k in 0..=n * 2 {
            let t = k as f32 / (n * 2) as f32;
            let r = r0 + (r1 - r0) * t;
            pts.push(if k % 2 == 0 { (curve(t), r * 0.72, CHITIN_LOW) } else { (curve(t), r * 1.08, CHITIN_HI) });
        }
        b.tube_c(&pts, 10, true);
        for k in 0..n {
            let t = (k as f32 + 0.5) / n as f32;
            let r = r0 + (r1 - r0) * t;
            let p = curve(t) + v3(0.0, r * 0.85, 0.0);
            b.cyl(p, p + v3(0.0, r * 1.05, -r * 1.15), r * 0.35, 0.0015, 6, CHITIN_MID);
        }
    }
    let br = v3(0.0, 1.100, -2.200);
    let blade = |t: f32, w: f32, h: f32| {
        let c = br + v3(0.0, 0.130 * t, -0.420 * t);
        Ring { c, u: Vec3::X * w, v: v3(0.0, 0.95, 0.30) * h, p: 1.5, col: CHITIN_HI }
    };
    b.loft(
        &[
            blade(-0.08, 0.018, 0.018),
            blade(0.10, 0.017, 0.036),
            blade(0.26, 0.016, 0.086),
            blade(0.48, 0.013, 0.068),
            blade(0.76, 0.009, 0.036),
            blade(1.0, 0.001, 0.002),
        ],
        10,
        true,
        true,
    );
}

/// Classic Alien (1979) smooth-dome biomechanical Xenomorph Drone ("Big Chap").
pub fn drone(lod: u8) -> MeshData {
    let mut b = MeshBuilder::with_lod(MAT_CHITIN, lod);
    build_xeno_body(&mut b, false);
    b.finish()
}

/// Classic Aliens (1986) ridged-skull biomechanical Xenomorph Warrior.
pub fn warrior(lod: u8) -> MeshData {
    let mut b = MeshBuilder::with_lod(MAT_CHITIN, lod);
    build_xeno_body(&mut b, true);
    b.finish()
}

/// Towering Aliens (1986) Xenomorph Queen:
/// sweeping royal head crest/crown, 4 arms (primary + inner chest arms on parts 10/11),
/// heavy royal dorsal spine rack, and colossal scythed whip-tail.
/// Designed at unit rig proportions matching `anim_xeno.wgsl` and scaled up (~2.3x) in gameplay.
pub fn queen() -> MeshData {
    let mut b = MeshBuilder::with_lod(MAT_CHITIN, 0);

    // --- Part 0: Massive royal armored thorax, tall sweeping dorsal spines & heavy dorsal pipes.
    b.part(0);
    b.loft(
        &[
            ry(0.0, 0.650, -0.050, 0.064, 0.068, CHITIN_LOW),
            ry(0.0, 0.720, -0.044, 0.148, 0.115, CHITIN_MID),
            ry(0.0, 0.790, -0.038, 0.156, 0.118, CHITIN_HI),
            ry(0.0, 0.880, -0.020, 0.098, 0.084, CHITIN_DEEP),
            ry(0.0, 0.985, -0.004, 0.094, 0.088, CHITIN_LOW),
            ry(0.0, 1.090, 0.016, 0.148, 0.126, CHITIN_MID),
            ry(0.0, 1.210, 0.034, 0.194, 0.152, CHITIN_MID),
            ry(0.0, 1.330, 0.028, 0.214, 0.144, CHITIN_HI),
            ry(0.0, 1.405, 0.012, 0.162, 0.106, CHITIN_MID),
            ry(0.0, 1.455, 0.016, 0.084, 0.074, CHITIN_LOW),
        ],
        16,
        true,
        true,
    );

    // Deep armored ribcage + royal sternum plates.
    for k in 0..7 {
        let t = k as f32 / 7.0;
        let y = 1.035 + t * 0.320;
        let r = 0.146 + (t * 2.6).sin() * 0.078;
        for s in [-1.0f32, 1.0] {
            let path: Vec<_> = (0..6)
                .map(|i| {
                    let a = 0.15 + i as f32 * 0.46;
                    (
                        v3(s * a.sin() * r * 1.12, y + 0.056 - (i as f32 - 2.0).abs() * 0.020, a.cos() * r * 0.92 + 0.026),
                        0.017 - i as f32 * 0.0014,
                        CHITIN_HI,
                    )
                })
                .collect();
            b.tube_c(&path, 6, true);
        }
    }
    b.tube_c(
        &[
            (v3(0.0, 1.370, 0.144), 0.024, CHITIN_HI),
            (v3(0.0, 1.235, 0.184), 0.032, CHITIN_HI),
            (v3(0.0, 1.080, 0.154), 0.022, CHITIN_MID),
            (v3(0.0, 0.975, 0.102), 0.012, CHITIN_LOW),
        ],
        8,
        true,
    );

    // Royal dorsal spike rack (6 towering arched spines fanning behind her shoulders).
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.125, 0.785, -0.018), v3(0.062, 0.082, 0.094), 2.5, Quat::from_rotation_z(s * 0.35), 10, CHITIN_HI);
        b.blob(v3(s * 0.245, 1.345, 0.020), v3(0.112, 0.072, 0.082), 2.4, Quat::from_rotation_z(-s * 0.28), 10, CHITIN_HI);
        for &(x, y, up, back, r) in &[
            (0.155f32, 1.33f32, 0.54f32, 0.58f32, 0.044f32),
            (0.110, 1.24, 0.44, 0.54, 0.038),
            (0.072, 1.13, 0.32, 0.44, 0.032),
        ] {
            let root = v3(s * x, y, -0.088);
            let mid = root + v3(s * x * 0.60, up * 0.78, -back * 0.42);
            let tip = root + v3(s * x * 1.15, up, -back);
            b.tube_c(
                &[
                    (root, r, CHITIN_LOW),
                    (mid, r * 0.86, CHITIN_HI),
                    (tip, r * 0.28, CHITIN_HI),
                ],
                8,
                true,
            );
        }
    }

    // --- Part 1: Iconic colossal swept-back Xenomorph Queen Crown / Head Crest + roaring double jaws.
    b.part(1);
    b.tube_c(
        &[
            (v3(0.0, 1.365, 0.000), 0.082, CHITIN_LOW),
            (v3(0.0, 1.460, 0.048), 0.068, CHITIN_MID),
            (v3(0.0, 1.565, 0.095), 0.074, CHITIN_LOW),
        ],
        12,
        true,
    );
    // Inner skull snout + upper jaw.
    b.loft(
        &[
            rz(0.0, 1.555, 0.510, 0.030, 0.026, CHITIN_HI),
            rz(0.0, 1.572, 0.460, 0.062, 0.054, CHITIN_HI),
            rz(0.0, 1.602, 0.340, 0.088, 0.080, CHITIN_HI),
            rz(0.0, 1.640, 0.160, 0.112, 0.098, CHITIN_MID),
            rz(0.0, 1.685, -0.060, 0.118, 0.096, CHITIN_MID),
            rz(0.0, 1.720, -0.280, 0.092, 0.074, CHITIN_LOW),
        ],
        16,
        true,
        true,
    );
    // Sweeping royal head crest / hood (flares dramatically wide & tall behind the skull!).
    let crest = [
        (0.280f32, 1.635f32, 0.092f32, 0.032f32),
        (0.140, 1.695, 0.165, 0.048),
        (-0.040, 1.775, 0.255, 0.058),
        (-0.260, 1.870, 0.345, 0.062),
        (-0.500, 1.965, 0.415, 0.056),
        (-0.740, 2.040, 0.430, 0.046),
        (-0.960, 2.085, 0.375, 0.034),
        (-1.120, 2.095, 0.240, 0.022),
        (-1.200, 2.085, 0.095, 0.012),
    ];
    let cm = b.mark();
    let crings: Vec<Ring> = crest
        .iter()
        .map(|&(z, y, rx, ryy)| rz(0.0, y, z, rx, ryy, CHITIN_HI).p(2.4))
        .collect();
    b.loft(&crings, 20, true, true);
    b.sculpt(cm, |p, _| {
        // Arched royal hood curve: outer wings sweep slightly downward while central spine crests high.
        let arch = -(p.x * p.x) * 0.42;
        let rib = (p.x * 28.0).cos() * 0.014 * smooth(0.15, -0.35, p.z);
        v3(p.x, p.y + arch + rib, p.z)
    });
    b.paint(cm, |p, _, c| {
        let rim = smooth(0.18, 0.40, p.x.abs()) * 0.22;
        let flute = 0.78 + 0.22 * ((p.x * 28.0).cos() * 0.5 + 0.5);
        mul_rgb(c, (0.72 + rim) * flute)
    });
    // Crown serrated rim spikes + heavy central crest keel.
    b.tube_c(
        &[
            (v3(0.0, 1.665, 0.260), 0.022, CHITIN_HI),
            (v3(0.0, 1.835, -0.100), 0.030, CHITIN_HI),
            (v3(0.0, 2.035, -0.580), 0.028, CHITIN_HI),
            (v3(0.0, 2.135, -1.040), 0.016, CHITIN_MID),
        ],
        8,
        true,
    );
    for s in [-1.0f32, 1.0] {
        // Sweeping royal crown flange ribs on each side.
        b.tube_c(
            &[
                (v3(s * 0.115, 1.640, 0.220), 0.020, CHITIN_HI),
                (v3(s * 0.260, 1.750, -0.140), 0.026, CHITIN_HI),
                (v3(s * 0.415, 1.910, -0.620), 0.028, CHITIN_HI),
                (v3(s * 0.350, 2.020, -1.040), 0.016, CHITIN_MID),
            ],
            8,
            true,
        );
        // Back crown horns fanning from the trailing edge of the crest.
        for &(x, y, dz) in &[(0.34f32, 1.96f32, -0.26f32), (0.20, 2.04, -0.32), (0.07, 2.08, -0.35)] {
            let root = v3(s * x, y, -1.02);
            b.cyl(root, root + v3(s * x * 0.28, 0.08, dz), 0.024, 0.003, 6, CHITIN_HI);
        }
    }
    // Wide roaring lower jaw + razor fangs + inner pharyngeal jaw.
    b.loft(
        &[
            rz(0.0, 1.495, 0.120, 0.068, 0.036, CHITIN_LOW),
            rz(0.0, 1.460, 0.240, 0.066, 0.030, CHITIN_MID),
            rz(0.0, 1.435, 0.370, 0.054, 0.024, CHITIN_HI),
            rz(0.0, 1.440, 0.460, 0.034, 0.018, CHITIN_HI),
            rz(0.0, 1.452, 0.488, 0.012, 0.009, CHITIN_MID),
        ],
        12,
        true,
        true,
    );
    b.tube_c(
        &[
            (v3(0.0, 1.515, 0.220), 0.030, CHITIN_LOW),
            (v3(0.0, 1.508, 0.410), 0.024, CHITIN_MID),
            (v3(0.0, 1.508, 0.515), 0.028, METAL_TEETH),
        ],
        8,
        true,
    );
    for k in 0..7 {
        let a = (k as f32 / 6.0 - 0.5) * 2.1;
        let (x, z) = (a.sin() * 0.054, 0.425 + a.cos() * 0.060);
        let long = if k == 1 || k == 5 { 1.55 } else { 1.0 };
        b.cyl(v3(x, 1.545, z), v3(x * 0.94, 1.545 - 0.042 * long, z + 0.004), 0.0075, 0.001, 6, METAL_TEETH);
        b.cyl(v3(x * 0.82, 1.448, z - 0.024), v3(x * 0.80, 1.448 + 0.032 * long, z - 0.020), 0.0065, 0.001, 6, METAL_TEETH);
    }

    // --- Parts 10 & 11: Queen's iconic secondary inner chest arms (pivots +-0.115, 1.12, 0.06).
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        b.set_xf(if s > 0.0 { Mat4::IDENTITY } else { mirror_x() });
        b.part(10 + k as i8);
        let (sh, el, wr) = (v3(0.115, 1.120, 0.065), v3(0.155, 0.960, 0.195), v3(0.120, 0.920, 0.340));
        xeno_limb(&mut b, sh, el, 0.032, 0.022, 8);
        xeno_limb(&mut b, el, wr, 0.024, 0.017, 8);
        for f in -1..=1 {
            let p = wr + v3(f as f32 * 0.016, -0.012, 0.018);
            b.cyl(p, p + v3(f as f32 * 0.018, -0.055, 0.075), 0.008, 0.0012, 5, CHITIN_HI);
        }
    }

    // --- Parts 2/3 (huge primary arms) and 4/5 (powerful digitigrade legs).
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let k = k as i8;
        b.set_xf(if s > 0.0 { Mat4::IDENTITY } else { mirror_x() });
        b.part(2 + k);
        let (sh, el, wr) = (v3(0.305, 1.345, 0.045), v3(0.415, 0.965, -0.025), v3(0.385, 0.610, 0.075));
        xeno_limb(&mut b, sh, el, 0.072, 0.048, 10);
        xeno_limb(&mut b, el, wr, 0.054, 0.036, 10);
        b.tube_c(&[(el, 0.036, CHITIN_HI), (el + v3(0.022, 0.048, -0.120), 0.020, CHITIN_MID), (el + v3(0.026, 0.115, -0.235), 0.002, CHITIN_HI)], 7, true);
        for f in 0..4 {
            let z = -0.036 + f as f32 * 0.030;
            let p = wr + v3(0.0, -0.065, z + 0.010);
            let l = [0.95f32, 1.25, 1.18, 0.90][f];
            b.tube_c(
                &[
                    (p, 0.015, CHITIN_MID),
                    (p + v3(0.015, -0.075 * l, z * 0.35 + 0.018), 0.015, CHITIN_HI),
                    (p + v3(-0.020, -0.195 * l, z * 0.65 + 0.085), 0.0015, CHITIN_HI),
                ],
                6,
                true,
            );
        }

        b.part(4 + k);
        let (hip, kn, an, toe) = (v3(0.165, 0.760, -0.020), v3(0.225, 0.445, 0.190), v3(0.220, 0.175, -0.145), v3(0.210, 0.028, 0.075));
        xeno_limb(&mut b, hip + v3(0.0, 0.025, 0.0), kn, 0.102, 0.058, 12);
        xeno_limb(&mut b, kn, an, 0.068, 0.038, 10);
        xeno_limb(&mut b, an, toe, 0.046, 0.034, 9);
        b.tube_c(&[(an, 0.034, CHITIN_MID), (an + v3(0.0, 0.055, -0.105), 0.018, CHITIN_HI), (an + v3(0.0, 0.140, -0.180), 0.002, CHITIN_HI)], 7, true);
        for x in [-0.060f32, 0.060, 0.0] {
            b.tube_c(
                &[
                    (toe, 0.028, CHITIN_MID),
                    (toe + v3(x * 0.8, 0.008, 0.065), 0.022, CHITIN_HI),
                    (toe + v3(x * 1.55, -0.028, 0.195), 0.002, CHITIN_HI),
                ],
                6,
                true,
            );
        }
    }
    b.set_xf(Mat4::IDENTITY);

    // --- Parts 6 & 7: Enormous armored Queen whip-tail with colossal scythe-spade tip.
    let root = |t: f32| v3(0.0, 0.785 + 0.095 * t, -0.180 - 1.050 * t);
    let tip = |t: f32| v3(0.0, 0.880 + 0.300 * t.powf(1.2), -1.230 - 1.350 * t);
    for (part, r0, r1, n, curve) in [
        (6i8, 0.108f32, 0.066f32, 10usize, &root as &dyn Fn(f32) -> Vec3),
        (7, 0.066, 0.026, 11, &tip),
    ] {
        b.part(part);
        let mut pts = Vec::with_capacity(n * 2 + 2);
        if part == 6 {
            pts.push((v3(0.0, 0.780, -0.060), 0.092, CHITIN_LOW));
        }
        for k in 0..=n * 2 {
            let t = k as f32 / (n * 2) as f32;
            let r = r0 + (r1 - r0) * t;
            pts.push(if k % 2 == 0 { (curve(t), r * 0.72, CHITIN_LOW) } else { (curve(t), r * 1.12, CHITIN_HI) });
        }
        b.tube_c(&pts, 10, true);
        for k in 0..n {
            let t = (k as f32 + 0.5) / n as f32;
            let r = r0 + (r1 - r0) * t;
            let p = curve(t) + v3(0.0, r * 0.88, 0.0);
            b.cyl(p, p + v3(0.0, r * 1.25, -r * 1.30), r * 0.38, 0.002, 6, CHITIN_HI);
        }
    }
    let br = v3(0.0, 1.180, -2.580);
    let blade = |t: f32, w: f32, h: f32| {
        let c = br + v3(0.0, 0.180 * t, -0.580 * t);
        Ring { c, u: Vec3::X * w, v: v3(0.0, 0.94, 0.32) * h, p: 1.4, col: CHITIN_HI }
    };
    b.loft(
        &[
            blade(-0.08, 0.024, 0.024),
            blade(0.10, 0.022, 0.052),
            blade(0.28, 0.020, 0.132),
            blade(0.52, 0.016, 0.104),
            blade(0.78, 0.011, 0.052),
            blade(1.0, 0.002, 0.003),
        ],
        10,
        true,
        true,
    );
    b.finish()
}

/// Classic 4-petal opening Xenomorph Ovomorph Egg with ribbed wet skin, basal tendrils,
/// and faint eerie bioluminescent mist inside the calyx.
pub fn ovomorph() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    let base_col = srgb(0.16, 0.19, 0.15);
    let mid_col = srgb(0.22, 0.27, 0.21);
    let lip_col = srgb(0.32, 0.24, 0.22);
    let glow = [0.22, 0.88, 0.56];

    // Ribbed ovoid pod body.
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 0.00, 0.0, 0.26, 0.26, base_col),
            ry(0.0, 0.10, 0.0, 0.36, 0.36, base_col),
            ry(0.0, 0.28, 0.0, 0.42, 0.42, mid_col),
            ry(0.0, 0.52, 0.0, 0.40, 0.40, mid_col),
            ry(0.0, 0.72, 0.0, 0.32, 0.32, mid_col),
            ry(0.0, 0.84, 0.0, 0.22, 0.22, lip_col),
        ],
        18,
        true,
        true,
    );
    b.sculpt(m, |p, _| {
        let a = p.x.atan2(p.z);
        let rib = 1.0 + 0.06 * (a * 8.0).sin() + 0.04 * (p.y * 18.0).sin();
        v3(p.x * rib, p.y, p.z * rib)
    });

    // Four curled wet unfurling crown petals around the top mouth.
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
        let dir = v3(a.cos(), 0.0, a.sin());
        let p0 = dir * 0.19 + Vec3::Y * 0.78;
        let p1 = dir * 0.28 + Vec3::Y * 0.94;
        let p2 = dir * 0.38 + Vec3::Y * 1.00;
        let p3 = dir * 0.42 + Vec3::Y * 0.90;
        b.tube_c(&[(p0, 0.095, mid_col), (p1, 0.088, lip_col), (p2, 0.068, lip_col), (p3, 0.025, base_col)], 8, true);
    }

    // Rooted hive tendrils anchoring the egg to the ground.
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU + 0.2;
        let dir = v3(a.cos(), 0.0, a.sin());
        b.tube_c(
            &[
                (dir * 0.30 + Vec3::Y * 0.22, 0.055, base_col),
                (dir * 0.46 + Vec3::Y * 0.08, 0.036, base_col),
                (dir * 0.62 + Vec3::Y * 0.02, 0.014, base_col),
            ],
            6,
            true,
        );
    }

    // Glowing organic sac deep inside the open calyx.
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, 0.80, 0.0), v3(0.14, 0.10, 0.14), 2.0, Quat::IDENTITY, 10, glow);
    b.finish_grounded()
}

/// Classic arachnid Facehugger: pale bone-ochre ribbed body, twin breathing sacs,
/// 8 articulated finger-like legs, and a long coiled muscular tail.
pub fn facehugger() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let bone = srgb(0.68, 0.62, 0.48);
    let ridge = srgb(0.54, 0.46, 0.34);
    let sac = srgb(0.48, 0.38, 0.30);

    // Central flattened segmented carapace.
    b.loft(
        &[
            rz(0.0, 0.12, -0.24, 0.06, 0.04, ridge),
            rz(0.0, 0.14, -0.10, 0.15, 0.065, bone),
            rz(0.0, 0.15, 0.06, 0.17, 0.070, bone),
            rz(0.0, 0.14, 0.20, 0.12, 0.052, ridge),
            rz(0.0, 0.12, 0.28, 0.05, 0.028, ridge),
        ],
        14,
        true,
        true,
    );
    // Twin lateral breathing sacs.
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.13, 0.13, -0.14), v3(0.065, 0.048, 0.095), 2.2, Quat::from_rotation_y(s * 0.25), 10, sac);
    }

    // Eight jointed spider-finger legs splayed around the body.
    for s in [-1.0f32, 1.0] {
        for k in 0..4 {
            let z = 0.19 - k as f32 * 0.11;
            let fan = 0.45 - k as f32 * 0.32;
            let root = v3(s * 0.14, 0.14, z);
            let knuckle = root + v3(s * 0.22, 0.12, fan * 0.22);
            let knee = knuckle + v3(s * 0.20, -0.06, fan * 0.18);
            let tip = knee + v3(s * 0.12, -0.17, fan * 0.10);
            b.tube_c(
                &[
                    (root, 0.024, ridge),
                    (knuckle, 0.020, bone),
                    (knee, 0.015, bone),
                    (tip, 0.005, ridge),
                ],
                6,
                true,
            );
        }
    }

    // Long muscular prehensile tail curving back behind the carapace.
    let tail_pts: Vec<(Vec3, f32, Rgb)> = (0..=14)
        .map(|i| {
            let t = i as f32 / 14.0;
            let x = (t * 4.2).sin() * 0.18 * t;
            let y = 0.12 * (1.0 - t * 0.72) + (t * 5.0).sin().max(0.0) * 0.04;
            let z = -0.22 - t * 1.08;
            let r = 0.036 * (1.0 - t * 0.78);
            (v3(x, y, z), r, if i % 2 == 0 { bone } else { ridge })
        })
        .collect();
    b.tube_c(&tail_pts, 8, true);
    b.finish_grounded()
}
