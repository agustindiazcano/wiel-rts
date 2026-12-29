//! What is drawn of the valley: its props are kept by blocks of ground, and each block and each prop only as
//! far as its size deserves. Down in the nest nothing of the surface is sent.

use glam::{Mat4, Quat, Vec3};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::super::{StaticProp, World};
use super::glass::Pane;
use crate::game::graphics::{object_reach, plant_reach};
use crate::game::ids::MeshId;
use crate::game::models::amoeba::{in_nest, NEST_POS};
use crate::game::models::foliage;

/// Side of a block, in meters.
const BLOCK: f32 = 43.0;
/// Meters at which something without size disappears, by graphics mode, and those that each meter of its radius adds.
const NEAR: [f32; 2] = [38.0, 60.0];
const MORE: f32 = 17.0;
/// Further than this, a block out of sight does not even throw shadows into the view.
const SHADOWS: f32 = 75.0;

struct Block {
    /// Its props in `World::props`.
    from: usize,
    to: usize,
    center: Vec3,
    radius: f32,
    /// Radius of its largest prop.
    largest: f32,
}

pub(super) struct Plant {
    pub(super) mesh: MeshId,
    instance: InstanceRaw,
    center: Vec3,
    radius: f32,
}

pub struct Valley {
    blocks: Vec<Block>,
    pub(super) plants: Vec<Plant>,
    pub(super) panes: Vec<Pane>,
}

fn cell(p: Vec3) -> (i32, i32) {
    ((p.z / BLOCK).floor() as i32, (p.x / BLOCK).floor() as i32)
}

impl Valley {
    /// Sorts the props by blocks. From here on nobody changes their order.
    pub(super) fn new(props: &mut [StaticProp]) -> Self {
        props.sort_by_key(|p| cell(p.center));
        let mut blocks: Vec<Block> = Vec::with_capacity(64);
        for (i, p) in props.iter().enumerate() {
            if i == 0 || cell(props[i - 1].center) != cell(p.center) {
                blocks.push(Block { from: i, to: i, center: Vec3::ZERO, radius: 0.0, largest: 0.0 });
            }
            if let Some(b) = blocks.last_mut() {
                b.to = i + 1;
            }
        }
        Self { blocks, plants: Vec::with_capacity(700), panes: Vec::with_capacity(500) }
    }

    /// Bounds of every block, again after something in them has moved.
    pub fn measure(&mut self, props: &[StaticProp]) {
        for b in &mut self.blocks {
            let all = &props[b.from..b.to];
            let lo = all.iter().fold(Vec3::MAX, |a, p| a.min(p.center - p.radius));
            let hi = all.iter().fold(Vec3::MIN, |a, p| a.max(p.center + p.radius));
            b.center = (lo + hi) * 0.5;
            b.radius = (hi - lo).length() * 0.5;
            b.largest = all.iter().fold(0.0, |a, p| p.radius.max(a));
        }
    }

    pub(super) fn plant(&mut self, mesh: MeshId, pos: Vec3, yaw: f32, scale: Vec3, tint: [f32; 4]) {
        let m = Mat4::from_scale_rotation_translation(scale, Quat::from_rotation_y(yaw), pos);
        let tall = scale.y * if mesh == MeshId::AmoebaReeds { 1.8 } else { 1.0 };
        self.plants.push(Plant { mesh, instance: InstanceRaw::new(m, tint), center: pos + Vec3::Y * tall * 0.5, radius: tall * 0.5 + scale.x });
    }

    /// Blocks that have something to draw from `eye`, given the reach of something without size.
    fn within(&self, eye: Vec3, near: f32) -> impl Iterator<Item = &Block> {
        self.blocks.iter().filter(move |b| {
            let reach = near + b.largest * MORE + b.radius;
            b.center.distance_squared(eye) < reach * reach
        })
    }
}

