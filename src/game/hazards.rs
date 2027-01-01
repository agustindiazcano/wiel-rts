//! Surfaces and clouds that harm whoever is in them, drums that hold them, and how they react to each
//! other: fire runs over fuel, water cools ordinary fires, toxic gas blows up, and an explosion sets off the
//! drums around. What they leave on a body is in `harm.rs`.
//!
//! The lists have a fixed size: when one is full, the oldest thing that somebody spilled gives way.

use core::fmt::Write as _;

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use wiel_engine::font::{draw_text, StackText};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::harm::{Harm, Nature, Status, SAFE_DOSE};
use crate::game::shock::{Level, Shock};
use super::ids::MeshId;
use super::models::terrain_height;
use super::ordnance::Ordnance;
use super::sound::bank::Sfx;
use super::world::{Spot, StaticProp, World};
use super::zombie::Hurt;
use super::items::ItemKind;
use super::{infection, Game};

mod motors;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Stuff {
    Fuel,
    Fire,
    Water,
    /// Corrosive green liquid.
    Poison,
    /// Gas: it floats, and it burns all at once.
    Toxin,
    Radiation,
    /// What the infected leave: it gets in through any wound.
    Biomass,
}

impl Stuff {
    pub const ALL: [Self; 7] = [Self::Fuel, Self::Fire, Self::Water, Self::Poison, Self::Toxin, Self::Radiation, Self::Biomass];

    pub fn name(self) -> &'static str {
        match self {
            Self::Fuel => "fuel",
            Self::Fire => "fire",
            Self::Water => "water",
            Self::Poison => "poison",
            Self::Toxin => "toxin",
            Self::Radiation => "radiation",
            Self::Biomass => "biomass",
        }
    }

    /// Nobody walks into it on purpose.
    fn harms(self) -> bool {
        !matches!(self, Self::Fuel | Self::Water)
    }

    /// Seconds that a spill of it lasts.
    fn lasts(self) -> f32 {
        match self {
            Self::Fuel => 90.0,
            Self::Fire => 11.0,
            Self::Water => 60.0,
            Self::Poison => 40.0,
            Self::Toxin => 16.0,
            Self::Radiation => 180.0,
            Self::Biomass => 60.0,
        }
    }
}

/// A round stain on the ground, or a cloud over it.
#[derive(Copy, Clone, Debug)]
pub struct Pool {
    fueled: bool,
    pub stuff: Stuff,
    pub at: Vec3,
    pub radius: f32,
    /// Seconds left. The ones of the map have no end.
    pub left: f32,
    /// Seconds next to a flame.
    heat: f32,
    /// Grows up to its radius in its first moments.
    age: f32,
}

impl Pool {
    fn xz(&self) -> Vec2 {
        Vec2::new(self.at.x, self.at.z)
    }

    /// Radius that it covers now.
    pub fn reach(&self) -> f32 {
        self.radius * (0.35 + self.age * 1.6).min(1.0) * (self.left / 1.5).clamp(0.0, 1.0).sqrt()
    }

    fn holds(&self, p: Vec2, feet: f32) -> bool {
        let tall = match self.stuff {
            Stuff::Toxin | Stuff::Radiation => 2.4,
            Stuff::Fire => 1.2,
            _ => 0.35,
        };
        (-0.6..tall).contains(&(feet - self.at.y)) && self.xz().distance_squared(p) < self.reach().powi(2)
    }
}

const MOST: usize = 96;
const MOST_KEGS: usize = 64;
const MOST_THROWN: usize = 8;
/// Seconds that fuel stands a flame next to it.
const CATCH: f32 = 0.30;
/// Health of a drum, and seconds that it burns before it blows up.
const KEG: f32 = 42.0;
const FUSE: f32 = 2.6;
/// Radius and damage of a drum of fuel, and of a cloud of gas.
pub const KEG_BLAST: (f32, f32) = (6.2, 230.0);
const GAS_BLAST: f32 = 75.0;
/// Seconds between two flames of everything that burns.
const FLAME: f32 = 0.11;
/// Farther than this from the camera, burning units give no sprites.
const SHOWN: f32 = 70.0;

/// Something that the rest of the game has to see to.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Event {
    /// A blast: place, radius, damage and size of the fireball.
    Blast(Vec3, f32, f32, f32),
    /// Something caught fire.
    Lit(Vec3),
    /// A fire that water put out.
    Steam(Vec3),
    /// A drum broke, or a can landed.
    Splash(Vec3, Stuff),
}

/// A drum of the map with something inside.
#[derive(Copy, Clone, Debug)]
pub struct Keg {
    prop: usize,
    pub stuff: Stuff,
    hp: f32,
    /// Seconds until it blows up, once it burns.
    fuse: Option<f32>,
    leaked: bool,
}

