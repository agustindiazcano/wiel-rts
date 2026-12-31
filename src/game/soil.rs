//! Craters and broken ice during a battle: which explosions and which weights change the ground, and what follows it. The
//! shapes are in `models/craters.rs` and `models/ice.rs`; how the height is asked for, in `models/relief.rs`.

use glam::{Vec2, Vec3};

use wiel_engine::renderer::Renderer;

use super::harm::Status;
use super::ids::MapId;
use super::models::craters::{Ground, DEEPEST, RIM};
use super::models::ice::{self, Event, Ice, AFLOAT};
use super::models::{relief, terrain_height};
use super::sound::bank::Sfx;
use super::world::World;
use super::Game;

/// Steps up to this height need no climbing out.
const BRINK: f32 = 0.40;
/// Meters per second of somebody who gets out of the water.
const CLIMB: f32 = 1.5;
/// Something wider than this has foundations.
const WIDE: f32 = 2.6;
/// Heights of what covers somebody who kneels, and who stands sees over.
const COVER: std::ops::Range<f32> = 0.5..1.6;
/// Kilos of the breacher exosuit.
const SUIT: f32 = 900.0;
/// How deep a vehicle is when whoever is in it has to get out.
const FLOODED: f32 = 0.7;
const MOST_AREAS: usize = 64;

#[derive(Default)]
pub struct Soil {
    pub ground: Ground,
    pub ice: Ice,
    /// Middle and reach of what changed in the last frame. For whoever keeps something lying on the ground, like the
    /// bodies: they have to look for it again.
    pub moved: Vec<(Vec2, f32)>,
}

impl Soil {
    pub fn of(world: &World) -> Self {
        let mut soil = Self { moved: Vec::with_capacity(MOST_AREAS), ..Self::default() };
        soil.open(world);
        soil
    }

    fn open(&mut self, world: &World) {
        self.ground.open(world.map_id);
        world.foundations(&mut self.ground.blocks);
        world.covers(&mut self.ground.covers);
        self.ice.open(world.map_id == MapId::SnowTown);
        self.moved.clear();
    }

    fn note(&mut self, area: (Vec2, f32)) {
        if self.moved.len() < MOST_AREAS {
            self.moved.push(area);
        }
    }

    /// Sends the meshes that changed. Call it before the frame begins.
    pub fn send(&mut self, renderer: &mut Renderer) {
        self.ground.send(renderer);
        self.ice.send(renderer);
    }

    /// The whole list of meshes was sent again, as it was made.
    pub fn lost(&mut self) {
        self.ground.lost();
        self.ice.lost();
    }
}

/// What the ground does to whoever has the feet at `feet`. Returns whether it has just fallen into the water.
pub fn stand(feet: Vec3, status: &mut Status, dt: f32) -> bool {
    if !relief::any() {
        return false;
    }
    if relief::is_hole(feet.x, feet.z) {
        if feet.y > AFLOAT + 0.5 {
            return false;
        }
        let fell = status.bog < 0.6;
        status.wade(dt);
        return fell;
    }
    // A deep crater is loose earth
    let low = -relief::change(feet.x, feet.z) - 0.6;
    if low > 0.0 && feet.y - terrain_height(feet.x, feet.z) < 0.5 {
        status.bog = status.bog.max((low * 0.4).min(0.4));
    }
    false
}

/// Whoever goes from the water at `from` to firm ground at `to` pulls itself up first, without moving: the new height of
/// its feet, or `None` when there is nothing to climb.
pub fn climb_out(from: Vec2, to: Vec2, feet: f32, dt: f32) -> Option<f32> {
    let out = relief::is_hole(from.x, from.y) && !relief::is_hole(to.x, to.y);
    (out && feet < terrain_height(to.x, to.y) - BRINK).then(|| feet + CLIMB * dt)
}

impl World {
    /// Things on the ground around `mid` go down or up with it.
    fn lower_props(&mut self, mid: Vec2, reach: f32) {
        for (i, prop) in self.props.iter_mut().enumerate() {
            let at = prop.xz();
            if (at - mid).abs().max_element() > reach + 0.5 || prop.transform.scale == Vec3::ZERO {
                continue;
            }
            let was = self.settled.iter().position(|s| s.0 == i);
            let old = was.map_or(0.0, |k| self.settled[k].1);
            let new = relief::change(at.x, at.y);
            // Nor what is at the bottom of the lake, nor what hangs from a wall
            let over = prop.transform.position.y - old - super::models::natural_height(at.x, at.y);
            if new == old || !(-1.0..4.0).contains(&over) {
                continue;
            }
            prop.shift(prop.transform.position + Vec3::Y * (new - old));
            match was {
                Some(k) => self.settled[k].1 = new,
                None => self.settled.push((i, new)),
            }
        }
    }

    /// Every prop at the height where it was made.
    fn raise_props(&mut self) {
        for (i, by) in std::mem::take(&mut self.settled) {
            if let Some(prop) = self.props.get_mut(i) {
                prop.shift(prop.transform.position - Vec3::Y * by);
            }
        }
    }

