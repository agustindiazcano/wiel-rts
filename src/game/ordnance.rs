//! Fire that crosses the sky: tracer shells, rockets, missiles, flak bursts and big smoke. It is a
//! show: nothing here hurts anybody by itself, but `bursts` tells the game where things blew up.

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use wiel_engine::decals::{Decal, DecalKind};
use wiel_engine::particles::ParticleBurst;
use wiel_engine::renderer::Renderer;
use wiel_engine::smoke::{Plume, SmokeSheet};
use wiel_engine::types::{InstanceRaw, Sprite};

use crate::game::ids::MeshId;
use crate::game::models::{ground_soil, relief, terrain_height};

const MAX_SHELLS: usize = 900;
const MAX_ROCKETS: usize = 72;
const MAX_PUFFS: usize = 640;
const FLASHES: usize = 8;
const G: f32 = 9.8;

#[derive(Copy, Clone, Debug)]
struct Shell {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    len: f32,
    thick: f32,
    color: [f32; 3],
}

#[derive(Copy, Clone, Debug, PartialEq)]
enum Guide {
    /// Falls and blows up where it lands, or in the air when its time is over.
    Free,
    Target(Vec3),
}

#[derive(Copy, Clone, Debug)]
struct Rocket {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    trail: f32,
    guide: Guide,
    size: f32,
}

#[derive(Copy, Clone, Debug)]
struct Puff {
    pos: Vec3,
    vel: Vec3,
    size: f32,
    /// Growth of the radius in m/s.
    grow: f32,
    age: f32,
    life: f32,
    color: [f32; 3],
    /// Seconds it burns before it is only smoke.
    fire: f32,
    turn: f32,
    /// Opacity while it is young.
    dense: f32,
    /// Part of an explosion or a fire that a simulated plume draws whole, where there are plumes.
    plume: bool,
}

/// What a simulated explosion looks like (`tools/smoke-lab`).
#[derive(Copy, Clone, Debug, PartialEq)]
enum Charge {
    /// A ball of fire that turns into black smoke.
    Fuel,
    /// A flash and gray smoke that opens low.
    Shell,
    /// Earth of this color, that goes up and falls.
    Dirt([u8; 3]),
}

impl Charge {
    /// First frame in the sheet, seconds that its frames last at their own size, and those it is seen.
    /// The smoke stays a little after its last frame, while the wind tears it.
    fn play(self) -> (u32, f32, f32) {
        match self {
            Self::Fuel => (0, 6.0, 9.0),
            Self::Shell => (2 * PART, 5.0, 7.0),
            Self::Dirt(_) => (3 * PART, 5.0, 6.5),
        }
    }

    /// Color when it is `late`, from 0 to 1: it mixes with the air.
    fn color(self, late: f32) -> [u8; 3] {
        match self {
            Self::Fuel => [(12.0 + 22.0 * late) as u8; 3],
            Self::Shell => [42.0, 40.0, 37.0].map(|c| (c + 26.0 * late) as u8),
            Self::Dirt(c) => c,
        }
    }
}

/// Simulated explosion: its part of the sheet, once.
#[derive(Copy, Clone, Debug)]
struct Blast {
    pos: Vec3,
    size: f32,
    age: f32,
    mirror: bool,
    charge: Charge,
}

/// Simulated fire: the second part of the sheet, around and around while somebody feeds it.
#[derive(Copy, Clone, Debug)]
struct Pyre {
    pos: Vec3,
    size: f32,
    age: f32,
    /// Seconds since it was fed.
    hungry: f32,
}

const MAX_BLASTS: usize = 32;
const MAX_PYRES: usize = 40;
/// Frames of each part of the sheet: fuel, fire, shell and dirt.
const PART: u32 = 32;
/// Frames seen from the side. Those from above go after them.
const SIDES: u32 = 4 * PART;
/// Seconds of the fire at its own size.
const PYRE_TIME: f32 = 3.2;
/// Seconds that a fire takes to go out.
const PYRE_FADE: f32 = 1.6;
/// Smaller explosions are only soft puffs.
const BLAST_LEAST: f32 = 0.3;

static SHEET: &[u8] = include_bytes!("../../assets/smoke/sheet.wsm");

/// The pictures of all of them.
pub fn smoke_sheet() -> SmokeSheet<'static> {
    SmokeSheet::parse(SHEET).expect("embedded sheet.wsm is valid")
}

/// Place in the sheet of an explosion of `age` seconds. Its frames are packed at the start.
fn blast_frame(charge: Charge, age: f32) -> (f32, u32) {
    let (first, time, _) = charge.play();
    let last = (PART - 1) as f32;
    let f = first as f32 + (((age - 0.02) / (time - 0.02)).clamp(0.0, 1.0).sqrt() * last).min(last - 0.001);
    (f, f as u32 + 1)
}

