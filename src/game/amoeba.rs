//! CHIMERA OUTBREAK (playable organism PoC):
//! Start with a space-to-lake meteorite cinematic, emerge as an aquatic amoeba in a clear lake,
//! devour fish/frogs/insects/plants to build biomass and absorb DNA, dig an underground nest,
//! abduct humans and glue them to the cavern walls in resin, possess enemies covertly or unleash
//! their mutated infected versions, and command a growing chimera swarm in RTS view (`V`) as the
//! valley escalates from farmstead -> town -> military intervention with flamethrowers.

mod avatar;
mod draw;
mod fauna;
mod intro;
mod mission;
mod nest;
mod people;
mod rts;
mod units;
mod view;

use std::f32::consts::{PI, TAU};
use std::fmt::Write;

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use winit::keyboard::KeyCode;

use wiel_engine::camera::TacticalCamera;
use wiel_engine::font::StackText;
use wiel_engine::input::InputState;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::{CreatureInstance, InstanceRaw};

use crate::game::content::CreatureId;
use crate::game::ids::MeshId;
use crate::game::models::amoeba::{
    cocoon_slot, height as amoeba_height, lake_dist, BARN, IMPACT, LAKE, MAIN_X, NEST_POS, NEST_RADIUS,
};
use crate::game::ordnance::{glow, Ordnance};
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::sound::bank::Sfx;
use crate::game::sound::Soundscape;
use crate::game::weapons::WeaponKind;
use crate::game::world::amoeba::{ARENA, CIVILIANS, CONVOY_ENTRY, FARMERS, OFFICERS, START, TOWN_CENTER};
use crate::game::world::World;

/// Intro cinematic timestamps (seconds).
const SPACE_END: f32 = 4.2;
const FALL_END: f32 = 7.8;
const INTRO_END: f32 = 10.6;

/// Nest & unit biomass costs.
pub const COST_NEST: f32 = 15.0;
pub const COST_TUNNEL: f32 = 18.0;
pub const COST_LEAPER: f32 = 14.0;
pub const COST_ABDUCTOR: f32 = 22.0;
pub const COST_SPITTER: f32 = 26.0;
pub const COST_BRUTE: f32 = 42.0;
pub const COST_FIREPROOF: f32 = 30.0;

/// Maximum wall cocoon slots inside the underground nest.
pub const MAX_WALL_SLOTS: usize = 8;

/// Which layer the player / camera is currently viewing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Layer {
    Surface,
    Nest,
}

/// DNA traits unlocked by devouring species across the valley.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Dna {
    pub aquatic: bool,
    pub frog: bool,
    pub insect: bool,
    pub flora: bool,
    pub beast: bool,
    pub human: bool,
    pub fireproof: bool,
}

impl Dna {
    pub fn count(&self) -> usize {
        [self.aquatic, self.frog, self.insect, self.flora, self.beast, self.human]
            .into_iter()
            .filter(|&b| b)
            .count()
    }
}

/// Edible wildlife and flora living in the lake, shore and farm.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WildlifeKind {
    Fish,
    Frog,
    Insect,
    Plant,
    Dog,
    Cow,
}

