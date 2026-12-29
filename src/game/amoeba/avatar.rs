//! What the player does with the body under control: moving on land and in the water, striking,
//! leaping, grabbing, spitting, eating, and going from one body to another.

use super::*;
use crate::game::world::town::STEP;

/// Meters around the middle of the nest that the Heart takes.
pub(super) const HEART_ROOM: f32 = 3.8;
/// Height of the middle of a swimmer that touches the surface of the lake.
pub(super) const SURFACE: f32 = -0.32;
/// Closest that the middle of a swimmer gets to the bed.
pub(super) const BED_GAP: f32 = 0.45;
/// Depth from which somebody swims instead of wading.
const WADE: f32 = 0.8;
const GRAVITY: f32 = 20.0;
/// Meters from a tunnel mouth where a captive is handed over.
const MOUTH: f32 = 3.4;
const SPIT_RANGE: f32 = 22.0;
const SHOT_RANGE: f32 = 60.0;
/// Meters around a blow in which nobody misses it.
const HEARD: f32 = 9.0;

/// How a body moves.
#[derive(Copy, Clone)]
struct Gait {
    radius: f32,
    speed: f32,
    jump: f32,
    /// Speed under water of whoever can swim. The others stop where it gets deep.
    swim: Option<f32>,
}

/// A blow with claws, or with the whole body.
#[derive(Copy, Clone)]
struct Blow {
    reach: f32,
    damage: f32,
    /// Everybody within reach and not only the closest one.
    all: bool,
    /// Who dies gets up as one of ours.
    turns: bool,
}

/// What the body under control has under way.
#[derive(Copy, Clone, Debug, Default)]
pub(super) struct Drive {
    /// Velocity of a leap or a charge, and seconds left of it.
    dash: Vec2,
    dash_left: f32,
    /// Seconds until the next blow, and until the next special attack.
    cool: f32,
    special: f32,
    /// Seconds until a charge hits again.
    sweep: f32,
}

/// What `E` does right now with the body under control. The HUD asks for it too.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Act {
    /// Lets go of the captive.
    Release,
    /// Index in `wildlife`: small ones go whole, the big ones have to die first.
    Devour(usize),
    /// `Corpse::id`; the key is held.
    Eat(u32),
    /// Index in `humans`.
    Grab(usize),
    EnterNest,
    LeaveNest,
    /// Index in `humans` of a prisoner whose fate changes.
    Fate(usize),
}

impl Act {
    pub fn label(self) -> &'static str {
        match self {
            Self::Release => "RELEASE CAPTIVE",
            Self::Devour(_) => "DEVOUR",
            Self::Eat(_) => "HOLD TO EAT",
            Self::Grab(_) => "GRAB ALIVE",
            Self::EnterNest => "ENTER THE NEST",
            Self::LeaveNest => "GO UP TO THE SURFACE",
            Self::Fate(_) => "CHANGE FATE",
        }
    }
}

fn heading(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}

/// Deep enough to swim.
pub(super) fn deep(p: Vec2) -> bool {
    lake_dist(p.x, p.y) < 1.0 && amoeba_height(p.x, p.y) < -WADE
}

/// Height of what holds somebody at `p` who had the feet at `feet`: the ground, a floor, a flight of stairs or the top
/// of a thing. Down it goes at the speed of a fall during `dt`.
pub(super) fn stand(world: &World, p: Vec2, feet: f32, dt: f32) -> f32 {
    let ground = amoeba_height(p.x, p.y);
    // The buildings measure their floors from 0, also where the ground is somewhere else.
    let floor = world.tread(p, feet, dt);
    let held = if floor > 0.02 { floor.max(ground) } else { ground };
    held.max(world.support(p, feet + STEP))
}

impl AmoebaGame {
    /// World position of the body under control: its feet, or its middle while the Alpha swims.
    pub fn controlled_world_pos(&self) -> Vec3 {
        if self.layer == Layer::Nest {
            return Vec3::new(self.nest_pos.x, NEST_POS.y + 0.4 + self.jump_y, self.nest_pos.y);
        }
        match self.body() {
            Body::Unit(i) if i < self.units.len() => Vec3::new(self.units[i].pos.x, self.units[i].y, self.units[i].pos.y),
            Body::Host(i) if i < self.humans.len() => Vec3::new(self.humans[i].pos.x, self.humans[i].y, self.humans[i].pos.y),
            _ if self.swimming() => Vec3::new(self.pos.x, self.swim_y, self.pos.y),
            _ => Vec3::new(self.pos.x, self.feet + 0.25, self.pos.y),
        }
    }

    /// The Alpha is in the water and not in a jump over it.
    pub fn swimming(&self) -> bool {
        self.layer == Layer::Surface && deep(self.pos) && self.feet <= SURFACE + 0.02
    }

    pub(super) fn surface_actor_pos(&self) -> Vec2 {
        match self.body() {
            Body::Unit(i) => self.units.get(i).map_or(self.pos, |u| u.pos),
            Body::Host(i) => self.humans.get(i).map_or(self.pos, |h| h.pos),
            Body::Alpha => self.pos,
        }
    }

    /// Whoever is under control and died, or stopped being ours, gives the player back to the Alpha.
    pub(super) fn check_body(&mut self) {
        let lost = match self.body() {
            Body::Alpha => false,
            Body::Unit(i) => !self.units.get(i).is_some_and(|u| u.alive),
            Body::Host(i) => !self.humans.get(i).is_some_and(|h| matches!(h.state, HumanState::Infected { .. })),
        };
        // A dead one leaves its groups: another may be born in its place.
        for (i, _) in self.units.iter().enumerate().filter(|(_, u)| !u.alive) {
            for g in &mut self.groups {
                g.forget_unit(i);
            }
        }
        if lost {
            self.take(Body::Alpha);
            self.push_notice("BODY LOST: BACK IN THE ALPHA");
        }
    }

