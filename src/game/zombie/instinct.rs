//! How what the chimera makes moves: harpies in the air, lurkers in the lake, worms under the
//! ground, and the sacs and the heart, which never leave their place.
//!
//! All of them use `lift`, the height of the feet over the ground: over 0 in the air, under it below.
use super::*;
use crate::game::models::chimera::lake;

/// What one of them is doing. Its meaning depends on the kind.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(super) struct Act {
    pub step: Step,
    /// Seconds doing it.
    pub time: f32,
    /// Vertical speed of what falls.
    pub fall: f32,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Step {
    /// Harpy: in circles. Lurker: under the water. Worm: on the surface.
    #[default]
    Roam,
    /// Harpy: dives. Lurker: on land. Worm: under the ground.
    Hunt,
    /// Harpy: climbs. Lurker: goes back to the lake. Worm: comes out.
    Leave,
}

/// Something to be seen and heard, for the rest of the game.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Sign {
    /// A lurker breaks the surface of the water.
    Splash(Vec3),
    /// A worm goes through the ground: its trail.
    Furrow(Vec3),
    /// A worm comes out.
    Burst(Vec3),
    /// Somebody launches a spore from a place to another.
    Spit(Vec3, Vec3),
    /// Something goes into a duct, or comes out of it.
    Duct(Vec3),
}

/// Height at which the harpies circle.
const CRUISE: f32 = 8.0;
/// The back of a submerged lurker, just under the surface: only its fin shows.
const SUBMERGED: f32 = -1.02;
/// How far from the water a lurker goes, and for how long.
const SHORE: f32 = 13.0;
const OUTING: f32 = 9.0;
/// Seconds under the water between two outings.
const BREATH: f32 = 3.5;
/// Depth of a buried worm of size 1.
const BURIED: f32 = -3.3;
/// Range of the spores of a sower and of the heart.
pub const LOB: f32 = 21.0;
const HEART_LOB: f32 = 46.0;
/// Seconds that the heart takes to come out of the ground, and how deep it starts.
const BIRTH: f32 = 3.2;
pub const DEPTH: f32 = 4.6;

impl ZombieManager {
    /// One of the kinds of the chimera, next to `pos`. Those rooted or in the lake do not count for the waves.
    pub fn hatch_kind(&mut self, pos: Vec2, facing: Vec2, kind: ZombieKind) {
        self.spawn_kind(pos, facing, kind, &mut crate::game::dice::dice());
        let i = self.kind.len() - 1;
        if matches!(kind, ZombieKind::Lurker | ZombieKind::Sac | ZombieKind::Heart) {
            self.home[i] = 0;
            self.residents += 1;
        }
        if kind == ZombieKind::Heart {
            self.yaw[i] = 0.0;
        }
        self.shielded |= kind == ZombieKind::Sac;
    }

    /// Height where one that has just appeared starts from.
    pub(super) fn first_lift(&self, kind: ZombieKind, pos: Vec2, scale: f32) -> f32 {
        match kind {
            ZombieKind::Harpy => CRUISE,
            ZombieKind::Lurker => sunk(pos),
            ZombieKind::Sac | ZombieKind::Heart => -DEPTH,
            ZombieKind::Worm if self.map_id == MapId::Chimera => BURIED * scale,
            _ => 0.0,
        }
    }

    /// Under the water or the ground: nobody sees it, nothing reaches it.
    #[inline]
    pub fn hidden(&self, i: usize) -> bool {
        if self.mind[i].burrow_stage == 2 {
            return true;
        }
        match self.kind[i] {
            ZombieKind::Lurker => self.act[i].step == Step::Roam,
            ZombieKind::Worm => self.act[i].step == Step::Hunt,
            _ => self.ducted(i),
        }
    }

    /// Whether the damage of a hit does not reach `i`.
    #[inline]
    pub(super) fn proof(&self, i: usize) -> bool {
        self.hidden(i) || self.shielded && self.kind[i] == ZombieKind::Heart
    }