/// Fuel, or anything else, in the air.
#[derive(Copy, Clone, Debug)]
struct Thrown {
    stuff: Stuff,
    pos: Vec3,
    vel: Vec3,
    size: f32,
    turn: f32,
}

pub struct Hazards {
    pub pools: Vec<Pool>,
    pub kegs: Vec<Keg>,
    thrown: Vec<Thrown>,
    pub events: Vec<Event>,
    /// Where somebody fell into the water in this frame.
    pub plunges: Vec<Vec3>,
    /// Units hurt in this frame.
    hits: Vec<Hurt>,
    beat: f32,
    /// Time for the next flames.
    lick: bool,
    /// Pool that is looked at for parked cars, and part of a unit of the extinguisher that was spent.
    turn: usize,
    spent: f32,
}

/// What a drum holds, by its color.
pub fn inside(color: [f32; 4]) -> Option<Stuff> {
    let [r, g, b, _] = color;
    if r > 2.0 * g && r > 2.0 * b {
        Some(Stuff::Fuel)
    } else if r > 2.0 * b && g > 2.0 * b {
        Some(Stuff::Radiation)
    } else if g > 1.6 * r && g > 1.6 * b {
        Some(Stuff::Poison)
    } else if b > 1.8 * r {
        Some(Stuff::Water)
    } else {
        None
    }
}

fn on_ground(p: Vec2) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y), p.y)
}

fn is_there(prop: &StaticProp) -> bool {
    prop.collider.is_some() && prop.mesh == MeshId::Barrel
}

impl Default for Hazards {
    fn default() -> Self {
        Self {
            pools: Vec::with_capacity(MOST),
            kegs: Vec::with_capacity(MOST_KEGS),
            thrown: Vec::with_capacity(MOST_THROWN),
            events: Vec::with_capacity(32),
            plunges: Vec::with_capacity(32),
            hits: Vec::with_capacity(128),
            beat: 0.0,
            lick: false,
            turn: 0,
            spent: 0.0,
        }
    }
}

impl Hazards {
    /// Everything as the map has it.
    pub fn reset(&mut self, world: &World) {
        self.pools.clear();
        self.thrown.clear();
        self.events.clear();
        self.kegs.clear();
        for &(stuff, p, radius) in world.stains.iter().take(MOST / 2) {
            self.pools.push(Pool { fueled: false, stuff, at: on_ground(p), radius, left: f32::INFINITY, heat: 0.0, age: 9.0 });
        }
        let full = world.props.iter().enumerate().filter(|(_, p)| is_there(p)).filter_map(|(k, p)| inside(p.color).map(|s| (k, s)));
        self.kegs.extend(full.take(MOST_KEGS).map(|(prop, stuff)| Keg { prop, stuff, hp: KEG, fuse: None, leaked: false }));
    }

    pub fn spill(&mut self, stuff: Stuff, at: Vec3, radius: f32) {
        self.deposit(stuff, at, radius, false);
    }

    fn deposit(&mut self, stuff: Stuff, at: Vec3, radius: f32, fueled: bool) {
        // More of the same on the same place makes it larger.
        if let Some(p) = self.pools.iter_mut().find(|p| p.stuff == stuff && p.fueled == fueled && p.left.is_finite() && p.at.distance(at) < p.radius * 0.5) {
            p.radius = (p.radius.powi(2) + radius.powi(2) * 0.5).sqrt().min(6.0);
            p.left = p.left.max(stuff.lasts());
            return;
        }
        if self.pools.len() >= MOST {
            let old = self.pools.iter().enumerate().filter(|(_, p)| p.left.is_finite()).min_by(|a, b| a.1.left.total_cmp(&b.1.left));
            let Some((k, _)) = old else { return };
            self.pools.swap_remove(k);
        }
        self.pools.push(Pool { fueled, stuff, at, radius, left: stuff.lasts(), heat: 0.0, age: 0.0 });
    }

    /// Something in the air: it spills where it lands.
    pub fn throw(&mut self, stuff: Stuff, pos: Vec3, vel: Vec3, size: f32) {
        if self.thrown.len() < MOST_THROWN {
            self.thrown.push(Thrown { stuff, pos, vel, size, turn: 0.0 });
        }
    }

    /// A flame passes by `p`: fuel and drums around catch fire.
    pub fn torch(&mut self, p: Vec2, reach: f32, world: &World) {
        for pool in self.pools.iter_mut().filter(|q| matches!(q.stuff, Stuff::Fuel | Stuff::Toxin)) {
            if pool.xz().distance(p) < pool.reach() + reach {
                pool.heat = CATCH;
            }
        }
        for k in self.kegs.iter_mut().filter(|k| k.stuff == Stuff::Fuel && k.fuse.is_none()) {
            let Some(prop) = world.props.get(k.prop).filter(|p| is_there(p)) else { continue };
            if Vec2::new(prop.center.x, prop.center.z).distance(p) < reach + 0.6 {
                k.fuse = Some(FUSE);
            }
        }
    }

