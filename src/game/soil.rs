//! Craters during a battle: which explosions change the ground, and what follows it. The shapes are in
//! `models/craters.rs`; how the height is asked for, in `models/relief.rs`.

use glam::{Vec2, Vec3};

use wiel_engine::renderer::Renderer;

use super::harm::Status;
use super::models::craters::{Ground, DEEPEST, RIM};
use super::models::{relief, terrain_height};
use super::world::World;
use super::Game;

/// Something wider than this has foundations.
const WIDE: f32 = 2.6;
/// Heights of what covers somebody who kneels, and who stands sees over.
const COVER: std::ops::Range<f32> = 0.5..1.6;
const MOST_AREAS: usize = 64;

#[derive(Default)]
pub struct Soil {
    pub ground: Ground,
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
    }

    /// The whole list of meshes was sent again, as it was made.
    pub fn lost(&mut self) {
        self.ground.lost();
    }
}

/// What the ground does to whoever has the feet at `feet`.
pub fn stand(feet: Vec3, status: &mut Status) {
    if !relief::any() {
        return;
    }
    // A deep crater is loose earth
    let low = -relief::change(feet.x, feet.z) - 0.6;
    if low > 0.0 && feet.y - terrain_height(feet.x, feet.z) < 0.5 {
        status.bog = status.bog.max((low * 0.4).min(0.4));
    }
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
    /// The ground of the map as it was made.
    pub(super) fn open_ground(&mut self) {
        self.world.raise_props();
        self.soil.open(&self.world);
        self.world_changed = true;
    }

    /// After the explosions of the frame and before what stands on the ground.
    pub(super) fn update_ground(&mut self) {
        self.soil.moved.clear();
        for k in 0..self.ordnance.dug.len() {
            let (at, power) = self.ordnance.dug[k];
            self.dig(Vec2::new(at.x, at.z), power);
        }
        self.ordnance.dug.clear();
    }

    /// An explosion of `power` on the ground, 1 being a charge that kills at 6 meters.
    pub fn dig(&mut self, p: Vec2, power: f32) {
        let before = terrain_height(self.player.position.x, self.player.position.y);
        let Some((mid, reach)) = self.soil.ground.dig(p, power) else { return };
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
        self.world_changed = true;
    }

    /// What the console says about the ground.
    pub fn report_ground(&self) {
        let deep = self.soil.ground.craters().iter().map(|c| c.depth).fold(0.0, f32::max);
        println!(
            "[console] ground craters={} deepest={deep:.2} tiles={} moved props={}",
            self.soil.ground.craters().len(), self.soil.ground.tiles_used(), self.world.settled.len(),
        );
        let (p, s) = (self.player.world_pos(), &self.player.harm.status);
        println!("[console]   player feet={:.2} ground={:.2} held back={:.2}", p.y, terrain_height(p.x, p.z), s.bog);
    }

    /// `ground restore`: as it was made, with the battle going on.
    pub fn restore_ground(&mut self) {
        self.open_ground();
        self.limp.disturb(Vec3::splat(-1e4), Vec3::splat(1e4));
    }
}

#[cfg(test)]
#[path = "soil/tests.rs"]
mod tests;
