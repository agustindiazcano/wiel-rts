//! Stations of the PHYSICS LAB: where they are, their desks of buttons and what each button does.
//! Nothing starts by itself. `models/lab.rs` draws the same desks that are pressed here.

use glam::{Quat, Vec2, Vec3};

use super::{square, Lab, BALL, BALL_MASS, BLAST_REACH, CHAMBER, CRATE_MASS, THROW};
use crate::game::ragdoll::Form;
use crate::game::soldier::{dummy, Outfit};

/// Half side of the lab.
pub const HALF: f32 = 200.0;
/// Where the player comes in, in front of the general desk.
pub const START: Vec2 = Vec2::new(0.0, 57.0);
const HUB_AT: Vec2 = Vec2::new(0.0, 53.0);

/// Something that `-` and `+` change.
pub struct Dial {
    pub name: &'static str,
    pub steps: [f32; 5],
    first: usize,
}

pub struct Station {
    pub name: &'static str,
    /// Middle and half sides of its ground. `CLEAN` takes away what is loose inside.
    pub at: Vec2,
    pub half: Vec2,
    desk: Vec2,
    starts: &'static [&'static str],
    pub dial: Dial,
}

pub const PYRAMIDS: usize = 0;
pub const RAMP: usize = 1;
pub const ORBITS: usize = 2;
pub const RAIN: usize = 3;
pub const CRASH: usize = 4;
pub const CRUSHING: usize = 5;
pub const RAGDOLLS: usize = 6;
pub const GRAB: usize = 7;
pub const ZERO_G: usize = 8;

/// Stairs of RAGDOLLS, from the first step: how many, and how long, tall and wide each one is. They go up towards +X
/// to a landing of `LANDING` meters.
pub const STAIRS: (Vec2, usize, Vec3) = (Vec2::new(129.0, -120.0), 12, Vec3::new(0.5, 0.25, 9.0));
pub const LANDING: f32 = 4.0;
/// What the people of RAGDOLLS wear, in turns.
const CLOTHES: [Outfit; 6] = [Outfit::Marine, Outfit::Worker, Outfit::MarineF, Outfit::Garrison, Outfit::ScientistM, Outfit::Policewoman];

pub const STATIONS: [Station; 9] = [
    Station {
        name: "PYRAMIDS",
        at: Vec2::new(3.5, 20.0),
        half: Vec2::new(12.5, 14.0),
        desk: Vec2::new(4.0, 37.0),
        starts: &["BLAST", "BALL"],
        dial: Dial { name: "POWER", steps: [0.5, 1.0, 2.0, 4.0, 8.0], first: 1 },
    },
    Station {
        name: "RAMP",
        at: Vec2::new(-26.0, 5.0),
        half: Vec2::new(17.0, 12.0),
        desk: Vec2::new(-26.0, 20.0),
        starts: &["BALLS", "CRATES"],
        dial: Dial { name: "ROWS", steps: [1.0, 2.0, 4.0, 8.0, 12.0], first: 0 },
    },
    Station {
        name: "ORBITS",
        at: Vec2::new(CHAMBER.at.x, CHAMBER.at.z),
        half: Vec2::splat(10.0),
        desk: Vec2::new(26.0, 26.0),
        starts: &["LAUNCH"],
        dial: Dial { name: "BALLS", steps: [1.0, 4.0, 12.0, 24.0, 48.0], first: 2 },
    },
    Station {
        name: "RAIN",
        at: Vec2::new(0.0, -120.0),
        half: Vec2::splat(25.0),
        desk: Vec2::new(0.0, -92.0),
        starts: &["BALLS", "CRATES"],
        dial: Dial { name: "AMOUNT", steps: [25.0, 50.0, 100.0, 200.0, 400.0], first: 2 },
    },
    Station {
        name: "CRASH",
        at: Vec2::new(120.0, 0.0),
        half: Vec2::splat(30.0),
        desk: Vec2::new(120.0, 33.0),
        starts: &["BALLS", "CRATES"],
        dial: Dial { name: "SPEED M/S", steps: [5.0, 10.0, 20.0, 30.0, 45.0], first: 2 },
    },
    Station {
        name: "CRUSHING",
        at: Vec2::new(-120.0, 0.0),
        half: Vec2::splat(20.0),
        desk: Vec2::new(-120.0, 23.0),
        starts: &["CRATE", "BALL"],
        dial: Dial { name: "HEIGHT M", steps: [5.0, 10.0, 20.0, 40.0, 60.0], first: 1 },
    },
    Station {
        name: "RAGDOLLS",
        at: Vec2::new(120.0, -120.0),
        half: Vec2::new(22.0, 16.0),
        desk: Vec2::new(120.0, -100.0),
        starts: &["BLAST", "DROP", "STAIRS"],
        dial: Dial { name: "PEOPLE", steps: [6.0, 12.0, 24.0, 48.0, 96.0], first: 1 },
    },
    // Its things are props of the map, which the hands take as on any other (`game/haul.rs`).
    Station {
        name: "GRAB",
        at: Vec2::new(-120.0, -120.0),
        half: Vec2::new(22.0, 16.0),
        desk: Vec2::new(-120.0, -100.0),
        starts: &["TIDY UP"],
        dial: Dial { name: "STRENGTH", steps: [0.5, 1.0, 2.0, 4.0, 8.0], first: 1 },
    },
    Station {
        name: "ZERO-G ARENA",
        at: Vec2::new(60.0, -60.0),
        half: Vec2::splat(14.0),
        desk: Vec2::new(60.0, -43.0),
        starts: &["DRIFT", "ASSIST"],
        dial: Dial { name: "SHIPS", steps: [4.0, 8.0, 16.0, 32.0, 64.0], first: 2 },
    },
];
/// The general desk comes after those of the stations.
pub const HUB: usize = STATIONS.len();
pub const DESKS: usize = HUB + 1;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Start(usize),
    Less,
    More,
    Clean,
    Reset,
    Slow,
    /// Hardly any friction, in the whole lab.
    Ice,
    /// Takes the player to a station.
    Go(usize),
}