    /// A body in the air comes down.
    pub(super) fn drop_body(&mut self, i: usize, dt: f32) {
        if self.lift[i] > 0.0 && self.kind[i] == ZombieKind::Harpy {
            self.act[i].fall += 16.0 * dt;
            self.lift[i] = (self.lift[i] - self.act[i].fall * dt).max(0.0);
            let slide = Vec2::new(self.vel_x[i], self.vel_z[i]) * dt * 0.6;
            (self.pos_x[i], self.pos_z[i]) = (self.pos_x[i] + slide.x, self.pos_z[i] + slide.y);
        }
    }

    /// Moves hostile `i` if its kind has its own way. `false`: it walks like the others.
    pub(super) fn instinct(&mut self, i: usize, dt: f32, prey: &[Prey], world: &World, bites: &mut Vec<Bite>) -> bool {
        let kind = self.kind[i];
        let own = matches!(kind, ZombieKind::Harpy | ZombieKind::Lurker | ZombieKind::Sac | ZombieKind::Heart);
        if !own && !(kind == ZombieKind::Worm && self.map_id == MapId::Chimera) {
            return false;
        }
        let pos = self.position(i);
        let mind = self.mind[i];
        let near = prey
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.stealth || mind.aware >= 1.0)
            .map(|(k, p)| (k, p.pos.distance(pos)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        self.act[i].time += dt;
        match kind {
            ZombieKind::Harpy => self.fly(i, dt, prey, near, world, bites),
            ZombieKind::Lurker => self.lurk(i, dt, prey, near, world, bites),
            ZombieKind::Worm => return self.burrow(i, dt, prey, near, world, bites),
            _ => self.grow(i, dt, prey, near, bites),
        }
        true
    }

    fn go(&mut self, i: usize, step: Step) {
        self.act[i] = Act { step, ..Act::default() };
    }

    fn strike(&mut self, i: usize, k: usize, bites: &mut Vec<Bite>) {
        bites.push(Bite { prey: k, damage: self.damage[i], infected: false });
        self.attack_cooldown[i] = profile(self.kin(i), self.kind[i]).cooldown;
        self.last_attack = Some((self.kind[i], self.position(i)));
    }

    /// Turns the velocity toward `want` and moves. Returns the new place, still without obstacles.
    fn glide(&mut self, i: usize, want: Vec2, grip: f32, dt: f32) -> Vec2 {
        let vel = Vec2::new(self.vel_x[i], self.vel_z[i]).lerp(want, 1.0 - (-grip * dt).exp());
        (self.vel_x[i], self.vel_z[i]) = vel.into();
        if vel.length_squared() > 0.04 {
            self.yaw[i] = lerp_angle(self.yaw[i], vel.x.atan2(vel.y), (7.0 * dt).min(1.0));
        }
        self.position(i) + vel * dt
    }

    fn place(&mut self, i: usize, at: Vec2) {
        (self.pos_x[i], self.pos_z[i]) = at.into();
    }

    fn fly(&mut self, i: usize, dt: f32, prey: &[Prey], near: Option<(usize, f32)>, world: &World, bites: &mut Vec<Bite>) {
        self.stagger[i] = 0.0;
        let (pos, speed) = (self.position(i), self.speed[i]);
        // Each one has its own circle
        let turn = if self.tint_var[i] > 1.0 { 1.0 } else { -1.0 };
        let cruise = CRUISE + 2.4 * (self.tint_var[i] - 1.0) * 7.0 + (self.clock * 0.8 + i as f32).sin() * 0.5;
        let act = self.act[i];
        let (mut want, mut height) = (Vec2::new(self.yaw[i].sin(), self.yaw[i].cos()) * speed * 0.6, cruise);
        let (mut grip, mut climb) = (2.2, 3.4);
        if let Some((k, d)) = near {
            let p = &prey[k];
            let to = (p.pos - pos).normalize_or(Vec2::Y);
            match act.step {
                Step::Roam => {
                    // In circles of about 13 m, and straight to them from afar
                    let pull = ((d - 13.0) / 9.0).clamp(-1.0, 1.0);
                    want = (to * pull + to.perp() * turn * (1.0 - pull.abs() * 0.7)).normalize_or(to) * speed;
                    if d < 19.0 && act.time > 2.4 + 3.0 * (self.tint_var[i] - 0.86) * 3.5 {
                        self.go(i, Step::Hunt);
                    }
                }
                Step::Hunt => {
                    (grip, climb) = (5.0, 9.5);
                    want = to * speed * 1.25;
                    // The mouth is at 1.2 m of its feet: it bites from above.
                    height = p.height + 0.35 + (d - 1.5).max(0.0) * 0.62;
                    if d < self.radius[i] + p.radius + 0.75 && (self.lift[i] - p.height).abs() < 1.7 {
                        self.strike(i, k, bites);
                        self.go(i, Step::Leave);
                    } else if act.time > 4.5 {
                        self.go(i, Step::Leave);
                    }
                }
                Step::Leave => {
                    climb = 5.0;
                    want = (Vec2::new(self.yaw[i].sin(), self.yaw[i].cos()) + to.perp() * turn * 0.3).normalize_or(to) * speed;
                    if self.lift[i] > cruise - 0.8 {
                        self.go(i, Step::Roam);
                    }
                }
            }
        }
        let mut at = self.glide(i, want, grip, dt);
        // Close to the ground there are walls
        if self.lift[i] < 4.0 {
            at = world.clear_of_walls(at, self.radius[i]);
        }
        let limit = Vec2::splat(world.arena_half_size + 6.0);
        self.place(i, at.clamp(-limit, limit));
        let gap = height - self.lift[i];
        self.lift[i] += gap.clamp(-climb * dt, climb * dt);
        // Beats fast to climb and glides when it dives
        self.walk_phase[i] += dt * if act.step == Step::Hunt { 3.0 } else { 7.5 + 4.0 * gap.clamp(0.0, 1.0) };
    }

    fn lurk(&mut self, i: usize, dt: f32, prey: &[Prey], near: Option<(usize, f32)>, world: &World, bites: &mut Vec<Bite>) {
        let (pos, speed) = (self.position(i), self.speed[i]);
        let middle = crate::game::models::chimera::LAKE;
        let act = self.act[i];
        self.stagger[i] = (self.stagger[i] - dt).max(0.0);
        // Whoever walks near the shore, and how far from this one
        let ashore = near.filter(|&(k, _)| lake(prey[k].pos) < SHORE && prey[k].height < CLAW_REACH);
        let suppressed = self.mind[i].suppressed > 0.30;
        let wounded = self.hp[i] < self.max_hp[i] * 0.65;
        let (want, grip) = match act.step {
            Step::Roam => {
                self.hp[i] = (self.hp[i] + 6.0 * dt).min(self.max_hp[i]);
                match ashore.filter(|_| !self.hold && act.time > BREATH) {
                    Some((k, d)) => {
                        let p = &prey[k];
                        let gaze = p.gaze.normalize_or_zero();
                        let from_prey = (pos - p.pos).normalize_or_zero();
                        // Prefer emerging from behind or on the flank of the target's gaze cone.
                        let in_front = gaze != Vec2::ZERO && gaze.dot(from_prey) > 0.45;
                        let ready_to_emerge = d < 24.0 && (!in_front || d < 13.0 || act.time > BREATH + 4.5);
                        if ready_to_emerge {
                            self.go(i, Step::Hunt);
                            self.signs.push(Sign::Splash(Vec3::new(pos.x, 0.0, pos.y)));
                            ((p.pos - pos).normalize_or(Vec2::Y) * speed, 5.0)
                        } else {
                            // Stalk swiftly underwater toward the shoreline behind/flank of the target.
                            let side = if self.tint_var[i] > 1.0 { 1.0 } else { -1.0 };
                            let ambush = if gaze != Vec2::ZERO {
                                p.pos - gaze * 6.0 + gaze.perp() * side * 4.5
                            } else {
                                p.pos
                            };
                            (self.swim(pos, ambush, middle) * speed * 1.25, 2.6)
                        }
                    }
                    None => {
                        let a = (pos - middle).to_angle() + 0.5;
                        let ring = 11.0 + 4.0 * (self.tint_var[i] - 1.0) * 6.0;
                        ((middle + Vec2::from_angle(a) * ring - pos).normalize_or_zero() * speed * 0.55, 1.4)
                    }
                }
            }
            Step::Hunt => match ashore.filter(|_| {
                act.time < OUTING
                    && !suppressed
                    && self.hp[i] > self.max_hp[i] * 0.35
                    && !(act.fall > 0.0 && wounded)
            }) {
                Some((k, d)) => {
                    let p = &prey[k];
                    if d < self.radius[i] + p.radius + 0.75 && self.attack_cooldown[i] <= 0.0 && self.stagger[i] <= 0.0 {
                        self.strike(i, k, bites);
                        self.act[i].fall = 1.0;
                        if wounded || suppressed {
                            self.go(i, Step::Leave);
                        }
                    }
                    if self.act[i].step == Step::Leave {
                        ((middle - pos).normalize_or(Vec2::X) * speed * 1.15, 5.0)
                    } else {
                        let close = d < self.radius[i] + p.radius + 0.3;
                        ((p.pos - pos).normalize_or(Vec2::Y) * if close { 0.3 } else { speed }, 5.0)
                    }
                }
                None => {
                    self.go(i, Step::Leave);
                    ((middle - pos).normalize_or(Vec2::X) * speed * 1.15, 5.0)
                }
            },
            Step::Leave => {
                if lake(pos) < -7.5 {
                    self.go(i, Step::Roam);
                    self.signs.push(Sign::Splash(Vec3::new(pos.x, 0.0, pos.y)));
                }
                let boost = if lake(pos) < 0.0 { 1.25 } else { 1.15 };
                ((middle - pos).normalize_or(Vec2::X) * speed * boost, 4.0)
            }
        };
        let want = if self.stagger[i] > 0.0 { Vec2::ZERO } else { want };
        let next = self.glide(i, want, grip, dt);
        let mut at = world.clear_of_walls(next, self.radius[i]);
        if self.act[i].step == Step::Roam && lake(at) > -6.5 {
            at = pos + (middle - pos).normalize_or(Vec2::X) * speed * 0.3 * dt;
        }
        self.place(i, at);
        self.lift[i] = sunk(at);
        self.walk_phase[i] += dt * Vec2::new(self.vel_x[i], self.vel_z[i]).length().max(0.6) * 1.5;
    }

    /// Direction for a swimmer at `pos` to get close to `goal` without leaving the deep water.
    fn swim(&self, pos: Vec2, goal: Vec2, middle: Vec2) -> Vec2 {
        let edge = middle + (goal - middle).normalize_or(Vec2::X) * 15.0;
        let to = edge - pos;
        if to.length_squared() < 4.0 { Vec2::ZERO } else { to.normalize_or_zero() }
    }

    /// A worm: `false` while it fights on the surface like on the other maps.
    fn burrow(&mut self, i: usize, dt: f32, prey: &[Prey], near: Option<(usize, f32)>, world: &World, bites: &mut Vec<Bite>) -> bool {
        let deep = BURIED * self.scale[i];
        let act = self.act[i];
        let pos = self.position(i);
        match act.step {
            Step::Roam => {
                // Nobody at hand: it digs in
                let far = near.is_some_and(|(_, d)| d > 7.0);
                if self.lift[i] < 0.0 && act.time < 0.1 {
                    self.go(i, Step::Hunt);
                } else if far && act.time > 3.0 {
                    self.lift[i] -= 5.0 * dt;
                    if self.lift[i] <= deep {
                        self.go(i, Step::Hunt);
                    }
                    return true;
                } else {
                    self.lift[i] = 0.0;
                }
                false
            }
            Step::Hunt => {
                self.lift[i] = deep;
                self.stagger[i] = 0.0;
                let Some((k, d)) = near else { return true };
                let to = (prey[k].pos - pos).normalize_or(Vec2::Y);
                let next = self.glide(i, to * 6.5, 3.0, dt);
                let limit = Vec2::splat(world.arena_half_size - 2.0);
                let next = next.clamp(-limit, limit);
                // It does not go under the lake.
                let next = crate::game::models::chimera::footing(next, 1.5);
                self.place(i, next);
                let step = (self.clock * 9.0) as i32 != ((self.clock - dt) * 9.0) as i32;
                if step {
                    self.signs.push(Sign::Furrow(up_from(next, 0.0)));
                }
                let open = world.resolve_circle(next, self.radius[i]).distance_squared(next) < 1e-4;
                if d < 2.8 && open || act.time > 14.0 && open && d < 16.0 {
                    self.go(i, Step::Leave);
                    self.signs.push(Sign::Burst(up_from(next, 0.0)));
                    (self.vel_x[i], self.vel_z[i]) = (0.0, 0.0);
                    // Whoever stood there
                    for (k, _) in prey.iter().enumerate().filter(|(_, p)| p.height < CLAW_REACH && p.pos.distance(next) < 3.0) {
                        bites.push(Bite { prey: k, damage: self.damage[i] * 0.7, infected: false });
                    }
                    self.last_attack = Some((ZombieKind::Worm, next));
                }
                true
            }
            Step::Leave => {
                self.lift[i] = (self.lift[i] + 8.5 * dt).min(0.0);
                if self.lift[i] >= 0.0 {
                    self.go(i, Step::Roam);
                    self.act[i].time = 0.2;
                }
                true
            }
        }
    }

    /// Sacs and heart: they come out of the ground, beat, and lash whoever gets close.
    fn grow(&mut self, i: usize, dt: f32, prey: &[Prey], near: Option<(usize, f32)>, bites: &mut Vec<Bite>) {
        (self.vel_x[i], self.vel_z[i], self.stagger[i]) = (0.0, 0.0, 0.0);
        self.lift[i] = -DEPTH * (1.0 - self.act[i].time / BIRTH).clamp(0.0, 1.0).powi(2);
        let Some((k, d)) = near else { return };
        if d < self.radius[i] + prey[k].radius + 1.1 && prey[k].height < CLAW_REACH && self.attack_cooldown[i] <= 0.0 {
            self.strike(i, k, bites);
        } else if self.kind[i] == ZombieKind::Heart && self.reload[i] <= 0.0 && self.act[i].time > BIRTH + 1.0 && d < HEART_LOB {
            self.reload[i] = if self.shielded { 4.2 } else { 2.4 };
            let from = self.feet(i) + Vec3::Y * 6.2;
            self.signs.push(Sign::Spit(from, up_from(prey[k].pos, 0.0)));
        } else {
            self.reload[i] = (self.reload[i] - dt).max(0.0);
        }
    }

    /// A sower with somebody in range stops and launches. Returns whether it stays.
    pub(super) fn sow(&mut self, i: usize, dt: f32, at: Option<Vec2>) -> bool {
        self.reload[i] = (self.reload[i] - dt).max(0.0);
        let pos = self.position(i);
        let Some(at) = at.filter(|p| (4.0..LOB).contains(&p.distance(pos))) else { return false };
        if self.reload[i] <= 0.0 {
            self.reload[i] = 3.6 + 1.6 * self.tint_var[i];
            let from = self.feet(i) + Vec3::Y * 2.2 * self.scale[i];
            self.signs.push(Sign::Spit(from, up_from(at, 0.0)));
        }
        true
    }
}

/// `lift` of a swimmer at `p`: its back just under the surface, or on the bottom near the shore.
fn sunk(p: Vec2) -> f32 {
    (SUBMERGED - terrain_height(p.x, p.y)).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::chimera::{DIG, LAKE};
    use crate::game::models::{set_ground_profile, GroundProfile};

    const DT: f32 = 1.0 / 60.0;

    struct Field {
        world: World,
        nav: Nav,
        z: ZombieManager,
        bites: Vec<Bite>,
    }

    fn field() -> Field {
        set_ground_profile(GroundProfile::Chimera);
        let world = World::generate(MapId::Chimera);
        let nav = Nav::new(&world);
        let mut z = ZombieManager::new();
        z.set_map(&world);
        z.to_spawn = 0;
        z.wave_pause = 1e6;
        Field { world, nav, z, bites: Vec::new() }
    }

    impl Field {
        /// Lets time pass with somebody at `at` and counts the bites.
        fn run(&mut self, seconds: f32, at: Vec2, mut each: impl FnMut(&ZombieManager)) -> usize {
            let prey = [Prey { pos: at, ..Prey::default() }];
            let mut n = 0;
            for _ in 0..(seconds / DT) as usize {
                self.nav.update_prey(DT, prey.iter().map(|p| up_from(p.pos, 0.0)));
                self.z.update(DT, at, &prey, &self.world, &mut self.nav, &mut self.bites);
                n += self.bites.len();
                each(&self.z);
            }
            n
        }
    }

    #[test]
    fn harpies_circle_out_of_reach_dive_to_bite_and_can_be_shot() {
        let mut f = field();
        let at = Vec2::new(0.0, 20.0);
        f.z.hatch_kind(Vec2::new(-20.0, 40.0), at, ZombieKind::Harpy);
        let (mut top, mut low) = (0.0f32, 99.0f32);
        let bites = f.run(30.0, at, |z| (top, low) = (top.max(z.lift[0]), low.min(z.lift[0])));
        assert!(bites >= 2, "{bites} bites in 30 s");
        assert!(top > 6.0 && low < 1.8, "flew between {low} and {top}");
        let from = up_from(at, 1.6);
        let aim = (f.z.aim_point(0, Zone::Torso) - from).normalize();
        assert!(f.z.shoot(from, aim, 80.0, 1e4).is_some_and(|h| h.killed));
        f.run(2.0, at, |_| {});
        assert_eq!(f.z.lift[0], 0.0, "the body stayed in the air");
    }

    #[test]
    fn lurkers_wait_under_the_water_come_out_to_bite_and_go_back() {
        let mut f = field();
        f.z.hatch_kind(LAKE + Vec2::X * 6.0, LAKE, ZombieKind::Lurker);
        f.z.rebuild_grid();
        // Nobody close: it stays, out of sight
        f.run(6.0, DIG, |z| assert!(z.hidden(0) && lake(z.position(0)) < -4.0));
        assert!(f.z.find_nearest_alive(LAKE, 60.0).is_none());
        let shore = Vec2::new(28.0, 14.0);
        assert!((1.0..9.0).contains(&lake(shore)));
        let mut out = false;
        let bites = f.run(14.0, shore, |z| out |= lake(z.position(0)) > 0.0 && z.lift[0] == 0.0);
        assert!(out && bites > 0, "out {out}, {bites} bites");
        f.run(16.0, DIG, |_| {});
        assert!(f.z.hidden(0) && lake(f.z.position(0)) < -4.0, "it did not go back: {}", f.z.position(0));
        assert_eq!(f.z.remaining_in_wave(), 0);
    }

    #[test]
    fn worms_travel_under_the_ground_and_come_out_next_to_the_infantry() {
        let mut f = field();
        let at = Vec2::new(-4.0, 30.0);
        f.z.hatch_kind(Vec2::new(-60.0, 60.0), at, ZombieKind::Worm);
        let (mut burst, mut buried) = (None, false);
        let bites = f.run(20.0, at, |z| {
            buried |= z.hidden(0);
            for s in &z.signs {
                if let Sign::Burst(p) = s {
                    burst.get_or_insert(*p);
                }
            }
        });
        let p = burst.expect("it never came out");
        assert!(buried && Vec2::new(p.x, p.z).distance(at) < 4.0 && bites > 0);
    }

    #[test]
    fn the_heart_resists_until_its_last_sac_dies() {
        let mut f = field();
        f.z.hatch_kind(DIG, DIG + Vec2::NEG_Y, ZombieKind::Heart);
        f.z.hatch_kind(DIG + Vec2::X * 20.0, DIG, ZombieKind::Sac);
        f.run(4.0, Vec2::new(0.0, -20.0), |_| {});
        assert_eq!(f.z.lift, [0.0, 0.0]);
        assert!(!f.z.hurt(0, 1e6) && f.z.hurt(1, 1e6));
        f.run(0.1, Vec2::new(0.0, -20.0), |_| {});
        assert!(f.z.hurt(0, 1e6));
        assert_eq!(f.z.alive_count(), 0);
    }

    #[test]
    fn sowers_keep_their_distance_and_launch_at_whoever_they_see() {
        let mut f = field();
        let at = Vec2::new(0.0, 20.0);
        f.z.hatch_kind(Vec2::new(0.0, 50.0), at, ZombieKind::Sower);
        let mut spits = 0;
        f.run(25.0, at, |z| spits += z.signs.iter().filter(|s| matches!(s, Sign::Spit(_, to) if Vec2::new(to.x, to.z).distance(at) < 0.1)).count());
        assert!(spits >= 3, "{spits}");
        assert!((10.0..LOB + 1.0).contains(&f.z.position(0).distance(at)));
    }
}