impl WildlifeKind {
    pub fn biomass(self) -> f32 {
        match self {
            Self::Fish => 6.0,
            Self::Frog => 7.0,
            Self::Insect => 5.0,
            Self::Plant => 8.0,
            Self::Dog => 14.0,
            Self::Cow => 24.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fish => "FISH",
            Self::Frog => "FROG",
            Self::Insect => "INSECT",
            Self::Plant => "FLORA",
            Self::Dog => "FARM DOG",
            Self::Cow => "COW",
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Wildlife {
    pub kind: WildlifeKind,
    pub pos: Vec2,
    pub home: Vec2,
    pub yaw: f32,
    pub phase: f32,
    pub alive: bool,
    pub respawn: f32,
}

/// Valley human roles, escalating from farm -> town -> military.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HumanRole {
    Farmer,
    Civilian,
    Police,
    Soldier,
    Flamer,
}

impl HumanRole {
    pub fn max_hp(self) -> f32 {
        match self {
            Self::Farmer => 65.0,
            Self::Civilian => 50.0,
            Self::Police => 90.0,
            Self::Soldier => 115.0,
            Self::Flamer => 135.0,
        }
    }

    pub fn armed(self) -> bool {
        matches!(self, Self::Police | Self::Soldier | Self::Flamer)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Farmer => "FARMER",
            Self::Civilian => "CIVILIAN",
            Self::Police => "POLICE",
            Self::Soldier => "SOLDIER",
            Self::Flamer => "FLAMETHROWER",
        }
    }

    fn outfit(self, seed: usize) -> Outfit {
        match self {
            Self::Farmer => Outfit::Worker,
            Self::Civilian => match seed % 3 {
                0 => Outfit::Worker,
                1 => Outfit::ScientistF,
                _ => Outfit::ScientistM,
            },
            Self::Police => if seed % 2 == 0 { Outfit::StudioPolice } else { Outfit::Policewoman },
            Self::Soldier => Outfit::Marine,
            Self::Flamer => Outfit::Garrison,
        }
    }

    fn weapon(self) -> WeaponKind {
        match self {
            Self::Farmer => WeaponKind::Shotgun,
            Self::Civilian => WeaponKind::Pistol,
            Self::Police => WeaponKind::Pistol,
            Self::Soldier => WeaponKind::AssaultRifle,
            Self::Flamer => WeaponKind::Flamethrower,
        }
    }
}

/// Fate assigned to a kidnapped human glued to the underground cavern wall.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WallMode {
    /// Continuously drains biomass into the nest accumulator.
    Drain,
    /// Incubates a tough infected/chimera unit every cycle.
    Incubate,
    /// Implants a covert parasite and releases the host back into town.
    Infiltrate,
}

