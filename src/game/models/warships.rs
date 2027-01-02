//! Procedural warships for the naval fleet: fast stealth corvette (~36 m), heavy destroyer (~62 m)
//! with a marked stern helicopter landing pad, rotating naval deck turret, and walkable deck specs.
//! Bows and barrels point to +Z; +Y is up; the waterline sits at y = 0.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Walkable deck layout, turret barbette pivots, and optional helipad in ship-local space.
#[derive(Copy, Clone, Debug)]
pub struct WarshipDeckSpec {
    /// Walkable main deck X bounds `(min_x, max_x)` in meters.
    pub deck_x: (f32, f32),
    /// Walkable main deck Z bounds `(min_z, max_z)` in meters (`+Z` forward).
    pub deck_z: (f32, f32),
    /// Main deck walkable surface elevation (`+Y` up, waterline at `y = 0`).
    pub deck_y: f32,
    /// Bridge interior / helm portal position in local space.
    pub bridge_portal: Vec3,
    /// Rotating turret barbette pivot positions in local space.
    pub turret_mounts: &'static [Vec3],
    /// Optional stern helicopter landing pad `(center_local, radius)`.
    pub helipad: Option<(Vec3, f32)>,
}

const CORVETTE_TURRET_MOUNTS: &[Vec3] = &[Vec3::new(0.0, 3.25, 11.0)];
const DESTROYER_TURRET_MOUNTS: &[Vec3] = &[
    Vec3::new(0.0, 4.35, 19.5),
    Vec3::new(0.0, 4.35, -13.5),
];

/// Deck specification for the ~36 m fast stealth corvette.
pub const CORVETTE_DECK: WarshipDeckSpec = WarshipDeckSpec {
    deck_x: (-3.2, 3.2),
    deck_z: (-16.8, 13.5),
    deck_y: 2.8,
    bridge_portal: Vec3::new(0.0, 2.8, 0.2),
    turret_mounts: CORVETTE_TURRET_MOUNTS,
    helipad: None,
};

/// Deck specification for the ~62 m heavy destroyer with stern helipad.
pub const DESTROYER_DECK: WarshipDeckSpec = WarshipDeckSpec {
    deck_x: (-4.8, 4.8),
    deck_z: (-29.5, 23.0),
    deck_y: 3.8,
    bridge_portal: Vec3::new(0.0, 3.8, 3.5),
    turret_mounts: DESTROYER_TURRET_MOUNTS,
    helipad: Some((Vec3::new(0.0, 3.85, -24.5), 4.6)),
};

/// Builds a double-sided hull shell from `(z, half_beam_wl, half_beam_deck, draft)` stations.
fn add_hull_shell(
    b: &mut MeshBuilder,
    sections: &[(f32, f32, f32, f32)],
    deck_y: f32,
    mid_y: f32,
    hull_col: Rgb,
    below_col: Rgb,
    band_col: Rgb,
) {
#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

    let ring = |s: (f32, f32, f32, f32)| {
        let (z, w, t, d) = s;
        [
            v3(0.0, -d, z),
            v3(-w * 0.60, -d * 0.94, z),
            v3(-w * 0.94, -d * 0.48, z),
            v3(-w, 0.35, z),
            v3(-lerp(w, t, 0.48), mid_y, z),
            v3(-t, deck_y - 0.12, z),
        ]
    };

    for pair in sections.windows(2) {
        let (a, c) = (ring(pair[0]), ring(pair[1]));
        for k in 0..5 {
            let col = if k < 3 { below_col } else { hull_col };
            for s in [1.0f32, -1.0] {
                let m = |p: Vec3| v3(p.x * s, p.y, p.z);
                let n = if k == 0 {
                    v3(-s * 0.2, -1.0, 0.0)
                } else {
                    v3(-s, 0.0, 0.0)
                };
                b.quad([m(a[k]), m(c[k]), m(c[k + 1]), m(a[k + 1])], col, n);
            }
        }
        // Dark waterline boot-topping band
        for s in [1.0f32, -1.0] {
            let at = |q: (f32, f32, f32, f32), y: f32| {
                v3(-s * (q.1 + 0.03 + (y - 0.35).max(0.0) * 0.04), y, q.0)
            };
            b.quad(
                [at(pair[0], -0.05), at(pair[1], -0.05), at(pair[1], 0.38), at(pair[0], 0.38)],
                band_col,
                v3(-s, 0.0, 0.0),
            );
        }
    }

    // Stern transom
    let stern = ring(sections[0]);
    for k in 0..5 {
        let (p, q) = (stern[k], stern[k + 1]);
        b.quad(
            [p, v3(-p.x, p.y, p.z), v3(-q.x, q.y, q.z), q],
            if k < 3 { below_col } else { hull_col },
            v3(0.0, 0.0, -1.0),
        );
    }
}