    /// The player goes into `body`. Whatever the last one had under way is left there.
    pub fn take(&mut self, body: Body) {
        (self.driven, self.possessed) = match body {
            Body::Alpha => (None, None),
            Body::Unit(i) => (Some(i), None),
            Body::Host(i) => (None, Some(i)),
        };
        self.drive = Drive::default();
        (self.vel, self.jump_vy, self.jump_y, self.strike) = (Vec2::ZERO, 0.0, 0.0, 0.0);
        self.fresh_view = true;
        self.fresh_look = body != Body::Alpha;
        if body != Body::Alpha {
            self.layer = Layer::Surface;
        }
    }

    /// The next one of ours after the body under control, or the first one selected in the command view.
    pub(super) fn take_another(&mut self) {
        let units = self.units.len();
        let all = units + self.humans.len();
        let free = |k: usize| match k.checked_sub(units) {
            None => self.units[k].alive,
            Some(h) => matches!(self.humans[h].state, HumanState::Infected { .. }),
        };
        let marked = |k: usize| match k.checked_sub(units) {
            None => self.units[k].selected,
            Some(h) => matches!(self.humans[h].state, HumanState::Infected { selected: true, .. }),
        };
        let place = |k: usize| k.checked_sub(units).map_or_else(|| self.units[k].pos, |h| self.humans[h].pos);
        let chosen = if self.rts {
            let closest = |only: bool| (0..all).filter(|&k| free(k) && (!only || marked(k))).min_by(|&a, &b| place(a).distance(self.rts_focus).total_cmp(&place(b).distance(self.rts_focus)));
            closest(true).or_else(|| closest(false))
        } else {
            let after = match self.body() {
                Body::Alpha => 0,
                Body::Unit(i) => i + 1,
                Body::Host(i) => units + i + 1,
            };
            (0..all).map(|k| (after + k) % all).find(|&k| free(k))
        };
        let Some(k) = chosen else {
            self.push_notice("NO OTHER BODY TO TAKE: SPAWN A STRAIN (B) OR INFECT SOMEBODY (F)");
            return;
        };
        self.rts = false;
        self.take(k.checked_sub(units).map_or(Body::Unit(k), Body::Host));
        self.push_notice("BODY TAKEN: T NEXT ONE, R BACK TO THE ALPHA");
    }

    fn gait(&self) -> Gait {
        match self.body() {
            Body::Alpha => self.gait_of_alpha(),
            Body::Unit(i) => {
                let u = &self.units[i];
                let slow = if u.carrying.is_some() { 0.78 } else { 1.0 };
                let (radius, jump, swim) = match u.kind {
                    UnitKind::Leaper => (0.5, 10.5, Some(8.0)),
                    UnitKind::Abductor => (0.5, 7.5, None),
                    UnitKind::Spitter => (0.55, 4.8, None),
                    UnitKind::Brute => (0.8, 4.2, None),
                };
                Gait { radius, speed: u.kind.speed() * slow, jump, swim }
            }
            Body::Host(i) => {
                let mutated = matches!(self.humans[i].state, HumanState::Infected { mutated: true, .. });
                Gait { radius: 0.45, speed: if mutated { 7.0 } else { 4.4 }, jump: if mutated { 7.0 } else { 4.6 }, swim: None }
            }
        }
    }

    pub(super) fn update_avatar_controls(&mut self, dt: f32, input: &InputState, camera: &TacticalCamera, world: &World, sound: &mut Soundscape) {
        let d = &mut self.drive;
        d.cool = (d.cool - dt).max(0.0);
        d.special = (d.special - dt).max(0.0);
        d.sweep = (d.sweep - dt).max(0.0);
        let look = camera.fps_forward();
        if self.layer == Layer::Nest {
            self.walk_nest(dt, input, look, sound);
            return;
        }
        let body = self.body();
        let gait = self.gait();
        let (pos, y, yaw) = match body {
            Body::Alpha => (self.pos, self.feet, self.yaw),
            Body::Unit(i) => (self.units[i].pos, self.units[i].y, self.units[i].yaw),
            Body::Host(i) => (self.humans[i].pos, self.humans[i].y, self.humans[i].yaw),
        };
        let (pos, y) = self.travel(pos, y, gait, input, look, world, sound, dt);
        let pace = self.vel.length();
        let yaw = if self.view == View::First || self.strike > 0.3 {
            look.x.atan2(look.z)
        } else if pace > 0.35 {
            self.vel.x.atan2(self.vel.y)
        } else {
            yaw
        };
        match body {
            Body::Alpha => {
                (self.pos, self.feet, self.yaw) = (pos, y, yaw);
                if self.swimming() {
                    self.swim_y = y;
                }
                if let Some(h) = self.dragging {
                    self.pull(h, pos, y, yaw, 1.1);
                }
            }
            Body::Unit(i) => {
                let u = &mut self.units[i];
                (u.pos, u.y, u.yaw) = (pos, y, yaw);
                u.phase += pace * 1.5 * dt;
                if let Some(h) = u.carrying {
                    self.pull(h, pos, y, yaw, 0.9);
                }
            }
            Body::Host(i) => {
                let h = &mut self.humans[i];
                (h.pos, h.y, h.yaw, h.speed) = (pos, y, yaw, pace);
                h.phase += pace * 1.4 * dt;
            }
        }
        self.hand_over(pos, sound);
        self.sweep(pos, y, sound);

        // The hands: one key, one thing.
        // With the evolution menu open the mouse is for it.
        let hands = !self.menu_open;
        if input.left_just_pressed && hands {
            self.claw(camera, world, sound);
        }
        if self.right_click && hands {
            self.special(camera, world, sound);
        }
        if input.is_key_just_pressed(KeyCode::KeyE) {
            if let Some(act) = self.act() {
                self.perform(act, sound);
            }
        } else if input.is_key_down(KeyCode::KeyE) {
            if let Some(Act::Eat(id)) = self.act() {
                self.eat_corpse(body, id, dt);
            }
        }
        if input.is_key_just_pressed(KeyCode::KeyF) {
            match body {
                Body::Alpha => self.try_possess_nearby(sound),
                Body::Host(i) => self.come_out(i),
                Body::Unit(_) => self.push_notice("ONLY THE ALPHA GOES INTO PEOPLE (R)"),
            }
        }
        if input.is_key_just_pressed(KeyCode::KeyQ) {
            self.use_ability();
        }
    }