/// Place in the sheet of a fire that never ends.
fn pyre_frame(age: f32) -> (f32, u32) {
    let f = (age / PYRE_TIME).fract() * PART as f32;
    let at = (f as u32).min(PART - 1);
    // The fraction stays under 1, or adding it would round up to a frame that does not exist
    (PART as f32 + at as f32 + f.fract().min(0.999), PART + (at + 1) % PART)
}

/// The same moment seen from above: those pictures come after all the others, half as many.
fn above(frame: f32) -> (f32, u32) {
    let kind = frame as u32 / PART;
    let first = SIDES + kind * PART / 2;
    let last = PART / 2 - 1;
    let f = (frame - (kind * PART) as f32) * 0.5;
    if kind == 1 {
        // The fire goes around
        let at = (f as u32).min(last);
        return ((first + at) as f32 + f.fract().min(0.999), first + (at + 1) % (last + 1));
    }
    let f = first as f32 + f.min(last as f32 - 0.001);
    (f, f as u32 + 1)
}

/// How much of a plume is seen from above, from 0 to 1, with the eye at `to` from it.
fn overhead(to: Vec3) -> f32 {
    let k = ((to.normalize_or_zero().y - 0.50) / 0.18).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Draws a plume with the pictures that suit the place of the camera, or with both on the way from one to the other.
fn draw_plume(renderer: &mut Renderer, side: Plume) {
    let k = overhead(renderer.camera_pos() - side.pos);
    let faded = |p: Plume, k: f32| Plume { color: [p.color[0], p.color[1], p.color[2], (p.color[3] as f32 * k) as u8], ..p };
    // Two that are half seen cover less than one: they go down later than the other comes up
    let (a, b) = (((1.0 - k) * 1.6).min(1.0), (k * 1.6).min(1.0));
    if a > 0.0 {
        renderer.submit_plume(faded(side, a));
    }
    if b > 0.0 {
        let (frame, next) = above(side.frame);
        renderer.submit_plume(faded(Plume { frame, next, ..side }, b));
    }
}

/// Burning decoy dropped by an aircraft.
#[derive(Copy, Clone, Debug)]
struct Decoy {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    trail: f32,
}

const MAX_DECOYS: usize = 96;
const MAX_CRATERS: usize = 64;
const MAX_DUG: usize = 32;
const DECOY_LIFE: f32 = 3.2;

/// Something that blew up in the last update.
#[derive(Copy, Clone, Debug)]
pub struct Burst {
    pub pos: Vec3,
    /// 1 for a missile; flak in the air is smaller.
    pub size: f32,
}

const WATER_RINGS: usize = 16;

struct WaterRing {
    #[cfg_attr(not(feature = "local-water-optics"), allow(dead_code))]
    center: Vec3,
    course: Option<Vec2>,
    size: f32,
    age: f32,
}

impl WaterRing {
    fn lifetime(&self) -> f32 {
        0.65 + self.size * 0.30
    }
}

pub struct Ordnance {
    shells: Vec<Shell>,
    rockets: Vec<Rocket>,
    puffs: Vec<Puff>,
    blasts: Vec<Blast>,
    pyres: Vec<Pyre>,
    decoys: Vec<Decoy>,
    flashes: [(Vec3, f32, f32); FLASHES],
    next_flash: usize,
    craters: Vec<(Vec3, f32, f32, f32)>,
    /// Where the ground has to give way, and the power of each blast: `Game::update_ground` empties it.
    pub dug: Vec<(Vec3, f32)>,
    gpu_bursts: Vec<ParticleBurst>,
    pub bursts: Vec<Burst>,
    /// Visual rockets and missiles launched since the last sound update. `true` marks missiles.
    pub launches: Vec<(bool, Vec3)>,
    /// Ambient wind vector (m/s XZ) drifting smoke screens and blast plumes.
    pub wind: Vec2,
    clock: f32,
    water_rings: Vec<WaterRing>,
}

impl Default for Ordnance {
    fn default() -> Self {
        Self {
            shells: Vec::with_capacity(MAX_SHELLS),
            rockets: Vec::with_capacity(MAX_ROCKETS),
            puffs: Vec::with_capacity(MAX_PUFFS),
            blasts: Vec::with_capacity(MAX_BLASTS),
            pyres: Vec::with_capacity(MAX_PYRES),
            decoys: Vec::with_capacity(MAX_DECOYS),
            flashes: [(Vec3::ZERO, 0.0, 0.0); FLASHES],
            next_flash: 0,
            craters: Vec::with_capacity(MAX_CRATERS),
            dug: Vec::with_capacity(MAX_DUG),
            gpu_bursts: Vec::with_capacity(16),
            bursts: Vec::with_capacity(32),
            launches: Vec::with_capacity(MAX_ROCKETS),
            wind: Vec2::new(1.15, 0.45),
            clock: 0.0,
            water_rings: Vec::with_capacity(WATER_RINGS),
        }
    }
}

impl Ordnance {
    pub fn clear(&mut self) {
        self.shells.clear();
        self.rockets.clear();
        self.puffs.clear();
        self.blasts.clear();
        self.pyres.clear();
        self.decoys.clear();
        self.craters.clear();
        self.water_rings.clear();
        self.dug.clear();
        self.gpu_bursts.clear();
        self.bursts.clear();
        self.launches.clear();
        self.flashes = [(Vec3::ZERO, 0.0, 0.0); FLASHES];
    }

    /// Tracer that flies for `life` seconds. `size` 1 is a 23 mm shell.
    pub fn shell(&mut self, pos: Vec3, vel: Vec3, life: f32, size: f32, color: [f32; 3]) {
        if self.shells.len() < MAX_SHELLS {
            self.shells.push(Shell { pos, vel, life, len: 3.2 * size, thick: 1.5 * size, color });
        }
    }

    /// Unguided rocket: its time over, it bursts in the air.
    pub fn rocket(&mut self, pos: Vec3, vel: Vec3, life: f32) {
        let before = self.rockets.len();
        self.launch(Rocket { pos, vel, life, trail: 0.0, guide: Guide::Free, size: 4.5 });
        if self.rockets.len() > before {
            self.launches.push((false, pos));
        }
    }

    /// Missile that flies to `target`.
    pub fn missile(&mut self, pos: Vec3, vel: Vec3, target: Vec3) {
        let before = self.rockets.len();
        self.launch(Rocket { pos, vel, life: 12.0, trail: 0.0, guide: Guide::Target(target), size: 6.0 });
        if self.rockets.len() > before {
            self.launches.push((true, pos));
        }
    }

    fn launch(&mut self, r: Rocket) {
        if self.rockets.len() < MAX_ROCKETS {
            self.rockets.push(r);
        }
    }

    /// A pair of countermeasures from an aircraft that flies at `vel` with attitude `rot`.
    pub fn countermeasures(&mut self, pos: Vec3, rot: Quat, vel: Vec3) {
        for s in [-1.0f32, 1.0] {
            if self.decoys.len() < MAX_DECOYS {
                let out = rot * Vec3::new(s * 15.0, -11.0, -14.0);
                self.decoys.push(Decoy { pos: pos + rot * Vec3::new(s * 0.9, 0.2, -4.5), vel: vel * 0.75 + out, age: 0.0, trail: 0.0 });
            }
        }
    }

    fn puff(&mut self, p: Puff) {
        if self.puffs.len() < MAX_PUFFS {
            self.puffs.push(p);
        } else if let Some(old) = self.puffs.iter_mut().max_by(|a, b| (a.age / a.life).total_cmp(&(b.age / b.life))) {
            *old = p;
        }
    }

    pub fn smoke(&mut self, pos: Vec3, vel: Vec3, size: f32, life: f32, shade: f32) {
        let turn = crate::game::dice::dice().gen_range(0.0..6.28);
        self.puff(Puff { pos, vel, size, grow: size * 0.8 / life.max(0.5), age: 0.0, life, color: [shade, shade * 0.98, shade * 0.95], fire: 0.0, turn, dense: 0.62, plume: false });
    }

    /// One lick of a fire that keeps burning.
    pub fn blaze(&mut self, pos: Vec3, size: f32) {
        let mut rng = crate::game::dice::dice();
        // Whoever burns calls this again and again: the same fire goes on
        let room = self.pyres.len() < MAX_PYRES;
        match self.pyres.iter_mut().find(|p| p.pos.distance_squared(pos) < 1.5 * size * size) {
            Some(p) => (p.pos, p.hungry) = (pos, 0.0),
            None if room => self.pyres.push(Pyre { pos, size, age: rng.gen_range(0.0..PYRE_TIME) + PYRE_TIME, hungry: 0.0 }),
            None => {}
        }
        let off = Vec3::new(rng.gen_range(-0.6..0.6), rng.gen_range(0.0..0.4), rng.gen_range(-0.6..0.6)) * size;
        let shade = rng.gen_range(0.04..0.09);
        self.puff(Puff { pos: pos + off, vel: Vec3::new(1.0, rng.gen_range(2.6..4.6), 0.4), size: size * rng.gen_range(0.6..1.0), grow: 0.55 * size, age: 0.0, life: rng.gen_range(2.2..3.8), color: [shade; 3], fire: rng.gen_range(0.6..1.0), turn: off.x * 9.0, dense: 0.9, plume: true });
    }

    /// Spray thrown up by a hull.
    pub fn mist(&mut self, pos: Vec3, vel: Vec3, size: f32, life: f32) {
        let turn = crate::game::dice::dice().gen_range(0.0..6.28);
        self.puff(Puff { pos, vel, size, grow: size * 1.3, age: 0.0, life, color: [0.86, 0.92, 0.95], fire: 0.0, turn, dense: 0.30, plume: false });
    }

    /// Black burst of an anti-aircraft shell.
    pub fn flak(&mut self, pos: Vec3) {
        let mut rng = crate::game::dice::dice();
        self.flash(pos, 26.0, 1.0);
        self.bursts.push(Burst { pos, size: 0.45 });
        for k in 0..4 {
            let off = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0)) * 1.6;
            let shade = rng.gen_range(0.05..0.13);
            let life = rng.gen_range(2.4..4.2);
            self.puff(Puff { pos: pos + off, vel: off * 0.7 + Vec3::new(1.2, 0.2, 0.4), size: rng.gen_range(0.9..1.7), grow: 0.55, age: 0.0, life, color: [shade; 3], fire: if k == 0 { 0.16 } else { 0.07 }, turn: off.x * 3.0, dense: 0.92, plume: false });
        }
    }

    /// Fireball with a rising column of smoke: whatever burns.
    pub fn explosion(&mut self, pos: Vec3, size: f32) {
        self.blow(pos, size, Charge::Fuel);
    }

    /// Explosive without fuel: a grenade, a shell or a charge. In loose ground it throws up the earth.
    pub fn burst(&mut self, pos: Vec3, size: f32) {
        let low = pos.y - terrain_height(pos.x, pos.z) < 0.9;
        self.blow(pos, size, ground_soil(pos.x, pos.z).filter(|_| low).map_or(Charge::Shell, Charge::Dirt));
    }

    fn blow(&mut self, pos: Vec3, size: f32, charge: Charge) {
        let mut rng = crate::game::dice::dice();
        self.flash(pos + Vec3::Y * 2.0 * size, 38.0 * size.max(0.6), 1.0);
        self.bursts.push(Burst { pos, size });
        let gy = terrain_height(pos.x, pos.z);
        if (pos.y - gy).abs() < 1.6 * size.max(0.7) && size >= 0.3 && relief::digs(pos.x, pos.z) {
            // A hole in the ground instead of a stain on it
            if self.dug.len() < MAX_DUG {
                self.dug.push((pos, if charge == Charge::Fuel { size * 0.55 } else { size }));
            }
        } else if (pos.y - gy).abs() < 3.5 * size.max(0.7) {
            let entry = (Vec3::new(pos.x, gy + 0.03, pos.z), (1.8 * size).clamp(0.9, 4.5), 65.0, rng.gen_range(0.0..std::f32::consts::TAU));
            if self.craters.len() < MAX_CRATERS {
                self.craters.push(entry);
            } else if let Some(old) = self.craters.iter_mut().min_by(|a, b| a.2.total_cmp(&b.2)) {
                *old = entry;
            }
        }
        if self.gpu_bursts.len() < 16 {
            self.gpu_bursts.push(ParticleBurst {
                pos: pos + Vec3::Y * 0.4,
                vel: Vec3::Y * (6.5 * size.sqrt()),
                spread: 8.5 * size.sqrt(),
                count: (36.0 * size).clamp(16.0, 72.0) as u32,
                color: [2.6, 1.15, 0.25, 0.96],
                size: 0.07 * size.sqrt(),
                lifetime: 1.25,
                gravity: 13.5,
                bounce: 0.50,
            });
        }
        let big = size >= BLAST_LEAST;
        if big {
            let b = Blast { pos: if pos.y - gy < 2.5 * size { Vec3::new(pos.x, gy, pos.z) } else { pos - Vec3::Y * 2.0 * size }, size, age: 0.05, mirror: rng.gen_bool(0.5), charge };
            if self.blasts.len() < MAX_BLASTS {
                self.blasts.push(b);
            } else if let Some(old) = self.blasts.iter_mut().max_by(|a, b| a.age.total_cmp(&b.age)) {
                *old = b;
            }
        }
        for k in 0..16 {
            let dir = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(0.05..1.2), rng.gen_range(-1.0..1.0));
            let column = k % 3 == 0;
            let shade = rng.gen_range(0.05..0.16);
            self.puff(Puff {
                pos: pos + dir * size * 0.9,
                vel: if column { Vec3::new(1.0, rng.gen_range(3.5..7.0), 0.4) } else { dir * rng.gen_range(3.0..8.0) * size.sqrt() },
                size: rng.gen_range(0.8..1.7) * size,
                grow: rng.gen_range(0.9..1.7) * size.sqrt(),
                age: 0.0,
                life: if column { rng.gen_range(3.0..5.5) } else { rng.gen_range(0.9..2.0) },
                color: [shade; 3],
                fire: rng.gen_range(0.18..0.55) * size.sqrt(),
                turn: rng.gen_range(0.0..6.28),
                dense: 0.95,
                plume: big,
            });
        }
        for _ in 0..8 {
            let dir = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(0.5..1.6), rng.gen_range(-1.0..1.0));
            self.shell(pos + Vec3::Y * 0.4, dir * rng.gen_range(12.0..24.0), rng.gen_range(0.4..0.9), 0.35, [1.0, 0.55, 0.16]);
        }
    }

    /// A flame low on the ground, without the heavy smoke of a wreck.
    pub fn lick(&mut self, pos: Vec3, size: f32) {
        let mut rng = crate::game::dice::dice();
        let shade = rng.gen_range(0.05..0.10);
        let life = rng.gen_range(0.55..0.95);
        self.puff(Puff { pos, vel: Vec3::new(rng.gen_range(-0.2..0.5), rng.gen_range(1.4..2.6), rng.gen_range(-0.2..0.4)), size: size * rng.gen_range(0.5..0.8), grow: 0.25 * size, age: 0.0, life, color: [shade; 3], fire: life * 0.8, turn: rng.gen_range(0.0..6.28), dense: 0.75, plume: false });
    }

    /// Heavy gas that hangs over the ground.
    pub fn fume(&mut self, pos: Vec3, size: f32, color: [f32; 3]) {
        let mut rng = crate::game::dice::dice();
        let k = rng.gen_range(0.8..1.1);
        self.puff(Puff { pos, vel: Vec3::new(rng.gen_range(-0.3..0.3), rng.gen_range(0.05..0.35), rng.gen_range(-0.3..0.3)), size, grow: size * 0.18, age: 0.0, life: rng.gen_range(1.6..2.6), color: color.map(|c| c * k), fire: 0.0, turn: rng.gen_range(0.0..6.28), dense: 0.30, plume: false });
    }

    /// Cloud of spores.
    pub fn spores(&mut self, pos: Vec3, vel: Vec3, size: f32, life: f32) {
        let mut rng = crate::game::dice::dice();
        let k = rng.gen_range(0.75..1.1);
        self.puff(Puff { pos, vel, size, grow: size * 0.5 / life.max(0.5), age: 0.0, life, color: [0.44 * k, 0.50 * k, 0.12 * k], fire: 0.0, turn: rng.gen_range(0.0..6.28), dense: 0.42, plume: false });
    }

    pub(super) fn report_water_rings(&self) {
        println!("[console] water rings={}", self.water_rings.len());
        for ring in &self.water_rings {
            let Vec3 { x, y, z } = ring.center;
            if let Some(course) = ring.course {
                println!("[console] wake ({x:.2}, {y:.2}, {z:.2}) course=({:.2}, {:.2}) size={:.2}", course.x, course.y, ring.size);
            } else {
                println!("[console] ring ({x:.2}, {y:.2}, {z:.2}) size={:.2}", ring.size);
            }
        }
    }

    pub fn water_ring(&mut self, center: Vec3, size: f32) {
        self.water_contact(center, size, None);
    }

    pub fn water_wake(&mut self, center: Vec3, size: f32, course: Vec2) {
        self.water_contact(center, size, Some(course));
    }

    fn water_contact(&mut self, center: Vec3, size: f32, course: Option<Vec2>) {
        if self.water_rings.len() == WATER_RINGS {
            // A fresh footstep may replace a fading ring, but not a fresh heavy impact.
            let (index, weakest) = self.water_rings.iter().enumerate()
                .map(|(i, ring)| (i, ring.size * (1.0 - ring.age / ring.lifetime())))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .expect("a full water ring pool has a weakest ring");
            if weakest > size {
                return;
            }
            self.water_rings.swap_remove(index);
        }
        self.water_rings.push(WaterRing { center, size, age: 0.0, course });
    }

    /// Column of water.
    pub fn splash(&mut self, pos: Vec3, size: f32) {
        self.water_ring(pos, size);
        let mut rng = crate::game::dice::dice();
        for k in 0..7 {
            let up = 6.0 + k as f32 * 2.2;
            let off = Vec3::new(rng.gen_range(-0.7..0.7), 0.0, rng.gen_range(-0.7..0.7)) * size;
            self.puff(Puff { pos: pos + off, vel: Vec3::Y * up * size.sqrt() + off, size: 0.8 * size, grow: 0.8, age: 0.0, life: 1.1, color: [0.80, 0.88, 0.92], fire: 0.0, turn: k as f32, dense: 0.75, plume: false });
        }
    }

    pub fn flash(&mut self, pos: Vec3, radius: f32, strength: f32) {
        self.flashes[self.next_flash] = (pos, radius, strength);
        self.next_flash = (self.next_flash + 1) % FLASHES;
    }

    pub fn update(&mut self, dt: f32) {
        self.bursts.clear();
        self.water_rings.retain_mut(|ring| {
            ring.age += dt;
            ring.age < ring.lifetime()
        });
        self.craters.retain_mut(|c| {
            c.2 -= dt;
            c.2 > 0.0
        });
        for f in &mut self.flashes {
            f.2 = (f.2 - dt * 4.5).max(0.0);
        }
        self.shells.retain_mut(|s| {
            s.life -= dt;
            s.vel.y -= G * dt;
            s.pos += s.vel * dt;
            s.life > 0.0 && s.pos.y > 0.0
        });
        for i in 0..self.decoys.len() {
            let d = &mut self.decoys[i];
            d.age += dt;
            d.vel *= 1.0 - (0.85 * dt).min(1.0);
            d.vel.y -= 5.5 * dt;
            d.pos += d.vel * dt;
            d.trail -= dt;
            if d.trail <= 0.0 && d.age < DECOY_LIFE * 0.8 {
                d.trail = 0.07;
                let (pos, vel) = (d.pos, d.vel);
                self.smoke(pos, vel * 0.15, 0.55, 1.9, 0.75);
            }
        }
        self.decoys.retain(|d| d.age < DECOY_LIFE && d.pos.y > 0.0);
        let mut i = 0;
        while i < self.rockets.len() {
            let r = &mut self.rockets[i];
            r.life -= dt;
            let mut arrived = false;
            match r.guide {
                Guide::Free => r.vel.y -= G * 0.55 * dt,
                Guide::Target(goal) => {
                    let to = goal - r.pos;
                    let speed = (r.vel.length() + 95.0 * dt).min(190.0);
                    let turn = 1.0 - (-5.0 * dt).exp();
                    r.vel = r.vel.lerp(to.normalize_or(Vec3::NEG_Y) * speed, turn).normalize_or(Vec3::NEG_Y) * speed;
                    arrived = to.length() < speed * dt * 1.5 + 1.0;
                    if arrived {
                        r.pos = goal;
                    }
                }
            }
            if !arrived {
                r.pos += r.vel * dt;
            }
            r.trail -= dt;
            let (pos, back, size, guide) = (r.pos, -r.vel.normalize_or(Vec3::Z), r.size, r.guide);
            let puff = r.trail <= 0.0;
            if puff {
                r.trail = 0.035;
            }
            let floor = terrain_height(pos.x, pos.z);
            // Guided ones skim over the ground until they arrive.
            let done = arrived || r.life <= 0.0 || guide == Guide::Free && pos.y <= floor + 0.1;
            if puff && !done {
                self.smoke(pos + back * size * 0.45, back * 5.0, 0.42, 1.5, 0.72);
            }
            if !done {
                i += 1;
                continue;
            }
            self.rockets.swap_remove(i);
            match guide {
                Guide::Target(_) => self.explosion(pos, 1.5),
                Guide::Free if pos.y > floor + 0.2 => self.flak(pos),
                Guide::Free if floor <= 0.05 => self.splash(Vec3::new(pos.x, 0.0, pos.z), 1.3),
                Guide::Free => self.burst(Vec3::new(pos.x, floor, pos.z), 0.8),
            }
        }
        // A big one is slower, like anything that is seen to fall from high
        self.blasts.retain_mut(|b| {
            b.age += dt / b.size.sqrt().clamp(0.7, 1.6);
            if b.age > 1.0 {
                b.pos += Vec3::new(0.5, 0.25, 0.2) * dt;
            }
            b.age < b.charge.play().2
        });
        self.pyres.retain_mut(|p| {
            p.age += dt;
            p.hungry += dt;
            p.hungry < PYRE_FADE
        });
        self.clock += dt;
        let wind = self.wind;
        let clock = self.clock;
        self.puffs.retain_mut(|p| {
            p.age += dt;
            p.vel *= 1.0 - (1.1 * dt).min(1.0);
            p.vel.y += 0.7 * dt;
            let gust = 0.85 + 0.30 * (clock * 1.1 + p.pos.x * 0.14 + p.pos.z * 0.11).sin();
            p.vel.x += wind.x * gust * 0.65 * dt;
            p.vel.z += wind.y * gust * 0.65 * dt;
            p.pos += p.vel * dt;
            p.size += p.grow * dt;
            p.age < p.life
        });
    }

    /// Transient chromatic aberration boost (`0.0..=1.0`) from nearby active explosions.
    pub fn blast_chroma_impulse(&self, eye: Vec3) -> f32 {
        let mut peak = 0.0f32;
        for b in &self.blasts {
            if b.age < 0.45 {
                let fade = (1.0 - b.age / 0.45).clamp(0.0, 1.0);
                let dist = b.pos.distance(eye);
                let reach = (b.size * 22.0).clamp(14.0, 65.0);
                if dist < reach {
                    let prox = (1.0 - dist / reach).clamp(0.0, 1.0);
                    peak = peak.max(fade * fade * (0.35 + 0.65 * prox));
                }
            }
        }
        peak.clamp(0.0, 1.0)
    }

    /// `zoomed` is a long lens far away: nothing is enlarged to stay visible.
    pub fn render(&mut self, renderer: &mut Renderer, zoomed: bool) {
        #[cfg(feature = "local-water-optics")]
        for ring in &self.water_rings {
            let fade = 1.0 - ring.age / ring.lifetime();
            let strength = (0.14 + ring.size * 0.12) * fade;
            let scale = ring.size.sqrt();
            if let Some(course) = ring.course {
                renderer.push_water_wake(ring.center, (1.8 + ring.age * 4.8) * scale, 0.20 + 0.25 * scale, strength, course);
            } else {
                renderer.push_water_ripple(ring.center, (0.15 + ring.age * 2.8) * scale, 0.15 + 0.20 * scale, strength);
            }
        }
        for &(pos, radius, life, rotation) in &self.craters {
            let fade = (life / 12.0).clamp(0.0, 1.0);
            renderer.push_decal(Decal {
                pos,
                normal: Vec3::Y,
                radius,
                rotation,
                kind: DecalKind::Crater,
                color: [0.16, 0.14, 0.12, 0.94 * fade],
            });
        }
        for b in &self.blasts {
            if b.age < 0.65 {
                let t = (b.age / 0.65).clamp(0.0, 1.0);
                let radius = (b.size * 9.5).clamp(4.0, 18.0) * (0.30 + 0.70 * t.sqrt());
                let strength = (1.1 + b.size * 0.35).min(1.85) * (1.0 - t) * (1.0 - t);
                renderer.push_foliage_blast(b.pos, radius, strength);
            }
            if b.age < 0.55 {
                let t = (b.age / 0.55).clamp(0.0, 1.0);
                let radius = (b.size * 11.0).clamp(5.0, 24.0);
                let strength = (0.85 + b.size * 0.35).min(1.4) * (1.0 - t) * (1.0 - t);
                renderer.push_shockwave(b.pos, radius, strength, t);
            }
        }
        for b in self.gpu_bursts.drain(..) {
            renderer.push_particle_burst(b);
        }
        for f in self.flashes.iter().filter(|f| f.2 > 0.0) {
            renderer.push_point_light(f.0, f.1, [1.0, 0.62, 0.28], 5.0 * f.2);
            renderer.push_heat_source(f.0, f.1 * 0.65, 1.35 * f.2);
            glow(renderer, f.0, f.1 * if zoomed { 0.12 } else { 0.24 }, [255, 160, 76], 0.7 * f.2);
        }
        for (k, d) in self.decoys.iter().enumerate() {
            let power = (1.0 - d.age / DECOY_LIFE).sqrt() * (0.8 + 0.2 * (d.age * 47.0 + k as f32).sin());
            glow(renderer, d.pos, 1.8, [255, 178, 96], 0.8 * power);
            glow(renderer, d.pos, 0.50, [255, 246, 220], 5.0 * power);
            // Enough lights to follow them, without filling the budget
            if k % 6 == 0 {
                renderer.push_point_light(d.pos, 30.0, [1.0, 0.80, 0.52], 2.4 * power);
            }
        }
        for s in &self.shells {
            let rot = Quat::from_rotation_arc(Vec3::Z, s.vel.normalize_or(Vec3::Z));
            // Thicker far away, or thin tracers would flicker between pixels.
            let far = if zoomed { 0.8 } else { 1.0 + s.pos.distance(renderer.camera_pos()) * 0.012 };
            let m = Mat4::from_scale_rotation_translation(Vec3::new(s.thick * far, s.thick * far, s.len / 1.8), rot, s.pos);
            renderer.submit(MeshId::Tracer, InstanceRaw::new(m, [s.color[0], s.color[1], s.color[2], 1.7]), s.pos, s.len * 0.5 + 1.5 + far);
        }
        for r in &self.rockets {
            let rot = Quat::from_rotation_arc(Vec3::Z, r.vel.normalize_or(Vec3::Z));
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(r.size), rot, r.pos);
            renderer.submit(MeshId::Missile, InstanceRaw::new(m, [1.0; 4]), r.pos, r.size * 0.6);
            let tail = r.pos - rot * Vec3::Z * r.size * 0.62;
            let m = Mat4::from_scale_rotation_translation(Vec3::new(5.0, 5.0, r.size * 0.45), rot, tail);
            renderer.submit(MeshId::Tracer, InstanceRaw::new(m, [1.0, 0.62, 0.22, 3.4]), tail, r.size);
        }
        let plumes = renderer.draws_plumes();
        if plumes {
            for b in &self.blasts {
                let (frame, next) = blast_frame(b.charge, b.age);
                // It goes only at the end: the simulation already thins it
                let life = b.charge.play().2;
                let late = ((b.age / life - 0.6) / 0.4).clamp(0.0, 1.0);
                let [red, green, blue] = b.charge.color(late);
                draw_plume(renderer, Plume { pos: b.pos, scale: 1.1 * b.size, frame, next, mirror: b.mirror, color: [red, green, blue, (250.0 * (1.0 - late * late)) as u8], heat: 1.0, erosion: late * 0.7 });
            }
            for (idx, p) in self.pyres.iter().enumerate() {
                let (frame, next) = pyre_frame(p.age / p.size.sqrt().clamp(0.7, 1.4));
                // Between two feedings it burns the same
                let left = 1.0 - ((p.hungry - 0.5) / (PYRE_FADE - 0.5)).clamp(0.0, 1.0);
                let young = ((p.age - PYRE_TIME) / 0.8).clamp(0.0, 1.0);
                let power = left * young;
                if idx < 4 && power > 0.05 {
                    let flicker = 0.84 + 0.16 * (p.age * 17.0 + idx as f32 * 2.3).sin();
                    let light_pos = p.pos + Vec3::Y * (0.9 * p.size);
                    renderer.push_point_light(light_pos, 11.0 * p.size.sqrt().clamp(0.7, 2.0), [1.0, 0.54, 0.16], 2.5 * power * flicker);
                    renderer.push_heat_source(light_pos, 4.5 * p.size.sqrt().clamp(0.7, 2.0), 0.75 * power);
                }
                draw_plume(renderer, Plume { pos: p.pos - Vec3::Y * 0.2 * p.size, scale: 1.05 * p.size, frame, next, mirror: (p.pos.x * 7.0).sin() > 0.0, color: [14, 13, 13, (245.0 * power) as u8], heat: left, erosion: 1.0 - left });
            }
        }
        for p in self.puffs.iter().filter(|p| !(plumes && p.plume)) {
            let k = p.age / p.life;
            let grown = 0.5 + 0.5 * (p.age / 0.12).min(1.0);
            let heat = if p.age < p.fire { 1.0 - 0.75 * p.age / p.fire } else if p.fire > 0.0 { (0.25 - (p.age - p.fire) * 0.8).max(0.0) } else { 0.0 };
            // Cools down and mixes with the air
            let color = p.color.map(|c| ((c + 0.22 * k).min(1.0) * 255.0) as u8);
            let fade = (1.0 - k) * (1.0 - k * 0.4);
            renderer.submit_sprite(Sprite {
                pos: p.pos.to_array(),
                size: p.size * grown * 1.7,
                color: [color[0], color[1], color[2], (p.dense * fade.clamp(0.0, 1.0) * 255.0) as u8],
                turn: p.turn + p.age * 0.12,
                heat,
                erosion: k * k * 0.75,
            });
        }
    }
}