/// Adds twin rudders, shafts, and simplified propellers under the stern.
fn add_propulsion(b: &mut MeshBuilder, stern_z: f32, x_off: f32, y_depth: f32, scale: f32, col: Rgb, brass: Rgb) {
    for s in [-1.0f32, 1.0] {
        let x = s * x_off;
        b.bx(v3(x, y_depth + 0.35 * scale, stern_z + 1.2 * scale), v3(0.22 * scale, 1.4 * scale, 1.2 * scale), col);
        let p_aft = v3(x * 0.85, y_depth, stern_z + 2.5 * scale);
        let p_fwd = v3(x * 0.85, y_depth + 0.35 * scale, stern_z + 6.2 * scale);
        b.cyl(p_aft, p_fwd, 0.16 * scale, 0.16 * scale, 6, col);
        b.cyl(p_aft - v3(0.0, 0.0, 0.25 * scale), p_aft + v3(0.0, 0.0, 0.25 * scale), 0.72 * scale, 0.72 * scale, 8, brass);
    }
}

/// Adds a horizontal line strip on a deck surface at `y`.
fn deck_stripe(b: &mut MeshBuilder, p: Vec3, q: Vec3, w: f32, col: Rgb) {
    let dir = Vec3::new(q.x - p.x, 0.0, q.z - p.z);
    let len = dir.length();
    if len < 1e-4 {
        return;
    }
    let side = Vec3::new(-dir.z / len, 0.0, dir.x / len) * (w * 0.5);
    b.quad([p - side, p + side, q + side, q - side], col, Vec3::Y);
}

