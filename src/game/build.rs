//! Construction on the open maps: what can be built, the ghost under the view, the structures that
//! stand and the turrets among them. Workers (`crew.rs`) raise what gets placed here.

use glam::{Mat4, Quat, Vec2, Vec3};

use wiel_engine::font::{draw_text, draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::effects::Effects;
use crate::game::ids::{MapId, MeshId};
use crate::game::models::terrain_height;
use crate::game::models::works::{Head, Style, LARGE, SMALL, STOREY, TURRET_H};
use crate::game::nav::Nav;
use crate::game::world::built::{standing, turn, yaw_of, Room, RoomKind, MAP};
use crate::game::world::{Surface, World};
use crate::game::zombie::ZombieManager;

/// Most structures that stand at once.
pub const MOST: usize = 160;
/// Gold to start with on these maps.
pub const PURSE: u32 = 1500;
/// How far from the player a structure can be placed on foot.
const ARM: f32 = 26.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Wall,
    Fence,
    Wire,
    Gate,
    Tower,
    Gun,
    Cannon,
    Flame,
    Missile,
    Lamp,
    Mine,
    Bunker,
    Barracks,
    Armory,
    Infirmary,
    Power,
}

pub struct Plan {
    /// On the desert and on the planet.
    names: [&'static str; 2],
    /// Width, height and depth.
    pub size: Vec3,
    pub cost: u32,
    pub hp: f32,
    /// Seconds that one worker needs.
    pub work: f32,
    about: &'static str,
}

impl Role {
    pub const ALL: [Role; 16] = [
        Self::Wall, Self::Fence, Self::Wire, Self::Gate, Self::Tower, Self::Gun, Self::Cannon, Self::Flame,
        Self::Missile, Self::Lamp, Self::Mine, Self::Bunker, Self::Barracks, Self::Armory, Self::Infirmary, Self::Power,
    ];

    pub fn plan(self) -> Plan {
        let p = |names, size: [f32; 3], cost, hp, work, about| Plan { names, size: Vec3::from(size), cost, hp, work, about };
        let small = [SMALL.0 * 2.0, STOREY, SMALL.1 * 2.0];
        let large = [LARGE.0 * 2.0, STOREY, LARGE.1 * 2.0];
        match self {
            Self::Wall => p(["CONCRETE WALL", "ALLOY WALL"], [6.0, 2.7, 0.9], 40, 900.0, 7.0, "THE TOUGHEST"),
            Self::Fence => p(["PALISADE", "ENERGY FENCE"], [4.0, 2.5, 0.6], 15, 280.0, 3.0, "CHEAP AND QUICK"),
            Self::Wire => p(["BARBED WIRE", "LASER WIRE"], [4.0, 0.95, 0.9], 12, 160.0, 2.0, "SLOWS AND HURTS"),
            Self::Gate => p(["GATE", "ARMORED GATE"], [8.0, 3.5, 0.9], 90, 800.0, 9.0, "OPENS ONLY FOR YOUR SIDE"),
            Self::Tower => p(["WATCHTOWER", "SENSOR TOWER"], [3.6, 6.0, 3.6], 160, 700.0, 12.0, "LONG-RANGE SHOOTER"),
            Self::Gun => p(["MACHINE GUN TURRET", "PULSE TURRET"], [2.2, 2.5, 2.2], 180, 500.0, 10.0, "AGAINST GROUPS"),
            Self::Cannon => p(["CANNON TURRET", "RAILGUN"], [2.2, 2.5, 2.2], 320, 600.0, 14.0, "AGAINST THE BIG ONES"),
            Self::Flame => p(["FLAME TURRET", "TESLA COIL"], [2.2, 2.5, 2.2], 220, 550.0, 11.0, "SHORT RANGE, HIGH DAMAGE"),
            Self::Missile => p(["MISSILE TURRET", "GUIDED MISSILES"], [2.2, 2.5, 2.2], 420, 500.0, 16.0, "THE LONGEST RANGE"),
            Self::Lamp => p(["FLOODLIGHT", "BEACON"], [1.2, 5.4, 0.8], 30, 150.0, 3.0, "LIGHTS UP THE NIGHT"),
            Self::Mine => p(["MINES", "PLASMA MINES"], [2.0, 0.2, 2.0], 45, 60.0, 2.5, "EXPLODE WHEN STEPPED ON"),
            Self::Bunker => p(["BUNKER", "ARMORED MODULE"], small, 260, 1800.0, 18.0, "SHELTER: YOU CAN GO IN"),
            Self::Barracks => p(["BARRACKS", "ANDROID HANGAR"], large, 380, 1400.0, 24.0, "BRINGS WORKERS AND SOLDIERS"),
            Self::Armory => p(["ARMORY", "PLASMA ARMORY"], small, 240, 1200.0, 16.0, "AMMO AND GRENADES INSIDE"),
            Self::Infirmary => p(["INFIRMARY", "MED BAY"], small, 240, 1100.0, 16.0, "HEALS WHOEVER GOES IN"),
            Self::Power => p(["GENERATOR", "REACTOR"], [3.2, 2.6, 2.4], 280, 450.0, 14.0, "FASTER TURRETS"),
        }
    }