impl WallMode {
    pub fn next(self) -> Self {
        match self {
            Self::Drain => Self::Incubate,
            Self::Incubate => Self::Infiltrate,
            Self::Infiltrate => Self::Drain,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Drain => "DRAIN BIOMASS",
            Self::Incubate => "INCUBATE ELITE",
            Self::Infiltrate => "RELEASE INFILTRATOR",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum HumanState {
    Alive,
    /// Being dragged toward a tunnel mouth by the player (`None`) or a unit (`Some(unit_idx)`).
    Grabbed(Option<usize>),
    /// Glued upright in organic resin to wall alcove `slot` inside the underground nest.
    Cocooned { slot: usize, mode: WallMode, timer: f32 },
    /// Converted into the player's infected version (covert or erupted/mutated).
    Infected { covert: bool, mutated: bool, selected: bool, order: Option<Vec2> },
    Dead,
}

#[derive(Copy, Clone, Debug)]
pub struct Human {
    pub role: HumanRole,
    pub pos: Vec2,
    pub home: Vec2,
    pub yaw: f32,
    pub hp: f32,
    pub phase: f32,
    pub speed: f32,
    pub fire_cd: f32,
    pub state: HumanState,
    pub seed: usize,
    pub alert_seen: bool,
}

/// Spawnable chimera strains incubated in the underground nest.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum UnitKind {
    Leaper,
    Abductor,
    Spitter,
    Brute,
}

impl UnitKind {
    pub fn cost(self) -> f32 {
        match self {
            Self::Leaper => COST_LEAPER,
            Self::Abductor => COST_ABDUCTOR,
            Self::Spitter => COST_SPITTER,
            Self::Brute => COST_BRUTE,
        }
    }

    pub fn max_hp(self) -> f32 {
        match self {
            Self::Leaper => 55.0,
            Self::Abductor => 85.0,
            Self::Spitter => 70.0,
            Self::Brute => 190.0,
        }
    }

    pub fn speed(self) -> f32 {
        match self {
            Self::Leaper => 7.4,
            Self::Abductor => 6.4,
            Self::Spitter => 4.8,
            Self::Brute => 4.3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Leaper => "AMPHIBIOUS LEAPER",
            Self::Abductor => "ABDUCTOR STALKER",
            Self::Spitter => "SPORE SPITTER",
            Self::Brute => "CHIMERA BRUTE",
        }
    }

    fn creature(self) -> CreatureId {
        match self {
            Self::Leaper => CreatureId::Lurker,
            Self::Abductor => CreatureId::Xenomorph,
            Self::Spitter => CreatureId::Sower,
            Self::Brute => CreatureId::Amalgam,
        }
    }

    fn tint(self) -> [u8; 4] {
        match self {
            Self::Leaper => [56, 235, 198, 0],
            Self::Abductor => [175, 62, 218, 0],
            Self::Spitter => [140, 255, 64, 0],
            Self::Brute => [242, 64, 72, 0],
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct ChimeraUnit {
    pub kind: UnitKind,
    pub pos: Vec2,
    pub yaw: f32,
    pub hp: f32,
    pub phase: f32,
    pub alive: bool,
    pub selected: bool,
    pub order: Option<Vec2>,
    pub capture_mode: bool,
    pub carrying: Option<usize>,
    pub attack_cd: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct Tunnel {
    pub pos: Vec2,
    pub label: &'static str,
}

#[derive(Copy, Clone, Debug)]
pub struct CreepPatch {
    pub pos: Vec2,
    pub radius: f32,
    pub max_radius: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct SporeCloud {
    pub pos: Vec2,
    pub radius: f32,
    pub life: f32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Playing,
    Victory,
    Defeat,
}

/// Whose eyes and hands the player has.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Body {
    Alpha,
    /// Index in `units`.
    Unit(usize),
    /// Index in `humans`, of somebody infected.
    Host(usize),
}

/// How the body under control is seen. The command view is apart, in `rts`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum View {
    First,
    Third,
}

/// Who left a corpse.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CorpseKind {
    /// Role and seed, for the same clothes.
    Human(HumanRole, usize),
    Animal(WildlifeKind),
    Unit(UnitKind),
}

/// Something dead that can be eaten.
#[derive(Copy, Clone, Debug)]
pub struct Corpse {
    pub kind: CorpseKind,
    /// Feet, in the world.
    pub pos: Vec3,
    pub yaw: f32,
    /// Seconds since it fell.
    pub age: f32,
    /// What is left to eat, from 1 to 0.
    pub meat: f32,
}

/// Room of the list of corpses: the oldest leaves when it is full.
pub const MAX_CORPSES: usize = 48;

/// Stages of the mission, in order.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    Origin,
    Nest,
    Contagion,
    Lockdown,
    War,
}

/// A blow or a bullet that may break glass. `Game` empties the list every frame.
#[derive(Copy, Clone, Debug)]
pub enum Knock {
    Blow { at: Vec3, radius: f32 },
    Shot { from: Vec3, dir: Vec3, reach: f32 },
}

pub const MAX_KNOCKS: usize = 64;

pub struct AmoebaGame {
    pub active: bool,
    pub elapsed: f32,
    /// Space-to-lake meteorite intro cinematic timer (`None` once gameplay starts).
    pub intro: Option<f32>,
    pub impact_done: bool,
    /// Player avatar (Alpha Amoeba) world position on surface or inside nest.
    pub pos: Vec2,
    pub nest_pos: Vec2,
    pub vel: Vec2,
    pub yaw: f32,
    pub jump_y: f32,
    pub jump_vy: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub stage: u8,
    pub layer: Layer,
    /// RTS command view toggle (`V`).
    pub rts: bool,
    pub rts_focus: Vec2,
    pub rts_zoom: f32,
    pub drag_start: Option<Vec2>,
    pub capture_order: bool,
    /// Currently possessed infected human (`Some(human_idx)`), or `None` when controlling Alpha Amoeba.
    pub possessed: Option<usize>,
    /// Human currently dragged by the player toward a tunnel mouth.
    pub dragging: Option<usize>,
    /// Biomass accumulator & lifetime total.
    pub biomass: f32,
    pub total_biomass: f32,
    pub dna: Dna,
    /// Underground nest state.
    pub nest_built: bool,
    pub heart_hp: f32,
    pub heart_max_hp: f32,
    pub tunnels: Vec<Tunnel>,
    pub creep: Vec<CreepPatch>,
    pub spores: Vec<SporeCloud>,
    /// Living valley entities.
    pub wildlife: Vec<Wildlife>,
    pub humans: Vec<Human>,
    pub units: Vec<ChimeraUnit>,
    /// Town & military escalation (`0.0..=100.0`).
    pub alert: f32,
    pub police_dispatched: bool,
    pub military_arrived: bool,
    pub truck_pos: Option<Vec2>,
    /// Unit under direct control. Never at the same time as `possessed`: read both with `body()`.
    pub driven: Option<usize>,
    pub view: View,
    /// Height of the middle of the Alpha over the sea level while it swims (0 is the surface of the lake).
    pub swim_y: f32,
    pub corpses: Vec<Corpse>,
    pub phase: Phase,
    pub knocks: Vec<Knock>,
    /// UI state.
    pub menu_open: bool,
    pub notice: StackText<96>,
    pub notice_timer: f32,
    pub outcome: Outcome,
    /// Orbiting background asteroids for the space opening shot.
    space_rocks: Vec<(Vec3, f32, f32)>,
    prev_right: bool,
}

impl Default for AmoebaGame {
    fn default() -> Self {
        Self {
            active: false,
            elapsed: 0.0,
            intro: None,
            impact_done: false,
            pos: START,
            nest_pos: Vec2::new(NEST_POS.x, NEST_POS.z + 5.0),
            vel: Vec2::ZERO,
            yaw: 0.72,
            jump_y: 0.0,
            jump_vy: 0.0,
            hp: 90.0,
            max_hp: 90.0,
            stage: 1,
            layer: Layer::Surface,
            rts: false,
            rts_focus: START,
            rts_zoom: 34.0,
            drag_start: None,
            capture_order: false,
            possessed: None,
            dragging: None,
            biomass: 0.0,
            total_biomass: 0.0,
            dna: Dna::default(),
            nest_built: false,
            heart_hp: 500.0,
            heart_max_hp: 500.0,
            tunnels: Vec::new(),
            creep: Vec::new(),
            spores: Vec::new(),
            wildlife: Vec::new(),
            humans: Vec::new(),
            units: Vec::new(),
            alert: 0.0,
            police_dispatched: false,
            military_arrived: false,
            truck_pos: None,
            driven: None,
            view: View::Third,
            swim_y: -0.32,
            corpses: Vec::new(),
            phase: Phase::Origin,
            knocks: Vec::new(),
            menu_open: false,
            notice: StackText::new(),
            notice_timer: 0.0,
            outcome: Outcome::Playing,
            space_rocks: Vec::new(),
            prev_right: false,
        }
    }
}

impl AmoebaGame {
    /// Resets the valley and launches the space-to-lake meteorite intro cinematic.
    pub fn start(&mut self, play_intro: bool) {
        *self = Self::default();
        self.active = true;
        self.intro = play_intro.then_some(0.0);
        self.impact_done = !play_intro;
        self.pos = START;
        self.rts_focus = START;
        self.yaw = (BARN - START).x.atan2((BARN - START).y);
        self.tunnels.reserve(8);
        self.creep.reserve(16);
        self.spores.reserve(32);
        self.wildlife.reserve(48);
        self.humans.reserve(32);
        self.units.reserve(32);
        self.space_rocks.reserve(34);
        self.corpses.reserve(MAX_CORPSES);
        self.knocks.reserve(MAX_KNOCKS);

        // Background asteroids for the orbital meteorite shot
        for k in 0..34 {
            let a = k as f32 * 2.399;
            let dist = 26.0 + (k as f32 * 7.3) % 160.0;
            let p = Vec3::new(
                a.cos() * dist,
                1430.0 + ((k * 17) as f32 % 90.0) - 45.0,
                -40.0 + (k as f32 * 13.0) % 240.0,
            );
            self.space_rocks.push((p, 1.4 + (k % 5) as f32 * 1.1, a));
        }

        self.seed_ecosystem();
        self.push_notice("DEVOUR FISH, FROGS & INSECTS IN THE LAKE TO EVOLVE");
    }

    fn seed_ecosystem(&mut self) {
        // 1. Lake fish (swimming schools inside the lake)
        for k in 0..12 {
            let a = k as f32 / 12.0 * TAU + 0.3;
            let r = 6.5 + (k % 3) as f32 * 4.5;
            let p = LAKE + Vec2::from_angle(a) * r;
            self.wildlife.push(Wildlife {
                kind: WildlifeKind::Fish,
                pos: p,
                home: p,
                yaw: a + PI * 0.5,
                phase: k as f32 * 0.7,
                alive: true,
                respawn: 0.0,
            });
        }
        // 2. Frogs hopping right along the lake shoreline
        for k in 0..8 {
            let a = k as f32 / 8.0 * TAU + 0.15;
            let p = LAKE + Vec2::from_angle(a) * 23.2;
            self.wildlife.push(Wildlife {
                kind: WildlifeKind::Frog,
                pos: p,
                home: p,
                yaw: a,
                phase: k as f32 * 1.1,
                alive: true,
                respawn: 0.0,
            });
        }
        // 3. Insects buzzing near reeds and between the lake and barn
        for k in 0..8 {
            let a = -0.3 + k as f32 * 0.45;
            let p = LAKE + Vec2::from_angle(a) * (25.5 + (k % 2) as f32 * 3.5);
            self.wildlife.push(Wildlife {
                kind: WildlifeKind::Insect,
                pos: p,
                home: p,
                yaw: a,
                phase: k as f32 * 1.9,
                alive: true,
                respawn: 0.0,
            });
        }
        // 4. Edible marsh plants & fungi around the lake edge
        for k in 0..10 {
            let a = k as f32 / 10.0 * TAU + 0.5;
            let p = LAKE + Vec2::from_angle(a) * (24.5 + (k % 3) as f32 * 2.2);
            self.wildlife.push(Wildlife {
                kind: WildlifeKind::Plant,
                pos: p,
                home: p,
                yaw: a,
                phase: k as f32 * 0.4,
                alive: true,
                respawn: 0.0,
            });
        }
        // 5. Farm dog & cows near the barn and corral
        self.wildlife.push(Wildlife {
            kind: WildlifeKind::Dog,
            pos: BARN + Vec2::new(-4.0, -7.0),
            home: BARN + Vec2::new(-4.0, -7.0),
            yaw: -2.2,
            phase: 0.0,
            alive: true,
            respawn: 0.0,
        });
        for (x, z) in [(-8.5, -14.5), (-6.5, -12.0)] {
            let p = Vec2::new(x, z);
            self.wildlife.push(Wildlife {
                kind: WildlifeKind::Cow,
                pos: p,
                home: p,
                yaw: 0.5,
                phase: x,
                alive: true,
                respawn: 0.0,
            });
        }

        // 6. Farmers beside the barn and farmhouse
        let mut seed = 0usize;
        let mut add_human = |role: HumanRole, p: Vec2| {
            seed += 1;
            self.humans.push(Human {
                role,
                pos: p,
                home: p,
                yaw: (seed as f32 * 1.7) % TAU,
                hp: role.max_hp(),
                phase: seed as f32,
                speed: 0.0,
                fire_cd: 0.4,
                state: HumanState::Alive,
                seed,
                alert_seen: false,
            });
        };
        for &p in &FARMERS {
            add_human(HumanRole::Farmer, p);
        }

        // 7. Outlying rural resident & town civilians
        for &p in &CIVILIANS {
            add_human(HumanRole::Civilian, p);
        }

        // 8. Town police officers near the station & main street
        for &p in &OFFICERS {
            add_human(HumanRole::Police, p);
        }
    }

    /// Who the player controls.
    pub fn body(&self) -> Body {
        match (self.driven, self.possessed) {
            (Some(u), _) => Body::Unit(u),
            (_, Some(h)) => Body::Host(h),
            _ => Body::Alpha,
        }
    }

    /// Tells the glass around about a blow. Without room it is lost.
    pub fn knock(&mut self, k: Knock) {
        if self.knocks.len() < MAX_KNOCKS {
            self.knocks.push(k);
        }
    }

    /// Leaves something to eat where somebody fell. Without room, in place of the oldest.
    pub fn leave_corpse(&mut self, kind: CorpseKind, pos: Vec3, yaw: f32) {
        if self.corpses.len() >= MAX_CORPSES {
            if let Some(old) = (0..self.corpses.len()).max_by(|&a, &b| self.corpses[a].age.total_cmp(&self.corpses[b].age)) {
                self.corpses.swap_remove(old);
            }
        }
        self.corpses.push(Corpse { kind, pos, yaw, age: 0.0, meat: 1.0 });
    }

    pub fn push_notice(&mut self, msg: &str) {
        self.notice.clear();
        let _ = write!(self.notice, "{msg}");
        self.notice_timer = 4.2;
    }

    /// Counts abducted humans glued to the underground nest walls.
    pub fn wall_victims(&self) -> usize {
        self.humans.iter().filter(|h| matches!(h.state, HumanState::Cocooned { .. })).count()
    }

    /// Counts living infected humans under player control.
    pub fn infected_humans(&self) -> usize {
        self.humans.iter().filter(|h| matches!(h.state, HumanState::Infected { .. })).count()
    }

    /// Counts active chimera swarm units.
    pub fn alive_units(&self) -> usize {
        self.units.iter().filter(|u| u.alive).count()
    }

    /// Counts remaining uninfected human defenders/civilians.
    pub fn alive_humans(&self) -> usize {
        self.humans.iter().filter(|h| matches!(h.state, HumanState::Alive | HumanState::Grabbed(_))).count()
    }

    /// Main per-frame simulation update.
    pub fn update(
        &mut self,
        dt: f32,
        input: &InputState,
        camera: &mut TacticalCamera,
        world: &mut World,
        ordnance: &mut Ordnance,
        sound: &mut Soundscape,
        screen_w: f32,
        screen_h: f32,
    ) {
        if !self.active {
            return;
        }
        self.elapsed += dt;
        if self.notice_timer > 0.0 {
            self.notice_timer = (self.notice_timer - dt).max(0.0);
        }

        // 1. Opening Meteorite-from-Space Cinematic
        if let Some(t) = self.intro {
            self.update_intro(t, dt, input, camera, ordnance, sound);
            return;
        }

        camera.cinematic = None;
        if self.outcome != Outcome::Playing {
            self.update_camera(dt, input, camera);
            return;
        }

        // 2. Global hotkeys
        if input.is_key_just_pressed(KeyCode::KeyB) {
            self.menu_open = !self.menu_open;
        }
        if input.is_key_just_pressed(KeyCode::KeyV) {
            self.rts = !self.rts;
            if self.rts {
                let p = self.controlled_world_pos();
                self.rts_focus = Vec2::new(p.x, p.z);
            }
        }
        if input.is_key_just_pressed(KeyCode::Tab) {
            if self.nest_built {
                self.layer = match self.layer {
                    Layer::Surface => Layer::Nest,
                    Layer::Nest => Layer::Surface,
                };
                self.rts_focus = if self.layer == Layer::Nest {
                    Vec2::new(NEST_POS.x, NEST_POS.z)
                } else {
                    self.pos
                };
            } else {
                self.push_notice("DIG AN UNDERGROUND NEST FIRST (N, 15 BIOMASS)");
            }
        }
        if input.is_key_just_pressed(KeyCode::KeyN) && self.layer == Layer::Surface {
            let at = self.surface_actor_pos();
            self.dig_tunnel(at, sound);
        }
        if input.is_key_just_pressed(KeyCode::KeyG) {
            self.capture_order = !self.capture_order;
            self.push_notice(if self.capture_order {
                "RTS ORDER MODE: CAPTURE ALIVE (DRAG TO NEST WALL)"
            } else {
                "RTS ORDER MODE: ATTACK & INFECT"
            });
        }
        if input.is_key_just_pressed(KeyCode::KeyR) && self.possessed.is_some() {
            self.possessed = None;
            self.push_notice("RETURNED TO ALPHA AMOEBA BODY");
        }

        // Nest Evolution Menu quick keys (1..7) when menu is open
        if self.menu_open {
            if input.is_key_just_pressed(KeyCode::Digit1) {
                let at = self.surface_actor_pos();
                self.dig_tunnel(at, sound);
            } else if input.is_key_just_pressed(KeyCode::Digit2) {
                self.spawn_unit(UnitKind::Leaper, sound);
            } else if input.is_key_just_pressed(KeyCode::Digit3) {
                self.spawn_unit(UnitKind::Abductor, sound);
            } else if input.is_key_just_pressed(KeyCode::Digit4) {
                self.spawn_unit(UnitKind::Spitter, sound);
            } else if input.is_key_just_pressed(KeyCode::Digit5) {
                self.spawn_unit(UnitKind::Brute, sound);
            } else if input.is_key_just_pressed(KeyCode::Digit6) {
                self.cycle_wall_mode();
            } else if input.is_key_just_pressed(KeyCode::Digit7) {
                if self.dna.fireproof {
                    self.push_notice("FIRE-RESISTANT MUCUS ALREADY EVOLVED");
                } else if !self.dna.aquatic {
                    self.push_notice("EAT LAKE FISH FIRST (AQUATIC DNA)");
                } else if self.biomass < COST_FIREPROOF {
                    self.push_notice("NEED 30 BIOMASS FOR FIRE-RESISTANT MUCUS");
                } else {
                    self.biomass -= COST_FIREPROOF;
                    self.dna.fireproof = true;
                    self.push_notice("EVOLVED FIRE-RESISTANT MUCUS (-60% FLAMETHROWER DAMAGE)");
                }
            }
        }

        // 3. Player 3rd-person or RTS control
        if self.rts {
            self.update_rts_controls(dt, input, camera, world, screen_w, screen_h);
        } else {
            self.update_avatar_controls(dt, input, camera, world, sound);
        }

        // 4. Simulate valley ecosystem, nest walls, units, humans, spores & military escalation
        self.update_wildlife(dt, world);
        self.update_nest_and_creep(dt, sound);
        self.update_units(dt, world, sound);
        self.update_humans_and_military(dt, world, ordnance, sound);
        self.update_spores(dt);
        self.update_escalation(world, sound);
        self.check_outcome();

        // 5. Camera framing
        self.update_camera(dt, input, camera);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn intro_progresses_from_space_to_lake_and_devouring_unlocks_dna() {
        set_ground_profile(GroundProfile::Amoeba);
        let mut g = AmoebaGame::default();
        g.start(true);
        assert!(g.space().is_some());
        g.intro = Some(FALL_END - 0.5);
        assert!(g.space().is_none());
        g.skip_intro();
        assert!(!g.intro_active());

        // Move next to a fish and devour it
        let fish_pos = g.wildlife[0].pos;
        g.pos = fish_pos;
        let mut sound = Soundscape::new();
        g.try_devour_or_abduct(&mut sound, true);
        assert!(g.dna.aquatic);
        assert!(g.biomass >= WildlifeKind::Fish.biomass());
    }

    #[test]
    fn nest_wall_abduction_drains_biomass_and_spawns_units() {
        set_ground_profile(GroundProfile::Amoeba);
        let world = World::generate(MapId::Amoeba);
        let mut g = AmoebaGame::default();
        g.start(false);
        g.biomass = 80.0;
        g.total_biomass = 80.0;
        g.dna.frog = true;
        g.dna.insect = true;
        let mut sound = Soundscape::new();
        assert!(g.dig_tunnel(BARN, &mut sound));
        assert!(g.nest_built);
        assert!(g.cocoon_on_wall(0, &mut sound));
        assert_eq!(g.wall_victims(), 1);
        assert!(g.dna.human);

        let before = g.biomass;
        g.update_nest_and_creep(2.0, &mut sound);
        assert!(g.biomass > before);
        assert!(g.spawn_unit(UnitKind::Abductor, &mut sound));
        assert_eq!(g.alive_units(), 1);
        let _ = world;
    }

    #[test]
    fn possession_and_military_escalation_work() {
        set_ground_profile(GroundProfile::Amoeba);
        let mut world = World::generate(MapId::Amoeba);
        let mut g = AmoebaGame::default();
        g.start(false);
        let farmer_pos = g.humans[0].pos;
        g.pos = farmer_pos;
        let mut sound = Soundscape::new();
        g.try_possess_nearby(&mut sound);
        assert_eq!(g.possessed, Some(0));
        assert!(matches!(g.humans[0].state, HumanState::Infected { covert: true, .. }));

        g.alert = 85.0;
        g.update_escalation(&mut world, &mut sound);
        assert!(g.military_arrived);
        assert!(world.alarm);
        assert!(g.humans.iter().any(|h| h.role == HumanRole::Flamer));
    }
}