    /// One frame of movement: legs, water, jumps and leaps. Returns the new place and height.
    fn travel(&mut self, pos: Vec2, y: f32, gait: Gait, input: &InputState, look: Vec3, world: &World, sound: &mut Soundscape, dt: f32) -> (Vec2, f32) {
        let key = |a, b| (input.is_key_down(a) || input.is_key_down(b)) as i32 as f32;
        let ahead = key(KeyCode::KeyW, KeyCode::ArrowUp) - key(KeyCode::KeyS, KeyCode::ArrowDown);
        let aside = key(KeyCode::KeyD, KeyCode::ArrowRight) - key(KeyCode::KeyA, KeyCode::ArrowLeft);
        let fwd = Vec2::new(look.x, look.z).normalize_or(Vec2::Y);
        let right = Vec2::new(-fwd.y, fwd.x);
        let way = (fwd * ahead + right * aside).normalize_or_zero();
        let sprint = if input.is_key_down(KeyCode::ShiftLeft) { 1.28 } else { 1.0 };
        let up = input.is_key_down(KeyCode::Space);
        let down = input.is_key_down(KeyCode::ControlLeft);
        let leap = input.is_key_just_pressed(KeyCode::Space);
        let ease = 1.0 - (-10.0 * dt).exp();
        let dashing = self.drive.dash_left > 0.0;

        // Vault only when moving across the sill. A jump along the wall stays on this side.
        if leap && self.jump_y < 0.05 && way != Vec2::ZERO && !deep(pos) {
            let chest = Vec3::new(pos.x, y + 1.5, pos.y);
            let intact = world.closest_window(chest, 2.1, false);
            let broken = world.closest_window(chest, 2.1, true);
            for w in broken.into_iter().chain(intact) {
                let delta = pos - Vec2::new(w.at.x, w.at.z);
                let side = delta.dot(w.out).signum();
                if way.dot(w.out) * side > -0.55 || delta.perp_dot(w.out).abs() > w.size.x * 0.5
                    || (w.inside.y - y).abs() > 0.65 || (!w.broken && matches!(self.body(), Body::Host(_))) {
                    continue;
                }
                let landing = if side > 0.0 { w.inside } else { w.outside };
                let p = Vec2::new(landing.x, landing.z);
                let settled = world.settle(p, gait.radius, landing.y);
                if settled.distance(p) > 0.6 {
                    continue;
                }
                if !w.broken {
                    self.knock(Knock::Blow { at: w.at, radius: 0.6 });
                }
                self.fresh_view = true;
                self.jump_vy = 0.0;
                self.vel = way * gait.speed * 0.5;
                return (settled, landing.y);
            }
        }

        if gait.swim.is_some() && deep(pos) && y <= SURFACE + 0.02 && !(dashing && self.jump_vy > 0.0 && y > SURFACE - 0.1) {
            let speed = gait.swim.unwrap_or(gait.speed) * sprint;
            // The third person looks a bit down even to swim level.
            let slope = match self.view {
                View::First => look.y,
                View::Third => look.y + 0.28,
            };
            let slope = slope.signum() * (slope.abs() - 0.14).max(0.0);
            let climb = (slope * 1.25 * ahead + up as i32 as f32 * 0.8 - down as i32 as f32 * 0.8).clamp(-1.0, 1.0);
            if !dashing {
                self.vel += (way * speed * (1.0 - 0.4 * climb.abs()) - self.vel) * ease;
                self.jump_vy += (climb * speed * 0.75 - self.jump_vy) * ease;
            }
            let bed = amoeba_height(pos.x, pos.y) + BED_GAP;
            // Out of the water from the surface, or straight from below when coming up at full speed.
            if (leap && y > SURFACE - 0.6) || (up && sprint > 1.0 && y > SURFACE - 0.1 && self.jump_vy > 3.0) {
                self.jump_vy = gait.jump;
                sound.play(Sfx::StepWater, Vec3::new(pos.x, 0.0, pos.y));
                return (self.shift(pos, y, gait, world, dt), SURFACE + 0.05);
            }
            let next = self.shift(pos, y, gait, world, dt);
            let floor = (amoeba_height(next.x, next.y) + BED_GAP).max(bed.min(SURFACE));
            let mut ny = y + self.jump_vy * dt;
            if ny >= SURFACE || ny <= floor {
                self.jump_vy = 0.0;
                ny = ny.min(SURFACE).max(floor.min(SURFACE));
            }
            self.jump_y = 0.0;
            return if deep(next) { (next, ny) } else { (next, stand(world, next, SURFACE.max(ny), 10.0)) };
        }

        if !dashing {
            // In the air there is little to push against.
            let grip = if self.jump_y > 0.05 { ease * 0.35 } else { ease };
            self.vel += (way * gait.speed * sprint - self.vel) * grip;
        }
        let mut next = self.shift(pos, y, gait, world, dt);
        if gait.swim.is_none() && deep(next) && !deep(pos) {
            next = pos;
            self.vel = Vec2::ZERO;
        }
        let water = gait.swim.is_some() && deep(next);
        let floor = if water { SURFACE } else { stand(world, next, y, 10.0) };
        let grounded = y <= floor + 0.04 && self.jump_vy <= 0.0;
        if grounded && leap {
            self.jump_vy = gait.jump;
            sound.play(if lake_dist(pos.x, pos.y) < 1.0 { Sfx::StepWater } else { Sfx::StepDirt }, Vec3::new(pos.x, y, pos.y));
        } else if grounded {
            self.jump_vy = 0.0;
        } else {
            self.jump_vy -= GRAVITY * dt;
        }
        let mut ny = y + self.jump_vy * dt;
        if let Some(top) = world.ceiling(next, y).filter(|&top| ny > top && self.jump_vy > 0.0) {
            (ny, self.jump_vy) = (top.max(y), 0.0);
        }
        // Down a slope or a flight the feet stay on it.
        let glued = grounded && self.jump_vy <= 0.0 && y - floor < STEP;
        if ny <= floor || glued {
            if self.jump_vy < -4.0 {
                sound.play(if water { Sfx::StepWater } else { Sfx::StepDirt }, Vec3::new(next.x, floor, next.y));
            }
            ny = floor;
            // Who dives in from a jump goes on down for a bit.
            self.jump_vy = if water { (self.jump_vy * 0.5).max(-4.0) } else { self.jump_vy.max(0.0) };
        }
        self.jump_y = (ny - floor).max(0.0);
        (next, ny)
    }

