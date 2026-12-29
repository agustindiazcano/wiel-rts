//! A whole game from the lake to the victory with keys and mouse only: whether the food, the biomass and the times
//! of the mission are enough for somebody who plays without any skill.

use super::avatar::deep;
use super::control_tests::Play;
use super::*;
use crate::game::ids::MapId;
use crate::game::models::{set_ground_profile, GroundProfile};

/// Seconds of a frame, and the longest that the game may take.
const DT: f32 = 0.05;
const LIMIT: f32 = 45.0 * 60.0;

/// Somebody who plays: they only press keys and turn the view.
struct Player {
    p: Play,
    phase: Phase,
    /// Bodies of the Alpha that were lost.
    lost: u32,
    was_down: bool,
    next_note: f32,
    log: String,
    /// The way that it found, and until when it is good.
    way: (Vec2, f32),
}

impl Player {
    fn new() -> Self {
        set_ground_profile(GroundProfile::Amoeba);
        let world = World::generate(MapId::Amoeba);
        let mut g = AmoebaGame::default();
        g.start(false);
        let mut p = Play::with(g, world);
        p.dt = DT;
        Self { p, phase: Phase::Origin, lost: 0, was_down: false, next_note: 0.0, log: String::new(), way: (Vec2::ZERO, 0.0) }
    }

    fn over(&self) -> bool {
        self.p.g.outcome != Outcome::Playing || self.p.g.elapsed > LIMIT
    }

    fn note(&mut self, what: &str) {
        let g = &self.p.g;
        let (minute, second) = ((g.elapsed / 60.0) as u32, g.elapsed % 60.0);
        let _ = writeln!(
            self.log,
            "{minute:02}:{second:04.1} {what:<12} biomass {:.0} (all {:.0}) stage {} hp {:.0} alert {:.0} units {} hosts {} wall {} tunnels {} heart {:.0} police {:?} army {:?} lost {}",
            g.biomass, g.total_biomass, g.stage, g.hp, g.alert, g.alive_units(), g.infected_humans(), g.wall_victims(), g.tunnels.len(), g.heart_hp, g.force(false), g.force(true), self.lost,
        );
    }

    /// After each moment: writes down what changed.
    fn watch(&mut self) {
        if self.p.g.phase >= Phase::Lockdown && self.p.g.elapsed > self.next_note {
            self.next_note = self.p.g.elapsed + 15.0;
            let mut at = StackText::<32>::new();
            let _ = write!(at, "at {:.0} {:.0}", self.p.g.pos.x, self.p.g.pos.y);
            self.note(at.as_str());
        }
        if self.p.g.phase != self.phase {
            self.phase = self.p.g.phase;
            let title = self.phase.title();
            self.note(title);
        }
        let regrown = self.p.g.notice.as_str().starts_with("ALPHA BODY LOST") && self.p.g.notice_timer > 3.0;
        if regrown && !self.was_down {
            self.lost += 1;
            self.note("BODY LOST");
        }
        self.was_down = regrown;
    }

    fn tap(&mut self, key: KeyCode) {
        self.p.tap(key);
        self.watch();
    }

    fn look(&mut self, to: Vec2) {
        let d = to - self.p.g.surface_actor_pos();
        self.p.camera.fps_yaw = d.x.atan2(d.y);
        self.p.camera.fps_pitch = -0.28;
    }

    /// One moment on the way to `goal`, around the walls.
    fn go(&mut self, goal: Vec2) {
        let at = self.p.g.body_feet(self.p.g.body()).unwrap_or_default();
        let here = Vec2::new(at.x, at.z);
        let mut way = goal - here;
        if way.length() > 4.0 && !deep(here) {
            if self.p.g.elapsed > self.way.1 {
                let far = Vec3::new(goal.x, amoeba_height(goal.x, goal.y).max(0.0), goal.y);
                self.way = (self.p.nav.steer_to(at, far), self.p.g.elapsed + 0.25);
            }
            if self.way.0 != Vec2::ZERO {
                way = self.way.0;
            }
        }
        self.look(here + way);
        self.p.hold(KeyCode::KeyW, 2);
        self.watch();
    }

    /// Walks until `near` meters. False if it takes too long or the body is badly hurt.
    fn reach(&mut self, goal: Vec2, near: f32, seconds: f32) -> bool {
        let until = self.p.g.elapsed + seconds;
        self.way.1 = 0.0;
        let mut last = (self.p.g.surface_actor_pos(), self.p.g.elapsed);
        while self.p.g.elapsed < until && !self.over() && self.p.g.layer == Layer::Surface {
            let here = self.p.g.surface_actor_pos();
            if here.distance(goal) < near {
                return true;
            }
            if self.hurt() {
                return false;
            }
            self.go(goal);
            if self.p.g.elapsed - last.1 > 1.5 {
                // Stuck against something: a jump to one side.
                if here.distance(last.0) < 1.0 {
                    self.look(here + (goal - here).perp());
                    self.p.input.handle_key(KeyCode::Space, true);
                    self.p.hold(KeyCode::KeyW, 14);
                    self.p.input.handle_key(KeyCode::Space, false);
                }
                last = (self.p.g.surface_actor_pos(), self.p.g.elapsed);
            }
        }
        false
    }

