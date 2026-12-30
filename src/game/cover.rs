//! Cover: which solid boxes of the map protect somebody from a threat, and where to stand behind them.
//!
//! Nothing is marked by hand on the maps. Every query looks at the colliders around a point, so
//! sandbags, walls, crates, parked cars and what the player builds all work the same way.

use glam::{Vec2, Vec3};
use wiel_engine::math::Aabb;

use crate::game::models::terrain_height;
use crate::game::player::Stance;
use crate::game::world::World;

/// Radius of a soldier, and the gap left to the wall so that nobody rubs against it.
const BODY: f32 = 0.42;
const GAP: f32 = 0.06;
/// Whoever is closer than this to a box makes use of it.
pub const HUG: f32 = 1.5;
/// Heights that separate what hides nobody, somebody lying, somebody kneeling and somebody standing.
const LOW: f32 = 0.55;
const KNEE: f32 = 0.80;
const CHEST: f32 = 1.35;
/// Under this top a kneeling soldier shoots over it.
const OVER: f32 = 0.92;
/// How far past the end of a wall somebody steps to lean out of it.
const OFF: f32 = 0.30;
/// Parts of the body, from the feet to the head, that are looked at one by one.
const PARTS: usize = 4;

/// Height of a body in the posture it is in.
pub fn body_height(crouch: f32, prone: f32) -> f32 {
    1.75 - 0.45 * crouch - 1.30 * prone
}

/// How much of a body something hides.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Height {
    /// Only somebody lying down.
    Low,
    /// Somebody on their knees, who rises to shoot over it.
    Medium,
    /// Somebody standing, who steps out by its end to shoot.
    High,
}

impl Height {
    pub fn name(self) -> &'static str {
        match self {
            Height::Low => "low",
            Height::Medium => "medium",
            Height::High => "high",
        }
    }
}

/// What a place behind cover depends on.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Holder {
    /// A solid box of the map.
    Solid(Aabb),
    /// The tank that moves: the place has to be looked at again before walking to it.
    Tank,
}

/// A place behind something.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Spot {
    pub at: Vec2,
    /// Where to step out to shoot. The same place behind something low.
    pub peek: Vec2,
    /// Height of what protects it, from the ground.
    pub top: f32,
    /// From the place to what protects it: where whoever hides there looks.
    pub face: Vec2,
    pub holder: Holder,
}

/// Somebody can walk to `at`, first of all from the side away from what protects it. Between the bags, the crate and the
/// drum of a corner there are holes with room for a body and no way in.
fn has_way_in(world: &World, at: Vec2, away: Vec2) -> bool {
    const TURNS: [f32; 8] = [0.0, 0.7, -0.7, 1.4, -1.4, 2.1, -2.1, std::f32::consts::PI];
    TURNS.into_iter().any(|t| {
        let dir = Vec2::from_angle(t).rotate(away);
        [0.3, 0.6, 0.9, 1.2, 1.5].into_iter().all(|d| {
            let p = at + dir * d;
            world.resolve_circle(p, BODY).distance_squared(p) < 0.05 * 0.05
        })
    })
}

impl Spot {
    /// Low enough to shoot over it.
    pub fn is_low(&self) -> bool {
        self.top <= CHEST
    }

    pub fn height(&self) -> Height {
        if self.top < KNEE { Height::Low } else if self.is_low() { Height::Medium } else { Height::High }
    }

    pub fn is_tank(&self) -> bool {
        self.holder == Holder::Tank
    }

    /// Whether what protects it is still there: the same box, or another one in its place.
    pub fn stands(&self, world: &World) -> bool {
        match self.holder {
            Holder::Tank => world.sherman().is_some_and(|h| h.vel.length_squared() < 0.25 && (h.gap(self.at) - BODY - GAP).abs() <= 0.15 && h.gap(self.peek) >= 0.42),
            Holder::Solid(own) => {
                let p = self.at + self.face * (BODY + GAP + 0.12);
                // Halfway up: a blast lowers the ground under it a little.
                let y = (own.min.y + own.max.y) * 0.5;
                let mut there = false;
                world.shields(self.at, HUG, |c| {
                    there |= *c == own || c.min.x <= p.x && p.x <= c.max.x && c.min.z <= p.y && p.y <= c.max.z && c.min.y <= y && y <= c.max.y;
                });
                there
            }
        }
    }

