//! WALL STREET: a crossing of Manhattan held by the army. The outpost of sandbags closes the avenue,
//! the gate of the checkpoint is behind it, and the infected come through the dead traffic from the
//! avenue, the cross street and the streets around the blocks.
use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::city::{push_block, push_raw};
use super::{push_prop, Fire, Siren, SirenKind, SpillLight, StaticProp, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::insertion::Insertion;
use crate::game::models::checkpoint::{BAGS, BARRIER_LEN, GATE, WALL};
use crate::game::models::downtown::{AD_BLOCK, AVE_HALF, BROWNSTONE, CROSS, DECO, EXCHANGE, EXCHANGE_CURB, MASONRY, NORTH, OFFICE, SIDE, SIDEWALK, TENEMENT, TOWER_SLAB};
use crate::game::models::traffic::{CAR, CARGO, HUMVEE, LIGHT_BAR};
use crate::game::models::{landing, terrain_height};

const PI: f32 = std::f32::consts::PI;
const FRAC_PI_2: f32 = std::f32::consts::FRAC_PI_2;
pub const ARENA: f32 = 96.0;
/// The cars are a bit larger than life, like the soldiers around them.
const CAR_SCALE: f32 = 1.10;
const WHITE: [f32; 4] = [1.0; 4];
/// Line of the gate.
const GATE_Z: f32 = -46.0;

fn size_of(mesh: MeshId) -> Vec3 {
    match mesh {
        MeshId::Tenement => TENEMENT,
        MeshId::Brownstone => BROWNSTONE,
        MeshId::Masonry => MASONRY,
        MeshId::OfficeRibs => OFFICE,
        MeshId::AdBlock => AD_BLOCK,
        MeshId::Exchange => EXCHANGE,
        MeshId::SkylineDeco => DECO,
        _ => TOWER_SLAB,
    }
}

/// Building with the middle of its front at `at`, looking to `yaw`.
fn building(props: &mut Vec<StaticProp>, mesh: MeshId, at: Vec2, yaw: f32, tint: [f32; 4]) {
    let s = size_of(mesh);
    let rot = Quat::from_rotation_y(yaw);
    let pos = Vec3::new(at.x, terrain_height(at.x, at.y), at.y);
    let center = pos + rot * Vec3::new(0.0, s.y * 0.5, -s.z * 0.5);
    push_raw(props, mesh, pos, rot, Vec3::ONE, tint, None, false, s.length() * 0.5 + 6.0, center);
}

/// Buildings side by side from `from` along `dir`, all looking to `yaw`.
pub(super) fn row(props: &mut Vec<StaticProp>, rng: &mut StdRng, from: Vec2, dir: Vec2, yaw: f32, list: &[MeshId]) {
    let mut u = 0.0;
    for &mesh in list {
        let w = size_of(mesh).x;
        let k = rng.gen_range(0.86..1.10);
        building(props, mesh, from + dir * (u + w * 0.5), yaw, [k, k * rng.gen_range(0.96..1.02), k * rng.gen_range(0.94..1.02), 1.0]);
        u += w;
    }
}

pub(super) fn far(props: &mut Vec<StaticProp>, mesh: MeshId, at: Vec2, scale: Vec3, yaw: f32, tint: [f32; 4]) {
    let s = size_of(mesh) * scale;
    push_raw(props, mesh, Vec3::new(at.x, 0.0, at.y), Quat::from_rotation_y(yaw), scale, tint, None, false, s.length() * 0.5 + 10.0, Vec3::new(at.x, s.y * 0.5, at.y));
}

fn buildings(props: &mut Vec<StaticProp>, rng: &mut StdRng) {
    use MeshId::{AdBlock, Brownstone, Exchange, Masonry, OfficeRibs, RoofBillboard, SkylineDeco, SkylineSlab, Tenement, TowerCrane};
    let lot = AVE_HALF + SIDEWALK;
    // Edges of the lots: south and north of the cross street, and of the north street
    let (s, m0, m1, n) = (CROSS.0 - CROSS.1 - SIDEWALK, CROSS.0 + CROSS.1 + SIDEWALK, NORTH.0 - NORTH.1 - SIDEWALK, NORTH.0 + NORTH.1 + SIDEWALK);
    let (inner, outer) = (SIDE.0 - SIDE.1 - SIDEWALK, SIDE.0 + SIDE.1 + SIDEWALK);
    let (east, west) = (Vec2::X, Vec2::NEG_X);

    // The avenue south of the crossing
    row(props, rng, Vec2::new(lot, s), Vec2::NEG_Y, -FRAC_PI_2, &[Tenement, Brownstone, Tenement, Masonry, Brownstone, Tenement, Masonry]);
    row(props, rng, Vec2::new(-lot, s), Vec2::NEG_Y, FRAC_PI_2, &[Masonry, OfficeRibs, Tenement, Brownstone, OfficeRibs]);
    push_prop(props, RoofBillboard, Vec2::new(lot + 1.6, s - 8.0), -FRAC_PI_2, Vec3::ONE, WHITE, None, false);
    lift(props, 22.0);
    push_prop(props, RoofBillboard, Vec2::new(lot + 1.6, s - 38.0), -FRAC_PI_2, Vec3::ONE, WHITE, None, false);
    lift(props, 22.0);
    // South side of the cross street
    row(props, rng, Vec2::new(lot + TENEMENT.z, s), east, 0.0, &[Masonry, Tenement, OfficeRibs]);
    row(props, rng, Vec2::new(-lot - MASONRY.z, s), west, 0.0, &[OfficeRibs, Tenement, Brownstone]);
    // Blocks between the two streets: the blind wall looks at the outpost
    building(props, OfficeRibs, Vec2::new(lot + 17.0, m0), PI, WHITE);
    building(props, AdBlock, Vec2::new(-lot - 17.0, m0), PI, WHITE);
    row(props, rng, Vec2::new(outer, m0), east, PI, &[Masonry, OfficeRibs]);
    row(props, rng, Vec2::new(-outer, m0), west, PI, &[Masonry]);
    // North side of the north street
    row(props, rng, Vec2::new(lot, n), east, PI, &[Masonry, Tenement, Brownstone, OfficeRibs]);
    row(props, rng, Vec2::new(-lot, n), west, PI, &[OfficeRibs, Tenement, Masonry, Brownstone]);
    // Beyond the arena, on the avenue
    row(props, rng, Vec2::new(-29.0, -118.0), east, 0.0, &[Tenement, Masonry, Tenement]);
    row(props, rng, Vec2::new(lot, n + 20.0), Vec2::Y, -FRAC_PI_2, &[OfficeRibs]);
    row(props, rng, Vec2::new(-lot, n + 20.0), Vec2::Y, FRAC_PI_2, &[Masonry]);
    building(props, Exchange, Vec2::new(EXCHANGE_CURB - 13.0, CROSS.0), FRAC_PI_2, WHITE);

    // Solid volumes of the lots
    for (a, b) in [
        ((lot, -150.0), (150.0, s)), ((-150.0, -150.0), (-lot, s)),
        ((lot, m0), (inner, m1)), ((-inner, m0), (-lot, m1)),
        ((outer, m0), (150.0, m1)), ((-150.0, m0), (-outer, m1)),
        ((lot, n), (150.0, 150.0)), ((-150.0, n), (-lot, 150.0)),
    ] {
        push_block(props, Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
    }

    // Skyline: golden in the low sun over the grey streets
    let gold = |k: f32| [1.30 * k, 1.08 * k, 0.80 * k, 1.0];
    let cold = |k: f32| [0.85 * k, 0.95 * k, 1.12 * k, 1.0];
    for (mesh, x, z, h, yaw, tint) in [
        (SkylineDeco, 6.0, 205.0, 1.0, 0.0, gold(1.0)),
        (SkylineSlab, -28.0, 190.0, 1.15, 0.2, gold(0.9)),
        (SkylineDeco, 48.0, 215.0, 0.85, 0.0, gold(0.95)),
        (SkylineSlab, 40.0, 150.0, 0.95, 0.0, cold(0.8)),
        (SkylineSlab, -70.0, 160.0, 1.25, 0.0, cold(0.7)),
        (SkylineDeco, -95.0, 200.0, 0.9, 0.0, gold(0.9)),
        (SkylineSlab, 96.0, 170.0, 1.1, 0.0, gold(0.8)),
        (SkylineSlab, 60.0, -18.0, 0.85, 0.0, cold(0.75)),
        (SkylineSlab, 62.0, -70.0, 1.1, 0.0, cold(0.7)),
        (SkylineSlab, -66.0, -25.0, 1.0, 0.0, cold(0.72)),
        (SkylineSlab, -68.0, -78.0, 0.9, 0.0, cold(0.8)),
        (SkylineDeco, 178.0, 38.0, 0.95, 0.0, gold(1.0)),
        (SkylineSlab, 165.0, 85.0, 0.9, 0.0, gold(0.85)),
        (SkylineSlab, -150.0, 55.0, 1.1, 0.0, cold(0.85)),
        (SkylineSlab, -145.0, 5.0, 1.3, 0.0, cold(0.9)),
        (SkylineDeco, -170.0, 88.0, 0.9, 0.0, gold(0.9)),
        (SkylineDeco, -4.0, -225.0, 0.95, 0.0, gold(0.75)),
        (SkylineSlab, 34.0, -190.0, 1.0, 0.0, cold(0.8)),
    ] {
        far(props, mesh, Vec2::new(x, z), Vec3::new(1.0, h, 1.0), yaw, tint);
    }
    push_raw(props, TowerCrane, Vec3::new(-22.0, 0.0, 158.0), Quat::from_rotation_y(2.2), Vec3::ONE, WHITE, None, false, 80.0, Vec3::new(-22.0, 45.0, 158.0));
}

/// Raises the last prop.
fn lift(props: &mut [StaticProp], y: f32) {
    if let Some(p) = props.last_mut() {
        p.transform.position.y += y;
        p.center.y += y;
        let t = &p.transform;
        p.instance = wiel_engine::types::InstanceRaw::new(glam::Mat4::from_scale_rotation_translation(t.scale, t.rotation, t.position), p.color);
        // Culled as a whole
        p.radius = p.radius.max(10.0);
    }
}

/// What the streets are filled with.
struct Streets {
    props: Vec<StaticProp>,
    sirens: Vec<Siren>,
    fires: Vec<Fire>,
    parked: Vec<(Vec2, f32)>,
}

impl Streets {
    fn vehicle(&mut self, mesh: MeshId, x: f32, z: f32, yaw: f32, color: [f32; 4]) {
        let (size, scale) = match mesh {
            MeshId::Humvee => (HUMVEE, CAR_SCALE),
            MeshId::CargoTruck => (CARGO, 1.05),
            MeshId::Bus => (Vec3::new(3.0, 3.6, 12.5), 1.0),
            MeshId::Ambulance => (Vec3::new(2.2, 2.8, 6.2), 1.1),
            _ => (CAR, CAR_SCALE),
        };
        push_prop(&mut self.props, mesh, Vec2::new(x, z), yaw, Vec3::splat(scale), color, Some(size * scale), true);
        self.parked.push((Vec2::new(x, z), size.z * scale * 0.5));
        let base = Vec3::new(x, terrain_height(x, z), z);
        let rot = Quat::from_rotation_y(yaw);
        let phase = (self.sirens.len() as f32 * 0.37).fract();
        match mesh {
            MeshId::PoliceCruiser => self.sirens.push(Siren { pos: base + rot * LIGHT_BAR * scale, rot, kind: SirenKind::Police, phase }),
            MeshId::Ambulance => self.sirens.push(Siren { pos: base + rot * Vec3::new(0.0, 2.86, 2.0) * scale, rot, kind: SirenKind::Ambulance, phase }),
            MeshId::BurntCar => self.fires.push(Fire::new(base + rot * Vec3::new(0.0, 1.0, 1.6), 0.75)),
            _ => {}
        }
    }

    fn put(&mut self, mesh: MeshId, x: f32, z: f32, yaw: f32, size: Option<Vec3>, blocks: bool) {
        push_prop(&mut self.props, mesh, Vec2::new(x, z), yaw, Vec3::ONE, WHITE, size, blocks);
        if let Some(s) = size {
            self.parked.push((Vec2::new(x, z), s.x.max(s.z) * 0.5));
        }
    }

    /// Eight-wheeled gun carrier with its turret.
    fn armor(&mut self, x: f32, z: f32, yaw: f32, aim: f32) {
        self.put(MeshId::Armor, x, z, yaw, Some(Vec3::new(2.7, 2.6, 7.0)), true);
        let ring = Vec3::new(x, terrain_height(x, z), z) + Quat::from_rotation_y(yaw) * landing::TURRET;
        push_raw(&mut self.props, MeshId::ArmorTurret, ring, Quat::from_rotation_y(yaw + aim), Vec3::ONE, WHITE, None, false, 4.0, ring);
    }

    fn wire(&mut self, x: f32, y: f32, z: f32, yaw: f32) {
        self.put(MeshId::RazorWire, x, z, yaw, None, false);
        if let Some(p) = self.props.last_mut() {
            p.radius = 2.6;
        }
        lift(&mut self.props, y);
    }
}

/// U of sandbags behind concrete and wire, open to the south.
fn outpost(s: &mut Streets) {
    let bags = Some(BAGS);
    let barrier = Some(Vec3::new(BARRIER_LEN, 0.95, 0.62));
    for k in 0..4 {
        let x = (k as f32 - 1.5) * 3.15;
        s.put(MeshId::BagWall, x, 15.4, 0.0, bags, false);
    }
    for (x, yaw) in [(-7.0f32, FRAC_PI_2), (7.0, -FRAC_PI_2)] {
        for z in [13.6f32, 10.4] {
            s.put(MeshId::BagWall, x, z, yaw, bags, false);
        }
    }
    for (k, x) in [-6.5f32, -3.2, 0.1, 3.4, 6.7].into_iter().enumerate() {
        s.put(MeshId::JerseyBarrier, x, 17.1 + 0.12 * (k % 2) as f32, 0.04 * (k as f32 - 2.0), barrier, false);
        s.wire(x, 0.72, 17.0, 0.05 * (k as f32 - 2.0));
    }
    for (x, z, yaw) in [(-8.9, 17.6, 0.5), (9.3, 17.4, -0.4), (-5.0, 18.6, 0.05), (4.6, 18.7, -0.04)] {
        s.wire(x, 0.0, z, yaw);
    }
    for (x, z, yaw) in [(-5.2, 18.9, 0.3), (1.8, 18.8, 1.4), (8.2, 18.9, 2.2), (-9.4, 13.0, 0.9)] {
        s.put(MeshId::LooseBags, x, z, yaw, None, false);
    }
    for x in [-3.2f32, 3.2] {
        s.put(MeshId::TripodGun, x, 13.9, x * -0.04, Some(Vec3::new(1.5, 1.2, 0.9)), false);
    }
    for (x, z, yaw) in [(-5.2, 9.2, 1.4), (5.0, 11.4, 0.2), (0.0, 13.9, 1.7), (10.2, 3.2, 0.4)] {
        s.put(MeshId::AmmoStack, x, z, yaw, Some(Vec3::new(2.4, 1.3, 1.5)), false);
    }
    s.armor(-10.0, 11.6, -0.06, 0.12);
    s.armor(10.1, 11.4, 0.08, -0.3);
    s.vehicle(MeshId::Humvee, 14.0, 21.0, -0.5, WHITE);
    s.vehicle(MeshId::Humvee, -14.4, 21.4, 0.35, WHITE);
    // Behind: medics, guard post, trucks; the landing points stay clear
    s.put(MeshId::MedContainer, 13.9, -1.5, FRAC_PI_2, Some(Vec3::new(6.1, 2.6, 2.44)), true);
    s.put(MeshId::MedContainer, 13.9, -8.2, FRAC_PI_2, Some(Vec3::new(6.1, 2.6, 2.44)), true);
    s.put(MeshId::GuardTower, -14.6, 3.2, 0.0, Some(Vec3::new(3.6, 6.0, 3.6)), true);
    s.vehicle(MeshId::CargoTruck, -13.7, -8.5, 0.04, WHITE);
    s.vehicle(MeshId::CargoTruck, 13.8, -20.0, PI + 0.03, WHITE);
    s.vehicle(MeshId::Humvee, -13.6, -20.5, 0.1, WHITE);
    s.vehicle(MeshId::PoliceCruiser, 13.6, 7.0, 0.15, WHITE);
}

/// Wall across the avenue, its gate and the yard behind it.
fn checkpoint(s: &mut Streets) {
    let wall = Some(WALL + Vec3::new(0.5, 0.0, 0.5));
    let pillar = GATE.0 * 0.5 + 0.55;
    push_raw(&mut s.props, MeshId::GatePortal, Vec3::new(0.0, 0.0, GATE_Z), Quat::IDENTITY, Vec3::ONE, WHITE, None, false, 8.0, Vec3::new(0.0, 3.4, GATE_Z));
    for e in [-1.0f32, 1.0] {
        // The pillars, and the wall up to the houses
        push_prop(&mut s.props, MeshId::Box, Vec2::new(e * pillar, GATE_Z), 0.0, Vec3::new(1.0, 6.4, 1.0), [0.18, 0.18, 0.185, 1.0], Some(Vec3::new(1.4, 6.8, 1.6)), true);
        for k in 0..2 {
            let x = e * (pillar + 0.5 + WALL.x * (k as f32 + 0.5));
            let mesh = if e < 0.0 && k == 0 { MeshId::GateWallMark } else { MeshId::GateWall };
            s.put(mesh, x, GATE_Z, 0.0, wall, true);
        }
        s.put(MeshId::BagWall, e * 8.2, GATE_Z + 1.9, 0.0, Some(BAGS), false);
        s.wire(e * 8.2, 1.28, GATE_Z + 1.9, 0.0);
        s.put(MeshId::LooseBags, e * 5.6, GATE_Z + 3.0, e, None, false);
        s.put(MeshId::GuardTower, e * 14.0, GATE_Z - 4.4, 0.0, Some(Vec3::new(3.6, 6.0, 3.6)), true);
        // Lanes
        for k in 0..6 {
            s.put(MeshId::StripedBarrier, e * 5.4, GATE_Z - 4.5 - k as f32 * 3.5, FRAC_PI_2, Some(Vec3::new(BARRIER_LEN, 0.95, 0.62)), false);
        }
    }
    s.put(MeshId::CommShelter, 9.3, -58.0, 0.10, Some(Vec3::new(2.5, 3.0, 5.2)), true);
    s.vehicle(MeshId::CargoTruck, 14.4, -62.0, PI, WHITE);
    s.vehicle(MeshId::CargoTruck, -10.4, -58.0, 0.05, WHITE);
    s.vehicle(MeshId::CargoTruck, -10.8, -69.0, -0.04, WHITE);
    s.vehicle(MeshId::Ambulance, 9.6, -70.5, 0.12, WHITE);
    s.vehicle(MeshId::Humvee, 14.4, -73.0, 0.0, WHITE);
    s.put(MeshId::MedContainer, -14.6, -78.0, FRAC_PI_2, Some(Vec3::new(6.1, 2.6, 2.44)), true);
    s.put(MeshId::MedContainer, 9.0, -82.0, 0.1, Some(Vec3::new(6.1, 2.6, 2.44)), true);
    for (x, z, yaw) in [(-9.2, -77.0, 0.3), (-14.6, -66.0, 1.2), (11.4, -51.5, 0.1)] {
        s.put(MeshId::AmmoStack, x, z, yaw, Some(Vec3::new(2.4, 1.3, 1.5)), false);
    }
    // The way out to the bridge is closed
    for k in 0..6 {
        s.put(MeshId::GateWall, (k as f32 - 2.5) * WALL.x, -91.0, PI, wall, true);
    }
}

/// Dead traffic: the wrecks of the crossing by hand, the rest along the streets.
fn traffic(s: &mut Streets, rng: &mut StdRng) {
    use MeshId::{Ambulance, BurntCar, Bus, Cab, Pickup, PoliceCruiser, Saloon};
    let c = |r: f32, g: f32, b: f32| [r, g, b, 1.0];
    let (red, green, grey, navy) = (c(0.62, 0.08, 0.05), c(0.13, 0.24, 0.22), c(0.52, 0.53, 0.52), c(0.07, 0.10, 0.26));
    for (mesh, x, z, yaw, color) in [
        // Line of cruisers and wrecks north of the outpost
        (PoliceCruiser, 9.0, 31.0, 1.15, WHITE),
        (Saloon, 1.6, 40.8, 1.95, WHITE),
        (PoliceCruiser, -7.4, 38.6, -1.35, WHITE),
        (Cab, 9.5, 40.0, 1.35, WHITE),
        (Saloon, 18.5, 36.8, 1.75, red),
        (Cab, 25.0, 31.5, 1.45, WHITE),
        (Saloon, 31.0, 38.5, 1.2, green),
        (Pickup, -19.0, 31.0, -1.25, green),
        (Saloon, -25.5, 38.0, -1.65, grey),
        (PoliceCruiser, -30.5, 29.5, -1.9, WHITE),
        (Cab, -38.0, 39.5, -1.4, WHITE),
        (Saloon, -12.4, 27.0, 0.5, WHITE),
        (BurntCar, 18.8, 27.6, 0.9, WHITE),
        (BurntCar, -33.5, 36.0, 0.4, WHITE),
        (BurntCar, 4.8, 57.0, 0.7, WHITE),
        (BurntCar, 63.0, 57.0, 2.2, WHITE),
        (BurntCar, -7.5, 71.0, 2.6, WHITE),
        (BurntCar, 47.0, 31.0, 1.2, WHITE),
        (Bus, 40.0, 28.6, FRAC_PI_2 + 0.12, c(0.72, 0.73, 0.76)),
        (Bus, -51.0, 38.8, FRAC_PI_2 - 0.2, c(0.62, 0.10, 0.08)),
        (Bus, 7.6, 66.5, 0.10, c(0.16, 0.26, 0.55)),
        (Ambulance, -46.0, 29.4, -1.3, WHITE),
        (PoliceCruiser, -2.0, 51.5, 0.35, WHITE),
        (PoliceCruiser, 58.0, 30.0, 1.9, WHITE),
        (Cab, 3.0, 83.0, 1.2, WHITE),
        (Pickup, -9.0, 80.0, 0.2, navy),
        (Cab, -9.0, 52.0, 2.9, WHITE),
    ] {
        s.vehicle(mesh, x, z, yaw, color);
    }
    let lanes: [(bool, f32, f32, f32, [f32; 4]); 5] = [
        (true, 0.0, 48.0, 94.0, [-9.0, -3.6, 3.6, 9.0]),
        (false, CROSS.0, -86.0, 94.0, [-7.4, -2.8, 2.8, 7.4]),
        (false, NORTH.0, -94.0, 94.0, [-5.6, -2.2, 2.2, 5.6]),
        (true, SIDE.0, 46.0, 72.0, [-5.4, -2.0, 2.0, 5.4]),
        (true, -SIDE.0, 46.0, 72.0, [-5.4, -2.0, 2.0, 5.4]),
    ];
    for (along_z, center, from, to, lanes) in lanes {
        let mut u = from;
        while u < to {
            u += rng.gen_range(5.5..11.0);
            let lane = lanes[rng.gen_range(0..4)];
            let p = if along_z { Vec2::new(center + lane, u) } else { Vec2::new(u, center + lane) };
            let mesh = [Saloon, Saloon, Saloon, Cab, Cab, Pickup][rng.gen_range(0..6)];
            let yaw = if lane > 0.0 { PI } else { 0.0 } + if along_z { 0.0 } else { -FRAC_PI_2 } + if rng.gen_bool(0.35) { rng.gen_range(-0.8..0.8) } else { rng.gen_range(-0.08..0.08) };
            let color = if mesh == Cab { WHITE } else { [red, green, grey, navy, c(0.68, 0.68, 0.66), c(0.36, 0.29, 0.20), c(0.05, 0.05, 0.055)][rng.gen_range(0..7)] };
            // Room for the entry points, and a gap between wrecks
            let entry = ENTRIES.iter().any(|e| e.distance(p) < 6.0);
            if entry || p.abs().max_element() > ARENA || s.parked.iter().any(|(q, r)| q.distance(p) < r + CAR.z * 0.5 + 1.7) {
                continue;
            }
            s.vehicle(mesh, p.x, p.y, yaw, color);
        }
    }
}

const ENTRIES: [Vec2; 9] = [
    Vec2::new(0.0, 92.0), Vec2::new(92.0, 34.0), Vec2::new(-84.0, 34.0), Vec2::new(92.0, 82.0), Vec2::new(-92.0, 82.0),
    Vec2::new(64.0, 74.0), Vec2::new(-64.0, 74.0), Vec2::new(0.0, 74.0), Vec2::new(60.0, 42.0),
];

fn furniture(s: &mut Streets, rng: &mut StdRng) {
    let walk = AVE_HALF + 0.9;
    let lamp = |s: &mut Streets, x: f32, z: f32, yaw: f32| {
        push_prop(&mut s.props, MeshId::StreetLamp, Vec2::new(x, z), yaw, Vec3::splat(1.3), WHITE, Some(Vec3::new(0.5, 9.0, 0.5)), false);
    };
    for e in [-1.0f32, 1.0] {
        for z in [-84.0f32, -36.0, -15.0, 14.2, 58.0, 94.0] {
            lamp(s, e * walk, z, -e * FRAC_PI_2);
        }
        for x in [32.0f32, 50.0, 82.0] {
            lamp(s, e * x, CROSS.0 - CROSS.1 - 0.9, 0.0);
            lamp(s, e * (x - 6.0), NORTH.0 + NORTH.1 + 0.9, PI);
        }
        // The lights hang over the crossings
        for (z, yaw) in [(CROSS.0 - CROSS.1 - 0.9, -e * FRAC_PI_2), (CROSS.0 + CROSS.1 + 0.9, -e * FRAC_PI_2), (NORTH.0 - NORTH.1 - 0.9, -e * FRAC_PI_2)] {
            push_prop(&mut s.props, MeshId::TrafficLight, Vec2::new(e * walk, z), yaw, Vec3::splat(1.25), WHITE, Some(Vec3::new(0.45, 7.5, 0.45)), false);
        }
        for z in [-28.0f32, 60.0] {
            s.put(MeshId::Hydrant, e * (walk + 0.4), z + e * 3.0, -e * FRAC_PI_2, Some(Vec3::new(0.5, 0.9, 0.5)), false);
        }
    }
    s.put(MeshId::Hydrant, 26.0, 22.4, 0.0, Some(Vec3::new(0.5, 0.9, 0.5)), false);
    // Telephones on the blind wall, papers at the corners
    s.put(MeshId::Payphones, -22.0, 48.8, PI, Some(Vec3::new(4.2, 2.2, 0.6)), false);
    s.put(MeshId::Payphones, -40.0, 48.8, PI, Some(Vec3::new(4.2, 2.2, 0.6)), false);
    for (x, z, yaw) in [(16.0, 17.6, 0.0), (-19.0, 46.0, PI), (40.0, 20.4, 0.0), (15.8, 47.0, PI), (-16.4, -30.0, FRAC_PI_2)] {
        s.put(MeshId::NewsBoxes, x, z, yaw, Some(Vec3::new(1.9, 1.3, 0.5)), false);
    }
    // The dead: most of them in front of the wire
    for k in 0..24 {
        let p = if k < 11 {
            Vec2::new(rng.gen_range(-12.0..12.0), rng.gen_range(20.4..32.0))
        } else {
            Vec2::new(rng.gen_range(-45.0..45.0), rng.gen_range(27.0..41.0))
        };
        if s.parked.iter().any(|(q, r)| q.distance(p) < r + 0.6) {
            continue;
        }
        let mesh = [MeshId::FallenA, MeshId::FallenB][k % 2];
        push_prop(&mut s.props, mesh, p, rng.gen_range(0.0..6.28), Vec3::ONE, WHITE, None, false);
        if let Some(prop) = s.props.last_mut() {
            prop.radius = 2.6;
        }
    }
    for (x, z) in [(20.5, 33.0), (-22.0, 26.5), (6.0, 47.0), (-13.0, 46.5), (52.0, 37.0), (-4.0, 62.0)] {
        push_prop(&mut s.props, MeshId::Rubble, Vec2::new(x, z), rng.gen_range(0.0..6.28), Vec3::splat(1.2), [0.75, 0.75, 0.78, 1.0], None, false);
    }
}

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0xB1AC_F81D);
    let mut s = Streets { props: Vec::with_capacity(520), sirens: Vec::with_capacity(16), fires: Vec::with_capacity(12), parked: Vec::with_capacity(200) };
    buildings(&mut s.props, &mut rng);
    s.parked.extend(Insertion::pads(MapId::WallStreet).iter().map(|p| (*p, 9.0)));
    outpost(&mut s);
    checkpoint(&mut s);
    traffic(&mut s, &mut rng);
    furniture(&mut s, &mut rng);

    let mut world = World::finalize(s.props, ARENA, MapId::WallStreet, WHITE);
    world.spawn_points.extend(ENTRIES);
    world.sirens = s.sirens;
    world.fires = s.fires;
    for (x, z) in [(-2.4, GATE_Z + 2.0), (2.4, GATE_Z + 2.0)] {
        world.spill_lights.push(SpillLight { pos: Vec3::new(x, 5.2, z), color: [1.0, 0.92, 0.72], radius: 15.0, intensity: 1.2 });
    }
    for i in 0..world.fires.len() {
        let at = world.fires[i].pos + Vec3::Y * 1.2;
        world.spill_lights.push(SpillLight { pos: at, color: [1.0, 0.45, 0.14], radius: 11.0, intensity: 1.7 });
    }
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    #[test]
    fn every_entry_reaches_the_outpost_and_the_pads_are_clear() {
        set_ground_profile(GroundProfile::WallStreet);
        let world = World::generate(MapId::WallStreet);
        for pad in Insertion::pads(MapId::WallStreet) {
            for c in world.props.iter().filter_map(|p| p.collider.as_ref()) {
                let d = Vec2::new(pad.x.clamp(c.min.x, c.max.x), pad.y.clamp(c.min.z, c.max.z)).distance(*pad);
                assert!(d > 8.5, "{pad}: {c:?}");
            }
        }
        let goal = Insertion::pads(MapId::WallStreet)[0];
        let mut nav = Nav::new(&world);
        // The yard behind the gate too
        for from in world.spawn_points.iter().copied().chain([Vec2::new(0.0, -84.0)]) {
            let mut p = world.resolve_circle(from, 0.75);
            for _ in 0..4000 {
                p = world.resolve_circle(p + nav.steer(p, goal) * 0.1, 0.42);
            }
            assert!(p.distance(goal) < 2.0, "from {from}: stuck at {p}");
        }
    }
}
