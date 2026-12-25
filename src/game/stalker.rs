//! The stalker: one creature that hunts by its senses alone, and the director that decides when it
//! presses and when it leaves. The director knows where the player is and never says it: the creature
//! only gets a place to search, some way off. What it finds, it finds with its own eyes and ears.

use glam::Vec2;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use wiel_engine::font::draw_text_centered;
use wiel_engine::renderer::Renderer;

use super::nav::Nav;
use super::sound::bank::Sfx;
use super::world::World;
use super::zombie::Stalk;
use super::Game;

/// How far from the player it waits, and from where it counts as lost.
const REST: (f32, f32) = (48.0, 66.0);
const STRAY: f32 = 120.0;
/// Radius of the area it is sent to search: at first, and after `CLOSING` seconds without finding anybody.
const WIDE: f32 = 30.0;
const TIGHT: f32 = 13.0;
const CLOSING: f32 = 100.0;
/// The closest that a place to search is to the player, as a share of that radius.
const NEVER_ON: f32 = 0.40;
/// Menace per second: with the creature on top of the player, while it chases, and with it far away.
const PRESS: f32 = 0.045;
const CHASE: f32 = 0.035;
const RELIEF: f32 = 0.030;
const FELT: f32 = 24.0;
/// It comes back once the menace is below this.
const CALM: f32 = 0.25;
/// Seconds that it stays away: after a peak, and the first time that fire drives it off.
const PAUSE: f32 = 14.0;
const FEAR: f32 = 26.0;
/// What is left of that fear each time, and the least.
const HARDENS: f32 = 0.62;
const LEAST_FEAR: f32 = 5.0;
/// Share of its health that a fight costs before it breaks off.
const PAIN: f32 = 0.35;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Far from the player, healing.
    Away,
    /// Searches the area that the director gives it, or follows its senses.
    Prowl,
    /// On its way out; it hunts nobody.
    Leave,
}

/// What the director sees of the creature.
#[derive(Copy, Clone, Debug)]
pub struct Beast {
    pub at: Vec2,
    pub aware: f32,
    /// Share of its health.
    pub health: f32,
    /// It was burnt in this update.
    pub burnt: bool,
}

#[derive(Debug)]
pub struct Director {
    pub phase: Phase,
    /// Pressure on the player, from 0 to 1.
    pub menace: f32,
    pub goal: Vec2,
    /// Seconds in this phase, until it may come back, and at the current goal.
    time: f32,
    pause: f32,
    spent: f32,
    /// Seconds since it last found somebody.
    cold: f32,
    /// Seconds that the next fire keeps it away.
    pub fear: f32,
    /// Health when the fight began.
    fresh: f32,
    pub dead: bool,
    voice: f32,
    rng: StdRng,
}

impl Default for Director {
    fn default() -> Self {
        Self { phase: Phase::Away, menace: 0.0, goal: Vec2::ZERO, time: 0.0, pause: 6.0, spent: 0.0, cold: 0.0, fear: FEAR, fresh: 1.0, dead: false, voice: 5.0, rng: StdRng::seed_from_u64(0xA11E) }
    }
}

impl Director {
    /// Free ground between `lo` and `hi` meters from `p`.
    fn place(&mut self, p: Vec2, lo: f32, hi: f32, world: &World, nav: &Nav) -> Option<Vec2> {
        let limit = world.arena_half_size - 4.0;
        (0..24).find_map(|_| {
            let r = (lo * lo + (hi * hi - lo * lo) * self.rng.gen::<f32>()).sqrt();
            let q = p + Vec2::from_angle(self.rng.gen_range(0.0..std::f32::consts::TAU)) * r;
            // A big map moves with the player; there the city says where one can walk.
            let inside = world.wide() || world.city.is_some() || q.abs().max_element() < limit;
            (inside && !nav.is_blocked(q) && world.walkable(q) && world.resolve_circle(q, 0.7).distance_squared(q) < 1e-3).then_some(q)
        })
    }

    pub fn lair(&mut self, player: Vec2, world: &World, nav: &Nav) -> Option<Vec2> {
        // Small maps do not have that much room.
        [1.0, 0.75, 0.5].into_iter().find_map(|k| self.place(player, REST.0 * k, REST.1 * k, world, nav))
    }

    fn enter(&mut self, phase: Phase) {
        (self.phase, self.time, self.spent) = (phase, 0.0, f32::INFINITY);
    }

    fn leave(&mut self, pause: f32) {
        self.enter(Phase::Leave);
        self.pause = pause;
    }

    /// Radius of the area to search: it closes in while nobody is found.
    fn area(&self) -> f32 {
        WIDE + (TIGHT - WIDE) * (self.cold / CLOSING).min(1.0)
    }