/// Sides of a button, and how far it stands out of its desk.
pub const BUTTON: Vec3 = Vec3::new(0.46, 0.17, 0.07);
pub const DESK_WIDTH: f32 = 2.8;
pub const DESK_DEPTH: f32 = 0.24;
const COLUMN: f32 = 0.66;
const ROW: f32 = 0.36;
const LOWEST: f32 = 0.86;

pub fn desk_at(desk: usize) -> Vec2 {
    STATIONS.get(desk).map_or(HUB_AT, |s| s.desk)
}

pub fn desk_name(desk: usize) -> &'static str {
    STATIONS.get(desk).map_or("ALL STATIONS", |s| s.name)
}

fn rows(desk: usize) -> usize {
    if desk == HUB { 1 + HUB.div_ceil(4) } else { 2 }
}

pub fn desk_height(desk: usize) -> f32 {
    LOWEST + (rows(desk) - 1) as f32 * ROW + 0.40
}

/// Action of a button, or `None` past the last one. The starts are always the first ones.
pub fn action(desk: usize, k: usize) -> Option<Action> {
    let after = |k| [Action::Less, Action::More, Action::Clean, Action::Reset].get(k).copied();
    match STATIONS.get(desk) {
        Some(s) if k < s.starts.len() => Some(Action::Start(k)),
        Some(s) => after(k - s.starts.len()),
        None if k < 4 => Some([Action::Clean, Action::Reset, Action::Slow, Action::Ice][k]),
        None => (k - 4 < HUB).then_some(Action::Go(k - 4)),
    }
}

pub fn label(desk: usize, action: Action) -> &'static str {
    match action {
        Action::Start(k) => STATIONS[desk].starts[k],
        Action::Less => "-",
        Action::More => "+",
        Action::Clean if desk == HUB => "CLEAN ALL",
        Action::Reset if desk == HUB => "RESET ALL",
        Action::Clean => "CLEAN",
        Action::Reset => "RESET",
        Action::Slow => "SLOW MOTION",
        Action::Ice => "ICE",
        Action::Go(k) => STATIONS[k].name,
    }
}

/// Middle of the back of a button, on the face of its desk, which looks towards +Z.
pub fn button_at(desk: usize, k: usize) -> Vec3 {
    let first = STATIONS.get(desk).map_or(4, |s| s.starts.len());
    let (row, column, across) = if k < first {
        (0, k, first)
    } else {
        let k = k - first;
        (1 + k / 4, k % 4, 4)
    };
    let at = desk_at(desk);
    let x = (column as f32 - (across - 1) as f32 * 0.5) * COLUMN;
    Vec3::new(at.x + x, LOWEST + (rows(desk) - 1 - row) as f32 * ROW, at.y + DESK_DEPTH * 0.5)
}

