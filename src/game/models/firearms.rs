//! Detailed versions of the pistol, the submachine gun, the assault rifle and the light machine gun,
//! drawn only in PHOTOREAL. They share the grip, muzzle, support hand and sight line of the ones in
//! `weapons`, which TOASTER keeps. Grip at the origin, barrel along +Z, right side = -X.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Mat4, Quat};

use super::carbine::{self, detail, handle, plate, trigger_group};
use super::officer::{disc, rect, round_poly, torus};
use super::weapons::{bore, curved_mag, rail};
use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::plate::pierced;
use wiel_engine::types::*;

fn metal() -> Rgb {
    srgb(0.200, 0.203, 0.214)
}
fn worn() -> Rgb {
    srgb(0.330, 0.333, 0.345)
}
fn bright() -> Rgb {
    srgb(0.52, 0.52, 0.53)
}
fn poly() -> Rgb {
    srgb(0.160, 0.160, 0.168)
}
fn tan() -> Rgb {
    srgb(0.52, 0.435, 0.315)
}
fn rubber() -> Rgb {
    srgb(0.105, 0.105, 0.108)
}
fn brass() -> Rgb {
    srgb(0.72, 0.56, 0.28)
}
fn void() -> Rgb {
    [0.002, 0.002, 0.002]
}
fn edge(c: Rgb) -> Rgb {
    mul_rgb(c, 1.45)
}

/// Side-view plate without openings, with its edges worn.
fn slab_z(b: &mut MeshBuilder, outline: &[[f32; 2]], r: f32, half: f32, bevel: f32, c: Rgb) {
    pierced(b, &round_poly(outline, r, 2), &[], half, bevel, c, edge(c));
}

/// Pins or screws on both sides: (z, y, radius) out to `x`.
fn pins(b: &mut MeshBuilder, list: &[(f32, f32, f32)], x: f32) {
    for &(z, y, r) in list {
        for s in [-1.0f32, 1.0] {
            b.cyl(v3(s * (x - 0.004), y, z), v3(s * x, y, z), r, r * 0.88, 10, worn());
        }
    }
}

/// Tubular red-dot sight on a clamped mount; its axis is 0.036 over `y`. The tube is hollow.
fn optic(b: &mut MeshBuilder, y: f32, z: f32) {
    b.mat(MAT_ANODIZED);
    let (c, w) = (metal(), worn());
    let ax = y + 0.036;
    slab_z(b, &[[z - 0.024, y], [z + 0.024, y], [z + 0.020, y + 0.018], [z - 0.020, y + 0.018]], 0.003, 0.0125, 0.0015, c);
    b.rbox(v3(0.0, y + 0.003, z), v3(0.0310, 0.0080, 0.0400), 0.0020, c);
    for dz in [-0.012f32, 0.012] {
        b.cyl(v3(0.0150, y + 0.003, z + dz), v3(0.0200, y + 0.003, z + dz), 0.0042, 0.0038, 8, w);
    }
    let ring = |dz: f32, r: f32, col: Rgb| rz(0.0, ax, z + dz, r, r, col);
    b.loft(
        &[
            ring(-0.0340, 0.0176, c), ring(-0.0340, 0.0196, c), ring(-0.0325, 0.0206, c), ring(-0.0240, 0.0206, c), ring(-0.0225, 0.0194, c), ring(0.0200, 0.0194, c),
            ring(0.0225, 0.0212, c), ring(0.0360, 0.0212, c), ring(0.0375, 0.0202, c), ring(0.0375, 0.0178, c), ring(0.0, 0.0172, mul_rgb(c, 0.4)), ring(-0.0340, 0.0176, c),
        ],
        22,
        false,
        false,
    );
    // Clamp ring, elevation and windage caps, battery
    b.cyl(v3(0.0, ax + 0.018, z - 0.002), v3(0.0, ax + 0.0265, z - 0.002), 0.0084, 0.0080, 14, c);
    b.rbox(v3(0.0, ax + 0.0268, z - 0.002), v3(0.0110, 0.0012, 0.0016), 0.0004, w);
    b.cyl(v3(-0.018, ax, z - 0.002), v3(-0.0265, ax, z - 0.002), 0.0084, 0.0080, 14, c);
    b.cyl(v3(0.018, ax, z - 0.002), v3(0.0290, ax, z - 0.002), 0.0098, 0.0094, 16, c);
    b.cyl(v3(0.0290, ax, z - 0.002), v3(0.0300, ax, z - 0.002), 0.0070, 0.0070, 14, w);
}

/// Straight checked grip of a handgun: (y, front z, back z, half width).
const HANDGUN: [[f32; 4]; 10] = [
    [0.0120, 0.0140, -0.0330, 0.0122],
    [0.0020, 0.0140, -0.0372, 0.0126],
    [-0.0080, 0.0112, -0.0392, 0.0130],
    [-0.0200, 0.0060, -0.0396, 0.0133],
    [-0.0330, 0.0010, -0.0420, 0.0136],
    [-0.0470, -0.0040, -0.0470, 0.0140],
    [-0.0610, -0.0086, -0.0526, 0.0142],
    [-0.0750, -0.0126, -0.0574, 0.0142],
    [-0.0880, -0.0160, -0.0612, 0.0143],
    [-0.0980, -0.0186, -0.0640, 0.0147],
];