    /// A blast at `at`: whatever can burn around it does, and the drums break.
    pub fn jolt(&mut self, at: Vec3, radius: f32, world: &World) {
        self.torch(Vec2::new(at.x, at.z), radius * 0.6, world);
        for k in &mut self.kegs {
            let Some(prop) = world.props.get(k.prop).filter(|p| is_there(p)) else { continue };
            let d = prop.center.distance(at);
            if d < radius + 0.6 {
                // One after the other, from the closest one
                let soon = 0.10 + 0.07 * d;
                k.fuse = Some(k.fuse.map_or(soon, |f| f.min(soon)));
            }
        }
    }

    /// A bullet hit a wall at `at`: is it a drum?
    pub fn pierce(&mut self, at: Vec3, damage: f32, world: &World) -> bool {
        let struck = self.kegs.iter_mut().find(|k| {
            let c = world.props.get(k.prop).filter(|p| is_there(p)).and_then(|p| p.collider);
            c.is_some_and(|c| at.cmpge(c.min - 0.08).all() && at.cmple(c.max + 0.08).all())
        });
        let Some(k) = struck else { return false };
        k.hp -= damage;
        let floor = world.props[k.prop].center;
        let floor = Vec3::new(floor.x, terrain_height(floor.x, floor.z), floor.z);
        if k.hp <= 0.0 {
            k.fuse = Some(0.0);
        } else if k.stuff == Stuff::Fuel && k.fuse.is_none() && k.hp < KEG * 0.7 {
            k.fuse = Some(FUSE);
        }
        if !std::mem::replace(&mut k.leaked, true) {
            let stuff = k.stuff;
            self.spill(stuff, floor, 1.3);
        }
        true
    }

    pub fn update(&mut self, dt: f32, world: &mut World) {
        self.events.clear();
        self.beat -= dt;
        self.lick = self.beat <= 0.0;
        if self.lick {
            self.beat = FLAME;
        }
        self.fly(dt, world);
        let rain = rainfall(world);
        for p in &mut self.pools {
            if p.stuff != Stuff::Fire || p.fueled { continue; }
            if submerged(world, p.at) || (rain > 0.0 && p.radius <= 1.5 && p.age * rain >= p.radius
                && world.trace(p.at + Vec3::Y * 0.2, Vec3::Y, 50.0).is_none()) {
                p.left = 0.0;
                self.events.push(Event::Steam(p.at));
            }
        }
        self.react(dt);
        for i in 0..self.kegs.len() {
            let Some(left) = self.kegs[i].fuse else { continue };
            self.kegs[i].fuse = Some(left - dt);
            if left - dt <= 0.0 {
                self.burst(i, world);
            }
        }
        self.kegs.retain(|k| k.fuse.is_none_or(|f| f > 0.0));
    }

    fn fly(&mut self, dt: f32, world: &World) {
        let mut k = 0;
        while k < self.thrown.len() {
            let t = &mut self.thrown[k];
            t.vel.y -= 9.8 * dt;
            t.turn += dt * 7.0;
            let step = t.vel.length() * dt;
            let dir = t.vel.normalize_or(Vec3::NEG_Y);
            match world.trace(t.pos, dir, step.max(0.02)) {
                None => {
                    t.pos += dir * step;
                    k += 1;
                }
                Some((d, _)) => {
                    let (t, at) = (*t, t.pos + dir * d);
                    self.thrown.swap_remove(k);
                    self.spill(t.stuff, on_ground(Vec2::new(at.x, at.z)), t.size);
                    self.events.push(Event::Splash(at, t.stuff));
                }
            }
        }
    }