    /// Which way to lean at `peek` for somebody who looks along `yaw`: 1 to the right, -1 to the left.
    pub fn side(&self, yaw: f32) -> f32 {
        let out = self.peek - self.at;
        if out.length_squared() < 0.01 { 0.0 } else { out.dot(crate::game::lean::right_of(yaw)).signum() }
    }

    /// Posture that hides whoever is there.
    pub fn hide(&self) -> Stance {
        if self.top < KNEE { Stance::Prone } else { Stance::Crouched }
    }

    /// Posture to shoot from there: the lowest one that clears the top.
    pub fn fire(&self) -> Stance {
        if self.top < OVER || !self.is_low() { Stance::Crouched } else { Stance::Standing }
    }
}

/// What somebody looks for.
#[derive(Copy, Clone, Debug)]
pub struct Search {
    /// Who looks for cover, and what from.
    pub from: Vec2,
    pub threat: Vec2,
    /// The place has to be this close to `anchor`.
    pub anchor: Vec2,
    pub leash: f32,
    /// And this far from the threat.
    pub gap: f32,
    /// Only something to shoot over.
    pub low_only: bool,
    /// Only places at least this much closer to the threat than `from`. 0: anywhere.
    pub advance: f32,
    /// For a hostile: it also looks for a clear line of fire, and likes high walls more than the squad does.
    pub foe: bool,
}

/// The four sides of a box: outward normal, middle of the side and half of its length.
fn sides(c: &Aabb) -> [(Vec2, Vec2, f32); 4] {
    let (lo, hi) = (Vec2::new(c.min.x, c.min.z), Vec2::new(c.max.x, c.max.z));
    let (m, h) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    [
        (Vec2::X, m + Vec2::X * h.x, h.y),
        (Vec2::NEG_X, m - Vec2::X * h.x, h.y),
        (Vec2::Y, m + Vec2::Y * h.y, h.x),
        (Vec2::NEG_Y, m - Vec2::Y * h.y, h.x),
    ]
}

/// Whether the box `c` is between the eyes at `threat` and the chest of somebody hiding at `at`.
fn between(c: &Aabb, threat: Vec2, at: Vec2, ground: f32, top: f32) -> bool {
    let eye = Vec3::new(threat.x, ground + 1.45, threat.y);
    let chest = Vec3::new(at.x, ground + (top * 0.55).min(0.9), at.y);
    let to = chest - eye;
    let d = to.length().max(0.01);
    c.enter_ray(eye, to / d).is_some_and(|t| t < d)
}

