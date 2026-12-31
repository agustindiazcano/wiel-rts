//! Lampposts, trees and street signs that topple from blasts or vehicle impacts.
//!
//! Each fallen prop detaches from `World::props` (saved in `World::taken` so `put_back` restores
//! it cleanly), pivots around its base onto the terrain slope with zero per-frame heap allocations,
//! knocks down nearby hostiles on impact, and—for fallen trees—settles into low trunk cover.

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::math::Aabb;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::{StaticProp, World};
use crate::game::ids::MeshId;
use crate::game::models::{foliage, terrain_height};

/// Maximum number of fallen lampposts, trees and signs tracked at once.
pub const MOST: usize = 48;
const GRAVITY: f32 = 9.81;
const BOUNCE: f32 = 0.22;
/// Trunk height of a fallen tree lying on the ground (low cover).
const TRUNK_HEIGHT: f32 = 0.78;
/// Half-width of each solid box along a fallen tree trunk.
const TRUNK_HALF: f32 = 0.42;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FallKind {
    Lamp,
    Tree,
    Sign,
}

impl FallKind {
    pub fn is_wood(self) -> bool {
        self == Self::Tree
    }

    /// Approximate mass in kilograms for a unit-scale prop.
    pub fn mass(self) -> f32 {
        match self {
            Self::Sign => 45.0,
            Self::Lamp => 180.0,
            Self::Tree => 650.0,
        }
    }

    /// Minimum vehicle momentum (kg * m/s) needed to knock this prop down.
    pub fn ram_momentum(self) -> f32 {
        match self {
            Self::Sign => 800.0,
            Self::Lamp => 6_000.0,
            Self::Tree => 18_000.0,
        }
    }

    /// Minimum blast impulse (damage * proximity) needed to topple this prop.
    pub fn blast_threshold(self) -> f32 {
        match self {
            Self::Sign => 14.0,
            Self::Lamp => 32.0,
            Self::Tree => 52.0,
        }
    }

    /// Fraction of vehicle speed lost on smashing through this prop.
    pub fn drag(self) -> f32 {
        match self {
            Self::Sign => 0.03,
            Self::Lamp => 0.12,
            Self::Tree => 0.25,
        }
    }
}

/// Classifies a mesh as a fallable lamppost, tree or sign, returning its kind and base height.
pub fn classify(mesh: MeshId) -> Option<(FallKind, f32)> {
    match mesh {
        MeshId::StreetLamp | MeshId::TrafficLight | MeshId::TrafficPost => Some((FallKind::Lamp, 7.2)),
        MeshId::FloodLamp | MeshId::FloodLampAlloy => Some((FallKind::Lamp, 6.2)),
        MeshId::RoadSign => Some((FallKind::Sign, 3.2)),
        MeshId::Tree | MeshId::DeadTree | MeshId::StreetTree | MeshId::JungleTree | MeshId::Palm | MeshId::CapTree => {
            Some((FallKind::Tree, 5.5))
        }
        _ => None,
    }
}

/// A lamppost, tree or sign that is falling or resting on the ground.
#[derive(Clone, Debug)]
pub struct Fallen {
    pub prop: StaticProp,
    pub kind: FallKind,
    /// Ground pivot at the foot of the prop.
    pub base: Vec3,
    /// Unit horizontal direction toward which the top falls.
    pub dir: Vec2,
    /// Tilt axis (horizontal, perpendicular to `dir`).
    axis: Vec3,
    /// Effective length in meters (used for torque, slope settling and sweep hits).
    pub length: f32,
    pub mass: f32,
    /// Current tilt angle in radians (0 = upright, ~PI/2 = lying on the ground).
    pub angle: f32,
    /// Angular speed in radians per second.
    pub omega: f32,
    /// Resting angle matching the local terrain slope along `dir`.
    target: f32,
    pub still: bool,
    /// Whether this falling prop already dealt its sweep impact to a unit.
    pub struck: bool,
    /// Up to two resting solid boxes along the fallen trunk (populated for trees once still).
    solids: [Option<Aabb>; 2],
}

/// Sound/dust event when a falling prop hits the ground or breaks free.
#[derive(Copy, Clone, Debug)]
pub struct FallKnock {
    pub at: Vec3,
    pub speed: f32,
    pub wood: bool,
}