    pub fn update(&mut self, dt: f32, player: Vec2, beast: &Beast, world: &World, nav: &Nav) -> Stalk {
        self.time += dt;
        self.spent += dt;
        let d = beast.at.distance(player);
        let chasing = beast.aware >= 1.0;
        let felt = (1.0 - d / FELT).max(0.0);
        let push = if self.phase == Phase::Prowl { felt * PRESS + if chasing { CHASE } else { 0.0 } } else { 0.0 };
        self.menace = (self.menace + if push > 0.0 { push } else { -RELIEF } * dt).clamp(0.0, 1.0);
        self.cold = if chasing { 0.0 } else { self.cold + dt };

        if beast.burnt && self.phase != Phase::Leave {
            // Each time it takes the fire a little better.
            let fear = self.fear;
            self.leave(fear);
            self.fear = (fear * HARDENS).max(LEAST_FEAR);
        }
        match self.phase {
            Phase::Prowl => {
                if beast.health < self.fresh - PAIN {
                    self.leave(PAUSE);
                } else if self.menace >= 1.0 && !chasing {
                    // The player has had enough; but it never lets go of somebody it sees.
                    self.leave(PAUSE);
                } else if self.spent > 15.0 || beast.at.distance(self.goal) < 2.0 && self.spent > 5.0 {
                    let r = self.area();
                    if let Some(goal) = self.place(player, r * NEVER_ON, r, world, nav) {
                        (self.goal, self.spent) = (goal, 0.0);
                    }
                }
            }
            Phase::Leave => {
                if self.spent > 20.0 {
                    if let Some(goal) = self.lair(player, world, nav) {
                        (self.goal, self.spent) = (goal, 0.0);
                    }
                }
                if beast.at.distance(self.goal) < 3.0 || self.time > 30.0 {
                    self.enter(Phase::Away);
                }
            }
            Phase::Away => {
                if self.time > self.pause && self.menace <= CALM {
                    self.enter(Phase::Prowl);
                    (self.cold, self.fresh) = (0.0, beast.health);
                    // Its first place to look at; the loop above gives the next ones.
                    let r = self.area();
                    if let Some(goal) = self.place(player, r * NEVER_ON, r, world, nav) {
                        (self.goal, self.spent) = (goal, 0.0);
                    }
                }
            }
        }
        Stalk { goal: if self.phase == Phase::Away { beast.at } else { self.goal }, blind: self.phase == Phase::Leave, heal: self.phase == Phase::Away }
    }
}

impl Game {
    /// The stalker goes where the player fights on foot, and nowhere else.
    fn stalker_fits(&self) -> bool {
        self.menu.threat.stalker && !self.lab.active && !self.editor.active && !self.cinematic_active() && !self.dday.on && !super::voyage::in_space(self.player.world_pos())
    }

    /// Before the hostiles move: what the creature is told.
    pub(super) fn direct_stalker(&mut self, dt: f32) {
        let i = self.zombies.hunter();
        if !self.stalker_fits() {
            if i.is_some() {
                self.zombies.dismiss_hunter();
                self.stalker = Director::default();
            }
            return;
        }
        if self.stalker.dead || !self.player.alive {
            return;
        }
        let player = self.player.position;
        let Some(i) = i else {
            if self.zombies.hunter_fell() {
                self.stalker.dead = true;
            } else if let Some(at) = self.stalker.lair(player, &self.world, &self.nav) {
                self.zombies.release_hunter(at, player);
            }
            return;
        };
        let beast = Beast { at: self.zombies.position(i), aware: self.zombies.watch(i).0, health: self.zombies.health(i), burnt: std::mem::take(&mut self.zombies.scorched) };
        if beast.at.distance(player) > STRAY {
            // The player left by vehicle: it is somewhere around there too, out of sight.
            if let Some(at) = self.stalker.lair(player, &self.world, &self.nav) {
                self.zombies.move_hunter(at);
            }
            return;
        }
        self.zombies.stalk = self.stalker.update(dt, player, &beast, &self.world, &self.nav);
        self.stalker.voice -= dt;
        if self.stalker.voice <= 0.0 && self.stalker.phase == Phase::Prowl {
            self.stalker.voice = self.stalker.rng.gen_range(5.0..11.0);
            self.sound.play(Sfx::XenoIdle, self.zombies.feet(i));
        }
    }

    pub(super) fn render_stalker_hud(&self, renderer: &mut Renderer) {
        let hunted = self.zombies.hunter().is_some_and(|i| self.zombies.watch(i).0 >= 1.0);
        if hunted && self.player.alive {
            let aspect = (self.screen_w / self.screen_h).max(0.5);
            draw_text_centered(renderer, "THE STALKER HUNTS", 0.5, 0.785, 0.0130 / aspect, 0.0175, [1.0, 0.25, 0.18, 0.95]);
        }
    }

    pub fn report_stalker(&self) {
        let d = &self.stalker;
        match self.zombies.hunter() {
            Some(i) => println!(
                "[console] stalker {:?} menace={:.2} aware={:.2} hp={:.2} distance={:.1} goal_to_player={:.1} fear={:.0}s",
                d.phase, d.menace, self.zombies.watch(i).0, self.zombies.health(i), self.zombies.position(i).distance(self.player.position), d.goal.distance(self.player.position), d.fear
            ),
            None => println!("[console] stalker {}", if d.dead { "dead" } else if self.menu.threat.stalker { "not here yet" } else { "off" }),
        }
    }
}

#[cfg(test)]
#[path = "stalker/tests.rs"]
mod tests;