    pub fn name(self, future: bool) -> &'static str {
        self.plan().names[future as usize]
    }

    /// Buildings that can be entered.
    fn room(self) -> Option<(bool, RoomKind)> {
        Some(match self {
            Self::Bunker => (false, RoomKind::Bunker),
            Self::Barracks => (true, RoomKind::Quarters),
            Self::Armory => (false, RoomKind::Armory),
            Self::Infirmary => (false, RoomKind::Infirmary),
            _ => return None,
        })
    }

    /// Head of a turret: model kind, reach in meters and seconds between shots.
    fn arm(self) -> Option<(Head, f32, f32)> {
        Some(match self {
            Self::Gun => (Head::Gun, 40.0, 0.13),
            Self::Cannon => (Head::Cannon, 48.0, 2.4),
            Self::Flame => (Head::Flame, 13.0, 0.10),
            Self::Missile => (Head::Missile, 62.0, 4.0),
            _ => return None,
        })
    }

    /// Placed one after the other while the button is held.
    fn chains(self) -> bool {
        matches!(self, Self::Wall | Self::Fence | Self::Wire)
    }

    fn solid(self) -> bool {
        !matches!(self, Self::Wire | Self::Mine)
    }

    /// Model, apart from the heads of the turrets and the leaves of the gates.
    fn mesh(self, future: bool) -> MeshId {
        use MeshId::*;
        let pair = match self {
            Self::Wall => [ConcreteWall, AlloyWall],
            Self::Fence => [Palisade, EnergyFence],
            Self::Wire => [RazorWire, LaserWire],
            Self::Gate => [GateFrame, GateFrameAlloy],
            Self::Tower => [GuardTower, MastTower],
            Self::Gun | Self::Cannon | Self::Flame | Self::Missile => [TurretBase, TurretBaseAlloy],
            Self::Lamp => [FloodLamp, FloodLampAlloy],
            Self::Mine => [Mines, MinesAlloy],
            Self::Bunker | Self::Armory | Self::Infirmary => [BunkerSmall, ModuleSmall],
            Self::Barracks => [BunkerLarge, ModuleLarge],
            Self::Power => [Generator, Reactor],
        };
        pair[future as usize]
    }

