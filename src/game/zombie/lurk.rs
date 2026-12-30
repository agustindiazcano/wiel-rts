//! Aliens in a closed place: while nobody sees them they stalk, they go from one room to another
//! through the ducts, and they climb to the ceiling to get away or to drop on somebody.
//!
//! Only on maps where `ZombieManager::closed` is set. The rooms and the holes are those of HOLLOW STATION.
use super::*;
use crate::game::world::hollow::{hole, room_at, Style, ROOMS, VENTS, WAYS};

/// What one of them is doing.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Step {
    /// On the floor, like any other.
    #[default]
    Floor,
    ToHole,
    In,
    /// Inside the ducts: nobody sees it and nothing reaches it.
    Duct,
    Out,
    ToWall,
    Up,
    Ceiling,
    Fall,
}

#[derive(Copy, Clone, Debug)]
pub(super) struct Creep {
    pub step: Step,
    /// Seconds doing it.
    time: f32,
    /// Hole it goes in or comes out by, and the one at the other end.
    hole: u8,
    exit: u8,
    /// Point of the wall it climbs by, and the way into it.
    spot: Vec2,
    into: Vec2,
    /// Seconds since somebody of the squad had it in sight, and until they are looked at again.
    pub unseen: f32,
    look: f32,
    /// Seconds until it hides again.
    rest: f32,
    /// It has shown itself and attacks.
    pub bold: bool,
    fall: f32,
    /// Seconds with nothing to follow.
    idle: f32,
}

impl Default for Creep {
    fn default() -> Self {
        Self { step: Step::Floor, time: 0.0, hole: 0, exit: 0, spot: Vec2::ZERO, into: Vec2::Y, unseen: 9.0, look: 0.0, rest: 0.0, bold: false, fall: 0.0, idle: 0.0 }
    }
}

/// Marks of `state` over those of `flesh.rs`, for `anim_xeno.wgsl`.
pub(super) const ON_WALL: u32 = 256;
pub(super) const ON_CEILING: u32 = 512;
/// Height that a body takes under a ceiling. The shader turns it upside down in it.
const HANG: f32 = 1.35;
/// Half of the angle of view of the squad (cosine), and how far they notice a black thing in the dark.
const EYES: f32 = 0.42;
const FAR: f32 = 26.0;
/// Closer than this it attacks at once.
const LUNGE: f32 = 6.5;
/// Seconds that it stalks somebody before it attacks anyway.
const PATIENCE: f32 = 11.0;
const CLIMB: f32 = 6.8;
/// Speed inside the ducts, in m/s, and seconds to squeeze into a hole.
const CRAWL: f32 = 10.5;
const SQUEEZE: f32 = 0.18;
/// Seconds between two escapes or wall-climbs (short enough for fluid AvP verticality).
const REST: f32 = 7.0;
/// Seconds on a ceiling before it comes down.
const HANGING: f32 = 14.0;

impl ZombieManager {
    /// Whether the squad knows where hostile `i` is. Where there are no walls to speak of, always.
    pub fn known(&self, i: usize) -> bool {
        !self.closed || self.creep[i].unseen < 0.8
    }

    /// How many living ones are on the floor, on the way to hide, in the ducts and off the floor, and how
    /// many the squad knows of.
    pub fn report_lurkers(&self) {
        let mut n = [0usize; 5];
        for (i, c) in self.creep.iter().enumerate().filter(|(i, _)| self.death_timer[*i] < 0.0) {
            n[match c.step {
                Step::Floor => 0,
                Step::ToHole | Step::ToWall => 1,
                Step::In | Step::Duct | Step::Out => 2,
                Step::Up | Step::Ceiling | Step::Fall => 3,
            }] += 1;
            n[4] += self.known(i) as usize;
        }
        println!("[console]   aliens floor={} hiding={} ducts={} walls_and_ceiling={} known={}", n[0], n[1], n[2], n[3], n[4]);
    }