pub fn buttons(desk: usize) -> impl Iterator<Item = (Action, Vec3)> {
    (0..).map_while(move |k| Some((action(desk, k)?, button_at(desk, k))))
}

/// The button that a ray meets: distance, desk and action.
pub fn aimed(origin: Vec3, dir: Vec3, range: f32) -> Option<(f32, usize, Action)> {
    if dir.z > -1e-4 {
        return None;
    }
    let mut best = None;
    let mut reach = range;
    for desk in 0..DESKS {
        let face = desk_at(desk).y + DESK_DEPTH * 0.5 + BUTTON.z;
        let t = (face - origin.z) / dir.z;
        if t <= 0.0 || t > reach {
            continue;
        }
        let p = origin + dir * t;
        let hit = buttons(desk).find(|(_, at)| (p.x - at.x).abs() < BUTTON.x * 0.6 && (p.y - at.y).abs() < BUTTON.y * 0.85);
        if let Some((action, _)) = hit {
            reach = t;
            best = Some((t, desk, action));
        }
    }
    best
}

/// What the lab asks of the game.
#[derive(Default)]
pub struct Requests {
    /// An explosion and how many times the usual one it is.
    pub boom: Option<(Vec3, f32)>,
    pub trip: Option<Vec2>,
    /// Everything that was lifted goes back to its place.
    pub tidy: bool,
    pub click: Option<Vec3>,
}

pub struct Desks {
    dials: [usize; HUB],
    pub slow: bool,
    /// The last button pressed, and for how long it stays in.
    pub pressed: Option<(usize, Action, f32)>,
    pub aimed: Option<(usize, Action)>,
    pub requests: Requests,
}

impl Default for Desks {
    fn default() -> Self {
        Self { dials: std::array::from_fn(|k| STATIONS[k].dial.first), slow: false, pressed: None, aimed: None, requests: Requests::default() }
    }
}

impl Desks {
    pub fn dial(&self, station: usize) -> f32 {
        STATIONS[station].dial.steps[self.dials[station]]
    }

    fn turn(&mut self, station: usize, by: isize) {
        self.dials[station] = self.dials[station].saturating_add_signed(by).min(4);
    }
}

pub fn station_named(name: &str) -> Option<usize> {
    if name.eq_ignore_ascii_case("zerog") { return Some(ZERO_G); }
    STATIONS.iter().position(|s| s.name.eq_ignore_ascii_case(name))
}

/// Side of the box that falls in CRUSHING and its weight, over crates of 12 kg.
const WEIGHT: (f32, f32) = (2.0, 400.0);

impl Lab {
    /// Presses a button of a desk. `Go` and the explosions wait in `Desks::requests`.
    pub fn press(&mut self, desk: usize, action: Action) {
        if !self.active || self.wet() {
            return;
        }
        self.desks.pressed = Some((desk, action, 0.18));
        let k = (0..).map_while(|k| self::action(desk, k)).position(|a| a == action);
        self.desks.requests.click = k.map(|k| button_at(desk, k));
        self.desks.requests.tidy |= (desk == GRAB && matches!(action, Action::Start(_) | Action::Clean | Action::Reset)) || (desk == HUB && matches!(action, Action::Clean | Action::Reset));
        match action {
            Action::Start(k) => self.start(desk, k),
            Action::Less => self.desks.turn(desk, -1),
            Action::More => self.desks.turn(desk, 1),
            Action::Slow => self.desks.slow = !self.desks.slow,
            Action::Ice => self.set_ice(!self.ice),
            Action::Go(k) => self.desks.requests.trip = Some(STATIONS[k].desk + Vec2::Y * 2.2),
            Action::Clean if desk == HUB => {
                self.clear_fleet();
                self.solver.clear();
                self.ragdolls.clear();
            }
            Action::Reset if desk == HUB => self.reset_all(),
            Action::Clean => self.clean(desk),
            Action::Reset => {
                self.clean(desk);
                self.set_up(desk);
            }
        }
    }

    /// Every station as new.
    pub(super) fn reset_all(&mut self) {
        self.clear_fleet();
        self.solver.clear();
        self.added = 0;
        if self.ice {
            self.set_ice(false);
        }
        (0..HUB).for_each(|s| self.set_up(s));
    }

