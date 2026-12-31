//! Things that somebody took off their place: they fall, bounce, slide and end as solid as before.
//!
//! The weight comes from the size of the box and a density for each mesh, so a bigger crate of the
//! same kind weighs more. The flight only has gravity, friction and what the walls give back.

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::math::Aabb;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::{is_low_wall, StaticProp, World};
use crate::game::ids::MeshId;
use crate::game::models::catalog;

/// Things out of their place at the same time.
pub const MOST: usize = 48;
const GRAVITY: f32 = 9.81;
/// Part of the speed that a wall or the floor gives back, and friction against the floor.
const BOUNCE: f32 = 0.25;
const FRICTION: f32 = 0.55;
/// Falls slower than this do not bounce, and slides slower than this end.
const DEAD_FALL: f32 = 1.2;
const STILL: f32 = 0.12;
/// Step that it climbs instead of hitting it.
const STEP: f32 = 0.12;
/// Feet this close to the edge of something may stand on it.
const UNDERFOOT: f32 = 0.45;
/// Lower than this nobody bumps into it nor stands on it, as in the catalog.
const FLAT: f32 = 0.4;
/// Share of the box that people and bullets meet, as in `push_prop`.
const TIGHT: f32 = 0.44;

/// Kilograms per cubic meter of the whole box: thin boards or sheet with little inside.
fn density(mesh: MeshId) -> Option<f32> {
    match mesh {
        MeshId::Crate => Some(12.0),
        MeshId::Barrel => Some(46.0),
        _ => catalog::weight(mesh).map(|w| w.1),
    }
}

/// Something off its place.
#[derive(Clone, Debug)]
pub struct Loose {
    pub burning: f32,
    prop: StaticProp,
    pub mass: f32,
    /// Middle of its bottom.
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    size: Vec3,
    /// Turn in the air around a level axis, and its speed.
    tilt: f32,
    spin: f32,
    axis: Vec3,
    still: bool,
    /// What people and bullets meet while it is still.
    solid: Aabb,
    /// It can still hurt somebody in this flight.
    pub armed: bool,
}

/// A blow against the floor or a wall.
#[derive(Copy, Clone, Debug)]
pub struct Knock {
    pub at: Vec3,
    pub speed: f32,
    pub wood: bool,
}

impl Loose {
    pub fn half(&self) -> Vec3 {
        self.size * 0.5
    }

    pub fn middle(&self) -> Vec3 {
        self.pos + Vec3::Y * self.size.y * 0.5
    }

    /// Half of the box across the ground, on its longest side.
    pub fn reach(&self) -> f32 {
        self.size.x.max(self.size.z) * 0.5
    }

    pub fn hardness(&self) -> f32 {
        catalog::hardness(self.prop.mesh)
    }

    pub fn name(&self) -> &'static str {
        name(self.prop.mesh)
    }

    pub fn is_still(&self) -> bool {
        self.still
    }

    /// Whether a point is touching this loose prop, and whether its shell is wood.
    pub fn impact_at(&self, at: Vec3) -> Option<(f32, bool)> {
        let gap = (at - at.clamp(self.solid.min, self.solid.max)).length_squared();
        (gap <= 0.35 * 0.35).then_some((gap, self.prop.mesh != MeshId::Barrel))
    }

    /// Lets it go with speed `vel`, turning forward as it flies.
    pub fn launch(&mut self, vel: Vec3) {
        let flat = Vec3::new(vel.x, 0.0, vel.z);
        (self.vel, self.still, self.armed) = (vel, false, flat.length() > 2.0);
        self.axis = Vec3::Y.cross(flat).normalize_or(Vec3::X);
        self.spin = flat.length() * 0.35;
    }

    fn matrix(&self) -> (Quat, Vec3) {
        let rot = Quat::from_axis_angle(self.axis, self.tilt) * Quat::from_rotation_y(self.yaw);
        // The origin of a drum is in its middle, that of a crate in its bottom.
        let low = if self.prop.mesh == MeshId::Barrel { Vec3::ZERO } else { Vec3::Y * self.size.y * 0.5 };
        (rot, self.middle() - rot * low)
    }

    pub fn submit(&self, renderer: &mut Renderer) {
        let (rot, at) = self.matrix();
        let instance = InstanceRaw::new(Mat4::from_scale_rotation_translation(self.prop.transform.scale, rot, at), self.prop.color);
        if self.still {
            renderer.submit_static(self.prop.mesh, instance, self.middle(), self.prop.radius);
        } else {
            renderer.submit(self.prop.mesh, instance, self.middle(), self.prop.radius);
        }
    }

    fn box_here(&self) -> Aabb {
        let (c, s) = (self.yaw.cos().abs(), self.yaw.sin().abs());
        let (x, z) = ((self.size.x * c + self.size.z * s) * TIGHT, (self.size.x * s + self.size.z * c) * TIGHT);
        Aabb { min: self.pos - Vec3::new(x, 0.0, z), max: self.pos + Vec3::new(x, self.size.y, z) }
    }
}

