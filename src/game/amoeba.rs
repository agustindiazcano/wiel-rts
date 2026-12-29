//! CHIMERA OUTBREAK (playable organism PoC):
//! Start with a space-to-lake meteorite cinematic, emerge as an aquatic amoeba in a clear lake,
//! devour fish/frogs/insects/plants to build biomass and absorb DNA, dig an underground nest,
//! abduct humans and glue them to the cavern walls in resin, possess enemies covertly or unleash
//! their mutated infected versions, and command a growing chimera swarm in RTS view (`V`) as the
//! valley escalates from farmstead -> town -> military intervention with flamethrowers.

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
use crate::game::world::amoeba::{ARENA, CONVOY_ENTRY, START, TOWN_CENTER};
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
        add_human(HumanRole::Farmer, BARN + Vec2::new(1.5, -6.5));
        add_human(HumanRole::Farmer, Vec2::new(-27.0, -1.5));

        // 7. Outlying rural resident & town civilians
        for p in [
            Vec2::new(-14.0, 26.0),
            Vec2::new(10.0, 25.0),
            Vec2::new(18.0, 20.0),
            Vec2::new(13.0, 35.0),
            Vec2::new(22.0, 37.0),
            Vec2::new(11.0, 44.0),
            Vec2::new(21.0, 46.0),
            Vec2::new(15.0, 52.0),
            Vec2::new(24.0, 12.0),
            Vec2::new(44.0, 22.0),
            Vec2::new(46.0, 34.0),
            Vec2::new(42.0, 12.0),
        ] {
            add_human(HumanRole::Civilian, p);
        }

        // 8. Town police officers near the station & main street
        for p in [Vec2::new(22.0, 55.0), Vec2::new(16.0, 46.0), Vec2::new(16.0, 28.0)] {
            add_human(HumanRole::Police, p);
        }
    }

    pub fn push_notice(&mut self, msg: &str) {
        self.notice.clear();
        let _ = write!(self.notice, "{msg}");
        self.notice_timer = 4.2;
    }

    /// Returns space-sky planet angular radius while the opening shot is still in orbit.
    pub fn space(&self) -> Option<f32> {
        let t = self.intro?;
        (t < SPACE_END).then(|| {
            let k = (t / SPACE_END).clamp(0.0, 1.0);
            0.34 + 0.60 * k * k
        })
    }

    pub fn intro_active(&self) -> bool {
        self.intro.is_some()
    }

    pub fn skip_intro(&mut self) {
        self.intro = None;
        self.impact_done = true;
    }

    /// World position of the currently controlled body (Alpha Amoeba or possessed host).
    pub fn controlled_world_pos(&self) -> Vec3 {
        if self.layer == Layer::Nest {
            return Vec3::new(self.nest_pos.x, NEST_POS.y + 0.4 + self.jump_y, self.nest_pos.y);
        }
        if let Some(h_idx) = self.possessed {
            if let Some(h) = self.humans.get(h_idx) {
                return Vec3::new(h.pos.x, amoeba_height(h.pos.x, h.pos.y).max(0.0), h.pos.y);
            }
        }
        let ground = amoeba_height(self.pos.x, self.pos.y);
        let y = if lake_dist(self.pos.x, self.pos.y) < 0.96 {
            (-0.32f32).max(ground + 0.35) + self.jump_y
        } else {
            ground + 0.25 + self.jump_y
        };
        Vec3::new(self.pos.x, y, self.pos.y)
    }

    /// Current evolution stage (`1..=3`) derived from lifetime biomass and absorbed DNA.
    fn refresh_stage(&mut self) {
        let next = if self.total_biomass >= 95.0 || (self.dna.human && self.total_biomass >= 65.0) {
            3
        } else if self.total_biomass >= 30.0 || self.dna.frog || self.dna.beast {
            2
        } else {
            1
        };
        if next > self.stage {
            self.stage = next;
            self.max_hp = match next {
                2 => 145.0,
                3 => 230.0,
                _ => 90.0,
            };
            self.hp = (self.hp + 45.0).min(self.max_hp);
            let msg = if next == 2 {
                "EVOLVED TO STAGE II: AMPHIBIOUS STALKER — PRESS N TO DIG UNDERGROUND NEST"
            } else {
                "EVOLVED TO STAGE III: APEX CHIMERA — ABDUCT, POSSESS & CONSUME THE TOWN"
            };
            self.push_notice(msg);
        }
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

    /// First unoccupied wall alcove (`0..MAX_WALL_SLOTS`).
    fn free_wall_slot(&self) -> Option<usize> {
        (0..MAX_WALL_SLOTS).find(|&s| {
            !self
                .humans
                .iter()
                .any(|h| matches!(h.state, HumanState::Cocooned { slot, .. } if slot == s))
        })
    }

    /// Nearest tunnel mouth to `p`.
    fn nearest_tunnel(&self, p: Vec2) -> Option<(usize, f32)> {
        self.tunnels
            .iter()
            .enumerate()
            .map(|(i, t)| (i, t.pos.distance(p)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Digs the initial underground nest or adds a new surface tunnel mouth.
    pub fn dig_tunnel(&mut self, at: Vec2, sound: &mut Soundscape) -> bool {
        if !self.nest_built {
            if self.biomass < COST_NEST {
                self.push_notice("NEED 15 BIOMASS TO DIG UNDERGROUND NEST");
                return false;
            }
            self.biomass -= COST_NEST;
            self.nest_built = true;
            let place = if lake_dist(at.x, at.y) < 0.85 {
                LAKE + (BARN - LAKE).normalize_or(Vec2::X) * 23.5
            } else {
                at
            };
            self.tunnels.push(Tunnel { pos: place, label: "LAKE NEST" });
            self.creep.push(CreepPatch { pos: place, radius: 1.5, max_radius: 7.0 });
            sound.play(Sfx::Boom, Vec3::new(place.x, 0.0, place.y));
            self.push_notice("UNDERGROUND NEST BUILT! TAB: ENTER NEST | B: SPAWN UNITS");
            return true;
        }
        if self.tunnels.len() >= 5 {
            self.push_notice("MAXIMUM 5 TUNNEL MOUTHS REACHED");
            return false;
        }
        if self.biomass < COST_TUNNEL {
            self.push_notice("NEED 18 BIOMASS TO DIG NEW TUNNEL MOUTH");
            return false;
        }
        if self.tunnels.iter().any(|t| t.pos.distance(at) < 12.0) {
            self.push_notice("TOO CLOSE TO AN EXISTING TUNNEL MOUTH");
            return false;
        }
        self.biomass -= COST_TUNNEL;
        let label = if at.distance(BARN) < 15.0 {
            "BARN TUNNEL"
        } else if at.y > 28.0 {
            "TOWN TUNNEL"
        } else {
            "VALLEY TUNNEL"
        };
        self.tunnels.push(Tunnel { pos: at, label });
        self.creep.push(CreepPatch { pos: at, radius: 1.4, max_radius: 6.5 });
        sound.play(Sfx::Boom, Vec3::new(at.x, 0.0, at.y));
        self.push_notice("NEW TUNNEL MOUTH OPENED — CONNECTED TO UNDERGROUND NEST");
        true
    }

    /// Spawns a chimera unit from the nest/nearest tunnel mouth.
    pub fn spawn_unit(&mut self, kind: UnitKind, sound: &mut Soundscape) -> bool {
        if !self.nest_built {
            self.push_notice("DIG YOUR UNDERGROUND NEST FIRST (N OR B -> 1)");
            return false;
        }
        let unlocked = match kind {
            UnitKind::Leaper => self.dna.frog || self.dna.aquatic,
            UnitKind::Abductor => self.dna.insect || self.dna.beast || self.dna.human,
            UnitKind::Spitter => self.dna.flora,
            UnitKind::Brute => self.dna.beast,
        };
        if !unlocked {
            let need = match kind {
                UnitKind::Leaper => "EAT FISH OR FROGS FIRST (AQUATIC/FROG DNA)",
                UnitKind::Abductor => "EAT INSECTS OR FARM DOG FIRST (INSECT/BEAST DNA)",
                UnitKind::Spitter => "ABSORB LAKE PLANTS FIRST (FLORA DNA)",
                UnitKind::Brute => "DEVOUR COWS OR DOG FIRST (BEAST DNA)",
            };
            self.push_notice(need);
            return false;
        }
        let cost = kind.cost();
        if self.biomass < cost {
            self.push_notice("NOT ENOUGH BIOMASS TO INCUBATE THIS STRAIN");
            return false;
        }
        let pop_cap = 10 + if self.dna.human { 10 } else { 0 } + self.wall_victims() * 2;
        if self.alive_units() >= pop_cap {
            self.push_notice("HIVE CAP REACHED — ABDUCT MORE HUMANS TO EXPAND");
            return false;
        }
        self.biomass -= cost;
        let spawn_at = self
            .tunnels
            .last()
            .map(|t| t.pos + Vec2::from_angle(self.elapsed * 3.1) * 2.2)
            .unwrap_or(self.pos);
        self.units.push(ChimeraUnit {
            kind,
            pos: spawn_at,
            yaw: self.yaw,
            hp: kind.max_hp(),
            phase: 0.0,
            alive: true,
            selected: true,
            order: None,
            capture_mode: kind == UnitKind::Abductor,
            carrying: None,
            attack_cd: 0.0,
        });
        sound.play(Sfx::XenoAttack, Vec3::new(spawn_at.x, 0.5, spawn_at.y));
        self.push_notice(match kind {
            UnitKind::Leaper => "INCUBATED AMPHIBIOUS LEAPER",
            UnitKind::Abductor => "INCUBATED ABDUCTOR STALKER (CAPTURES HUMANS ALIVE)",
            UnitKind::Spitter => "INCUBATED SPORE SPITTER",
            UnitKind::Brute => "INCUBATED CHIMERA BRUTE",
        });
        true
    }

    /// Glues human `h_idx` onto a free wall alcove inside the underground nest.
    pub fn cocoon_on_wall(&mut self, h_idx: usize, sound: &mut Soundscape) -> bool {
        let Some(slot) = self.free_wall_slot() else {
            self.push_notice("ALL 8 NEST WALL SLOTS ARE FULL");
            return false;
        };
        if let Some(h) = self.humans.get_mut(h_idx) {
            let (slot_pos, slot_yaw) = cocoon_slot(slot);
            h.pos = Vec2::new(slot_pos.x, slot_pos.z);
            h.yaw = slot_yaw;
            h.state = HumanState::Cocooned { slot, mode: WallMode::Drain, timer: 0.0 };
            self.dna.human = true;
            self.alert = (self.alert + 4.0).min(100.0);
            self.refresh_stage();
            sound.play(Sfx::XenoAttack, slot_pos);
            self.push_notice("HUMAN GLUED TO NEST WALL! TAB TO INSPECT | B->6 CHANGE FATE");
            true
        } else {
            false
        }
    }

    /// Cycles fate (`Drain` -> `Incubate` -> `Infiltrate`) for wall-cocooned humans.
    pub fn cycle_wall_mode(&mut self) {
        let mut switched = None;
        for h in &mut self.humans {
            if let HumanState::Cocooned { mode, timer, .. } = &mut h.state {
                *mode = mode.next();
                *timer = 0.0;
                switched = Some(*mode);
            }
        }
        if let Some(m) = switched {
            let mut msg = StackText::<96>::new();
            let _ = write!(msg, "WALL PRISONERS SET TO: {}", m.label());
            self.notice = msg;
            self.notice_timer = 3.5;
        } else {
            self.push_notice("NO HUMANS GLUED TO THE NEST WALLS YET");
        }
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

    fn surface_actor_pos(&self) -> Vec2 {
        self.possessed
            .and_then(|i| self.humans.get(i))
            .map(|h| h.pos)
            .unwrap_or(self.pos)
    }

    fn update_intro(
        &mut self,
        t0: f32,
        dt: f32,
        input: &InputState,
        camera: &mut TacticalCamera,
        ordnance: &mut Ordnance,
        sound: &mut Soundscape,
    ) {
        if input.is_key_just_pressed(KeyCode::Space) || input.is_key_just_pressed(KeyCode::Enter) {
            self.skip_intro();
            return;
        }
        let t = t0 + dt;
        if t >= INTRO_END {
            self.skip_intro();
            return;
        }
        self.intro = Some(t);

        if t < SPACE_END {
            // Phase 1: Orbital view tracking the blazing meteorite toward the planet
            let k = t / SPACE_END;
            let rock = Vec3::new(0.0, 1450.0 - k * 28.0, 20.0 + k * 140.0);
            let eye = rock + Vec3::new(11.0 - k * 4.5, 4.5 - k * 1.5, -14.0);
            camera.cinematic = Some((eye, rock + Vec3::new(-3.0, -4.0, 26.0)));
            camera.add_shake(0.04 + 0.08 * k, 0.1);
        } else if t < FALL_END {
            // Phase 2: Meteorite streaking down across the starry valley sky over the lake & barn
            let k = (t - SPACE_END) / (FALL_END - SPACE_END);
            let meteor = self.meteor_pos(t);
            let eye = Vec3::new(BARN.x + 14.0, 5.5 + k * 2.0, BARN.y - 24.0);
            let look = meteor.lerp(Vec3::new(IMPACT.x, 22.0 * (1.0 - k), IMPACT.y), 0.25);
            camera.cinematic = Some((eye, look));
            camera.add_shake(0.05 + 0.18 * k * k, 0.12);
        } else {
            // Phase 3: Crisp water impact splash -> camera glides down to the emerging aquatic creature
            if !self.impact_done {
                self.impact_done = true;
                let hit = Vec3::new(IMPACT.x, 0.2, IMPACT.y);
                ordnance.burst(hit, 2.0);
                sound.play(Sfx::Boom, hit);
                camera.add_shake(0.65, 0.4);
            }
            let k = ((t - FALL_END) / (INTRO_END - FALL_END)).clamp(0.0, 1.0);
            let s = k * k * (3.0 - 2.0 * k);
            let from = Vec3::new(LAKE.x + 22.0, 9.5, LAKE.y + 14.0);
            let to = Vec3::new(START.x + 6.5, 4.8, START.y - 7.5);
            let eye = from.lerp(to, s);
            let target = Vec3::new(IMPACT.x, 0.2, IMPACT.y).lerp(Vec3::new(START.x, 0.1, START.y), s);
            camera.cinematic = Some((eye, target));
        }
    }

    fn meteor_pos(&self, t: f32) -> Vec3 {
        if t < SPACE_END {
            let k = (t / SPACE_END).clamp(0.0, 1.0);
            Vec3::new(0.0, 1450.0 - k * 28.0, 20.0 + k * 140.0)
        } else {
            let k = ((t - SPACE_END) / (FALL_END - SPACE_END)).clamp(0.0, 1.0);
            let start = Vec3::new(IMPACT.x + 115.0, 175.0, IMPACT.y + 85.0);
            let end = Vec3::new(IMPACT.x, -0.5, IMPACT.y);
            start.lerp(end, k * k * 0.4 + k * 0.6)
        }
    }

    fn update_avatar_controls(
        &mut self,
        dt: f32,
        input: &InputState,
        camera: &TacticalCamera,
        world: &World,
        sound: &mut Soundscape,
    ) {
        let mut dir = Vec2::ZERO;
        let fwd = camera.forward_xz().normalize_or(Vec2::Y);
        let right = Vec2::new(-fwd.y, fwd.x);
        if input.is_key_down(KeyCode::KeyW) || input.is_key_down(KeyCode::ArrowUp) {
            dir += fwd;
        }
        if input.is_key_down(KeyCode::KeyS) || input.is_key_down(KeyCode::ArrowDown) {
            dir -= fwd;
        }
        if input.is_key_down(KeyCode::KeyD) || input.is_key_down(KeyCode::ArrowRight) {
            dir += right;
        }
        if input.is_key_down(KeyCode::KeyA) || input.is_key_down(KeyCode::ArrowLeft) {
            dir -= right;
        }
        let move_dir = dir.normalize_or_zero();

        // Jump / frog leap
        if input.is_key_just_pressed(KeyCode::Space) && self.jump_y <= 0.01 {
            self.jump_vy = if self.dna.frog { 9.6 } else { 5.4 };
            sound.play(Sfx::StepWater, self.controlled_world_pos());
        }
        self.jump_vy -= 18.0 * dt;
        self.jump_y = (self.jump_y + self.jump_vy * dt).max(0.0);
        if self.jump_y <= 0.0 {
            self.jump_vy = 0.0;
        }

        // Layer: Inside Underground Nest
        if self.layer == Layer::Nest {
            let spd = 6.5;
            self.nest_pos += move_dir * spd * dt;
            let rel = self.nest_pos - Vec2::new(NEST_POS.x, NEST_POS.z);
            if rel.length() > NEST_RADIUS - 2.2 {
                self.nest_pos = Vec2::new(NEST_POS.x, NEST_POS.z) + rel.normalize() * (NEST_RADIUS - 2.2);
            }
            if move_dir.length_squared() > 0.01 {
                self.yaw = move_dir.x.atan2(move_dir.y);
            }
            // Press E near a wall prisoner to cycle their fate, or near center exit to return to surface
            if input.is_key_just_pressed(KeyCode::KeyE) {
                let near_victim = self.humans.iter_mut().find(|h| {
                    matches!(h.state, HumanState::Cocooned { .. }) && h.pos.distance(self.nest_pos) < 3.4
                });
                if let Some(h) = near_victim {
                    if let HumanState::Cocooned { mode, timer, .. } = &mut h.state {
                        *mode = mode.next();
                        *timer = 0.0;
                        let mut msg = StackText::<96>::new();
                        let _ = write!(msg, "WALL PRISONER SET TO: {}", mode.label());
                        self.notice = msg;
                        self.notice_timer = 3.2;
                    }
                } else {
                    self.layer = Layer::Surface;
                    self.push_notice("EMERGED TO VALLEY SURFACE");
                }
            }
            return;
        }

        // Layer: Surface — either possessing an infected human OR controlling Alpha Amoeba
        if let Some(h_idx) = self.possessed {
            if let Some(h) = self.humans.get_mut(h_idx) {
                if let HumanState::Infected { covert, mutated, .. } = h.state {
                    let spd = if mutated { 7.6 } else { 4.8 };
                    let next = world.resolve_circle(h.pos + move_dir * spd * dt, 0.45);
                    h.pos = next.clamp(Vec2::splat(-ARENA + 2.0), Vec2::splat(ARENA - 2.0));
                    h.speed = move_dir.length() * spd;
                    if move_dir.length_squared() > 0.01 {
                        h.yaw = move_dir.x.atan2(move_dir.y);
                        h.phase += spd * 1.4 * dt;
                    }
                    // Press F to erupt from covert disguise into Mutated Infected Form!
                    if input.is_key_just_pressed(KeyCode::KeyF) && covert && !mutated {
                        h.state = HumanState::Infected { covert: false, mutated: true, selected: true, order: None };
                        h.hp = h.role.max_hp() * 1.65;
                        let hp = h.pos;
                        self.spores.push(SporeCloud { pos: hp, radius: 5.5, life: 7.0 });
                        self.alert = (self.alert + 10.0).min(100.0);
                        sound.play(Sfx::XenoAttack, Vec3::new(hp.x, 1.0, hp.y));
                        self.push_notice("MUTATED INFECTED FORM UNLEASHED!");
                        return;
                    }
                    if input.is_key_just_pressed(KeyCode::KeyE) || input.left_just_pressed {
                        let at = h.pos;
                        self.avatar_strike(at, mutated, sound);
                    }
                    return;
                }
            }
            self.possessed = None;
        }

        // Alpha Amoeba movement (fast swimmer in lake, grows faster on land as it evolves!)
        let in_water = lake_dist(self.pos.x, self.pos.y) < 0.98;
        let base_speed = if in_water {
            if self.dna.aquatic { 8.4 } else { 6.2 }
        } else {
            match self.stage {
                1 => 4.4,
                2 => 6.4,
                _ => 7.6,
            }
        };
        let drag_slow = if self.dragging.is_some() { 0.72 } else { 1.0 };
        let sprint = if input.is_key_down(KeyCode::ShiftLeft) { 1.28 } else { 1.0 };
        let target_vel = move_dir * (base_speed * drag_slow * sprint);
        self.vel += (target_vel - self.vel) * (10.0 * dt).min(1.0);
        let next = world.resolve_circle(self.pos + self.vel * dt, 0.55);
        self.pos = next.clamp(Vec2::splat(-ARENA + 2.0), Vec2::splat(ARENA - 2.0));
        if self.vel.length_squared() > 0.12 {
            self.yaw = self.vel.x.atan2(self.vel.y);
        }

        // Keep dragged human behind Alpha Amoeba & deposit into tunnel mouth when close!
        if let Some(h_idx) = self.dragging {
            let drag_pos = self.pos - Vec2::new(self.yaw.sin(), self.yaw.cos()) * 1.1;
            if let Some(h) = self.humans.get_mut(h_idx) {
                h.pos = drag_pos;
                h.yaw = self.yaw;
            }
            if let Some((_, dist)) = self.nearest_tunnel(self.pos) {
                if dist < 3.4 {
                    self.dragging = None;
                    self.cocoon_on_wall(h_idx, sound);
                }
            }
        }

        // E key: devour wildlife, grab/abduct human, drop into tunnel, or enter nest!
        if input.is_key_just_pressed(KeyCode::KeyE) || input.left_just_pressed {
            self.try_devour_or_abduct(sound, input.is_key_just_pressed(KeyCode::KeyE));
        }
        // F key: infect & possess a nearby human (or jump into an existing infected host!)
        if input.is_key_just_pressed(KeyCode::KeyF) {
            self.try_possess_nearby(sound);
        }
    }

    fn avatar_strike(&mut self, at: Vec2, mutated: bool, sound: &mut Soundscape) {
        let dmg = if mutated { 42.0 } else { 22.0 };
        let reach = if mutated { 3.2 } else { 2.4 };
        for i in 0..self.humans.len() {
            if self.possessed == Some(i) {
                continue;
            }
            if self.humans[i].state == HumanState::Alive && self.humans[i].pos.distance(at) < reach {
                self.humans[i].hp -= dmg;
                self.alert = (self.alert + 6.0).min(100.0);
                sound.play(Sfx::XenoAttack, Vec3::new(at.x, 1.0, at.y));
                if self.humans[i].hp <= 0.0 {
                    // Turn fallen victim into an infected ally!
                    self.humans[i].state = HumanState::Infected {
                        covert: false,
                        mutated: true,
                        selected: true,
                        order: None,
                    };
                    self.humans[i].hp = self.humans[i].role.max_hp() * 1.3;
                    self.biomass += 10.0;
                    self.total_biomass += 10.0;
                    self.dna.human = true;
                    self.refresh_stage();
                    self.push_notice("ENEMY CONVERTED INTO MUTATED INFECTED!");
                }
                break;
            }
        }
    }

    fn try_devour_or_abduct(&mut self, sound: &mut Soundscape, pressed_e: bool) {
        let p = self.pos;
        // 1. If already dragging, E drops or cocoons at nearest tunnel
        if let Some(h_idx) = self.dragging {
            if pressed_e {
                if let Some((_, d)) = self.nearest_tunnel(p) {
                    if d < 4.5 {
                        self.dragging = None;
                        self.cocoon_on_wall(h_idx, sound);
                        return;
                    }
                }
                if let Some(h) = self.humans.get_mut(h_idx) {
                    h.state = HumanState::Alive;
                }
                self.dragging = None;
                self.push_notice("RELEASED CAPTIVE");
            }
            return;
        }

        // 2. Devour nearby wildlife or flora!
        let mut best_w = None;
        for (i, w) in self.wildlife.iter().enumerate() {
            if w.alive && w.pos.distance(p) < 3.2 {
                best_w = Some(i);
                break;
            }
        }
        if let Some(i) = best_w {
            let w = &mut self.wildlife[i];
            w.alive = false;
            w.respawn = 24.0;
            let gain = w.kind.biomass();
            let kind = w.kind;
            let wp = w.pos;
            self.biomass += gain;
            self.total_biomass += gain;
            self.hp = (self.hp + gain * 1.2).min(self.max_hp);
            match kind {
                WildlifeKind::Fish => self.dna.aquatic = true,
                WildlifeKind::Frog => self.dna.frog = true,
                WildlifeKind::Insect => self.dna.insect = true,
                WildlifeKind::Plant => self.dna.flora = true,
                WildlifeKind::Dog | WildlifeKind::Cow => self.dna.beast = true,
            }
            sound.play(Sfx::StepWater, Vec3::new(wp.x, 0.2, wp.y));
            let mut msg = StackText::<96>::new();
            let _ = write!(msg, "DEVOURED {} (+{gain:.0} BIOMASS)", kind.label());
            self.notice = msg;
            self.notice_timer = 2.6;
            self.refresh_stage();
            return;
        }

        // 3. Ambush / abduct a nearby human (if nest built and pressed E, grab alive to glue to wall!)
        let mut best_h = None;
        for (i, h) in self.humans.iter().enumerate() {
            if h.state == HumanState::Alive && h.pos.distance(p) < 3.4 {
                best_h = Some(i);
                break;
            }
        }
        if let Some(h_idx) = best_h {
            if pressed_e && self.nest_built && self.free_wall_slot().is_some() {
                self.humans[h_idx].state = HumanState::Grabbed(None);
                self.dragging = Some(h_idx);
                self.alert = (self.alert + 3.0).min(100.0);
                sound.play(Sfx::XenoAttack, Vec3::new(p.x, 0.8, p.y));
                self.push_notice("ABDUCTING HUMAN! DRAG TO A TUNNEL MOUTH TO GLUE ON NEST WALL");
                return;
            }
            // Otherwise melee strike / devour
            let dmg = 26.0 + self.stage as f32 * 14.0;
            self.humans[h_idx].hp -= dmg;
            self.alert = (self.alert + 7.5).min(100.0);
            sound.play(Sfx::XenoAttack, Vec3::new(p.x, 0.8, p.y));
            if self.humans[h_idx].hp <= 0.0 {
                self.humans[h_idx].state = HumanState::Dead;
                self.biomass += 18.0;
                self.total_biomass += 18.0;
                self.dna.human = true;
                self.hp = (self.hp + 25.0).min(self.max_hp);
                self.refresh_stage();
                self.push_notice("CONSUMED HUMAN (+18 BIOMASS, HUMAN DNA ABSORBED)");
            }
            return;
        }

        // 4. Enter Underground Nest when standing on a tunnel mouth
        if pressed_e && self.nest_built {
            if let Some((_, d)) = self.nearest_tunnel(p) {
                if d < 3.6 {
                    self.layer = Layer::Nest;
                    self.push_notice("ENTERED UNDERGROUND NEST — E NEAR WALL TO CHANGE PRISONER FATE");
                }
            }
        }
    }

    fn try_possess_nearby(&mut self, sound: &mut Soundscape) {
        let p = self.pos;
        // 1. Jump into an already infected human nearby
        if let Some((i, _)) = self
            .humans
            .iter()
            .enumerate()
            .filter(|(_, h)| matches!(h.state, HumanState::Infected { .. }) && h.pos.distance(p) < 8.0)
            .min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p)))
        {
            self.possessed = Some(i);
            self.push_notice("POSSESSED INFECTED HOST — F TO MUTATE | R TO RETURN TO AMOEBA");
            return;
        }
        // 2. Infect & possess an alive human within close ambush range
        if let Some((i, _)) = self
            .humans
            .iter()
            .enumerate()
            .filter(|(_, h)| h.state == HumanState::Alive && h.pos.distance(p) < 3.8)
            .min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p)))
        {
            self.humans[i].state = HumanState::Infected {
                covert: true,
                mutated: false,
                selected: true,
                order: None,
            };
            self.humans[i].hp = self.humans[i].role.max_hp() * 1.25;
            self.dna.human = true;
            self.possessed = Some(i);
            self.refresh_stage();
            sound.play(Sfx::XenoAttack, Vec3::new(p.x, 1.0, p.y));
            self.push_notice("HOST INFECTED & POSSESSED! WALK COVERTLY OR PRESS F TO MUTATE");
        } else {
            self.push_notice("MOVE CLOSE TO A HUMAN TO INFECT & POSSESS (F)");
        }
    }

    fn update_rts_controls(
        &mut self,
        dt: f32,
        input: &InputState,
        camera: &TacticalCamera,
        _world: &World,
        screen_w: f32,
        screen_h: f32,
    ) {
        // Pan camera with WASD / arrows
        let mut pan = Vec2::ZERO;
        if input.is_key_down(KeyCode::KeyW) || input.is_key_down(KeyCode::ArrowUp) {
            pan.y += 1.0;
        }
        if input.is_key_down(KeyCode::KeyS) || input.is_key_down(KeyCode::ArrowDown) {
            pan.y -= 1.0;
        }
        if input.is_key_down(KeyCode::KeyD) || input.is_key_down(KeyCode::ArrowRight) {
            pan.x -= 1.0;
        }
        if input.is_key_down(KeyCode::KeyA) || input.is_key_down(KeyCode::ArrowLeft) {
            pan.x += 1.0;
        }
        let spd = self.rts_zoom * 0.95;
        if self.layer == Layer::Nest {
            let center = Vec2::new(NEST_POS.x, NEST_POS.z);
            let next = self.rts_focus + pan.normalize_or_zero() * (spd * 0.45) * dt;
            let rel = next - center;
            self.rts_focus = if rel.length() > NEST_RADIUS - 3.5 {
                center + rel.normalize() * (NEST_RADIUS - 3.5)
            } else {
                next
            };
        } else {
            self.rts_focus = (self.rts_focus + pan.normalize_or_zero() * spd * dt)
                .clamp(Vec2::splat(-ARENA), Vec2::splat(ARENA));
        }
        if input.scroll_delta.abs() > 0.01 {
            self.rts_zoom = (self.rts_zoom * 0.88f32.powf(input.scroll_delta)).clamp(14.0, 95.0);
        }

        // F1 selects all units & infected humans; F2 clears
        if input.is_key_just_pressed(KeyCode::F1) {
            for u in &mut self.units {
                u.selected = u.alive;
            }
            for h in &mut self.humans {
                if let HumanState::Infected { selected, .. } = &mut h.state {
                    *selected = true;
                }
            }
        }
        if input.is_key_just_pressed(KeyCode::F2) {
            for u in &mut self.units {
                u.selected = false;
            }
            for h in &mut self.humans {
                if let HumanState::Infected { selected, .. } = &mut h.state {
                    *selected = false;
                }
            }
        }

        // Left-click / drag box selection
        if input.left_just_pressed {
            self.drag_start = Some(input.mouse_pos);
        }
        if !input.left_down {
            if let Some(start) = self.drag_start.take() {
                let end = input.mouse_pos;
                let lo = start.min(end);
                let hi = start.max(end);
                let click = (end - start).length() < 8.0;
                for u in &mut self.units {
                    if !u.alive {
                        continue;
                    }
                    let wp = Vec3::new(u.pos.x, amoeba_height(u.pos.x, u.pos.y).max(0.0) + 0.5, u.pos.y);
                    if let Some(s) = camera.world_to_screen01(wp) {
                        let px = Vec2::new(s.x * screen_w, s.y * screen_h);
                        u.selected = if click { px.distance(end) < 30.0 } else { px.x >= lo.x && px.x <= hi.x && px.y >= lo.y && px.y <= hi.y };
                    }
                }
                for h in &mut self.humans {
                    if let HumanState::Infected { selected, .. } = &mut h.state {
                        let wp = Vec3::new(h.pos.x, 1.0, h.pos.y);
                        if let Some(s) = camera.world_to_screen01(wp) {
                            let px = Vec2::new(s.x * screen_w, s.y * screen_h);
                            *selected = if click { px.distance(end) < 30.0 } else { px.x >= lo.x && px.x <= hi.x && px.y >= lo.y && px.y <= hi.y };
                        }
                    }
                }
            }
        }

        // Right-click orders selected units & infected hosts (Shift+RMB or capture_order = Capture Alive!)
        let right_just_pressed = input.right_down && !self.prev_right;
        self.prev_right = input.right_down;
        if right_just_pressed {
            let ray = camera.screen_to_ray(input.mouse_pos.x, input.mouse_pos.y, screen_w, screen_h);
            let plane_y = if self.layer == Layer::Nest { NEST_POS.y } else { 0.0 };
            if ray.dir.y.abs() > 1e-4 {
                let t = (plane_y - ray.origin.y) / ray.dir.y;
                if t > 0.0 {
                    let hit = ray.origin + ray.dir * t;
                    let goal = Vec2::new(hit.x, hit.z).clamp(Vec2::splat(-ARENA + 2.0), Vec2::splat(ARENA - 2.0));
                    let cap = self.capture_order || input.is_key_down(KeyCode::ShiftLeft);
                    for u in &mut self.units {
                        if u.alive && u.selected {
                            u.order = Some(goal);
                            u.capture_mode = cap || u.kind == UnitKind::Abductor;
                        }
                    }
                    for h in &mut self.humans {
                        if let HumanState::Infected { selected: true, order, .. } = &mut h.state {
                            *order = Some(goal);
                        }
                    }
                }
            }
        }
    }

    fn update_wildlife(&mut self, dt: f32, world: &World) {
        for w in &mut self.wildlife {
            if !w.alive {
                w.respawn -= dt;
                if w.respawn <= 0.0 && matches!(w.kind, WildlifeKind::Fish | WildlifeKind::Frog | WildlifeKind::Insect | WildlifeKind::Plant) {
                    w.alive = true;
                    w.pos = w.home;
                }
                continue;
            }
            w.phase += dt * match w.kind {
                WildlifeKind::Fish => 4.2,
                WildlifeKind::Frog => 3.5,
                WildlifeKind::Insect => 8.5,
                WildlifeKind::Plant => 1.2,
                WildlifeKind::Dog => 5.0,
                WildlifeKind::Cow => 1.8,
            };
            match w.kind {
                WildlifeKind::Fish => {
                    let a = self.elapsed * 0.45 + w.home.x * 0.2;
                    let target = w.home + Vec2::new(a.cos() * 4.5, a.sin() * 3.8);
                    let d = target - w.pos;
                    w.pos += d.normalize_or_zero() * 2.1 * dt;
                    w.yaw = d.x.atan2(d.y);
                }
                WildlifeKind::Frog => {
                    let hop = (w.phase.sin()).max(0.0);
                    let a = (self.elapsed * 0.3 + w.home.y).sin() * 1.4;
                    let target = w.home + Vec2::from_angle(a) * 2.5;
                    let d = target - w.pos;
                    w.pos += d.normalize_or_zero() * (1.8 * hop) * dt;
                    w.yaw = d.x.atan2(d.y);
                }
                WildlifeKind::Insect => {
                    let a = self.elapsed * 1.6 + w.home.x;
                    w.pos = w.home + Vec2::new(a.cos() * 2.8, (a * 1.7).sin() * 2.4);
                    w.yaw = a + PI * 0.5;
                }
                WildlifeKind::Plant => {}
                WildlifeKind::Dog => {
                    let a = self.elapsed * 0.35;
                    let patrol = w.home + Vec2::new(a.cos() * 5.0, a.sin() * 3.5);
                    let d = patrol - w.pos;
                    w.pos = world.resolve_circle(w.pos + d.normalize_or_zero() * 2.2 * dt, 0.35);
                    w.yaw = d.x.atan2(d.y);
                }
                WildlifeKind::Cow => {
                    let a = self.elapsed * 0.12 + w.home.x;
                    let graze = w.home + Vec2::new(a.cos() * 1.8, a.sin() * 1.4);
                    let d = graze - w.pos;
                    w.pos = world.resolve_circle(w.pos + d.normalize_or_zero() * 0.6 * dt, 0.65);
                    w.yaw = d.x.atan2(d.y);
                }
            }
        }
    }

    fn update_nest_and_creep(&mut self, dt: f32, sound: &mut Soundscape) {
        // Slowly expand creep patches around tunnels
        for c in &mut self.creep {
            c.radius = (c.radius + 0.18 * dt).min(c.max_radius);
        }
        // Passive regen on creep or inside nest
        let on_creep = self.layer == Layer::Nest || self.creep.iter().any(|c| c.pos.distance(self.pos) < c.radius);
        if on_creep && self.hp < self.max_hp {
            self.hp = (self.hp + 5.0 * dt).min(self.max_hp);
        }

        // Process abducted humans glued to the cavern walls (fixed stack buffer: 0 heap allocs)
        let mut to_spawn = [(UnitKind::Leaper, Vec2::ZERO); MAX_WALL_SLOTS];
        let mut spawn_n = 0usize;
        let exit = self.tunnels.last().map(|t| t.pos).unwrap_or(START);
        for h in &mut self.humans {
            let HumanState::Cocooned { mode, timer, .. } = &mut h.state else { continue };
            *timer += dt;
            match *mode {
                WallMode::Drain => {
                    let rate = if h.role.armed() { 2.8 } else { 2.2 };
                    self.biomass += rate * dt;
                    self.total_biomass += rate * dt;
                }
                WallMode::Incubate => {
                    if *timer >= 13.0 {
                        *timer = 0.0;
                        let kind = match h.role {
                            HumanRole::Soldier | HumanRole::Flamer => UnitKind::Brute,
                            HumanRole::Police => UnitKind::Abductor,
                            _ => UnitKind::Leaper,
                        };
                        if spawn_n < MAX_WALL_SLOTS {
                            to_spawn[spawn_n] = (kind, exit + Vec2::new(1.5, 0.8));
                            spawn_n += 1;
                        }
                    }
                }
                WallMode::Infiltrate => {
                    if *timer >= 4.5 {
                        // Release host back onto the surface as a covert infected infiltrator!
                        h.pos = exit + Vec2::new(0.0, 2.0);
                        h.hp = h.role.max_hp() * 1.3;
                        h.state = HumanState::Infected {
                            covert: true,
                            mutated: false,
                            selected: true,
                            order: Some(TOWN_CENTER),
                        };
                        sound.play(Sfx::XenoAttack, Vec3::new(h.pos.x, 1.0, h.pos.y));
                    }
                }
            }
        }
        for &(kind, at) in &to_spawn[..spawn_n] {
            self.units.push(ChimeraUnit {
                kind,
                pos: at,
                yaw: 0.0,
                hp: kind.max_hp(),
                phase: 0.0,
                alive: true,
                selected: false,
                order: None,
                capture_mode: kind == UnitKind::Abductor,
                carrying: None,
                attack_cd: 0.0,
            });
            sound.play(Sfx::XenoAttack, Vec3::new(at.x, 0.5, at.y));
            self.push_notice("NEST WALL INCUBATED A NEW CHIMERA UNIT!");
        }
        self.refresh_stage();
    }

    fn update_units(&mut self, dt: f32, world: &World, sound: &mut Soundscape) {
        let mut cocoon_queue = [(0usize, 0usize); MAX_WALL_SLOTS];
        let mut cocoon_n = 0usize;
        for ui in 0..self.units.len() {
            if !self.units[ui].alive {
                continue;
            }
            self.units[ui].attack_cd = (self.units[ui].attack_cd - dt).max(0.0);
            let kind = self.units[ui].kind;
            let spd = kind.speed();

            // If carrying an abducted human, haul them straight to the nearest tunnel mouth!
            if let Some(h_idx) = self.units[ui].carrying {
                if let Some((t_idx, dist)) = self.nearest_tunnel(self.units[ui].pos) {
                    let goal = self.tunnels[t_idx].pos;
                    let d = goal - self.units[ui].pos;
                    let step = d.normalize_or_zero() * (spd * 0.78) * dt;
                    self.units[ui].pos = world.resolve_circle(self.units[ui].pos + step, 0.5);
                    self.units[ui].yaw = d.x.atan2(d.y);
                    self.units[ui].phase += spd * 1.4 * dt;
                    if let Some(h) = self.humans.get_mut(h_idx) {
                        h.pos = self.units[ui].pos - d.normalize_or_zero() * 0.9;
                    }
                    if dist < 2.8 && cocoon_n < MAX_WALL_SLOTS {
                        cocoon_queue[cocoon_n] = (ui, h_idx);
                        cocoon_n += 1;
                    }
                }
                continue;
            }

            // Pick target: nearest alive human within aggro range or order goal
            let upos = self.units[ui].pos;
            let target_h = self
                .humans
                .iter()
                .enumerate()
                .filter(|(_, h)| h.state == HumanState::Alive && h.pos.distance(upos) < 22.0)
                .min_by(|a, b| a.1.pos.distance(upos).total_cmp(&b.1.pos.distance(upos)))
                .map(|(i, h)| (i, h.pos));

            if let Some((h_idx, hpos)) = target_h {
                let d = hpos - upos;
                let dist = d.length();
                if dist > 1.8 {
                    let move_spd = if kind == UnitKind::Spitter && dist < 11.0 { 0.0 } else { spd };
                    if move_spd > 0.0 {
                        self.units[ui].pos = world.resolve_circle(upos + d.normalize_or_zero() * move_spd * dt, 0.5);
                        self.units[ui].phase += move_spd * 1.5 * dt;
                    }
                    self.units[ui].yaw = d.x.atan2(d.y);
                }
                if self.units[ui].attack_cd <= 0.0 {
                    if kind == UnitKind::Spitter && dist < 12.5 {
                        self.units[ui].attack_cd = 2.6;
                        self.spores.push(SporeCloud { pos: hpos, radius: 4.5, life: 6.5 });
                        self.humans[h_idx].hp -= 16.0;
                        self.alert = (self.alert + 2.5).min(100.0);
                    } else if dist < 2.3 {
                        self.units[ui].attack_cd = 0.85;
                        // Capture alive if Abductor / capture_mode and wall slot available!
                        if self.units[ui].capture_mode && self.nest_built && self.free_wall_slot().is_some() {
                            self.humans[h_idx].state = HumanState::Grabbed(Some(ui));
                            self.units[ui].carrying = Some(h_idx);
                            self.alert = (self.alert + 3.0).min(100.0);
                            sound.play(Sfx::XenoAttack, Vec3::new(hpos.x, 0.9, hpos.y));
                        } else {
                            let dmg = match kind {
                                UnitKind::Brute => 36.0,
                                UnitKind::Abductor => 22.0,
                                _ => 18.0,
                            };
                            self.humans[h_idx].hp -= dmg;
                            self.alert = (self.alert + 4.5).min(100.0);
                            if self.humans[h_idx].hp <= 0.0 {
                                self.humans[h_idx].state = HumanState::Dead;
                                self.biomass += 12.0;
                                self.total_biomass += 12.0;
                                self.dna.human = true;
                            }
                        }
                    }
                }
            } else if let Some(goal) = self.units[ui].order {
                let d = goal - upos;
                if d.length() > 1.4 {
                    self.units[ui].pos = world.resolve_circle(upos + d.normalize_or_zero() * spd * dt, 0.5);
                    self.units[ui].yaw = d.x.atan2(d.y);
                    self.units[ui].phase += spd * 1.5 * dt;
                } else {
                    self.units[ui].order = None;
                }
            }
        }
        for &(ui, h_idx) in &cocoon_queue[..cocoon_n] {
            self.units[ui].carrying = None;
            self.cocoon_on_wall(h_idx, sound);
        }
    }

    fn update_humans_and_military(
        &mut self,
        dt: f32,
        world: &World,
        ordnance: &mut Ordnance,
        sound: &mut Soundscape,
    ) {
        let player_visible = self.layer == Layer::Surface
            && self.possessed.is_none()
            && lake_dist(self.pos.x, self.pos.y) > 0.90;
        let fire_mult = if self.dna.fireproof { 0.40 } else { 1.0 };

        for i in 0..self.humans.len() {
            match self.humans[i].state {
                HumanState::Dead | HumanState::Grabbed(_) | HumanState::Cocooned { .. } => continue,
                HumanState::Infected { covert, mutated, order, .. } => {
                    if self.possessed == Some(i) {
                        continue;
                    }
                    // AI for unpossessed infected humans: follow RTS order or hunt nearby humans if mutated!
                    let hpos = self.humans[i].pos;
                    let spd = if mutated { 6.2 } else { 3.4 };
                    if mutated {
                        let foe = (0..self.humans.len())
                            .filter(|&j| j != i && self.humans[j].state == HumanState::Alive && self.humans[j].pos.distance(hpos) < 18.0)
                            .min_by(|&a, &b| self.humans[a].pos.distance(hpos).total_cmp(&self.humans[b].pos.distance(hpos)));
                        if let Some(j) = foe {
                            let d = self.humans[j].pos - hpos;
                            if d.length() > 1.6 {
                                self.humans[i].pos = world.resolve_circle(hpos + d.normalize_or_zero() * spd * dt, 0.45);
                                self.humans[i].yaw = d.x.atan2(d.y);
                                self.humans[i].phase += spd * 1.4 * dt;
                                self.humans[i].speed = spd;
                            } else {
                                self.humans[i].fire_cd -= dt;
                                if self.humans[i].fire_cd <= 0.0 {
                                    self.humans[i].fire_cd = 0.8;
                                    self.humans[j].hp -= 28.0;
                                    self.alert = (self.alert + 3.0).min(100.0);
                                    if self.humans[j].hp <= 0.0 {
                                        self.humans[j].state = HumanState::Infected {
                                            covert: false,
                                            mutated: true,
                                            selected: false,
                                            order: None,
                                        };
                                        self.humans[j].hp = self.humans[j].role.max_hp();
                                        self.biomass += 8.0;
                                        self.total_biomass += 8.0;
                                    }
                                }
                            }
                            continue;
                        }
                    }
                    if let Some(goal) = order {
                        let d = goal - hpos;
                        if d.length() > 1.2 {
                            self.humans[i].pos = world.resolve_circle(hpos + d.normalize_or_zero() * spd * dt, 0.45);
                            self.humans[i].yaw = d.x.atan2(d.y);
                            self.humans[i].phase += spd * 1.4 * dt;
                            self.humans[i].speed = spd;
                        } else if covert {
                            // Released infiltrator arrived in town: erupt in spores!
                            self.humans[i].state = HumanState::Infected {
                                covert: false,
                                mutated: true,
                                selected: false,
                                order: None,
                            };
                            self.spores.push(SporeCloud { pos: hpos, radius: 6.0, life: 8.0 });
                            self.alert = (self.alert + 10.0).min(100.0);
                            sound.play(Sfx::XenoAttack, Vec3::new(hpos.x, 1.0, hpos.y));
                            self.push_notice("INFILTRATOR ERUPTED IN TOWN!");
                        }
                    } else {
                        self.humans[i].speed = 0.0;
                    }
                    continue;
                }
                HumanState::Alive => {}
            }

            // Alive human AI: detect threats, flee (civilians) or engage (police/military/alert farmer)
            let hpos = self.humans[i].pos;
            let role = self.humans[i].role;
            self.humans[i].fire_cd = (self.humans[i].fire_cd - dt).max(0.0);

            // Nearest overt monster threat (Alpha Amoeba on land, chimera unit, or mutated infected)
            let mut threat: Option<(Vec2, f32, i32)> = None; // (pos, dist, target_code: -1=player, >=0=unit)
            if player_visible {
                let d = self.pos.distance(hpos);
                if d < 24.0 {
                    threat = Some((self.pos, d, -1));
                }
            }
            for (ui, u) in self.units.iter().enumerate() {
                if !u.alive {
                    continue;
                }
                let d = u.pos.distance(hpos);
                if d < 26.0 && threat.map_or(true, |t| d < t.1) {
                    threat = Some((u.pos, d, ui as i32));
                }
            }
            for (j, other) in self.humans.iter().enumerate() {
                if j != i && matches!(other.state, HumanState::Infected { mutated: true, .. }) {
                    let d = other.pos.distance(hpos);
                    if d < 24.0 && threat.map_or(true, |t| d < t.1) {
                        threat = Some((other.pos, d, 1000 + j as i32));
                    }
                }
            }

            if let Some((tpos, dist, code)) = threat {
                if !self.humans[i].alert_seen {
                    self.humans[i].alert_seen = true;
                    self.alert = (self.alert + 6.5).min(100.0);
                }
                let armed = role.armed() || (role == HumanRole::Farmer && self.alert >= 25.0);
                if !armed {
                    // Civilian flees away from monster toward town center
                    let away = (hpos - tpos).normalize_or(Vec2::Y);
                    let next = world.resolve_circle(hpos + away * 4.4 * dt, 0.45);
                    self.humans[i].pos = next.clamp(Vec2::splat(-ARENA + 3.0), Vec2::splat(ARENA - 3.0));
                    self.humans[i].yaw = away.x.atan2(away.y);
                    self.humans[i].speed = 4.4;
                    self.humans[i].phase += 6.2 * dt;
                } else {
                    // Armed defender aims & fires!
                    let to = (tpos - hpos).normalize_or_zero();
                    self.humans[i].yaw = to.x.atan2(to.y);
                    self.humans[i].speed = 0.0;
                    let range = if role == HumanRole::Flamer { 11.5 } else { 22.0 };
                    if dist > range * 0.85 {
                        self.humans[i].pos = world.resolve_circle(hpos + to * 3.4 * dt, 0.45);
                        self.humans[i].speed = 3.4;
                        self.humans[i].phase += 4.8 * dt;
                    }
                    if dist <= range && self.humans[i].fire_cd <= 0.0 {
                        self.humans[i].fire_cd = match role {
                            HumanRole::Flamer => 0.35,
                            HumanRole::Soldier => 0.55,
                            _ => 0.95,
                        };
                        let dmg = match role {
                            HumanRole::Flamer => 14.0 * fire_mult,
                            HumanRole::Soldier => 12.0,
                            _ => 10.0,
                        };
                        if role == HumanRole::Flamer {
                            let flame_at = Vec3::new(tpos.x, 0.5, tpos.y);
                            ordnance.blaze(flame_at, 0.65);
                            sound.play(Sfx::Ignition, flame_at);
                        } else {
                            sound.play(Sfx::Rifle, Vec3::new(hpos.x, 1.4, hpos.y));
                        }
                        if code == -1 {
                            self.hp = (self.hp - dmg).max(0.0);
                        } else if code >= 1000 {
                            let j = (code - 1000) as usize;
                            self.humans[j].hp -= dmg;
                            if self.humans[j].hp <= 0.0 {
                                self.humans[j].state = HumanState::Dead;
                                if self.possessed == Some(j) {
                                    self.possessed = None;
                                }
                            }
                        } else if let Some(u) = self.units.get_mut(code as usize) {
                            u.hp -= dmg;
                            if u.hp <= 0.0 {
                                u.alive = false;
                                if let Some(h_idx) = u.carrying.take() {
                                    if let Some(ch) = self.humans.get_mut(h_idx) {
                                        ch.state = HumanState::Alive;
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                // Patrol / search behavior when no immediate threat is visible
                let goal = if matches!(role, HumanRole::Soldier | HumanRole::Flamer) {
                    // Military advances toward nearest tunnel mouth (or barn/lake) to purge the outbreak!
                    self.nearest_tunnel(hpos)
                        .map(|(ti, _)| self.tunnels[ti].pos)
                        .unwrap_or(BARN)
                } else if role == HumanRole::Police && self.police_dispatched {
                    BARN + Vec2::new((self.elapsed * 0.4 + i as f32).cos() * 7.0, (self.elapsed * 0.4 + i as f32).sin() * 7.0)
                } else {
                    let a = self.elapsed * 0.22 + i as f32 * 1.3;
                    self.humans[i].home + Vec2::new(a.cos() * 4.5, a.sin() * 4.5)
                };
                let d = goal - hpos;
                if d.length() > 2.2 {
                    let spd = if matches!(role, HumanRole::Soldier | HumanRole::Flamer) { 3.5 } else { 1.8 };
                    let next = world.resolve_circle(hpos + d.normalize_or_zero() * spd * dt, 0.45);
                    if lake_dist(next.x, next.y) > 1.02 {
                        self.humans[i].pos = next;
                        self.humans[i].yaw = d.x.atan2(d.y);
                        self.humans[i].speed = spd;
                        self.humans[i].phase += spd * 1.5 * dt;
                    }
                } else {
                    self.humans[i].speed = 0.0;
                    // Flamethrowers standing on a tunnel mouth scorch the tunnel and hurt the nest Heart!
                    if role == HumanRole::Flamer && self.nest_built {
                        if let Some((ti, dist)) = self.nearest_tunnel(hpos) {
                            if dist < 4.5 {
                                let tp = self.tunnels[ti].pos;
                                ordnance.blaze(Vec3::new(tp.x, 0.4, tp.y), 0.75);
                                self.heart_hp = (self.heart_hp - 12.0 * dt).max(0.0);
                            }
                        }
                    }
                }
            }
        }
    }

    fn update_spores(&mut self, dt: f32) {
        for s in &mut self.spores {
            s.life -= dt;
            for h in &mut self.humans {
                if h.state == HumanState::Alive && h.pos.distance(s.pos) < s.radius {
                    h.hp -= 12.0 * dt;
                    if h.hp <= 0.0 {
                        h.state = HumanState::Infected {
                            covert: false,
                            mutated: true,
                            selected: false,
                            order: None,
                        };
                        h.hp = h.role.max_hp();
                        self.biomass += 8.0;
                        self.total_biomass += 8.0;
                        self.dna.human = true;
                    }
                }
            }
        }
        self.spores.retain(|s| s.life > 0.0);
    }

    fn update_escalation(&mut self, world: &mut World, sound: &mut Soundscape) {
        if self.alert >= 25.0 && !self.police_dispatched {
            self.police_dispatched = true;
            self.push_notice("ALERT 25%: POLICE PATROL INVESTIGATING THE BARN & LAKE");
        }
        if self.alert >= 55.0 && !world.alarm {
            world.alarm = true;
            self.push_notice("ALERT 55%: TOWN SIRENS ACTIVE — ARMED POLICE MOBILIZED");
        }
        if self.alert >= 80.0 && !self.military_arrived {
            self.military_arrived = true;
            self.truck_pos = Some(Vec2::new(MAIN_X, 71.0));
            let base = self.humans.len();
            for k in 0..8 {
                let role = if k >= 6 { HumanRole::Flamer } else { HumanRole::Soldier };
                let p = CONVOY_ENTRY + Vec2::new((k % 4) as f32 * 2.2 - 3.3, -((k / 4) as f32) * 2.4 - 4.0);
                self.humans.push(Human {
                    role,
                    pos: p,
                    home: TOWN_CENTER,
                    yaw: PI,
                    hp: role.max_hp(),
                    phase: k as f32,
                    speed: 0.0,
                    fire_cd: 0.5,
                    state: HumanState::Alive,
                    seed: base + k,
                    alert_seen: true,
                });
            }
            sound.play(Sfx::Boom, Vec3::new(MAIN_X, 1.0, 72.0));
            self.push_notice("ALERT 80%: MILITARY CONVOY & FLAMETHROWERS ENTERING FROM NORTH!");
        }
    }

    fn check_outcome(&mut self) {
        if self.hp <= 0.0 {
            if self.nest_built && self.heart_hp > 0.0 {
                // Respawn Alpha Amoeba from the underground nest heart at a biomass cost!
                self.hp = self.max_hp * 0.7;
                self.layer = Layer::Nest;
                self.nest_pos = Vec2::new(NEST_POS.x, NEST_POS.z + 4.5);
                self.possessed = None;
                self.dragging = None;
                self.push_notice("ALPHA BODY LOST — REGENERATED AT THE UNDERGROUND HEART");
            } else {
                self.outcome = Outcome::Defeat;
                self.push_notice("ORGANISM ERADICATED — PRESS ESC TO RESTART");
            }
            return;
        }
        if self.nest_built && self.heart_hp <= 0.0 {
            self.outcome = Outcome::Defeat;
            self.push_notice("THE MILITARY PURGED YOUR UNDERGROUND HEART — DEFEAT");
            return;
        }
        let total = self.humans.len();
        let remaining = self.alive_humans();
        let military_alive = self
            .humans
            .iter()
            .any(|h| matches!(h.role, HumanRole::Soldier | HumanRole::Flamer) && h.state == HumanState::Alive);
        if total > 0 && remaining * 4 <= total && (!self.military_arrived || !military_alive) {
            self.outcome = Outcome::Victory;
            self.push_notice("THE VALLEY IS CONSUMED — CHIMERA OUTBREAK VICTORY!");
        }
    }

    fn update_camera(&mut self, dt: f32, input: &InputState, camera: &mut TacticalCamera) {
        if self.rts {
            if self.layer == Layer::Nest {
                // Stay well inside the underground cavern dome (below the -4.15 m lakebed!)
                let target = Vec3::new(self.rts_focus.x, NEST_POS.y + 0.5, self.rts_focus.y);
                let dist = self.rts_zoom.clamp(7.5, 10.2);
                let eye = target + Vec3::new(0.0, dist * 0.68, -dist * 0.76);
                camera.cinematic = Some((eye, target));
            } else {
                let target = Vec3::new(self.rts_focus.x, 0.0, self.rts_focus.y);
                let dist = self.rts_zoom.clamp(16.0, 95.0);
                let eye = target + Vec3::new(0.0, dist * 0.92, -dist * 0.58);
                camera.cinematic = Some((eye, target));
            }
            return;
        }

        // Smooth 3rd-person orbit camera around Alpha Amoeba or possessed host
        if input.right_down {
            camera.yaw -= input.mouse_delta.x * 0.0055;
            camera.pitch = (camera.pitch + input.mouse_delta.y * 0.0045).clamp(0.18, 1.18);
        }
        if input.scroll_delta.abs() > 0.01 {
            self.rts_zoom = (self.rts_zoom * 0.90f32.powf(input.scroll_delta)).clamp(5.5, 26.0);
        }
        let dist = if self.layer == Layer::Nest {
            self.rts_zoom.clamp(5.2, 8.6)
        } else {
            self.rts_zoom.clamp(6.5, 16.0)
        };
        let focus = self.controlled_world_pos() + Vec3::Y * 0.85;
        let back = Vec3::new(
            camera.pitch.cos() * camera.yaw.sin(),
            camera.pitch.sin(),
            camera.pitch.cos() * camera.yaw.cos(),
        );
        let mut eye = focus + back * dist;
        if self.layer == Layer::Nest {
            // Keep camera inside cavern walls and safely below lakebed
            eye.y = eye.y.min(NEST_POS.y + 7.8);
            let rel = Vec2::new(eye.x - NEST_POS.x, eye.z - NEST_POS.z);
            if rel.length() > NEST_RADIUS - 1.4 {
                let clamped = rel.normalize() * (NEST_RADIUS - 1.4);
                eye.x = NEST_POS.x + clamped.x;
                eye.z = NEST_POS.z + clamped.y;
            }
        }
        // Snap immediately when switching Surface <-> Underground Nest so we never lerp through terrain
        let smooth_eye = match camera.cinematic {
            Some((prev, _)) if (prev.y - eye.y).abs() <= 6.0 => prev.lerp(eye, (10.0 * dt).min(1.0)),
            _ => eye,
        };
        camera.cinematic = Some((smooth_eye, focus));
    }

    /// Renders the meteorite intro, aquatic amoeba, wildlife, tunnels, creep, nest chamber entities,
    /// wall-glued abducted humans, chimera swarm and valley humans/military.
    pub fn render(&self, renderer: &mut Renderer) {
        if !self.active {
            return;
        }

        // 1. Meteorite falling from space -> sky -> lake impact
        if let Some(t) = self.intro {
            if t < SPACE_END {
                for &(p, size, turn) in &self.space_rocks {
                    let rot = Quat::from_euler(EulerRot::YXZ, turn + self.elapsed * 0.05, turn, 0.0);
                    let m = Mat4::from_scale_rotation_translation(Vec3::splat(size), rot, p);
                    renderer.submit(MeshId::Asteroid, InstanceRaw::new(m, [0.7, 0.72, 0.78, 1.0]), p, size * 1.5);
                }
            }
            if t < FALL_END + 0.3 {
                let p = self.meteor_pos(t);
                let rot = Quat::from_euler(EulerRot::YXZ, t * 2.8, t * 1.9, t * 1.1);
                let scale = if t < SPACE_END { 2.4 } else { 1.7 };
                let m = Mat4::from_scale_rotation_translation(Vec3::splat(scale), rot, p);
                renderer.submit(MeshId::Asteroid, InstanceRaw::new(m, [1.2, 0.55, 0.25, 1.0]), p, scale * 2.0);
                // Fiery plasma head & glowing trail
                for k in 0..10 {
                    let back = k as f32 * if t < SPACE_END { 2.4 } else { 3.5 };
                    let trail_dir = if t < SPACE_END { Vec3::new(0.0, 0.2, -1.0) } else { Vec3::new(0.65, 0.95, 0.45).normalize() };
                    let q = p + trail_dir * back;
                    let fade = 1.0 - k as f32 / 10.0;
                    glow(renderer, q, (2.2 + 2.8 * (1.0 - fade)) * (0.6 + 0.4 * (t * 14.0 + k as f32).sin().abs()), [255, (140.0 * fade + 60.0) as u8, (60.0 * fade) as u8], 0.85 * fade);
                }
                renderer.push_point_light(p, 48.0, [1.0, 0.50, 0.16], 7.0);
            } else {
                // Expanding glowing water shockwave ring at impact (crisp & unobtrusive)
                let k = ((t - FALL_END) / (INTRO_END - FALL_END)).clamp(0.0, 1.0);
                let hit = Vec3::new(IMPACT.x, 0.16, IMPACT.y);
                let ring = Mat4::from_scale_rotation_translation(Vec3::new(2.0 + k * 14.0, 0.10, 2.0 + k * 14.0), Quat::IDENTITY, hit);
                renderer.submit(MeshId::Cylinder, InstanceRaw::new(ring, [0.35, 1.2, 1.1, (1.0 - k) * 0.8]), hit, 16.0);
                glow(renderer, hit + Vec3::Y * (0.8 + k * 1.4), 2.4 * (1.0 - k * 0.5), [140, 240, 230], 0.42 * (1.0 - k));
            }
        }

        // Meteorite bioluminescent glow resting in the lake crater
        let crater = Vec3::new(IMPACT.x, amoeba_height(IMPACT.x, IMPACT.y) + 0.8, IMPACT.y);
        let pulse = 0.7 + 0.3 * (self.elapsed * 3.0).sin();
        renderer.push_point_light(crater + Vec3::Y * 0.8, 12.0, [0.16, 0.95, 0.76], 2.2 * pulse);

        // 2. Render Alpha Amoeba avatar (pulsing multi-lobe aquatic/chimera organism!)
        if self.possessed.is_none() && self.intro.map_or(true, |t| t > FALL_END + 0.6) {
            self.render_alpha_amoeba(renderer);
        }

        // 3. Render sculpted lake & farm wildlife (fish, frogs, insects, flora, dog, cows)
        for w in &self.wildlife {
            if !w.alive {
                continue;
            }
            let ground = amoeba_height(w.pos.x, w.pos.y);
            let (y, mesh, scale, tint) = match w.kind {
                WildlifeKind::Fish => ((-0.42f32).max(ground + 0.35), MeshId::AmoebaFish, Vec3::splat(1.25), [1.0; 4]),
                WildlifeKind::Frog => (ground.max(-0.04) + (w.phase.sin().max(0.0)) * 0.48, MeshId::AmoebaFrog, Vec3::splat(1.35), [1.0; 4]),
                WildlifeKind::Insect => (ground.max(0.0) + 0.65 + (w.phase.sin()) * 0.24, MeshId::AmoebaInsect, Vec3::splat(1.3), [1.0; 4]),
                WildlifeKind::Plant => (ground.max(-0.05) + 0.10, MeshId::SporePod, Vec3::splat(0.75), [0.32, 0.95, 0.55, 1.0]),
                WildlifeKind::Dog => (ground, MeshId::AmoebaDog, Vec3::splat(1.05), [1.0; 4]),
                WildlifeKind::Cow => (ground, MeshId::AmoebaCow, Vec3::splat(1.05), [1.0; 4]),
            };
            let at = Vec3::new(w.pos.x, y, w.pos.y);
            let wobble = if w.kind == WildlifeKind::Fish { (w.phase * 1.4).sin() * 0.16 } else { 0.0 };
            let m = Mat4::from_scale_rotation_translation(scale, Quat::from_rotation_y(w.yaw + wobble), at);
            renderer.submit(mesh, InstanceRaw::new(m, tint), at + Vec3::Y * 0.4, scale.max_element() * 1.6);
        }

        // 4. Render creep patches & tunnel mouths
        for c in &self.creep {
            let at = Vec3::new(c.pos.x, amoeba_height(c.pos.x, c.pos.y).max(0.0) + 0.05, c.pos.y);
            let m = Mat4::from_scale_rotation_translation(Vec3::new(c.radius, 0.35, c.radius), Quat::IDENTITY, at);
            renderer.submit(MeshId::Creep, InstanceRaw::new(m, [0.55, 0.16, 0.24, 1.0]), at, c.radius + 1.0);
        }
        for t in &self.tunnels {
            let at = Vec3::new(t.pos.x, amoeba_height(t.pos.x, t.pos.y).max(0.0), t.pos.y);
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(1.35), Quat::IDENTITY, at);
            renderer.submit(MeshId::HiveMouth, InstanceRaw::new(m, [0.68, 0.18, 0.28, 1.0]), at, 2.5);
            renderer.push_point_light(at + Vec3::Y * 0.9, 9.0, [0.22, 0.95, 0.72], 1.8 * pulse);
        }

        // 5. Underground Nest internals: beating Heart, growing Biomass Pool & ambient cavern glow
        if self.nest_built {
            let heart_at = NEST_POS + Vec3::Y * 0.45;
            renderer.submit_creature(
                CreatureId::ChimeraHeart,
                CreatureInstance { pos_scale: [heart_at.x, heart_at.y, heart_at.z, 0.58], anim_params: [0.0, self.elapsed * 2.2, 0.0], color: [242, 62, 90, 0] },
                heart_at + Vec3::Y * 1.0,
                2.2,
            );
            // Biomass accumulator sac beside the Heart (physically grows with stored biomass!)
            let sac_scale = (0.36 + (self.biomass / 140.0).min(0.45)) * (1.0 + 0.05 * (self.elapsed * 3.5).sin());
            let sac_at = NEST_POS + Vec3::new(3.8, 0.25, 2.4);
            renderer.submit_creature(
                CreatureId::BroodSac,
                CreatureInstance { pos_scale: [sac_at.x, sac_at.y, sac_at.z, sac_scale], anim_params: [0.4, self.elapsed * 1.8, 0.0], color: [56, 242, 165, 0] },
                sac_at + Vec3::Y * sac_scale,
                1.8 * sac_scale,
            );
            renderer.push_point_light(NEST_POS + Vec3::Y * 4.5, 24.0, [0.95, 0.32, 0.42], 3.0 * pulse);
            renderer.push_point_light(sac_at + Vec3::Y * 2.0, 15.0, [0.18, 0.95, 0.74], 2.2);
        }

        // 6. Render Chimera Units (GPU-animated creatures + RTS selection rings)
        for u in &self.units {
            if !u.alive {
                continue;
            }
            let y = amoeba_height(u.pos.x, u.pos.y).max(-0.25);
            let at = Vec3::new(u.pos.x, y, u.pos.y);
            let scale = match u.kind {
                UnitKind::Leaper => 0.95,
                UnitKind::Abductor => 1.05,
                UnitKind::Spitter => 1.0,
                UnitKind::Brute => 1.35,
            };
            renderer.submit_creature(
                u.kind.creature(),
                CreatureInstance { pos_scale: [at.x, at.y, at.z, scale], anim_params: [u.yaw, u.phase, 0.0], color: u.kind.tint() },
                at + Vec3::Y * scale,
                1.8 * scale,
            );
            if u.selected && self.rts {
                let ring = Mat4::from_scale_rotation_translation(Vec3::new(1.15, 0.05, 1.15), Quat::IDENTITY, at + Vec3::Y * 0.08);
                renderer.submit(MeshId::Cylinder, InstanceRaw::new(ring, [0.22, 1.3, 0.72, 1.0]), at, 1.4);
            }
        }

        // 7. Render Humans (alive, grabbed, wall-cocooned in nest, or infected/mutated!)
        for (i, h) in self.humans.iter().enumerate() {
            match h.state {
                HumanState::Dead => continue,
                HumanState::Cocooned { slot, mode, .. } => {
                    // Glued upright to the curved underground cavern wall wrapped in organic resin!
                    let (pos, yaw) = cocoon_slot(slot);
                    let pose = SoldierPose {
                        ground: pos - Vec3::Y * 0.95,
                        yaw,
                        stride: 0.0,
                        phase: 0.0,
                        move_angle: 0.0,
                        lean: -0.15,
                        recoil: 0.0,
                        reload: 0.0,
                        death: 0.0,
                        weapon: h.role.weapon(),
                        unarmed: Some(0.9),
                        seated: false,
                        crouch: 0.0,
                        prone: 0.0,
                        sights: 0.0,
                        tilt: 0.0,
                        offhand: None,
                        haul: None,
                        outfit: h.role.outfit(h.seed),
                        tint: [0.85, 0.78, 0.76, 1.0],
                    };
                    soldier::submit_soldier(renderer, &pose);
                    // Sculpted organic resin cocoon shell gluing the victim upright to the cavern wall
                    let resin_col = match mode {
                        WallMode::Drain => [0.22, 0.95, 0.45, 1.0],
                        WallMode::Incubate => [1.0, 0.65, 0.18, 1.0],
                        WallMode::Infiltrate => [0.24, 0.85, 1.0, 1.0],
                    };
                    let rm = Mat4::from_scale_rotation_translation(Vec3::ONE, Quat::from_rotation_y(yaw), pos);
                    renderer.submit(MeshId::AmoebaCocoon, InstanceRaw::new(rm, [1.0; 4]), pos, 1.6);
                    let egg_at = pos + Vec3::new(yaw.sin() * 0.85, -0.85, yaw.cos() * 0.85);
                    let em = Mat4::from_scale_rotation_translation(Vec3::splat(0.50 + 0.05 * (self.elapsed * 3.0 + slot as f32).sin()), Quat::IDENTITY, egg_at);
                    renderer.submit(MeshId::AlienEgg, InstanceRaw::new(em, resin_col), egg_at, 1.0);
                    renderer.push_point_light(pos + Vec3::new(yaw.sin() * 1.2, 0.4, yaw.cos() * 1.2), 6.0, [resin_col[0], resin_col[1], resin_col[2]], 1.6);
                }
                HumanState::Infected { covert, mutated, selected, .. } => {
                    let y = amoeba_height(h.pos.x, h.pos.y).max(0.0);
                    let at = Vec3::new(h.pos.x, y, h.pos.y);
                    let tint = if mutated { [0.95, 0.32, 0.38, 1.0] } else { [0.85, 0.95, 0.88, 1.0] };
                    let pose = SoldierPose {
                        ground: at,
                        yaw: h.yaw,
                        stride: (h.speed / 5.0).clamp(0.0, 1.0),
                        phase: h.phase,
                        move_angle: 0.0,
                        lean: if mutated { 0.28 } else { 0.0 },
                        recoil: 0.0,
                        reload: 0.0,
                        death: 0.0,
                        weapon: h.role.weapon(),
                        unarmed: if mutated || !h.role.armed() { Some(0.0) } else { None },
                        seated: false,
                        crouch: 0.0,
                        prone: 0.0,
                        sights: 0.0,
                        tilt: 0.0,
                        offhand: None,
                        haul: None,
                        outfit: h.role.outfit(h.seed),
                        tint,
                    };
                    soldier::submit_soldier(renderer, &pose);
                    if mutated {
                        // Bursting organic chimera tendrils & glowing dorsal mass on mutated host!
                        let tm = Mat4::from_scale_rotation_translation(Vec3::splat(0.85), Quat::from_rotation_y(h.yaw), at + Vec3::Y * 1.25);
                        renderer.submit(MeshId::HiveTendrils, InstanceRaw::new(tm, [0.95, 0.22, 0.34, 1.0]), at + Vec3::Y * 1.2, 1.5);
                        glow(renderer, at + Vec3::Y * 1.6, 0.7, [190, 255, 80], 0.55);
                    } else if covert && self.possessed == Some(i) {
                        let ring = Mat4::from_scale_rotation_translation(Vec3::new(0.85, 0.04, 0.85), Quat::IDENTITY, at + Vec3::Y * 0.06);
                        renderer.submit(MeshId::Cylinder, InstanceRaw::new(ring, [0.25, 0.95, 1.2, 0.8]), at, 1.0);
                    }
                    if selected && self.rts {
                        let ring = Mat4::from_scale_rotation_translation(Vec3::new(1.0, 0.05, 1.0), Quat::IDENTITY, at + Vec3::Y * 0.08);
                        renderer.submit(MeshId::Cylinder, InstanceRaw::new(ring, [0.25, 1.25, 0.65, 1.0]), at, 1.2);
                    }
                }
                HumanState::Alive | HumanState::Grabbed(_) => {
                    let y = amoeba_height(h.pos.x, h.pos.y).max(0.0);
                    let grabbed = matches!(h.state, HumanState::Grabbed(_));
                    let at = Vec3::new(h.pos.x, y, h.pos.y);
                    let pose = SoldierPose {
                        ground: at,
                        yaw: h.yaw,
                        stride: if grabbed { 0.0 } else { (h.speed / 4.5).clamp(0.0, 1.0) },
                        phase: h.phase,
                        move_angle: 0.0,
                        lean: if grabbed { 0.45 } else { 0.0 },
                        recoil: 0.0,
                        reload: 0.0,
                        death: if grabbed { 0.75 } else { 0.0 },
                        weapon: h.role.weapon(),
                        unarmed: if h.role.armed() || (h.role == HumanRole::Farmer && self.alert >= 25.0) { None } else { Some(0.0) },
                        seated: false,
                        crouch: 0.0,
                        prone: 0.0,
                        sights: 0.0,
                        tilt: 0.0,
                        offhand: None,
                        haul: None,
                        outfit: h.role.outfit(h.seed),
                        tint: [1.0; 4],
                    };
                    soldier::submit_soldier(renderer, &pose);
                    // Police & military flashlights sweep the dark valley!
                    if h.role.armed() && !grabbed {
                        let fwd = Vec3::new(h.yaw.sin(), -0.18, h.yaw.cos()).normalize();
                        renderer.push_point_light(at + Vec3::Y * 1.4 + fwd * 3.0, 11.0, [0.95, 0.96, 1.0], 1.5);
                    }
                }
            }
        }

        // 8. Military convoy truck parked at north road once military arrives
        if let Some(tp) = self.truck_pos {
            let at = Vec3::new(tp.x, 0.0, tp.y);
            let m = Mat4::from_scale_rotation_translation(Vec3::ONE, Quat::from_rotation_y(PI), at);
            renderer.submit(MeshId::Truck, InstanceRaw::new(m, [0.42, 0.48, 0.36, 1.0]), at + Vec3::Y * 1.5, 5.5);
            renderer.push_point_light(at + Vec3::new(0.0, 1.5, -5.0), 18.0, [1.0, 0.95, 0.80], 2.5);
        }

        // 9. Infectious spore clouds (crisp green mist without blinding billboards)
        for s in &self.spores {
            let at = Vec3::new(s.pos.x, 1.1, s.pos.y);
            glow(renderer, at, (s.radius * 0.45).min(2.2), [140, 245, 70], (s.life / 8.0).clamp(0.08, 0.30));
        }
    }

    fn render_alpha_amoeba(&self, renderer: &mut Renderer) {
        let p = self.controlled_world_pos();
        let stage_scale = match self.stage {
            1 => 0.95,
            2 => 1.32,
            _ => 1.72,
        };
        let t = self.elapsed;
        let in_water = self.layer == Layer::Surface && lake_dist(self.pos.x, self.pos.y) < 0.98;
        let pulse = 1.0 + 0.08 * (t * 4.2).sin();
        let swim_wiggle = (t * 5.2).sin() * (0.08 + 0.10 * (self.vel.length() / 6.0).min(1.0));

        // Sculpted aquatic/amphibious chimera organism mesh
        let core_scale = Vec3::new(pulse, 1.0 / pulse.sqrt(), 1.0 + 0.05 * (t * 4.2).cos()) * stage_scale;
        let m = Mat4::from_scale_rotation_translation(core_scale, Quat::from_rotation_y(self.yaw + swim_wiggle), p);
        let core_col = if self.stage == 1 {
            [0.85, 1.05, 1.05, 1.0]
        } else if self.stage == 2 {
            [0.95, 1.05, 0.85, 1.0]
        } else {
            [1.18, 0.72, 0.78, 1.0]
        };
        renderer.submit(MeshId::AmoebaBody, InstanceRaw::new(m, core_col), p + Vec3::Y * 0.3, stage_scale * 1.4);

        // Subtle glowing bioluminescent aura & water surface ripple
        glow(renderer, p + Vec3::Y * (0.28 * stage_scale), 0.55 * stage_scale, [110, 255, 220], 0.32);
        renderer.push_point_light(p + Vec3::Y * 0.9, 8.5 * stage_scale, [0.18, 0.95, 0.82], 2.0);
        if in_water {
            let ripple = 0.8 + (t * 1.5).fract() * 1.6;
            let rm = Mat4::from_scale_rotation_translation(Vec3::new(ripple, 0.03, ripple), Quat::IDENTITY, Vec3::new(p.x, 0.03, p.z));
            renderer.submit(MeshId::Cylinder, InstanceRaw::new(rm, [0.30, 0.95, 0.92, 0.45 * (1.0 - (t * 1.5).fract())]), p, ripple);
        }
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