    /// What somebody kneels behind, in `out`.
    fn covers(&self, out: &mut Vec<(Vec2, Vec2)>) {
        let low = |b: &&wiel_engine::math::Aabb| COVER.contains(&(b.max.y - super::models::natural_height((b.min.x + b.max.x) * 0.5, (b.min.z + b.max.z) * 0.5)));
        out.extend(self.props.iter().filter_map(|p| p.collider.as_ref()).filter(low).map(|b| (Vec2::new(b.min.x, b.min.z), Vec2::new(b.max.x, b.max.z))));
    }

    /// What has foundations, in `out`: the ground under it does not sink.
    fn foundations(&self, out: &mut Vec<(Vec2, Vec2)>) {
        out.extend(self.town.iter().flat_map(|t| &t.buildings).map(|b| (b.lo, b.hi)));
        out.extend(self.yard.iter().flat_map(|y| &y.floors).map(|f| (f.lo, f.hi)));
        let wide = |b: &&wiel_engine::math::Aabb| b.min.y < b.max.y && (b.max.x - b.min.x).max(b.max.z - b.min.z) > WIDE;
        out.extend(self.props.iter().filter_map(|p| p.collider.as_ref()).filter(wide).map(|b| (Vec2::new(b.min.x, b.min.z), Vec2::new(b.max.x, b.max.z))));
    }
}

impl Game {
    /// The ground of the map as it was made. Returns whether there were holes, which the paths went around.
    pub(super) fn open_ground(&mut self) -> bool {
        let holes = self.soil.ice.holes() > 0;
        self.world.raise_props();
        self.soil.open(&self.world);
        self.world.craters.clear();
        self.world_changed = true;
        holes
    }

    /// After the explosions of the frame and before what stands on the ground.
    pub(super) fn update_ground(&mut self, dt: f32) {
        self.soil.moved.clear();
        for k in 0..self.ordnance.dug.len() {
            let (at, power) = self.ordnance.dug[k];
            self.dig(Vec2::new(at.x, at.z), power);
        }
        self.ordnance.dug.clear();
        if self.world.map_id != MapId::SnowTown {
            return;
        }
        self.weigh_down(dt);
        self.soil.ice.update(dt);
        self.follow_ice();
        self.sink_vehicles();
    }

    /// An explosion of `power` on the ground, 1 being a charge that kills at 6 meters.
    pub fn dig(&mut self, p: Vec2, power: f32) {
        self.soil.ice.blast(p, power);
        let before = terrain_height(self.player.position.x, self.player.position.y);
        let Some((mid, reach)) = self.soil.ground.dig(p, power) else { return };
        self.world.craters.clear();
        self.world.craters.extend_from_slice(self.soil.ground.craters());
        self.soil.note((mid, reach));
        let after = terrain_height(self.player.position.x, self.player.position.y);
        if self.player.aboard.is_none() && after < before - 0.05 {
            // It falls, instead of being there at once
            self.player.height += before - after;
        }
        self.world.lower_props(mid, reach);
        let near = |at: Vec3| (Vec2::new(at.x, at.z) - mid).abs().max_element() < reach + 0.5;
        for q in self.hazards.pools.iter_mut().filter(|q| near(q.at) && q.at.y < RIM + 1.0) {
            q.at.y = terrain_height(q.at.x, q.at.z);
        }
        for s in self.loot.list.iter_mut().filter(|s| near(s.pos) && (s.pos.y - super::models::natural_height(s.pos.x, s.pos.z)).abs() < 2.0) {
            s.pos.y = terrain_height(s.pos.x, s.pos.z);
        }
        // Bodies fall to the new ground, and the blast takes the rubble that lay on what sank
        let y = terrain_height(mid.x, mid.y);
        let wide = Vec2::splat(reach + 0.5);
        let (lo, hi) = (mid - wide, mid + wide);
        self.limp.disturb(Vec3::new(lo.x, y - DEEPEST - 1.0, lo.y), Vec3::new(hi.x, y + DEEPEST + 1.0, hi.y));
        self.ruins.debris.forget(|at| near(at) && relief::change(at.x, at.z) < -0.05 && at.y - super::models::natural_height(at.x, at.z) < 1.5);
        self.world.changes.note(lo, hi);
        self.world_changed = true;
    }

    /// Whatever weighs too much for the ice.
    fn weigh_down(&mut self, dt: f32) {
        let ice = &mut self.soil.ice;
        for v in self.vehicles.list.iter().filter(|v| v.sunk == 0.0 && v.pos.y < 0.4 && v.pos.y > -0.6) {
            let (half, back, front) = v.spec().body;
            let ahead = Vec2::new(v.yaw.sin(), v.yaw.cos());
            // On its two axles
            for z in [back * 0.6, front * 0.6] {
                ice.press(v.xz() + ahead * z, half + 0.35, v.kilos() * 0.65, dt);
            }
        }
        if self.player.alive && self.player.hull > 0.0 && !self.player.airborne {
            ice.press(self.player.position, 0.9, SUIT, dt);
        }
        self.zombies.loads(|p, radius, kilos| ice.press(p, radius + 0.3, kilos, dt));
    }