    /// Takes away what a station put in the lab, wherever it is, and what is loose on its ground.
    pub fn clean(&mut self, station: usize) {
        if station == ZERO_G { self.clear_fleet(); }
        let s = &STATIONS[station];
        let mark = station as u8 + 1;
        if station == RAGDOLLS {
            self.ragdolls.clear();
        }
        self.solver.remove(|solver, i| {
            let p = solver.pos[i];
            solver.mark_of(i) == mark || (Vec2::new(p.x, p.z) - s.at).abs().cmple(s.half).all()
        });
    }

    /// Bodies of a station.
    pub fn count(&self, station: usize) -> usize {
        if station == ZERO_G { return self.fleet.len(); }
        if station == RAGDOLLS {
            return self.ragdolls.len();
        }
        self.solver.bodies().filter(|&i| self.solver.mark_of(i) == station as u8 + 1).count()
    }

    /// What waits in a station for its button.
    fn set_up(&mut self, station: usize) {
        self.solver.mark = station as u8 + 1;
        match station {
            PYRAMIDS => self.build_pyramids(),
            CRUSHING => {
                let at = STATIONS[CRUSHING].at;
                for layer in 0..3 {
                    for (x, z) in square(3, 1.02) {
                        self.solver.add_crate(Vec3::new(at.x + x, 0.5 + layer as f32, at.y + z), Vec3::splat(0.5), Quat::IDENTITY, CRATE_MASS);
                    }
                }
            }
            RAGDOLLS => self.stand(self.desks.dial(RAGDOLLS) as usize),
            _ => {}
        }
        self.solver.mark = 0;
    }

    fn start(&mut self, station: usize, k: usize) {
        let value = self.desks.dial(station);
        if station == ZERO_G {
            self.clear_fleet();
            self.arena = true;
            self.space_params.bounds_half = 12.0;
            self.set_zero_g_assist(if k == 0 { 0.0 } else { 0.65 });
            self.spawn_zero_g_fleet(Vec3::ZERO, value as usize);
            return;
        }
        let at = STATIONS[station].at;
        self.solver.mark = station as u8 + 1;
        match (station, k) {
            (PYRAMIDS, 0) => self.desks.requests.boom = Some((Vec3::new(0.0, 0.3, 11.5), value)),
            // A ball of iron against the crates
            (PYRAMIDS, _) => {
                self.solver.add_ball(Vec3::new(0.0, 1.8, 31.5), Vec3::new(0.0, 5.0, -34.0), 0.5, 100.0 * value);
            }
            (RAMP, k) => self.load_ramp(value as usize, k == 0, k == 1),
            (ORBITS, _) => (0..value as usize).for_each(|_| self.launch()),
            (RAIN, 0) => {
                self.rain(at, value as usize);
            }
            (RAIN, _) => {
                self.drop_crates(at, value as usize / 5);
            }
            (CRASH, k) => self.crash(at, value, k == 1),
            (CRUSHING, k) => {
                let over = Vec3::new(at.x, 3.0 + value, at.y);
                if k == 0 {
                    self.solver.add_crate(over + Vec3::Y, Vec3::splat(WEIGHT.0 * 0.5), Quat::from_rotation_y(0.4), WEIGHT.1);
                } else {
                    self.solver.add_ball(over, Vec3::ZERO, 0.5, WEIGHT.1);
                }
            }
            (RAGDOLLS, 0) => {
                // Those on the ground make room for others.
                if self.ragdolls.standing() == 0 {
                    self.ragdolls.clear();
                    self.stand(value as usize);
                }
                self.desks.requests.boom = Some((Vec3::new(at.x, 0.3, at.y), 1.0));
            }
            (RAGDOLLS, 1) => {
                for k in 0..value as usize {
                    let p = Vec2::from_angle(k as f32 * 2.399_963) * (k as f32).sqrt() * 0.9;
                    self.person(Vec3::new(at.x + p.x, 6.0 + k as f32 * 0.25, at.y + p.y), k as f32, Some(Vec3::new(p.y, 0.0, -p.x) * 0.4));
                }
            }
            (RAGDOLLS, _) => {
                let (first, n, step) = STAIRS;
                for k in 0..(value as usize).min(24) {
                    let z = ((k % 6) as f32 - 2.5) * 1.3;
                    let from = Vec3::new(first.x + n as f32 * step.x + 0.4 + (k / 6) as f32 * 0.9, n as f32 * step.y, first.y + z);
                    self.person(from, -std::f32::consts::FRAC_PI_2, Some(Vec3::new(-4.0 - (k % 3) as f32 * 0.7, 1.0, 0.0)));
                }
            }
            _ => {}
        }
        self.solver.mark = 0;
    }