/// Halo of light in the air.
pub fn glow(renderer: &mut Renderer, pos: Vec3, size: f32, color: [u8; 3], strength: f32) {
    renderer.submit_sprite(Sprite { pos: pos.to_array(), size, color: [color[0], color[1], color[2], 255], turn: 0.0, heat: -strength.max(0.001), erosion: 0.0 });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plumes_play_their_part_of_the_sheet() {
        assert_eq!(smoke_sheet().len() as u32, SIDES + SIDES / 2);
        let mut before = [0.0; 3];
        for k in 0..=700 {
            let age = k as f32 * 0.01;
            for (charge, before) in [Charge::Fuel, Charge::Shell, Charge::Dirt([0; 3])].into_iter().zip(&mut before) {
                let (f, next) = blast_frame(charge, age);
                let first = charge.play().0;
                assert!(f >= *before && f >= first as f32 && next < first + PART && next == f as u32 + 1, "{charge:?} {age}: {f} {next}");
                let (top, after) = above(f);
                let own = SIDES + first / 2..SIDES + first / 2 + PART / 2;
                assert!(own.contains(&(top as u32)) && own.contains(&after), "{charge:?} {age}: {top} {after}");
                *before = f;
            }
            let (f, next) = pyre_frame(age);
            let (top, after) = above(f);
            let fire = SIDES + PART / 2..SIDES + PART;
            assert!(fire.contains(&(top as u32)) && fire.contains(&after), "{age}: {top} {after}");
            assert!((PART as f32..(2 * PART) as f32).contains(&f) && (PART..2 * PART).contains(&next), "{age}: {f} {next}");
        }
        // One fire fed many times is one fire, and it goes out
        let mut o = Ordnance::default();
        for _ in 0..30 {
            o.blaze(Vec3::X, 1.0);
            o.update(0.1);
        }
        assert_eq!(o.pyres.len(), 1);
        (0..20).for_each(|_| o.update(0.1));
        assert!(o.pyres.is_empty());
        (0..90).for_each(|_| o.explosion(Vec3::ZERO, 1.0));
        assert_eq!(o.blasts.len(), MAX_BLASTS);
    }

    #[test]
    fn missiles_hit_their_target_and_lists_stay_bounded() {
        let mut o = Ordnance::default();
        let goal = Vec3::new(60.0, 1.0, -140.0);
        o.missile(Vec3::new(0.0, 70.0, 0.0), Vec3::new(0.0, 0.0, 80.0), goal);
        let mut hit = None;
        for _ in 0..720 {
            o.update(1.0 / 60.0);
            if let Some(b) = o.bursts.first() {
                hit = Some(b.pos);
                break;
            }
        }
        assert!(hit.is_some_and(|p| p.distance(goal) < 1.0), "{hit:?}");
        for _ in 0..400 {
            o.explosion(goal, 1.0);
            o.flak(goal);
        }
        assert!(o.puffs.len() <= MAX_PUFFS && o.shells.len() <= MAX_SHELLS);
    }
}