    fn head_mesh(self, future: bool) -> MeshId {
        use MeshId::*;
        let pair = match self {
            Self::Cannon => [CannonHead, RailHead],
            Self::Flame => [FlameHead, TeslaHead],
            Self::Missile => [MissileHead, MissileHeadAlloy],
            _ => [GunHead, GunHeadAlloy],
        };
        pair[future as usize]
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Site {
    pub role: Role,
    pub at: Vec2,
    pub quarter: u8,
    /// 0 just marked on the ground, 1 finished.
    pub progress: f32,
    pub hp: f32,
    /// Where the turret points, and seconds until its next shot.
    heading: f32,
    wait: f32,
    /// Gate: 0 shut, 1 open.
    lift: f32,
}

impl Site {
    pub fn done(&self) -> bool {
        self.progress >= 1.0
    }

    /// A worker has something to do here.
    pub fn needs_work(&self) -> bool {
        !self.done() || self.hp < self.role.plan().hp * 0.985
    }

    /// Half width and half depth on the map.
    fn half(&self) -> Vec2 {
        let s = self.role.plan().size;
        turn(Vec2::new(s.x, s.z) * 0.5, self.quarter).abs()
    }

    /// Distance from `p` to its edge.
    pub fn gap(&self, p: Vec2) -> f32 {
        ((p - self.at).abs() - self.half()).max(Vec2::ZERO).length()
    }

    /// Where a worker that comes from `p` stands.
    pub fn bench(&self, p: Vec2) -> Vec2 {
        let half = self.half() + 1.0;
        let d = p - self.at;
        let q = d.clamp(-half, half);
        // Next to the closest side
        let edge = if (half.x - q.x.abs()) < (half.y - q.y.abs()) { Vec2::new(half.x.copysign(d.x), q.y) } else { Vec2::new(q.x, half.y.copysign(d.y)) };
        self.at + edge
    }

    pub fn ground(&self) -> Vec3 {
        Vec3::new(self.at.x, terrain_height(self.at.x, self.at.y), self.at.y)
    }
}

/// How a turret fired.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Fire {
    Bullet(f32),
    /// Burst where it lands.
    Shell,
    Flame,
    Arc,
    Missile,
}

#[derive(Copy, Clone, Debug)]
pub struct Volley {
    pub fire: Fire,
    pub muzzle: Vec3,
    pub dir: Vec3,
    pub target: Vec3,
}

/// What the build mode was asked to do in a frame.
#[derive(Copy, Clone, Debug, Default)]
pub struct Wish {
    pub notches: f32,
    pub turn: bool,
    pub press: bool,
    pub hold: bool,
    pub remove: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Placed,
    Removed,
    Refused,
}

pub struct Works {
    pub list: Vec<Site>,
    /// The map lets the player build, with the models of the planet.
    pub allowed: bool,
    /// The player may build here, and does not only find what stands from the start.
    pub hired: bool,
    pub future: bool,
    /// The player is placing something.
    pub active: bool,
    pub role: Role,
    quarter: u8,
    ghost: Option<(Vec2, bool)>,
    last: Vec2,
    wheel: f32,
    /// Why the last one could not be placed, and for how long it shows.
    note: (&'static str, f32),
    pub volleys: Vec<Volley>,
    /// Finished in the last update.
    pub finished: Vec<(Role, Vec2)>,
    /// Went off, or fell, in the last update.
    pub blasts: Vec<Vec3>,
    pub ruins: Vec<Vec3>,
    /// Part of the map that has to be looked at again.
    dirty: Option<(Vec2, Vec2)>,
}

impl Default for Works {
    fn default() -> Self {
        Self {
            list: Vec::with_capacity(MOST), allowed: false, hired: false, future: false, active: false, role: Role::Wall, quarter: 0, ghost: None,
            last: Vec2::ZERO, wheel: 0.0, note: ("", 0.0), volleys: Vec::with_capacity(64), finished: Vec::with_capacity(16),
            blasts: Vec::with_capacity(16), ruins: Vec::with_capacity(16), dirty: None,
        }
    }
}

impl Works {
    /// Back to what the camp has at the start.
    pub fn reset(&mut self, map: MapId, world: &mut World, nav: &mut Nav) {
        let had = !self.list.is_empty();
        self.list.clear();
        self.volleys.clear();
        self.finished.clear();
        (self.allowed, self.future, self.active, self.ghost) = (map.has_works(), map == MapId::Terraformation, false, None);
        self.hired = self.allowed;
        (self.role, self.quarter, self.note) = (Role::Wall, 0, ("", 0.0));
        let base: &[(Role, f32, f32, u8)] = match map {
            MapId::Desert => &[
                (Role::Barracks, -14.0, -16.0, 0), (Role::Armory, 14.0, -17.0, 0), (Role::Power, 1.0, -22.0, 0),
                (Role::Gate, 0.0, 34.0, 0), (Role::Wall, -7.0, 34.0, 0), (Role::Wall, 7.0, 34.0, 0), (Role::Wall, -13.0, 34.0, 0), (Role::Wall, 13.0, 34.0, 0),
                (Role::Gun, -10.0, 29.0, 0), (Role::Gun, 10.0, 29.0, 0), (Role::Tower, -22.0, 30.0, 0), (Role::Fence, 18.0, 34.0, 0), (Role::Fence, 22.0, 34.0, 0),
                (Role::Wire, -6.0, 40.0, 0), (Role::Wire, 6.0, 40.0, 0),
            ],
            MapId::Terraformation => &[
                (Role::Gun, -16.0, 14.0, 0), (Role::Gun, 16.0, 14.0, 0), (Role::Lamp, -8.0, 16.0, 0), (Role::Lamp, 8.0, 16.0, 0),
                (Role::Wall, -10.0, 22.0, 0), (Role::Wall, 10.0, 22.0, 0), (Role::Armory, 26.0, 2.0, 3), (Role::Power, -26.0, 2.0, 1),
            ],
            _ => &[],
        };
        for &(role, x, z, quarter) in base {
            self.list.push(Site { role, at: Vec2::new(x, z), quarter, progress: 1.0, hp: role.plan().hp, heading: 0.0, wait: 0.0, lift: 0.0 });
        }
        if self.allowed || had {
            self.lay(world);
            nav.rebuild(world);
        }
        self.dirty = None;
    }