/// Fast multi-crew stealth naval corvette (~36 m long) with angular superstructure,
/// bridge windows, fore deck turret barbette, radar mast, and aft boat bay.
pub fn corvette_hull() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let hull = srgb(0.41, 0.45, 0.49);
    let hull_dark = mul_rgb(hull, 0.82);
    let hull_light = mul_rgb(hull, 1.08);
    let below = srgb(0.32, 0.12, 0.10);
    let band = srgb(0.08, 0.09, 0.10);
    let deck = srgb(0.24, 0.26, 0.28);
    let glass = srgb(0.07, 0.11, 0.15);
    let metal = srgb(0.20, 0.22, 0.24);
    let brass = srgb(0.62, 0.48, 0.22);
    let white = srgb(0.86, 0.86, 0.82);
    let deck_y = CORVETTE_DECK.deck_y;

    // -------------------------------------------------------------------------
    // Hull shell (~36 m long, z = -18.0 to +18.0)
    // -------------------------------------------------------------------------
    let sections: [(f32, f32, f32, f32); 8] = [
        (-18.0, 3.0, 3.9, 1.2),
        (-14.5, 3.6, 4.3, 1.8),
        (-7.5, 3.9, 4.5, 2.2),
        (2.0, 3.8, 4.4, 2.2),
        (8.5, 3.1, 3.8, 2.0),
        (13.0, 2.0, 2.7, 1.7),
        (16.2, 0.8, 1.3, 1.3),
        (18.0, 0.12, 0.22, 0.6),
    ];
    add_hull_shell(&mut b, &sections, deck_y, 1.45, hull, below, band);
    add_propulsion(&mut b, -18.0, 1.6, -1.45, 0.85, below, brass);

    // Main walkable deck slab & bow cap
    b.mat(MAT_CONCRETE);
    b.bx(v3(0.0, deck_y - 0.18, -2.2), v3(7.6, 0.36, 30.8), deck);
    b.mat(MAT_PLAIN);
    // Tapered fore deck wedge
    let bow_l = v3(-3.6, deck_y - 0.04, 13.0);
    let bow_r = v3(3.6, deck_y - 0.04, 13.0);
    let bow_tip = v3(0.0, deck_y + 0.12, 17.95);
    b.quad([bow_l, bow_r, bow_tip, bow_l], deck, Vec3::Y);
    b.quad([bow_l, bow_r, bow_tip, bow_l], hull_dark, Vec3::NEG_Y);

    // Angled stealth bulwark coamings along deck sides
    for s in [-1.0f32, 1.0] {
        b.bx_rot(
            v3(s * 3.88, deck_y + 0.42, -2.2),
            v3(0.22, 0.88, 29.5),
            Quat::from_rotation_z(s * 0.24),
            hull,
        );
        b.bx(v3(s * 3.65, deck_y + 0.05, -2.2), v3(0.14, 0.04, 29.5), white);
    }

    // -------------------------------------------------------------------------
    // Fore deck turret barbette (matches CORVETTE_DECK.turret_mounts[0])
    // -------------------------------------------------------------------------
    let tm = CORVETTE_DECK.turret_mounts[0];
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(tm.x, deck_y - 0.02, tm.z), v3(tm.x, tm.y, tm.z), 1.48, 1.28, 14, hull_dark);
    b.cyl(v3(tm.x, tm.y - 0.08, tm.z), v3(tm.x, tm.y + 0.04, tm.z), 1.32, 1.18, 14, metal);

    // -------------------------------------------------------------------------
    // Stealth angular superstructure (tumblehome deckhouse, z = -10.5 to +6.5)
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    b.bx(v3(0.0, deck_y + 1.15, -2.0), v3(6.2, 2.3, 15.8), hull);
    // Sloped stealth side fairings
    for s in [-1.0f32, 1.0] {
        b.bx_rot(
            v3(s * 3.25, deck_y + 1.10, -2.0),
            v3(0.32, 2.55, 15.6),
            Quat::from_rotation_z(s * 0.26),
            hull_light,
        );
        // Side doors for deck access
        b.bx(v3(s * 3.16, deck_y + 0.95, 0.2), v3(0.12, 1.9, 1.0), hull_dark);
    }
    // Sloped forward glacis wall
    b.bx_rot(
        v3(0.0, deck_y + 1.20, 6.2),
        v3(5.8, 2.45, 1.2),
        Quat::from_rotation_x(-0.28),
        hull_light,
    );

    // -------------------------------------------------------------------------
    // Bridge deck & wrap-around tinted windows
    // -------------------------------------------------------------------------
    let bridge_y = deck_y + 3.25;
    b.rbox(v3(0.0, bridge_y, 1.6), v3(5.4, 2.0, 6.8), 0.14, hull);
    // Bridge window band (front & sides)
    b.mat(MAT_GUNMETAL);
    b.bx(v3(0.0, bridge_y + 0.35, 5.02), v3(4.9, 0.85, 0.12), glass);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 2.72, bridge_y + 0.35, 2.8), v3(0.12, 0.85, 4.1), glass);
        // Bridge wing extensions
        b.mat(MAT_PAINT);
        b.bx(v3(s * 3.15, bridge_y - 0.15, 3.0), v3(0.95, 0.18, 2.4), hull_dark);
        b.mat(MAT_GUNMETAL);
    }
    // Window mullions
    b.mat(MAT_PAINT);
    for x in [-1.6f32, 0.0, 1.6] {
        b.bx(v3(x, bridge_y + 0.35, 5.06), v3(0.14, 0.90, 0.14), hull_dark);
    }
    // Brow overhang above bridge glass
    b.bx(v3(0.0, bridge_y + 0.95, 1.85), v3(5.7, 0.22, 7.2), hull_dark);

    // -------------------------------------------------------------------------
    // Integrated stealth mast & radar assembly
    // -------------------------------------------------------------------------
    b.rbox_rot(
        v3(0.0, bridge_y + 2.8, 0.6),
        v3(1.8, 3.8, 2.4),
        Quat::from_rotation_x(-0.10),
        0.10,
        hull_light,
    );
    b.mat(MAT_GUNMETAL);
    // Main mast pole
    b.cyl(v3(0.0, bridge_y + 4.4, 0.5), v3(0.0, bridge_y + 7.6, 0.4), 0.26, 0.10, 8, metal);
    // Cross yardarms
    b.bx(v3(0.0, bridge_y + 5.8, 0.45), v3(3.4, 0.14, 0.14), metal);
    // Rotating flat radar bar
    b.bx_rot(
        v3(0.0, bridge_y + 4.9, 0.85),
        v3(2.8, 0.26, 0.28),
        Quat::from_rotation_y(0.35),
        white,
    );
    // Forward radome
    b.blob(v3(0.0, bridge_y + 1.65, 3.3), v3(0.68, 0.62, 0.68), 2.0, Quat::IDENTITY, 10, white);

    // Twin angled exhaust stacks behind mast
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.bx_rot(v3(s * 1.65, bridge_y + 0.6, -4.6), v3(1.15, 2.2, 2.4), Quat::from_rotation_z(s * 0.16), hull_dark);
        b.mat(MAT_GUNMETAL);
        b.bx(v3(s * 1.75, bridge_y + 1.72, -4.6), v3(0.85, 0.16, 1.6), band);
        b.mat(MAT_PAINT);
    }

    // -------------------------------------------------------------------------
    // Aft RHIB boat bay & stern launch ramp
    // -------------------------------------------------------------------------
    b.bx(v3(0.0, deck_y + 0.65, -13.2), v3(5.6, 1.3, 6.4), hull_dark);
    b.mat(MAT_PLAIN);
    // Recessed dark launch bay well
    b.bx(v3(0.0, deck_y + 0.22, -14.2), v3(3.1, 0.36, 4.9), band);
    // Stern slipway ramp
    b.bx_rot(
        v3(0.0, deck_y - 0.12, -16.9),
        v3(2.9, 0.22, 2.6),
        Quat::from_rotation_x(0.34),
        metal,
    );
    // Side boat bay coamings & twin davit arms
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 1.9, deck_y + 1.3, -12.4), v3(s * 1.9, deck_y + 2.4, -12.4), 0.12, 0.10, 6, metal);
        b.cyl(v3(s * 1.9, deck_y + 2.35, -12.4), v3(s * 0.9, deck_y + 2.15, -13.8), 0.08, 0.07, 6, metal);
    }

    // Navigation lights (port red, starboard green, masthead white)
    b.mat(MAT_GLOW);
    b.bx(v3(-3.65, bridge_y - 0.02, 3.8), v3(0.18, 0.18, 0.26), [1.0, 0.08, 0.06]);
    b.bx(v3(3.65, bridge_y - 0.02, 3.8), v3(0.18, 0.18, 0.26), [0.10, 1.0, 0.22]);
    b.bx(v3(0.0, bridge_y + 7.65, 0.4), v3(0.18, 0.18, 0.18), [1.0, 0.96, 0.84]);

    b.finish()
}