/// Striker-fired service pistol.
pub fn pistol() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let (m, w, p) = (metal(), worn(), poly());
    // Slide: chamfered top, port on the right over a bright barrel
    let slide = [[-0.0300f32, 0.0190f32], [0.1640, 0.0190], [0.1660, 0.0300], [0.1650, 0.0440], [0.1580, 0.0500], [-0.0260, 0.0500], [-0.0310, 0.0440]];
    slab_z(&mut b, &slide, 0.0022, 0.0130, 0.0034, m);
    b.rbox(v3(-0.0055, 0.0440, 0.0660), v3(0.0162, 0.0135, 0.0400), 0.0010, void());
    b.rbox(v3(-0.0058, 0.0445, 0.0665), v3(0.0170, 0.0134, 0.0340), 0.0020, bright());
    b.rbox(v3(-0.0128, 0.0405, 0.0370), v3(0.0014, 0.0048, 0.0190), 0.0005, w);
    for s in [-1.0f32, 1.0] {
        for k in 0..7 {
            let z = -0.0235 + k as f32 * 0.0052;
            detail(&mut b, s, &[[z, 0.0215], [z + 0.0024, 0.0215], [z + 0.0050, 0.0450], [z + 0.0026, 0.0450]], 0.0110, 0.0136, m);
        }
        for k in 0..5 {
            let z = 0.1190 + k as f32 * 0.0052;
            detail(&mut b, s, &[[z, 0.0215], [z + 0.0024, 0.0215], [z + 0.0050, 0.0450], [z + 0.0026, 0.0450]], 0.0110, 0.0136, m);
        }
    }
    // Muzzle: barrel and guide rod
    b.cyl(v3(0.0, 0.035, 0.150), v3(0.0, 0.035, 0.1665), 0.0084, 0.0084, 18, bright());
    bore(&mut b, 0.035, 0.170, 0.0080, 0.0047, bright());
    b.cyl(v3(0.0, 0.0235, 0.160), v3(0.0, 0.0235, 0.1672), 0.0036, 0.0034, 12, w);
    // Sights with dots: the notch stays open
    b.rbox(v3(0.0, 0.0535, 0.1520), v3(0.0040, 0.0080, 0.0085), 0.0008, m);
    b.cyl(v3(0.0, 0.0548, 0.1470), v3(0.0, 0.0548, 0.1476), 0.0013, 0.0013, 8, srgb(0.80, 0.90, 0.72));
    b.rbox(v3(0.0, 0.0510, -0.0180), v3(0.0220, 0.0040, 0.0110), 0.0010, m);
    for x in [-0.0070f32, 0.0070] {
        b.rbox(v3(x, 0.0540, -0.0180), v3(0.0078, 0.0070, 0.0100), 0.0008, m);
        b.cyl(v3(x, 0.0548, -0.0236), v3(x, 0.0548, -0.0229), 0.0012, 0.0012, 8, srgb(0.55, 0.85, 0.45));
    }
    b.rbox(v3(0.0, 0.0350, -0.0312), v3(0.0200, 0.0250, 0.0012), 0.0005, mul_rgb(m, 0.8));

    // Frame with accessory rail, beavertail and trigger guard in one piece
    b.mat(MAT_MOLDED);
    let frame = [
        [-0.0440f32, 0.0130f32], [-0.0300, 0.0020], [0.0000, -0.0040], [0.0060, -0.0300], [0.0160, -0.0335], [0.0640, -0.0335], [0.0730, -0.0290], [0.0770, 0.0020], [0.0960, 0.0040], [0.0960, 0.0065], [0.1010, 0.0065], [0.1010, 0.0040],
        [0.1100, 0.0040], [0.1100, 0.0065], [0.1150, 0.0065], [0.1150, 0.0040], [0.1240, 0.0040], [0.1240, 0.0065], [0.1290, 0.0065], [0.1290, 0.0040], [0.1600, 0.0050], [0.1630, 0.0090], [0.1630, 0.0186], [-0.0320, 0.0186],
    ];
    let opening = [[0.0140f32, -0.0240f32], [0.0200, -0.0290], [0.0610, -0.0290], [0.0680, -0.0240], [0.0700, -0.0040], [0.0640, 0.0010], [0.0180, 0.0010], [0.0120, -0.0040]];
    pierced(&mut b, &round_poly(&frame, 0.0016, 1), &[round_poly(&opening, 0.0040, 3)], 0.0118, 0.0020, p, edge(p));
    handle(&mut b, &HANDGUN, false, p);
    // Base of the magazine, trigger, and controls on the left
    b.rbox_rot(v3(0.0, -0.1050, -0.0420), v3(0.0310, 0.0090, 0.0560), Quat::from_rotation_x(0.29), 0.0030, mul_rgb(p, 0.8));
    let blade = [[0.0360f32, 0.0020f32], [0.0345, -0.0080], [0.0370, -0.0160], [0.0430, -0.0235], [0.0455, -0.0220], [0.0425, -0.0140], [0.0425, 0.0020]];
    pierced(&mut b, &blade, &[], 0.0036, 0.0010, p, edge(p));
    b.mat(MAT_ANODIZED);
    detail(&mut b, 1.0, &round_poly(&[[0.0180, 0.0130], [0.0520, 0.0140], [0.0520, 0.0172], [0.0180, 0.0180]], 0.0014, 1), 0.0100, 0.0140, w);
    detail(&mut b, 1.0, &rect(0.0620, 0.0110, 0.0110, 0.0046, 0.0010), 0.0100, 0.0134, w);
    detail(&mut b, 1.0, &disc(0.0080, -0.0130, 0.0046), 0.0100, 0.0146, p);
    pins(&mut b, &[(0.0400, 0.0060, 0.0020), (0.0060, 0.0080, 0.0020)], 0.0122);
    b.finish()
}