    /// What stands from the start on a map made in the editor. `building`: more can be built.
    pub fn raise(&mut self, sites: impl Iterator<Item = (Role, Vec2, u8)>, building: bool, world: &mut World) {
        self.list.clear();
        for (role, at, quarter) in sites.take(MOST) {
            let site = Site { role, at, quarter, progress: 1.0, hp: role.plan().hp, heading: yaw_of(quarter), wait: 0.0, lift: 0.0 };
            self.soil(&site);
            self.list.push(site);
        }
        (self.allowed, self.hired) = (building || !self.list.is_empty(), building);
        self.lay(world);
    }

    /// Writes the solid boxes of the whole list again.
    fn lay(&self, world: &mut World) {
        world.built.begin();
        for (i, s) in self.list.iter().enumerate() {
            let (plan, owner) = (s.role.plan(), i as u16);
            let y = s.ground().y;
            if !s.role.solid() {
                continue;
            }
            if let Some((large, kind)) = s.role.room().filter(|_| s.done()) {
                let style = if self.future { Style::Colony } else { Style::Army };
                world.built.push_room(Room { at: s.at, quarter: s.quarter, style, large, kind, owner });
                continue;
            }
            match s.role {
                Role::Gate => {
                    for x in [-3.6f32, 3.6] {
                        world.built.push(standing(s.at + turn(Vec2::new(x, 0.0), s.quarter), y, Vec3::new(0.9, 3.5, 0.9), 0), true, false, owner);
                    }
                    world.built.push(standing(s.at, y, Vec3::new(6.3, 2.8, 0.5), s.quarter), true, true, owner);
                }
                Role::Wall | Role::Fence => {
                    // The turrets behind fire over it: only the lower part stops bullets.
                    world.built.push(standing(s.at, y, plan.size, s.quarter), false, false, owner);
                    world.built.push(standing(s.at, y, plan.size.with_y(1.8), s.quarter), true, false, owner);
                }
                _ => world.built.push(standing(s.at, y, plan.size, s.quarter), true, false, owner),
            }
        }
        world.built.index();
    }

    fn soil(&mut self, s: &Site) {
        let (lo, hi) = (s.at - s.half(), s.at + s.half());
        self.dirty = Some(self.dirty.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
    }

    /// Applies what changed to the world and the paths. Returns whether something did.
    pub fn settle(&mut self, world: &mut World, nav: &mut Nav) -> bool {
        let Some((lo, hi)) = self.dirty.take() else { return false };
        self.lay(world);
        nav.touch(world, lo, hi);
        true
    }

    /// Why `role` cannot stand at `at`.
    fn refusal(&self, role: Role, at: Vec2, quarter: u8, world: &World) -> Option<&'static str> {
        let site = Site { role, at, quarter, progress: 0.0, hp: 0.0, heading: 0.0, wait: 0.0, lift: 0.0 };
        let half = site.half();
        if self.list.len() >= MOST {
            return Some("BUILD LIMIT REACHED");
        }
        if at.abs().max_element() + half.max_element() > world.arena_half_size - 4.0 || world.in_hive(at) {
            return Some("OUT OF BOUNDS");
        }
        let h = |x: f32, z: f32| terrain_height(at.x + half.x * x, at.y + half.y * z);
        let corners = [h(-1.0, -1.0), h(1.0, -1.0), h(-1.0, 1.0), h(1.0, 1.0), h(0.0, 0.0)];
        let (low, high) = corners.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        if high - low > if role.room().is_some() { 0.8 } else { 1.3 } {
            return Some("GROUND TOO STEEP");
        }
        // The ends of two walls may touch.
        let (lo, hi) = (at - half + 0.2, at + half - 0.2);
        let mut free = true;
        world.near(at, half.length() + 1.0, |c| free &= c.max.x <= lo.x || c.min.x >= hi.x || c.max.z <= lo.y || c.min.z >= hi.y);
        free &= self.list.iter().all(|s| ((s.at - at).abs() - s.half() - half).max_element() > -0.4);
        (!free).then_some("OCCUPIED")
    }