    pub(super) fn ducted(&self, i: usize) -> bool {
        self.creep[i].step == Step::Duct
    }

    /// Bits of the posture, for the shader (vertical wall-cling on both closed & open maps!).
    pub(super) fn cling(&self, i: usize) -> u32 {
        match self.creep[i].step {
            Step::Up => ON_WALL,
            Step::Ceiling => ON_CEILING,
            _ if self.flesh[i].hold.edge.is_some() && self.climber(i) => ON_WALL,
            _ => 0,
        }
    }

    /// Upside down: its head is at the bottom.
    pub(super) fn hangs(&self, i: usize) -> bool {
        self.creep[i].step == Step::Ceiling
    }

    pub(super) fn sneaks(&self, i: usize) -> bool {
        let c = &self.creep[i];
        self.closed && !c.bold && c.unseen > 1.0 && self.mind[i].trail > 0.0
    }

    /// Who of the squad has each hostile in sight.
    pub(super) fn watch_over(&mut self, dt: f32, prey: &[Prey], world: &World) {
        if !self.closed {
            return;
        }
        for i in 0..self.creep.len() {
            if self.death_timer[i] >= 0.0 {
                continue;
            }
            let c = &mut self.creep[i];
            c.unseen += dt;
            c.look -= dt;
            if c.look > 0.0 || c.step == Step::Duct {
                continue;
            }
            c.look += LOOK;
            let at = self.feet(i) + Vec3::Y * 0.9;
            if prey.iter().any(|p| spots(p, at, world)) {
                self.creep[i].unseen = 0.0;
            }
        }
    }

    /// The last one that was placed comes out of hole `k`, on the scent of somebody around `lead`.
    pub fn emerge(&mut self, k: usize, lead: Vec2) {
        let Some(i) = self.creep.len().checked_sub(1) else { return };
        let (at, out) = hole(k);
        let spot = at - out * 0.9;
        (self.pos_x[i], self.pos_z[i]) = (spot.x, spot.y);
        self.yaw[i] = out.x.atan2(out.y);
        self.creep[i] = Creep { step: Step::Out, exit: k as u8, rest: 6.0, ..Creep::default() };
        self.scent(i, lead);
        self.grid_stale = true;
    }

    /// Sandbox: an alien at `pos` that goes up the wall toward `into`, or that hangs from the ceiling.
    pub fn pose_clinging(&mut self, pos: Vec2, into: Vec2, wall: bool) {
        self.hatch_xeno(pos, pos + into, ZombieKind::Shambler);
        let i = self.creep.len() - 1;
        self.creep[i] = Creep { step: if wall { Step::Up } else { Step::Ceiling }, spot: pos, into, ..Creep::default() };
        self.yaw[i] = into.x.atan2(into.y);
        self.lift[i] = if wall { 0.7 } else { self.under_roof(i, pos) };
    }

    fn scent(&mut self, i: usize, lead: Vec2) {
        let memory = self.senses(i).memory;
        let m = &mut self.mind[i];
        (m.lead, m.trail, m.aware) = (lead, memory + 8.0, m.aware.max(0.3));
    }

    fn start(&mut self, i: usize, step: Step) {
        (self.creep[i].step, self.creep[i].time, self.creep[i].fall) = (step, 0.0, 0.0);
    }

    fn shift(&mut self, i: usize, to: Vec2, dt: f32) {
        let was = self.position(i);
        (self.pos_x[i], self.pos_z[i]) = (to.x, to.y);
        let v = (to - was) / dt.max(1e-3);
        (self.vel_x[i], self.vel_z[i]) = (v.x, v.y);
        self.walk_phase[i] += v.length().min(8.0) * dt * 2.2;
    }

    fn turn_to(&mut self, i: usize, dir: Vec2, dt: f32) {
        if dir.length_squared() > 1e-4 {
            self.yaw[i] = lerp_angle(self.yaw[i], dir.x.atan2(dir.y), (10.0 * dt).min(1.0));
        }
    }