impl World {
    pub(in crate::game::world) fn render_valley(&self, renderer: &mut Renderer, valley: &Valley) {
        let whole = InstanceRaw::new(Mat4::IDENTITY, [1.0; 4]);
        let eye = renderer.camera_pos();
        if in_nest(eye) {
            renderer.submit_uncullable(MeshId::AmoebaCavern, InstanceRaw::new(Mat4::from_translation(NEST_POS), [1.0; 4]));
            return;
        }
        for mesh in [MeshId::TerrainAmoeba, MeshId::AmoebaRoads, MeshId::AmoebaWoods, MeshId::AmoebaWater] {
            renderer.submit_uncullable(mesh, whole);
        }
        if eye.y < 0.0 {
            renderer.submit_uncullable(MeshId::AmoebaSurface, whole);
        }
        let dock = Vec3::new(-80.0, 0.0, -80.0);
        if eye.distance(dock) < object_reach(renderer, [150.0, 220.0]) {
            renderer.submit_static(MeshId::AmoebaShore, whole, dock, 62.0);
        }
        let Some(town) = &self.town else { return };
        town.render(renderer);

        let near = object_reach(renderer, NEAR);
        let tree_lod = object_reach(renderer, [26.0, 42.0]);
        let rich = !self.plain_plants && renderer.by_mode([0.0, 1.0]) > 0.5;
        let put = |renderer: &mut Renderer, i: usize| {
            let prop = &self.props[i];
            let (d2, reach) = (prop.center.distance_squared(eye), near + prop.radius * MORE);
            if prop.transform.scale == Vec3::ZERO || prop.dynamic || d2 > reach * reach {
                return;
            }
            let mesh = if prop.mesh == MeshId::Tree && d2 > tree_lod * tree_lod { MeshId::TreeLod } else { prop.mesh };
            let held = self.held.contains(&i);
            match if rich { foliage::detailed(mesh, d2, self.leaf_distance) } else { None } {
                Some(plant) if held => renderer.submit(plant, prop.instance, prop.center, prop.radius),
                Some(plant) => renderer.submit_static(plant, prop.instance, prop.center, prop.radius),
                None => self.submit_prop(renderer, prop, mesh, prop.instance, !held),
            }
        };
        for b in valley.within(eye, near) {
            let shades = b.center.distance_squared(eye) < (SHADOWS + b.radius).powi(2);
            if shades || town.view.contains_sphere(b.center, b.radius) {
                (b.from..b.to).for_each(|i| put(renderer, i));
            }
        }
        // What the editor added
        let sorted = valley.blocks.last().map_or(0, |b| b.to);
        (sorted..self.props.len()).for_each(|i| put(renderer, i));

        let reach = plant_reach(renderer, [34.0, 58.0]);
        for p in valley.plants.iter().filter(|p| p.center.distance_squared(eye) < reach * reach) {
            renderer.submit_static(p.mesh, p.instance, p.center, p.radius);
        }
        let reach = object_reach(renderer, [24.0, 36.0]);
        for p in valley.panes.iter().filter(|p| p.window.at.distance_squared(eye) < reach * reach) {
            p.render(renderer);
        }
    }

    /// Whether a lamp at `at` is worth one of the few lights of a frame.
    pub(in crate::game::world) fn lamp_counts(&self, at: Vec3, eye: Vec3) -> bool {
        self.valley.is_none() || in_nest(at) == in_nest(eye) && at.distance_squared(eye) < 60.0 * 60.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn blocks_hold_every_prop_and_only_the_near_ones_are_visited() {
        set_ground_profile(GroundProfile::Amoeba);
        let world = World::generate(MapId::Amoeba);
        let v = world.valley.as_ref().unwrap();
        let mut last = 0;
        for b in &v.blocks {
            assert_eq!(b.from, last);
            last = b.to;
            for p in &world.props[b.from..b.to] {
                assert!(p.center.distance(b.center) <= b.radius + 0.01, "{:?} {}", p.mesh, p.center);
            }
        }
        // Behind them there are only the boxes of the kits, which are not drawn
        assert!(world.props[last..].iter().all(|p| p.transform.scale == Vec3::ZERO));
        // From a corner: the trees are seen from 300 m, which from the middle is nearly the whole valley
        let (near, all) = (v.within(Vec3::new(-150.0, 1.0, -150.0), NEAR[0]).count(), v.blocks.len());
        println!("{near} of {all} blocks, {last} props, {} plants, {} panes", v.plants.len(), v.panes.len());
        assert!(near > 4 && near < all * 9 / 10, "{near} of {all}");
        // Everything that has to be seen from somewhere is in a block that is visited
        for k in 0..12 {
            let eye = Vec3::new((k % 4) as f32 * 90.0 - 135.0, 2.0, (k / 4) as f32 * 110.0 - 110.0);
            let shown = |all: &[StaticProp]| all.iter().filter(|p| p.center.distance(eye) < NEAR[1] + p.radius * MORE).count();
            let seen: usize = v.within(eye, NEAR[1]).map(|b| shown(&world.props[b.from..b.to])).sum();
            assert_eq!(seen, shown(&world.props[..last]));
        }
    }
}
