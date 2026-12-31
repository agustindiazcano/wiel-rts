//! Changes to the props of a map, for the editor. Props never change index, because neon signs,
//! containers and the roof point at them: a removed prop stays as an empty slot.
use glam::{Mat4, Quat, Vec2, Vec3};

use super::{push_prop, push_visual, StaticProp, World};
use crate::game::ids::MeshId;
use crate::game::models::custom::LEVEL;
use crate::game::models::{decks, studio_props, terrain_height};
use wiel_engine::math::Ray;
use wiel_engine::types::InstanceRaw;

/// Bounding radius that a prop can be scaled to, in meters.
const RADII: std::ops::RangeInclusive<f32> = 0.35..=40.0;

/// A model of the editor's palette, with the size and the collision that the maps give it.
#[derive(Debug)]
pub struct Kit {
    /// Name in saved maps: never change it.
    pub name: &'static str,
    pub label: &'static str,
    pub mesh: MeshId,
    pub scale: Vec3,
    pub color: [f32; 4],
    pub solid: Option<Vec3>,
    pub stops_bullets: bool,
    /// Height of the middle and radius, for models much bigger than their solid box.
    pub bounds: Option<(f32, f32)>,
}

/// Height at which the origin of a model goes. Bridges and piers do not go down to the bottom of the water: their
/// origin is at its level where the land around is at the usual height, and goes up with higher land.
pub fn base_of(mesh: MeshId, at: Vec2) -> f32 {
    let ground = terrain_height(at.x, at.y);
    if studio_props::deck(mesh).is_some() { (ground - LEVEL).max(0.0) } else { ground }
}

impl World {
    /// Makes the bridges and piers something to walk on. Only while the map is played.
    pub fn lay_decks(&self) {
        decks::clear();
        for p in self.props.iter().filter(|p| self.made.is_some() && !p.is_removed()) {
            if let Some(deck) = studio_props::deck(p.mesh) {
                decks::lay(deck, p.xz(), p.transform.position.y, p.yaw(), p.transform.scale.max_element());
            }
        }
    }
}

impl Kit {
    pub fn build(&self, at: Vec2) -> StaticProp {
        let mut one = Vec::with_capacity(1);
        if self.solid.is_some() || self.mesh == MeshId::Fern {
            push_prop(&mut one, self.mesh, at, 0.0, self.scale, self.color, self.solid, self.stops_bullets);
        } else {
            push_visual(&mut one, self.mesh, Vec3::new(at.x, base_of(self.mesh, at), at.y), Quat::IDENTITY, self.scale, self.color);
        }
        let mut prop = one.remove(0);
        if let Some((mid, radius)) = self.bounds {
            prop.center.y = prop.transform.position.y + mid;
            prop.radius = radius;
        }
        prop
    }
}

impl StaticProp {
    fn refresh(&mut self) {
        let t = &self.transform;
        self.instance = InstanceRaw::new(Mat4::from_scale_rotation_translation(t.scale, t.rotation, t.position), self.color);
    }

    pub fn is_removed(&self) -> bool {
        self.transform.scale == Vec3::ZERO && self.collider.is_none()
    }

    pub fn remove(&mut self) {
        self.transform.scale = Vec3::ZERO;
        self.collider = None;
        self.blocks_bullets = false;
        self.refresh();
    }

    pub fn xz(&self) -> Vec2 {
        Vec2::new(self.transform.position.x, self.transform.position.z)
    }

    /// Heading of the model, with any tilt left out.
    pub fn yaw(&self) -> f32 {
        let f = self.transform.rotation * Vec3::Z;
        f.x.atan2(f.z)
    }

    pub fn shift(&mut self, to: Vec3) {
        let d = to - self.transform.position;
        self.transform.position = to;
        self.center += d;
        if let Some(c) = &mut self.collider {
            c.min += d;
            c.max += d;
        }
        self.refresh();
    }

    /// Moves over the ground, at the same height above it.
    pub fn slide(&mut self, to: Vec2) {
        let from = self.xz();
        let lift = base_of(self.mesh, to) - base_of(self.mesh, from);
        self.shift(Vec3::new(to.x, self.transform.position.y + lift, to.y));
    }