    /// What the pools do to each other.
    fn react(&mut self, dt: f32) {
        let n = self.pools.len();
        for i in 0..n {
            self.pools[i].left -= dt;
            self.pools[i].age += dt;
            if self.pools[i].stuff != Stuff::Fire || self.pools[i].left <= 0.0 {
                continue;
            }
            let fire = self.pools[i];
            let (at, reach, y) = (self.pools[i].xz(), self.pools[i].reach(), self.pools[i].at.y);
            for j in 0..n {
                let q = &mut self.pools[j];
                let d = q.xz().distance(at);
                if d > reach + q.reach() + 0.15 || (q.at.y - y).abs() > 1.5 {
                    continue;
                }
                match q.stuff {
                    Stuff::Fuel | Stuff::Toxin => q.heat += dt,
                    // Deep enough in the water, the fire goes out.
                    Stuff::Water if !fire.fueled && d + fire.radius <= q.reach() && q.left > 0.0 => {
                        q.left -= dt * 6.0;
                        if self.pools[i].left > 0.0 {
                            self.pools[i].left = 0.0;
                            self.events.push(Event::Steam(self.pools[i].at));
                        }
                    }
                    _ => {}
                }
            }
        }
        for i in 0..n {
            let p = self.pools[i];
            if p.heat < CATCH || p.left <= 0.0 {
                continue;
            }
            match p.stuff {
                Stuff::Fuel => {
                    self.pools[i] = Pool { fueled: true, stuff: Stuff::Fire, left: 7.0 + 2.2 * p.radius, heat: 0.0, age: 0.3, ..p };
                    self.events.push(Event::Lit(p.at));
                }
                Stuff::Toxin => {
                    self.pools[i].left = 0.0;
                    self.events.push(Event::Blast(p.at + Vec3::Y * 0.9, p.radius + 1.0, GAS_BLAST, 0.8));
                }
                _ => {}
            }
        }
        self.pools.retain(|p| p.left > 0.0);
    }

    fn burst(&mut self, i: usize, world: &mut World) {
        let Keg { prop, stuff, .. } = self.kegs[i];
        // Whoever lifted it took it away.
        let Some(at) = world.props.get(prop).filter(|p| is_there(p)).map(|p| p.center) else { return };
        world.take(&Spot::Prop(prop));
        let floor = Vec3::new(at.x, terrain_height(at.x, at.z), at.z);
        match stuff {
            Stuff::Fuel => {
                self.events.push(Event::Blast(at, KEG_BLAST.0, KEG_BLAST.1, 1.1));
                self.deposit(Stuff::Fire, floor, 3.2, true);
                // Burning fuel all around
                for k in 0..3 {
                    let a = at.x * 3.1 + at.z + k as f32 * 2.1;
                    let to = floor + Vec3::new(a.cos(), 0.0, a.sin()) * 3.4;
                    self.deposit(Stuff::Fire, on_ground(Vec2::new(to.x, to.z)), 1.3, true);
                }
            }
            Stuff::Poison => {
                self.spill(Stuff::Poison, floor, 3.0);
                self.spill(Stuff::Toxin, floor, 3.6);
            }
            s => self.spill(s, floor, 3.6),
        }
        self.events.push(Event::Splash(at, stuff));
    }

    /// Leaves its mark on a body with the feet at `feet`. Returns whether it stands on something
    /// that spreads the infection.
    pub fn touch(&mut self, map: super::ids::MapId, feet: Vec3, status: &mut Status, dt: f32, plan: Option<&super::custom::Plan>) -> bool {
        use super::{ids::MapId, models};
        // Only actual water surfaces count. Underground rooms also have negative Y.
        let depth = match map {
            MapId::SnowTown if models::relief::is_hole(feet.x, feet.z) => -feet.y,
            MapId::Custom => plan.and_then(|p| p.submersion(feet)).map_or(0.0, |(_, depth)| depth),
            MapId::BigCity | MapId::EmptyCity => models::bigcity::WATER_Y - feet.y,
            MapId::Carrier | MapId::Fortress => -feet.y,
            MapId::Normandy if feet.z < models::normandy::waterline(feet.x) => -feet.y,
            _ => 0.0,
        };
        status.submerge(dt, depth);
        let p = Vec2::new(feet.x, feet.z);
        let mut sick = false;
        if crate::game::soil::stand(feet, status, dt) && self.plunges.len() < self.plunges.capacity() {
            self.plunges.push(feet);
        }
        for q in &mut self.pools {
            if !q.holds(p, feet.y) {
                continue;
            }
            match q.stuff {
                Stuff::Fuel => {
                    status.soak(dt * 0.8);
                    if status.burning() {
                        q.heat = CATCH;
                    }
                }
                Stuff::Fire => {
                    status.ignite();
                }
                Stuff::Water => status.douse(1.0),
                Stuff::Poison => status.poison = (status.poison + dt * 0.6).min(1.0),
                Stuff::Toxin => status.toxin = (status.toxin + dt * 0.8).min(1.0),
                // Stronger toward the middle
                Stuff::Radiation => status.rads = (status.rads + dt * 0.14 * (1.2 - q.xz().distance(p) / q.radius.max(0.1))).min(1.0),
                Stuff::Biomass => sick = true,
            }
        }
        sick
    }