    /// What the ice did: noise, water, paths, and everybody who had it under the feet.
    fn follow_ice(&mut self) {
        let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
        let mut loud = 0;
        for k in 0..self.soil.ice.events.len() {
            match self.soil.ice.events[k] {
                Event::Crack(p) => {
                    if loud == 0 {
                        self.sound.play(Sfx::Glass, Vec3::new(p.x, 0.1, p.y));
                    }
                    loud += 1;
                }
                Event::Open(p) => {
                    let at = Vec3::new(p.x, -0.1, p.y);
                    if (k + self.soil.ice.holes()) % 3 == 0 {
                        self.ordnance.splash(at, 0.45);
                        self.sound.play(Sfx::StepWater, at);
                    }
                    (lo, hi) = (lo.min(p), hi.max(p));
                    self.soil.note((p, 1.0));
                }
            }
        }
        self.soil.ice.events.clear();
        for k in 0..self.hazards.plunges.len() {
            let at = self.hazards.plunges[k];
            self.ordnance.splash(Vec3::new(at.x, -0.1, at.z), 0.35);
            self.sound.play(Sfx::StepWater, at);
            self.soil.ice.stir(Vec2::new(at.x, at.z), 0.6);
        }
        self.hazards.plunges.clear();
        if lo.x > hi.x {
            return;
        }
        self.world_changed = true;
        self.world.changes.note(lo, hi);
        self.nav.drown(lo, hi);
        // Those who stood there still have the feet where the ice was
        let over = |p: Vec2, bog: f32| bog < 0.6 && relief::is_hole(p.x, p.y);
        let p = &mut self.player;
        if p.alive && p.aboard.is_none() && p.height == 0.0 && over(p.position, p.harm.status.bog) {
            p.height = -AFLOAT;
        }
        for a in self.allies.allies.iter_mut().filter(|a| a.seat.is_none() && a.lift == 0.0 && over(a.pos, a.harm.status.bog)) {
            a.lift = -AFLOAT;
        }
        self.zombies.drop_in(|p, bog| over(p, bog));
        for s in self.loot.list.iter_mut().filter(|s| relief::is_hole(s.pos.x, s.pos.z)) {
            s.pos.y = ice::bed(s.pos.x, s.pos.z) + 0.05;
        }
        self.hazards.pools.retain(|q| !relief::is_hole(q.at.x, q.at.z));
        self.limp.disturb(Vec3::new(lo.x - 1.0, AFLOAT - 1.0, lo.y - 1.0), Vec3::new(hi.x + 1.0, 1.0, hi.y + 1.0));
        self.ruins.debris.forget(|at| at.y < 1.5 && relief::is_hole(at.x, at.z));
    }

    /// Whoever is in a vehicle that goes down gets out of it.
    fn sink_vehicles(&mut self) {
        for v in 0..self.vehicles.list.len() {
            let car = self.vehicles.list[v];
            if car.sunk == 0.0 {
                continue;
            }
            self.soil.ice.stir(car.xz(), 0.05);
            if car.sunk < FLOODED {
                continue;
            }
            if self.vehicles.driving == Some(v) {
                let p = self.vehicles.exit(v, 0, &self.world);
                self.player.stand_at(Vec3::new(p.x, terrain_height(p.x, p.y), p.y));
                self.leave_vehicle();
            }
            for i in 0..self.allies.allies.len() {
                if self.allies.allies[i].seat.is_some_and(|s| s.0 as usize == v) {
                    self.vehicles.discharge(i, &mut self.allies, &self.world);
                }
            }
        }
    }

    /// What the console says about the ground.
    pub fn report_ground(&self) {
        let deep = self.soil.ground.craters().iter().map(|c| c.depth).fold(0.0, f32::max);
        println!(
            "[console] ground craters={} deepest={deep:.2} tiles={} ice holes={} cracked={} moved props={}",
            self.soil.ground.craters().len(), self.soil.ground.tiles_used(), self.soil.ice.holes(), self.soil.ice.cracked(), self.world.settled.len(),
        );
        let (p, s) = (self.player.world_pos(), &self.player.harm.status);
        println!("[console]   player feet={:.2} ground={:.2} wet={:.2} cold={:.2} held back={:.2}", p.y, terrain_height(p.x, p.z), s.wet, s.cold, s.bog);
        for (i, a) in self.allies.allies.iter().enumerate().filter(|(_, a)| relief::is_hole(a.pos.x, a.pos.y)) {
            println!("[console]   soldier {i} in the water at {:.1} {:.1}, cold={:.2}", a.pos.x, a.pos.y, a.harm.status.cold);
        }
        for v in self.vehicles.list.iter().filter(|v| v.sunk > 0.0) {
            println!("[console]   {} sunk {:.1} m at {:.1} {:.1}", v.name(), v.sunk, v.pos.x, v.pos.z);
        }
    }

    /// `ground restore`: as it was made, with the battle going on.
    pub fn restore_ground(&mut self) {
        if self.open_ground() {
            self.nav.rebuild(&self.world);
        }
        self.limp.disturb(Vec3::splat(-1e4), Vec3::splat(1e4));
    }
}

#[cfg(test)]
#[path = "soil/tests.rs"]
mod tests;