/// Compact submachine gun with an integral suppressor.
pub fn smg() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let (m, w, p) = (metal(), worn(), poly());
    // Stamped receiver: round over straight sides, with pressed ribs
    let r = |z: f32, k: f32| rz(0.0, 0.050, z, 0.0195 * k, 0.0250 * k, m).p(2.8);
    b.loft(&[r(-0.0860, 0.86), r(-0.0845, 0.97), r(-0.0800, 1.0), r(0.1800, 1.0), r(0.1845, 0.97), r(0.1860, 0.86)], 28, true, true);
    for s in [-1.0f32, 1.0] {
        for (z, y, len) in [(-0.0420f32, 0.0560f32, 0.0560f32), (-0.0420, 0.0460, 0.0560), (0.1300, 0.0560, 0.0620), (0.1300, 0.0460, 0.0620)] {
            detail(&mut b, s, &rect(z, y, len, 0.0040, 0.0018), 0.0150, 0.0206, m);
        }
    }
    // Port on the right with the bolt closed
    detail(&mut b, -1.0, &rect(0.0500, 0.0545, 0.0520, 0.0180, 0.0030), 0.0150, 0.0200, void());
    detail(&mut b, -1.0, &rect(0.0500, 0.0545, 0.0470, 0.0130, 0.0020), 0.0150, 0.0206, bright());
    detail(&mut b, -1.0, &rect(0.0640, 0.0600, 0.0170, 0.0036, 0.0010), 0.0150, 0.0218, w);
    // Rear cap and its pin
    b.rbox(v3(0.0, 0.0460, -0.0880), v3(0.0370, 0.0480, 0.0100), 0.0040, m);
    pins(&mut b, &[(-0.0740, 0.0330, 0.0034), (0.1700, 0.0330, 0.0034)], 0.0215);

    // Polymer lower with its trigger opening
    b.mat(MAT_MOLDED);
    let lower = [[-0.0660f32, 0.0340f32], [-0.0640, 0.0120], [-0.0380, 0.0000], [0.0000, -0.0060], [0.0060, -0.0270], [0.0150, -0.0310], [0.0600, -0.0310], [0.0700, -0.0270], [0.0740, 0.0000], [0.1120, 0.0040], [0.1120, 0.0340]];
    let opening = [[0.0130f32, -0.0210f32], [0.0190, -0.0265], [0.0570, -0.0265], [0.0650, -0.0220], [0.0680, -0.0020], [0.0620, 0.0030], [0.0170, 0.0030], [0.0110, -0.0030]];
    pierced(&mut b, &round_poly(&lower, 0.0030, 2), &[round_poly(&opening, 0.0040, 3)], 0.0172, 0.0026, p, edge(p));
    handle(&mut b, &carbine::GRIP, false, p);
    let blade = [[0.0360f32, 0.0040f32], [0.0340, -0.0060], [0.0355, -0.0140], [0.0410, -0.0215], [0.0435, -0.0200], [0.0410, -0.0120], [0.0420, 0.0040]];
    b.mat(MAT_ANODIZED);
    pierced(&mut b, &blade, &[], 0.0038, 0.0010, w, edge(w));
    for s in [-1.0f32, 1.0] {
        detail(&mut b, s, &disc(-0.0040, 0.0170, 0.0068), 0.0130, 0.0196, w);
        detail(&mut b, s, &round_poly(&[[-0.0060, 0.0140], [0.0200, 0.0200], [0.0200, 0.0245], [-0.0060, 0.0205]], 0.0016, 1), 0.0130, 0.0214, w);
        // Marks of the selector
        for (k, c) in [(0, srgb(0.80, 0.80, 0.78)), (1, srgb(0.70, 0.14, 0.10)), (2, srgb(0.70, 0.14, 0.10))] {
            detail(&mut b, s, &rect(0.0280, 0.0250 - k as f32 * 0.0060, 0.0050, 0.0026, 0.0006), 0.0130, 0.0176, c);
        }
    }
    // Magazine well, paddle and curved magazine
    plate(&mut b, &round_poly(&[[0.0660, -0.0290], [0.1160, -0.0290], [0.1160, 0.0360], [0.0660, 0.0360]], 0.0040, 2), 0.0158, 0.0024, m);
    b.rbox(v3(0.0, -0.0275, 0.0912), v3(0.0352, 0.0060, 0.0540), 0.0020, m);
    b.rbox_rot(v3(0.0, -0.0270, 0.0600), v3(0.0170, 0.0240, 0.0040), Quat::from_rotation_x(-0.25), 0.0014, w);
    curved_mag(&mut b, v3(0.0, -0.0200, 0.0920), 0.165, 0.0110, 0.0190, 0.30, m);

    // Handguard with real ribs
    b.mat(MAT_MOLDED);
    let g = |z: f32, k: f32| rz(0.0, 0.0390, z, 0.0262 * k, 0.0340 * k, p).p(2.8);
    let mut rings = vec![g(0.1840, 0.84), g(0.1880, 0.88), g(0.2050, 0.97)];
    for k in 0..9 {
        let z = 0.2110 + k as f32 * 0.0088;
        rings.extend([g(z, 0.965), g(z + 0.0012, 1.0), g(z + 0.0050, 1.0), g(z + 0.0062, 0.965)]);
    }
    rings.extend([g(0.2960, 0.965), g(0.3060, 0.90), g(0.3100, 0.80)]);
    b.loft(&rings, 28, true, true);

    // Suppressor: knurled collar, long body and a cap with wrench flats
    b.mat(MAT_ANODIZED);
    let t = |z: f32, r: f32| rz(0.0, 0.050, z, r, r, m);
    b.loft(&[t(0.3060, 0.0150), t(0.3100, 0.0195), t(0.3220, 0.0195), t(0.3230, 0.0212), t(0.3480, 0.0212), t(0.3490, 0.0198), t(0.3530, 0.0198), t(0.3540, 0.0205), t(0.4380, 0.0205), t(0.4390, 0.0198), t(0.4420, 0.0198), t(0.4430, 0.0205), t(0.4545, 0.0205), t(0.4562, 0.0195)], 32, true, false);
    for k in 0..24 {
        b.set_xf(Mat4::from_translation(v3(0.0, 0.050, 0.0)) * Mat4::from_rotation_z(k as f32 / 24.0 * TAU));
        b.bx(v3(0.0, 0.0212, 0.3355), v3(0.0026, 0.0012, 0.0220), w);
    }
    b.set_xf(Mat4::IDENTITY);
    bore(&mut b, 0.050, 0.460, 0.0195, 0.0060, m);
    // Cocking tube with its slot and folding handle, front sight under a hood
    b.cyl(v3(0.0, 0.0820, 0.1300), v3(0.0, 0.0820, 0.3000), 0.0088, 0.0088, 16, m);
    b.cyl(v3(0.0, 0.0820, 0.2990), v3(0.0, 0.0820, 0.3040), 0.0098, 0.0082, 16, m);
    b.rbox(v3(0.0076, 0.0846, 0.2150), v3(0.0034, 0.0040, 0.0800), 0.0008, void());
    b.cyl(v3(0.0060, 0.0846, 0.2360), v3(0.0220, 0.0880, 0.2360), 0.0040, 0.0040, 10, w);
    b.mat(MAT_MOLDED);
    b.cyl(v3(0.0180, 0.0872, 0.2360), v3(0.0370, 0.0912, 0.2360), 0.0064, 0.0072, 14, p);
    b.mat(MAT_ANODIZED);
    b.rbox(v3(0.0, 0.0920, 0.2920), v3(0.0060, 0.0120, 0.0120), 0.0010, m);
    torus(&mut b, v3(0.0, 0.1060, 0.2920), glam::Vec3::X, glam::Vec3::Y, 0.0100, 0.0016, 20, m);
    b.rbox(v3(0.0, 0.1010, 0.2920), v3(0.0018, 0.0100, 0.0020), 0.0004, w);
    rail(&mut b, 0.0780, -0.0700, 0.1260, m);
    optic(&mut b, 0.0830, 0.0300);

    // Retracting stock: two flat rods and a butt plate
    for x in [-0.0195f32, 0.0195] {
        b.rbox(v3(x, 0.0400, -0.1350), v3(0.0050, 0.0110, 0.2100), 0.0014, w);
    }
    b.mat(MAT_MOLDED);
    let butt = [[-0.2500f32, -0.0360f32], [-0.2350, -0.0360], [-0.2290, -0.0100], [-0.2280, 0.0560], [-0.2330, 0.0720], [-0.2460, 0.0720], [-0.2500, 0.0600]];
    slab_z(&mut b, &butt, 0.0040, 0.0230, 0.0040, p);
    for k in 0..11 {
        b.rbox(v3(0.0, -0.0280 + k as f32 * 0.0092, -0.2502), v3(0.0380, 0.0040, 0.0032), 0.0010, rubber());
    }
    b.finish()
}