    /// Where the feet get this frame with the walls in between.
    fn shift(&mut self, pos: Vec2, y: f32, gait: Gait, world: &World, dt: f32) -> Vec2 {
        if self.drive.dash_left > 0.0 {
            self.drive.dash_left -= dt;
            self.vel = self.drive.dash;
        }
        let next = world.settle(pos + self.vel * dt, gait.radius, y);
        let next = self.clear_of_vehicles(next, gait.radius);
        let edge = Vec2::splat(ARENA - 2.0);
        next.clamp(-edge, edge)
    }

    /// The captive follows whoever pulls.
    fn pull(&mut self, h: usize, pos: Vec2, y: f32, yaw: f32, gap: f32) {
        if let Some(h) = self.humans.get_mut(h) {
            (h.pos, h.y, h.yaw) = (pos - heading(yaw) * gap, y, yaw);
        }
    }

    fn captive(&self) -> Option<usize> {
        match self.body() {
            Body::Alpha => self.dragging,
            Body::Unit(i) => self.units[i].carrying,
            Body::Host(_) => None,
        }
    }

    fn set_captive(&mut self, h: Option<usize>) {
        match self.body() {
            Body::Alpha => self.dragging = h,
            Body::Unit(i) => self.units[i].carrying = h,
            Body::Host(_) => {}
        }
    }

    /// Next to a tunnel mouth the captive goes to the wall of the nest.
    fn hand_over(&mut self, pos: Vec2, sound: &mut Soundscape) {
        let Some(h) = self.captive() else { return };
        if self.nearest_tunnel(pos).is_some_and(|(_, d)| d < MOUTH) && self.free_wall_slot().is_some() {
            self.set_captive(None);
            self.cocoon_on_wall(h, sound);
        }
    }

    /// The nest: a round floor with the Heart in the middle. Only the Alpha is there.
    fn walk_nest(&mut self, dt: f32, input: &InputState, look: Vec3, sound: &mut Soundscape) {
        let key = |a, b| (input.is_key_down(a) || input.is_key_down(b)) as i32 as f32;
        let fwd = Vec2::new(look.x, look.z).normalize_or(Vec2::Y);
        let ahead = key(KeyCode::KeyW, KeyCode::ArrowUp) - key(KeyCode::KeyS, KeyCode::ArrowDown);
        let aside = key(KeyCode::KeyD, KeyCode::ArrowRight) - key(KeyCode::KeyA, KeyCode::ArrowLeft);
        let way = (fwd * ahead + Vec2::new(-fwd.y, fwd.x) * aside).normalize_or_zero();
        self.vel += (way * 6.5 - self.vel) * (1.0 - (-10.0 * dt).exp());
        let center = Vec2::new(NEST_POS.x, NEST_POS.z);
        let rel = self.nest_pos + self.vel * dt - center;
        self.nest_pos = center + rel.normalize_or(Vec2::Y) * rel.length().clamp(HEART_ROOM, NEST_RADIUS - 2.2);
        if input.is_key_just_pressed(KeyCode::Space) && self.jump_y <= 0.0 {
            self.jump_vy = 5.4;
        }
        self.jump_vy -= GRAVITY * dt;
        self.jump_y = (self.jump_y + self.jump_vy * dt).max(0.0);
        if self.jump_y <= 0.0 {
            self.jump_vy = 0.0;
        }
        self.yaw = if self.view == View::First {
            look.x.atan2(look.z)
        } else if self.vel.length_squared() > 0.12 {
            self.vel.x.atan2(self.vel.y)
        } else {
            self.yaw
        };
        if input.is_key_just_pressed(KeyCode::KeyE) {
            if let Some(act) = self.act() {
                self.perform(act, sound);
            }
        }
    }