    /// `n` people standing around the middle of RAGDOLLS, looking at it.
    pub(super) fn stand(&mut self, n: usize) {
        let at = STATIONS[RAGDOLLS].at;
        for k in 0..n {
            let p = Vec2::from_angle(k as f32 * 2.399_963) * (1.4 + (k as f32).sqrt() * 0.75);
            self.person(Vec3::new(at.x + p.x, 0.0, at.y + p.y), (-p.x).atan2(-p.y), None);
        }
    }

    /// Somebody who stands still, or falls with a speed. The one that does not fit is left out.
    fn person(&mut self, at: Vec3, yaw: f32, push: Option<Vec3>) {
        let outfit = CLOTHES[self.ragdolls.len() % CLOTHES.len()];
        self.ragdolls.add(Form::soldier(dummy(at, yaw, self.frames.of(outfit)), outfit, [1.0; 4]), push);
    }

    /// Two clouds, one against the other.
    fn crash(&mut self, at: Vec2, speed: f32, crates: bool) {
        for side in [-1.0f32, 1.0] {
            let vel = Vec3::X * (-side * speed);
            let from = Vec3::new(at.x + side * 14.0, 0.0, at.y);
            if crates {
                for layer in 0..3 {
                    for (x, z) in square(3, 1.3) {
                        let p = from + Vec3::new(x, 1.2 + layer as f32 * 1.3, z);
                        if let Some(i) = self.solver.add_crate(p, Vec3::splat(0.5), Quat::IDENTITY, CRATE_MASS) {
                            self.solver.shove(i, vel * CRATE_MASS, p);
                        }
                    }
                }
            } else {
                for layer in 0..6 {
                    for (x, z) in square(5, 1.0) {
                        self.solver.add_ball(from + Vec3::new(x, 1.0 + layer as f32, z), vel, BALL, BALL_MASS);
                    }
                }
            }
        }
    }

    /// Explosion of a button: `power` times the usual one.
    pub fn set_blast_scale(&mut self, power: f32) {
        self.blast_scale = power;
    }

    pub fn blast(&mut self, at: Vec3) {
        if self.active {
            let usual = self.solver.params.blast_power;
            self.solver.params.blast_power = usual * self.blast_scale;
            self.solver.blast(at, BLAST_REACH);
            self.solver.params.blast_power = usual;
            self.ragdolls.blast(at, BLAST_REACH, THROW * self.blast_scale);
        }
    }

