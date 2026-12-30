//! Fixed scenes that measure how the squad uses cover: how long it is protected, how far it walks and why, what
//! makes it leave a place, and who falls. `drill` in the console; the numbers are in docs/TACTICS.md.

use glam::{Vec2, Vec3};

use super::allies::{Ally, Role, Vital};
use super::cover;
use super::ids::MapId;
use super::squad::Goal;
use super::Game;

/// Where a fight takes place.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Scene {
    Street,
    Cars,
    House,
    Field,
}

/// What the player does meanwhile.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Lead {
    /// Stays in one place.
    Still,
    /// Goes 9 m to a side and comes back, with stops.
    Moves,
    /// Tells everybody to hold after six seconds.
    Holds,
}

impl Scene {
    pub const ALL: [Self; 4] = [Self::Street, Self::Cars, Self::House, Self::Field];

    /// Map, place of the player and middle of the line of riflemen.
    fn place(self) -> (MapId, Vec2, Vec2) {
        match self {
            Self::Street => (MapId::Town, Vec2::new(0.0, 12.0), Vec2::new(0.0, -20.0)),
            Self::Cars => (MapId::Town, Vec2::new(-13.0, 38.0), Vec2::new(-13.0, 6.0)),
            // The ground floor of the block of flats
            Self::House => (MapId::Town, Vec2::new(-22.0, -20.0), Vec2::new(-22.0, 10.0)),
            Self::Field => (MapId::Desert, Vec2::new(-64.0, 64.0), Vec2::new(-64.0, 96.0)),
        }
    }
}

impl Lead {
    pub const ALL: [Self; 3] = [Self::Still, Self::Moves, Self::Holds];
}

/// What moves a soldier.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// To its place around the player.
    Follow,
    /// To a cover closer to the enemy, without an order.
    Advance,
    /// To its first cover, or to another one.
    Dash,
    /// Between hiding and shooting.
    Peek,
    /// Away from a grenade or from something that bites.
    Evade,
    /// Orders, rescues and the rest.
    Other,
}

/// What made a soldier leave its cover.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Left {
    /// The order to hold.
    Hold,
    /// The player got away from it.
    Far,
    /// Nobody was shooting for a while.
    Calm,
    Advance,
    Evade,
    /// Its open side, a run that took too long, or a wound.
    Other,
}

const RIFLES: usize = 8;
const SQUAD: [Role; 5] = [Role::Rifleman, Role::Gunner, Role::Rifleman, Role::Smg, Role::Rifleman];

/// Totals of a scene.
#[derive(Copy, Clone, Debug, Default)]
pub struct Tally {
    /// Seconds of all the soldiers on their feet with riflemen around, and those protected from the closest one.
    pub time: f32,
    pub covered: f32,
    /// Seconds behind cover of their own choice.
    pub posted: f32,
    /// Seconds with somebody to shoot at.
    pub sees: f32,
    pub meters: [f32; 6],
    pub left: [u32; 6],
    pub downs: u32,
    pub hurt: f32,
    pub kills: u32,
}

impl Tally {
    /// Meters that nobody asked for and that protect from nothing.
    pub fn idle_meters(&self) -> f32 {
        self.meters[Why::Follow as usize] + self.meters[Why::Advance as usize]
    }

    #[cfg(test)]
    fn add(&mut self, o: &Self) {
        self.time += o.time;
        self.covered += o.covered;
        self.posted += o.posted;
        self.sees += o.sees;
        self.meters.iter_mut().zip(o.meters).for_each(|(a, b)| *a += b);
        self.left.iter_mut().zip(o.left).for_each(|(a, b)| *a += b);
        self.downs += o.downs;
        self.hurt += o.hurt;
        self.kills += o.kills;
    }
}

/// What a soldier was doing in the frame before.
#[derive(Copy, Clone, Debug, Default)]
struct Was {
    pos: Vec2,
    spot: Option<Vec2>,
    hp: f32,
    up: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct Drill {
    pub on: bool,
    scene: Scene,
    lead: Lead,
    clock: f32,
    /// Seconds until another rifleman takes the place of whoever fell.
    refill: f32,
    kills: u32,
    was: [Was; SQUAD.len()],
    pub tally: Tally,
}

impl Default for Drill {
    fn default() -> Self {
        Self { on: false, scene: Scene::Street, lead: Lead::Still, clock: 0.0, refill: 0.0, kills: 0, was: Default::default(), tally: Tally::default() }
    }
}

fn why(a: &Ally) -> Why {
    if a.errand.is_some() || a.order_pos.is_some() && a.brain.go.is_none() {
        return Why::Other;
    }
    match a.brain.goal {
        Goal::Escort => Why::Follow,
        Goal::Advance => Why::Advance,
        Goal::Dash => Why::Dash,
        Goal::Cover => Why::Peek,
        Goal::Evade => Why::Evade,
        _ => Why::Other,
    }
}

impl Game {
    /// Opens `scene` with five soldiers against eight riflemen that are replaced as they fall.
    pub fn start_drill(&mut self, scene: Scene, lead: Lead) {
        let (map, at, foes) = scene.place();
        self.switch_map(map);
        self.skip_cinematic();
        self.zombies.reset();
        (self.zombies.to_spawn, self.zombies.hold) = (0, true);
        self.allies.reset();
        self.player.position = self.world.resolve_circle(at, 0.5);
        for role in SQUAD {
            self.allies.spawn_near(role, self.player.position, &self.world);
        }
        let mut was = [Was::default(); SQUAD.len()];
        for (w, a) in was.iter_mut().zip(&self.allies.allies) {
            *w = Was { pos: a.pos, spot: None, hp: a.hp, up: true };
        }
        for k in 0..RIFLES {
            self.add_drill_rifle(foes, at, k);
        }
        self.drill = Drill { on: true, scene, lead, kills: self.zombies.kills, was, ..Drill::default() };
    }