    /// The gas and the fire burn who breathes in them; a splash reaches who is next to it.
    fn splash(&self, at: Vec3, stuff: Stuff, feet: Vec3, status: &mut Status) {
        if feet.distance(at) > 2.6 {
            return;
        }
        match stuff {
            Stuff::Fuel => status.soak(0.85),
            Stuff::Water => status.douse(1.0),
            Stuff::Poison => status.poison = (status.poison + 0.4).min(1.0),
            _ => {}
        }
    }

    /// Places that nobody in their right mind crosses.
    pub fn dangers(&self) -> impl Iterator<Item = (Vec2, f32)> + '_ {
        self.pools.iter().filter(|p| p.stuff.harms()).map(|p| (p.xz(), p.reach()))
    }

    pub fn count(&self, stuff: Stuff) -> usize {
        self.pools.iter().filter(|p| p.stuff == stuff).count()
    }

    /// Flames, gas and smoke of this frame.
    fn breathe(&mut self, ordnance: &mut Ordnance, world: &World, eye: Vec3) {
        if !self.lick {
            return;
        }
        let mut rng = crate::game::dice::dice();
        for p in self.pools.iter().filter(|p| p.at.distance_squared(eye) < 130.0 * 130.0) {
            let r = p.reach();
            let mut spot = |r: f32| {
                let off = Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU)) * r * rng.gen::<f32>().sqrt();
                p.at + Vec3::new(off.x, 0.0, off.y)
            };
            match p.stuff {
                Stuff::Fire => {
                    let n = (r * 0.9).ceil().min(4.0) as usize;
                    for _ in 0..n {
                        ordnance.lick(spot(r * 0.9) + Vec3::Y * 0.15, 0.55 + 0.10 * r.min(4.0));
                    }
                }
                Stuff::Toxin => ordnance.fume(spot(r * 0.8) + Vec3::Y * 0.6, 0.9 + 0.2 * r, [0.40, 0.62, 0.14]),
                Stuff::Poison if spot(1.0).x.fract().abs() < 0.12 => ordnance.fume(spot(r * 0.8) + Vec3::Y * 0.1, 0.35, [0.30, 0.55, 0.12]),
                _ => {}
            }
        }
        for k in self.kegs.iter().filter(|k| k.fuse.is_some() && k.stuff == Stuff::Fuel) {
            if let Some(p) = world.props.get(k.prop) {
                ordnance.lick(p.center + Vec3::Y * 0.5, 0.55);
            }
        }
    }

    pub fn render(&self, renderer: &mut Renderer, time: f32) {
        let eye = renderer.camera_pos();
        let mut lights = 0;
        for (i, p) in self.pools.iter().enumerate() {
            let r = p.reach();
            if r < 0.05 || p.at.distance_squared(eye) > 160.0 * 160.0 {
                continue;
            }
            let (mesh, tint) = match p.stuff {
                Stuff::Fuel => (MeshId::Puddle, [0.050, 0.036, 0.045, 1.0]),
                Stuff::Fire => (MeshId::Puddle, [0.030, 0.022, 0.018, 1.0]),
                Stuff::Water => (MeshId::Puddle, [0.12, 0.22, 0.30, 1.0]),
                Stuff::Poison => (MeshId::PuddleGlow, [0.035, 0.13, 0.012, 1.0]),
                Stuff::Radiation => (MeshId::PuddleGlow, [0.14, 0.115, 0.008, 1.0]),
                Stuff::Biomass => (MeshId::Creep, [0.95, 0.60, 0.60, 1.0]),
                Stuff::Toxin => (MeshId::Puddle, [0.10, 0.15, 0.05, 1.0]),
            };
            // Each one a hair over the one before, so that they do not fight for the same pixels.
            let at = p.at + Vec3::Y * (0.012 + 0.0016 * (i % 24) as f32);
            let flat = if p.stuff == Stuff::Toxin { r * 0.5 } else { r };
            let m = Mat4::from_scale_rotation_translation(Vec3::new(flat, 1.0, flat), Quat::from_rotation_y(p.at.x * 1.7 + p.at.z), at);
            renderer.submit(mesh, InstanceRaw::new(m, tint), at, r + 0.2);
            let light = match p.stuff {
                Stuff::Fire => Some(([1.0, 0.48, 0.14], 2.6 + 0.5 * (time * 11.0 + p.at.x).sin(), 5.0 + 1.6 * r)),
                Stuff::Poison => Some(([0.36, 1.0, 0.16], 0.8, 3.0 + r)),
                Stuff::Radiation => Some(([0.85, 0.95, 0.20], 0.9 + 0.2 * (time * 2.0).sin(), 3.0 + r)),
                _ => None,
            };
            // The engine has room for a few: the rest of the game needs some too.
            if let Some((color, power, radius)) = light.filter(|_| lights < 6 && p.at.distance_squared(eye) < 60.0 * 60.0) {
                lights += 1;
                renderer.push_point_light(p.at + Vec3::Y * 0.9, radius, color, power);
            }
        }
        for t in &self.thrown {
            let m = Mat4::from_rotation_translation(Quat::from_rotation_y(t.turn) * Quat::from_rotation_x(t.turn * 1.4), t.pos);
            renderer.submit(MeshId::JerryCan, InstanceRaw::new(m, [1.0; 4]), t.pos, 0.6);
        }
    }
}