/// Best place to hide around `s.anchor` that is not next to one of `taken`. No allocations.
/// `detour` says how many meters more it costs to get to a place: infinity rules it out, and then
/// the next best one is taken.
pub fn find(world: &World, s: &Search, taken: &[Vec2], detour: impl Fn(Vec2) -> f32) -> Option<Spot> {
    let mut best: Option<(f32, Spot)> = None;
    let here = s.from.distance(s.threat);
    let tank = world.sherman();
    // A rotated hull has two firing corners on the face away from the threat.
    // Use the actual armor for the visibility test, not its enclosing world box.
    if let Some(h) = tank.filter(|h| !s.low_only && h.vel.length_squared() < 0.25 && h.gap(s.anchor) <= s.leash) {
        let body = Aabb { min: Vec3::new(-h.half, 0.0, h.back), max: Vec3::new(h.half, h.top, h.front) };
        let threat = h.local(s.threat);
        let leash = if h.gap(s.anchor) < 0.5 { s.leash.max(4.5) } else { s.leash };
        for (n, face, half) in sides(&body) {
            let to = threat - face;
            if n.dot(to) > -0.35 * to.length() {
                continue;
            }
            let out = face + n * (BODY + GAP);
            for sign in [-1.0, 1.0] {
                let along = n.perp() * sign;
                let local = out + along * (half - 0.35);
                let at = h.at(local);
                // Oblique fire can still clip the far corner after a short step.
                let Some(peek) = (1..=5).find_map(|step| {
                    let p = out + along * (half + OFF * step as f32);
                    (!between(&body, threat, p, 0.0, h.top)).then(|| h.at(p))
                }) else { continue };
                let gap = at.distance(s.threat);
                if at.distance(s.anchor) > leash || gap < s.gap || s.advance > 0.0 && gap > here - s.advance
                    || taken.iter().any(|p| p.distance_squared(at) < 1.3 * 1.3)
                    || !between(&body, threat, local, 0.0, h.top)
                    || world.resolve_circle(at, BODY).distance_squared(at) > 0.02
                    || world.resolve_circle(peek, BODY).distance_squared(peek) > 0.04
                {
                    continue;
                }
                let score = at.distance(s.from) + 0.3 * at.distance(s.anchor) + detour(at) - 2.0;
                if score < best.map_or(f32::INFINITY, |b| b.0) {
                    best = Some((score, Spot { at, peek, top: h.top, face: (h.at(local - n) - at).normalize_or(Vec2::Y), holder: Holder::Tank }));
                }
            }
        }
    }
    world.shields(s.anchor, s.leash, |c| {
        let middle = Vec2::new(c.min.x + c.max.x, c.min.z + c.max.z) * 0.5;
        let ground = terrain_height(middle.x, middle.y);
        let top = c.max.y - ground;
        if top < LOW || c.min.y - ground > 0.4 || s.low_only && top > CHEST {
            return;
        }
        for (n, face, half) in sides(c) {
            let to = s.threat - face;
            // The side that looks away from the threat, and wide enough to hide somebody.
            if n.dot(to) > -0.35 * to.length() || half < 0.28 {
                continue;
            }
            let along = n.perp();
            let out = face + n * (BODY + GAP);
            let mine = (s.from - out).dot(along);
            let tries = if top <= CHEST {
                let reach = (half - 0.25).max(0.0);
                let near = mine.clamp(-reach, reach);
                [near, (near + 1.5).min(reach), (near - 1.5).max(-reach)]
            } else {
                // Behind a wall only the ends let you shoot.
                let end = (half - 0.25).max(0.0);
                [end, -end, f32::NAN]
            };
            for t in tries.into_iter().filter(|t| t.is_finite()) {
                let at = out + along * t;
                let (far, gap) = (at.distance(s.anchor), at.distance(s.threat));
                if far > s.leash || gap < s.gap || s.advance > 0.0 && gap > here - s.advance {
                    continue;
                }
                if taken.iter().any(|p| p.distance_squared(at) < 1.3 * 1.3) {
                    continue;
                }
                let toward = if s.advance > 0.0 { 0.0 } else { (here - gap).max(0.0) * 0.6 };
                let width_bonus = if s.foe && half >= 0.9 { 0.8 } else { 0.0 };
                // For the hostiles corners and high walls are nearly as good as low cover. The squad prefers to shoot over it.
                let tall = if s.foe { 0.35 } else { 2.0 };
                let score = at.distance(s.from) + 0.3 * far + toward + if top > CHEST { tall } else { 0.0 } - width_bonus;
                if best.is_some_and(|b| b.0 <= score) || !between(c, s.threat, at, ground, top) {
                    continue;
                }
                // Room for a body, on firm ground.
                if tank.is_some_and(|h| h.gap(at) < BODY) || world.resolve_circle(at, BODY).distance_squared(at) > 0.02 {
                    continue;
                }
                if !has_way_in(world, at, n) {
                    continue;
                }
                // EQS / Killzone 2 LOF scoring: strongly prefer cover with clear line-of-fire from `peek`,
                // without hard-vetoing shelter when every nearby spot is partially occluded.
                // For high cover corners, probe wider step-out offsets if the tight peek is blocked or occluded.
                let threat_chest = Vec3::new(s.threat.x, terrain_height(s.threat.x, s.threat.y) + 1.25, s.threat.y);
                let (peek, blind_pen) = if !s.foe {
                    let peek = if top <= CHEST { at } else { at + along * t.signum() * (half - t.abs() + OFF) };
                    if peek != at && world.resolve_circle(peek, BODY).distance_squared(peek) > 0.04 {
                        continue;
                    }
                    (peek, 0.0)
                } else if top <= CHEST {
                    let peek_eye = Vec3::new(at.x, terrain_height(at.x, at.y) + 1.55, at.y);
                    (at, if world.in_sight(peek_eye, threat_chest) { 0.0 } else { 6.0 })
                } else {
                    let mut chosen: Option<(Vec2, f32)> = None;
                    for off in [0.36, 0.54, 0.72] {
                        let cand = at + along * t.signum() * (half - t.abs() + off);
                        if world.resolve_circle(cand, BODY).distance_squared(cand) > 0.04 {
                            continue;
                        }
                        let peek_eye = Vec3::new(cand.x, terrain_height(cand.x, cand.y) + 1.45, cand.y);
                        if world.in_sight(peek_eye, threat_chest) {
                            chosen = Some((cand, 0.0));
                            break;
                        }
                        if chosen.is_none() {
                            chosen = Some((cand, 6.0));
                        }
                    }
                    let Some(pair) = chosen else { continue };
                    pair
                };
                let score = score + blind_pen + detour(at);
                if score < best.map_or(f32::INFINITY, |b| b.0) {
                    best = Some((score, Spot { at, peek, top, face: -n, holder: Holder::Solid(*c) }));
                }
            }
        }
    });
    best.map(|b| b.1)
}