/// Heavy surface warship destroyer (~62 m long) with walkable main deck, multi-tier bridge island,
/// fore & aft turret barbettes, VLS missile deck, CIWS mounts, and a marked stern helipad.
pub fn destroyer_hull() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let hull = srgb(0.39, 0.43, 0.47);
    let hull_dark = mul_rgb(hull, 0.80);
    let hull_light = mul_rgb(hull, 1.08);
    let below = srgb(0.31, 0.12, 0.10);
    let band = srgb(0.07, 0.08, 0.09);
    let deck = srgb(0.22, 0.24, 0.26);
    let pad_dark = srgb(0.16, 0.17, 0.19);
    let glass = srgb(0.07, 0.11, 0.15);
    let metal = srgb(0.20, 0.22, 0.24);
    let brass = srgb(0.62, 0.48, 0.22);
    let white = srgb(0.88, 0.88, 0.84);
    let yellow = srgb(0.86, 0.66, 0.14);
    let deck_y = DESTROYER_DECK.deck_y;

    // -------------------------------------------------------------------------
    // Hull shell (~62 m long, z = -31.0 to +31.0)
    // -------------------------------------------------------------------------
    let sections: [(f32, f32, f32, f32); 10] = [
        (-31.0, 4.4, 5.6, 1.8),
        (-25.0, 5.2, 6.2, 2.8),
        (-16.0, 5.8, 6.7, 3.4),
        (-5.0, 6.0, 6.8, 3.5),
        (6.0, 5.8, 6.7, 3.5),
        (14.0, 4.9, 5.9, 3.3),
        (20.5, 3.5, 4.6, 3.0),
        (25.5, 2.0, 2.9, 2.5),
        (29.0, 0.8, 1.4, 1.9),
        (31.0, 0.15, 0.25, 0.8),
    ];
    add_hull_shell(&mut b, &sections, deck_y, 2.0, hull, below, band);
    // Bow sonar bulb & twin propulsion
    b.blob(v3(0.0, -2.0, 29.2), v3(0.95, 1.05, 3.2), 2.0, Quat::IDENTITY, 10, below);
    add_propulsion(&mut b, -31.0, 2.6, -2.2, 1.25, below, brass);

    // Walkable main deck slab
    b.mat(MAT_CONCRETE);
    b.bx(v3(0.0, deck_y - 0.20, -3.8), v3(11.6, 0.40, 53.5), deck);
    b.mat(MAT_PLAIN);
    // Tapered bow deck wedge
    let bow_l = v3(-5.5, deck_y - 0.04, 22.8);
    let bow_r = v3(5.5, deck_y - 0.04, 22.8);
    let bow_tip = v3(0.0, deck_y + 0.16, 30.95);
    b.quad([bow_l, bow_r, bow_tip, bow_l], deck, Vec3::Y);
    b.quad([bow_l, bow_r, bow_tip, bow_l], hull_dark, Vec3::NEG_Y);

    // Side deck coamings & safety edge lines
    for s in [-1.0f32, 1.0] {
        b.bx_rot(
            v3(s * 5.95, deck_y + 0.48, -3.8),
            v3(0.28, 1.0, 51.5),
            Quat::from_rotation_z(s * 0.22),
            hull,
        );
        b.bx(v3(s * 5.35, deck_y + 0.04, -3.8), v3(0.18, 0.04, 51.5), white);
    }

    // -------------------------------------------------------------------------
    // Fore & aft turret barbettes (matches DESTROYER_DECK.turret_mounts)
    // -------------------------------------------------------------------------
    b.mat(MAT_GUNMETAL);
    for &tm in DESTROYER_DECK.turret_mounts {
        b.cyl(v3(tm.x, deck_y - 0.02, tm.z), v3(tm.x, tm.y, tm.z), 1.85, 1.58, 14, hull_dark);
        b.cyl(v3(tm.x, tm.y - 0.10, tm.z), v3(tm.x, tm.y + 0.04, tm.z), 1.62, 1.46, 14, metal);
    }

    // -------------------------------------------------------------------------
    // Fore deck VLS (Vertical Launching System) missile cell grid (z = 11.2..16.2)
    // -------------------------------------------------------------------------
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, deck_y + 0.18, 13.7), v3(4.6, 0.36, 5.2), hull_dark);
    for row in 0..4 {
        for col_i in 0..6 {
            let x = -1.75 + col_i as f32 * 0.70;
            let z = 12.15 + row as f32 * 1.02;
            b.bx(v3(x, deck_y + 0.38, z), v3(0.56, 0.08, 0.82), metal);
        }
    }

    // -------------------------------------------------------------------------
    // Multi-tier bridge island (z = -10.5 to +9.5)
    // -------------------------------------------------------------------------
    b.mat(MAT_PAINT);
    // Tier 1: main operations deckhouse
    b.rbox(v3(0.0, deck_y + 1.55, -0.5), v3(9.4, 3.1, 19.6), 0.22, hull);
    // Tier 2: CIC & phased-array radar deckhouse
    b.rbox(v3(0.0, deck_y + 4.35, 1.2), v3(7.4, 2.7, 13.8), 0.18, hull_light);
    // Flat hexagonal phased-array radar panels on Tier 2
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.bx_rot(v3(s * 3.15, deck_y + 4.4, 6.2), v3(2.2, 1.9, 0.16), Quat::from_rotation_y(s * 0.78), srgb(0.32, 0.34, 0.36));
        b.bx_rot(v3(s * 3.15, deck_y + 4.4, -3.6), v3(2.2, 1.9, 0.16), Quat::from_rotation_y(-s * 0.78), srgb(0.32, 0.34, 0.36));
    }

    // Tier 3: bridge & wings
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, deck_y + 6.75, 3.8), v3(6.6, 2.2, 6.8), 0.16, hull);
    b.mat(MAT_GUNMETAL);
    // Wrap-around bridge glass
    b.bx(v3(0.0, deck_y + 7.1, 7.22), v3(6.0, 0.92, 0.14), glass);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 3.32, deck_y + 7.1, 4.9), v3(0.14, 0.92, 4.4), glass);
        b.mat(MAT_PAINT);
        b.bx(v3(s * 3.9, deck_y + 6.5, 5.1), v3(1.4, 0.22, 2.8), hull_dark);
        // Side access doors
        b.bx(v3(s * 4.74, deck_y + 1.1, 3.5), v3(0.14, 2.1, 1.2), hull_dark);
        b.mat(MAT_GUNMETAL);
    }
    b.mat(MAT_PAINT);
    for x in [-2.0f32, -0.65, 0.65, 2.0] {
        b.bx(v3(x, deck_y + 7.1, 7.27), v3(0.16, 0.98, 0.16), hull_dark);
    }
    b.bx(v3(0.0, deck_y + 7.9, 4.0), v3(7.0, 0.24, 7.2), hull_dark);

    // -------------------------------------------------------------------------
    // Integrated stealth mast & twin exhaust funnels
    // -------------------------------------------------------------------------
    b.rbox_rot(v3(0.0, deck_y + 10.6, 2.6), v3(2.2, 5.6, 2.8), Quat::from_rotation_x(-0.08), 0.12, hull_light);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, deck_y + 13.0, 2.5), v3(0.0, deck_y + 17.5, 2.4), 0.34, 0.12, 8, metal);
    b.bx(v3(0.0, deck_y + 15.2, 2.45), v3(4.6, 0.18, 0.18), metal);
    b.bx_rot(v3(0.0, deck_y + 13.6, 2.9), v3(3.8, 0.32, 0.34), Quat::from_rotation_y(-0.35), white);
    b.blob(v3(0.0, deck_y + 8.7, 5.4), v3(0.82, 0.76, 0.82), 2.0, Quat::IDENTITY, 10, white);

    // Twin angled exhaust funnels
    b.mat(MAT_PAINT);
    for z in [-2.8f32, -7.2] {
        b.bx_rot(v3(0.0, deck_y + 5.6, z), v3(3.6, 3.6, 3.2), Quat::from_rotation_x(-0.18), hull_dark);
        b.mat(MAT_GUNMETAL);
        b.bx(v3(0.0, deck_y + 7.35, z - 0.3), v3(2.8, 0.22, 2.2), band);
        b.mat(MAT_PAINT);
    }

    // -------------------------------------------------------------------------
    // Twin CIWS (Close-In Weapon System) mounts: fore bridge shelf & aft hangar roof
    // -------------------------------------------------------------------------
    for pos in [v3(0.0, deck_y + 5.7, 8.6), v3(0.0, deck_y + 3.15, -10.8)] {
        b.mat(MAT_GUNMETAL);
        b.cyl(pos, pos + v3(0.0, 0.55, 0.0), 0.68, 0.58, 10, metal);
        b.mat(MAT_PAINT);
        b.cyl(pos + v3(0.0, 0.55, 0.0), pos + v3(0.0, 1.85, 0.0), 0.44, 0.34, 10, white);
        b.blob(pos + v3(0.0, 1.85, 0.0), v3(0.36, 0.42, 0.36), 2.0, Quat::IDENTITY, 8, white);
        b.mat(MAT_GUNMETAL);
        let dir = if pos.z > 0.0 { 1.0 } else { -1.0 };
        b.cyl(pos + v3(0.0, 0.95, 0.35 * dir), pos + v3(0.0, 1.05, 1.55 * dir), 0.11, 0.09, 6, band);
    }

    // Aft helicopter hangar door facing the stern landing pad
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, deck_y + 1.55, -10.32), v3(5.8, 2.5, 0.16), band);
    for x in [-1.8f32, 0.0, 1.8] {
        b.bx(v3(x, deck_y + 1.55, -10.42), v3(0.14, 2.5, 0.08), metal);
    }

    // -------------------------------------------------------------------------
    // Marked stern helicopter landing pad (matches DESTROYER_DECK.helipad)
    // -------------------------------------------------------------------------
    if let Some((center, radius)) = DESTROYER_DECK.helipad {
        let py = center.y;
        // Non-skid octagonal/circular pad mat slightly above main deck
        b.mat(MAT_CONCRETE);
        b.cyl(v3(center.x, deck_y - 0.04, center.z), v3(center.x, py, center.z), radius + 0.35, radius + 0.35, 16, pad_dark);

        b.mat(MAT_PLAIN);
        let mark_y = py + 0.03;
        // Outer yellow landing circle (24 segments)
        for k in 0..24 {
            let a0 = k as f32 * (TAU / 24.0);
            let a1 = (k + 1) as f32 * (TAU / 24.0);
            let p = v3(center.x + a0.cos() * (radius - 0.18), mark_y, center.z + a0.sin() * (radius - 0.18));
            let q = v3(center.x + a1.cos() * (radius - 0.18), mark_y, center.z + a1.sin() * (radius - 0.18));
            deck_stripe(&mut b, p, q, 0.28, yellow);
        }
        // Bold white "H" centered on the pad
        for s in [-1.0f32, 1.0] {
            deck_stripe(
                &mut b,
                v3(center.x + s * 1.15, mark_y, center.z - 1.9),
                v3(center.x + s * 1.15, mark_y, center.z + 1.9),
                0.44,
                white,
            );
        }
        deck_stripe(
            &mut b,
            v3(center.x - 1.15, mark_y, center.z),
            v3(center.x + 1.15, mark_y, center.z),
            0.44,
            white,
        );
        // Forward approach line toward hangar door
        deck_stripe(
            &mut b,
            v3(center.x, mark_y, center.z + radius - 0.3),
            v3(center.x, mark_y, -10.8),
            0.22,
            yellow,
        );
        // Illuminated perimeter deck lights
        b.mat(MAT_GLOW);
        for k in 0..8 {
            let a = k as f32 * (TAU / 8.0) + TAU / 16.0;
            let lx = center.x + a.cos() * (radius + 0.18);
            let lz = center.z + a.sin() * (radius + 0.18);
            b.bx(v3(lx, py + 0.08, lz), v3(0.20, 0.12, 0.20), [0.15, 1.0, 0.32]);
        }
    }

    // Navigation lights (port red, starboard green, masthead white)
    b.mat(MAT_GLOW);
    b.bx(v3(-4.65, deck_y + 6.65, 6.2), v3(0.20, 0.20, 0.28), [1.0, 0.08, 0.06]);
    b.bx(v3(4.65, deck_y + 6.65, 6.2), v3(0.20, 0.20, 0.28), [0.10, 1.0, 0.22]);
    b.bx(v3(0.0, deck_y + 17.6, 2.4), v3(0.22, 0.22, 0.22), [1.0, 0.96, 0.84]);

    b.finish()
}