fn rainfall(world: &World) -> f32 {
    world.made.as_ref().map_or(if world.map_id == super::ids::MapId::Blackstorm { 1.0 } else { 0.0 },
        |m| m.plan.dial(super::custom::dials::Dial::Rain))
}

fn submerged(world: &World, at: Vec3) -> bool {
    in_water(world.map_id, world.made.as_ref().map(|m| &m.plan), at)
}

fn in_water(map: super::ids::MapId, plan: Option<&super::custom::Plan>, at: Vec3) -> bool {
    use super::ids::MapId::*;
    if map == Custom {
        return plan.is_some_and(|p| p.submersion(at).is_some());
    }
    at.y <= 0.05 && match map {
        Carrier | Fortress | Normandy => terrain_height(at.x, at.z) <= 0.0,
        BigCity | EmptyCity => terrain_height(at.x, at.z) < -0.01,
        _ => false,
    }
}

/// Share of a blast that reaches somebody at `d` meters from it.
pub fn share(d: f32, radius: f32) -> f32 {
    if d > radius { 0.0 } else { 1.0 - 0.67 * (d / radius).clamp(0.0, 1.0) }
}

impl Game {
    /// Pools, drums and what they do to everybody.
    pub(super) fn update_hazards(&mut self, dt: f32) {
        self.hazards.update(dt, &mut self.world);
        let rain = rainfall(&self.world);
        let map = self.world.map_id;
        let plan = self.world.made.as_ref().map(|m| &m.plan);
        if let Some(pos) = self.haul.thing.as_ref().map(|item| self.held_place(item)) {
            self.haul.thing.as_mut().unwrap().pos = pos;
        }
        for item in self.world.loose.iter_mut().chain(self.haul.thing.iter_mut()) {
            let at = item.pos;
            let touches = |stuff| self.hazards.pools.iter().any(|p| p.stuff == stuff && p.holds(Vec2::new(at.x, at.z), at.y));
            if in_water(map, plan, at) || touches(Stuff::Water) {
                if item.burning > 0.0 { self.hazards.events.push(Event::Steam(at)); }
                item.burning = 0.0;
            } else {
                if touches(Stuff::Fire) { item.burning = 5.0; }
                item.burning = (item.burning - dt * (1.0 + 4.0 * rain)).max(0.0);
                if self.hazards.lick && item.burning > 0.0 {
                    self.ordnance.lick(item.middle() + Vec3::Y * item.half().y, 0.8);
                }
            }
        }
        self.burn_vehicles(dt);
        for k in 0..self.hazards.events.len() {
            match self.hazards.events[k] {
                Event::Blast(at, radius, damage, size) => {
                    self.world_changed = true;
                    self.ordnance.explosion(at, size);
                    self.detonate(at, radius, damage);
                    self.hurt_friends(at, radius, damage, 0.8);
                }
                Event::Lit(at) => self.sound.play(Sfx::Dash, at),
                Event::Steam(at) => {
                    for _ in 0..3 {
                        self.ordnance.mist(at + Vec3::Y * 0.4, Vec3::Y * 1.6, 1.2, 1.6);
                    }
                    self.sound.play(Sfx::Dash, at);
                }
                Event::Splash(at, stuff) => {
                    self.world_changed = true;
                    let p = Vec2::new(at.x, at.z);
                    self.nav.touch(&self.world, p - 1.0, p + 1.0);
                    self.world.changes.note(p - 1.0, p + 1.0);
                    self.sound.play(Sfx::HitMetal, at);
                    let hazards = &mut self.hazards;
                    hazards.splash(at, stuff, self.player.world_pos(), &mut self.player.harm.status);
                    for a in self.allies.allies.iter_mut().filter(|a| a.is_up()) {
                        let feet = a.feet();
                        hazards.splash(at, stuff, feet, &mut a.harm.status);
                    }
                    self.zombies.for_each_status(|feet, status| hazards.splash(at, stuff, feet, status));
                }
            }
        }
        self.suffer(dt);
        let eye = self.camera.eye_position();
        self.hazards.breathe(&mut self.ordnance, &self.world, eye);
        self.allies.dangers.clear();
        let cars = self.vehicles.list.iter().filter(|v| v.on_fire()).map(|v| (v.xz(), if v.until_blast().is_some() { 7.0 } else { 3.0 }));
        self.allies.dangers.extend(cars.chain(self.hazards.dangers()).take(48));
    }