impl Fallen {
    pub fn is_still(&self) -> bool {
        self.still
    }

    /// World position of a point `frac` (0..1) along the falling pole or trunk.
    pub fn point_along(&self, frac: f32) -> Vec3 {
        let local = Vec3::Y * (self.length * frac);
        self.base + Quat::from_axis_angle(self.axis, self.angle) * local
    }

    /// Horizontal bounding box of the resting trunk (or base if not solid).
    pub fn footprint_xz(&self) -> (Vec2, Vec2) {
        let mut lo = Vec2::new(self.base.x - 0.6, self.base.z - 0.6);
        let mut hi = Vec2::new(self.base.x + 0.6, self.base.z + 0.6);
        for b in self.solids.iter().flatten() {
            lo = lo.min(Vec2::new(b.min.x, b.min.z));
            hi = hi.max(Vec2::new(b.max.x, b.max.z));
        }
        (lo, hi)
    }

    fn rotation(&self) -> Quat {
        Quat::from_axis_angle(self.axis, self.angle) * self.prop.transform.rotation
    }

    fn settle_solids(&mut self) {
        if self.kind != FallKind::Tree {
            self.solids = [None, None];
            return;
        }
        // Two compact boxes along the solid lower trunk provide accurate low cover even diagonally.
        let mut out = [None, None];
        let segs = [0.22_f32, 0.48_f32];
        for (slot, frac) in segs.into_iter().enumerate() {
            let p = Vec2::new(self.base.x, self.base.z) + self.dir * (self.length * frac);
            let y = terrain_height(p.x, p.y);
            let half_x = (self.dir.x.abs() * self.length * 0.14 + TRUNK_HALF).min(1.4);
            let half_z = (self.dir.y.abs() * self.length * 0.14 + TRUNK_HALF).min(1.4);
            out[slot] = Some(Aabb {
                min: Vec3::new(p.x - half_x, y, p.y - half_z),
                max: Vec3::new(p.x + half_x, y + TRUNK_HEIGHT, p.y + half_z),
            });
        }
        self.solids = out;
    }

    fn solids_iter(&self) -> impl Iterator<Item = &Aabb> {
        self.solids.iter().flatten()
    }

    fn submit(&self, renderer: &mut Renderer, rich: bool, leaf_distance: f32, season_tint: Option<[f32; 3]>) {
        let rot = self.rotation();
        // Keep the base lifted slightly by trunk radius once flat so it rests on top of the soil.
        let lift = if self.kind == FallKind::Tree {
            0.22 * self.angle.sin().max(0.0)
        } else {
            0.08 * self.angle.sin().max(0.0)
        };
        let pos = self.base + Vec3::Y * lift;
        let model = Mat4::from_scale_rotation_translation(self.prop.transform.scale, rot, pos);
        let color = match season_tint {
            Some(t) => [
                self.prop.color[0] * t[0],
                self.prop.color[1] * t[1],
                self.prop.color[2] * t[2],
                self.prop.color[3],
            ],
            None => self.prop.color,
        };
        let instance = InstanceRaw::new(model, color);
        let center = self.point_along(0.5);
        let eye = renderer.camera_pos();
        let mesh: wiel_engine::types::MeshIndex = if rich {
            foliage::detailed(self.prop.mesh, center.distance_squared(eye), leaf_distance)
                .unwrap_or_else(|| self.prop.mesh.into())
        } else {
            self.prop.mesh.into()
        };
        if self.still {
            renderer.submit_static(mesh, instance, center, self.prop.radius);
        } else {
            renderer.submit(mesh, instance, center, self.prop.radius);
        }
    }
}

impl World {
    /// Solid resting boxes of fallen trees (provide low cover and block movement/bullets).
    pub(super) fn fallen_solids(&self) -> impl Iterator<Item = &Aabb> {
        self.fallen.iter().filter(|f| f.still).flat_map(Fallen::solids_iter)
    }

    /// Distance at which a bullet meets a settled fallen tree trunk.
    pub(super) fn trace_fallen(&self, origin: Vec3, dir: Vec3) -> Option<f32> {
        self.fallen_solids()
            .filter_map(|b| b.enter_ray(origin, dir))
            .min_by(f32::total_cmp)
    }