    /// Best hole to come out by, for one that goes in by `from`. `flees`: far from whoever it leaves.
    /// When hunting (`!flees`), prefers unwatched exits ahead of or behind the target's gaze to cut them off.
    fn way_through(&self, from: usize, lead: Vec2, flees: bool, prey: &[Prey], world: &World) -> Option<(usize, f32)> {
        let there = room_at(lead);
        let gaze = prey
            .iter()
            .min_by(|a, b| a.pos.distance_squared(lead).total_cmp(&b.pos.distance_squared(lead)))
            .map_or(Vec2::ZERO, |p| p.gaze.normalize_or_zero());
        let ahead = lead + gaze * 5.0;
        let behind = lead - gaze * 5.0;
        (0..VENTS.len())
            .filter(|&k| k != from)
            .map(|k| {
                let at = hole(k).0;
                let d = at.distance(lead);
                let eyes = Vec3::new(at.x, 0.8, at.y);
                let watched = prey.iter().any(|p| spots(p, eyes, world));
                let near = if flees {
                    (d - 13.0).abs()
                } else {
                    let ambush = if !watched && gaze != Vec2::ZERO {
                        at.distance(ahead).min(at.distance(behind))
                    } else {
                        d
                    };
                    ambush + if there == Some(VENTS[k].2) { 0.0 } else { 9.0 }
                };
                (k, near + if d < 3.5 || watched { 30.0 } else { 0.0 })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn closest_hole(&self, pos: Vec2) -> Option<(usize, f32)> {
        let room = room_at(pos)?;
        (0..VENTS.len()).filter(|&k| VENTS[k].2 == room).map(|k| (k, hole(k).0.distance(pos))).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Point of a wall of its room where it can go up, clear of the doors.
    fn foothold(&self, pos: Vec2) -> Option<(Vec2, Vec2)> {
        let r = &ROOMS[room_at(pos)?];
        if r.style == Style::Dig {
            return None;
        }
        let edge = 0.65;
        [
            (Vec2::new(r.min.x + edge, pos.y), Vec2::NEG_X),
            (Vec2::new(r.max.x - edge, pos.y), Vec2::X),
            (Vec2::new(pos.x, r.min.y + edge), Vec2::NEG_Y),
            (Vec2::new(pos.x, r.max.y - edge), Vec2::Y),
        ]
        .into_iter()
        .filter(|(p, _)| p.distance(pos) < 9.0 && WAYS.iter().all(|w| w.at.distance(*p) > w.half() + 0.9))
        .min_by(|a, b| a.0.distance_squared(pos).total_cmp(&b.0.distance_squared(pos)))
    }

    /// Moves hostile `i` when it does something that only an alien of a closed place does. `false`: it
    /// fights and walks like the others.
    pub(super) fn creep(&mut self, i: usize, dt: f32, prey: &[Prey], world: &World, nav: &mut Nav) -> bool {
        let kind = self.kind[i];
        if !self.closed || !kind.is_xeno(self.kin(i)) || kind == ZombieKind::Brute || self.home[i] == HUNTER {
            return false;
        }
        let c = &mut self.creep[i];
        c.time += dt;
        c.rest = (c.rest - dt).max(0.0);
        let c = *c;
        // A hit, or a lost leg, takes it off the wall.
        if (self.stagger[i] > 0.0 || self.flesh[i].harm.crippled()) && c.step != Step::Floor {
            match c.step {
                Step::Up | Step::Ceiling => self.start(i, Step::Fall),
                Step::ToHole | Step::ToWall => self.start(i, Step::Floor),
                _ => {}
            }
        }
        if c.step == Step::Floor && (self.stagger[i] > 0.0 || self.flesh[i].harm.crippled() || self.mind[i].pounce.active() || self.mind[i].leap.is_some() || self.mind[i].abduct.is_some() || self.lift[i] > 0.05) {
            return false;
        }
        let pos = self.position(i);
        let m = self.mind[i];
        let target_pair = prey
            .iter()
            .enumerate()
            .filter(|(_, p)| m.aware >= 1.0 && p.pos.distance_squared(m.lead) < 36.0)
            .min_by(|(_, a), (_, b)| a.pos.distance_squared(pos).total_cmp(&b.pos.distance_squared(pos)));
        let target = target_pair.map(|(_, p)| p);
        let target_reloading = target_pair.is_some_and(|(k, _)| k < 32 && (self.prey_reloading & (1u32 << k)) != 0);
        let lead = target.map(|p| p.pos).or((m.trail > 0.0).then_some(m.lead));
        let pace = self.speed[i] * self.flesh[i].pace();
        match self.creep[i].step {
            Step::Floor => return self.plot(i, dt, pos, target, lead, pace, prey, world, nav),
            Step::ToHole => {
                let at = hole(c.hole as usize).0;
                if pos.distance(at) < 0.45 {
                    self.start(i, Step::In);
                    self.signs.push(Sign::Duct(Vec3::new(at.x, 0.8, at.y)));
                } else if c.time > 7.0 {
                    self.start(i, Step::Floor);
                } else {
                    let way = nav.steer(pos, at);
                    let fleeing = c.unseen < 1.5 || self.mind[i].suppressed > 0.2 || self.hp[i] < self.max_hp[i] * 0.55;
                    let hurry = if fleeing { 1.4 } else { 0.85 };
                    let to = world.resolve_circle(pos + way * (pace * hurry * dt).min(pos.distance(at)), self.radius[i].min(0.42));
                    self.turn_to(i, way, dt);
                    self.shift(i, to, dt);
                }
            }
            Step::In | Step::Out => {
                let k = if c.step == Step::In { c.hole } else { c.exit } as usize;
                let (at, out) = hole(k);
                let squeeze = if c.step == Step::Out && c.unseen > 1.0 { SQUEEZE * 0.7 } else { SQUEEZE };
                let u = (c.time / squeeze).min(1.0);
                let depth = if c.step == Step::In { u } else { 1.0 - u };
                self.turn_to(i, if c.step == Step::In { -out } else { out }, dt * 2.0);
                self.shift(i, at - out * 0.9 * depth, dt);
                if u >= 1.0 && c.step == Step::In {
                    let far = hole(c.exit as usize).0;
                    self.start(i, Step::Duct);
                    // From here on it counts as being at the other end.
                    self.creep[i].fall = 0.45 + at.distance(far) / CRAWL;
                    (self.pos_x[i], self.pos_z[i], self.vel_x[i], self.vel_z[i]) = (far.x, far.y, 0.0, 0.0);
                    self.grid_stale = true;
                } else if u >= 1.0 {
                    self.start(i, Step::Floor);
                    self.grid_stale = true;
                }
            }
            Step::Duct => {
                // It does not come out in front of a barrel, unless it waits for too long.
                // When unseen behind a target's gaze, it bursts out snappily to ambush.
                let (at, out) = hole(c.exit as usize);
                let left = c.fall - c.time;
                let watched = prey.iter().any(|p| spots(p, Vec3::new(at.x, 0.8, at.y), world));
                let behind_prey = !watched && prey.iter().any(|p| p.gaze != Vec2::ZERO && p.gaze.dot(at - p.pos) < 0.0);
                let ready = if behind_prey { left <= 0.25 } else { left <= 0.0 };
                if ready && (left < -4.0 || !watched) {
                    let back = at - out * 0.9;
                    (self.pos_x[i], self.pos_z[i]) = (back.x, back.y);
                    self.start(i, Step::Out);
                    let c = &mut self.creep[i];
                    (c.unseen, c.bold, c.rest) = (9.0, false, c.rest.max(4.0));
                    self.signs.push(Sign::Duct(Vec3::new(at.x, 0.8, at.y)));
                }
            }
            Step::ToWall => {
                let to = c.spot - pos;
                if to.length() < 1.3 {
                    self.start(i, Step::Up);
                } else if c.time > 3.5 {
                    self.start(i, Step::Floor);
                } else {
                    let way = to.normalize_or_zero();
                    let dash = if self.mind[i].suppressed > 0.2 || self.hp[i] < self.max_hp[i] * 0.55 { 1.45 } else { 1.3 };
                    let next = world.resolve_circle(pos + way * pace * dash * dt, self.radius[i].min(0.42));
                    self.turn_to(i, way, dt);
                    self.shift(i, next, dt);
                }
            }
            Step::Up => {
                let top = self.under_roof(i, c.spot);
                self.turn_to(i, c.into, dt * 1.5);
                self.shift(i, pos.lerp(c.spot, (6.0 * dt).min(1.0)), dt);
                self.walk_phase[i] += dt * 9.0;
                self.lift[i] = (self.lift[i] + CLIMB * dt).min(top);
                if self.lift[i] >= top {
                    self.start(i, Step::Ceiling);
                }
            }
            Step::Ceiling => self.hang(i, dt, pos, target, target_reloading, lead, pace),
            Step::Fall => {
                let c = &mut self.creep[i];
                c.fall += 16.0 * dt;
                let drop = c.fall * dt;
                self.lift[i] = (self.lift[i] - drop).max(0.0);
                if self.lift[i] <= 0.0 {
                    let free = world.resolve_circle(pos, self.radius[i]);
                    self.shift(i, free, dt);
                    (self.vel_x[i], self.vel_z[i]) = (0.0, 0.0);
                    self.start(i, Step::Floor);
                    self.creep[i].bold = target.is_some_and(|p| p.pos.distance(pos) < LUNGE);
                    self.attack_cooldown[i] = self.attack_cooldown[i].max(0.25);
                }
            }
        }
        true
    }

    /// Height of the feet of one that hangs in the room of `at`.
    fn under_roof(&self, i: usize, at: Vec2) -> f32 {
        room_at(at).map_or(0.0, |k| (ROOMS[k].h - 0.12 - HANG * self.scale[i]).max(0.0))
    }

    /// On the ceiling: stalks toward the target's blind spot to drop-ambush, or retreats to a hole.
    #[allow(clippy::too_many_arguments)]
    fn hang(&mut self, i: usize, dt: f32, pos: Vec2, target: Option<&Prey>, target_reloading: bool, lead: Option<Vec2>, pace: f32) {
        let c = self.creep[i];
        let Some(k) = room_at(pos) else { return self.start(i, Step::Fall) };
        let r = &ROOMS[k];
        let same = |p: Vec2| r.holds(p);
        // Drop early if shot or suppressed on the ceiling.
        if self.mind[i].suppressed > 0.25 || self.hit_flash[i] > 0.05 {
            self.start(i, Step::Fall);
            return;
        }
        // The one it sees, or the last place it knew of.
        let hunted_target = target.filter(|p| same(p.pos));
        let hunted = hunted_target.map(|p| p.pos).or(lead).filter(|p| same(*p));
        // Somebody who shoots at it is no longer a surprise: it goes to a hole.
        let caught = c.unseen < 0.4 && self.hp[i] < self.max_hp[i] * 0.6;
        let refuge = self.closest_hole(pos).filter(|_| hunted.is_none() || caught);
        let goal = if let Some((h, d)) = refuge.filter(|_| lead.is_some() || caught) {
            if d < 1.2 {
                self.start(i, Step::Fall);
                return;
            }
            hole(h).0
        } else if let Some(p) = hunted_target {
            let dist = p.pos.distance(pos);
            let gaze = p.gaze.normalize_or_zero();
            let behind = gaze == Vec2::ZERO || gaze.dot(pos - p.pos) < 0.0;
            if dist < 1.9 || (dist < 4.5 && behind) || target_reloading {
                self.start(i, Step::Fall);
                return;
            }
            // Actively steer toward the target's blind spot instead of hovering in front of their sights.
            if gaze != Vec2::ZERO { p.pos - gaze * 3.0 } else { p.pos }
        } else if let Some(p) = hunted {
            if p.distance(pos) < 1.9 {
                self.start(i, Step::Fall);
                return;
            }
            p
        } else {
            pos
        };
        if c.time > HANGING {
            return self.start(i, Step::Fall);
        }
        let goal = goal.clamp(r.min + 0.8, r.max - 0.8);
        let way = (goal - pos).normalize_or_zero();
        let fast = if c.unseen < 1.0 { 1.30 } else { 1.15 };
        let to = pos + way * (pace * fast * dt).min(goal.distance(pos));
        self.turn_to(i, way, dt);
        self.shift(i, to, dt);
        self.lift[i] = self.under_roof(i, to);
    }

    /// On the floor: whether it attacks, stalks, hides or goes through the ducts.
    #[allow(clippy::too_many_arguments)]
    fn plot(&mut self, i: usize, dt: f32, pos: Vec2, target: Option<&Prey>, lead: Option<Vec2>, pace: f32, prey: &[Prey], world: &World, nav: &mut Nav) -> bool {
        let c = self.creep[i];
        let resident = self.home[i] != ROAMER && self.home[i] != STRAY;
        let Some(lead) = lead else {
            self.creep[i].bold = false;
            // Those who came to hunt find the scent again after a while.
            self.creep[i].idle += dt;
            if !resident && self.creep[i].idle > 5.0 + 3.0 * self.tint_var[i] {
                self.creep[i].idle = 0.0;
                let around = self.rumor + Vec2::from_angle(i as f32 * 2.4 + self.clock) * 5.0;
                self.scent(i, world.resolve_circle(around, 0.5));
            }
            return false;
        };
        self.creep[i].idle = 0.0;
        if let Some(p) = target {
            let d = p.pos.distance(pos);
            let watched = c.unseen < 0.6;
            let weak = self.hp[i] < self.max_hp[i] * 0.55;
            // AvP / Alien: Isolation reset: if a bold alien breaks sight for > 3.5 s, is wounded,
            // or is taking heavy fire near a wall, drop `bold` so it climbs walls/ceilings or vents!
            let under_fire = self.mind[i].suppressed > 0.22;
            let escape_dist = if weak || under_fire { 3.5 } else { 5.0 };
            if c.bold && (c.unseen > 3.5 || ((weak || under_fire) && c.rest <= 0.0 && d > escape_dist)) {
                self.creep[i].bold = false;
            }
            // AvP combat verticality: when spotted, wounded, or taking gunfire, actively scramble
            // UP onto the wall/ceiling or into a duct to break the player's horizontal aim!
            if (watched || under_fire || weak) && c.rest <= 0.0 && d > escape_dist {
                if let Some((spot, into)) = self.foothold(pos).filter(|(s, _)| s.distance(pos) < 5.0) {
                    if under_fire || weak || !self.creep[i].bold {
                        self.creep[i].rest = REST;
                        (self.creep[i].spot, self.creep[i].into) = (spot, into);
                        self.start(i, Step::ToWall);
                        return true;
                    }
                }
                if weak || under_fire || (!self.creep[i].bold && d > 8.0) {
                    self.creep[i].rest = REST;
                    if self.slip_away(i, pos, p.pos, prey, world) {
                        return true;
                    }
                }
            }
            if self.creep[i].bold || d < LUNGE || (watched && d < 10.5 && !under_fire) || c.time > PATIENCE {
                self.creep[i].bold = true;
                return false;
            }
            // Actively value walls & ceilings when stalking in the same room (all agile xenos, not just half!).
            if c.rest <= 0.0 && d > 5.5 && room_at(pos) == room_at(p.pos) {
                if let Some((spot, into)) = self.foothold(pos) {
                    self.creep[i].rest = REST * 0.7;
                    (self.creep[i].spot, self.creep[i].into) = (spot, into);
                    self.start(i, Step::ToWall);
                    return true;
                }
            }
            let back = p.pos - p.gaze * 4.0;
            let goal = if nav.clear(p.pos, back) { back } else { p.pos };
            let way = if nav.clear(pos, goal) { (goal - pos).normalize_or_zero() } else { nav.hunt(pos, p.pos) };
            let to = world.resolve_circle(pos + way * pace * 0.55 * dt, self.radius[i]);
            self.turn_to(i, way, dt);
            self.shift(i, to, dt);
            return true;
        }
        // The time stalking counts from when it finds somebody.
        (self.creep[i].bold, self.creep[i].time) = (false, 0.0);
        // Whoever it follows is in another room.
        if c.rest <= 0.0 && room_at(pos) != room_at(lead) && lead.distance(pos) > 7.0 {
            if let Some((from, d)) = self.closest_hole(pos) {
                if let Some((exit, cost)) = self.way_through(from, lead, false, prey, world) {
                    if d + cost < lead.distance(pos) + 4.0 || nav.is_shut(pos) {
                        (self.creep[i].hole, self.creep[i].exit) = (from as u8, exit as u8);
                        self.start(i, Step::ToHole);
                        return true;
                    }
                }
                self.creep[i].rest = 1.5;
            }
        }
        false
    }

    /// Gets out of sight of somebody at `from`. `false`: there is no way.
    fn slip_away(&mut self, i: usize, pos: Vec2, from: Vec2, prey: &[Prey], world: &World) -> bool {
        // Not by a hole that is past them.
        let near = self.closest_hole(pos).filter(|&(k, d)| d < 10.0 && hole(k).0.distance(from) > d);
        if let Some((k, _)) = near {
            if let Some((exit, _)) = self.way_through(k, from, true, prey, world) {
                (self.creep[i].hole, self.creep[i].exit) = (k as u8, exit as u8);
                self.start(i, Step::ToHole);
                return true;
            }
        }
        let Some((spot, into)) = self.foothold(pos) else { return false };
        (self.creep[i].spot, self.creep[i].into) = (spot, into);
        self.start(i, Step::ToWall);
        true
    }
}

/// Whether `p` has something at `at` in sight: in front of them, and with no wall in between.
fn spots(p: &Prey, at: Vec3, world: &World) -> bool {
    let to = Vec2::new(at.x, at.z) - p.pos;
    let d = to.length();
    d < FAR && (d < 3.0 || p.gaze == Vec2::ZERO || p.gaze.dot(to) > EYES * d) && world.in_sight(up_from(p.pos, p.height + p.tall * 0.92), at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    const DT: f32 = 1.0 / 30.0;

    struct Station {
        world: World,
        nav: Nav,
        z: ZombieManager,
    }

    impl Station {
        fn new() -> Self {
            set_ground_profile(GroundProfile::Town);
            let world = World::generate(MapId::Hollow);
            let nav = Nav::new(&world);
            let mut z = ZombieManager::new();
            z.set_map(&world);
            (z.to_spawn, z.hold) = (0, true);
            Self { world, nav, z }
        }

        fn run(&mut self, seconds: f32, prey: &[Prey], mut each: impl FnMut(&ZombieManager)) -> usize {
            let (mut bites, mut n) = (Vec::new(), 0);
            for _ in 0..(seconds / DT) as usize {
                self.nav.begin_frame();
                let mut leads = [Vec2::ZERO; 8];
                let k = self.z.leads(&mut leads);
                self.nav.update_prey(DT, leads[..k].iter().map(|l| Vec3::new(l.x, 0.0, l.y)));
                self.z.update(DT, prey[0].pos, prey, &self.world, &mut self.nav, &mut bites);
                n += bites.len();
                each(&self.z);
            }
            n
        }
    }

    fn marine(at: Vec2, gaze: Vec2) -> Prey {
        Prey { pos: at, gaze, stealth: true, ..Prey::default() }
    }

    #[test]
    fn a_wall_hides_both_sides_even_at_arm_length() {
        // Each one leans on a side of the wall between the watch room and the south hall.
        let mut s = Station::new();
        let (inside, outside) = (Vec2::new(3.5, 36.6), Vec2::new(3.5, 35.4));
        assert!(!s.world.in_sight(up_from(inside, 1.5), up_from(outside, 1.1)));
        s.z.settle_xeno(outside, ZombieKind::Warrior, 0);
        s.z.yaw[0] = 0.0;
        let hits = s.run(4.0, &[marine(inside, Vec2::NEG_Y)], |z| assert!(z.mind[0].aware < 1.0 || z.position(0).y > 36.0));
        assert_eq!(hits, 0, "claws went through the wall");
        assert!(!s.z.known(0), "the squad knows what is behind the wall");
    }

    #[test]
    fn a_shot_brings_the_closest_ones_and_not_those_far_away() {
        let mut s = Station::new();
        // In the generator, by the west hall, and in the airlock at the other end
        s.z.settle_xeno(Vec2::new(-20.0, 15.0), ZombieKind::Shambler, 0);
        s.z.settle_xeno(Vec2::new(0.0, -15.0), ZombieKind::Shambler, 0);
        let me = marine(Vec2::new(-25.5, 24.0), Vec2::Y);
        s.run(1.0, &[me], |_| {});
        assert!(!s.z.searching(0));
        s.z.noises.push(senses::Noise { at: me.pos, reach: senses::loudness(WeaponKind::AssaultRifle) });
        let far = s.z.position(0).distance(me.pos);
        s.run(0.1, &[me], |_| {});
        assert!(s.z.searching(0) && !s.z.searching(1));
        let mut near = far;
        s.run(14.0, &[me], |z| near = near.min(z.position(0).distance(me.pos)));
        assert!(near < 5.0, "it only got to {near} m");
    }

    #[test]
    fn it_goes_to_another_room_through_the_ducts() {
        let mut s = Station::new();
        // The doors of the control room are locked.
        s.z.hatch_xeno(Vec2::new(-20.0, 9.0), Vec2::ZERO, ZombieKind::Shambler);
        let me = marine(Vec2::new(-20.0, 20.0), Vec2::Y);
        s.z.scent(0, me.pos);
        let mut ducted = false;
        s.run(14.0, &[me], |z| ducted |= z.ducted(0) && z.hidden(0));
        let there = s.z.position(0);
        assert!(ducted && there.y > 12.0, "it is at {there}");
    }

    #[test]
    fn seen_from_afar_it_climbs_and_drops_on_somebody() {
        let mut s = Station::new();
        // Nobody looks: it is even, so it goes over them. No holes in the watch room.
        s.z.settle_xeno(Vec2::new(0.0, 44.0), ZombieKind::Shambler, 0);
        let me = marine(Vec2::new(-4.0, 36.9), Vec2::NEG_Y);
        s.z.lose(0, me.pos, Vec2::ZERO);
        s.z.yaw[0] = std::f32::consts::PI;
        let (mut top, mut hung) = (0.0f32, false);
        let bites = s.run(16.0, &[me], |z| {
            top = top.max(z.lift[0]);
            hung |= z.creep[0].step == Step::Ceiling;
            assert!(z.lift[0] < 3.4 - 1.0, "through the roof");
            assert!(room_at(z.position(0)) == Some(0), "out of the room at {}", z.position(0));
        });
        assert!(hung && top > 1.5 && bites > 0, "hung {hung} top {top} bites {bites}");
    }

    #[test]
    fn hurt_in_front_of_a_gun_it_gets_away() {
        let mut s = Station::new();
        s.z.settle_xeno(Vec2::new(9.0, 33.0), ZombieKind::Shambler, 0);
        s.z.hp[0] *= 0.4;
        let me = marine(Vec2::new(-4.0, 33.5), Vec2::X);
        s.z.lose(0, me.pos, Vec2::ZERO);
        let mut away = false;
        s.run(5.0, &[me], |z| away |= z.ducted(0) || z.creep[0].step == Step::Ceiling);
        assert!(away);
    }
}