    /// What `E` would do now.
    pub fn act(&self) -> Option<Act> {
        let closest = |d: f32, best: &mut f32| (d < *best).then(|| *best = d).is_some();
        if self.layer == Layer::Nest {
            let near = self.humans.iter().position(|h| matches!(h.state, HumanState::Cocooned { .. }) && h.pos.distance(self.nest_pos) < 3.4);
            return Some(near.map_or(Act::LeaveNest, Act::Fate));
        }
        if self.captive().is_some() {
            return Some(Act::Release);
        }
        let body = self.body();
        let at = self.controlled_world_pos();
        let p = Vec2::new(at.x, at.z);
        let grabs = match body {
            Body::Alpha => true,
            Body::Unit(i) => self.units[i].kind == UnitKind::Abductor,
            Body::Host(_) => false,
        };
        let (mut best, mut act) = (3.4, None);
        if grabs && self.nest_built && self.free_wall_slot().is_some() {
            for (i, h) in self.humans.iter().enumerate() {
                if h.state == HumanState::Alive && (h.y - at.y).abs() < 2.4 && closest(h.pos.distance(p), &mut best) {
                    act = Some(Act::Grab(i));
                }
            }
        }
        for c in &self.corpses {
            if c.meat > 0.0 && (c.pos.y - at.y).abs() < 2.4 && closest(Vec2::new(c.pos.x, c.pos.z).distance(p), &mut best) {
                act = Some(Act::Eat(c.id));
            }
        }
        for (i, w) in self.wildlife.iter().enumerate() {
            if w.alive && body != Body::Alpha && w.kind == WildlifeKind::Plant {
                continue;
            }
            if w.alive && closest(w.pos.distance(p), &mut best) {
                act = Some(Act::Devour(i));
            }
        }
        let mouth = body == Body::Alpha && self.nest_built && self.nearest_tunnel(p).is_some_and(|(_, d)| d < MOUTH);
        act.or(mouth.then_some(Act::EnterNest))
    }

    pub(super) fn perform(&mut self, act: Act, sound: &mut Soundscape) {
        match act {
            Act::Release => {
                if let Some(h) = self.captive().and_then(|h| self.humans.get_mut(h)) {
                    h.state = HumanState::Alive;
                }
                self.set_captive(None);
                self.push_notice("RELEASED CAPTIVE");
            }
            Act::Devour(i) => self.devour(i, sound),
            // While the key is held: see `update_avatar_controls`.
            Act::Eat(_) => {}
            Act::Grab(i) => {
                let by = match self.body() {
                    Body::Unit(u) => Some(u),
                    _ => None,
                };
                self.humans[i].state = HumanState::Grabbed(by);
                self.set_captive(Some(i));
                self.raise(3.0);
                self.strike = 1.0;
                sound.play(Sfx::XenoAttack, self.controlled_world_pos());
                self.push_notice("GRABBED ALIVE: DRAG THEM TO A TUNNEL MOUTH");
            }
            Act::EnterNest => {
                self.go_to(Layer::Nest);
                self.push_notice("IN THE NEST: E NEXT TO A PRISONER CHANGES THEIR FATE");
            }
            Act::LeaveNest => self.go_to(Layer::Surface),
            Act::Fate(i) => {
                if let HumanState::Cocooned { mode, timer, .. } = &mut self.humans[i].state {
                    (*mode, *timer) = (mode.next(), 0.0);
                    let label = mode.label();
                    self.notice.clear();
                    let _ = write!(self.notice, "PRISONER: {label}");
                    self.notice_timer = 3.2;
                }
            }
        }
    }

    /// The Alpha goes up or down. Everything about the view starts again, so that it never crosses the ground.
    pub(super) fn go_to(&mut self, layer: Layer) {
        self.take(Body::Alpha);
        self.layer = layer;
        if layer == Layer::Nest {
            // Facing the Heart, with the camera on the side of the wall.
            let to = Vec2::new(NEST_POS.x, NEST_POS.z) - self.nest_pos;
            self.yaw = to.x.atan2(to.y);
            self.fresh_look = true;
        }
        self.rts_focus = match layer {
            Layer::Nest => Vec2::new(NEST_POS.x, NEST_POS.z),
            Layer::Surface => self.pos,
        };
    }

    /// Small animals and plants go whole; a dog or a cow dies first and is eaten later.
    fn devour(&mut self, i: usize, sound: &mut Soundscape) {
        let (kind, at) = (self.wildlife[i].kind, self.wildlife[i].pos);
        self.strike = 1.0;
        sound.play(Sfx::StepWater, Vec3::new(at.x, 0.2, at.y));
        if matches!(kind, WildlifeKind::Dog | WildlifeKind::Cow) {
            self.kill_animal(i);
            self.push_notice("PREY DOWN: HOLD E TO EAT IT");
            return;
        }
        (self.wildlife[i].alive, self.wildlife[i].respawn) = (false, 24.0);
        let gain = kind.biomass();
        match self.body() {
            Body::Alpha => self.hp = (self.hp + gain * 1.2).min(self.max_hp),
            Body::Unit(u) => self.units[u].hp = (self.units[u].hp + gain * 1.2).min(self.units[u].kind.max_hp()),
            Body::Host(_) => {}
        }
        self.swallow(kind);
        self.notice.clear();
        let _ = write!(self.notice, "DEVOURED {} (+{gain:.0} BIOMASS)", kind.label());
        self.notice_timer = 2.6;
    }