    /// Knocks down prop `idx` along horizontal `dir` with initial angular speed `omega`.
    /// Returns the old collider footprint `(lo, hi)` and whether the prop is wood, if it fell.
    pub fn topple_prop(&mut self, idx: usize, dir: Vec2, omega: f32) -> Option<(Vec2, Vec2, FallKind, Vec3)> {
        if idx >= self.props.len() {
            return None;
        }
        let prop = &self.props[idx];
        if prop.dynamic || prop.transform.scale == Vec3::ZERO {
            return None;
        }
        let (kind, base_h) = classify(prop.mesh)?;
        let dir = dir.normalize_or(Vec2::X);
        let pos = prop.transform.position;
        let base_y = terrain_height(pos.x, pos.z);
        let base = Vec3::new(pos.x, base_y, pos.z);
        let length = (base_h * prop.transform.scale.y).clamp(2.2, 12.0);
        let mass = kind.mass() * prop.transform.scale.y.clamp(0.5, 2.0);
        // Compute resting angle so the tip lands flush on the local terrain slope.
        let tip_xz = Vec2::new(base.x, base.z) + dir * (length * 0.75);
        let slope = (base_y - terrain_height(tip_xz.x, tip_xz.y)) / (length * 0.75);
        let target = (std::f32::consts::FRAC_PI_2 + slope.atan()).clamp(1.15, 1.85);
        // Axis perpendicular to `dir` so positive `angle` tilts +Y toward `(dir.x, 0, dir.y)`.
        let axis = Vec3::Y.cross(Vec3::new(dir.x, 0.0, dir.y)).normalize_or(Vec3::X);

        let old_box = prop.collider.unwrap_or(Aabb {
            min: Vec3::new(base.x - 0.6, base_y, base.z - 0.6),
            max: Vec3::new(base.x + 0.6, base_y + length, base.z + 0.6),
        });
        let lo = Vec2::new(old_box.min.x, old_box.min.z);
        let hi = Vec2::new(old_box.max.x, old_box.max.z);

        let saved = prop.clone();
        self.taken.push((idx, saved.clone()));
        self.props[idx].transform.scale = Vec3::ZERO;
        self.props[idx].collider = None;

        // If a street lamp or flood lamp falls, extinguish its nearest spill light.
        if kind == FallKind::Lamp {
            let p2 = Vec2::new(base.x, base.z);
            if let Some((li, l)) = self
                .spill_lights
                .iter_mut()
                .enumerate()
                .filter(|(_, l)| l.intensity > 0.0 && Vec2::new(l.pos.x, l.pos.z).distance_squared(p2) < 2.5 * 2.5)
                .min_by(|(_, a), (_, b)| {
                    Vec2::new(a.pos.x, a.pos.z)
                        .distance_squared(p2)
                        .total_cmp(&Vec2::new(b.pos.x, b.pos.z).distance_squared(p2))
                })
            {
                self.taken_lights.push((li, l.intensity));
                l.intensity = 0.0;
            }
        }

        let entry = Fallen {
            prop: StaticProp { collider: None, ..saved },
            kind,
            base,
            dir,
            axis,
            length,
            mass,
            angle: 0.05,
            omega: omega.clamp(0.45, 4.5),
            target,
            still: false,
            struck: false,
            solids: [None, None],
        };
        if self.fallen.len() < MOST {
            self.fallen.push(entry);
        } else if let Some(slot) = self.fallen.iter().position(|f| f.still) {
            self.fallen[slot] = entry;
        } else {
            self.fallen[0] = entry;
        }
        Some((lo, hi, kind, base))
    }