fn name(mesh: MeshId) -> &'static str {
    if mesh == MeshId::Barrel { "DRUM" } else { catalog::weight(mesh).map_or("CRATE", |w| w.0) }
}

/// Something that hands can take.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Grip {
    what: What,
    pub mass: f32,
    pub name: &'static str,
    pub at: Vec3,
}

#[derive(Copy, Clone, Debug, PartialEq)]
enum What {
    Prop(usize),
    Loose(usize),
}

/// Box and size before turning of something that could be lifted. Cans and the like are not solid on the map.
fn body_of(prop: &StaticProp) -> Option<(Aabb, Vec3)> {
    if let (Some(c), Some(size)) = (prop.collider, prop.footprint) {
        return Some((c, size));
    }
    let size = catalog::size(prop.mesh)? * prop.transform.scale;
    if prop.collider.is_some() || size.y >= FLAT || size.min_element() <= 0.0 {
        return None;
    }
    let (at, r) = (prop.transform.position, size.x.max(size.z) * 0.5);
    Some((Aabb { min: at - Vec3::new(r, 0.0, r), max: at + Vec3::new(r, size.y, r) }, size))
}

fn overlaps(a: &Aabb, b: &Aabb) -> bool {
    a.min.x < b.max.x && a.max.x > b.min.x && a.min.z < b.max.z && a.max.z > b.min.z
}