/// Rotating naval deck cannon turret centered at its barbette pivot (`0, 0, 0`), barrel pointing +Z.
pub fn naval_turret() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let hull = srgb(0.41, 0.45, 0.49);
    let hull_dark = mul_rgb(hull, 0.78);
    let hull_light = mul_rgb(hull, 1.08);
    let gun = srgb(0.22, 0.24, 0.26);
    let muzzle = srgb(0.10, 0.11, 0.12);

    // Base turret ring skirt sitting flush on barbette
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, -0.06, 0.0), v3(0.0, 0.22, 0.0), 1.38, 1.34, 14, gun);

    // Main stealth faceted cupola housing
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, 0.86, -0.18), v3(2.36, 1.32, 3.05), 0.14, hull);
    // Sloped stealth front glacis & side cheeks
    b.bx_rot(v3(0.0, 0.86, 1.48), v3(1.96, 1.24, 0.92), Quat::from_rotation_x(-0.42), hull_light);
    for s in [-1.0f32, 1.0] {
        b.bx_rot(v3(s * 1.22, 0.82, -0.15), v3(0.24, 1.28, 2.85), Quat::from_rotation_z(s * 0.22), hull_light);
    }
    // Rear bustle / ammo handling box
    b.rbox(v3(0.0, 0.94, -1.78), v3(1.92, 1.02, 0.95), 0.10, hull_dark);

    // Gun mantlet collar & elevated cannon barrel (+Z)
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.92, 1.82), v3(0.86, 0.62, 0.56), 0.08, gun);
    // Recoil sleeve
    b.cyl(v3(0.0, 0.92, 1.98), v3(0.0, 0.92, 2.95), 0.24, 0.20, 12, gun);
    // Main long gun barrel
    b.cyl(v3(0.0, 0.92, 2.90), v3(0.0, 0.92, 5.75), 0.16, 0.12, 12, gun);
    // Bore evacuator / thermal sleeve
    b.cyl(v3(0.0, 0.92, 3.70), v3(0.0, 0.92, 4.45), 0.21, 0.21, 12, hull_dark);
    // Muzzle brake ring
    b.cyl(v3(0.0, 0.92, 5.65), v3(0.0, 0.92, 5.95), 0.17, 0.16, 12, muzzle);

    // Side EO fire-control optic pod & roof hatch
    b.mat(MAT_PAINT);
    b.rbox(v3(0.82, 1.62, 0.65), v3(0.46, 0.36, 0.52), 0.06, hull_dark);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.82, 1.62, 0.88), v3(0.82, 1.62, 0.98), 0.10, 0.10, 8, muzzle);
    // Top maintenance hatch
    b.cyl(v3(-0.48, 1.52, -0.45), v3(-0.48, 1.60, -0.45), 0.38, 0.38, 10, hull_dark);
    // Side smoke grenade discharger clusters
    for s in [-1.0f32, 1.0] {
        for i in 0..2 {
            let z = 0.25 + i as f32 * 0.28;
            b.cyl(
                v3(s * 1.24, 1.16, z),
                v3(s * 1.48, 1.32, z + 0.18),
                0.055,
                0.055,
                6,
                muzzle,
            );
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
    fn warship_meshes_and_deck_specs_are_valid() {
        assert_valid_mesh("corvette_hull", &corvette_hull(), 3499);
        assert_valid_mesh("destroyer_hull", &destroyer_hull(), 4499);
        assert_valid_mesh("naval_turret", &naval_turret(), 899);
        assert!(DESTROYER_DECK.helipad.is_some());
    }
}