    /// Topples fallable lampposts, trees and signs caught in a blast at `at`.
    /// Calls `on_fall(lo, hi, kind, base)` for every prop that starts falling.
    pub fn blast_props(
        &mut self,
        at: Vec3,
        radius: f32,
        damage: f32,
        mut on_fall: impl FnMut(Vec2, Vec2, FallKind, Vec3),
    ) {
        let reach = radius * 1.35;
        let center = Vec2::new(at.x, at.z);
        let mut hits = [usize::MAX; 16];
        let mut n = 0usize;
        self.collider_grid.for_each_in_radius(center, reach, |idx| {
            if n >= hits.len() || hits[..n].contains(&idx) {
                return;
            }
            let p = &self.props[idx];
            if p.transform.scale == Vec3::ZERO || p.dynamic {
                return;
            }
            if classify(p.mesh).is_some() {
                hits[n] = idx;
                n += 1;
            }
        });
        for &idx in &self.fall_signs {
            if n >= hits.len() || hits[..n].contains(&idx) {
                continue;
            }
            let p = &self.props[idx];
            if p.transform.scale != Vec3::ZERO && !p.dynamic {
                let d2 = Vec2::new(p.transform.position.x, p.transform.position.z).distance_squared(center);
                if d2 <= reach * reach {
                    hits[n] = idx;
                    n += 1;
                }
            }
        }
        for &idx in &hits[..n] {
            let p = &self.props[idx];
            let Some((kind, _)) = classify(p.mesh) else { continue };
            let pxz = Vec2::new(p.transform.position.x, p.transform.position.z);
            let dist = pxz.distance(center);
            if dist > reach {
                continue;
            }
            let proximity = (1.0 - dist / reach).clamp(0.0, 1.0);
            let force = damage * (0.25 + 0.75 * proximity);
            if force < kind.blast_threshold() {
                continue;
            }
            let dir = (pxz - center).normalize_or(Vec2::X);
            let omega = (0.9 + 2.4 * proximity).min(3.8);
            if let Some((lo, hi, kind, base)) = self.topple_prop(idx, dir, omega) {
                on_fall(lo, hi, kind, base);
            }
        }
    }

    /// Knocks down fallable props in the path of a moving vehicle.
    /// Returns the total speed drag fraction (`0.0..0.65`) to apply to the vehicle.
    pub fn ram_props(
        &mut self,
        front: Vec2,
        radius: f32,
        vel: Vec2,
        kilos: f32,
        mut on_fall: impl FnMut(Vec2, Vec2, FallKind, Vec3),
    ) -> f32 {
        let speed = vel.length();
        if speed < 2.2 {
            return 0.0;
        }
        let momentum = kilos * speed;
        let dir = vel / speed;
        let mut hits = [usize::MAX; 8];
        let mut n = 0usize;
        self.collider_grid.for_each_in_radius(front, radius, |idx| {
            if n >= hits.len() || hits[..n].contains(&idx) {
                return;
            }
            let p = &self.props[idx];
            if p.transform.scale == Vec3::ZERO || p.dynamic {
                return;
            }
            if classify(p.mesh).is_some() {
                hits[n] = idx;
                n += 1;
            }
        });
        for &idx in &self.fall_signs {
            if n >= hits.len() || hits[..n].contains(&idx) {
                continue;
            }
            let p = &self.props[idx];
            if p.transform.scale != Vec3::ZERO && !p.dynamic {
                let d2 = Vec2::new(p.transform.position.x, p.transform.position.z).distance_squared(front);
                if d2 <= radius * radius {
                    hits[n] = idx;
                    n += 1;
                }
            }
        }
        let mut drag = 0.0_f32;
        for &idx in &hits[..n] {
            let p = &self.props[idx];
            let Some((kind, _)) = classify(p.mesh) else { continue };
            if momentum < kind.ram_momentum() {
                continue;
            }
            let pxz = Vec2::new(p.transform.position.x, p.transform.position.z);
            if pxz.distance(front) > radius + 0.35 {
                continue;
            }
            // Fall mostly forward along the vehicle heading, nudged slightly outward.
            let away = (pxz - front).normalize_or(dir);
            let fall_dir = (dir * 0.75 + away * 0.25).normalize_or(dir);
            let omega = (speed * 0.32).clamp(1.2, 4.2);
            if let Some((lo, hi, kind, base)) = self.topple_prop(idx, fall_dir, omega) {
                drag = (drag + kind.drag()).min(0.65);
                on_fall(lo, hi, kind, base);
            }
        }
        drag
    }

    /// Topples every fallable prop within `radius` meters of `center` (for console/tests).
    pub fn topple_near(
        &mut self,
        center: Vec2,
        radius: f32,
        mut on_fall: impl FnMut(Vec2, Vec2, FallKind, Vec3),
    ) -> usize {
        let mut hits = [usize::MAX; 16];
        let mut n = 0usize;
        for (idx, p) in self.props.iter().enumerate() {
            if n >= hits.len() {
                break;
            }
            if p.transform.scale == Vec3::ZERO || p.dynamic || classify(p.mesh).is_none() {
                continue;
            }
            let d2 = Vec2::new(p.transform.position.x, p.transform.position.z).distance_squared(center);
            if d2 <= radius * radius {
                hits[n] = idx;
                n += 1;
            }
        }
        let mut count = 0;
        for &idx in &hits[..n] {
            let pxz = Vec2::new(self.props[idx].transform.position.x, self.props[idx].transform.position.z);
            let dir = (pxz - center).normalize_or(Vec2::X);
            if let Some((lo, hi, kind, base)) = self.topple_prop(idx, dir, 1.8) {
                on_fall(lo, hi, kind, base);
                count += 1;
            }
        }
        count
    }