/// Carbine with a free-float handguard, brake, optic, vertical grip and laser box.
pub fn rifle() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let (m, w, p, t) = (metal(), worn(), poly(), tan());
    carbine::receiver(&mut b);
    b.mat(MAT_MOLDED);
    handle(&mut b, &carbine::GRIP, false, p);
    b.mat(MAT_MOLDED);
    curved_mag(&mut b, v3(0.0, -0.020, 0.118), 0.150, 0.0122, 0.031, 0.34, p);
    carbine::stock(&mut b);

    // Handguard: a tube of eight sides with its slots cut deep
    b.mat(MAT_ANODIZED);
    let g = |z: f32, k: f32, c: Rgb| rz(0.0, 0.0620, z, 0.0232 * k, 0.0272 * k, c).p(3.0);
    b.loft(&[g(0.1580, 0.90, t), g(0.1590, 0.97, t), g(0.1620, 1.0, t), g(0.4320, 1.0, t), g(0.4350, 0.97, t), g(0.4360, 0.90, t), g(0.4360, 0.74, t), g(0.4100, 0.74, void())], 24, true, true);
    for k in 0..6 {
        let z = 0.1900 + k as f32 * 0.0430;
        for s in [-1.0f32, 1.0] {
            detail(&mut b, s, &rect(z, 0.0620, 0.0310, 0.0096, 0.0040), 0.0170, 0.0236, mul_rgb(t, 0.55));
            detail(&mut b, s, &rect(z, 0.0620, 0.0280, 0.0066, 0.0030), 0.0170, 0.0239, void());
            // Vents over them
            detail(&mut b, s, &rect(z + 0.0215, 0.0770, 0.0150, 0.0044, 0.0020), 0.0140, 0.0216, void());
        }
        if (z - 0.300).abs() > 0.022 && (z - 0.250).abs() > 0.022 {
            b.rbox(v3(0.0, 0.0350, z), v3(0.0096, 0.0014, 0.0300), 0.0005, void());
        }
    }
    pins(&mut b, &[(0.1690, 0.0500, 0.0026), (0.1690, 0.0740, 0.0026)], 0.0228);
    rail(&mut b, 0.0890, 0.1590, 0.4350, m);

    // Barrel, low gas block and three-port brake
    let c = |z: f32, r: f32| rz(0.0, 0.0650, z, r, r, m);
    b.loft(&[c(0.4100, 0.0096), c(0.5180, 0.0092), c(0.5200, 0.0084), c(0.5560, 0.0084)], 18, false, false);
    b.loft(&[c(0.5480, 0.0100), c(0.5490, 0.0122), c(0.5530, 0.0122), c(0.5540, 0.0140), c(0.6170, 0.0137)], 20, true, false);
    for k in 0..3 {
        let z = 0.5690 + k as f32 * 0.0150;
        for s in [-1.0f32, 1.0] {
            detail(&mut b, s, &rect(z, 0.0650, 0.0080, 0.0130, 0.0024), 0.0090, 0.0141, void());
        }
        b.rbox(v3(0.0, 0.0786, z), v3(0.0040, 0.0012, 0.0060), 0.0004, void());
    }
    bore(&mut b, 0.0650, 0.6200, 0.0135, 0.0056, m);

    // Vertical grip on its clamp, ringed
    b.mat(MAT_MOLDED);
    b.rbox(v3(0.0, 0.0310, 0.3000), v3(0.0250, 0.0090, 0.0440), 0.0024, p);
    let v = |y: f32, k: f32| ry(0.0, y, 0.2970 + (y - 0.034) * 0.08, 0.0136 * k, 0.0160 * k, p).p(2.5);
    let mut rings = vec![v(0.0290, 0.96), v(0.0200, 0.94)];
    for k in 0..7 {
        let y = 0.0150 - k as f32 * 0.0076;
        rings.extend([v(y, 0.95), v(y - 0.0012, 1.02), v(y - 0.0042, 1.02), v(y - 0.0054, 0.95)]);
    }
    rings.extend([v(-0.0420, 1.0), v(-0.0450, 0.90)]);
    b.loft(&rings, 14, false, true);
    // Laser and light box, with its cable
    b.mat(MAT_ANODIZED);
    slab_z(&mut b, &[[0.3200, 0.0940], [0.3840, 0.0940], [0.3840, 0.1130], [0.3760, 0.1170], [0.3200, 0.1170]], 0.0024, 0.0200, 0.0024, t);
    for (x, r, col) in [(-0.0110f32, 0.0078f32, srgb(0.30, 0.13, 0.11)), (0.0110, 0.0060, srgb(0.16, 0.24, 0.20))] {
        b.cyl(v3(x, 0.1050, 0.3820), v3(x, 0.1050, 0.3880), r, r, 16, m);
        b.cyl(v3(x, 0.1050, 0.3880), v3(x, 0.1050, 0.3884), r * 0.76, r * 0.76, 14, col);
    }
    b.cyl(v3(0.0, 0.1170, 0.3420), v3(0.0, 0.1188, 0.3420), 0.0058, 0.0052, 12, rubber());
    b.tube(&[v3(0.0130, 0.1100, 0.3200), v3(0.0170, 0.1080, 0.3000), v3(0.0190, 0.0960, 0.2700), v3(0.0205, 0.0860, 0.2350)], 0.0018, 0.0018, 6, rubber());
    b.rbox(v3(0.0200, 0.0830, 0.2200), v3(0.0060, 0.0110, 0.0340), 0.0016, rubber());
    // Folded sights at both ends of the rail
    for (z, back) in [(0.4180f32, false), (-0.0260, true)] {
        b.rbox(v3(0.0, 0.0975, z), v3(0.0230, 0.0070, 0.0200), 0.0016, m);
        b.rbox(v3(0.0, 0.1025, z + if back { 0.0060 } else { -0.0060 }), v3(0.0150, 0.0040, 0.0300), 0.0012, w);
    }
    optic(&mut b, 0.0950, 0.0700);
    b.finish()
}