impl World {
    /// The closest thing that could be taken up to `reach` meters from `feet`, on the side of `ahead`. Never what holds
    /// those feet: nobody lifts the ground under them.
    pub fn grip(&self, feet: Vec3, ahead: Vec2, reach: f32) -> Option<Grip> {
        let p = Vec2::new(feet.x, feet.z);
        let mut best: Option<(f32, Grip)> = None;
        let mut consider = |c: &Aabb, size: Vec3, mesh: MeshId, what: What| {
            let Some(d) = density(mesh) else { return };
            let to = Vec2::new(p.x.clamp(c.min.x, c.max.x), p.y.clamp(c.min.z, c.max.z)) - p;
            let middle = (c.min + c.max) * 0.5;
            let side = (Vec2::new(middle.x, middle.z) - p).normalize_or(ahead).dot(ahead);
            // From the floor up to what the arms reach.
            if to.length() < UNDERFOOT && feet.y > c.max.y - 0.1 || to.length() > reach || side < 0.5 || c.min.y > feet.y + 1.5 || c.max.y < feet.y - 0.4 {
                return;
            }
            let score = to.length() + (1.0 - side) * 1.5;
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, Grip { what, mass: d * size.x * size.y * size.z, name: name(mesh), at: middle }));
            }
        };
        for (i, l) in self.loose.iter().enumerate().filter(|(_, l)| l.still) {
            consider(&l.solid, l.size, l.prop.mesh, What::Loose(i));
        }
        self.collider_grid.for_each_in_radius(p, reach, |i| {
            let prop = &self.props[i];
            if let (Some(c), Some(size), false) = (&prop.collider, prop.footprint, prop.dynamic) {
                consider(c, size, prop.mesh, What::Prop(i));
            }
        });
        for (i, prop) in self.props.iter().enumerate() {
            if prop.collider.is_none() && !prop.dynamic && prop.center.distance_squared(feet) < 9.0 {
                if let Some((c, size)) = body_of(prop) {
                    consider(&c, size, prop.mesh, What::Prop(i));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// What nobody can lift: the rest may leave its place.
    pub fn fixed(&self) -> impl Iterator<Item = &Aabb> {
        self.props.iter().filter(|p| p.footprint.is_none() || density(p.mesh).is_none()).filter_map(|p| p.collider.as_ref())
    }

    /// Something that does not fall by itself rests on it.
    pub fn is_loaded(&self, g: &Grip) -> bool {
        let (own, base) = match g.what {
            What::Prop(i) => (Some(i), self.props[i].collider),
            What::Loose(i) => (None, self.loose.get(i).map(|l| l.solid)),
        };
        let Some(base) = base else { return false };
        let mut loaded = false;
        self.collider_grid.for_each_in_radius(Vec2::new(g.at.x, g.at.z), 2.0, |i| {
            loaded |= Some(i) != own && self.props[i].collider.is_some_and(|c| overlaps(&c, &base) && (c.min.y - base.max.y).abs() < 0.15);
        });
        loaded
    }

    /// Takes something off its place. What was on top of it falls.
    pub fn lift(&mut self, g: &Grip) -> Option<Loose> {
        let (thing, solid) = match g.what {
            What::Loose(i) if i < self.loose.len() => {
                let l = self.loose.remove(i);
                let solid = l.solid;
                (l, solid)
            }
            What::Prop(i) if self.loose.len() < MOST => {
                let prop = &mut self.props[i];
                let (solid, size) = body_of(prop)?;
                let t = prop.transform;
                let ahead = t.rotation * Vec3::Z;
                let pos = Vec3::new(t.position.x, solid.min.y, t.position.z);
                let thing = Loose {
                    burning: 0.0,
                    prop: StaticProp { collider: None, ..prop.clone() },
                    mass: g.mass,
                    pos,
                    vel: Vec3::ZERO,
                    yaw: ahead.x.atan2(ahead.z),
                    size,
                    tilt: 0.0,
                    spin: 0.0,
                    axis: Vec3::X,
                    still: false,
                    solid,
                    armed: false,
                };
                self.taken.push((i, prop.clone()));
                (prop.transform.scale, prop.collider) = (Vec3::ZERO, None);
                (thing, solid)
            }
            _ => return None,
        };
        for l in &mut self.loose {
            if l.still && overlaps(&l.solid, &solid) && l.pos.y >= solid.max.y - 0.15 {
                (l.still, l.vel) = (false, Vec3::ZERO);
            }
        }
        Some(Loose { still: false, vel: Vec3::ZERO, tilt: 0.0, spin: 0.0, ..thing })
    }

    /// Lets go of something that `lift` gave.
    pub fn release(&mut self, thing: Loose) {
        self.loose.push(thing);
    }

    /// Boxes at rest out of the place that the map gave them.
    pub(super) fn loose_solids(&self) -> impl Iterator<Item = &Aabb> {
        self.loose.iter().filter(|l| l.still && l.size.y >= FLAT).map(|l| &l.solid)
    }

    /// Distance at which a bullet meets one of them. `low`: those that a bullet may fly over.
    pub(super) fn trace_loose(&self, origin: Vec3, dir: Vec3, low: bool) -> Option<f32> {
        let stops = |p: &StaticProp| if low { !p.blocks_bullets && is_low_wall(p.mesh) } else { p.blocks_bullets };
        self.loose.iter().filter(|l| l.still && stops(&l.prop)).filter_map(|l| l.solid.enter_ray(origin, dir)).min_by(f32::total_cmp)
    }

    /// Moves what is in the air. `knock` hears the blows and `landed` gets the ground that each thing
    /// covers once it stops.
    pub fn tumble(&mut self, dt: f32, mut knock: impl FnMut(Knock), mut landed: impl FnMut(Vec2, Vec2)) {
        for i in 0..self.loose.len() {
            if self.loose[i].still {
                continue;
            }
            // Outside of the list it does not meet itself.
            let mut l = self.loose[i].clone();
            // A fast one goes in steps shorter than a wall.
            let steps = (l.vel.length() * dt / 0.2).ceil().clamp(1.0, 8.0);
            for _ in 0..steps as u32 {
                self.fly(&mut l, dt / steps, &mut knock);
                if l.still {
                    let c = l.solid;
                    landed(Vec2::new(c.min.x, c.min.z), Vec2::new(c.max.x, c.max.z));
                    break;
                }
            }
            self.loose[i] = l;
        }
    }

    fn fly(&self, l: &mut Loose, dt: f32, knock: &mut impl FnMut(Knock)) {
        let wood = l.prop.mesh != MeshId::Barrel;
        l.vel.y -= GRAVITY * dt;
        let next = l.pos + l.vel * dt;
        let radius = l.size.x.min(l.size.z) * TIGHT;
        let wish = Vec2::new(next.x, next.z);
        // The shoreline limits walkers. A thrown object can go over the edge.
        let free = if self.has_floors() {
            self.settle(wish, radius, next.y)
        } else {
            self.resolve_object(wish, radius, l.pos.y + STEP)
        };
        let out = free - wish;
        if out.length_squared() > 1e-6 {
            let n = out.normalize();
            let into = Vec2::new(l.vel.x, l.vel.z).dot(n);
            if into < 0.0 {
                let v = Vec2::new(l.vel.x, l.vel.z) - n * into * (1.0 + BOUNCE);
                (l.vel.x, l.vel.z) = (v.x, v.y);
                if into < -DEAD_FALL {
                    knock(Knock { at: l.middle(), speed: -into, wood });
                }
            }
        }
        l.pos = Vec3::new(free.x, next.y, free.y);
        l.tilt += l.spin * dt;

        let mut floor = self.support(free, l.pos.y + STEP - l.vel.y.min(0.0) * dt);
        if self.has_floors() {
            floor = floor.max(self.rest(l.pos + Vec3::Y * STEP));
        }
        if l.pos.y > floor {
            return;
        }
        l.pos.y = floor;
        let fall = -l.vel.y;
        if fall > DEAD_FALL {
            knock(Knock { at: l.pos, speed: fall, wood });
            l.vel = Vec3::new(l.vel.x * 0.7, fall * BOUNCE, l.vel.z * 0.7);
            l.spin *= 0.4;
            return;
        }
        l.vel.y = 0.0;
        let flat = l.vel.length();
        l.vel *= (1.0 - FRICTION * GRAVITY * dt / flat.max(1e-4)).max(0.0);
        // It comes down on one of its sides.
        let side = (l.tilt / std::f32::consts::FRAC_PI_2).round() * std::f32::consts::FRAC_PI_2;
        l.spin = 0.0;
        l.tilt += (side - l.tilt) * (1.0 - (-14.0 * dt).exp());
        if l.vel.length() < STILL && (l.tilt - side).abs() < 0.03 {
            // Every side looks alike: it ends on its base.
            (l.vel, l.tilt, l.still, l.armed) = (Vec3::ZERO, 0.0, true, false);
            l.solid = l.box_here();
        }
    }

    pub fn render_loose(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        for l in self.loose.iter().filter(|l| l.pos.distance_squared(eye) < 160.0 * 160.0 && !self.veiled(l.pos)) {
            l.submit(renderer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::terrain_height;

    const DT: f32 = 1.0 / 60.0;

    /// EARTH OUTPOST with one crate and one drum on open ground.
    fn yard() -> (World, usize) {
        let mut world = World::generate(MapId::EarthOutpost);
        world.props.retain(|p| p.center.length() > 24.0);
        let first = world.props.len();
        super::super::push_prop(&mut world.props, MeshId::Crate, Vec2::new(0.0, 2.0), 0.3, Vec3::ONE, [1.0; 4], Some(Vec3::new(1.4, 1.2, 1.4)), true);
        super::super::push_prop(&mut world.props, MeshId::Barrel, Vec2::new(8.0, 2.0), 0.0, Vec3::new(0.68, 1.0, 0.68), [1.0; 4], Some(Vec3::new(0.68, 1.0, 0.68)), true);
        world.index_colliders();
        (world, first)
    }

    fn run(world: &mut World, seconds: f32) -> (usize, usize) {
        let (mut knocks, mut landed) = (0, 0);
        for _ in 0..(seconds / DT) as usize {
            world.tumble(DT, |_| knocks += 1, |_, _| landed += 1);
        }
        (knocks, landed)
    }

    #[test]
    fn the_weight_follows_the_size() {
        let (world, _) = yard();
        let crate_ = world.grip(Vec3::ZERO, Vec2::Y, 1.8).unwrap();
        let drum = world.grip(Vec3::new(8.0, 0.0, 0.0), Vec2::Y, 1.8).unwrap();
        assert!((25.0..32.0).contains(&crate_.mass), "{}", crate_.mass);
        assert!((18.0..26.0).contains(&drum.mass), "{}", drum.mass);
        assert_eq!((crate_.name, drum.name), ("CRATE", "DRUM"));
        assert!(world.grip(Vec3::ZERO, Vec2::NEG_Y, 1.8).is_none(), "it was behind");
        assert!(world.grip(Vec3::new(0.0, 0.0, -6.0), Vec2::Y, 1.8).is_none(), "it was far");
    }

    #[test]
    fn furniture_weighs_what_the_catalog_says() {
        let (mut world, _) = yard();
        for (k, mesh) in [MeshId::WoodChair, MeshId::Fridge].into_iter().enumerate() {
            let m = catalog::MODELS.iter().find(|m| m.mesh == mesh).unwrap();
            super::super::push_prop(&mut world.props, mesh, Vec2::new(-8.0 - k as f32 * 5.0, 1.5), 0.0, Vec3::ONE, [1.0; 4], Some(m.size), true);
            world.index_colliders();
            let g = world.grip(Vec3::new(-8.0 - k as f32 * 5.0, 0.0, 0.0), Vec2::Y, 1.8).unwrap();
            assert!((g.mass - m.mass).abs() < 0.01 && g.name == m.label, "{g:?}");
        }
    }

    #[test]
    fn lifting_a_crate_reveals_the_next_bullet_blocker() {
        let (mut world, _) = yard();
        super::super::push_prop(&mut world.props, MeshId::Crate, Vec2::new(0.0, 6.0), 0.0,
            Vec3::ONE, [1.0; 4], Some(Vec3::ONE), true);
        world.index_colliders();
        let grip = world.grip(Vec3::ZERO, Vec2::Y, 1.8).unwrap();
        let _held = world.lift(&grip).unwrap();
        let (distance, _) = world.trace(Vec3::new(0.0, 0.5, 0.0), Vec3::Z, 10.0).unwrap();
        // The collider is slightly tighter than the visual box.
        let front = world.props.last().unwrap().collider.as_ref().unwrap().min.z;
        assert!((distance - front).abs() < 0.001, "hit at {distance}, expected {front}");
    }

    #[test]
    fn a_thrown_crate_flies_lands_and_is_solid_again() {
        let (mut world, first) = yard();
        let g = world.grip(Vec3::ZERO, Vec2::Y, 1.8).unwrap();
        let mut held = world.lift(&g).unwrap();
        assert!(world.props[first].collider.is_none() && world.trace(Vec3::new(0.0, 0.6, 0.0), Vec3::Z, 4.0).is_none());
        held.pos = Vec3::new(0.0, terrain_height(0.0, 2.0) + 1.0, 2.0);
        held.launch(Vec3::new(0.0, 2.5, 8.0));
        world.release(held);
        let (knocks, landed) = run(&mut world, 6.0);
        assert!(knocks > 0 && landed == 1, "{knocks} blows, landed {landed} times");
        let at = world.loose[0].pos;
        assert!(world.loose[0].is_still() && at.z > 6.0 && at.z < 16.0, "{at}");
        assert!((at.y - terrain_height(at.x, at.z)).abs() < 0.05, "{at}");
        // It stops people and bullets where it is now.
        let p = Vec2::new(at.x, at.z);
        assert!(world.resolve_circle(p, 0.4).distance(p) > 0.5);
        assert!(world.trace(at + Vec3::new(0.0, 0.5, -4.0), Vec3::Z, 8.0).is_some());
        world.put_back();
        assert!(world.loose.is_empty() && world.props[first].collider.is_some());
    }

    #[test]
    fn crates_pile_up_and_fall_when_the_lower_one_goes() {
        let (mut world, _) = yard();
        let drum = world.grip(Vec3::new(8.0, 0.0, 0.0), Vec2::Y, 1.8).unwrap();
        let mut drum = world.lift(&drum).unwrap();
        // First the crate itself becomes loose, then the drum goes on it.
        let g = world.grip(Vec3::ZERO, Vec2::Y, 1.8).unwrap();
        let mut base = world.lift(&g).unwrap();
        base.launch(Vec3::ZERO);
        world.release(base);
        run(&mut world, 1.0);
        let top = world.loose[0].solid.max.y;
        drum.pos = Vec3::new(world.loose[0].pos.x, top + 0.3, world.loose[0].pos.z);
        drum.launch(Vec3::ZERO);
        world.release(drum);
        run(&mut world, 2.0);
        assert!((world.loose[1].pos.y - top).abs() < 0.02, "{} on {top}", world.loose[1].pos.y);
        let g = world.grip(Vec3::new(world.loose[0].pos.x, 0.0, 0.0), Vec2::Y, 1.8).unwrap();
        let taken = world.lift(&g).unwrap();
        run(&mut world, 2.0);
        assert_eq!((world.loose.len(), taken.name(), world.loose[0].name()), (1, "CRATE", "DRUM"));
        assert!(world.loose[0].pos.y < 0.3, "{} still hangs", world.loose[0].pos.y);
    }

    #[test]
    fn nobody_lifts_what_they_stand_on() {
        let (mut world, _) = yard();
        let on_top = Vec3::new(0.0, terrain_height(0.0, 2.0) + 1.2, 2.0);
        assert!(world.grip(on_top, Vec2::Y, 1.8).is_none(), "on the map");
        let g = world.grip(Vec3::ZERO, Vec2::Y, 1.8).unwrap();
        let mut held = world.lift(&g).unwrap();
        held.launch(Vec3::ZERO);
        world.release(held);
        run(&mut world, 1.0);
        assert!(world.grip(on_top, Vec2::Y, 1.8).is_none(), "out of its place");
        assert!(world.grip(Vec3::ZERO, Vec2::Y, 1.8).is_some());
    }

    #[test]
    fn a_can_is_picked_up_and_gets_in_nobodys_way() {
        let (mut world, _) = yard();
        super::super::push_prop(&mut world.props, MeshId::TinCan, Vec2::new(-8.0, 1.0), 0.0, Vec3::ONE, [1.0; 4], None, false);
        world.index_colliders();
        let g = world.grip(Vec3::new(-8.0, 0.0, 0.0), Vec2::Y, 1.8).unwrap();
        assert!(g.name == "CAN" && (g.mass - 0.45).abs() < 0.01, "{g:?}");
        let mut can = world.lift(&g).unwrap();
        assert!(world.grip(Vec3::new(-8.0, 0.0, 0.0), Vec2::Y, 1.8).is_none(), "there are two");
        can.launch(Vec3::new(0.0, 2.0, 3.0));
        world.release(can);
        run(&mut world, 4.0);
        let at = world.loose[0].pos;
        assert!(world.loose[0].is_still() && at.is_finite());
        let p = Vec2::new(at.x, at.z);
        assert_eq!(world.resolve_circle(p, 0.4), p);
    }

    #[test]
    fn nothing_goes_through_a_wall() {
        let (mut world, _) = yard();
        super::super::push_prop(&mut world.props, MeshId::RuinWall, Vec2::new(0.0, 7.0), 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(8.0, 3.0, 0.5)), true);
        world.index_colliders();
        for speed in [6.0, 12.0, 25.0] {
            let g = world.grip(Vec3::ZERO, Vec2::Y, 1.8).unwrap();
            let mut held = world.lift(&g).unwrap();
            held.pos = Vec3::new(0.0, terrain_height(0.0, 2.0) + 0.8, 2.0);
            held.launch(Vec3::new(0.0, 1.0, speed));
            world.release(held);
            run(&mut world, 5.0);
            let at = world.loose[0].pos;
            assert!(world.loose[0].is_still() && at.z < 6.8, "{at} at {speed} m/s");
            world.put_back();
        }
    }

    #[test]
    fn burning_crate_crosses_the_shore_and_goes_out_at_sea() {
        use crate::game::Game;
        let mut game = Game::new(1280.0, 720.0);
        let (mut yard, _) = yard();
        let g = yard.grip(Vec3::ZERO, Vec2::Y, 1.8).unwrap();
        let mut item = yard.lift(&g).unwrap();
        game.switch_map(crate::game::ids::MapId::Carrier);
        item.pos = Vec3::new(39.8, 14.0, 0.0);
        item.burning = 5.0;
        item.launch(Vec3::X * 4.0);
        game.world.release(item);
        for i in 0..210 {
            game.world.tumble(DT, |_| {}, |_, _| {});
            game.update_hazards(DT);
            if i == 10 { assert!(game.world.loose[0].burning > 0.0); }
        }
        let item = &game.world.loose[0];
        assert!(item.pos.x > 40.0 && item.pos.y < 0.1, "{:?}", item.pos);
        assert_eq!(item.burning, 0.0);
    }
}