    fn hurt(&self) -> bool {
        self.p.g.nest_built && self.p.g.hp < self.p.g.max_hp * 0.4
    }

    /// Down to the nest until it is whole again.
    fn rest(&mut self) {
        if self.p.g.layer == Layer::Surface {
            self.tap(KeyCode::Tab);
        }
        while self.p.g.hp < self.p.g.max_hp * 0.95 && !self.over() {
            self.p.run(5);
            self.watch();
        }
        if self.p.g.layer == Layer::Nest {
            self.tap(KeyCode::Tab);
        }
    }

    /// The closest small animal or plant.
    fn feed(&mut self) {
        let here = self.p.g.pos;
        let small = |w: &&Wildlife| w.alive && !matches!(w.kind, WildlifeKind::Dog | WildlifeKind::Cow);
        let Some((goal, deep_down)) = self.p.g.wildlife.iter().filter(small).map(|w| (w.pos, w.y)).min_by(|a, b| a.0.distance(here).total_cmp(&b.0.distance(here))) else { return };
        if !self.reach(goal, 3.0, 25.0) {
            return;
        }
        // Down or up to its depth.
        let key = if deep_down < self.p.g.swim_y { KeyCode::ControlLeft } else { KeyCode::Space };
        let until = self.p.g.elapsed + 3.0;
        while self.p.g.swimming() && (self.p.g.swim_y - deep_down).abs() > 1.5 && self.p.g.elapsed < until {
            self.p.hold(key, 2);
            self.watch();
        }
        if matches!(self.p.g.act(), Some(Act::Devour(_))) {
            self.tap(KeyCode::KeyE);
        }
    }

    /// The beast of the farm: dead first, and then eaten.
    fn hunt_beast(&mut self) {
        let here = self.p.g.pos;
        let big = |w: &&Wildlife| w.alive && matches!(w.kind, WildlifeKind::Dog | WildlifeKind::Cow);
        let Some(goal) = self.p.g.wildlife.iter().filter(big).map(|w| w.pos).min_by(|a, b| a.distance(here).total_cmp(&b.distance(here))) else { return };
        if self.reach(goal, 2.8, 40.0) && matches!(self.p.g.act(), Some(Act::Devour(_))) {
            self.tap(KeyCode::KeyE);
            self.eat();
        }
    }

    /// Holds the key over the corpse at hand until nothing is left.
    fn eat(&mut self) {
        let until = self.p.g.elapsed + 9.0;
        while matches!(self.p.g.act(), Some(Act::Eat(_))) && self.p.g.elapsed < until && !self.over() {
            self.p.hold(KeyCode::KeyE, 4);
            self.watch();
        }
    }

    fn closest(&self, wanted: impl Fn(&Human) -> bool) -> Option<(usize, Vec2, f32)> {
        let here = self.p.g.surface_actor_pos();
        let all = self.p.g.humans.iter().enumerate().filter(|(_, h)| h.state == HumanState::Alive && wanted(h));
        all.map(|(i, h)| (i, h.pos, h.pos.distance(here))).min_by(|a, b| a.2.total_cmp(&b.2))
    }

    /// A row of the evolution menu.
    fn buy(&mut self, row: KeyCode) {
        self.tap(KeyCode::KeyB);
        self.tap(row);
        self.tap(KeyCode::KeyB);
    }

    /// Spends what is over `keep` in the mutations and in the best strain that can be raised.
    fn grow(&mut self, keep: f32) {
        let g = &self.p.g;
        let room = g.alive_units() < 12.min(g.swarm_cap());
        let rich = |cost: f32| g.biomass >= cost + keep;
        let row = if !g.dna.chitin && g.dna.insect && rich(COST_CHITIN) {
            KeyCode::Digit8
        } else if !g.dna.fireproof && g.dna.aquatic && rich(COST_FIREPROOF) {
            KeyCode::Digit7
        } else if room && g.dna.beast && rich(COST_BRUTE) {
            KeyCode::Digit5
        } else if room && !g.dna.beast && rich(COST_LEAPER) {
            KeyCode::Digit2
        } else {
            return;
        };
        self.buy(row);
    }

    /// Somebody alive to the wall of the nest.
    fn abduct(&mut self) {
        let Some((_, goal, _)) = self.closest(|h| !h.role.armed()) else { return };
        if self.reach(goal, 2.6, 40.0) && matches!(self.p.g.act(), Some(Act::Grab(_))) {
            self.tap(KeyCode::KeyE);
        }
        if self.p.g.dragging.is_some() {
            let here = self.p.g.pos;
            let Some((t, _)) = self.p.g.nearest_tunnel(here) else { return };
            let mouth = self.p.g.tunnels[t].pos;
            self.reach(mouth, 2.0, 60.0);
        }
    }