    /// Left button: claws, or the gun of a host that still looks healthy.
    fn claw(&mut self, camera: &TacticalCamera, world: &World, sound: &mut Soundscape) {
        if self.drive.cool > 0.0 || self.captive().is_some() {
            return;
        }
        let body = self.body();
        if let Body::Host(i) = body {
            if self.humans[i].role.armed() && matches!(self.humans[i].state, HumanState::Infected { mutated: false, .. }) {
                self.shoot(i, camera, world, sound);
                return;
            }
        }
        let (blow, cool) = match body {
            Body::Alpha => (Blow { reach: 2.7 + 0.3 * self.stage as f32, damage: 26.0 + 14.0 * self.stage as f32, all: false, turns: false }, 0.42),
            Body::Unit(i) => match self.units[i].kind {
                UnitKind::Leaper => (Blow { reach: 2.4, damage: 20.0, all: false, turns: false }, 0.34),
                UnitKind::Abductor => (Blow { reach: 2.9, damage: 24.0, all: false, turns: false }, 0.48),
                UnitKind::Spitter => (Blow { reach: 2.3, damage: 14.0, all: false, turns: false }, 0.55),
                UnitKind::Brute => (Blow { reach: 3.2, damage: 48.0, all: true, turns: false }, 0.85),
            },
            Body::Host(i) => {
                let mutated = matches!(self.humans[i].state, HumanState::Infected { mutated: true, .. });
                (Blow { reach: if mutated { 3.0 } else { 2.2 }, damage: if mutated { 42.0 } else { 18.0 }, all: false, turns: true }, 0.5)
            }
        };
        self.drive.cool = cool;
        let look = camera.fps_forward();
        self.blow(Vec2::new(look.x, look.z).normalize_or(Vec2::Y), blow, sound);
    }