    /// Integrates all currently falling props. Zero heap allocations.
    pub fn step_fallen(
        &mut self,
        dt: f32,
        mut knock: impl FnMut(FallKnock),
        mut landed: impl FnMut(Vec2, Vec2),
    ) {
        if self.fallen.is_empty() || dt <= 0.0 {
            return;
        }
        for f in &mut self.fallen {
            if f.still {
                continue;
            }
            // Gravity torque around the base hinge (rod inertia I = 1/3 m L^2 -> alpha = 1.5 g sin(theta) / L).
            let alpha = (1.5 * GRAVITY / f.length.max(1.5)) * f.angle.sin().max(0.18);
            f.omega += alpha * dt;
            f.angle += f.omega * dt;
            if f.angle >= f.target {
                f.angle = f.target;
                let tip_speed = f.omega * f.length * 0.65;
                if f.omega > 0.85 {
                    knock(FallKnock {
                        at: f.point_along(0.65),
                        speed: tip_speed,
                        wood: f.kind.is_wood(),
                    });
                    f.omega = -f.omega * BOUNCE;
                } else {
                    f.omega = 0.0;
                    f.still = true;
                    f.settle_solids();
                    if f.kind == FallKind::Tree {
                        let (lo, hi) = f.footprint_xz();
                        landed(lo, hi);
                    }
                }
            }
        }
    }

    /// Renders all falling and settled fallen props.
    pub fn render_fallen(&self, renderer: &mut Renderer) {
        if self.fallen.is_empty() {
            return;
        }
        let eye = renderer.camera_pos();
        let rich = !self.plain_plants && renderer.by_mode([0.0, 1.0]) > 0.5;
        for f in &self.fallen {
            if f.base.distance_squared(eye) > 180.0 * 180.0 || self.veiled(f.base) {
                continue;
            }
            f.submit(renderer, rich, self.leaf_distance, self.season_tint(f.prop.mesh));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::cover::{self, Search};
    use crate::game::ids::MapId;
    use crate::game::world::{push_prop, SpillLight};

    const DT: f32 = 1.0 / 60.0;

    fn test_yard() -> (World, usize, usize, usize) {
        let mut world = World::generate(MapId::EarthOutpost);
        world.props.retain(|p| p.center.length() > 30.0);
        world.spill_lights.clear();
        let lamp_idx = world.props.len();
        push_prop(&mut world.props, MeshId::StreetLamp, Vec2::new(0.0, 3.0), 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(0.45, 7.5, 0.45)), false);
        world.spill_lights.push(SpillLight {
            pos: Vec3::new(0.0, 6.5, 3.0),
            color: [1.0, 0.9, 0.7],
            radius: 12.0,
            intensity: 2.5,
        });
        let sign_idx = world.props.len();
        push_prop(&mut world.props, MeshId::RoadSign, Vec2::new(4.0, 3.0), 0.0, Vec3::ONE, [1.0; 4], None, false);
        let tree_idx = world.props.len();
        push_prop(&mut world.props, MeshId::StreetTree, Vec2::new(-4.0, 3.0), 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(0.8, 5.5, 0.8)), true);
        world.index_colliders();
        (world, lamp_idx, sign_idx, tree_idx)
    }