/// Belt-fed light machine gun with its soft pack.
pub fn machine_gun() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let (m, w, p) = (metal(), worn(), poly());
    // Receiver: riveted side plates, with the well of the pack below
    let body = [[-0.0850f32, 0.0020f32], [-0.0400, -0.0050], [0.2350, -0.0050], [0.2450, 0.0060], [0.2450, 0.0720], [-0.0850, 0.0720]];
    slab_z(&mut b, &body, 0.0040, 0.0290, 0.0030, m);
    for s in [-1.0f32, 1.0] {
        detail(&mut b, s, &rect(0.0400, 0.0480, 0.2300, 0.0050, 0.0020), 0.0250, 0.0306, m);
        detail(&mut b, s, &rect(0.1500, 0.0200, 0.1500, 0.0200, 0.0040), 0.0250, 0.0300, mul_rgb(m, 0.8));
    }
    pins(&mut b, &[(-0.0720, 0.0600, 0.0026), (-0.0720, 0.0140, 0.0040), (-0.0200, 0.0640, 0.0026), (0.0300, 0.0640, 0.0026), (0.2000, 0.0640, 0.0026), (0.2320, 0.0640, 0.0026), (0.2320, 0.0120, 0.0046)], 0.0318);
    // Port and cocking handle on the right
    detail(&mut b, -1.0, &rect(0.0600, 0.0250, 0.0640, 0.0220, 0.0030), 0.0250, 0.0304, void());
    detail(&mut b, -1.0, &rect(0.0330, 0.0360, 0.0900, 0.0050, 0.0015), 0.0250, 0.0308, void());
    b.cyl(v3(-0.0290, 0.0360, 0.0100), v3(-0.0440, 0.0360, 0.0100), 0.0050, 0.0050, 12, w);
    b.cyl(v3(-0.0420, 0.0360, 0.0100), v3(-0.0640, 0.0350, 0.0060), 0.0072, 0.0084, 14, p);
    // Feed tray and cover, hinged at the back, with its latch
    b.rbox(v3(0.0060, 0.0745, 0.1220), v3(0.0820, 0.0050, 0.0860), 0.0012, w);
    let cover = [[-0.0300f32, 0.0740f32], [0.2060, 0.0780], [0.2140, 0.0860], [0.1980, 0.1010], [0.0600, 0.1080], [-0.0100, 0.1040], [-0.0300, 0.0920]];
    slab_z(&mut b, &cover, 0.0050, 0.0275, 0.0050, m);
    b.cyl(v3(-0.0300, 0.0800, -0.0290), v3(0.0300, 0.0800, -0.0290), 0.0062, 0.0062, 14, w);
    for s in [-1.0f32, 1.0] {
        detail(&mut b, s, &rect(0.1880, 0.0870, 0.0200, 0.0110, 0.0030), 0.0250, 0.0310, w);
        for k in 0..3 {
            detail(&mut b, s, &rect(0.0100 + k as f32 * 0.0460, 0.0920, 0.0340, 0.0060, 0.0028), 0.0250, 0.0286, m);
        }
    }
    rail(&mut b, 0.1090, 0.0200, 0.1800, m);
    // Fire controls
    handle(&mut b, &carbine::GRIP, false, p);
    b.mat(MAT_ANODIZED);
    trigger_group(&mut b);
    detail(&mut b, 1.0, &disc(0.0, 0.0140, 0.0058), 0.0250, 0.0316, w);

    // Pack: cloth over a stiff lid, with straps and buckles
    b.mat(MAT_CLOTH);
    let pouch = srgb(0.40, 0.385, 0.275);
    b.blob(v3(0.0120, -0.0780, 0.1300), v3(0.0700, 0.0640, 0.0620), 4.5, Quat::IDENTITY, 24, pouch);
    b.rbox(v3(0.0120, -0.0250, 0.1300), v3(0.1300, 0.0260, 0.1160), 0.0070, mul_rgb(pouch, 0.82));
    for x in [-0.0250f32, 0.0490] {
        for s in [-1.0f32, 1.0] {
            b.rbox(v3(x, -0.0700, 0.1300 + s * 0.0625), v3(0.0160, 0.1000, 0.0036), 0.0012, mul_rgb(pouch, 0.62));
            b.rbox(v3(x, -0.0480, 0.1300 + s * 0.0655), v3(0.0220, 0.0140, 0.0040), 0.0014, rubber());
        }
    }
    b.rbox(v3(0.0120, -0.1000, 0.1920), v3(0.0500, 0.0280, 0.0030), 0.0012, mul_rgb(pouch, 1.15));
    // Belt that climbs from the pack into the tray
    b.mat(MAT_GUNMETAL);
    let copper = srgb(0.62, 0.36, 0.22);
    for k in 0..12 {
        let f = k as f32 / 11.0;
        let q = v3(0.0660 - 0.0080 * (f * 3.1).sin() - 0.0420 * f * f, -0.0160 + 0.0980 * f.powf(0.9), 0.0960);
        let c = |z: f32, r: f32, col: Rgb| rz(q.x, q.y, q.z + z, r, r, col);
        b.loft(&[c(0.0, 0.0044, brass()), c(0.0012, 0.0048, brass()), c(0.0340, 0.0046, brass()), c(0.0390, 0.0030, brass()), c(0.0445, 0.0029, brass()), c(0.0445, 0.0028, copper), c(0.0530, 0.0021, copper), c(0.0590, 0.0004, copper)], 8, true, true);
        for z in [0.0120f32, 0.0260] {
            b.cyl(q + v3(0.0, 0.0, z), q + v3(0.0, 0.0, z + 0.0070), 0.0055, 0.0055, 8, metal());
        }
    }

    // Handguard with grooves on its sides
    b.mat(MAT_MOLDED);
    let g = |z: f32, y: f32, rx: f32, r: f32| rz(0.0, y, z, rx, r, p).p(3.2);
    b.loft(&[g(0.2400, 0.0220, 0.0250, 0.0260), g(0.2440, 0.0215, 0.0275, 0.0285), g(0.2700, 0.0200, 0.0300, 0.0300), g(0.4180, 0.0220, 0.0285, 0.0262), g(0.4350, 0.0245, 0.0240, 0.0215), g(0.4400, 0.0260, 0.0205, 0.0180)], 28, true, true);
    for k in 0..9 {
        for s in [-1.0f32, 1.0] {
            detail(&mut b, s, &rect(0.2780 + k as f32 * 0.0160, 0.0200, 0.0060, 0.0260, 0.0024), 0.0220, 0.0310 - k as f32 * 0.00012, mul_rgb(p, 0.75));
        }
    }
    // Barrel, vented heat shield, gas tube with its regulator
    b.mat(MAT_ANODIZED);
    let c = |z: f32, r: f32| rz(0.0, 0.0500, z, r, r, m);
    b.loft(&[c(0.2400, 0.0148), c(0.5500, 0.0140), c(0.5520, 0.0126), c(0.7120, 0.0122)], 22, false, false);
    let shield = [[0.2480f32, 0.0620f32], [0.4400, 0.0620], [0.4440, 0.0680], [0.4380, 0.0745], [0.2500, 0.0745], [0.2460, 0.0690]];
    slab_z(&mut b, &shield, 0.0020, 0.0165, 0.0050, m);
    for k in 0..8 {
        b.rbox(v3(0.0, 0.0744, 0.2640 + k as f32 * 0.0225), v3(0.0170, 0.0014, 0.0140), 0.0005, void());
    }
    b.cyl(v3(0.0, 0.0180, 0.4300), v3(0.0, 0.0180, 0.5760), 0.0088, 0.0088, 16, m);
    b.cyl(v3(0.0, 0.0180, 0.5760), v3(0.0, 0.0180, 0.6000), 0.0112, 0.0104, 14, w);
    b.rbox(v3(0.0, 0.0180, 0.6020), v3(0.0050, 0.0240, 0.0050), 0.0012, w);
    slab_z(&mut b, &[[0.5480, 0.0080], [0.5820, 0.0080], [0.5780, 0.0640], [0.5520, 0.0640]], 0.0040, 0.0135, 0.0030, m);
    // Front sight between two ears
    b.rbox(v3(0.0, 0.0680, 0.5640), v3(0.0200, 0.0100, 0.0200), 0.0020, m);
    for s in [-1.0f32, 1.0] {
        b.rbox_rot(v3(s * 0.0090, 0.0900, 0.5640), v3(0.0030, 0.0380, 0.0150), Quat::from_rotation_z(-s * 0.12), 0.0010, m);
    }
    b.cyl(v3(0.0, 0.0700, 0.5640), v3(0.0, 0.1020, 0.5640), 0.0024, 0.0014, 10, w);
    // Slotted flash hider
    b.loft(&[c(0.7060, 0.0120), c(0.7070, 0.0160), c(0.7120, 0.0172), c(0.7180, 0.0172), c(0.7200, 0.0156), c(0.7770, 0.0156)], 22, true, false);
    for k in 0..6 {
        b.set_xf(Mat4::from_translation(v3(0.0, 0.0500, 0.0)) * Mat4::from_rotation_z(k as f32 / 6.0 * TAU));
        b.rbox(v3(0.0, 0.0153, 0.7470), v3(0.0044, 0.0014, 0.0400), 0.0005, void());
    }
    b.set_xf(Mat4::IDENTITY);
    bore(&mut b, 0.0500, 0.7800, 0.0155, 0.0060, m);
    // Carrying handle, folded to the right
    b.tube(&[v3(0.0, 0.0700, 0.3000), v3(-0.0120, 0.1060, 0.3040), v3(-0.0140, 0.1200, 0.3150), v3(-0.0140, 0.1220, 0.3300)], 0.0046, 0.0046, 10, w);
    b.mat(MAT_MOLDED);
    let h = |z: f32, r: f32| rz(-0.0140, 0.1220, z, r, r, p);
    let mut rings = vec![h(0.3240, 0.0070), h(0.3250, 0.0108)];
    for k in 0..8 {
        let z = 0.3300 + k as f32 * 0.0110;
        rings.extend([h(z, 0.0112), h(z + 0.0070, 0.0112), h(z + 0.0080, 0.0102), h(z + 0.0100, 0.0102)]);
    }
    rings.extend([h(0.4200, 0.0108), h(0.4220, 0.0070)]);
    b.loft(&rings, 16, true, true);

    // Folded bipod: yoke, two telescopic legs and their feet
    b.mat(MAT_ANODIZED);
    b.rbox(v3(0.0, 0.0060, 0.5900), v3(0.0560, 0.0170, 0.0220), 0.0040, m);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.0240, 0.0060, 0.5760), v3(s * 0.0240, 0.0060, 0.6040), 0.0076, 0.0076, 12, w);
        b.tube(&[v3(s * 0.0260, 0.0020, 0.5880), v3(s * 0.0330, -0.0080, 0.4500)], 0.0072, 0.0072, 12, m);
        b.tube(&[v3(s * 0.0330, -0.0080, 0.4500), v3(s * 0.0370, -0.0140, 0.3300)], 0.0052, 0.0052, 10, w);
        b.cyl(v3(s * 0.0328, -0.0078, 0.4540), v3(s * 0.0332, -0.0084, 0.4420), 0.0088, 0.0088, 12, w);
        b.rbox(v3(s * 0.0374, -0.0150, 0.3220), v3(0.0200, 0.0080, 0.0300), 0.0024, m);
    }

    // Fixed stock with an opening, and a ribbed pad
    b.mat(MAT_MOLDED);
    let outer = [[-0.3080f32, -0.0460f32], [-0.2880, -0.0460], [-0.2400, -0.0250], [-0.1700, 0.0020], [-0.0820, 0.0080], [-0.0820, 0.0680], [-0.1300, 0.0700], [-0.3080, 0.0800]];
    let inner = [[-0.2760f32, -0.0140f32], [-0.2600, -0.0140], [-0.2100, 0.0090], [-0.1650, 0.0200], [-0.1650, 0.0330], [-0.2760, 0.0390]];
    pierced(&mut b, &round_poly(&outer, 0.0060, 3), &[round_poly(&inner, 0.0060, 3)], 0.0195, 0.0044, p, edge(p));
    slab_z(&mut b, &[[-0.3240, -0.0480], [-0.3060, -0.0480], [-0.3060, 0.0820], [-0.3200, 0.0820]], 0.0040, 0.0205, 0.0040, rubber());
    for k in 0..13 {
        b.rbox(v3(0.0, -0.0400 + k as f32 * 0.0094, -0.3220), v3(0.0330, 0.0040, 0.0050), 0.0012, mul_rgb(rubber(), 1.2));
    }
    b.mat(MAT_ANODIZED);
    torus(&mut b, v3(0.0220, 0.0400, -0.1000), glam::Vec3::Z, glam::Vec3::Y, 0.0110, 0.0018, 18, w);
    b.cyl(v3(0.0180, 0.0400, -0.1000), v3(0.0220, 0.0400, -0.1000), 0.0040, 0.0040, 10, w);
    optic(&mut b, 0.1170, 0.0900);
    b.finish()
}