    /// Runs the ghost and what the player asked for. `aim` is the spot under the view.
    pub fn plan(&mut self, dt: f32, wish: Wish, aim: Option<Vec2>, player: Option<Vec2>, gold: &mut u32, world: &World) -> Outcome {
        self.note.1 = (self.note.1 - dt).max(0.0);
        self.wheel += wish.notches;
        while self.wheel.abs() >= 1.0 {
            let step = self.wheel.signum();
            self.wheel -= step;
            let n = Role::ALL.len() as i32;
            self.role = Role::ALL[(self.role as i32 - step as i32).rem_euclid(n) as usize];
        }
        self.quarter = (self.quarter + wish.turn as u8) % 4;
        let Some(aim) = aim else {
            self.ghost = None;
            return Outcome::Nothing;
        };
        let aim = player.map_or(aim, |p| p + (aim - p).clamp_length_max(ARM));
        if wish.remove {
            return self.dismantle(aim, gold);
        }
        let mut at = aim.round();
        let length = self.role.plan().size.x;
        let chained = self.role.chains() && wish.hold && !wish.press;
        if chained {
            // In line with the last one
            let axis = turn(Vec2::X, self.quarter);
            let along = ((aim - self.last).dot(axis) / length).round();
            at = self.last + axis * along * length;
        }
        let refusal = self.refusal(self.role, at, self.quarter, world);
        self.ghost = Some((at, refusal.is_none()));
        if !wish.press && !(chained && at != self.last) {
            return Outcome::Nothing;
        }
        let plan = self.role.plan();
        let refusal = refusal.or((*gold < plan.cost).then_some("NOT ENOUGH GOLD"));
        if let Some(why) = refusal {
            if wish.press {
                self.note = (why, 1.8);
                return Outcome::Refused;
            }
            return Outcome::Nothing;
        }
        *gold -= plan.cost;
        self.last = at;
        self.place(self.role, at, self.quarter);
        Outcome::Placed
    }

    /// Marks a structure on the ground for the workers.
    pub fn place(&mut self, role: Role, at: Vec2, quarter: u8) {
        let site = Site { role, at, quarter, progress: 0.0, hp: role.plan().hp * 0.15, heading: yaw_of(quarter), wait: 0.0, lift: 0.0 };
        self.list.push(site);
        self.soil(&site);
    }

    fn dismantle(&mut self, aim: Vec2, gold: &mut u32) -> Outcome {
        let near = (0..self.list.len()).filter(|&i| self.list[i].gap(aim) < 1.5).min_by(|&a, &b| self.list[a].gap(aim).total_cmp(&self.list[b].gap(aim)));
        let Some(i) = near else { return Outcome::Nothing };
        let plan = self.list[i].role.plan();
        *gold += (plan.cost as f32 * 0.6 * (self.list[i].hp / plan.hp).clamp(0.0, 1.0)) as u32;
        self.remove(i);
        Outcome::Removed
    }

    fn remove(&mut self, i: usize) {
        let s = self.list.swap_remove(i);
        self.soil(&s);
    }

    /// A worker puts `seconds` of work into structure `i`.
    pub fn labor(&mut self, i: usize, seconds: f32) {
        let Some(s) = self.list.get_mut(i) else { return };
        let plan = s.role.plan();
        let share = seconds / plan.work;
        if s.done() {
            s.hp = (s.hp + plan.hp * share * 0.2).min(plan.hp);
            return;
        }
        s.progress += share;
        s.hp = (s.hp + plan.hp * share * 0.85).min(plan.hp);
        if s.done() {
            s.progress = 1.0;
            let s = *s;
            self.finished.push((s.role, s.at));
            self.soil(&s);
        }
    }

    /// Hostiles struck these structures.
    pub fn batter(&mut self, blows: &[(u16, f32)]) {
        for &(i, damage) in blows {
            if let Some(s) = self.list.get_mut(i as usize) {
                s.hp -= damage;
            }
        }
        for i in (0..self.list.len()).rev() {
            if self.list[i].hp <= 0.0 {
                self.ruins.push(self.list[i].ground());
                self.remove(i);
            }
        }
    }