    fn add_drill_rifle(&mut self, foes: Vec2, at: Vec2, k: usize) {
        let p = foes + Vec2::X * (k as f32 - (RIFLES as f32 - 1.0) * 0.5) * 3.0;
        self.zombies.add_soldier(self.world.resolve_circle(p, 0.5), at);
    }

    /// Moves the player and the riflemen of the scene, and measures the squad. Once per frame, after everybody moved.
    pub(super) fn run_drill(&mut self, dt: f32) {
        if !self.drill.on || dt <= 0.0 {
            return;
        }
        let mut d = self.drill;
        let (_, at, foes) = d.scene.place();
        let before = d.clock;
        d.clock += dt;
        match d.lead {
            Lead::Still => {}
            Lead::Moves => {
                // Three seconds still, two running to the other end, and again
                let (turn, t) = ((d.clock / 5.0) as u32, d.clock % 5.0);
                let go = ((t - 3.0) / 2.0).clamp(0.0, 1.0);
                let share = if turn % 2 == 0 { go } else { 1.0 - go };
                self.player.position = self.world.resolve_circle(at + Vec2::X * 9.0 * share, 0.5);
            }
            Lead::Holds => {
                if before < 6.0 && d.clock >= 6.0 {
                    self.allies.select_all();
                    self.allies.command_hold_selected();
                    self.allies.deselect_all();
                }
            }
        }
        if (self.zombies.alive_count() as usize) < RIFLES {
            d.refill += dt;
            if d.refill > 2.0 {
                d.refill = 0.0;
                self.add_drill_rifle(foes, at, (d.clock * 7.0) as usize % RIFLES);
            }
        }
        d.tally.kills = self.zombies.kills - d.kills;

        let (calm, reach) = (self.allies.squad.calm, self.allies.squad.reach);
        for (a, was) in self.allies.allies.iter().zip(&mut d.was) {
            let up = a.vital == Vital::Up;
            d.tally.downs += u32::from(was.up && !up);
            d.tally.hurt += (was.hp - a.hp).max(0.0);
            let spot = a.brain.spot.map(|s| s.at);
            if let Some(old) = was.spot.filter(|_| up && spot != was.spot) {
                let reason = if a.brain.hold {
                    Left::Hold
                } else if a.brain.goal == Goal::Evade {
                    Left::Evade
                } else if a.brain.goal == Goal::Advance {
                    Left::Advance
                } else if calm > 4.0 {
                    Left::Calm
                } else if old.distance(a.order_pos.unwrap_or(self.player.position)) > if a.brain.post.is_some() { reach } else { 10.0 } {
                    Left::Far
                } else {
                    Left::Other
                };
                d.tally.left[reason as usize] += 1;
            }
            let step = a.pos.distance(was.pos);
            if up && a.ready() {
                // Less than a hand per second is swaying.
                if step > 0.1 * dt && step < 0.5 {
                    d.tally.meters[why(a) as usize] += step;
                }
                if let Some(foe) = self.zombies.find_nearest_alive(a.pos, 70.0) {
                    let eye = self.zombies.feet(foe) + Vec3::Y * 1.45;
                    let (feet, tall) = (a.feet(), cover::body_height(a.crouch, a.prone));
                    let hid = !self.world.in_sight(eye, feet + Vec3::Y * tall * 0.7) || cover::shelter(&self.world, eye, feet, tall) >= 0.5;
                    d.tally.time += dt;
                    d.tally.covered += if hid { dt } else { 0.0 };
                    d.tally.posted += if a.brain.goal == Goal::Cover { dt } else { 0.0 };
                    d.tally.sees += if a.brain.target.is_some() { dt } else { 0.0 };
                }
            }
            *was = Was { pos: a.pos, spot, hp: a.hp, up };
        }
        self.drill = d;
    }

    pub fn report_drill(&self) {
        let (d, t) = (&self.drill, &self.drill.tally);
        println!(
            "[console] drill {:?} {:?} {:.0}s covered={:.0}% posted={:.0}% sees={:.0}% idle_m={:.0} meters={:.0?} left={:?} downs={} hurt={:.0} kills={}",
            d.scene, d.lead, d.clock, 100.0 * t.covered / t.time.max(0.01), 100.0 * t.posted / t.time.max(0.01), 100.0 * t.sees / t.time.max(0.01), t.idle_meters(), t.meters, t.left, t.downs, t.hurt, t.kills
        );
    }

    /// `drill street|cars|house|field [still|moves|holds]`, `drill info` and `drill off`.
    pub fn drill_command(&mut self, what: &str, lead: &str) {
        let named = |v: &dyn std::fmt::Debug, s: &str| format!("{v:?}").eq_ignore_ascii_case(s);
        match (what, Scene::ALL.into_iter().find(|s| named(s, what))) {
            ("off", _) => self.drill.on = false,
            (_, Some(s)) => self.start_drill(s, Lead::ALL.into_iter().find(|l| named(l, lead)).unwrap_or(Lead::Still)),
            _ => {}
        }
        self.report_drill();
    }
}

/// Things that give cover up to `radius` from `p`, for the choice of the scenes.
#[cfg(test)]
fn covers(game: &Game, p: Vec2, radius: f32) -> usize {
    let mut n = 0;
    game.world.shields(p, radius, |c| {
        let mid = Vec2::new(c.min.x + c.max.x, c.min.z + c.max.z) * 0.5;
        n += usize::from(c.max.y - super::models::terrain_height(mid.x, mid.y) > 0.55);
    });
    n
}

#[cfg(test)]
mod tests;