// ------------------------------------------------------------------------------- magazines

/// A shape lying on the ground: what was drawn standing falls on its right side.
fn lay(b: &mut MeshBuilder, half: f32) {
    b.set_xf(Mat4::from_translation(v3(0.0, half, 0.0)) * Mat4::from_rotation_z(-FRAC_PI_2));
}

/// Round with its case and its bullet along +Z.
fn round(b: &mut MeshBuilder, at: glam::Vec3, r: f32, len: f32, sides: usize) {
    let c = |z: f32, k: f32, col: Rgb| rz(at.x, at.y, at.z + z * len, r * k, r * k, col);
    let copper = srgb(0.62, 0.36, 0.22);
    b.loft(&[c(0.0, 1.0, brass()), c(0.64, 0.96, brass()), c(0.72, 0.68, copper), c(0.88, 0.50, copper), c(1.0, 0.08, copper)], sides, true, true);
}

/// Straight magazine of a handgun.
pub fn mag_pistol() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    lay(&mut b, 0.0125);
    let q = Quat::from_rotation_x(0.22);
    b.rbox_rot(v3(0.0, 0.0, 0.0), v3(0.0220, 0.1080, 0.0330), q, 0.0036, metal());
    b.rbox_rot(q * v3(0.0, -0.0570, 0.0), v3(0.0250, 0.0080, 0.0420), q, 0.0020, poly());
    for k in 0..5 {
        b.bx_rot(q * v3(0.0, -0.0360 + k as f32 * 0.0160, -0.0060), v3(0.0224, 0.0040, 0.0040), q, void());
    }
    round(&mut b, q * v3(0.0, 0.0560, -0.0150), 0.0048, 0.0290, 8);
    b.finish_grounded()
}