/// Best solid shelter around `s.anchor` that breaks line-of-sight from `s.threat`, without
/// requiring a clear rifle `peek` line-of-fire (`peek == at`). Zero allocations.
pub fn find_hide(world: &World, s: &Search, taken: &[Vec2], detour: impl Fn(Vec2) -> f32) -> Option<Spot> {
    let mut best: Option<(f32, Spot)> = None;
    let here = s.from.distance(s.threat);
    let tank = world.sherman();
    world.shields(s.anchor, s.leash, |c| {
        let middle = Vec2::new(c.min.x + c.max.x, c.min.z + c.max.z) * 0.5;
        let ground = terrain_height(middle.x, middle.y);
        let top = c.max.y - ground;
        if top < LOW || c.min.y - ground > 0.4 || s.low_only && top > CHEST {
            return;
        }
        for (n, face, half) in sides(c) {
            let to = s.threat - face;
            if n.dot(to) > -0.35 * to.length() || half < 0.28 {
                continue;
            }
            let along = n.perp();
            let out = face + n * (BODY + GAP);
            let mine = (s.from - out).dot(along);
            let reach = (half - 0.25).max(0.0);
            let near = mine.clamp(-reach, reach);
            let width_bonus = if half >= 0.9 { 0.8 } else { 0.0 };
            for t in [near, (near + 1.5).min(reach), (near - 1.5).max(-reach)] {
                let at = out + along * t;
                let (far, gap) = (at.distance(s.anchor), at.distance(s.threat));
                if far > s.leash || gap < s.gap || s.advance > 0.0 && gap > here - s.advance {
                    continue;
                }
                if taken.iter().any(|p| p.distance_squared(at) < 1.1 * 1.1) {
                    continue;
                }
                let base = at.distance(s.from) + 0.3 * far - width_bonus;
                if best.is_some_and(|b| b.0 <= base) || !between(c, s.threat, at, ground, top) {
                    continue;
                }
                if tank.is_some_and(|h| h.gap(at) < BODY) || world.resolve_circle(at, BODY).distance_squared(at) > 0.02 {
                    continue;
                }
                if !has_way_in(world, at, n) {
                    continue;
                }
                let score = base + detour(at);
                if score < best.map_or(f32::INFINITY, |b| b.0) {
                    best = Some((score, Spot { at, peek: at, top, face: -n, holder: Holder::Solid(*c) }));
                }
            }
        }
    });
    best.map(|b| b.1)
}