    /// Turrets, wire, mines and gates. `friends` open the gates.
    pub fn update(&mut self, dt: f32, zombies: &mut ZombieManager, world: &mut World, friends: impl Fn(Vec2, f32) -> bool) {
        self.volleys.clear();
        self.blasts.clear();
        let power = self.list.iter().filter(|s| s.role == Role::Power && s.done()).count().min(4) as f32;
        let mut spent = None;
        for i in 0..self.list.len() {
            let s = &mut self.list[i];
            if !s.done() {
                continue;
            }
            match s.role {
                Role::Wire => {
                    let dead = zombies.snag(s.at, Vec2::new(2.0, 0.5), yaw_of(s.quarter), 9.0 * dt);
                    s.hp -= dead as f32 * 6.0;
                }
                Role::Mine => {
                    if zombies.find_nearest_alive(s.at, 1.9).is_some() {
                        self.blasts.push(s.ground() + Vec3::Y * 0.4);
                        spent = Some(i);
                    }
                }
                Role::Gate => {
                    let open = friends(s.at, 6.5);
                    s.lift = (s.lift + if open { dt * 1.8 } else { -dt * 1.8 }).clamp(0.0, 1.0);
                    world.built.set_gate(i as u16, s.lift > 0.35);
                }
                Role::Tower => {
                    s.wait -= dt;
                    if let Some(k) = zombies.find_nearest_alive(s.at, 58.0).filter(|_| s.wait <= 0.0) {
                        let target = zombies.aim_point(k, crate::game::ballistics::Zone::Torso);
                        let out = (target - s.ground()).with_y(0.0).normalize_or(Vec3::Z);
                        let muzzle = s.ground() + Vec3::Y * 5.6 + out * 2.9;
                        s.wait = 0.4;
                        if sees(world, muzzle, target) {
                            s.wait = 1.1 / (1.0 + 0.25 * power);
                            self.volleys.push(Volley { fire: Fire::Bullet(62.0), muzzle, dir: (target - muzzle).normalize(), target });
                        }
                    }
                }
                _ => {
                    let Some((head, reach, pause)) = s.role.arm() else { continue };
                    s.wait -= dt;
                    let Some(k) = zombies.find_nearest_alive(s.at, reach) else { continue };
                    let target = zombies.aim_point(k, crate::game::ballistics::Zone::Torso);
                    let hinge = s.ground() + Vec3::Y * TURRET_H;
                    let to = target - hinge;
                    let off = (to.x.atan2(to.z) - s.heading + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    s.heading += off.clamp(-4.5 * dt, 4.5 * dt);
                    if s.wait > 0.0 || off.abs() > 0.14 {
                        continue;
                    }
                    let dir = to.normalize_or(Vec3::Z);
                    let muzzle = hinge + dir * head.reach();
                    if !sees(world, muzzle, target) {
                        s.wait = 0.3;
                        continue;
                    }
                    let fire = match head {
                        Head::Gun => Fire::Bullet(15.0),
                        Head::Cannon => Fire::Shell,
                        Head::Flame if self.future => Fire::Arc,
                        Head::Flame => Fire::Flame,
                        Head::Missile => Fire::Missile,
                    };
                    let pause = if fire == Fire::Arc { 0.7 } else { pause };
                    s.wait = pause / (1.0 + 0.25 * power);
                    self.volleys.push(Volley { fire, muzzle, dir, target });
                }
            }
        }
        if let Some(i) = spent {
            self.remove(i);
        }
    }

    /// Structures, those that are going up, and the ghost.
    pub fn render(&self, renderer: &mut Renderer, time: f32) {
        let eye = renderer.camera_pos();
        for (i, s) in self.list.iter().enumerate() {
            let pos = s.ground();
            let size = s.role.plan().size;
            if pos.distance_squared(eye) > 260.0 * 260.0 {
                continue;
            }
            let turned = Quat::from_rotation_y(yaw_of(s.quarter));
            let (middle, radius) = (pos + Vec3::Y * size.y * 0.5, size.length() * 0.55 + 0.6);
            let shade = 0.55 + 0.45 * (s.hp / s.role.plan().hp).clamp(0.0, 1.0);
            let tint = if s.done() { [shade, shade, shade, 1.0] } else { [0.9, 0.9, 0.9, 1.0] };
            if !s.done() {
                // It comes out of the ground as the work goes on.
                let sunk = pos - Vec3::Y * size.y * (1.0 - s.progress) * 0.96;
                renderer.submit(s.role.mesh(self.future), InstanceRaw::new(Mat4::from_rotation_translation(turned, sunk), tint), middle, radius);
                let pulse = 0.7 + 0.3 * (time * 5.0 + i as f32).sin();
                self.outline(renderer, s, [1.0, 0.72 * pulse, 0.15, 1.6]);
                continue;
            }
            if s.role.room().is_some() {
                // The rooms are drawn with the world.
                continue;
            }
            let inst = InstanceRaw::new(Mat4::from_rotation_translation(turned, pos), tint);
            renderer.submit_static(s.role.mesh(self.future), inst, middle, radius);
            if let Some((_, _, _)) = s.role.arm() {
                let hinge = pos + Vec3::Y * TURRET_H;
                let m = Mat4::from_rotation_translation(Quat::from_rotation_y(s.heading), hinge);
                renderer.submit(s.role.head_mesh(self.future), InstanceRaw::new(m, tint), hinge, 3.0);
            }
            if s.role == Role::Gate {
                for side in [-1.0f32, 1.0] {
                    let slide = side * (1.6 + 2.7 * s.lift);
                    let leaf = Mat4::from_rotation_translation(turned, pos + turned * Vec3::new(slide, 0.0, 0.12 * s.lift));
                    let mesh = if self.future { MeshId::GateLeafAlloy } else { MeshId::GateLeaf };
                    renderer.submit(mesh, InstanceRaw::new(leaf, tint), leaf.w_axis.truncate() + Vec3::Y * 1.4, 2.4);
                }
            }
            if s.role == Role::Lamp && pos.distance_squared(eye) < 70.0 * 70.0 {
                renderer.push_point_light(pos + turned * Vec3::new(0.0, 4.9, 1.6), 17.0, if self.future { [0.72, 0.90, 1.0] } else { [1.0, 0.88, 0.66] }, 2.2);
            }
        }
        if let (true, Some((at, free))) = (self.active, self.ghost) {
            let color = if free { [0.20, 1.0, 0.45, 1.5] } else { [1.0, 0.16, 0.10, 1.5] };
            let pos = Vec3::new(at.x, terrain_height(at.x, at.y) + 0.02, at.y);
            let size = self.role.plan().size;
            let m = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(self.quarter)), pos);
            renderer.submit(self.role.mesh(self.future), InstanceRaw::new(m, color), pos + Vec3::Y * size.y * 0.5, size.length() * 0.6 + 0.5);
            if self.role.arm().is_some() {
                let m = Mat4::from_translation(Vec3::Y * TURRET_H) * m;
                renderer.submit(self.role.head_mesh(self.future), InstanceRaw::new(m, color), m.w_axis.truncate(), 3.0);
            }
            let site = Site { role: self.role, at, quarter: self.quarter, progress: 0.0, hp: 0.0, heading: 0.0, wait: 0.0, lift: 0.0 };
            self.outline(renderer, &site, color);
        }
    }