    pub fn turn(&mut self, angle: f32) {
        if angle == 0.0 {
            return;
        }
        let q = Quat::from_rotation_y(angle);
        let at = self.transform.position;
        self.transform.rotation = (q * self.transform.rotation).normalize();
        self.center = at + q * (self.center - at);
        let yaw = self.yaw();
        if let (Some(c), Some(size)) = (&mut self.collider, self.footprint) {
            // Same box as `push_prop`.
            let (cos, sin) = (yaw.cos().abs(), yaw.sin().abs());
            let half = Vec2::new(size.x * cos + size.z * sin, size.x * sin + size.z * cos) * 0.44;
            let mid = (c.min + c.max) * 0.5;
            (c.min.x, c.max.x) = (mid.x - half.x, mid.x + half.x);
            (c.min.z, c.max.z) = (mid.z - half.y, mid.z + half.y);
        }
        self.refresh();
    }

    /// Multiplies the size, keeping the prop on the ground. Returns whether the new size is allowed.
    pub fn resize(&mut self, k: f32) -> bool {
        if k == 1.0 {
            return true;
        }
        if !RADII.contains(&(self.radius * k)) {
            return false;
        }
        let at = self.transform.position;
        self.transform.scale *= k;
        self.center = at + (self.center - at) * k;
        self.radius *= k;
        self.footprint = self.footprint.map(|s| s * k);
        if let Some(c) = &mut self.collider {
            let (lo, hi) = (c.min, c.max);
            let (mid, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5 * k);
            (c.min.x, c.max.x) = (mid.x - half.x, mid.x + half.x);
            (c.min.z, c.max.z) = (mid.z - half.z, mid.z + half.z);
            c.max.y = lo.y + (hi.y - lo.y) * k;
        }
        // These models have their pivot in the middle.
        if matches!(self.mesh, MeshId::Barrel | MeshId::Cylinder | MeshId::Box) {
            let ground = terrain_height(at.x, at.z);
            let up = (at.y - ground) * (k - 1.0);
            self.transform.position.y += up;
            self.center.y += up;
        }
        self.refresh();
        true
    }

    /// Distance to the model along the ray. `bounds` is its box in model space.
    pub fn hit(&self, ray: &Ray, bounds: Option<(Vec3, Vec3)>) -> Option<f32> {
        let to = self.center - ray.origin;
        let along = to.dot(ray.dir);
        if along < -self.radius || (to - ray.dir * along).length_squared() > self.radius * self.radius {
            return None;
        }
        let Some((min, max)) = bounds else { return Some(along.max(0.0)) };
        let t = &self.transform;
        let back = t.rotation.inverse();
        let (origin, dir) = (back * (ray.origin - t.position) / t.scale, back * ray.dir / t.scale);
        let len = dir.length();
        wiel_engine::math::Aabb { min, max }.enter_ray(origin, dir / len).map(|d| d / len)
    }
}

impl World {
    /// Whether the editor cannot touch prop `i`.
    pub fn locked(&self, i: usize) -> bool {
        self.props[i].transform.scale == Vec3::ZERO || self.fixed.get(i).is_some_and(|&f| f)
    }

    /// Parts that the editor leaves alone: terrain, solids without a model, and models tied to
    /// something else (lights, guns, cinematics or a separate solid). Asked before any change.
    pub(super) fn is_fixed(&self, i: usize) -> bool {
        use MeshId::*;
        let p = &self.props[i];
        let fixed = matches!(
            p.mesh,
            Dropship | DropshipRamp | DropshipCabin | DropshipCanopy | ShipBay | PoliceCruiser | BurntCar | Armor | ArmorTurret | GatePortal | RoofBillboard | Carrier | Seabed | WaterLabSea | Islet | FortressIsle | RiverWater | HallBase | HallTop | ColonyGround | Hangar | Mothership
                | PoliceCar | Ambulance | FireTruck | TankWreck | Particle | TwinBase | HeavyBase | RocketTruck
                | TerrainNormandy | TerrainChimera | ChimeraLake | AmoebaWater | AmoebaBarn | AmoebaCavern | AmoebaRoads | AmoebaShore | AmoebaKelp | AmoebaReeds | AmoebaCorn | AmoebaWoods | AmoebaSilo | AmoebaFarHouse | AmoebaFarGable | AmoebaPane | AmoebaShards | AmoebaSurface | AmoebaCreep | BroodSac | ChimeraHeart | Creep | Pillbox | Casemate | Destroyer | Balloon
        );
        let at = p.transform.position;
        let far = at.abs().max_element() > self.arena_half_size * 2.0 + 20.0;
        let covered = || {
            self.props.iter().filter(|q| q.transform.scale == Vec3::ZERO).filter_map(|q| q.collider).any(|c| {
                at.x >= c.min.x && at.x <= c.max.x && at.z >= c.min.z && at.z <= c.max.z
            })
        };
        fixed || far || self.breaches.iter().any(|b| b.0 == i || b.1 == i) || covered()
    }