    /// Whether a point is on the flat ground, away from the ramp.
    #[cfg(test)]
    fn is_flat(p: Vec2) -> bool {
        super::height(p.x, p.y) == 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::lab::STEP;
    use crate::game::lab::tests::{backends, lab};
    use crate::game::world::World;

    #[test]
    fn arena_stays_bounded_and_resets_from_the_hub() {
        let mut lab = lab(*backends().last().unwrap());
        lab.press(ZERO_G, Action::More);
        lab.press(ZERO_G, Action::Start(0));
        assert_eq!(lab.count(ZERO_G), 32);
        assert_eq!(lab.space_params.assist, 0.0);
        for _ in 0..240 { lab.update(STEP * 1.001, None); }
        for i in 0..lab.fleet.len() {
            assert!(lab.fleet.pos(i).abs().max_element() <= 12.0);
        }
        lab.press(ZERO_G, Action::Start(1));
        assert!(lab.space_params.assist > 0.0);
        assert_eq!(lab.count(ZERO_G), 32);
        lab.press(HUB, Action::Reset);
        assert_eq!(lab.count(ZERO_G), 0);
    }

    #[test]
    fn stations_and_desks_keep_out_of_each_other() {
        for (k, a) in STATIONS.iter().enumerate() {
            assert!((a.at.abs() + a.half).max_element() < HALF - 2.0, "{}", a.name);
            assert!(a.name.len() * 6 < 90 && Lab::is_flat(a.desk), "{}", a.name);
            for b in &STATIONS[k + 1..] {
                assert!((a.at - b.at).abs().cmpge(a.half + b.half).any(), "{} over {}", a.name, b.name);
            }
            for desk in 0..DESKS {
                assert!((desk_at(desk) - a.at).abs().cmpgt(a.half).any(), "a desk inside {}", a.name);
            }
        }
    }

    /// From where somebody stands in front of a desk, every button can be aimed at and nothing hides it.
    #[test]
    fn every_button_is_at_hand() {
        for desk in 0..DESKS {
            let at = desk_at(desk);
            let eye = Vec3::new(at.x, 1.6, at.y + 1.6);
            for (action, button) in buttons(desk) {
                let dir = (button - eye).normalize();
                let (t, d, a) = aimed(eye, dir, 3.0).expect("out of reach");
                assert!((d, a) == (desk, action) && t < 3.0, "{desk} {action:?}: {d} {a:?}");
                assert!(aimed(eye, -dir, 3.0).is_none());
                assert!((button.x - at.x).abs() + BUTTON.x * 0.5 < DESK_WIDTH * 0.5 && button.y < desk_height(desk));
            }
        }
    }

    /// Bullets and `E` do the same, and the desk itself does not stop the bullet first.
    #[test]
    fn a_bullet_presses_a_button() {
        let mut lab = lab(*backends().last().unwrap());
        let world = World::generate(MapId::PhysicsLab);
        let button = button_at(RAMP, 0);
        let eye = button + Vec3::new(1.0, 0.8, 12.0);
        let dir = (button - eye).normalize();
        let (wall, _) = world.trace(eye, dir, 50.0).expect("the desk is solid");
        let before = lab.census().0;
        assert!(lab.shoot(eye, dir, wall, 20.0).is_some());
        assert_eq!(lab.census().0, before + 6);
    }

    /// START, CLEAN and RESET a hundred times leave nothing behind, and nobody else notices.
    #[test]
    fn stations_leave_nothing_behind() {
        for &backend in backends() {
            for station in 0..HUB {
                let mut lab = lab(backend);
                let (new, boxes) = (lab.census(), lab.solver.scene.boxes.len());
                let own = lab.count(station);
                let others = |l: &Lab| -> Vec<Vec3> { l.solver.bodies().filter(|&i| l.solver.mark_of(i) != station as u8 + 1).map(|i| l.solver.pose(i, 1.0).0).collect() };
                (0..60).for_each(|_| lab.update(STEP * 1.0001, None));
                let before = others(&lab);
                for round in 0..100 {
                    lab.press(station, Action::Start(round % STATIONS[station].starts.len()));
                    (0..2).for_each(|_| lab.update(STEP * 1.0001, None));
                    lab.press(station, Action::Clean);
                    assert_eq!((lab.count(station), lab.census().0), (0, new.0 - own), "{}", STATIONS[station].name);
                    lab.press(station, Action::Reset);
                    assert_eq!((lab.census().0, lab.census().2), (new.0, new.2), "{}", STATIONS[station].name);
                }
                assert_eq!(lab.solver.scene.boxes.len(), boxes);
                for (a, b) in before.iter().zip(others(&lab)) {
                    assert!(a.distance(b) < 0.03, "{backend:?} {}: {a} went to {b}", STATIONS[station].name);
                }
            }
        }
    }

    /// Each button puts in motion what it says, and everything stays inside the lab.
    #[test]
    fn every_start_does_something() {
        for &backend in backends() {
            for station in 0..HUB {
                for k in 0..STATIONS[station].starts.len() {
                    let mut lab = lab(backend);
                    (0..30).for_each(|_| lab.update(STEP * 1.0001, None));
                    let n = lab.census().0;
                    lab.press(station, Action::Start(k));
                    let boom = lab.desks.requests.boom.take();
                    assert!(lab.census().0 > n || boom.is_some() || lab.desks.requests.tidy, "{} {k}", STATIONS[station].name);
                    if let Some((at, power)) = boom {
                        lab.set_blast_scale(power);
                        lab.blast(at);
                    }
                    (0..180).for_each(|_| lab.update(STEP * 1.0001, None));
                    assert!(lab.ragdolls.heads().all(|p| p.is_finite() && p.abs().max_element() < HALF && p.y > 0.0));
                    assert!(lab.solver.pos.iter().all(|p| p.is_finite() && p.abs().max_element() < HALF && p.y > -0.2), "{backend:?} {} {k}", STATIONS[station].name);
                }
            }
        }
    }
}