    /// Bright line around the place that a structure takes.
    fn outline(&self, renderer: &mut Renderer, s: &Site, color: [f32; 4]) {
        let half = s.half() + 0.15;
        for (x, z, w, d) in [(0.0, -half.y, half.x, 0.05), (0.0, half.y, half.x, 0.05), (-half.x, 0.0, 0.05, half.y), (half.x, 0.0, 0.05, half.y)] {
            let p = s.at + Vec2::new(x, z);
            let at = Vec3::new(p.x, s.ground().y + 0.06, p.y);
            let m = Mat4::from_scale_rotation_translation(Vec3::new(w * 2.0, 0.05, d * 2.0), Quat::IDENTITY, at);
            renderer.submit(MeshId::Box, InstanceRaw::new(m, color), at, w.max(d) + 0.2);
        }
    }

    /// The list on the right, with what the chosen one costs and does.
    pub fn render_hud(&self, renderer: &mut Renderer, gold: u32) {
        use std::fmt::Write;
        let (x, y, step) = (0.742, 0.225, 0.0262);
        renderer.submit_hud_rect(x - 0.008, y - 0.044, 0.25, 0.082 + step * 18.6, [0.03, 0.05, 0.07, 0.68]);
        draw_text(renderer, "CONSTRUCTION", x, y - 0.034, 0.0090, 0.022, [1.0, 0.82, 0.36, 1.0]);
        for (k, role) in Role::ALL.into_iter().enumerate() {
            let plan = role.plan();
            let (row, chosen) = (y + k as f32 * step, role == self.role);
            if chosen {
                renderer.submit_hud_rect(x - 0.005, row - 0.004, 0.244, step * 0.94, [0.95, 0.66, 0.18, 0.32]);
            }
            let color = if gold < plan.cost { [0.85, 0.36, 0.30, 0.9] } else if chosen { [1.0, 0.95, 0.8, 1.0] } else { [0.78, 0.82, 0.84, 0.9] };
            draw_text(renderer, role.name(self.future), x, row, 0.0062, 0.016, color);
            let mut cost = StackText::<8>::new();
            let _ = write!(cost, "{}", plan.cost);
            draw_text(renderer, cost.as_str(), x + 0.214, row, 0.0062, 0.016, color);
        }
        let foot = y + 16.4 * step;
        draw_text(renderer, self.role.plan().about, x, foot, 0.0058, 0.015, [0.62, 0.92, 1.0, 0.95]);
        let mut purse = StackText::<24>::new();
        let _ = write!(purse, "GOLD {gold}");
        draw_text(renderer, purse.as_str(), x, foot + step, 0.0070, 0.018, [1.0, 0.82, 0.36, 1.0]);
        renderer.submit_hud_rect(0.10, 0.922, 0.63, 0.028, [0.03, 0.05, 0.07, 0.62]);
        draw_text_centered(renderer, "WHEEL SELECT   CLICK BUILD (HOLD: IN A ROW)   R TURN   DEL DISMANTLE   K EXIT", 0.415, 0.928, 0.0060, 0.016, [0.92, 0.92, 0.84, 0.95]);
        if self.note.1 > 0.0 {
            draw_text_centered(renderer, self.note.0, 0.5, 0.60, 0.0090, 0.024, [1.0, 0.36, 0.28, self.note.1.min(1.0)]);
        }
    }
}

/// Nothing solid between a muzzle and its target.
fn sees(world: &World, muzzle: Vec3, target: Vec3) -> bool {
    let to = target - muzzle;
    let d = to.length().max(0.1);
    !matches!(world.trace(muzzle, to / d, (d - 0.8).max(0.0)), Some((_, Surface::Wall)))
}

/// Dust around a structure that fell.
pub fn collapse(effects: &mut Effects, at: Vec3) {
    for k in 0..5 {
        let out = Vec2::from_angle(k as f32 * 1.257) * 1.4;
        effects.spawn_smoke(at + Vec3::new(out.x, 0.6, out.y), 1.4);
        effects.spawn_dirt(at + Vec3::new(out.x, 0.3, out.y));
    }
}

const _: () = assert!(MOST < MAP as usize);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::zombie::ZombieKind;