    #[test]
    fn blast_topples_lamppost_sign_and_tree_and_put_back_restores_them() {
        let (mut world, lamp_idx, sign_idx, tree_idx) = test_yard();
        let mut fell = 0;
        world.blast_props(Vec3::new(0.0, 0.5, 0.0), 7.0, 200.0, |_, _, _, _| fell += 1);
        assert_eq!(fell, 3, "lamppost, sign and tree should all fall from a close blast");
        assert_eq!(world.fallen.len(), 3);
        assert_eq!(world.props[lamp_idx].transform.scale, Vec3::ZERO);
        assert_eq!(world.props[sign_idx].transform.scale, Vec3::ZERO);
        assert_eq!(world.props[tree_idx].transform.scale, Vec3::ZERO);
        // The lamppost's spill light is extinguished when it falls.
        assert_eq!(world.spill_lights[0].intensity, 0.0);

        let (mut knocks, mut landed) = (0, 0);
        for _ in 0..300 {
            world.step_fallen(DT, |_| knocks += 1, |_, _| landed += 1);
        }
        assert!(knocks >= 3, "each falling prop should thud on impact ({knocks})");
        assert_eq!(landed, 1, "only the fallen tree settles into solid low cover");
        assert!(world.fallen.iter().all(Fallen::is_still));

        // The fallen tree trunk blocks movement and bullets as low cover.
        let tree = world.fallen.iter().find(|f| f.kind == FallKind::Tree).unwrap();
        let mid = tree.point_along(0.35);
        let mid_xz = Vec2::new(mid.x, mid.z);
        assert!(world.resolve_circle(mid_xz, 0.4).distance(mid_xz) > 0.2, "fallen tree trunk should be solid");
        let y = terrain_height(mid.x, mid.z) + 0.4;
        assert!(world.trace(Vec3::new(mid.x, y, mid.z - 4.0), Vec3::Z, 8.0).is_some(), "fallen tree trunk should stop low bullets");

        // put_back restores props and lights cleanly.
        world.put_back();
        assert!(world.fallen.is_empty());
        assert_ne!(world.props[lamp_idx].transform.scale, Vec3::ZERO);
        assert_ne!(world.props[tree_idx].transform.scale, Vec3::ZERO);
        assert!(world.spill_lights[0].intensity > 2.0);
    }

    #[test]
    fn vehicle_momentum_decides_what_falls() {
        let (mut world, _, _, _) = test_yard();
        // Motorcycle (250 kg) at 4 m/s = 1000 kg*m/s: knocks down the sign, cannot topple the tree.
        let mut hit_sign = 0;
        let drag_sign = world.ram_props(Vec2::new(4.0, 2.7), 1.0, Vec2::new(0.0, 4.0), 250.0, |_, _, k, _| {
            if k == FallKind::Sign { hit_sign += 1; }
        });
        assert_eq!(hit_sign, 1);
        assert!(drag_sign > 0.0 && drag_sign < 0.1);

        let mut hit_tree_light = 0;
        let drag_none = world.ram_props(Vec2::new(-4.0, 2.7), 1.0, Vec2::new(0.0, 4.0), 250.0, |_, _, _, _| hit_tree_light += 1);
        assert_eq!(hit_tree_light, 0);
        assert_eq!(drag_none, 0.0);

        // Heavy truck (11000 kg) at 6 m/s = 66000 kg*m/s: knocks down the tree and slows noticeably.
        let mut hit_tree_heavy = 0;
        let drag_tree = world.ram_props(Vec2::new(-4.0, 2.7), 1.5, Vec2::new(0.0, 6.0), 11_000.0, |_, _, k, _| {
            if k == FallKind::Tree { hit_tree_heavy += 1; }
        });
        assert_eq!(hit_tree_heavy, 1);
        assert!(drag_tree >= 0.2);
    }

    #[test]
    fn falling_tree_breaks_standing_cover_and_notifies_changes() {
        let (mut world, _, _, tree_idx) = test_yard();
        let search = Search {
            from: Vec2::new(-4.0, 1.5),
            threat: Vec2::new(-4.0, 20.0),
            anchor: Vec2::new(-4.0, 1.5),
            leash: 6.0,
            gap: 4.0,
            low_only: false,
            advance: 0.0,
            foe: false,
        };
        let spot = cover::find(&world, &search, &[], |_| 0.0).expect("cover behind standing tree");
        assert!(spot.stands(&world));
        let mut seen = 0;
        let (lo, hi, _, _) = world.topple_prop(tree_idx, Vec2::X, 2.0).expect("tree topples");
        world.changes.note(lo, hi);
        assert!(!spot.stands(&world), "standing cover behind fallen tree must no longer hold");
        let mut noted = 0;
        world.changes.since(&mut seen, |_, _| noted += 1);
        assert_eq!(noted, 1);
    }
}