    /// The editable prop closest to the eye along `ray`. `bounds` has a box per mesh, or nothing.
    pub fn pick_prop(&self, ray: &Ray, range: f32, bounds: &[(Vec3, Vec3)]) -> Option<usize> {
        let mut best = (range, None);
        for (i, p) in self.props.iter().enumerate() {
            if p.transform.scale == Vec3::ZERO {
                continue;
            }
            if let Some(t) = p.hit(ray, bounds.get(p.mesh as usize).copied()).filter(|t| *t < best.0) {
                if !self.locked(i) {
                    best = (t, Some(i));
                }
            }
        }
        best.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::editor::palette::kit;
    use crate::game::ids::MapId;
    use crate::game::world::Surface;

    fn add(world: &mut World, name: &str, at: Vec2) -> usize {
        world.props.push(kit(name).expect("known kit").build(at));
        world.props.len() - 1
    }

    #[test]
    fn a_new_prop_stops_bullets_and_units_until_it_is_removed() {
        let mut world = World::generate(MapId::EarthOutpost);
        let spot = Vec2::new(0.0, 5.0);
        let y = terrain_height(spot.x, spot.y) + 0.6;
        let shot = |w: &World| w.trace(Vec3::new(0.0, y, 0.0), Vec3::Z, 7.0).filter(|h| h.1 == Surface::Wall);
        assert!(shot(&world).is_none());
        let i = add(&mut world, "crate", spot);
        world.index_colliders();
        assert!(shot(&world).is_some());
        assert!(world.resolve_circle(spot, 0.4).distance(spot) > 0.5);
        world.props[i].remove();
        world.index_colliders();
        assert!(shot(&world).is_none());
        assert_eq!(world.resolve_circle(spot, 0.4), spot);
    }

    #[test]
    fn a_turned_prop_has_the_collider_that_the_maps_would_give_it() {
        let size = Vec3::new(4.0, 2.4, 0.72);
        for yaw in [0.3f32, 1.2, 2.9, -2.0] {
            let mut made = Vec::new();
            for y in [0.5, 0.5 + yaw] {
                push_prop(&mut made, MeshId::RuinWall, Vec2::new(3.0, 4.0), y, Vec3::ONE, [1.0; 4], Some(size), true);
            }
            made[0].turn(yaw);
            let (a, b) = (made[0].collider.unwrap(), made[1].collider.unwrap());
            assert!(a.min.distance(b.min) < 1e-4 && a.max.distance(b.max) < 1e-4, "{a:?} {b:?}");
        }
    }

    #[test]
    fn resizing_keeps_a_barrel_on_the_ground() {
        let mut barrel = kit("barrel").unwrap().build(Vec2::new(5.0, 5.0));
        let bottom = |p: &StaticProp| p.transform.position.y - 0.5 * p.transform.scale.y;
        let before = bottom(&barrel);
        assert!(barrel.resize(1.5) && (bottom(&barrel) - before).abs() < 1e-4);
        assert!((barrel.collider.unwrap().min.y - before).abs() < 1e-4);
        assert!(!barrel.resize(1000.0) && !barrel.resize(1e-3));
    }

    #[test]
    fn removing_everything_editable_keeps_signs_containers_and_roof() {
        use crate::game::models::{set_ground_profile, GroundProfile};
        for (map, ground) in [(MapId::NeonCity, GroundProfile::City), (MapId::Refinery, GroundProfile::Refinery)] {
            set_ground_profile(ground);
            let mut world = World::generate(map);
            let (signs, breaches, roof) = (world.signs.iter().map(|s| s.prop).collect::<Vec<_>>(), world.breaches.clone(), world.roof);
            let free: Vec<usize> = (0..world.props.len()).filter(|&i| !world.locked(i)).collect();
            assert!(!free.is_empty());
            free.iter().for_each(|&i| world.props[i].remove());
            world.index_colliders();
            assert_eq!(world.signs.iter().map(|s| s.prop).collect::<Vec<_>>(), signs);
            assert!(signs.iter().all(|&s| world.props[s].mesh == MeshId::Billboard || world.props[s].mesh == MeshId::BillboardTall));
            assert_eq!(world.roof, roof);
            for (closed, open) in breaches {
                assert!(world.props[closed].mesh == MeshId::Container && world.props[open].mesh == MeshId::ContainerBurst);
            }
            world.set_breached(true);
            world.set_breached(false);
        }
    }
}