    fn camp(map: MapId) -> (World, Nav, Works, ZombieManager) {
        set_ground_profile(if map == MapId::Desert { GroundProfile::Desert } else { GroundProfile::Planet });
        let mut world = World::generate(map);
        let mut nav = Nav::new(&world);
        let mut works = Works::default();
        works.reset(map, &mut world, &mut nav);
        let mut zombies = ZombieManager::new();
        zombies.set_map(&world);
        (world, nav, works, zombies)
    }

    #[test]
    fn the_first_camp_stands_on_free_ground() {
        for map in [MapId::Desert, MapId::Terraformation] {
            set_ground_profile(if map == MapId::Desert { GroundProfile::Desert } else { GroundProfile::Planet });
            let (_, _, works, _) = camp(map);
            let bare = World::generate(map);
            let empty = Works::default();
            for s in &works.list {
                assert_eq!(empty.refusal(s.role, s.at, s.quarter, &bare), None, "{map:?}: {:?} at {}", s.role, s.at);
            }
            for (i, a) in works.list.iter().enumerate() {
                for b in &works.list[..i] {
                    assert!(((a.at - b.at).abs() - a.half() - b.half()).max_element() > -0.4, "{:?} at {} over {:?}", a.role, a.at, b.role);
                }
            }
        }
    }

    #[test]
    fn a_wall_costs_gold_takes_work_and_stops_people_until_it_falls() {
        let (mut world, mut nav, mut works, _) = camp(MapId::Desert);
        let (spot, mut gold) = (Vec2::new(-40.0, 50.0), 100u32);
        assert!(!nav.is_blocked(spot));
        let click = Wish { press: true, hold: true, ..Default::default() };
        assert_eq!(works.plan(0.1, click, Some(spot), None, &mut gold, &world), Outcome::Placed);
        assert_eq!(gold, 60);
        assert!(works.settle(&mut world, &mut nav) && nav.is_blocked(spot));
        assert_eq!(works.plan(0.1, click, Some(spot), None, &mut gold, &world), Outcome::Refused);
        // Held and dragged: the next one touches the first.
        let drag = Wish { hold: true, ..Default::default() };
        assert_eq!(works.plan(0.1, drag, Some(spot + Vec2::new(6.4, 1.0)), None, &mut gold, &world), Outcome::Placed);
        assert_eq!(works.list.last().map(|s| s.at), Some(spot + Vec2::new(6.0, 0.0)));
        let i = works.list.len() - 2;
        works.labor(i, 6.0);
        assert!(!works.list[i].done());
        works.labor(i, 1.5);
        assert!(works.list[i].done() && works.finished.len() == 1);
        works.settle(&mut world, &mut nav);
        works.batter(&[(i as u16, 5000.0)]);
        works.settle(&mut world, &mut nav);
        assert!(!nav.is_blocked(spot) && works.ruins.len() == 1);
    }

    #[test]
    fn turrets_shoot_what_comes_and_gates_open_for_friends() {
        let (mut world, _, mut works, mut zombies) = camp(MapId::Desert);
        zombies.settle(Vec2::new(0.0, 48.0), ZombieKind::Shambler, 0);
        let mut nav = Nav::new(&world);
        zombies.update(0.01, Vec2::ZERO, &[], &world, &mut nav, &mut Vec::new());
        let mut shots = 0;
        for _ in 0..90 {
            works.update(1.0 / 30.0, &mut zombies, &mut world, |_, _| false);
            shots += works.volleys.len();
        }
        assert!(shots > 10, "{shots} shots");
        let gate = Vec2::new(0.0, 34.0);
        assert!(world.resolve_circle(gate, 0.4) != gate);
        for _ in 0..30 {
            works.update(1.0 / 30.0, &mut zombies, &mut world, |p, r| p.distance(gate) < r);
        }
        assert_eq!(world.resolve_circle(gate, 0.4), gate);
    }
}