    /// Strikes ahead of the body under control: people, animals and glass.
    fn blow(&mut self, dir: Vec2, blow: Blow, sound: &mut Soundscape) -> usize {
        self.strike = 1.0;
        let from = self.controlled_world_pos();
        let p = Vec2::new(from.x, from.z);
        let ahead = p + dir * blow.reach * 0.6;
        self.knock(Knock::Blow { at: Vec3::new(ahead.x, from.y + 1.0, ahead.y), radius: blow.reach * 0.7 });
        sound.play(Sfx::XenoAttack, from + Vec3::Y * 0.8);
        // From under the water the shore and the boats are within reach too.
        let within = |q: Vec2, y: f32| {
            let d = q - p;
            let far = d.length();
            (far < blow.reach && (far < 1.2 || d.dot(dir) > far * 0.3) && (-2.0..3.2).contains(&(y - from.y))).then_some(far)
        };
        let mut hits = 0;
        let mut done = [false; 128];
        loop {
            let next = self.humans.iter().enumerate()
                .filter(|(i, h)| *i < done.len() && !done[*i] && h.state == HumanState::Alive)
                .filter_map(|(i, h)| within(h.pos, h.y).map(|d| (i, d)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((i, _)) = next else { break };
            done[i] = true;
            hits += 1;
            self.raise(6.0);
            self.startle(p, HEARD, self.body());
            if blow.turns && self.humans[i].hp <= blow.damage {
                self.turn_human(i, false);
            } else if self.hurt_human(i, blow.damage) {
                self.push_notice("PREY DOWN: HOLD E TO EAT IT");
            }
            if !blow.all {
                break;
            }
        }
        if hits == 0 || blow.all {
            let beast = |w: &Wildlife| w.alive && matches!(w.kind, WildlifeKind::Dog | WildlifeKind::Cow) && within(w.pos, from.y).is_some();
            if let Some(i) = self.wildlife.iter().position(beast) {
                self.kill_animal(i);
                hits += 1;
            }
        }
        hits
    }

    /// A shot of an armed host along the view.
    fn shoot(&mut self, i: usize, camera: &TacticalCamera, world: &World, sound: &mut Soundscape) {
        self.drive.cool = if self.humans[i].role == HumanRole::Soldier { 0.16 } else { 0.4 };
        self.strike = 1.0;
        let from = self.controlled_world_pos() + Vec3::Y * 1.45;
        let to = self.aim_point(camera, world, SHOT_RANGE);
        let dir = (to - from).normalize_or(camera.fps_forward());
        let mut reach = world.trace(from, dir, SHOT_RANGE).map_or(SHOT_RANGE, |(t, _)| t);
        let mut hit = None;
        for (k, h) in self.humans.iter().enumerate().filter(|(k, h)| *k != i && h.state == HumanState::Alive) {
            let to = Vec3::new(h.pos.x, h.y + 1.05, h.pos.y) - from;
            let t = to.dot(dir);
            let off = to - dir * t;
            if t > 0.0 && t < reach && off.x.hypot(off.z) < 0.42 && off.y.abs() < 0.95 {
                (reach, hit) = (t, Some(k));
            }
        }
        self.knock(Knock::Shot { from, dir, reach });
        sound.play(match self.humans[i].role {
            HumanRole::Soldier => Sfx::Rifle,
            HumanRole::Flamer => Sfx::Ignition,
            _ => Sfx::Pistol,
        }, from);
        self.raise(2.0);
        self.startle(Vec2::new(from.x, from.z), HEARD * 2.0, Body::Host(i));
        if let Some(k) = hit {
            self.hurt_human(k, 30.0);
        }
    }

    /// What the middle of the screen points at.
    fn aim_point(&self, camera: &TacticalCamera, world: &World, range: f32) -> Vec3 {
        let (eye, dir) = (camera.eye_position(), camera.fps_forward());
        // In third person the camera is behind: what is between it and the body does not count.
        let skip = (self.controlled_world_pos() + Vec3::Y - eye).dot(dir).max(0.0);
        let from = eye + dir * skip;
        let mut t = world.trace(from, dir, range).map_or(range, |(t, _)| t);
        // The relief of the valley, which is gentle: a coarse march is enough.
        for k in 1..=24 {
            let s = range * k as f32 / 24.0;
            let q = from + dir * s;
            if s < t && q.y < amoeba_height(q.x, q.z) {
                t = s;
                break;
            }
        }
        from + dir * t
    }

    /// Right button: what only this body can do.
    fn special(&mut self, camera: &TacticalCamera, world: &World, sound: &mut Soundscape) {
        if self.drive.special > 0.0 || self.captive().is_some() {
            return;
        }
        let look = camera.fps_forward();
        let dir = Vec2::new(look.x, look.z).normalize_or(Vec2::Y);
        // Speed, seconds, jump and seconds of rest of a leap.
        let (speed, time, hop, rest) = match self.body() {
            Body::Alpha => (11.0 + 1.5 * self.stage as f32, 0.34, 3.2, 1.5),
            Body::Unit(i) => match self.units[i].kind {
                UnitKind::Leaper => (16.0, 0.48, 5.0, 1.3),
                UnitKind::Brute => (12.0, 1.5, 0.0, 4.0),
                UnitKind::Spitter => return self.spit(camera, world, sound),
                UnitKind::Abductor => {
                    if let Some(act @ Act::Grab(_)) = self.act() {
                        self.drive.special = 1.0;
                        return self.perform(act, sound);
                    }
                    (13.0, 0.36, 2.4, 1.6)
                }
            },
            Body::Host(i) => {
                if matches!(self.humans[i].state, HumanState::Infected { mutated: false, .. }) {
                    return self.pass_on(i, sound);
                }
                (12.0, 0.32, 3.0, 1.5)
            }
        };
        self.drive.dash = dir * speed;
        self.drive.dash_left = time;
        self.drive.special = rest;
        self.drive.sweep = 0.0;
        self.strike = 1.0;
        // Under water the leap goes where the view points, and out through the surface.
        self.jump_vy = if self.body() == Body::Alpha && self.swimming() || matches!(self.body(), Body::Unit(i) if deep(self.units[i].pos) && self.units[i].y <= SURFACE) {
            self.drive.dash = Vec2::new(look.x, look.z) * speed;
            look.y * speed
        } else {
            hop
        };
        sound.play(Sfx::Dash, self.controlled_world_pos());
    }

    /// What a leap or a charge finds in its way.
    fn sweep(&mut self, pos: Vec2, y: f32, sound: &mut Soundscape) {
        if self.drive.dash_left <= 0.0 {
            return;
        }
        let charge = matches!(self.body(), Body::Unit(i) if self.units[i].kind == UnitKind::Brute);
        let dir = self.drive.dash.normalize_or(Vec2::Y);
        let ahead = pos + dir * 0.9;
        self.knock(Knock::Blow { at: Vec3::new(ahead.x, y + 1.1, ahead.y), radius: if charge { 2.2 } else { 1.4 } });
        let near = self.humans.iter().any(|h| h.state == HumanState::Alive && h.pos.distance(ahead) < 1.7 && (h.y - y).abs() < 2.6);
        if !near || self.drive.sweep > 0.0 {
            return;
        }
        let turns = matches!(self.body(), Body::Host(_));
        let damage = match self.body() {
            Body::Alpha => 34.0 + 14.0 * self.stage as f32,
            Body::Unit(_) => if charge { 70.0 } else { 45.0 },
            Body::Host(_) => 46.0,
        };
        self.blow(dir, Blow { reach: if charge { 3.0 } else { 2.6 }, damage, all: charge, turns }, sound);
        self.drive.sweep = 0.25;
        if !charge {
            self.drive.dash_left = 0.0;
        }
    }

    /// Spores where the view points.
    fn spit(&mut self, camera: &TacticalCamera, world: &World, sound: &mut Soundscape) {
        let mouth = self.controlled_world_pos() + Vec3::Y * 1.2;
        let to = self.aim_point(camera, world, SPIT_RANGE);
        self.drive.special = 1.7;
        self.strike = 1.0;
        let at = Vec2::new(to.x, to.z);
        self.puff_spores(at, 4.5, 6.5);
        self.knock(Knock::Blow { at: to, radius: 1.6 });
        sound.play(Sfx::BeastAttack, mouth);
        self.raise(2.5);
        let hit = self.humans.iter().enumerate().filter(|(_, h)| h.state == HumanState::Alive && h.pos.distance(at) < 2.4)
            .min_by(|a, b| a.1.pos.distance(at).total_cmp(&b.1.pos.distance(at))).map(|(i, _)| i);
        if let Some(i) = hit {
            self.hurt_human(i, 26.0);
        }
    }

    /// A host that looks healthy infects whoever is next to them, without anybody noticing.
    fn pass_on(&mut self, host: usize, sound: &mut Soundscape) {
        let p = self.humans[host].pos;
        let near = self.humans.iter().enumerate().filter(|(_, h)| h.state == HumanState::Alive && h.pos.distance(p) < 2.6)
            .min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p))).map(|(i, _)| i);
        let Some(i) = near else {
            self.push_notice("GET NEXT TO SOMEBODY TO INFECT THEM IN SECRET");
            return;
        };
        self.drive.special = 6.0;
        self.turn_human(i, true);
        sound.play(Sfx::HitFlesh, Vec3::new(p.x, 1.2, p.y));
        self.push_notice("INFECTED IN SECRET: ONE MORE HOST");
    }

    /// A host under control shows what it is.
    fn come_out(&mut self, i: usize) {
        if matches!(self.humans[i].state, HumanState::Infected { mutated: true, .. }) {
            self.push_notice("ALREADY MUTATED: R BACK TO THE ALPHA");
            return;
        }
        self.erupt(i);
        self.strike = 1.0;
        let h = &self.humans[i];
        self.knock(Knock::Blow { at: Vec3::new(h.pos.x, h.y + 1.2, h.pos.y), radius: 3.0 });
    }

    /// The Alpha goes into somebody: first whoever is infected already, then whoever is closest.
    pub(super) fn try_possess_nearby(&mut self, sound: &mut Soundscape) {
        let p = self.pos;
        let near = |ours: bool, reach: f32| {
            self.humans.iter().enumerate()
                .filter(|(_, h)| h.pos.distance(p) < reach && if ours { matches!(h.state, HumanState::Infected { .. }) } else { h.state == HumanState::Alive })
                .min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p))).map(|(i, _)| i)
        };
        // Somebody healthy within reach wins over a host farther away.
        if let Some(i) = near(false, 3.8) {
            self.turn_human(i, true);
            self.take(Body::Host(i));
            sound.play(Sfx::XenoAttack, Vec3::new(p.x, 1.0, p.y));
            self.push_notice("HOST TAKEN: WALK AMONG THEM, F TO MUTATE, R TO LEAVE");
        } else if let Some(i) = near(true, 8.0) {
            self.take(Body::Host(i));
            self.push_notice("HOST TAKEN: F TO MUTATE, R TO LEAVE");
        } else {
            self.push_notice("GET CLOSE TO SOMEBODY TO GO INTO THEM (F)");
        }
    }

    /// The Alpha by itself, while the player commands or is in another body: it obeys its order.
    pub(super) fn update_alpha_alone(&mut self, dt: f32, world: &World, sound: &mut Soundscape) {
        let Some(order) = self.alpha_order.filter(|_| self.layer == Layer::Surface || self.rts) else { return };
        let person = |i: usize| self.humans.get(i).filter(|h| h.state == HumanState::Alive).map(|h| h.pos);
        let goal = match order {
            Order::Move(p) | Order::Dig(p) => Some(p),
            Order::Attack(i) => person(i),
            Order::Capture(i) if self.dragging.is_some() || person(i).is_none() => self.dragging.and_then(|_| self.nearest_tunnel(self.pos)).map(|(t, _)| self.tunnels[t].pos),
            Order::Capture(i) => person(i),
            Order::Eat(id) => self.corpse_at(id).map(|c| Vec2::new(self.corpses[c].pos.x, self.corpses[c].pos.z)),
        };
        let Some(goal) = goal else {
            self.alpha_order = None;
            return;
        };
        let to = goal - self.pos;
        let near = match order {
            Order::Move(_) | Order::Dig(_) => 0.8,
            _ => 1.9,
        };
        if to.length() > near {
            let gait = self.gait_of_alpha();
            let speed = if self.swimming() { gait.swim.unwrap_or(gait.speed) } else { gait.speed };
            let next = world.settle(self.pos + to.normalize() * speed * dt, gait.radius, self.feet);
            self.pos = self.clear_of_vehicles(next, gait.radius);
            self.yaw = to.x.atan2(to.y);
            if deep(self.pos) {
                let floor = amoeba_height(self.pos.x, self.pos.y) + BED_GAP;
                self.feet = (self.feet + 2.0 * dt).clamp(floor.min(SURFACE), SURFACE);
                self.swim_y = self.feet;
            } else {
                self.feet = stand(world, self.pos, self.feet.max(SURFACE), dt);
            }
            if let Some(h) = self.dragging {
                self.pull(h, self.pos, self.feet, self.yaw, 1.1);
            }
            return;
        }
        let i = match order {
            Order::Attack(i) | Order::Capture(i) => i,
            Order::Eat(id) => {
                if !self.eat_corpse(Body::Alpha, id, dt) {
                    self.alpha_order = None;
                }
                return;
            }
            Order::Dig(p) => {
                self.dig_tunnel(p, sound);
                self.alpha_order = None;
                return;
            }
            Order::Move(_) => {
                self.alpha_order = None;
                return;
            }
        };
        if matches!(order, Order::Capture(_)) && self.nest_built && self.free_wall_slot().is_some() {
            if let Some(h) = self.dragging {
                self.dragging = None;
                self.cocoon_on_wall(h, sound);
                self.alpha_order = None;
            } else {
                self.humans[i].state = HumanState::Grabbed(None);
                self.dragging = Some(i);
                self.raise(3.0);
            }
        } else if self.drive_alone <= 0.0 {
            self.drive_alone = 0.6;
            self.raise(4.0);
            sound.play(Sfx::XenoAttack, Vec3::new(self.pos.x, self.feet + 0.8, self.pos.y));
            self.hurt_human(i, 26.0 + 14.0 * self.stage as f32);
        }
        self.drive_alone -= dt;
    }

    fn gait_of_alpha(&self) -> Gait {
        let speed = match self.stage {
            1 => 4.4,
            2 => 6.4,
            _ => 7.6,
        };
        Gait {
            radius: 0.55,
            speed: speed * if self.dragging.is_some() { 0.72 } else { 1.0 },
            jump: if self.dna.frog { 9.6 } else { 5.4 },
            swim: Some(if self.dna.aquatic { 8.4 } else { 6.2 }),
        }
    }
}