    /// Conditions of every body, and the damage they do.
    fn suffer(&mut self, dt: f32) {
        let (sickens, lick) = (self.menu.threat.infection, self.hazards.lick);
        let map = self.world.map_id;
        let eye = self.camera.eye_position();
        // The player
        if self.player.alive && self.player.aboard.is_none() {
            let feet = self.player.world_pos();
            let mut status = self.player.harm.status;
            let sick = self.hazards.touch(map, feet, &mut status, dt, self.world.made.as_ref().map(|m| &m.plan));
            if self.god_mode {
                (status.fire, status.poison, status.toxin, status.venom, status.rads, status.cold) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            } else if sick && sickens {
                self.player.load = infection::bitten(self.player.load, dt * 4.0);
            }
            let damage = status.tick(dt, Nature::Human);
            self.player.harm.status = status;
            if status.burning() && lick {
                self.ordnance.lick(feet + Vec3::Y * 0.8, 0.5);
            }
            if damage > 0.0 && !self.god_mode {
                self.wound_player(damage, 0.12);
            }
            if self.god_mode {
                self.player.harm.legs = 0.0;
            }
        }
        // The squad
        for i in 0..self.allies.allies.len() {
            let a = &mut self.allies.allies[i];
            if !a.is_up() || a.seat.is_some() || a.climbing.is_some() {
                continue;
            }
            let feet = a.feet();
            let sick = self.hazards.touch(map, feet, &mut a.harm.status, dt, self.world.made.as_ref().map(|m| &m.plan));
            if sick && sickens {
                a.load = infection::bitten(a.load, dt * 4.0);
            }
            let damage = a.harm.status.tick(dt, Nature::Human);
            if a.harm.status.burning() && lick && feet.distance(eye) < SHOWN {
                self.ordnance.lick(feet + Vec3::Y * (0.9 - 0.6 * a.prone), 0.5);
            }
            if damage > 0.0 && self.allies.hurt(i, damage) {
                self.sound.play(Sfx::Hurt, feet + Vec3::Y);
            }
        }
        // The hostiles
        let (hazards, ordnance) = (&mut self.hazards, &mut self.ordnance);
        let mut hits = std::mem::take(&mut hazards.hits);
        self.zombies.suffer(dt, &mut hits, |feet, status| {
            hazards.touch(map, feet, status, dt, self.world.made.as_ref().map(|m| &m.plan));
            if status.burning() && lick && feet.distance_squared(eye) < SHOWN * SHOWN {
                ordnance.lick(feet + Vec3::Y * 0.8, 0.5);
            }
        });
        for hit in &hits {
            if hit.killed {
                let (g, xp) = Self::kill_reward(hit.kind);
                self.player.add_reward(g, xp);
                self.sound.hit(hit.pos, hit.kind, true, self.world.map_id, true);
            }
        }
        self.hazards.hits = hits;
    }

    /// Damage that comes from no bite nor bullet.
    pub(super) fn wound_player(&mut self, damage: f32, shake: f32) -> bool {
        let died = self.player.take_damage(damage);
        self.effects.trigger_damage((damage / 28.0).clamp(0.20, 0.95));
        self.camera.add_shake(if died { 0.85 } else { shake }, 0.2);
        self.sound.play(Sfx::Hurt, self.player.eye_world_pos());
        died
    }