fn long_mag(len: f32, w: f32, d: f32, sweep: f32, col: Rgb) -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    lay(&mut b, w * 1.15);
    curved_mag(&mut b, v3(0.0, len * 0.5, 0.0), len, w, d, sweep, col);
    b.rbox(v3(0.0, len * 0.5, 0.0), v3(w * 1.7, 0.0040, d * 1.7), 0.0010, metal());
    round(&mut b, v3(0.0, len * 0.5 + 0.0050, -d * 0.85), w * 0.42, d * 1.75, 8);
    b.finish_grounded()
}

/// Thin curved magazine of a submachine gun.
pub fn mag_smg() -> MeshData {
    long_mag(0.180, 0.0110, 0.0190, 0.26, metal())
}

/// Curved magazine of a rifle.
pub fn mag_rifle() -> MeshData {
    long_mag(0.165, 0.0125, 0.0310, 0.34, poly())
}

/// Box of a machine gun with the end of its belt out.
pub fn mag_belt() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let c = srgb(0.40, 0.385, 0.275);
    b.rbox(v3(0.0, 0.0600, 0.0), v3(0.1400, 0.1200, 0.1100), 0.0140, c);
    b.rbox(v3(0.0, 0.1220, 0.0), v3(0.1440, 0.0180, 0.1140), 0.0060, mul_rgb(c, 0.8));
    b.rbox(v3(0.0, 0.0700, 0.0560), v3(0.0200, 0.1000, 0.0040), 0.0012, mul_rgb(c, 0.6));
    b.mat(MAT_GUNMETAL);
    for k in 0..6 {
        let f = k as f32 / 5.0;
        round(&mut b, v3(0.0200 + 0.0560 * f, 0.1360 + 0.0080 * (f * 3.1).sin() - 0.0260 * f * f, -0.0300), 0.0048, 0.0600, 6);
    }
    b.finish_grounded()
}

/// Five shotgun shells, two of them standing.
pub fn mag_shells() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let red = srgb(0.58, 0.11, 0.08);
    for (x, z, turn, up) in [(-0.0300f32, 0.0100f32, 0.3f32, false), (0.0, -0.0140, -0.2, false), (0.0300, 0.0120, 1.1, false), (-0.0340, -0.0420, 0.0, true), (0.0260, -0.0440, 0.0, true)] {
        let lie = if up { Quat::from_rotation_x(-FRAC_PI_2) } else { Quat::from_rotation_y(turn) };
        b.set_xf(Mat4::from_rotation_translation(lie, v3(x, if up { 0.0 } else { 0.0112 }, z)));
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(0.0, 0.0, 0.0), v3(0.0, 0.0, 0.0020), 0.0112, 0.0112, 10, brass());
        b.cyl(v3(0.0, 0.0, 0.0020), v3(0.0, 0.0, 0.0180), 0.0102, 0.0102, 10, brass());
        b.mat(MAT_PAINT);
        b.cyl(v3(0.0, 0.0, 0.0180), v3(0.0, 0.0, 0.0640), 0.0100, 0.0098, 10, red);
    }
    b.finish_grounded()
}