/// Share of a body, from 0 to 1, that the boxes next to it hide from somebody looking or shooting
/// from `eye`. Walls farther away are for `World::trace`.
pub fn shelter(world: &World, eye: Vec3, feet: Vec3, height: f32) -> f32 {
    let at = Vec2::new(feet.x, feet.z);
    let mut hid = [false; PARTS];
    if let Some(h) = world.sherman().filter(|h| h.gap(at) <= HUG) {
        for (k, hidden) in hid.iter_mut().enumerate() {
            let to = feet + Vec3::Y * height * (0.12 + 0.84 * k as f32 / (PARTS - 1) as f32) - eye;
            let d = to.length().max(0.01);
            *hidden = h.hit(eye, to / d, d).is_some();
        }
    }
    world.shields(at, HUG, |c| {
        // On top of it, it protects from nobody.
        if c.max.y <= feet.y + 0.1 {
            return;
        }
        for (k, h) in hid.iter_mut().enumerate().filter(|(_, h)| !**h) {
            let part = feet + Vec3::Y * height * (0.12 + 0.84 * k as f32 / (PARTS - 1) as f32);
            let to = part - eye;
            let d = to.length().max(0.01);
            *h = c.enter_ray(eye, to / d).is_some_and(|t| t < d);
        }
    });
    hid.iter().filter(|h| **h).count() as f32 / PARTS as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;

    fn search(from: Vec2, threat: Vec2, leash: f32) -> Search {
        Search { from, threat, anchor: from, leash, gap: 5.0, low_only: false, advance: 0.0, foe: false }
    }

    #[test]
    fn cover_is_found_and_protects_on_every_map_with_objects() {
        for map in [MapId::EarthOutpost, MapId::AlienHive, MapId::NeonCity, MapId::WallStreet, MapId::Fortress, MapId::Normandy, MapId::Antarctica] {
            let world = World::generate(map);
            let (mut found, mut hidden) = (0, 0.0);
            for k in 0..60 {
                let from = Vec2::from_angle(k as f32 * 2.4) * (4.0 + k as f32 * 0.6);
                let threat = from + Vec2::from_angle(k as f32 * 1.7) * 24.0;
                if let Some(s) = find(&world, &search(from, threat, 13.0), &[], |_| 0.0) {
                    let g = |p: Vec2, h: f32| Vec3::new(p.x, terrain_height(p.x, p.y) + h, p.y);
                    let height = match s.hide() { Stance::Prone => body_height(0.0, 1.0), _ => body_height(1.0, 0.0) };
                    let hid = shelter(&world, g(threat, 1.45), g(s.at, 0.0), height);
                    assert!(s.at.distance(from) <= 13.01 && s.at.distance(threat) >= 5.0);
                    assert!(hid >= 0.5, "{map:?}: {s:?} from {threat} hides {hid}");
                    found += 1;
                    hidden += hid;
                }
            }
            assert!(found >= 5, "{map:?}: only {found}");
            assert!(hidden / found as f32 > 0.7, "{map:?}: {}", hidden / found as f32);
        }
    }

    #[test]
    fn two_soldiers_do_not_share_a_place() {
        let world = World::generate(MapId::EarthOutpost);
        let s = search(Vec2::new(7.0, 7.0), Vec2::new(30.0, 30.0), 8.0);
        let a = find(&world, &s, &[], |_| 0.0).unwrap();
        let b = find(&world, &s, &[a.at], |_| 0.0).unwrap();
        assert!(a.at.distance(b.at) >= 1.3);
    }

    #[test]
    fn find_hide_finds_shelter_without_peek_and_spaces_units() {
        let world = World::generate(MapId::EarthOutpost);
        let s = search(Vec2::new(7.0, 7.0), Vec2::new(30.0, 30.0), 8.0);
        let a = find_hide(&world, &s, &[], |_| 0.0).unwrap();
        assert_eq!(a.peek, a.at);
        let b = find_hide(&world, &s, &[a.at], |_| 0.0).unwrap();
        assert_eq!(b.peek, b.at);
        assert!(a.at.distance(b.at) >= 1.1);
    }

    #[test]
    fn sandbags_hide_a_kneeling_soldier_only_from_the_other_side() {
        let world = World::generate(MapId::EarthOutpost);
        // The ring of sandbags at 16 m: this one is on the X axis.
        let bags = world.props.iter().filter(|p| p.mesh == crate::game::ids::MeshId::Sandbag).min_by(|a, b| {
            let d = |p: &crate::game::world::StaticProp| Vec2::new(p.transform.position.x - 16.0, p.transform.position.z).length();
            d(a).total_cmp(&d(b))
        });
        let c = bags.unwrap().collider.unwrap();
        let feet = Vec3::new(c.min.x - 0.5, terrain_height(c.min.x - 0.5, 0.0), (c.min.z + c.max.z) * 0.5);
        let eye = |x: f32| Vec3::new(x, feet.y + 1.4, feet.z);
        let kneeling = body_height(1.0, 0.0);
        assert!(shelter(&world, eye(feet.x + 25.0), feet, kneeling) >= 0.5);
        assert_eq!(shelter(&world, eye(feet.x - 25.0), feet, kneeling), 0.0);
        assert!(shelter(&world, eye(feet.x + 25.0), feet, body_height(0.0, 0.0)) < shelter(&world, eye(feet.x + 25.0), feet, kneeling));
        assert_eq!(shelter(&world, eye(feet.x + 25.0), feet, body_height(0.0, 1.0)), 1.0);
    }
}