    /// What a blast does to the player and the squad, with `part` of its damage. Whoever is too close
    /// is torn apart.
    pub(super) fn hurt_friends(&mut self, at: Vec3, radius: f32, damage: f32, part: f32) {
        let shock = Shock { at, radius, damage };
        if !self.player.is_dead() && self.player.aboard.is_none() && !self.god_mode {
            let feet = self.player.world_pos();
            let d = (feet + Vec3::Y * 0.8).distance(at) - self.player.radius;
            let (open, level) = self.feel_shock(&shock, feet, d, self.player.pose().1 > 0.5 || self.player.down.is_some());
            let hit = damage * part * share(d, radius) * open;
            if hit > 0.0 {
                if self.player.hull <= 0.0 {
                    match level {
                        Level::Thrown(v) => self.player.thrown.throw(v),
                        Level::Pushed(v) => self.player.velocity += Vec2::new(v.x, v.z),
                        _ => {}
                    }
                }
                let hp = self.player.hp;
                if self.wound_player(hit, 0.5) {
                    if hit > hp * 1.6 && d < radius * 0.5 {
                        // There is nobody left to treat.
                        self.player.finish();
                        self.player.torn = true;
                        self.gore.soldier(feet, self.player.yaw, at, self.player.outfit);
                    }
                } else if self.player.alive && hit > hp * 0.45 {
                    self.player.harm.legs = self.player.harm.legs.max(1.2);
                }
            }
        }
        for i in 0..self.allies.allies.len() {
            let a = &self.allies.allies[i];
            if a.vital.is_dead() || a.hidden() || a.carried.is_some() {
                continue;
            }
            let (feet, hp, yaw, outfit) = (a.feet(), a.hp, a.yaw, a.outfit);
            let d = (feet + Vec3::Y * 0.8).distance(at) - 0.35;
            let (open, level) = self.feel_shock(&shock, feet, d, a.prone > 0.5 || !a.is_up());
            let hit = damage * part * share(d, radius) * open;
            if hit <= 0.0 {
                continue;
            }
            match level {
                Level::Thrown(v) if self.allies.allies[i].seat.is_none() => self.allies.allies[i].thrown.throw(v),
                Level::Pushed(v) => self.allies.nudge(i, v),
                _ => {}
            }
            let fell = self.allies.hurt(i, hit);
            let a = &mut self.allies.allies[i];
            if hit > hp * 1.6 && d < radius * 0.5 {
                a.tear();
                self.gore.soldier(feet, yaw, at, outfit);
                self.sound.play(Sfx::Hurt, feet + Vec3::Y);
            } else if !fell && hit > hp * 0.45 {
                a.harm.legs = a.harm.legs.max(1.2);
            }
        }
    }

    /// Conditions of the player, over the health bar.
    pub(super) fn render_status_hud(&self, renderer: &mut Renderer) {
        let Harm { status: s, .. } = self.player.harm;
        if !self.player.alive {
            return;
        }
        let aspect = (self.screen_w / self.screen_h).max(0.5);
        let (h, w) = (0.0165, 0.0165 * 0.66 / aspect);
        let mut y = 0.700;
        let mut line = |on: bool, color: [f32; 4], text: core::fmt::Arguments| {
            if on {
                let mut out = StackText::<48>::new();
                let _ = out.write_fmt(text);
                renderer.submit_hud_rect(0.022, y - 0.004, 0.0035, h + 0.008, color);
                draw_text(renderer, out.as_str(), 0.030, y, w, h, color);
                y -= 0.028;
            }
        };
        line(self.player.harm.crippled(), [1.0, 0.50, 0.40, 0.95], format_args!("LEGS HIT: UP IN {:.0} S   X KNEELS", self.player.harm.until_up().ceil()));
        line(s.burning(), [1.0, 0.55, 0.16, 0.98], format_args!("ON FIRE   GET INTO WATER"));
        line(s.fuel > 0.05, [0.86, 0.70, 0.46, 0.95], format_args!("SOAKED IN FUEL {:.0}%", s.fuel * 100.0));
        line(s.wet > 0.05, [0.50, 0.78, 1.0, 0.95], format_args!("WET {:.0}%", s.wet * 100.0));
        line(s.oxygen_spent > 0.0, [0.55, 0.85, 1.0, 0.98], format_args!("OXYGEN {:.0}%", s.breath() * 100.0));
        line(s.cold > 0.05, [0.72, 0.90, 1.0, 0.98], format_args!("COLD {:.0}%{}", s.cold * 100.0, if s.bog > 0.6 { "   GET OUT OF THE WATER" } else { "" }));
        line(s.poison > 0.05, [0.55, 0.95, 0.30, 0.95], format_args!("POISONED {:.0}%", s.poison * 100.0));
        line(s.toxin > 0.05, [0.74, 0.90, 0.30, 0.95], format_args!("BREATHING TOXINS"));
        line(s.rads > 0.03, if s.rads > SAFE_DOSE { [1.0, 0.86, 0.20, 0.98] } else { [0.80, 0.80, 0.50, 0.85] }, format_args!("RADIATION {:.0}%", s.rads * 100.0));
    }

    pub fn report_hazards(&self) {
        print!("[console] hazards");
        for s in Stuff::ALL {
            print!(" {}={}", s.name(), self.hazards.count(s));
        }
        println!(" drums={}", self.hazards.kegs.len());
        let s = self.player.harm;
        println!("[console]   player hp={:.0} legs={:.2} {:?}", self.player.hp, s.legs, s.status);
        for (i, a) in self.allies.allies.iter().enumerate().filter(|(_, a)| !a.harm.status.is_clear() || a.harm.legs > 0.0) {
            println!("[console]   ally {i} hp={:.0} legs={:.2} {:?}", a.hp, a.harm.legs, a.harm.status);
        }
        self.zombies.report_harm();
    }
}

#[cfg(test)]
#[path = "hazards/tests.rs"]
mod tests;