/// Three 40 mm grenades.
pub fn mag_grenades() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (olive, gold) = (srgb(0.30, 0.33, 0.21), srgb(0.74, 0.60, 0.20));
    for (x, z, up) in [(-0.0460f32, 0.0f32, true), (0.0020, -0.0160, true), (0.0520, 0.0, false)] {
        let lie = if up { Quat::from_rotation_x(-FRAC_PI_2) } else { Quat::from_rotation_y(0.25) };
        b.set_xf(Mat4::from_rotation_translation(lie, v3(x, if up { 0.0 } else { 0.0200 }, z)));
        let r = |z: f32, r: f32, c: Rgb| rz(0.0, 0.0, z, r, r, c);
        b.loft(&[r(0.0, 0.0205, bright()), r(0.0030, 0.0205, bright()), r(0.0035, 0.0190, bright()), r(0.0450, 0.0190, bright()), r(0.0455, 0.0200, olive), r(0.0700, 0.0198, olive)], 12, true, false);
        b.loft(&[r(0.0700, 0.0198, gold), r(0.0850, 0.0160, gold), r(0.0960, 0.0060, gold)], 12, false, true);
    }
    b.finish_grounded()
}

/// Five loose rounds held by a clip.
pub fn mag_clip() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.0070, -0.0360), v3(0.0660, 0.0120, 0.0100), 0.0014, worn());
    for k in 0..5 {
        round(&mut b, v3(-0.0250 + k as f32 * 0.0125, 0.0070, -0.0370), 0.0057, 0.0780, 8);
    }
    b.finish_grounded()
}

/// Cell of the plasma rifle, with its window lit.
pub fn mag_cell() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    b.rbox(v3(0.0, 0.0250, 0.0), v3(0.0500, 0.0500, 0.1100), 0.0070, metal());
    for z in [-0.0480f32, 0.0480] {
        b.rbox(v3(0.0, 0.0250, z), v3(0.0560, 0.0560, 0.0140), 0.0040, worn());
    }
    b.cyl(v3(0.0, 0.0250, 0.0550), v3(0.0, 0.0250, 0.0640), 0.0120, 0.0100, 12, bright());
    b.mat(MAT_GLOW);
    b.rbox(v3(0.0, 0.0505, 0.0), v3(0.0220, 0.0020, 0.0640), 0.0006, srgb(0.20, 0.75, 1.0));
    b.finish_grounded()
}

/// Fuel bottle of the flamethrower, lying.
pub fn mag_tank() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let red = srgb(0.62, 0.20, 0.14);
    let r = |z: f32, r: f32| rz(0.0, 0.0570, z, r, r, red);
    b.loft(&[r(-0.1200, 0.0180), r(-0.1100, 0.0460), r(-0.0920, 0.0570), r(0.0920, 0.0570), r(0.1100, 0.0460), r(0.1200, 0.0180)], 16, true, true);
    b.cyl(v3(0.0, 0.0570, -0.0160), v3(0.0, 0.0570, 0.0160), 0.0578, 0.0578, 16, srgb(0.80, 0.66, 0.18));
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.0570, 0.1180), v3(0.0, 0.0570, 0.1440), 0.0110, 0.0110, 10, brass());
    b.rbox(v3(0.0, 0.0570, 0.1480), v3(0.0420, 0.0100, 0.0080), 0.0020, metal());
    b.finish_grounded()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::weapons::WeaponKind;

    /// Hands, muzzle flash, tracers and sights are placed by the same numbers in both versions.
    #[test]
    fn detailed_weapons_match_the_anchors_and_their_budget() {
        for (k, m, simple, most) in [
            (WeaponKind::Pistol, pistol(), super::super::weapons::pistol(), 8_000),
            (WeaponKind::Smg, smg(), super::super::weapons::smg(), 12_000),
            (WeaponKind::AssaultRifle, rifle(), super::super::weapons::rifle(), 16_000),
            (WeaponKind::M249, machine_gun(), super::super::weapons::m249(), 16_000),
        ] {
            let tris = m.indices.len() / 3;
            println!("{k:?}: {tris} tris");
            assert!(tris <= most && tris > simple.indices.len() / 3, "{k:?} {tris}");
            let at = |m: &MeshData| m.vertices.iter().map(|v| v.position).collect::<Vec<_>>();
            let (fine, plain) = (at(&m), at(&simple));
            let front = fine.iter().max_by(|a, b| a[2].total_cmp(&b[2])).unwrap();
            let [y, z] = k.muzzle_local();
            assert!((front[2] - z).abs() < 0.002 && (front[1] - y).abs() < 0.022, "{k:?} {front:?}");
            // The same outline, so a change of graphics does not move the gun in the hands.
            for axis in 0..3 {
                let span = |list: &[[f32; 3]]| list.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[axis]), b.max(p[axis])));
                let ((a, b), (c, d)) = (span(&fine), span(&plain));
                assert!((a - c).abs() < 0.022 && (b - d).abs() < 0.022, "{k:?} axis {axis}: {a}..{b} and {c}..{d}");
            }
            if k != WeaponKind::Pistol {
                let [_, py, pz] = k.support_local();
                let low = fine.iter().filter(|p| (p[2] - pz).abs() < 0.015 && p[0].abs() < 0.012).fold(f32::MAX, |a, p| a.min(p[1]));
                assert!((low - py).abs() < 0.024, "{k:?}: underside at {low}, palm at {py}");
            }
        }
    }

    #[test]
    fn magazines_lie_on_the_ground_within_their_budget() {
        for (name, m) in [("pistol", mag_pistol()), ("smg", mag_smg()), ("rifle", mag_rifle()), ("belt", mag_belt()), ("shells", mag_shells()), ("grenades", mag_grenades()), ("clip", mag_clip()), ("cell", mag_cell()), ("tank", mag_tank())] {
            let tris = m.indices.len() / 3;
            println!("{name}: {tris} tris");
            assert!(tris <= 600, "{name} {tris}");
            let low = m.vertices.iter().fold(f32::MAX, |a, v| a.min(v.position[1]));
            assert!(low.abs() < 0.006, "{name} floats or sinks: {low}");
        }
    }
}