    /// Goes into somebody, and out again: one more of ours, in disguise or not.
    fn infect(&mut self, mutate: bool) {
        let Some((_, goal, _)) = self.closest(|h| !h.role.armed()) else { return self.fight() };
        if self.reach(goal, 3.2, 45.0) {
            self.tap(KeyCode::KeyF);
            if mutate && matches!(self.p.g.body(), Body::Host(_)) {
                self.tap(KeyCode::KeyF);
            }
            if self.p.g.body() != Body::Alpha {
                self.tap(KeyCode::KeyR);
            }
        }
    }

    /// The closest one of those that came for us, with claws and with the ability.
    fn fight(&mut self) {
        let sent = self.closest(|h| h.sent).or_else(|| self.closest(|h| h.role.armed()));
        let Some((i, goal, far)) = sent else {
            self.p.run(10);
            return self.watch();
        };
        if far > 30.0 {
            self.reach(goal, 26.0, 20.0);
            return;
        }
        let until = self.p.g.elapsed + 12.0;
        while self.p.g.elapsed < until && !self.over() && !self.hurt() && self.p.g.humans[i].state == HumanState::Alive {
            let there = self.p.g.humans[i].pos;
            let d = there.distance(self.p.g.pos);
            if d < 9.0 && self.p.g.ability().is_some() && self.p.g.ability_cd <= 0.0 && self.p.g.biomass > 12.0 {
                self.tap(KeyCode::KeyQ);
            }
            if d < 3.0 {
                self.look(there);
                self.p.click(winit::event::MouseButton::Left);
                self.watch();
            } else {
                self.go(there);
            }
        }
        if self.p.g.hp < self.p.g.max_hp * 0.8 {
            self.eat();
        }
    }

    fn dig(&mut self, at: Vec2) -> bool {
        let before = self.p.g.tunnels.len();
        if self.reach(at, 2.0, 90.0) {
            self.tap(KeyCode::KeyN);
        }
        self.p.g.tunnels.len() > before
    }

    /// The next thing to do, as the objectives of the screen say.
    fn turn(&mut self) {
        // A body that was lost grows again in the nest: up when it is whole.
        if self.hurt() || self.p.g.layer == Layer::Nest {
            return self.rest();
        }
        let g = &self.p.g;
        let done = g.objectives().map(|o| o.done());
        match g.phase {
            Phase::Origin => self.feed(),
            Phase::Nest if !done[0] => {
                if g.biomass < COST_NEST + COST_TUNNEL {
                    return self.feed();
                }
                let out = (BARN - LAKE).normalize();
                let shore = (0..200).map(|k| LAKE + out * k as f32).find(|p| lake_dist(p.x, p.y) > 1.12).unwrap_or(BARN);
                self.dig(shore);
            }
            Phase::Nest if !done[1] => self.abduct(),
            Phase::Nest if g.biomass < COST_TUNNEL => self.feed(),
            Phase::Nest => drop(self.dig(BARN + Vec2::new(14.0, 14.0))),
            Phase::Contagion if !g.dna.beast => self.hunt_beast(),
            Phase::Contagion if !done[2] => {
                if g.biomass < COST_TUNNEL {
                    return self.feed();
                }
                self.dig(CIVILIANS[0]);
            }
            Phase::Contagion if !done[0] => self.infect(false),
            Phase::Contagion => {
                let rich = g.biomass >= COST_LEAPER;
                if rich { self.buy(KeyCode::Digit2) } else { self.infect(false) }
            }
            Phase::Lockdown => {
                self.grow(10.0);
                let g = &self.p.g;
                if g.turned < 9 {
                    self.infect(true)
                } else if g.alive_units() < 6 {
                    self.feed()
                } else {
                    self.fight()
                }
            }
            Phase::War => {
                self.grow(10.0);
                let near = self.closest(|h| h.sent).is_some_and(|(_, _, d)| d < 40.0);
                if !near && self.p.g.alive_units() < 5 && self.p.g.biomass < COST_BRUTE + 10.0 { self.feed() } else { self.fight() }
            }
        }
        // Nothing to be done by hand: the time goes by.
        self.p.run(1);
        self.watch();
    }
}

/// Up to three games, each one with its own fixed start: a mission that is only just won now and then is lost by
/// a different last decimal. Of twelve starts, this player wins eleven.
#[test]
fn the_mission_can_be_won_from_the_lake_with_keys_and_mouse() {
    let mut logs = String::new();
    for start in 0..3 {
        let mut player = Player::new();
        player.p.run(start);
        while !player.over() {
            player.turn();
        }
        player.note("END");
        println!("{}", player.log);
        let g = &player.p.g;
        if g.outcome == Outcome::Victory {
            assert!(g.elapsed > 180.0, "too easy\n{}", player.log);
            return;
        }
        logs += &player.log;
        logs.push('\n');
    }
    panic!("never won\n{logs}");
}
