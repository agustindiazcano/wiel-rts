pub mod agent_link;
pub mod airstrike;
pub mod allies;
pub mod amoeba;
pub mod amoeba_hud;
pub mod anim;
pub mod anim_lab;
pub mod kits;
pub mod model_lab;
pub mod model_showcase;
pub mod texture_lab;
pub mod studio_launch;
pub mod vanguard;
pub mod arrival;
pub mod assault;
pub mod bag;
mod studio;
mod combat_ui;
pub mod barriers;
pub mod engineer;
pub mod npc;
pub mod quickslot;
pub mod ballistics;
pub mod blackstorm;
pub mod build;
pub mod cabin;
pub mod catalog_search;
pub mod cinematic;
pub mod chimera;
pub mod civilians;
pub mod cocoon;
pub mod crafted;
pub mod crew;
pub mod dice;
pub mod crowd;
pub mod custom;
pub mod dday;
pub mod debris;
pub mod director;
pub mod dodge;
pub mod drill;
pub mod traffic;
pub mod console;
pub mod cover;
pub mod content;
mod devonian;
pub mod drones;
pub mod editor;
pub mod entry;
pub mod effects;
pub mod effects_lab;
pub mod fauna;
pub mod flak;
pub mod front;
pub mod gadgets;
pub mod gait;
mod creature_gait;
pub mod garrison;
pub mod beach;
pub mod gear;
pub mod graphics;
pub mod gore;
pub mod harm;
pub mod haul;
pub mod hazards;
mod highrise;
pub mod nightlife;
pub mod hud;
pub mod ids;
pub mod infection;
pub mod insertion;
pub mod items;
pub mod jets;
pub mod lab;
pub mod lean;
pub mod leap;
pub mod limp;
pub mod lighting;
pub mod loot;
pub mod medevac;
pub mod mapcard;
pub mod mapfile;
pub mod menu;
pub mod textures;
pub mod models;
pub mod munitions;
pub mod nav;
pub mod nests;
pub mod ordnance;
mod outpost;
pub mod player;
pub mod ragdoll;
pub mod ruins;
pub mod pointing;
pub mod placing;
pub mod pounce;
pub mod senses;
pub mod shop;
mod leo;
pub mod shoulder;
pub mod shock;
pub mod siege;
pub mod steering;
pub mod hollow;
pub mod vault;
pub mod exosuit;
pub mod clip;
pub mod legs;
pub mod soil;
pub mod soldier;
pub mod tape;
pub mod sound;
#[cfg(test)]
mod terrain_tests;
pub mod sea_route;
pub mod squad;
pub mod struts;
pub mod stalker;
pub mod tactics;
pub mod tactics_grid;
pub mod targeting;
pub mod touchdown;
pub mod track;
pub mod thrown;
pub mod tumble;
pub mod ui;
pub mod vehicles;
pub mod voyage;
pub mod weapon_anim;
pub mod weapons;
pub mod water_contact;
mod weather;
pub mod workshop;
pub mod wits;
pub mod world;
pub mod wounded;
pub mod xeno_drop;
pub mod zombie;

/// The engine pool has one shared job slot. Concurrent tests can run multiple
/// games, whereas the normal event loop submits one physics job at a time.
#[cfg(test)]
static PHYSICS_JOB: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Threads for the kernels of the engine, counted once: on Linux each count opens files and asks for memory.
pub fn workers() -> usize {
    static COUNT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *COUNT.get_or_init(wiel_engine::physics::default_threads)
}

fn impact_sfx(material: ImpactMaterial) -> Sfx {
    match material {
        ImpactMaterial::Wood => Sfx::HitWood,
        ImpactMaterial::Metal => Sfx::HitMetal,
        ImpactMaterial::Wall => Sfx::HitWall,
    }
}

use crate::alloc_meter::{enter, Phase};
use glam::{Mat4, Quat, Vec2, Vec3};
use winit::keyboard::KeyCode;

use wiel_engine::camera::TacticalCamera;
use wiel_engine::input::InputState;
use crate::game::models::{raycast_ground, terrain_height};
use wiel_engine::renderer::Renderer;
use wiel_engine::font::{draw_text_centered};
use wiel_engine::types::{GraphicsMode, InstanceRaw, RenderStats, TimeOfDay};
use crate::game::ids::{MapId, MeshId};
use crate::game::blackstorm::StormDirector;
use crate::game::arrival::Arrival;
use crate::game::assault::Assault;
use crate::game::cinematic::{CinematicEvent, DropshipCinematic};
use crate::game::civilians::{Civilians, Incident, Outbreak, Stage};
use crate::game::ballistics::Zone;
use crate::game::allies::{AllyManager, AllyShot, Leader};
use crate::game::editor::Editor;
use crate::game::drones::{DroneKind, Drones, BLAST_DAMAGE, BLAST_RADIUS};
use crate::game::effects::Effects;
use crate::game::flak::Flak;
use crate::game::insertion::Insertion;
use crate::game::jets::Jets;
use crate::game::lab::Lab;
use crate::game::ordnance::Ordnance;
use crate::game::menu::{MenuAction, PauseMenu};
use crate::game::nav::Nav;
use crate::game::gait::Breath;
use crate::game::gear::Gear;
use crate::game::player::{Drive, Player};
use crate::game::allies::{MELEE_ALARM, MELEE_REACH};
use crate::game::munitions::{Munitions, Round};
use crate::game::player::Stance;
use crate::game::infection::Body;
use crate::game::shop::{ShopAction, ShopMenu, MEDKIT_COST, XP_AMOUNT, XP_COST};
use crate::game::squad::evade;
use crate::game::sound::bank::Sfx;
use crate::game::sound::Soundscape;
use crate::game::vehicles::{Controls, VehicleKind, Vehicles};
use crate::game::weapons::{Inventory, WeaponKind};
use crate::game::world::{bigcity, fortress, refinery, town, ImpactMaterial, Surface, World};

use crate::game::zombie::{Bite, BulletHit, Prey, ZombieKind, ZombieManager};

/// Who each entry of the prey list is.
#[derive(Copy, Clone, Debug, PartialEq)]
enum Victim {
    Player,
    Ally(usize),
    Civilian(usize),
    Passerby(usize),
    /// Infantry of the other boats on OMAHA BEACH.
    Trooper(usize),
    /// A landing craft: bullets only ring on it.
    Hull,
    Hand(usize),
    Sentry(usize),
    /// A soldier of the base of BIG CITY.
    Garrison(usize),
    /// Somebody on the beach of BIG CITY.
    Bather(usize),
}

/// Share of a blast of the player that reaches the squad and themselves.
const OWN_BLAST: f32 = 0.6;
/// Share of the bullets that hit in the legs, and of the bites.
const LEG_SHOTS: f64 = 0.20;
const LEG_BITES: f64 = 0.10;
/// How far people run from a shot.
const SHOT_ALARM: f32 = 32.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CpuAssist {
    #[default]
    Off,
    Auto,
    On,
}

impl CpuAssist {
    fn cycle(self, forward: bool) -> Self {
        match (self, forward) {
            (Self::Off, true) | (Self::On, false) => Self::Auto,
            (Self::Auto, true) | (Self::Off, false) => Self::On,
            (Self::On, true) | (Self::Auto, false) => Self::Off,
        }
    }
}

/// Camera of the main menu around the squad: angle, height and distance of the eye, and height and side of what it looks at.
/// Where the squad stands there: right and ahead of the player, and how much each one turns.
const FRONT_SQUAD: [(f32, f32, f32); 5] = [(-1.7, -1.0, 0.35), (1.8, -1.2, -0.40), (-3.3, -2.8, 0.70), (3.5, -3.0, -0.75), (0.5, -3.6, 0.10)];

/// Pressurized glowing liquid venom/acid glob spat by Xenomorph Spitters (pure acid, zero debris).
#[derive(Copy, Clone, Debug)]
struct AcidGlob {
    pos: Vec3,
    vel: Vec3,
    life: f32,
}

/// Heavy spinning boulder/rubble chunk hurled by Brutes and Tyrants.
#[derive(Copy, Clone, Debug)]
struct ThrownRock {
    pos: Vec3,
    vel: Vec3,
    spin: f32,
    life: f32,
}

pub struct Game {
    pub world: World,
    pub workshop: workshop::Workshop,
    pub player: Player,
    pub allies: AllyManager,
    pub drones: Drones,
    pub civilians: Civilians,
    pub traffic: traffic::Traffic,
    pub crowd: crowd::Crowd,
    pub garrison: garrison::Garrison,
    pub beach: beach::Beach,
    pub outbreak: Outbreak,
    pub hazards: hazards::Hazards,
    /// Pressurized glowing liquid venom/acid globs spat by Xenomorph Spitters (zero-alloc pool).
    acid_globs: Vec<AcidGlob>,
    /// Spinning heavy rubble/boulders hurled by Brutes and Tyrants (zero-alloc pool).
    thrown_rocks: Vec<ThrownRock>,
    pub gore: gore::Gore,
    pub limp: limp::Limp,
    pub ruins: ruins::Ruins,
    pub gadgets: gadgets::Gadgets,
    nav: Nav,
    pub zombies: ZombieManager,
    pub effects: Effects,
    pub camera: TacticalCamera,
    pub input: InputState,
    pub menu: PauseMenu,
    pub cpu_assist: CpuAssist,
    pub editor: Editor,
    pub shop: ShopMenu,
    /// Inventory screen, and what lies on the map.
    pub bag: bag::Bag,
    pub quickslot: quickslot::QuickSlot,
    pub engineer: engineer::EngineerState,
    pub pointing: pointing::Pointing,
    pub npcs: npc::Npcs,
    pub loot: loot::Loot,
    pub cocoons: cocoon::CocoonManager,
    pub munitions: Munitions,
    /// What the player has in its hands.
    pub haul: haul::Haul,
    pub medevac: medevac::Medevac,
    /// Distance the player chose for the third-person camera, and the last one `rein_camera` set.
    zoom: f32,
    /// Point over the vehicle that the camera follows behind it.
    chase: Vec3,
    /// Seconds since the player last turned the view at the wheel.
    looked: f32,
    reined: f32,
    /// Point on the ground that the command view moves over, and where `place_command_view` last
    /// left the camera target.
    focus: Vec3,
    placed: Vec3,
    /// How far this map draws; the zoom adds to it.
    far: f32,
    /// The command view goes along with what is selected.
    tracking: bool,
    /// Spot under the cursor that the wheel is closing in on.
    zoom_to: Option<Vec2>,
    pub should_exit: bool,
    pub elapsed: f32,
    leo: leo::Sequence,
    muzzle_light_timer: f32,
    /// Doors that the squad enters by as a team.
    pub entry: entry::Entries,
    /// Light of a stun grenade that has just gone off, from 1 to 0.
    flash: Option<(Vec3, f32)>,
    last_wave: u32,
    /// Craters and broken ice.
    pub soil: soil::Soil,
    /// Props changed since the last rendered frame.
    world_changed: bool,
    /// Seconds until the free RAM is looked at again.
    memory_check: f32,
    /// Whether the last frame drew the plants of PHOTOREAL: their cached shadows change with them.
    drawn_rich: bool,
    /// Whether the optional HD texture pack is currently uploaded to the GPU.
    drawn_hd_textures: bool,
    ally_shots_buf: Vec<AllyShot>,
    flame_hits_buf: Vec<BulletHit>,
    prey: Vec<Prey>,
    victims: Vec<Victim>,
    bites: Vec<Bite>,
    /// Hostiles and friends relative to the player, for the compass and the motion tracker.
    contacts: Vec<(Vec2, bool)>,
    friends: Vec<Vec2>,
    /// Distressed squadmates (`(offset_xz, critical)`) for radar alert markers.
    alert_friends: Vec<(Vec2, bool)>,
    /// Active enemy gunfire/explosion pings in world XZ with elapsed age (seconds).
    radar_pings: Vec<(Vec2, f32)>,
    /// Relative radar pings `(offset_xz, normalized_age)` for the HUD.
    radar_pings_rel: Vec<(Vec2, f32)>,
    screen_w: f32,
    screen_h: f32,
    pub cinematic: DropshipCinematic,
    pub xeno_drop: xeno_drop::XenoDrop,
    /// Set while the player is on foot, or on a bench, inside a dropship.
    pub cabin: Option<cabin::Cabin>,
    pub voyage: voyage::Voyage,
    /// Helicopters that bring the squad to the maps on Earth.
    pub insertion: Insertion,
    pub siege: siege::Siege,
    pub hollow: hollow::Hollow,
    pub vault: vault::Vault,
    pub suit: exosuit::Exosuit,
    helpless: wounded::Helpless,
    pub jets: Jets,
    pub lab: Lab,
    pub ordnance: Ordnance,
    pub flak: Flak,
    pub assault: Assault,
    pub dday: dday::Dday,
    /// Aircraft that the anti-aircraft guns see.
    air_targets: Vec<Vec3>,
    pub vehicles: Vehicles,
    /// Construction, its workers and the hive of the open maps.
    pub works: build::Works,
    pub crew: crew::Crew,
    pub nests: nests::Nests,
    /// Opening of TERRAFORMATION.
    pub touchdown: touchdown::Touchdown,
    pub chimera: chimera::Chimera,
    /// Left button, held back from the weapon while something is being placed.
    build_hold: Option<bool>,
    /// Bulldozers of the map, and seconds until the idle ones look for work again.
    dozers: Vec<Vec2>,
    dozer_timer: f32,
    service_timer: f32,
    pub gear: Gear,
    pub targeting: targeting::Targeting,
    pub tactics: tactics::Tactics,
    pub stalker: stalker::Director,
    pub shoulder: shoulder::Shoulder,
    pub infection: infection::Infection,
    /// Opening of LV-2, from the mothership to the refinery.
    pub arrival: Arrival,
    /// OPERATION BLACKSTORM opening, storm ceiling and lightning.
    pub storm: StormDirector,
    pub sound: Soundscape,
    /// Debug console: player ignores incoming damage.
    pub god_mode: bool,
    /// Sandbox captures without HUD.
    pub hide_hud: bool,
    pub display: hud::Display,
    /// Orders of an agent while the editor is open.
    pub link: agent_link::AgentLink,
    pending_skip: bool,
    // RTS squad control state
    prev_left_down: bool,
    prev_right_down: bool,
    /// Scene that measures the squad (`drill` in the console)
    pub drill: drill::Drill,
    select_drag_start: Option<Vec2>,
    /// The player's own soldier in the command view.
    player_selected: bool,
    player_order: Option<Vec2>,
    /// Height of the floor where that order leads.
    player_order_y: f32,
    /// The player is on the way through a building: where it comes out and the seconds left.
    player_climb: Option<(Vec3, f32)>,
    /// Q and E were down already when the command view opened: they do not turn it until they are let go.
    turn_held: [bool; 2],
    elevator: Option<highrise::Elevator>,
    company: nightlife::Company,
    /// Last floor shown in the command view of TOWN. `None`: whole buildings.
    storey: Option<u8>,
    /// Places of an order inside a building.
    posts: Vec<Vec3>,
    /// Seconds until a car can hit somebody again.
    ram: f32,
    /// The player's soldier was told to hurry to its order.
    player_run: bool,
    /// Seconds since the last order to walk and where it was: a second one there makes them run.
    last_order: (f32, Vec2),
    /// Where the sandbox makes the player run.
    pub crossing: Option<Vec2>,
    right_press_pos: Vec2,
    placing: placing::Placing,
    order_marker: Vec3,
    order_marker_timer: f32,
    order_marker_hostile: bool,
    /// RTS control groups 1..5 in Command view (bitmask of ally indices 0..31).
    control_groups: [u32; 5],
    /// Seconds since last control-group tap and which group was tapped (for double-tap centering).
    group_tap: (f32, usize),
    anim_lab: anim_lab::AnimLab,
    model_lab: model_lab::ModelLab,
    kits: kits::Kits,
    pub model_showcase: model_showcase::ModelShowcase,
    pub texture_lab: texture_lab::TextureLab,
    pub effects_lab: effects_lab::EffectsLab,
    pub amoeba: amoeba::AmoebaGame,
    devonian: devonian::Reef,
    postfx_wet_lens: f32,
    postfx_was_underwater: bool,
    postfx_blood_lens: f32,
    postfx_chroma_impulse: f32,
    postfx_last_hp: f32,
    postfx_last_elapsed: f32,
}

/// Pixels the mouse may travel and still count as a click (vs. a drag).
/// How close somebody has to be to a parked car to get in.
const PARKED_REACH: f32 = 1.5;
/// Seconds between the two clicks that make the soldiers run.
const DOUBLE_CLICK: f32 = 0.40;
const CLICK_SLOP_PX: f32 = 6.0;
/// Highest first-person view, just short of straight up.
const FPS_LOOK_UP: f32 = 1.50;
/// Third person: below `LOW_VIEW` the camera comes closer, and it looks up to `LOOK_UP`.
const LOW_VIEW: f32 = 0.45;
const LOOK_UP: f32 = -1.45;
/// Seconds the view at the wheel stays where the player left it, before it goes back behind the vehicle.
const LOOK_HOLD: f32 = 2.0;
/// Zoom of the third person, and the closest one of the command view.
const CHASE_ZOOM: (f32, f32) = (3.0, 90.0);
const COMMAND_NEAR: f32 = 1.5;
const ALLY_MELEE_DAMAGE: f32 = 24.0;
/// Share of the damage of a grenade that one of the enemy does, and seconds that a stun grenade lasts.
const FOE_BLAST: f32 = 0.55;
const FLASH_TIME: f32 = 4.5;

/// From what the camera looks at toward the camera.
fn view_back(yaw: f32, pitch: f32) -> Vec3 {
    Vec3::new(pitch.cos() * yaw.sin(), pitch.sin(), pitch.cos() * yaw.cos())
}

/// Distance after turning the wheel: each notch changes it by a share, so far away it goes faster.
fn wheel_zoom(distance: f32, notches: f32) -> f32 {
    distance * 0.86f32.powf(notches.clamp(-8.0, 8.0))
}

/// Pieces and noise of a pane that breaks.
fn shatter(effects: &mut effects::Effects, sound: &mut Soundscape, c: kits::Crash) {
    effects.spawn_shards(c.at, c.sides);
    sound.play(Sfx::Glass, c.at);
}

impl Game {
    pub fn new(width: f32, height: f32) -> Self {
        let aspect = (width / height.max(1.0)).max(0.1);
        let zombies = ZombieManager::new();
        let last_wave = zombies.wave;
        let world = World::generate(MapId::EarthOutpost);
        let soil = soil::Soil::of(&world);
        Self {
            memory_check: 0.0,
            nav: Nav::new(&world),
            world,
            workshop: Default::default(),
            player: Player::new(),
            allies: AllyManager::new(),
            drones: Drones::default(),
            civilians: Civilians::default(),
            traffic: traffic::Traffic::default(),
            crowd: crowd::Crowd::default(),
            garrison: garrison::Garrison::default(),
            beach: beach::Beach::default(),
            outbreak: Outbreak::new(),
            hazards: hazards::Hazards::default(),
            acid_globs: Vec::with_capacity(24),
            thrown_rocks: Vec::with_capacity(12),
            gore: gore::Gore::new(),
            limp: limp::Limp::default(),
            ruins: ruins::Ruins::default(),
            gadgets: gadgets::Gadgets::default(),
            zombies,
            effects: Effects::new(),
            camera: TacticalCamera::new(aspect),
            input: InputState::new(),
            menu: PauseMenu::new(),
            cpu_assist: CpuAssist::default(),
            editor: Editor::default(),
            shop: ShopMenu::new(),
            bag: bag::Bag::default(),
            quickslot: quickslot::QuickSlot::default(),
            engineer: engineer::EngineerState::default(),
            pointing: pointing::Pointing::default(),
            npcs: npc::Npcs::default(),
            loot: loot::Loot::default(),
            cocoons: cocoon::CocoonManager::default(),
            munitions: Munitions::default(),
            haul: Default::default(),
            medevac: Default::default(),
            zoom: 22.0,
            chase: Vec3::ZERO,
            looked: f32::MAX,
            reined: 0.0,
            focus: Vec3::ZERO,
            placed: Vec3::INFINITY,
            far: 220.0,
            tracking: false,
            zoom_to: None,
            should_exit: false,
            elapsed: 0.0,
            leo: Default::default(),
            muzzle_light_timer: 0.0,
            entry: Default::default(),
            flash: None,
            soil,
            world_changed: false,
            drawn_rich: false,
            drawn_hd_textures: false,
            last_wave,
            ally_shots_buf: Vec::with_capacity(96),
            flame_hits_buf: Vec::with_capacity(32),
            prey: Vec::with_capacity(64),
            victims: Vec::with_capacity(64),
            bites: Vec::with_capacity(64),
            contacts: Vec::with_capacity(512),
            friends: Vec::with_capacity(64),
            alert_friends: Vec::with_capacity(16),
            radar_pings: Vec::with_capacity(16),
            radar_pings_rel: Vec::with_capacity(16),
            screen_w: width.max(1.0),
            screen_h: height.max(1.0),
            cinematic: DropshipCinematic::new(),
            xeno_drop: xeno_drop::XenoDrop::new(),
            cabin: None,
            voyage: voyage::Voyage::default(),
            insertion: Insertion::new(),
            siege: siege::Siege::new(),
            hollow: hollow::Hollow::new(),
            vault: vault::Vault::new(),
            suit: exosuit::Exosuit::new(),
            helpless: Default::default(),
            vehicles: Vehicles::default(),
            works: build::Works::default(),
            crew: crew::Crew::default(),
            nests: nests::Nests::default(),
            touchdown: touchdown::Touchdown::default(),
            chimera: chimera::Chimera::default(),
            build_hold: None,
            dozers: Vec::with_capacity(8),
            dozer_timer: 0.0,
            service_timer: 0.0,
            gear: Gear::default(),
            targeting: targeting::Targeting::default(),
            tactics: tactics::Tactics::default(),
            stalker: Default::default(),
            shoulder: Default::default(),
            infection: Default::default(),
            jets: Jets::default(),
            lab: Lab::default(),
            ordnance: Ordnance::default(),
            flak: Flak::default(),
            air_targets: Vec::with_capacity(8),
            arrival: Arrival::new(),
            assault: Assault::new(),
            dday: dday::Dday::default(),
            storm: StormDirector::new(),
            sound: Soundscape::new(),
            god_mode: false,
            hide_hud: false,
            display: hud::Display::default(),
            link: Default::default(),
            pending_skip: false,
            prev_left_down: false,
            prev_right_down: false,
            drill: drill::Drill::default(),
            select_drag_start: None,
            player_selected: false,
            player_order: None,
            player_order_y: 0.0,
            player_climb: None,
            turn_held: [false; 2],
            elevator: None,
            company: nightlife::Company::default(),
            storey: None,
            posts: Vec::with_capacity(64),
            ram: 0.0,
            player_run: false,
            last_order: (f32::MAX, Vec2::ZERO),
            crossing: None,
            right_press_pos: Vec2::ZERO,
            placing: Default::default(),
            order_marker: Vec3::ZERO,
            order_marker_timer: 0.0,
            order_marker_hostile: false,
            control_groups: [0; 5],
            group_tap: (f32::MAX, 0),
            anim_lab: anim_lab::AnimLab::default(),
            model_lab: model_lab::ModelLab::default(),
            kits: kits::Kits::default(),
            model_showcase: model_showcase::ModelShowcase::default(),
            texture_lab: texture_lab::TextureLab::default(),
            effects_lab: effects_lab::EffectsLab::default(),
            amoeba: amoeba::AmoebaGame::default(),
            devonian: devonian::Reef::new(),
            postfx_wet_lens: 0.0,
            postfx_was_underwater: false,
            postfx_blood_lens: 0.0,
            postfx_chroma_impulse: 0.0,
            postfx_last_hp: 100.0,
            postfx_last_elapsed: 0.0,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.screen_w = width.max(1) as f32;
        self.screen_h = height.max(1) as f32;
        self.camera.resize(width, height);
    }

    pub fn screen_size(&self) -> Vec2 {
        Vec2::new(self.screen_w, self.screen_h)
    }

    /// Requests the active cinematic to jump to its end on the next update.
    pub fn skip_cinematic(&mut self) {
        self.pending_skip = self.cinematic_active();
    }

    pub fn seek_xeno_drop(&mut self, t: f32) {
        self.xeno_drop.seek(t, &mut self.camera);
    }

    /// Any scripted sequence (dropship insertion or Operation Blackstorm) is playing.
    pub fn cinematic_active(&self) -> bool {
        self.leo.active || self.cinematic.active || self.xeno_drop.active || self.storm.active || self.arrival.active || self.insertion.active || self.assault.active || self.dday.active || self.touchdown.active || self.chimera.landing.active || self.siege.active || self.vault.active() || self.amoeba.intro_active()
    }

    pub fn map_id(&self) -> MapId {
        self.world.map_id
    }

    /// Rebuilds the battlefield for `map` and (on LV-426) plays the dropship insertion.
    pub fn switch_map(&mut self, map: MapId) {
        self.leave_front();
        self.postfx_wet_lens = 0.0;
        self.postfx_was_underwater = false;
        self.postfx_blood_lens = 0.0;
        self.postfx_chroma_impulse = 0.0;
        self.postfx_last_hp = self.player.hp;
        crate::game::models::set_ground_profile(match map {
            MapId::NeonCity => crate::game::models::GroundProfile::City,
            MapId::Refinery => crate::game::models::GroundProfile::Refinery,
            MapId::Carrier => crate::game::models::GroundProfile::Carrier,
            MapId::Antarctica => crate::game::models::GroundProfile::Antarctica,
            MapId::Jungle | MapId::GraphicsLab => crate::game::models::GroundProfile::Jungle,
            MapId::Fortress => crate::game::models::GroundProfile::Fortress,
            MapId::Normandy => crate::game::models::GroundProfile::Normandy,
            MapId::PhysicsLab | MapId::AnimLab | MapId::ModelShowcase | MapId::TextureLab => crate::game::models::GroundProfile::Lab,
            MapId::WaterLab => crate::game::models::GroundProfile::WaterLab,
            MapId::WallStreet => crate::game::models::GroundProfile::WallStreet,
            MapId::BigCity => crate::game::models::GroundProfile::BigCity,
            MapId::Town | MapId::Siege | MapId::Hollow | MapId::Vault | MapId::ModelLab => crate::game::models::GroundProfile::Town,
            MapId::Desert => crate::game::models::GroundProfile::Desert,
            MapId::Terraformation => crate::game::models::GroundProfile::Planet,
            MapId::HiveWorld => crate::game::models::GroundProfile::HiveWorld,
            MapId::Chimera => crate::game::models::GroundProfile::Chimera,
            MapId::Leo => crate::game::models::GroundProfile::Leo,
            MapId::ProvingGround => crate::game::models::GroundProfile::Proving,
            MapId::EffectsLab => crate::game::models::GroundProfile::Effects,
            MapId::SnowTown => crate::game::models::GroundProfile::SnowTown,
            MapId::Amoeba => crate::game::models::GroundProfile::Amoeba,
            MapId::Devonian => crate::game::models::GroundProfile::Devonian,
            MapId::AirfieldRange => crate::game::models::GroundProfile::Airfield,
            MapId::XenomorphPrime => crate::game::models::GroundProfile::XenoPrime,
            MapId::Custom => crate::game::models::GroundProfile::Custom,
            _ => crate::game::models::GroundProfile::Rolling,
        });
        let nocturnal = |m: MapId| matches!(m, MapId::NeonCity | MapId::Fortress | MapId::Siege | MapId::Hollow | MapId::Vault | MapId::Amoeba);
        if nocturnal(map) {
            // Built for the night: neon and sirens, or tracers and fires.
            self.menu.time_of_day = TimeOfDay::Night;
        } else if nocturnal(self.world.map_id) {
            // That night belongs to those maps, not to the next one.
            self.menu.time_of_day = TimeOfDay::Day;
        }
        if self.editor.active && self.camera.is_command() {
            self.toggle_command();
        }
        models::decks::clear();
        self.world = if map == MapId::Custom { self.editor.load_made(self.workshop.slot) } else { World::generate(map) };
        self.editor.open_map(&mut self.world);
        self.world.lay_decks();
        if let Some(made) = &self.world.made {
            self.menu.time_of_day = made.plan.time();
        }
        self.menu.editing = false;
        self.allies.squad.enter(map);
        self.nav.rebuild(&self.world);
        self.zombies.set_map(&self.world);
        self.camera.reach = self.world.arena_half_size + 2.0;
        self.far = match map {
            MapId::Carrier | MapId::Fortress | MapId::Normandy | MapId::WaterLab => 1400.0,
            // The skyline over the roofs
            MapId::WallStreet | MapId::Siege => 400.0,
            MapId::BigCity | MapId::EmptyCity => 1300.0,
            MapId::Town => 300.0,
            MapId::PhysicsLab => 640.0,
            MapId::Leo | MapId::Desert => 1000.0,
            MapId::Terraformation => 760.0,
            // Up to the big ship from the edge of the air
            MapId::HiveWorld => 3600.0,
            MapId::Amoeba => 2600.0,
            MapId::AirfieldRange => 2200.0,
            MapId::Chimera => 330.0,
            MapId::XenomorphPrime => 340.0,
            MapId::GraphicsLab => 360.0,
            MapId::Custom => 1500.0,
            _ => 220.0,
        };
        self.camera.command_reach = match map {
            MapId::Carrier => 360.0,
            MapId::Fortress | MapId::Normandy | MapId::Custom => 320.0,
            MapId::AirfieldRange => 950.0,
            _ => 220.0,
        };
        self.menu.map_id = map;
        self.menu.close_pages();
        self.deploy(true);
        if map == MapId::AlienHive {
            // Fresh insertion: replace the instant deploy with the full cinematic.
            self.allies.reset();
            self.player.position = DropshipCinematic::ramp_foot() + Vec2::new(0.0, 1.5);
            self.cinematic.start();
        }
        if map == MapId::XenomorphPrime {
            self.allies.reset();
            self.vehicles.list.clear();
            self.player.position = world::xenoprime::RAMP + Vec2::new(0.0, 1.5);
            self.xeno_drop.start();
        }
        if Insertion::serves(map) {
            self.allies.reset();
            self.insertion.start(map);
        }
        if map == MapId::Terraformation {
            self.allies.reset();
            self.touchdown.start();
        }
        if map == MapId::Siege {
            self.allies.reset();
            self.siege.start();
        }
        if map == MapId::StationTest {
            self.setup_station_test();
        }
        if map == MapId::AirfieldRange {
            self.player.position = Vec2::new(140.0, -165.0);
            self.player.yaw = -std::f32::consts::FRAC_PI_2;
            self.gear.owned = [true; gear::GOGGLES.len()];
            self.camera.target = Vec3::new(140.0, world::airfield::LAND_ELEVATION, -165.0);
        }
        if map == MapId::Chimera {
            self.start_landing();
        }
        if map == MapId::Blackstorm {
            self.storm.start();
        }
        if map == MapId::Refinery {
            self.allies.reset();
            self.drones.reset();
            self.arrival.start();
        }
        if map == MapId::Fortress {
            self.allies.reset();
            self.flak.reset(map);
            self.assault.start();
        }
        if map == MapId::Normandy {
            self.allies.reset();
            self.dday.reset(map, &mut self.zombies);
            self.dday.start();
        }
    }

    /// The ramp of the second wave falls: the player and the platoon wade ashore.
    fn land_second_wave(&mut self) {
        let foot = dday::Dday::landing();
        self.player.position = foot;
        self.player.yaw = 0.0;
        self.allies.spawn_platoon(foot);
        self.zombies.hold = false;
        let (at, yaw) = dday::Dday::tank();
        self.vehicles.leave(MeshId::MediumTank, at, yaw);
    }

    /// Sandbox: goes forward to second `t` of the cinematic, or back to its beginning first.
    pub fn seek_landing(&mut self, t: f32) {
        if !self.dday.active || t < self.dday.t {
            self.switch_map(MapId::Normandy);
        }
        while self.dday.t < t.min(dday::END - 0.1) {
            self.update_dday(0.05);
            self.update_hostiles(0.05);
            self.ordnance.update(0.05);
            self.effects.update(0.05);
        }
    }

    /// Plays the battle in an instant up to the moment the player lands.
    fn skip_first_wave(&mut self) {
        self.dday.active = true;
        while self.dday.t < dday::END {
            self.update_dday(0.1);
            self.update_hostiles(0.1);
        }
        self.dday.active = false;
        self.effects.reset();
        self.ordnance.clear();
        self.sound.quiet();
    }

    /// Boats, infantry and cannons of OMAHA BEACH.
    fn update_dday(&mut self, dt: f32) {
        if !self.dday.on {
            return;
        }
        self.dday.update(dt, &self.world, &mut self.zombies, self.player.position, &mut self.effects, &mut self.ordnance);
        for i in 0..self.dday.noises.len() {
            let (sfx, at) = self.dday.noises[i];
            self.sound.play(sfx, at);
        }
        for i in 0..self.dday.gunfire.len() {
            let (weapon, at) = self.dday.gunfire[i];
            self.sound.gunshot(weapon, at);
        }
        for i in 0..self.dday.blasts.len() {
            let b = self.dday.blasts[i];
            if b.ours {
                self.detonate(b.pos, b.radius, b.damage);
            }
            self.shell_shock(b.pos, b.radius, if b.ours { b.damage * 0.4 } else { b.damage });
        }
        match self.dday.fresh {
            Some(dday::News::Nest | dday::News::Cannon) => {
                self.player.add_reward(150, 90);
            }
            Some(dday::News::Secured) => {
                self.player.add_reward(600, 400);
            }
            None => {}
        }
        if !self.dday.active && self.player.aboard.is_none() {
            self.player.position = self.dday.push_out(self.player.position, self.player.radius);
        }
    }

    /// A shell on the beach hurts whoever is on it.
    fn shell_shock(&mut self, at: Vec3, radius: f32, damage: f32) {
        self.limp.blast(at, radius);
        let c = Vec2::new(at.x, at.z);
        let city = self.world.city.is_some();
        // On the stairs of a building, or on a floor or roof far over it
        let sheltered = |feet: Vec3, hidden: bool| hidden || city && (feet.y - at.y).abs() > radius;
        let share = |p: Vec2| (1.0 - 0.7 * p.distance(c) / radius).max(0.0) * (p.distance(c) < radius) as u32 as f32;
        for k in 0..self.dday.crowd() {
            let p = self.dday.place(k);
            if share(p) > 0.0 && self.dday.hurt(k, damage * share(p)) {
                self.effects.spawn_human_blood(Vec3::new(p.x, terrain_height(p.x, p.y) + 1.0, p.y), (p - c).normalize_or(Vec2::Y), true);
            }
        }
        if self.dday.active {
            return;
        }
        for k in 0..self.allies.allies.len() {
            let hurt = damage * share(self.allies.allies[k].pos) * self.allies.allies[k].exposure();
            if hurt > 0.0 && self.allies.allies[k].seat.is_none() && !sheltered(self.allies.allies[k].feet(), self.allies.allies[k].hidden()) {
                self.allies.hurt(k, hurt);
            }
        }
        let hurt = damage * share(self.player.position) * self.player.exposure();
        if hurt > 0.0 && !self.player.is_dead() && !self.god_mode && !sheltered(self.player.world_pos(), self.player_climb.is_some()) {
            self.player.take_damage(hurt);
            self.effects.trigger_damage(0.7);
            self.sound.play(Sfx::Hurt, self.player.eye_world_pos());
        }
    }

    /// Places the player and a 4-marine squad on the ramp, marching into a firing arc.
    fn deploy_marines(&mut self) {
        let lv2 = self.world.map_id == MapId::Refinery;
        let xprime = self.world.map_id == MapId::XenomorphPrime;
        let foot = if lv2 {
            refinery::RAMP
        } else if xprime {
            world::xenoprime::RAMP
        } else {
            DropshipCinematic::ramp_foot()
        };
        self.player.position = foot + Vec2::new(0.0, 1.5);
        self.player.yaw = 0.0;
        let first = self.allies.allies.len();
        if lv2 {
            self.allies.spawn_platoon(foot);
            self.spawn_drone(DroneKind::Gun);
        } else if xprime {
            self.allies.spawn_marine_squad(foot, &self.world);
            if self.vehicles.list.is_empty() {
                self.vehicles.park(vehicles::VehicleKind::Apc, world::xenoprime::APC_AT, 0.0);
            }
            if self.zombies.alive_count() == 0 {
                // Vanguard inside the breached Colony Operations hall + Hive Citadel mouth.
                self.zombies.settle(Vec2::new(1.5, 48.0), zombie::ZombieKind::Queen, 0);
                for (pos, kind) in [
                    // Lurking inside the dark Colony Operations complex ("The Marines Make Entry")
                    (Vec2::new(-8.5, 11.0), zombie::ZombieKind::Shambler),
                    (Vec2::new(9.5, 12.5), zombie::ZombieKind::Warrior),
                    (Vec2::new(0.0, 15.5), zombie::ZombieKind::Runner),
                    // Flanking out of the Hive Citadel beyond the complex
                    (Vec2::new(-5.5, 36.0), zombie::ZombieKind::Warrior),
                    (Vec2::new(6.0, 35.0), zombie::ZombieKind::Warrior),
                    (Vec2::new(-14.0, 30.0), zombie::ZombieKind::Shambler),
                    (Vec2::new(14.5, 29.0), zombie::ZombieKind::Runner),
                ] {
                    self.zombies.settle_xeno(pos, kind, 0);
                }
            }
        } else {
            self.allies.spawn_marine_squad(foot, &self.world);
        }
        for (k, ally) in self.allies.allies[first..].iter_mut().enumerate() {
            let goal = ally.pos;
            ally.order(goal, goal);
            // Start in a column on the ramp so they visibly walk out of the bay.
            ally.pos = foot + Vec2::new(if k % 2 == 0 { -0.6 } else { 0.6 }, -0.4 - k as f32 * 0.5);
        }
    }

    /// PROVING GROUND: the squad inside its fort, with charges, claymores and sentry guns.
    fn man_fort(&mut self) {
        use items::{Gadget, Item, ItemKind};
        let start = crate::game::world::proving::START;
        (self.player.position, self.player.yaw) = (start, 0.0);
        for g in [Gadget::C4, Gadget::C4, Gadget::C4, Gadget::Fire, Gadget::Gas, Gadget::Claymore, Gadget::Claymore] {
            self.player.inventory.pack.add(Item::new(ItemKind::Gadget(g)));
        }
        self.settle(loot::Side::Player);
        for k in 0..6 {
            let x = (k % 3) as f32 * 4.0 - 4.0;
            self.allies.enlist(k, start + Vec2::new(x, if k < 3 { 2.2 } else { -6.0 }), if k < 3 { 0.0 } else { std::f32::consts::PI });
            let Some(ally) = self.allies.allies.last_mut() else { continue };
            ally.stow();
            ally.kit.inventory.pack.add(Item::new(ItemKind::Gadget(if k % 3 == 1 { Gadget::Sentry } else { Gadget::Claymore })));
            ally.repack();
        }
        for (at, things) in [
            (Vec2::new(-9.0, 0.0), &[Gadget::Sentry, Gadget::Sentry, Gadget::C4, Gadget::C4][..]),
            (Vec2::new(9.0, 0.0), &[Gadget::Fire, Gadget::Fire, Gadget::Gas, Gadget::Gas, Gadget::Claymore, Gadget::Claymore, Gadget::Claymore][..]),
        ] {
            let mut pack = items::Pack::default();
            for &g in things {
                pack.add(Item::new(ItemKind::Gadget(g)));
            }
            pack.add(Item::new(ItemKind::JerryCan));
            self.loot.push(Vec3::new(at.x, terrain_height(at.x, at.y), at.y), "SUPPLIES", false, pack);
        }
    }

    fn land_on_beach(&mut self) {
        self.player.position = fortress::BEACH;
        self.player.yaw = 0.0;
        self.allies.spawn_platoon(fortress::BEACH);
    }

    /// The squad jumps out of the helicopters and spreads around them.
    fn deploy_from_helicopters(&mut self) {
        let map = self.world.map_id;
        let turn = |v: Vec2| {
            let r = Quat::from_rotation_y(Insertion::yaw(map)) * Vec3::new(v.x, 0.0, v.y);
            Vec2::new(r.x, r.z)
        };
        let pads = Insertion::pads(map);
        for (s, &pad) in pads.iter().enumerate() {
            for k in 0..insertion::LOAD {
                let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                let row = (k / 2) as f32;
                let door = pad + turn(Vec2::new(side * (2.1 + 0.25 * row), 1.0 - row * 0.8));
                let post = pad + turn(Vec2::new(side * (7.0 + 0.8 * (row - 1.5).abs()), 5.0 - row * 3.2));
                let face = turn(Vec2::new(side, 0.0));
                self.allies.enlist(s * insertion::LOAD + k, door, face.x.atan2(face.y));
                if let Some(a) = self.allies.allies.last_mut() {
                    a.order(post, post);
                }
            }
        }
        self.player.position = pads[0] + turn(Vec2::new(-3.0, 3.4));
        self.player.yaw = Insertion::yaw(map);
    }

    /// Reads and saves the changes of the editor in `dir`, and applies those of the current map.
    pub fn use_map_folder(&mut self, dir: std::path::PathBuf) {
        self.editor.dir = Some(dir);
        models::decks::clear();
        self.world = if self.world.made.is_some() { self.editor.load_made(self.workshop.slot) } else { World::generate(self.world.map_id) };
        self.editor.open_map(&mut self.world);
        self.world.lay_decks();
        self.open_ground();
        self.nav.rebuild(&self.world);
        self.world_changed = true;
    }

    /// Stops the battle and opens the map editor. Returns `false` during a cinematic and in BIG
    /// CITY, whose objects come and go and have no fixed number to save their changes under.
    pub fn enter_editor(&mut self) -> bool {
        if self.cinematic_active() || self.world.city.is_some() || self.world.open.is_some() || self.world.map_id == MapId::Devonian {
            return false;
        }
        if !self.editor.active {
            if !self.camera.is_command() {
                self.toggle_command();
            }
            self.camera.cinematic = None;
            self.shop.open = false;
            // The editor works on the map as it was made.
            self.leave_vehicle();
            self.vehicles.list.retain(|v| !v.kind.rolls());
            self.haul = Default::default();
            self.world.put_back();
            // What is placed stands on the ground itself.
            models::decks::clear();
            if self.open_ground() {
                self.nav.rebuild(&self.world);
            }
            self.world_changed = true;
            self.editor.active = true;
            self.editor.testing = None;
            self.editor.replant = true;
            self.menu.editing = true;
        }
        true
    }

    /// Goes back to a new battle on the edited map, without its cinematic.
    pub fn leave_editor(&mut self) {
        if !self.editor.active {
            return;
        }
        self.editor.close(&mut self.world);
        self.menu.editing = false;
        self.world.index_colliders();
        self.world.lay_decks();
        self.nav.rebuild(&self.world);
        if self.camera.is_command() {
            self.toggle_command();
        }
        self.restart();
        self.player.position = self.world.resolve_circle(self.player.position, 0.42);
        let cut_off = self.cut_off_entries();
        let unsaved = if self.editor.dirty { "MAP CHANGES ARE NOT SAVED" } else { "" };
        if cut_off > 0 {
            self.editor.say(format!("{cut_off} ENEMY ENTRIES CANNOT REACH YOU   {unsaved}"));
        } else if self.editor.dirty {
            self.editor.say(unsaved);
        }
    }

    /// Places where hostiles come from without a way to the player.
    fn cut_off_entries(&mut self) -> usize {
        // The fort of PROVING GROUND is closed on purpose: hostiles go over its wall.
        if self.world.map_id == MapId::Carrier || self.world.map_id == MapId::ProvingGround || matches!(self.world.map_id, MapId::Hollow | MapId::Vault | MapId::GraphicsLab | MapId::EffectsLab | MapId::AnimLab | MapId::ModelLab | MapId::ModelShowcase | MapId::TextureLab) || self.lab.active {
            return 0;
        }
        // Without entries, the waves of these maps only come from places that reach the player.
        if self.world.made.as_ref().is_some_and(|m| m.plan.waves() == custom::Waves::Off || !m.plan.marks.iter().any(|m| matches!(m.kind.what, custom::What::Entry))) {
            return 0;
        }
        let reach = self.world.arena_half_size * 0.85;
        let ring = (0..32).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 32.0) * reach);
        let ring = ring.filter(|_| self.world.spawn_points.is_empty());
        self.nav.cut_off(self.world.spawn_points.iter().copied().chain(ring), self.player.position)
    }

    /// Main menu, over one of the maps where the squad waits. Each time it opens it shows the next.
    pub fn open_front(&mut self) {
        let b = self.menu.backdrop;
        self.open_front_on(if b.time > 0.0 { b.next().scene } else { b.scene });
    }

    /// The same, on the picture `scene` of `front::SCENES`.
    pub fn open_front_on(&mut self, scene: usize) {
        let backdrop = front::Backdrop::new(scene);
        self.switch_map(backdrop.scene().map);
        // Already on the ground, without the flight that brings them
        self.deploy(false);
        // In a wedge that looks at the camera
        let yaw = self.player.yaw;
        self.allies.allies.truncate(FRONT_SQUAD.len());
        for (ally, (x, z, turn)) in self.allies.allies.iter_mut().zip(FRONT_SQUAD) {
            let at = Quat::from_rotation_y(yaw) * Vec3::new(x, 0.0, z);
            (ally.pos, ally.yaw) = (self.player.position + Vec2::new(at.x, at.z), yaw + turn);
        }
        self.menu.close_pages();
        (self.menu.open, self.menu.front, self.menu.selected, self.menu.time) = (true, true, 0, 0.0);
        self.menu.warning = "";
        self.menu.time_of_day = backdrop.scene().time;
        self.menu.backdrop = backdrop;
        self.list_made();
        self.frame_front(0.0);
    }

    /// Moves what is alive behind the main menu: the time, for the wind and the smoke, and the camera,
    /// which drifts through the shots of the picture and leans a little after the pointer.
    fn frame_front(&mut self, dt: f32) {
        self.elapsed += dt;
        let pointer = self.input.mouse_pos / self.screen_size().max(Vec2::ONE);
        self.menu.backdrop.step(dt, pointer);
        // The squad stays on the right, free of the rows
        self.camera.cinematic = Some(self.menu.backdrop.pose(self.player.world_pos(), self.player.yaw));
    }

    /// From the main menu to a battle.
    fn leave_front(&mut self) {
        if std::mem::take(&mut self.menu.front) {
            self.camera.cinematic = None;
            // The light was of the picture, unless another one was chosen there
            if self.menu.time_of_day == self.menu.backdrop.scene().time {
                self.menu.time_of_day = TimeOfDay::Day;
            }
        }
    }

    /// Whether a menu action would lose changes of the editor. The second time it goes ahead.
    fn guards_changes(&mut self, action: MenuAction) -> bool {
        let reloads = match action {
            MenuAction::ChangeMap(_) | MenuAction::PlayMade(_) | MenuAction::EditMade(_) | MenuAction::CreateMade(..) | MenuAction::Leave | MenuAction::Exit => true,
            MenuAction::Restart => matches!(self.world.map_id, MapId::Fortress | MapId::Normandy) && !self.editor.active,
            _ => false,
        };
        if !reloads || !self.editor.dirty || self.editor.warned {
            return false;
        }
        self.editor.warned = true;
        self.menu.map_id = self.world.map_id;
        self.menu.ask(action, true);
        true
    }

    fn update_editor(&mut self, dt: f32) {
        self.elapsed += dt;
        let screen = self.screen_size();
        let (ctrl, over) = (self.input.is_key_down(KeyCode::ControlLeft) || self.input.is_key_down(KeyCode::ControlRight), editor::ui::covers(self.input.mouse_pos / screen));
        if !ctrl && !self.editor.is_typing() {
            self.pan_command_view(dt);
        }
        if self.input.middle_down && !over {
            self.drag_command_view();
        }
        if self.editor.orbits(&self.input) {
            self.turn_command_view(-self.input.mouse_delta.x * 0.0065, -self.input.mouse_delta.y * 0.0045);
        }
        if self.input.scroll_delta.abs() > 1e-4 && !over {
            self.turn_wheel();
        }
        self.place_command_view(dt);
        self.camera.update(dt);
        self.editor.presence.tick(dt);
        let i = &self.input;
        let moves = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD].into_iter().any(|k| i.is_key_down(k)) && !self.editor.is_typing();
        // The author takes the view back by using it.
        if !over && (i.right_down || i.middle_down || i.left_down || i.scroll_delta.abs() > 1e-4) || moves {
            self.editor.presence.follow = false;
        }
        self.editor.update(&mut self.world, &self.input, &self.camera, screen, dt);
        self.update_made_in_editor(dt);
        if let Some(request) = self.editor.request.take() {
            self.sound.click();
            self.serve_editor(request);
        }
    }

    fn serve_editor(&mut self, request: editor::Request) {
        use editor::Request;
        match request {
            Request::Menu => {
                self.menu.toggle();
                self.list_made();
            }
            Request::Play => self.try_map(),
            Request::Open(slot) => {
                self.open_made(slot);
                self.enter_editor();
            }
            Request::Create(slot, recipe) => self.create_made(slot, recipe),
            Request::Look(at) => {
                self.sync_command_view();
                self.focus = Vec3::new(at.x, terrain_height(at.x, at.y), at.y);
                (self.zoom, self.zoom_to, self.tracking) = (self.zoom.min(40.0), None, false);
            }
        }
    }

    /// Plays the map as it is now; `F5` comes back to the same view with everything that can be undone.
    fn try_map(&mut self) {
        let c = &self.camera;
        let view = editor::Testing { focus: self.focus, yaw: c.yaw, pitch: c.pitch, zoom: self.zoom };
        self.leave_editor();
        self.editor.testing = Some(view);
    }

    /// Back from trying the map. `false` if it was not being tried.
    fn end_trial(&mut self) -> bool {
        let Some(view) = self.editor.testing.filter(|_| !self.editor.active) else { return false };
        // Nothing of the battle stays: neither the dead nor what it broke.
        self.restart();
        if !self.enter_editor() {
            return false;
        }
        self.sync_command_view();
        (self.camera.yaw, self.camera.pitch) = (view.yaw, view.pitch);
        (self.focus, self.zoom, self.zoom_to, self.tracking) = (view.focus, view.zoom, None, false);
        true
    }

    /// The ground follows the mouse.
    fn drag_command_view(&mut self) {
        self.sync_command_view();
        let d = self.input.mouse_delta * self.camera.distance.max(8.0) * 1.1 / self.screen_h;
        let (sin, cos) = self.camera.yaw.sin_cos();
        let reach = self.camera.reach;
        self.focus.x = (self.focus.x - cos * d.x - sin * d.y).clamp(-reach, reach);
        self.focus.z = (self.focus.z + sin * d.x - cos * d.y).clamp(-reach, reach);
        (self.zoom_to, self.tracking) = (None, false);
    }

    /// Restart of the pause menu: on the fortress island it plays the assault again. After a death,
    /// `restart` goes straight back to the battle.
    pub fn restart_mission(&mut self) {
        if matches!(self.world.map_id, MapId::Fortress | MapId::Normandy | MapId::Vault) {
            self.switch_map(self.world.map_id);
        } else {
            self.restart();
        }
    }

    pub fn restart(&mut self) {
        self.deploy(false);
    }

    /// Everything back to the start of the battle. `opening`: a cinematic follows, which on OMAHA
    /// BEACH is the beginning of the battle itself.
    fn deploy(&mut self, opening: bool) {
        self.sound.reset_scene();
        self.world_changed = true;
        self.cabin = None;
        self.ruins.reset();
        self.player.reset();
        self.player.dress(self.world.map_id);
        self.allies.of_1944 = self.world.map_id == MapId::Normandy;
        self.allies.police = self.world.map_id == MapId::Siege;
        self.shop.of_1944 = self.allies.of_1944;
        self.allies.reset();
        self.pointing = pointing::Pointing::default();
        self.engineer.reset();
        self.npcs.clear();
        self.reset_tactics();
        self.drones.reset();
        self.vehicles.reset(self.world.map_id, &mut self.allies);
        self.gear = Gear::default();
        self.loot.reset();
        self.cocoons.reset();
        self.close_bag();
        let moved = std::mem::take(&mut self.haul).moved | self.world.is_missing_props();
        self.world.put_back();
        if self.open_ground() | moved {
            self.nav.rebuild(&self.world);
        }
        self.hazards.reset(&self.world);
        self.acid_globs.clear();
        self.thrown_rocks.clear();
        self.gore.clear();
        self.limp.reset();
        self.gadgets.reset();
        self.jets.reset(self.world.map_id);
        self.ordnance.clear();
        self.munitions.clear();
        self.flak.reset(self.world.map_id);
        self.zombies.reset();
        self.effects.reset();
        self.effects.acid_blood = matches!(self.world.map_id, MapId::AlienHive | MapId::XenomorphPrime);
        self.civilians.list.clear();
        self.traffic.reset(self.world.map_id == MapId::BigCity);
        self.crowd.reset(self.world.map_id == MapId::BigCity);
        self.garrison.reset(self.world.map_id == MapId::BigCity);
        self.beach.reset(self.world.map_id == MapId::BigCity);
        self.infection.reset();
        self.world.hulls.clear();
        self.outbreak = Outbreak::new();
        self.cinematic.settle();
        self.xeno_drop.settle();
        self.insertion.settle();
        self.arrival.settle();
        let fortress = self.world.map_id == MapId::Fortress;
        self.assault.settle(fortress);
        if fortress {
            Assault::ruined().for_each(|k| self.flak.destroy(k));
        }
        self.storm.settle(self.world.map_id == MapId::Blackstorm);
        self.camera.cinematic = None;
        self.select_drag_start = None;
        self.player_order = None;
        self.crossing = None;
        self.order_marker_timer = 0.0;
        self.order_marker_hostile = false;
        self.control_groups = [0; 5];
        if Insertion::serves(self.world.map_id) {
            self.deploy_from_helicopters();
        }
        if matches!(self.world.map_id, MapId::AlienHive | MapId::XenomorphPrime | MapId::Refinery) {
            self.deploy_marines();
        }
        if self.world.map_id == MapId::Carrier {
            // Nobody attacks: the squad waits between the aircraft.
            self.zombies.hold = true;
            self.player.position = Vec2::new(12.0, 30.0);
            self.player.yaw = -0.5;
            self.allies.spawn_platoon(Vec2::new(14.0, 31.0));
            for k in 0..8 {
                self.allies.enlist(k, Vec2::new(6.5 + (k % 4) as f32 * 1.5, -29.0 - (k / 4) as f32 * 1.6), 0.0);
            }
        }
        if self.world.map_id.is_big_city() {
            // Nobody attacks yet: the squad starts at a crossing of the center.
            self.zombies.hold = true;
            self.player.position = bigcity::START;
            self.player.yaw = std::f32::consts::PI;
            self.allies.spawn_platoon(bigcity::START);
        }
        if self.world.map_id == MapId::Town {
            self.player.position = town::START;
            self.player.yaw = 0.0;
            self.allies.spawn_platoon(town::START);
        }
        if self.world.map_id == MapId::SnowTown {
            self.player.position = world::snowtown::START;
            self.player.yaw = 0.0;
            self.allies.spawn_platoon(world::snowtown::START);
        }
        if self.world.map_id == MapId::ProvingGround {
            self.man_fort();
        }
        self.begin_siege();
        self.begin_hollow();
        self.begin_vault(opening);
        if self.world.map_id == MapId::Fortress {
            self.land_on_beach();
        }
        self.dday.reset(self.world.map_id, &mut self.zombies);
        if self.dday.on && !opening {
            self.skip_first_wave();
            self.land_second_wave();
        }
        if !self.allies.allies.is_empty() {
            for ally in &mut self.allies.allies {
                ally.order_pos = None;
            }
        }
        if self.world.map_id == MapId::Refinery {
            self.world.set_breached(false);
            self.zombies.hold = true;
            self.civilians.spawn(&self.nav);
        }
        self.lab.reset(&self.world);
        if self.lab.active {
            // Nobody attacks: the player stands in front of the experiments.
            self.zombies.hold = true;
            self.player.position = if self.lab.wet() { Vec2::new(0.0, 6.0) } else { lab::stations::START };
            self.player.yaw = std::f32::consts::PI;
        }
        self.kits.reset(&self.world);
        self.world.mend_windows();
        self.model_lab.reset(self.world.map_id == MapId::ModelLab);
        if self.model_lab.active {
            // Nobody attacks: the player stands in front of both marines.
            self.zombies.hold = true;
            self.player.position = world::model_lab::START;
            self.player.yaw = std::f32::consts::PI;
            self.allies.reset();
        }
        clip::load();
        self.anim_lab.reset(self.world.map_id == MapId::AnimLab);
        if self.world.map_id == MapId::AnimLab {
            // Peaceful animation studio: no hostiles, player faces the hero turntable.
            self.zombies.hold = true;
            self.player.position = world::anim_lab::START;
            self.player.yaw = std::f32::consts::PI;
            self.allies.reset();
        }
        self.model_showcase.reset(self.world.map_id == MapId::ModelShowcase);
        if self.world.map_id == MapId::ModelShowcase {
            // Peaceful model showroom: no hostiles, player faces the central hero turntable.
            self.zombies.hold = true;
            self.player.position = world::model_showcase::START;
            self.player.yaw = std::f32::consts::PI;
            self.allies.reset();
        }
        self.texture_lab.reset(self.world.map_id == MapId::TextureLab);
        if self.world.map_id == MapId::TextureLab {
            self.zombies.hold = true;
            self.player.position = world::texture_lab::START;
            self.player.yaw = std::f32::consts::PI;
            self.allies.reset();
        }
        self.effects_lab.reset(self.world.map_id == MapId::EffectsLab);
        if self.effects_lab.active {
            // Nobody attacks: the player stands in front of the explosions.
            self.zombies.hold = true;
            self.player.position = world::effects_lab::START;
            self.player.yaw = std::f32::consts::PI;
            self.allies.reset();
        }
        if self.world.map_id == MapId::Devonian {
            self.zombies.hold = true;
            self.allies.reset();
            self.devonian = devonian::Reef::new();
            let at = self.devonian.position;
            self.player.position = Vec2::new(at.x, at.z);
            self.devonian.follow(&mut self.camera);
        }
        if self.world.map_id == MapId::Amoeba {
            self.zombies.hold = true;
            self.allies.reset();
            self.player.position = world::amoeba::START;
            self.amoeba.start(opening);
        } else {
            if self.amoeba.active {
                self.camera.mode = wiel_engine::camera::CameraMode::Tactical3rd;
            }
            self.amoeba.active = false;
            self.amoeba.intro = None;
        }
        if self.world.map_id == MapId::GraphicsLab {
            // Peaceful visual gallery: no hostiles, player faces the showcase plaza & squad.
            self.zombies.hold = true;
            self.player.position = world::graphics_lab::START;
            self.player.yaw = std::f32::consts::PI;
            self.allies.reset();
            for (k, x) in [-3.2_f32, -1.1, 1.1, 3.2].into_iter().enumerate() {
                self.allies.enlist(k, Vec2::new(x, 4.2), 0.0);
            }
        }
        self.begin_leo(opening);
        self.populate();
        self.begin_outpost();
        self.begin_voyage();
        self.begin_chimera();
        self.last_wave = self.zombies.wave;
        self.muzzle_light_timer = 0.0;
        self.flash = None;
        self.entry.reset(&self.world);
        self.camera.follow_target(self.player.world_pos(), 1.0);
        self.camera.set_fps_eye(self.player.eye_world_pos());
    }

    /// First-person and organism controls capture the mouse while their menus are closed.
    pub fn wants_cursor_lock(&self) -> bool {
        let looks = if self.amoeba.active { self.amoeba.wants_cursor_lock() && !self.editor.active } else { self.camera.is_fps() };
        (looks || self.world.map_id == MapId::Devonian) && !self.menu.open && !self.shop.open && !self.bag.open && !self.choosing_floor()
    }

    fn kill_reward(kind: ZombieKind) -> (u32, u32) {
        match kind {
            ZombieKind::Shambler => (15, 12),
            ZombieKind::Runner => (22, 18),
            ZombieKind::Warrior => (32, 26),
            ZombieKind::Brute => (65, 55),
            ZombieKind::Raptor => (28, 22),
            ZombieKind::Squid => (60, 48),
            ZombieKind::Rex => (140, 110),
            ZombieKind::Android => (18, 14),
            ZombieKind::Juggernaut => (70, 55),
            ZombieKind::Sentinel => (30, 24),
            ZombieKind::Walker => (260, 200),
            ZombieKind::Soldier => (20, 16),
            ZombieKind::Scarab => (12, 10),
            ZombieKind::Mantis => (42, 34),
            ZombieKind::Worm => (90, 70),
            ZombieKind::Tyrant => (230, 180),
            ZombieKind::Queen => (1500, 1200),
            ZombieKind::Amalgam => (36, 30),
            ZombieKind::Sower => (60, 50),
            ZombieKind::Harpy => (34, 28),
            ZombieKind::Lurker => (55, 44),
            ZombieKind::Sac => (180, 140),
            ZombieKind::Heart => (1500, 1200),
            ZombieKind::Spitter => (48, 38),
        }
    }

    /// Steps pressurized Spitter venom globs (3.2 s slow/poison status + liquid acid puddle)
    /// and Brute/Tyrant spinning rubble/boulder throws.
    fn step_acid_and_rocks(&mut self, dt: f32) {
        const GRAV: f32 = 14.0;
        let player_pos = self.player.world_pos();
        let mut i = 0;
        while i < self.acid_globs.len() {
            let mut g = self.acid_globs[i];
            g.life -= dt;
            let prev = g.pos;
            g.vel.y -= GRAV * dt;
            g.pos += g.vel * dt;
            let step = g.pos - prev;
            let step_len = step.length();
            let ground_y = terrain_height(g.pos.x, g.pos.z);
            let hit_world = g.pos.y <= ground_y + 0.08
                || (step_len > 1e-4 && self.world.trace(prev, step / step_len, step_len).is_some());
            let hit_player = self.player.alive && g.pos.distance_squared(player_pos + Vec3::Y * 0.9) < 1.15 * 1.15;
            let hit_ally = self.allies.allies.iter().any(|a| a.hp > 0.0 && g.pos.distance_squared(Vec3::new(a.pos.x, terrain_height(a.pos.x, a.pos.y) + a.lift + 0.9, a.pos.y)) < 1.15 * 1.15);
            if g.life <= 0.0 || hit_world || hit_player || hit_ally {
                let at = Vec3::new(g.pos.x, g.pos.y.max(ground_y + 0.05), g.pos.z);
                let out_xz = Vec2::new(g.vel.x, g.vel.z).normalize_or(Vec2::Y);
                self.effects.spawn_blood_kind(at, out_xz, true, false, effects::BloodKind::AlienAcid);
                self.hazards.spill(hazards::Stuff::Toxin, at, 2.2);
                self.sound.play(Sfx::Dash, at);
                // Splash damage + 3.2 s VENOM slow/poison debuff on player & allies within 2.6 m!
                if self.player.alive && at.distance_squared(player_pos + Vec3::Y * 0.8) < 2.6 * 2.6 {
                    if !self.god_mode {
                        self.player.hp = (self.player.hp - 12.0).max(1.0);
                        self.player.harm.status.venom = self.player.harm.status.venom.max(3.2);
                    }
                    self.camera.add_shake(0.28, 0.22);
                }
                for a in &mut self.allies.allies {
                    if a.hp > 0.0 {
                        let ap = Vec3::new(a.pos.x, terrain_height(a.pos.x, a.pos.y) + a.lift + 0.8, a.pos.y);
                        if at.distance_squared(ap) < 2.6 * 2.6 {
                            a.hp = (a.hp - 12.0).max(1.0);
                            a.harm.status.venom = a.harm.status.venom.max(3.2);
                        }
                    }
                }
                self.acid_globs.swap_remove(i);
            } else {
                self.acid_globs[i] = g;
                i += 1;
            }
        }

        let mut j = 0;
        while j < self.thrown_rocks.len() {
            let mut r = self.thrown_rocks[j];
            r.life -= dt;
            r.spin += dt * 7.5;
            let prev = r.pos;
            r.vel.y -= GRAV * dt;
            r.pos += r.vel * dt;
            let step = r.pos - prev;
            let step_len = step.length();
            let ground_y = terrain_height(r.pos.x, r.pos.z);
            let hit_world = r.pos.y <= ground_y + 0.18
                || (step_len > 1e-4 && self.world.trace(prev, step / step_len, step_len).is_some());
            let hit_player = self.player.alive && r.pos.distance_squared(player_pos + Vec3::Y * 0.9) < 1.25 * 1.25;
            let hit_ally = self.allies.allies.iter().any(|a| a.hp > 0.0 && r.pos.distance_squared(Vec3::new(a.pos.x, terrain_height(a.pos.x, a.pos.y) + a.lift + 0.9, a.pos.y)) < 1.25 * 1.25);
            if r.life <= 0.0 || hit_world || hit_player || hit_ally {
                let at = Vec3::new(r.pos.x, r.pos.y.max(ground_y + 0.1), r.pos.z);
                for _ in 0..4 {
                    self.effects.spawn_dirt(at);
                }
                self.ordnance.smoke(at + Vec3::Y * 0.4, Vec3::Y * 1.8, 1.8, 1.4, 0.30);
                self.sound.play(Sfx::Boom, at);
                if self.player.alive && at.distance_squared(player_pos + Vec3::Y * 0.8) < 2.8 * 2.8 {
                    if !self.god_mode {
                        self.player.hp = (self.player.hp - 24.0).max(1.0);
                    }
                    self.camera.add_shake(0.55, 0.32);
                }
                for a in &mut self.allies.allies {
                    if a.hp > 0.0 {
                        let ap = Vec3::new(a.pos.x, terrain_height(a.pos.x, a.pos.y) + a.lift + 0.8, a.pos.y);
                        if at.distance_squared(ap) < 2.8 * 2.8 {
                            a.hp = (a.hp - 24.0).max(1.0);
                        }
                    }
                }
                self.thrown_rocks.swap_remove(j);
            } else {
                self.thrown_rocks[j] = r;
                j += 1;
            }
        }
    }

    /// Renders glowing liquid Spitter acid comets (`MeshId::AcidDrop` + dynamic green glow light)
    /// and spinning Brute/Tyrant boulders (`MeshId::Rock`).
    fn render_acid_and_rocks(&self, renderer: &mut Renderer) {
        for g in &self.acid_globs {
            let dir = g.vel.normalize_or(Vec3::Z);
            let rot = Quat::from_rotation_arc(Vec3::Z, dir);
            // Main glowing liquid venom comet
            let model = Mat4::from_scale_rotation_translation(Vec3::new(2.8, 2.8, 4.4), rot, g.pos);
            renderer.submit(MeshId::AcidDrop, InstanceRaw::new(model, [0.42, 1.0, 0.14, 1.0]), g.pos, 0.6);
            // Two trailing neon-green acid droplets for a fluid liquid-spit look
            for (k, back) in [(0.35_f32, 0.32_f32), (0.68, 0.58)] {
                let p = g.pos - dir * back;
                let s = 2.0 - k;
                let m = Mat4::from_scale_rotation_translation(Vec3::new(s, s, s * 1.6), rot, p);
                renderer.submit(MeshId::AcidDrop, InstanceRaw::new(m, [0.55, 1.0, 0.22, 0.9]), p, 0.4);
            }
            renderer.push_point_light(g.pos, 5.5, [0.35, 1.0, 0.15], 2.2);
        }
        for r in &self.thrown_rocks {
            let rot = Quat::from_euler(glam::EulerRot::XYZ, r.spin, r.spin * 0.7, r.spin * 0.4);
            let model = Mat4::from_scale_rotation_translation(Vec3::splat(0.58), rot, r.pos);
            renderer.submit(MeshId::Rock, InstanceRaw::new(model, [0.46, 0.43, 0.39, 1.0]), r.pos, 0.8);
        }
    }

    pub fn update(&mut self, raw_dt: f32, screen_w: f32, screen_h: f32) {
        enter(Phase::Update);
        self.serve_agent(raw_dt);
        self.step(raw_dt, screen_w, screen_h);
        self.update_ruins();
        self.update_limp();
        self.collect_contacts();
        self.list_marks();
        self.watch_memory(raw_dt);
        self.update_sound(raw_dt.clamp(0.0, 0.05));
        enter(Phase::Outside);
    }

    /// On PCs of 8 GB or less, lets go of the blocks of BIG CITY that are far when RAM runs short.
    fn watch_memory(&mut self, dt: f32) {
        self.memory_check -= dt;
        if self.memory_check > 0.0 {
            return;
        }
        self.memory_check = 2.0;
        let budget = self.menu.graphics.memory_budget();
        if let Some(city) = self.world.city.as_mut().filter(|_| budget.is_small()) {
            if budget.should_evict(wiel_engine::memory::available_mb()) {
                city.trim();
            }
        }
    }

    /// Opens the sound device. Without this call the game is silent.
    pub fn start_sound(&mut self) {
        self.sound.audio.start(sound::bank::build);
    }

    fn step(&mut self, raw_dt: f32, screen_w: f32, screen_h: f32) {
        if self.world.map_id == MapId::Devonian && !self.menu.open {
            self.screen_w = screen_w.max(1.0);
            self.screen_h = screen_h.max(1.0);
            self.camera.far = self.far;
            if self.input.is_key_just_pressed(KeyCode::Escape) {
                self.menu.toggle();
                self.list_made();
            } else {
                let dt = raw_dt.clamp(0.0, 0.05);
                self.elapsed += dt;
                self.devonian.update(dt, &self.input, &mut self.camera);
                let at = self.devonian.position;
                self.player.position = Vec2::new(at.x, at.z);
                self.camera.update(dt);
            }
            self.input.end_frame();
            return;
        }
        if self.amoeba.active && !self.menu.open && !self.editor.active {
            let dt = raw_dt.clamp(0.0, 0.05);
            self.elapsed += dt;
            self.screen_w = screen_w.max(1.0);
            self.screen_h = screen_h.max(1.0);
            self.camera.far = self.far;
            if self.input.is_key_just_pressed(KeyCode::Escape) {
                if self.amoeba.menu_open {
                    self.amoeba.menu_open = false;
                } else {
                    self.menu.toggle();
                    self.list_made();
                }
                self.input.end_frame();
                return;
            }
            if std::mem::take(&mut self.pending_skip) {
                self.amoeba.skip_intro();
            }
            self.nav.begin_frame();
            self.amoeba.update(dt, &self.input, &mut self.camera, &mut self.world, &mut self.ordnance, &mut self.sound, self.screen_w, self.screen_h, &mut self.nav);
            // Shadows, light and sound follow whoever is under control.
            let at = self.amoeba.controlled_world_pos();
            self.player.position = Vec2::new(at.x, at.z);
            self.knock_glass();
            self.kits.update(dt, &mut self.world);
            self.effects.update(dt);
            self.ordnance.update(dt);
            self.camera.update(dt);
            self.input.end_frame();
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::F8)
            && !(self.menu.open || self.shop.open || self.bag.open || self.editor.active)
        {
            self.display = self.display.next();
        }
        if self.helpless() {
            self.hide_keys(raw_dt.clamp(0.0, 0.05));
            self.step_soldier(raw_dt, screen_w, screen_h);
            return self.give_keys_back();
        }
        self.helpless.rest();
        let boarded = self.board_suit();
        if !self.suited() && !boarded {
            return self.step_soldier(raw_dt, screen_w, screen_h);
        }
        if !boarded {
            self.work_suit(raw_dt.clamp(0.0, 0.05));
        }
        self.suit.hide_input(&mut self.input);
        self.step_soldier(raw_dt, screen_w, screen_h);
        self.suit.give_input_back(&mut self.input);
    }

    fn step_soldier(&mut self, raw_dt: f32, screen_w: f32, screen_h: f32) {
        let dt = raw_dt.clamp(0.0, 0.05);
        self.nav.begin_frame();
        self.screen_w = screen_w.max(1.0);
        self.screen_h = screen_h.max(1.0);

        // Escape closes shop if open, otherwise toggles the Pause Menu
        if self.input.is_key_just_pressed(KeyCode::Escape) {
            if self.bag.open {
                self.close_bag();
            } else if self.shop.open {
                self.shop.open = false;
            } else if self.choosing_floor() && !self.menu.open {
                self.elevator = None;
            } else if !self.menu.open && self.editor.active && self.editor.step_back(&mut self.world) {
                // It left a text, a list, a tool or the selection
            } else {
                self.menu.toggle();
                self.list_made();
            }
            self.input.end_frame();
            return;
        }

        // B or Tab toggles the Armory & Squad Shop (when Pause Menu is closed)
        if !self.menu.open
            && !self.editor.active
            && (self.input.is_key_just_pressed(KeyCode::KeyB)
                || self.input.is_key_just_pressed(KeyCode::Tab))
        {
            self.close_bag();
            self.shop.toggle();
            self.input.end_frame();
            return;
        }

        let finish = self.input.is_key_just_pressed(KeyCode::F5) && !self.menu.open || self.input.left_just_pressed && self.over_finish();
        if finish && self.end_trial() {
            self.sound.click();
            self.input.end_frame();
            return;
        }

        // Pause Menu handling
        if self.menu.open {
            self.menu.time += dt;
            if self.menu.front {
                self.frame_front(dt);
            }
            let before = self.menu.focus();
            let action = self.menu.update(&self.input, self.screen_w, self.screen_h);
            if self.menu.graphics.page.is_none() {
                self.menu.graphics.save();
            }
            if before != self.menu.focus() || action != MenuAction::None {
                self.sound.click();
            }
            match action {
                action if self.guards_changes(action) => {}
                MenuAction::ToggleEditor if self.editor.active => {
                    self.leave_editor();
                    self.menu.open = false;
                }
                MenuAction::ToggleEditor if self.menu.front => {
                    let slot = self.menu.free_slot;
                    self.leave_front();
                    self.open_made(slot);
                    self.enter_editor();
                    self.menu.open = false;
                }
                MenuAction::ToggleEditor => {
                    if self.end_trial() || self.enter_editor() {
                        self.menu.open = false;
                    } else {
                        self.menu.warning = if self.world.city.is_some() { "THE EDITOR DOES NOT WORK IN BIG CITY: ITS BLOCKS LOAD AS YOU MOVE" } else if self.world.open.is_some() { "HERE YOU BUILD DURING THE BATTLE: PRESS K" } else if self.world.map_id == MapId::Devonian { "DEVONIAN REEF IS BUILT IN CODE" } else { "SKIP THE CINEMATIC BEFORE EDITING" };
                    }
                }
                MenuAction::LaunchStudio => match studio_launch::spawn(&self.model_showcase.studio_dir) {
                    Ok(bin) => {
                        println!("[studio] launched {}", bin.display());
                        self.menu.warning = "";
                    }
                    Err(msg) => {
                        self.menu.warning = msg;
                    }
                },
                MenuAction::Restart if self.editor.active => self.leave_editor(),
                MenuAction::Resume => {
                    self.menu.open = false;
                }
                MenuAction::Restart => {
                    self.restart_mission();
                    self.menu.open = false;
                }
                MenuAction::ChangeMap(map) => {
                    self.switch_map(map);
                }
                MenuAction::PlayMade(slot) => {
                    self.leave_front();
                    self.open_made(slot);
                }
                MenuAction::EditMade(slot) => {
                    self.leave_front();
                    self.open_made(slot);
                    self.enter_editor();
                }
                MenuAction::CreateMade(slot, recipe) => {
                    self.leave_front();
                    self.create_made(slot, recipe);
                }
                MenuAction::Leave => self.open_front(),
                MenuAction::Exit => {
                    self.should_exit = true;
                }
                MenuAction::CycleAssist { forward } => self.cpu_assist = self.cpu_assist.cycle(forward),
                MenuAction::None => {}
            }
            self.input.end_frame();
            return;
        }

        // Inventory (also pauses it)
        if !self.shop.open && !self.editor.active && self.input.is_key_just_pressed(KeyCode::KeyI) {
            let was = self.bag.open;
            self.toggle_bag();
            if was || self.bag.open {
                self.input.end_frame();
                return;
            }
        }
        if self.bag.open {
            self.update_bag(raw_dt.clamp(0.0, 0.1));
            self.input.end_frame();
            return;
        }
        if self.npc_dialog_open() {
            self.update_npc_dialog();
            self.input.end_frame();
            return;
        }
        if self.choosing_floor() && !self.shop.open {
            self.choose_floor();
            self.input.end_frame();
            return;
        }
        self.update_quickslot(raw_dt.clamp(0.0, 0.1));

        // Shop Menu handling (pauses simulation while shopping)
        if self.shop.open {
            match self.shop.update(&self.input, self.screen_w, self.screen_h) {
                ShopAction::BuyOrEquipWeapon(w) => {
                    if self.player.inventory.active == w && self.player.inventory.is_owned(w) {
                        // In the hands already: more magazines for it
                        if self.player.gold >= shop::mags_cost(w) && self.player.inventory.stock(w, Inventory::SPARE_MAGS) > 0 {
                            self.player.gold -= shop::mags_cost(w);
                        }
                    } else if self.player.inventory.is_owned(w) {
                        self.player.equip_weapon(w);
                    } else {
                        let cost = w.stats().cost;
                        if self.player.gold >= cost && self.player.inventory.pack.spot_for(items::ItemKind::Weapon(w)).is_some() {
                            self.player.gold -= cost;
                            self.player.inventory.unlock_and_equip(w);
                            self.player.equip_weapon(w);
                        }
                    }
                }
                ShopAction::Hire(role) => {
                    if self.player.gold >= role.cost() {
                        self.player.gold -= role.cost();
                        self.allies.spawn_near(role, self.player.position, &self.world);
                    }
                }
                ShopAction::BuyDrone(kind) => {
                    if self.player.gold >= shop::drone_cost(kind) && self.drones.spawn(kind, self.player.world_pos()) {
                        self.player.gold -= shop::drone_cost(kind);
                    }
                }
                ShopAction::BuyXp => {
                    if self.player.gold >= XP_COST {
                        self.player.gold -= XP_COST;
                        self.player.add_reward(0, XP_AMOUNT);
                    }
                }
                ShopAction::BuyMedkit => {
                    if self.player.gold >= MEDKIT_COST && self.player.needs_care()
                    {
                        self.player.gold -= MEDKIT_COST;
                        self.player.treat(50.0, 1.0);
                        self.player.load *= infection::MEDKIT;
                    }
                }
                ShopAction::BuyGrenades => {
                    if self.player.gold >= shop::GRENADES_COST && self.player.inventory.add_grenades(3, Player::MAX_GRENADES) > 0 {
                        self.player.gold -= shop::GRENADES_COST;
                    }
                }
                ShopAction::BuyItem(kind, cost) => {
                    if self.player.gold >= cost && self.player.inventory.pack.add(items::Item::new(kind)) {
                        self.player.gold -= cost;
                        self.settle(loot::Side::Player);
                    }
                }
                ShopAction::SentryRounds(cost) => {
                    let pack = &mut self.player.inventory.pack;
                    let kind = items::ItemKind::Gadget(items::Gadget::Sentry);
                    let empty = (0..pack.items().len()).filter(|&k| pack.items()[k].kind == kind && pack.items()[k].count < kind.full()).min_by_key(|&k| pack.items()[k].count);
                    if let Some(k) = empty.filter(|_| self.player.gold >= cost) {
                        self.player.gold -= cost;
                        pack.item_mut(k).count = kind.full();
                    }
                }
                ShopAction::BuyGoggles(k) => {
                    let cost = gear::GOGGLES[k].2;
                    if self.player.gold >= cost && !self.gear.owned[k] {
                        self.player.gold -= cost;
                        (self.gear.owned[k], self.gear.on) = (true, gear::GOGGLES[k].0);
                    }
                }
                ShopAction::Barrage => {
                    let near = self.dday.nearest_target(self.player.position);
                    if let Some(at) = near.filter(|_| self.player.gold >= shop::BARRAGE_COST) {
                        self.player.gold -= shop::BARRAGE_COST;
                        self.dday.call_barrage(at);
                        self.shop.open = false;
                    }
                }
                ShopAction::Smoke => {
                    if self.player.gold >= shop::SMOKE_COST {
                        self.player.gold -= shop::SMOKE_COST;
                        let fwd = self.player.forward_xz();
                        self.dday.smoke_screen(self.player.position + fwd * 15.0, Vec2::new(fwd.y, -fwd.x));
                        self.shop.open = false;
                    }
                }
                ShopAction::Close => {
                    self.shop.open = false;
                }
                ShopAction::None => {}
            }
            self.input.end_frame();
            return;
        }

        if let Some(_made) = &mut self.world.made {
            self.workshop.civilian_time += f64::from(dt);
            #[cfg(feature = "local-water-optics")]
            _made.shores.advance(dt);
        }
        if self.editor.active {
            self.update_editor(dt);
            self.input.end_frame();
            return;
        }
        self.editor.tick(dt);

        if self.leo.active {
            self.step_leo(dt);
            self.input.end_frame();
            return;
        }

        // Operation Blackstorm opening (SPACE / ENTER skips)
        if self.storm.active {
            let skip = self.input.is_key_just_pressed(KeyCode::Space)
                || self.input.is_key_just_pressed(KeyCode::Enter)
                || std::mem::take(&mut self.pending_skip);
            self.elapsed += dt;
            if self.storm.update(dt, skip, self.player.position, &mut self.camera) {
                self.camera.target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
            }
            self.effects.update(dt);
            self.camera.update(dt);
            self.input.end_frame();
            return;
        }

        // Assault on the island (SPACE / ENTER skips)
        if self.assault.active {
            let skip = self.input.is_key_just_pressed(KeyCode::Space)
                || self.input.is_key_just_pressed(KeyCode::Enter)
                || std::mem::take(&mut self.pending_skip);
            self.elapsed += dt;
            let event = self.update_assault(dt, skip);
            if event == CinematicEvent::Finished {
                self.land_on_beach();
                self.camera.target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
            }
            self.effects.update(dt);
            self.camera.update(dt);
            self.input.end_frame();
            return;
        }

        // The first wave on OMAHA BEACH (SPACE / ENTER skips)
        if self.dday.active {
            let skip = self.input.is_key_just_pressed(KeyCode::Space)
                || self.input.is_key_just_pressed(KeyCode::Enter)
                || std::mem::take(&mut self.pending_skip);
            self.elapsed += dt;
            if skip {
                self.skip_first_wave();
            } else {
                self.update_dday(dt);
                self.update_hostiles(dt);
                self.update_barrage(dt);
            }
            if self.dday.t >= dday::END {
                self.dday.active = false;
                self.camera.cinematic = None;
                self.land_second_wave();
                self.camera.target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
                // Behind the platoon, toward the bluff
                (self.camera.yaw, self.camera.pitch, self.camera.distance) = (std::f32::consts::PI, 0.42, 11.0);
                self.zoom = 11.0;
                self.camera.fps_yaw = 0.0;
            } else {
                self.camera.far = self.far;
                self.camera.cinematic = Some(self.dday.shot());
            }
            self.effects.update(dt);
            self.camera.update(dt);
            self.input.end_frame();
            return;
        }

        // Dropship insertion cinematic (SPACE / ENTER skips)
        if self.chimera.landing.active {
            let skip = self.input.is_key_just_pressed(KeyCode::Space)
                || self.input.is_key_just_pressed(KeyCode::Enter)
                || std::mem::take(&mut self.pending_skip);
            self.elapsed += dt;
            self.update_landing(dt, skip);
            let leader = self.leader();
            self.allies.update(dt, leader, &self.world, &self.zombies, &mut self.nav, &mut self.ally_shots_buf);
            self.effects.update(dt);
            self.camera.update(dt);
            self.input.end_frame();
            return;
        }

        if self.siege.active {
            self.update_siege_opening(dt);
            return;
        }

        if self.in_vault_scene() {
            self.update_vault_scene(dt);
            return;
        }

        if self.cinematic.active || self.xeno_drop.active || self.arrival.active || self.insertion.active || self.touchdown.active {
            let skip = self.input.is_key_just_pressed(KeyCode::Space)
                || self.input.is_key_just_pressed(KeyCode::Enter)
                || std::mem::take(&mut self.pending_skip);
            self.elapsed += dt;
            let big = self.touchdown.active;
            let event = if big {
                self.touchdown.update(dt, skip, &mut self.camera, &mut self.effects, &mut self.ordnance)
            } else if self.xeno_drop.active {
                self.xeno_drop.update(dt, skip, &mut self.camera, &mut self.effects)
            } else if self.arrival.active {
                self.civilians.update(dt, &self.world, &mut self.nav, self.player.position);
                self.arrival.update(dt, skip, &mut self.camera, &mut self.effects)
            } else if self.insertion.active {
                self.insertion.update(dt, skip, &mut self.camera, &mut self.effects)
            } else {
                self.cinematic.update(dt, skip, &mut self.camera, &mut self.effects)
            };
            let by_air = Insertion::serves(self.world.map_id);
            match event {
                CinematicEvent::Deploy if big => self.disembark(),
                CinematicEvent::Deploy if by_air => self.deploy_from_helicopters(),
                CinematicEvent::Deploy => self.deploy_marines(),
                CinematicEvent::Finished => {
                    if self.allies.count() == 0 {
                        if big { self.disembark() } else if by_air { self.deploy_from_helicopters() } else { self.deploy_marines() }
                    }
                    for ally in &mut self.allies.allies {
                        ally.order_pos = None;
                    }
                    self.camera.target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
                }
                CinematicEvent::None => {}
            }
            if !self.world.fires.is_empty() {
                self.world.burn(dt, &mut self.ordnance);
                self.ordnance.update(dt);
            }
            let leader = self.leader();
            self.allies.update(dt, leader, &self.world, &self.zombies, &mut self.nav, &mut self.ally_shots_buf);
            self.effects.update(dt);
            self.camera.update(dt);
            self.input.end_frame();
            return;
        }

        self.watch_camera();
        self.update_gear();
        self.update_tactics();
        self.update_entry(dt);
        self.update_siege(dt);
        self.update_hollow(dt);
        self.update_vault(dt);
        if self.in_vault_scene() {
            self.input.end_frame();
            return;
        }

        // C: first person, over the shoulder, free third person
        if self.input.is_key_just_pressed(KeyCode::KeyC) {
            if self.allies.selected_count() > 0 || self.camera.is_command() && (self.player_selected || self.vehicles.selected().next().is_some()) {
                self.take_control(true);
            } else {
                self.change_view();
            }
        }

        // V enters and leaves the command view
        if self.input.is_key_just_pressed(KeyCode::KeyV) {
            self.toggle_command();
        }
        self.settle_view();
        // J: orders to the squad from this same view
        let pointing = self.update_pointing();

        self.insertion.update(dt, false, &mut self.camera, &mut self.effects);
        self.elapsed += dt;
        if self.map_id() == MapId::Leo {
            self.leo.t += dt;
        }
        self.muzzle_light_timer = (self.muzzle_light_timer - dt).max(0.0);

        self.update_building(dt);
        // Camera controls depending on active CameraMode
        if self.camera.is_fps() {
            let look = if self.input.raw_mouse_delta.length_squared() > 1e-6 {
                self.input.raw_mouse_delta
            } else {
                self.input.mouse_delta
            };
            if look.x.abs() > 1e-4 || look.y.abs() > 1e-4 {
                self.look(look.x, look.y);
            }
        } else {
            let mut dyaw = 0.0_f32;
            // In the command view Q and E turn the camera; on foot Q is the quick-select wheel.
            let driving = self.vehicles.driving.is_some() && !self.camera.is_command();
            for (k, (key, way)) in [(KeyCode::KeyQ, 1.0), (KeyCode::KeyE, -1.0)].into_iter().enumerate() {
                let down = self.input.is_key_down(key);
                self.turn_held[k] &= down;
                if down && !self.turn_held[k] && !driving && self.camera.is_command() {
                    dyaw += way * 2.1 * dt;
                }
            }
            let mut dpitch = 0.0_f32;
            let command = self.camera.is_command();
            if command {
                self.pan_command_view(dt);
                self.track_selected(dt);
            }
            // With soldiers selected the right button places them, and the middle one turns the view.
            if self.input.right_down && !self.places_soldiers() || command && self.input.middle_down {
                dyaw -= self.input.mouse_delta.x * 0.0065;
                dpitch -= self.input.mouse_delta.y * 0.0045;
            }
            if command {
                self.turn_command_view(dyaw, dpitch);
            } else {
                self.camera.yaw += dyaw;
                self.camera.pitch = (self.camera.pitch + dpitch).clamp(LOOK_UP, 1.35);
            }
            if self.input.scroll_delta.abs() > 1e-4 {
                self.turn_wheel();
            }
        }

        self.retain_command();
        // Restart prompt when dead
        if self.player.is_dead()
            && (self.input.is_key_just_pressed(KeyCode::KeyR)
                || self.input.is_key_just_pressed(KeyCode::Enter))
        {
            self.restart();
            self.input.end_frame();
            return;
        }

        self.update_wounded(dt);
        self.retain_command();

        // RTS squad control (selection + move orders). Suppresses firing while selecting.
        let watching = self.gear.camera.is_some();
        let rts_consumed_fire = !watching && self.update_rts(dt) || pointing;
        let saved_left = (self.input.left_down, self.input.left_just_pressed);
        if rts_consumed_fire || self.player.inventory.loadout.active_tool.is_some() {
            self.input.left_down = false;
            self.input.left_just_pressed = false;
        }

        if self.update_haul(dt, !rts_consumed_fire && !watching) {
            self.input.left_down = false;
            self.input.left_just_pressed = false;
        }
        self.step_fallen(dt);

        self.update_lab(dt);
        self.anim_lab.update(dt, &self.input);
        self.model_lab.update(dt, &self.input);
        if self.vehicles.driving.is_none() && self.input.is_key_just_pressed(KeyCode::Backslash) {
            let feet = self.player.world_pos();
            if let Some(i) = self.vehicles.wheels_near(feet) {
                let car = &mut self.vehicles.list[i];
                if car.saloon() {
                    car.faults.open ^= 1 << car.panel(feet);
                    self.sound.play(Sfx::StepMetal, car.pos);
                }
            }
        }
        self.use_kits(dt);
        tape::tick(dt);
        clip::tick(dt);
        self.run_effects_lab(dt);
        if self.model_showcase.update(dt, &self.input) {
            self.menu.time_of_day = self.menu.time_of_day.next();
        }
        if self.texture_lab.update(dt, &self.input) {
            self.menu.time_of_day = self.menu.time_of_day.next();
        }
        self.visit_buildings(dt);
        if !self.use_passage() && !self.update_wheels() {
            self.take_control(false);
        }
        self.update_stance();
        self.update_vehicles(dt);
        if self.jets.any() {
            let shift = self.input.is_key_down(KeyCode::ShiftLeft) || self.input.is_key_down(KeyCode::ShiftRight);
            if shift && self.input.is_key_just_pressed(KeyCode::KeyJ) {
                self.jets.toggle();
                self.sound.click();
            }
            self.jets.update(dt, &mut self.effects);
            self.player.position = self.assault.push_out(self.jets.push_out(self.player.position, self.player.radius), self.player.radius);
        }
        let was_dashing = self.player.dash_timer > 0.0;
        let was_airborne = self.player.airborne;
        let prev_walk_phase = self.player.walk_phase;
        let prev_walk_position = self.player.position;

        // Prevailing map wind drives smoke screens, fire plumes, and dust drift.
        let map_wind = match self.world.map_id {
            MapId::Antarctica | MapId::Desert | MapId::Blackstorm => Vec2::new(2.6, 0.9),
            MapId::Normandy => Vec2::new(2.1, -0.7),
            MapId::AlienHive | MapId::HiveWorld | MapId::Vault | MapId::Chimera => Vec2::ZERO,
            _ => Vec2::new(1.15, 0.45),
        };
        self.effects.wind = map_wind;
        self.ordnance.wind = map_wind;

        // Player update (movement, aiming, weapons, firing)
        let held = self.held();
        let drive = if let Some(d) = self.helpless_drive() { Some(d) } else if watching { Some(Drive::default()) } else if held.is_some() { held } else if self.camera.is_command() { Some(self.drive_player(dt)) } else { self.run_across(dt) };
        let aim = if self.camera.is_fps() || drive.is_some() { None } else { self.cursor_aim() };
        self.update_targeting();
        self.player.building = self.works.active;
        let previous_feet = self.player.world_pos();
        let shot = if self.vehicles.driving.is_some() || self.cabin.is_some() { None } else { self.player.update(dt, &self.input, &self.camera, &self.world, aim, drive) };
        self.input.left_down = saved_left.0;
        self.input.left_just_pressed = saved_left.1;
        self.bring_body();

        if !was_dashing && self.player.dash_timer > 0.0 {
            self.effects
                .spawn_dash_dust(self.player.position, self.player.dash_dir);
            self.sound.play(Sfx::Dash, self.player.world_pos());
        }

        if self.player.airborne != was_airborne {
            self.footfall();
        }
        // The idle animation also advances the walk phase, so require a real step.
        let step_a = (prev_walk_phase / std::f32::consts::PI).floor();
        let step_b = (self.player.walk_phase / std::f32::consts::PI).floor();
        if self.player.alive && self.player.aboard.is_none() && self.vehicles.driving.is_none() && self.cabin.is_none() {
            let feet = self.player.world_pos();
            if let Some(hit) = water_contact::entry(&self.world, previous_feet, feet) {
                let speed = (previous_feet.y - feet.y) / dt.max(0.001);
                if speed > 2.5 {
                    water_contact::impact(&mut self.ordnance, &mut self.effects, hit, (speed * 0.035).clamp(0.18, 0.85));
                } else {
                    self.ordnance.water_ring(hit, 0.48);
                }
            } else if step_a != step_b && self.player.position.distance_squared(prev_walk_position) > (0.35 * dt).powi(2) {
                water_contact::stroke(&self.world, &mut self.ordnance, feet);
            }
        }
        if step_b != step_a
            && self.player.position.distance_squared(prev_walk_position) > (0.35 * dt).powi(2)
            && !self.player.airborne
            && self.vehicles.driving.is_none()
            && self.cabin.is_none()
            && self.world.soft_ground(self.player.position)
        {
            let snow = matches!(self.world.map_id, MapId::Antarctica | MapId::SnowTown);
            let right_foot = (step_b as i32) & 1 != 0;
            self.effects.spawn_footprint(self.player.world_pos(), self.player.yaw, right_foot, snow);
            if self.player.is_sprinting {
                self.effects.spawn_step_dust(self.player.world_pos(), self.player.velocity);
            }
        }
        let (swim_bubble, swim_ripple) = self.player.take_swim_fx();
        if let Some(at) = swim_bubble {
            self.ordnance.mist(at, Vec3::new(0.0, 1.4, 0.0), 0.14, 1.2);
        }
        if let Some(at) = swim_ripple {
            self.ordnance.water_ring(at, 0.42);
        }

        // Resolve player shot (Flamethrower cone OR ballistic raycast)
        if let Some(shot) = shot {
            let weapon = self.player.inventory.active;
            self.muzzle_light_timer = weapon.muzzle_profile().light_life;
            self.camera.add_shake(shot.shake, 0.07);
            if self.camera.is_fps() {
                // The engine stops the kick short of the sky; here the view goes on up to it.
                let pitch = std::mem::take(&mut self.camera.fps_pitch);
                self.camera.kick(shot.kick.x, shot.kick.y);
                self.camera.fps_pitch = (self.camera.fps_pitch + pitch).min(FPS_LOOK_UP);
            }
            if weapon.fires_bullets() && weapon != WeaponKind::Revolver {
                let right = if self.camera.is_fps() {
                    self.camera.fps_right().normalize_or(Vec3::X)
                } else {
                    shot.dir.cross(Vec3::Y).normalize_or(Vec3::X)
                };
                self.effects.spawn_shell_casing(shot.muzzle - shot.dir * 0.25 + right * 0.06, right);
            }
            self.sound.gunshot(weapon, shot.muzzle);
            self.shot_noise(weapon, shot.muzzle);
            self.crowd.alarm(Vec2::new(shot.muzzle.x, shot.muzzle.z), SHOT_ALARM);

            if let Some(round) = shot.round {
                // From the hip it drops where the cursor points; in first person it follows the view.
                let vel = match aim.or(drive.and_then(|d| d.aim)) {
                    Some(at) if round == Round::Shell => round.lob(shot.muzzle, at),
                    _ => shot.dir * round.speed(),
                };
                self.effects.spawn_weapon_muzzle(shot.muzzle, shot.dir, weapon);
                self.munitions.launch(round, shot.muzzle, vel);
            } else if shot.is_flame {
                self.flame(shot.muzzle, shot.dir, shot.range, shot.damage);
            } else if weapon.is_melta() {
                self.fire_melta(shot.muzzle, shot.origin, shot.dir, shot.range, shot.damage);
            } else {
                self.effects.spawn_weapon_muzzle(shot.muzzle, shot.dir, weapon);
                let side = shot.dir.cross(Vec3::Y).normalize_or(Vec3::X);
                let up = side.cross(shot.dir);
                let (mut best, mut heavy): (Option<(bool, bool)>, bool) = (None, false);
                for k in 0..shot.pellets {
                    let mut dir = shot.dir;
                    if k > 0 {
                        let off = || rand::Rng::gen_range(&mut crate::game::dice::dice(), -1.0..1.0f32) * shot.spread;
                        dir = (dir + side * off() + up * off()).normalize();
                    }
                    if let Some(hit) = self.fire_bullet(shot.muzzle, shot.origin, dir, shot.range, shot.damage, Some(weapon), false) {
                        let (killed, head) = best.unwrap_or_default();
                        best = Some((killed || hit.killed, head || hit.zone == Zone::Head));
                        heavy |= hit.killed && hit.kind.is_heavy();
                    }
                }
                if let Some((killed, head)) = best {
                    self.effects.trigger_hit_marker(killed, head);
                    if killed {
                        self.camera.add_shake(if heavy { 0.42 } else { 0.16 }, 0.14);
                    }
                }
            }
        } else if self.camera.is_fps() && (!self.input.left_down || self.player.fire_mode == weapons::FireMode::Semi) && self.player.recoil_recover_pitch > 1e-4 {
            // Elastic vertical recoil recovery when the trigger is released in FPS.
            let step = (self.player.recoil_recover_pitch * dt * 6.5).min(self.player.recoil_recover_pitch);
            self.player.recoil_recover_pitch -= step;
            self.camera.fps_pitch = (self.camera.fps_pitch - step).max(-1.45);
        }
        self.update_close_combat(aim);

        // Allied squad AI & gunfire
        self.allies.squad.grenade = self.munitions.danger(self.player.position);
        let leader = self.leader();
        let healed = self.allies.update(dt, leader, &self.world, &self.zombies, &mut self.nav, &mut self.ally_shots_buf);
        if self.world.has_water_contacts() {
            let step = (self.elapsed * 3.0) as usize;
            if step != ((self.elapsed - dt).max(0.0) * 3.0) as usize {
                for ally in self.allies.allies.iter().skip(step % 3).step_by(3) {
                    if ally.is_up() && ally.seat.is_none() && (ally.gait > 0.1 || ally.stance.is_swimming()) {
                        let feet = ally.feet();
                        if ally.stance == player::Stance::SwimDive {
                            self.ordnance.mist(feet + Vec3::Y * 1.45, Vec3::new(0.0, 1.4, 0.0), 0.12, 1.1);
                        } else {
                            water_contact::stroke(&self.world, &mut self.ordnance, feet);
                        }
                    }
                }
            }
        }
        if self.player.alive {
            self.player.hp = (self.player.hp + healed).min(self.player.max_hp);
            if healed > 0.0 {
                self.player.load = infection::cared(self.player.load, dt);
                self.player.treat(0.0, dt * 0.16);
            }
        } else {
            self.tend_player(healed);
        }
        self.update_medevac(dt);
        for i in 0..self.allies.strikes.len() {
            let (from, dir) = self.allies.strikes[i];
            self.strike(from, dir, MELEE_REACH, ALLY_MELEE_DAMAGE);
        }
        for i in 0..self.allies.throws.len() {
            let (from, to) = self.allies.throws[i];
            self.munitions.launch(Round::Hand, from, Round::Hand.lob(from, to));
            self.sound.swing(from);
        }
        for i in 0..self.allies.smoke_requests.len() {
            let at = self.allies.smoke_requests[i];
            self.munitions.smoke(at);
            self.sound.play(Sfx::Click, at);
        }
        self.allies.smoke_requests.clear();
        self.munitions.update(dt, &self.world, &self.zombies, &mut self.ordnance, &mut self.effects);
        self.flash = self.flash.map(|(at, k)| (at, k - dt * 5.0)).filter(|f| f.1 > 0.0);
        for i in 0..self.munitions.blasts.len() {
            let b = self.munitions.blasts[i];
            match b.round {
                Round::Smoke => {
                    self.munitions.smoke(b.pos);
                    self.sound.play(Sfx::Click, b.pos);
                    continue;
                }
                Round::Stun => {
                    self.stun(b.pos);
                    continue;
                }
                _ => {}
            }
            let (radius, damage, fireball) = b.round.blast();
            if b.round == Round::Flash {
                self.bang(b.pos, radius);
                continue;
            }
            if b.foe {
                self.rouse_parked(b.pos, radius);
                self.vehicles.blast(b.pos, radius, damage);
                // Who it hurts is seen to with the rest of the hits of the enemy.
                self.ordnance.burst(b.pos, fireball);
                self.ruins.blast(b.pos, radius, damage);
                self.topple_blast(b.pos, radius, damage);
                self.effects.spawn_explosion(b.pos);
                self.stamp_radar_ping(Vec2::new(b.pos.x, b.pos.z));
                self.sound.play(Sfx::Boom, b.pos);
                self.noise(b.pos, senses::EXPLOSION);
                let near = 1.0 - (b.pos.distance(self.player.world_pos()) / 25.0).min(1.0);
                self.camera.add_shake(0.5 * near, 0.25);
                continue;
            }
            if b.round == Round::Plasma {
                self.burn(b.pos, radius, damage * self.player.damage_multiplier());
                continue;
            }
            self.ordnance.burst(b.pos, fireball);
            self.detonate(b.pos, radius, damage);
            self.hurt_friends(b.pos, radius, damage, OWN_BLAST);
        }
        // Unseen they hold their fire, like the squad.
        let quiet = self.tactics.stealth && !self.zombies.alarmed;
        self.drones.update(dt, self.player.world_pos(), self.player.yaw, quiet, &self.zombies, &self.world, &mut self.nav, &mut self.ally_shots_buf, &mut self.effects);
        self.assault.support(dt, &self.zombies, &self.world, &mut self.ally_shots_buf);
        self.update_outpost(dt);
        self.fire_turrets(dt);
        self.update_gadgets(dt);
        let focus = if self.camera.is_command() { self.camera.target } else { self.player.world_pos() };
        let on_foot = if self.player.aboard.is_none() { self.player.position } else { Vec2::INFINITY };
        let heard = self.crowd.heard.take();
        self.garrison.update(dt, on_foot, Vec2::new(focus.x, focus.z), heard, &self.zombies, &self.world, &mut self.ally_shots_buf);
        if self.beach.is_near(Vec2::new(focus.x, focus.z)) {
            let beach = &mut self.beach;
            self.zombies.for_each_alive(|p, _| beach.alarm(p, 13.0));
            beach.update(dt, on_foot, Vec2::new(focus.x, focus.z), heard, self.menu.time_of_day == TimeOfDay::Night, &self.world);
        }
        for i in 0..self.drones.launched.len() {
            self.sound.play(Sfx::Missile, self.drones.launched[i]);
        }
        for i in 0..self.drones.blasts.len() {
            self.explode(self.drones.blasts[i]);
        }
        for i in 0..self.ally_shots_buf.len() {
            let s = self.ally_shots_buf[i];
            self.sound.gunshot(s.weapon, s.muzzle);
            self.shot_noise(s.weapon, s.muzzle);
            self.crowd.alarm(Vec2::new(s.muzzle.x, s.muzzle.z), SHOT_ALARM);
            self.fire_bullet(s.muzzle, s.muzzle, s.dir, s.range, s.damage, Some(s.weapon), true);
        }

        if self.world.map_id == MapId::Refinery {
            self.update_outbreak(dt);
        }
        if self.world.map_id == MapId::Chimera {
            self.update_chimera(dt);
        } else if !self.zombies.signs.is_empty() {
            // Render generalized subsurface burrow telegraphs (Furrow / Burst) on all maps.
            for k in 0..self.zombies.signs.len() {
                match self.zombies.signs[k] {
                    crate::game::zombie::Sign::Furrow(at) => {
                        self.effects.spawn_dirt(at);
                        self.ordnance.smoke(at + Vec3::Y * 0.2, Vec3::Y * 0.7, 0.7, 0.9, 0.30);
                    }
                    crate::game::zombie::Sign::Burst(at) => {
                        for _ in 0..4 {
                            self.effects.spawn_dirt(at);
                        }
                        self.ordnance.smoke(at + Vec3::Y * 0.6, Vec3::Y * 2.0, 2.0, 1.5, 0.28);
                        self.sound.play(Sfx::Boom, at);
                        let near = 1.0 - at.distance(self.player.world_pos()) / 28.0;
                        self.camera.add_shake(0.45 * near.max(0.0), 0.30);
                    }
                    crate::game::zombie::Sign::Duct(at) => {
                        self.effects.spawn_sparks(at + Vec3::Y * 0.5, Vec2::X, 8);
                        self.ordnance.smoke(at + Vec3::Y * 0.5, Vec3::Y * 1.6, 1.4, 1.2, 0.28);
                        self.sound.play(Sfx::Dash, at);
                    }
                    _ => {}
                }
            }
        }

        if let Some((at, shriek)) = self.zombies.pack_hiss.take() {
            self.sound.play(if shriek { Sfx::XenoAttack } else { Sfx::XenoIdle }, at);
        }
        // Launch pressurized Xenomorph Spitter liquid venom/acid globs (pure glowing acid, NO barrels/rubble!).
        for k in 0..self.zombies.acid_spits.len() {
            let (from, to) = self.zombies.acid_spits[k];
            let delta = to - from;
            let horiz = Vec2::new(delta.x, delta.z);
            let dist = horiz.length().max(1.0);
            let flight_t = (dist / 19.0).clamp(0.28, 1.35);
            let vel = Vec3::new(
                delta.x / flight_t,
                delta.y / flight_t + 0.5 * 14.0 * flight_t,
                delta.z / flight_t,
            );
            if self.acid_globs.len() < 24 {
                self.acid_globs.push(AcidGlob { pos: from, vel, life: 2.2 });
            }
            self.effects.spawn_blood_kind(from, horiz.normalize_or(Vec2::Y), false, false, effects::BloodKind::AlienAcid);
            self.sound.play(Sfx::XenoAttack, from);
        }
        // Launch heavy spinning rubble/boulders hurled by Brutes and Tyrants!
        for k in 0..self.zombies.rock_throws.len() {
            let (from, to) = self.zombies.rock_throws[k];
            let delta = to - from;
            let horiz = Vec2::new(delta.x, delta.z);
            let dist = horiz.length().max(1.0);
            let flight_t = (dist / 15.5).clamp(0.40, 1.65);
            let vel = Vec3::new(
                delta.x / flight_t,
                delta.y / flight_t + 0.5 * 14.0 * flight_t,
                delta.z / flight_t,
            );
            if self.thrown_rocks.len() < 12 {
                self.thrown_rocks.push(ThrownRock { pos: from, vel, spin: 0.0, life: 2.5 });
            }
            self.sound.play(Sfx::Boom, from);
        }
        self.step_acid_and_rocks(dt);
        self.update_hazards(dt);
        self.update_ground(dt);
        self.update_dday(dt);
        self.show_torn();
        self.zombies.bleed_trails(dt, &mut self.effects, &mut self.gore);
        self.gore.update(dt, &self.world, &mut self.effects);
        self.update_hostiles(dt);
        self.update_loot(dt);
        self.check_npc_interact();
        self.update_engineering(dt);
        if self.world.map_id == MapId::StationTest
            && self.input.is_key_just_pressed(KeyCode::KeyO)
            && !self.menu.open
            && !self.shop.open
            && !self.bag.open
        {
            self.zombies.hold = false;
            self.zombies.to_spawn = self.zombies.to_spawn.max(12);
            self.engineer.say("TEST WAVE INCOMING!");
        }

        // Wave-clear bonus
        if self.zombies.wave > self.last_wave {
            self.last_wave = self.zombies.wave;
            self.player.add_reward(100, 50);
            self.player.inventory.add_grenades(1, Player::MAX_GRENADES);
            self.player.inventory.add_special(Player::MAX_SPECIAL);
            self.player.inventory.resupply(2);
            self.allies.restock();
        }
        self.storm.on_wave(self.zombies.wave);
        if let Some(made) = &self.world.made {
            self.storm.configure_storm(
                made.plan.dial(custom::dials::Dial::StormSize),
                made.plan.dial(custom::dials::Dial::CloudLightning),
            );
        }
        self.storm.update(dt, false, self.player.position, &mut self.camera);
        if let Some(atten) = self.storm.poll_thunder(dt) {
            if atten > 0.05 {
                self.sound.play(sound::bank::Sfx::Thunder, self.storm.last_strike());
            }
        }

        if self.world.map_id == MapId::Antarctica && dt > 0.0 {
            self.effects.blow_snow(if self.camera.is_command() { self.camera.target } else { self.player.world_pos() });
        }

        self.update_rules(dt);
        self.update_weather(dt);
        self.update_assault(dt, false);
        // Particles & tracers physics
        self.effects.update(dt);

        // Sync camera position
        let follow_pos = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
        // Looking up, the view turns around a point over the head.
        let up = ((LOW_VIEW - self.camera.pitch) / 0.6).clamp(0.0, 1.0);
        let lift = 1.3 * up;
        if self.camera.is_command() {
            self.place_command_view(dt);
        } else if let Some(v) = self.vehicles.driving {
            self.follow_vehicle(v, dt);
        } else {
            self.camera.follow_target(follow_pos + Vec3::Y * lift, dt);
            self.rein_camera(up, dt);
        }
        self.place_eye(dt);
        self.keep_view_on_deck();
        self.camera.far = self.far + self.haze_push();
        self.camera.sights = self.player.sights;
        self.camera.sight_fov = if self.map_id() == MapId::Leo && self.player.inventory.active.is_scoped() { leo::fov(self.player.zoom) } else { self.aiming_fov() };
        self.camera.update(dt);
        self.place_body_camera();
        if let Some(held) = self.build_hold.take() {
            self.input.left_down = held;
        }

        self.input.end_frame();
    }

    /// One lick of a flamethrower.
    fn flame(&mut self, muzzle: Vec3, dir: Vec3, range: f32, damage: f32) {
        self.effects.spawn_flame_jet(muzzle, dir);
        let reach = self.world.trace(muzzle, dir, range).map_or(range, |(t,_)| t + 0.8);
        let end = muzzle + dir * reach;
        self.nav.tactical.stamp_fire(Vec2::new(muzzle.x, muzzle.z), Vec2::new(end.x, end.z), 55);
        self.zombies.suppress_near(muzzle, end, 0.22);
        for item in &mut self.world.loose {
            let offset = item.middle() - muzzle;
            let along = offset.dot(dir);
            if along > 0.0 && along <= reach && (offset - dir * along).length() < item.reach() + 0.3 {
                item.burning = 5.0;
            }
        }
        for k in 1..=4 {
            let p = muzzle + dir * range * 0.25 * k as f32;
            if self.world.in_sight(muzzle, p) {
                self.hazards.torch(Vec2::new(p.x, p.z), 0.7, &self.world);
                if k == 3 {
                    let gy = terrain_height(p.x, p.z);
                    if (p.y - gy).abs() < 2.2 {
                        self.ordnance.lick(Vec3::new(p.x, gy + 0.15, p.z), 0.65);
                    }
                }
            }
        }
        // Some two seconds of flames on a car, and heats wooden buildings along the jet
        self.scorch_vehicles(muzzle, dir, reach.min(range), 0.03);
        if let Some(town) = &mut self.world.town {
            town.heat_fire(end, 2.2, 0.18);
        }
        self.burn_growths(muzzle, dir, range, damage);
        let dir_xz = Vec2::new(dir.x, dir.z).normalize_or(Vec2::Y);
        let start = Vec2::new(muzzle.x, muzzle.z);
        self.zombies.damage_in_cone(start, self.player.world_pos().y, dir_xz, range, 0.82, damage, &mut self.flame_hits_buf);
        let mut any_kill = false;
        for i in 0..self.flame_hits_buf.len() {
            let hit = self.flame_hits_buf[i];
            let bkind = effects::BloodKind::of_hostile(hit.kind, hit.xeno);
            self.effects.spawn_hit_kind(hit.pos, dir_xz, hit.killed, false, bkind);
            if hit.killed {
                self.project_splatter(hit.pos, dir, true, bkind);
                any_kill = true;
                let (g, xp) = Self::kill_reward(hit.kind);
                self.player.add_reward(g, xp);
            }
            self.sound.hit(hit.pos, hit.kind, hit.killed, self.world.map_id, true);
        }
        if !self.flame_hits_buf.is_empty() {
            self.effects.trigger_hit_marker(any_kill, false);
        }
    }

    /// Fires the W40k-inspired Melta Gun: piercing superheated thermal fusion beam with 2x Melta Range
    /// damage within half range (<= 9 m), igniting ground & vaporizing targets in a molten slag burst.
    fn fire_melta(&mut self, muzzle: Vec3, origin: Vec3, dir: Vec3, range: f32, damage: f32) {
        self.effects.spawn_weapon_muzzle(muzzle, dir, WeaponKind::MeltaGun);
        let dir = dir.normalize_or(Vec3::Z);
        let dir_xz = Vec2::new(dir.x, dir.z).normalize_or(Vec2::Y);

        let stop = self.world.trace(origin, dir, range);
        let near = stop.map_or(range, |s| s.0);
        let stop = self.world.trace_low(origin, dir, near).map(|t| (t, Surface::Wall)).or(stop);
        let near = stop.map_or(range, |s| s.0);
        let stop = self.vehicles.trace(origin, dir, near).map(|(_, t)| (t, Surface::Metal)).or(stop);
        let near = stop.map_or(range, |s| s.0);
        let stop = self.world.trace_traffic(origin, dir, near).map(|t| (t, Surface::Metal)).or(stop);
        let reach = stop.map_or(range, |(t, _)| t);
        let end = origin + dir * reach;
        self.nav.tactical.stamp_fire(Vec2::new(muzzle.x, muzzle.z), Vec2::new(end.x, end.z), 95);
        self.zombies.suppress_near(muzzle, end, 0.45);

        // Torch ground and ignite pools along the beam
        for k in 1..=4 {
            let p = muzzle.lerp(end, k as f32 * 0.25);
            self.hazards.torch(Vec2::new(p.x, p.z), 1.2, &self.world);
            self.warm_vehicles(p, 0.6, 0.35);
            if let Some(town) = &mut self.world.town {
                town.heat_fire(p, 1.8, 0.45);
            }
            let gy = terrain_height(p.x, p.z);
            if (p.y - gy).abs() < 2.4 {
                self.ordnance.lick(Vec3::new(p.x, gy + 0.15, p.z), 0.95);
            }
        }
        self.burn_growths(muzzle, dir, reach, damage * 2.0);
        self.kits.shoot(origin, dir, reach, |c| shatter(&mut self.effects, &mut self.sound, c));
        let _ = self.hazards.pierce(end, damage * 2.0, &self.world);

        let half_range = range * 0.5;
        let melta_range = self.zombies.melta_beam(origin, dir, reach, half_range, damage, &mut self.flame_hits_buf);
        self.effects.spawn_melta_beam(muzzle, end, dir, melta_range || reach <= half_range);
        self.sound.play(impact_sfx(self.world.impact_material(end)), end);

        let mut any_kill = false;
        let mut heavy = false;
        for i in 0..self.flame_hits_buf.len() {
            let hit = self.flame_hits_buf[i];
            let bkind = effects::BloodKind::of_hostile(hit.kind, hit.xeno);
            self.effects.spawn_hit_kind(hit.pos, dir_xz, hit.killed, false, bkind);
            self.project_splatter(hit.pos, dir, hit.killed, bkind);
            if hit.killed {
                self.effects.spawn_gore_burst(hit.pos, origin, 1.25, bkind);
                any_kill = true;
                heavy |= hit.kind.is_heavy();
                let (g, xp) = Self::kill_reward(hit.kind);
                self.player.add_reward(g, xp);
            }
            self.sound.hit(hit.pos, hit.kind, hit.killed, self.world.map_id, true);
        }
        if !self.flame_hits_buf.is_empty() {
            self.effects.trigger_hit_marker(any_kill, false);
            if any_kill {
                self.camera.add_shake(if heavy { 0.55 } else { 0.28 }, 0.20);
            }
        }
    }

    /// Hostile AI, crowd separation, obstacle collisions, and the damage they do.
    fn update_hostiles(&mut self, dt: f32) {
        self.zombies.haze.clear();
        self.dday.haze(&mut self.zombies.haze);
        self.munitions.haze(&mut self.zombies.haze);
        self.list_prey();
        self.guide_hostiles(dt);
        // Battlefield corpse persistence scales with the automatic RAM budget (even on TOASTER/LOW).
        self.zombies.keep = self.menu.graphics.memory_budget().corpse_cap(self.menu.graphics.mode() == GraphicsMode::Toaster);
        self.zombies.update(dt, self.player.position, &self.prey, &self.world, &mut self.nav, &mut self.bites);
        // Sync active predator pins onto allies and the player.
        self.update_grips(dt);
        self.cocoons.update(dt, self.player.position, &mut self.allies, &mut self.zombies, &self.world);
        self.feel_blasts();
        for i in 0..self.zombies.throws.len() {
            let (from, to) = self.zombies.throws[i];
            self.munitions.launch_foe(Round::Hand, from, Round::Hand.lob(from, to));
            self.sound.swing(from);
        }
        for i in 0..self.zombies.shots.len() {
            let s = self.zombies.shots[i];
            self.effects.spawn_enemy_tracer(s.muzzle, s.end);
            self.limp.bullet(s.end, (s.end - s.muzzle).normalize_or(Vec3::Z), 26.0);
            self.hazards.pierce(s.end, 9.0, &self.world);
            self.effects.spawn_weapon_muzzle(s.muzzle, (s.end - s.muzzle).normalize_or(Vec3::Z), s.arm);
            self.sound.gunshot(s.arm, s.muzzle);
            self.stamp_radar_ping(Vec2::new(s.muzzle.x, s.muzzle.z));
            self.crowd.alarm(Vec2::new(s.muzzle.x, s.muzzle.z), SHOT_ALARM);
        }
        self.radar_pings.retain_mut(|p| {
            p.1 += dt;
            p.1 < 1.35
        });
        self.feel_fire(dt);
        self.take_bites();
        self.run_drill(dt);
        self.update_infection(dt);
    }

    /// What the hostiles did this frame, on whoever they did it.
    fn take_bites(&mut self) {
        let suited = self.player.hull > 0.0;
        let armor = if suited { 0.99 } else { self.vehicles.driving.map_or(1.0, |v| self.vehicles.list[v].kind.armor()) };
        let (mut dmg_taken, mut legs_taken) = (0.0, 0.0);
        let armed = !self.zombies.shots.is_empty();
        for i in 0..self.bites.len() {
            let bite = self.bites[i];
            if !armed && !(self.god_mode && self.victims[bite.prey] == Victim::Player) {
                self.feel_blow(self.victims[bite.prey], bite.damage);
            }
            let low = rand::Rng::gen_bool(&mut crate::game::dice::dice(), if armed { LEG_SHOTS } else { LEG_BITES });
            let sick = bite.infected && self.menu.threat.infection;
            match self.victims[bite.prey] {
                Victim::Sentry(k) => {
                    self.gadgets.hurt(k, bite.damage);
                    let p = self.prey[bite.prey].pos;
                    let at = Vec3::new(p.x, terrain_height(p.x, p.y) + 0.8, p.y);
                    self.effects.spawn_sparks(at, Vec2::Y, 5);
                    self.sound.play(Sfx::HitMetal, at);
                }
                Victim::Hull => self.sound.play(Sfx::HitMetal, Vec3::new(self.prey[bite.prey].pos.x, 1.4, self.prey[bite.prey].pos.y)),
                Victim::Trooper(k) => {
                    let p = self.dday.place(k);
                    let at = Vec3::new(p.x, terrain_height(p.x, p.y) + 1.1, p.y);
                    let fell = self.dday.hurt(k, bite.damage);
                    self.effects.spawn_human_blood(at, Vec2::NEG_Y, fell);
                    if fell {
                        self.sound.play(Sfx::Hurt, at);
                    }
                }
                Victim::Player => {
                    *(if low { &mut legs_taken } else { &mut dmg_taken }) += bite.damage * armor;
                    if armor < 1.0 {
                        self.sound.play(Sfx::HitMetal, self.player.world_pos() + Vec3::Y * 1.4);
                    } else if sick && !self.god_mode {
                        self.player.load = infection::bitten(self.player.load, bite.damage);
                    }
                }
                Victim::Civilian(k) => {
                    let p = self.civilians.list[k].pos;
                    let at = Vec3::new(p.x, terrain_height(p.x, p.y) + 1.1, p.y);
                    let died = self.civilians.hurt(k, bite.damage);
                    // On CHIMERA the organism takes every body.
                    if died && sick && self.world.map_id != MapId::Chimera {
                        self.infection.claim(p, Body::Civilian);
                    }
                    self.effects.spawn_human_blood(at, Vec2::Y, died);
                    if died {
                        self.sound.play(Sfx::Hurt, at);
                    }
                }
                Victim::Hand(k) => {
                    let (p, droid) = (self.crew.list[k].pos, self.crew.list[k].job == crew::Job::Android);
                    let at = Vec3::new(p.x, terrain_height(p.x, p.y) + 1.1, p.y);
                    let died = self.crew.hurt(k, bite.damage);
                    if died && sick && !droid {
                        self.infection.claim(p, Body::Hand);
                    }
                    if droid {
                        self.effects.spawn_sparks(at, Vec2::Y, 6);
                    } else {
                        self.effects.spawn_human_blood(at, Vec2::Y, died);
                    }
                    if died {
                        self.sound.play(if droid { Sfx::HitMetal } else { Sfx::Hurt }, at);
                    }
                }
                Victim::Passerby(k) => {
                    let p = self.crowd.list[k].pos;
                    let at = Vec3::new(p.x, terrain_height(p.x, p.y) + 1.1, p.y);
                    let died = self.crowd.hurt(k, bite.damage);
                    if died && sick {
                        self.infection.claim(p, Body::Passerby);
                    }
                    self.effects.spawn_human_blood(at, Vec2::Y, died);
                    if died {
                        self.sound.play(Sfx::Hurt, at);
                    }
                }
                Victim::Garrison(k) => {
                    let p = self.garrison.list[k].pos;
                    let at = Vec3::new(p.x, terrain_height(p.x, p.y) + 1.1, p.y);
                    let died = self.garrison.hurt(k, bite.damage);
                    if died && sick {
                        self.infection.claim(p, Body::Trooper);
                    }
                    self.effects.spawn_human_blood(at, Vec2::Y, died);
                    if died {
                        self.sound.play(Sfx::Hurt, at);
                    }
                }
                Victim::Bather(k) => {
                    let p = self.beach.list[k].pos;
                    let at = Vec3::new(p.x, terrain_height(p.x, p.y) + 1.1, p.y);
                    let died = self.beach.hurt(k, bite.damage);
                    if died && sick {
                        self.infection.claim(p, Body::Bather);
                    }
                    self.effects.spawn_human_blood(at, Vec2::Y, died);
                    if died {
                        self.sound.play(Sfx::Hurt, at);
                    }
                }
                Victim::Ally(k) => {
                    let ally = &self.allies.allies[k];
                    let (at, back) = (ally.feet() + Vec3::Y * 1.1, -ally.forward_xz());
                    if ally.is_up() {
                        if sick {
                            self.allies.allies[k].load = infection::bitten(self.allies.allies[k].load, bite.damage);
                        }
                        let fell = if low {
                            self.allies.hurt_legs(k, bite.damage);
                            false
                        } else {
                            self.allies.hurt(k, bite.damage)
                        };
                        self.effects.spawn_human_blood(at, back, fell);
                        if fell {
                            self.sound.play(Sfx::Hurt, at);
                        }
                    }
                }
            }
        }
        if dmg_taken + legs_taken > 0.0 && !self.god_mode {
            if legs_taken > 0.0 {
                self.player.hurt_legs(legs_taken);
            }
            let died = dmg_taken > 0.0 && self.player.take_damage(dmg_taken);
            let dmg_taken = dmg_taken + legs_taken;
            let strength = (dmg_taken / 28.0).clamp(0.28, 0.95);
            let src = self
                .zombies
                .shots
                .last()
                .map(|s| Vec2::new(s.muzzle.x, s.muzzle.z))
                .or_else(|| self.zombies.find_nearest_alive(self.player.position, 45.0).map(|i| self.zombies.position(i)));
            if let Some(at) = src {
                self.effects.trigger_damage_from(strength, at - self.player.position);
            } else {
                self.effects.trigger_damage(strength);
            }
            if suited {
                // The hull screams, not the pilot.
                self.camera.add_shake(0.24, 0.18);
                let fwd = self.player.forward_xz();
                self.effects.spawn_sparks(self.player.eye_world_pos() + Vec3::new(fwd.x, -0.5, fwd.y) * 0.9, fwd, 6);
                return;
            }
            self.sound.play(Sfx::Hurt, self.player.eye_world_pos());
            self.camera.add_shake(if died { 0.85 } else { 0.34 }, 0.22);
            let p_world = self.player.world_pos() + Vec3::new(0.0, 1.0, 0.0);
            self.effects
                .spawn_human_blood(p_world, -self.player.forward_xz(), died);
        }
    }

    fn stamp_radar_ping(&mut self, world_xz: Vec2) {
        if self.radar_pings.iter().any(|&(p, age)| age < 0.25 && p.distance_squared(world_xz) < 6.25) {
            return;
        }
        if self.radar_pings.len() >= 16 {
            self.radar_pings.remove(0);
        }
        self.radar_pings.push((world_xz, 0.0));
    }

    fn collect_contacts(&mut self) {
        let at = self.player.position;
        self.contacts.clear();
        self.friends.clear();
        self.alert_friends.clear();
        self.radar_pings_rel.clear();
        self.zombies.for_each_alive(|p, moving| self.contacts.push((p - at, moving)));
        for a in &self.allies.allies {
            let up = a.is_up();
            if up {
                self.friends.push(a.pos - at);
            }
            let critical = !up || a.harm.status.burning();
            if critical || a.brain.pressure > 0.55 {
                self.alert_friends.push((a.pos - at, critical));
            }
        }
        self.friends.extend(self.crew.list.iter().filter(|h| h.alive() && h.pos.distance_squared(at) < 6400.0).map(|h| h.pos - at));
        self.friends.extend(self.civilians.list.iter().filter(|c| c.exposed()).map(|c| c.pos - at));
        self.friends.extend(self.drones.positions().map(|p| Vec2::new(p.x, p.z) - at));
        for &(pos, age) in &self.radar_pings {
            self.radar_pings_rel.push((pos - at, (age / 1.35).clamp(0.0, 1.0)));
        }
    }

    /// Draws a frame from where the camera is. `Game::render` calls it.
    fn draw(&mut self, renderer: &mut Renderer) -> RenderStats {
        enter(Phase::Submit);
        if !self.editor.bounds.is_empty() && (self.bag.open || self.shop.open) && !self.menu.open {
            return self.studio(renderer);
        }
        if self.limp.frames.learn(renderer) {
            self.lab.dress(&self.limp.frames);
        }
        // Shadows and light follow what the opening shows, far from the player.
        let target = if let Some((_, look)) = self.camera.cinematic.filter(|_| self.world.map_id == MapId::Devonian || self.amoeba.active || self.leo.optic() || self.arrival.active || self.xeno_drop.active || self.assault.active || self.dday.active || self.touchdown.active || self.chimera.landing.active || self.vault.active() || self.gear.camera.is_some()) {
            look
        } else if self.camera.is_command() { self.camera.target } else { self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0) };
        let eye = self.camera.eye_position();
        let vp = self.camera.view_proj();
        let frustum = self.camera.frustum();

        let wheels = self.vehicles.driving.map(|v| &self.vehicles.list[v]).filter(|v| v.kind.rolls());
        let (flash_pos, flash_dir) = if let Some(car) = wheels {
            car.headlight()
        } else if self.camera.is_fps() {
            let fwd = self.camera.fps_forward();
            // Over the shoulder it stays on the chest of the soldier.
            let from = if self.player.behind { self.player.eye_world_pos() + fwd * 0.2 - Vec3::Y * 0.2 } else { eye };
            (from + fwd * 0.45 - Vec3::Y * 0.12, fwd)
        } else {
            let fwd = self.player.forward_xz();
            (
                self.player.world_pos() + Vec3::new(fwd.x * 0.65, 1.25, fwd.y * 0.65),
                Vec3::new(fwd.x, -0.14, fwd.y).normalize_or(Vec3::Z),
            )
        };
        let muzzle_intensity = (self.muzzle_light_timer / 0.085).clamp(0.0, 1.0);

        let push = self.haze_push();
        // A telescopic sight needs the detail of what it brings close.
        let lens = if self.player.scoped() && self.camera.is_fps() { (self.player.sight_fov() / 45.0).min(1.0) } else { 1.0 };
        if let Some(city) = &mut self.world.city {
            let night = self.menu.time_of_day == TimeOfDay::Night;
            self.world_changed |= city.stream(&bigcity::View { eye, focus: target, player: self.player.position, push: push + 110.0 * (1.0 - lens), lens, frustum, night });
        }
        let rain = self.world.made.as_ref().map_or(0.0, |m| (m.plan.dial(custom::dials::Dial::Rain) * 2.0).min(0.95));
        let mode = self.menu.graphics.apply(renderer, self.world.map_id, rain);
        self.world.leaf_distance = self.menu.graphics.leaves;
        self.grow_plants(eye);
        self.prepare_civilian(renderer);
        self.refresh_crafted(renderer);
        self.refresh_ground(renderer);
        if self.model_showcase.has_pending() && self.workshop.has_meshes() && self.model_showcase.flush_uploads(&mut self.workshop.meshes, renderer) {
            self.world_changed = true;
            self.soil.lost();
        }
        if self.texture_lab.has_pending() {
            self.texture_lab.flush_uploads(renderer);
        }
        self.soil.send(renderer);
        let rich = mode == GraphicsMode::Photoreal && !self.world.plain_plants;
        self.world_changed |= std::mem::replace(&mut self.drawn_rich, rich) != rich;
        if self.drawn_hd_textures != self.menu.hd_textures {
            self.drawn_hd_textures = self.menu.hd_textures;
            renderer.set_texture_pack(self.drawn_hd_textures.then(textures::hd_pack));
        }
        if std::mem::take(&mut self.world_changed) | std::mem::take(&mut self.editor.redraw) {
            renderer.invalidate_static_shadows();
        }
        let view = if self.cinematic_active() || self.editor.active { self.assault.view() } else { self.gear.on.view() };
        let mut look = lighting::look(self.menu.time_of_day, self.world.map_id, self.storm.storm, self.storm.flash.max(self.xeno_drop.flash), self.arrival.space().or(self.xeno_drop.space()).or(self.voyage.space(eye)).or(self.vault_space()).or(self.amoeba.space()), view, self.lab.sea());
        if self.menu.graphics.is_advanced() && view == wiel_engine::lighting::View::Eye {
            lighting::rebalance_advanced_day(&mut look.lighting, self.world.map_id, self.menu.time_of_day);
        }
        if self.world.map_id == MapId::Devonian {
            if eye.y >= 0.0 {
                // Above the waves: bright sunlit Devonian air, open sky and coastal horizon.
                look.waves = 0.24;
                look.lighting.sun_color = [1.34, 1.18, 0.94];
                look.lighting.ambient = 0.56;
                look.lighting.sky_color = [0.42, 0.68, 0.88];
                look.lighting.ground_color = [0.16, 0.34, 0.42];
                look.lighting.fog_color = [0.58, 0.76, 0.86];
                look.lighting.fog_start = 55.0;
                look.lighting.fog_end = 340.0;
            } else {
                look.waves = 0.18;
                look.lighting.fog_color = [0.030, 0.140, 0.190];
                look.lighting.fog_start = 10.0;
                look.lighting.fog_end = 65.0 - ((-eye.y - 6.0) * 0.86).clamp(0.0, 15.0);
            }
        }
        self.tint_voyage(eye, &mut look);
        if view == wiel_engine::lighting::View::Eye {
            if let Some(flash) = self.vault_storm() {
                look.lighting = lighting::storm_belt(flash);
            } else if self.vault_sky() > 0.0 {
                look.lighting = look.lighting.blend(lighting::storm_belt(0.0), self.vault_sky(), 0.0);
            }
        }
        if let Some(made) = self.world.made.as_ref().filter(|_| view != wiel_engine::lighting::View::Thermal) {
            let global = made.plan.global_water() && models::custom::wet();
            look = wiel_engine::lighting::SceneLook { view, ..made.plan.look(self.made_hour(), self.storm.flash, !global, self.elapsed) };
        }
        look.lighting.flashlight = self.flashlight(look.lighting.flashlight);
        if self.amoeba.active || self.world.map_id == MapId::Devonian {
            look.lighting.flashlight = 0.0;
        }
        if self.world.valley.is_some() && models::amoeba::in_nest(eye) {
            // The nest is dry, however deep it is
            look.clear_water = false;
            lighting::nest(&mut look.lighting);
        } else if self.world.valley.is_some() && eye.y < 0.0 {
            lighting::dive(&mut look.lighting, -eye.y);
        }
        if self.gear.on == gear::Goggles::Combat && !self.cinematic_active() && !self.editor.active {
            lighting::lift_dark(&mut look.lighting);
        }
        let lit = look.lighting.flashlight > 0.0;
        look.lighting.fog_start += push;
        look.lighting.fog_end += push;
        let mut underwater_depth = 0.0f32;
        if self.world.map_id == MapId::Devonian {
            if eye.y < 0.0 {
                underwater_depth = -eye.y;
            }
        } else if self.world.valley.is_some() {
            if eye.y < 0.0 && !models::amoeba::in_nest(eye) {
                underwater_depth = -eye.y;
            }
        } else if let Some((water, depth)) = self.world.submersion(eye) {
            underwater_depth = depth;
            if view == wiel_engine::lighting::View::Eye {
                lighting::water_fog(&mut look.lighting, depth, water.palette.color(), water.palette.visibility());
            }
        }
        // Update gameplay-driven optical post-FX state (surfacing droplets, rain, combat splatter, visor warp, DOF).
        let fx_dt = (self.elapsed - self.postfx_last_elapsed).clamp(0.0, 0.25);
        self.postfx_last_elapsed = self.elapsed;
        let is_underwater = underwater_depth > 0.05;
        if self.postfx_was_underwater && !is_underwater {
            // Surfacing or breaching spikes lens water droplets and decays over ~3.5 seconds.
            self.postfx_wet_lens = 1.0;
        } else if is_underwater {
            self.postfx_wet_lens = 0.0;
        } else {
            self.postfx_wet_lens = (self.postfx_wet_lens - fx_dt / 3.5).max(0.0);
        }
        self.postfx_was_underwater = is_underwater;
        if self.player.alive && self.player.hp < self.postfx_last_hp - 1.0 {
            let dmg = ((self.postfx_last_hp - self.player.hp) / 40.0).clamp(0.18, 1.0);
            self.postfx_blood_lens = (self.postfx_blood_lens + dmg * 0.75).min(1.0);
            self.postfx_chroma_impulse = (self.postfx_chroma_impulse + dmg * 0.85).min(1.0);
        }
        self.postfx_last_hp = self.player.hp;
        let low_hp_floor = if self.player.alive && self.player.hp < 35.0 {
            ((35.0 - self.player.hp) / 35.0) * 0.45
        } else {
            0.0
        };
        self.postfx_blood_lens = (self.postfx_blood_lens - fx_dt * 0.45).max(low_hp_floor);
        self.postfx_chroma_impulse = (self.postfx_chroma_impulse - fx_dt * 2.8).max(0.0);
        let roofed_eye = self.roofed(eye);
        let map_rain = rain.max(if self.world.map_id == MapId::Blackstorm { self.storm.storm * 0.75 } else { 0.0 });
        let lens_rain = if is_underwater || roofed_eye { 0.0 } else { map_rain.clamp(0.0, 1.0) };
        let lens_warp_strength = if self.gear.camera.is_some() || self.gear.on != gear::Goggles::None || self.suit.on { 1.0 } else { 0.0 };
        let (dof_focus_dist, dof_aperture) = {
            let q_dof = renderer.quality().dof;
            let ads = self.player.sights > 0.35 || lens < 0.9;
            let view_dir = (target - eye).normalize_or(Vec3::Z);
            match q_dof {
                wiel_engine::DofMode::Off => (0.0, 0.0),
                wiel_engine::DofMode::Ads => {
                    if ads {
                        let dist = self.world.trace(eye, view_dir, 120.0).map_or(28.0, |(t, _)| t.clamp(2.5, 120.0));
                        (dist, 1.15 * self.player.sights.max(if lens < 0.9 { 1.0 } else { 0.0 }))
                    } else {
                        (0.0, 0.0)
                    }
                }
                wiel_engine::DofMode::Cinematic => {
                    if ads {
                        let dist = self.world.trace(eye, view_dir, 120.0).map_or(28.0, |(t, _)| t.clamp(2.5, 120.0));
                        (dist, 1.15 * self.player.sights.max(if lens < 0.9 { 1.0 } else { 0.0 }))
                    } else if self.cinematic_active() {
                        (eye.distance(target).clamp(2.5, 120.0), 0.90)
                    } else if self.world.map_id == MapId::Devonian {
                        (eye.distance(self.devonian.position).clamp(2.5, 80.0), 0.72)
                    } else {
                        (0.0, 0.0)
                    }
                }
                wiel_engine::DofMode::Full => {
                    if ads {
                        let dist = self.world.trace(eye, view_dir, 120.0).map_or(28.0, |(t, _)| t.clamp(2.5, 120.0));
                        (dist, 1.15 * self.player.sights.max(if lens < 0.9 { 1.0 } else { 0.0 }))
                    } else if self.world.map_id == MapId::Devonian {
                        (eye.distance(self.devonian.position).clamp(2.5, 80.0), 0.85)
                    } else {
                        let dist = self.world.trace(eye, view_dir, 120.0).map_or_else(|| eye.distance(target), |(t, _)| t).clamp(3.0, 120.0);
                        (dist, 0.85)
                    }
                }
            }
        };
        renderer.set_post_fx(wiel_engine::PostFxState {
            chroma_impulse: self.postfx_chroma_impulse.max(self.ordnance.blast_chroma_impulse(eye)),
            lens_warp_strength,
            lens_wetness: self.postfx_wet_lens,
            lens_rain,
            lens_blood: self.postfx_blood_lens,
            underwater_depth,
            dof_focus_dist,
            dof_aperture,
            flare_occlusion: if roofed_eye || is_underwater { 0.0 } else { 1.0 },
        });
        if let Some(made) = &self.world.made {
            renderer.set_ocean_config(Some(made.plan.ocean_config()));
        }
        enter(Phase::Engine);
        renderer.begin_frame(
            eye,
            target,
            vp,
            frustum,
            mode,
            &look,
            self.elapsed,
            flash_pos,
            flash_dir,
            muzzle_intensity,
        );
        #[cfg(feature = "local-water-optics")]
        {
            let flash = self.storm.cloud_flash();
            let fx = self.world.made.as_ref().map_or_else(
                || lighting::atmosphere_fx(self.world.map_id, flash),
                |m| m.plan.atmosphere_fx(flash),
            );
            renderer.set_atmosphere_fx(fx);
            let mut portals = [wiel_engine::RoomPortal {
                center: Vec3::ZERO,
                right: Vec3::X,
                up: Vec3::Y,
                half_size: Vec2::ZERO,
                open: false,
            }; 16];
            let room = self
                .world
                .town
                .as_ref()
                .and_then(|t| t.indoor_portals(eye, &mut portals))
                .or_else(|| self.world.city.as_ref().and_then(|c| c.indoor_portals(eye, &mut portals)));
            renderer.set_indoor_portals(room.map(|(aabb, _)| aabb), room.map_or(&[], |(_, n)| &portals[..n]));
        }
        enter(Phase::Submit);
        // From above, the warehouse opens like a doll's house when the view is inside it.
        self.world.roof_hidden = self.roofed(target) && self.camera.cinematic.is_none() && !self.camera.is_fps();
        self.look_into_town();
        self.world.render(renderer, self.elapsed, self.leo.optic() || lens < 1.0);
        if self.editor.active && self.editor.water_neon && self.world.made.is_some() {
            for (pos, color, _) in self.editor.water_neon_positions(&self.world, target, self.elapsed) {
                let m = glam::Mat4::from_scale_rotation_translation(Vec3::splat(0.58), glam::Quat::IDENTITY, pos);
                renderer.submit(
                    ids::MeshId::Particle,
                    wiel_engine::types::InstanceRaw::new(m, [color[0], color[1], color[2], 5.0]),
                    pos,
                    0.7,
                );
                renderer.push_point_light(pos, 20.0, color, 4.0);
            }
        }
        self.soil.ice.render(renderer);
        #[cfg(feature = "local-water-optics")]
        renderer.set_water_rain(self.world.made.as_ref().map_or(0.0, |m| m.plan.dial(custom::dials::Dial::Rain)));
        self.render_weather(renderer);
        if self.world.map_id == MapId::AlienHive {
            self.cinematic.render(renderer);
        }
        if self.world.map_id == MapId::XenomorphPrime {
            self.xeno_drop.render(renderer);
        }
        if self.world.map_id == MapId::Refinery {
            self.arrival.render(renderer);
        }
        self.lab.render(renderer);
        self.anim_lab.render(renderer, eye);
        self.model_lab.render(renderer);
        self.kits.render(renderer, eye);
        self.model_showcase.render(renderer, eye);
        self.texture_lab.render(renderer);
        self.draw_civilians(renderer, eye);
        self.render_voyage(renderer);
        self.insertion.render(renderer);
        self.siege.render(renderer, self.elapsed);
        self.render_hollow(renderer);
        self.render_vault(renderer);
        self.render_suit(renderer);
        self.render_outpost(renderer);
        self.traffic.render(renderer, self.camera.eye_position());
        self.crowd.render(renderer);
        self.garrison.render(renderer);
        self.beach.render(renderer);
        self.company.render(renderer);
        if !self.assault.active {
            self.jets.render(renderer);
        }
        self.assault.render(renderer);
        self.dday.render(renderer);
        self.flak.render(renderer);
        self.hazards.render(renderer, self.elapsed);
        self.render_acid_and_rocks(renderer);
        self.gore.render(renderer);
        self.ruins.render(renderer, &self.world, self.elapsed);
        self.limp.render(renderer, &self.world, self.player.thrown.body().filter(|_| self.through_eyes()));
        self.gadgets.render(renderer, &self.world);
        self.ordnance.render(renderer, self.assault.thermal());
        if self.map_id() == MapId::Leo {
            self.leo_fire(renderer);
        }
        self.munitions.render(renderer);
        if let Some((at, k)) = self.flash {
            renderer.push_point_light(at, 16.0, [1.0, 0.98, 0.92], 9.0 * k);
        }
        self.storm.render(renderer);
        self.zombies.render(renderer, &self.world, &self.workshop, self.editor.active);
        self.allies.render(renderer, &self.world, &self.workshop, self.editor.active);
        self.cocoons.render(renderer);
        self.render_loot(renderer);
        self.render_haul(renderer);
        self.drones.render(renderer);
        self.civilians.render(renderer);
        self.render_npcs(renderer);
        self.render_chimera(renderer);
        self.amoeba.render(renderer, &self.camera);
        self.devonian.sync_pbr(renderer, self.world.map_id == MapId::Devonian);
        if self.world.map_id == MapId::Devonian {
            self.devonian.render(renderer);
        }
        self.render_lights(renderer, lit);
        if self.world.map_id != MapId::Devonian && !self.amoeba.active && !self.leo.optic() && !self.player.torn && !self.suit.on && !self.vault.active() && self.player_climb.is_none() && !self.world.veiled(self.player.world_pos()) && !self.assault.active && !self.dday.active && self.cinematic.marines_visible() && self.xeno_drop.marines_visible() && self.arrival.marines_visible() && self.touchdown.marines_visible() && self.chimera.landing.marines_visible() && !self.insertion.player_hidden() && !self.siege.player_hidden() && !self.sits_inside() && self.vehicles.driving.map_or(true, |v| self.vehicles.list[v].kind.shows_driver() && !self.camera.is_fps()) {
            renderer.push_capsule_shadow(self.player.world_pos() + Vec3::Y * 0.72, 0.44);
            let animated_civilian = !self.camera.is_fps() && self.player.alive
                && self.player.stance == player::Stance::Standing && self.player.sights < 0.1
                && self.vehicles.driving.is_none()
                && self.player.civilian.is_some_and(|model| self.workshop.draw_moving_civilian(
                    renderer, model, self.player.world_pos(), self.player.yaw, self.player.velocity.length(),
                ));
            if !animated_civilian {
                self.player.render(renderer, &self.camera);
            }
        }
        if self.camera.is_command() && self.player_selected && self.player.alive && !self.world.veiled(self.player.world_pos()) {
            let at = self.player.world_pos() + Vec3::Y * 0.04;
            let m = Mat4::from_scale_rotation_translation(Vec3::new(1.05, 0.04, 1.05), Quat::IDENTITY, at);
            renderer.submit(MeshId::Cylinder, InstanceRaw::new(m, [0.25, 0.75, 1.5, 1.8]), at, 1.2);
        }
        self.effects.render(renderer);
        if self.menu.front {
            // A warm light beside the camera, and a cold one behind the squad
            let (at, turn) = (self.player.world_pos(), Quat::from_rotation_y(self.player.yaw));
            renderer.push_point_light(at + turn * Vec3::new(3.0, 3.2, 4.5), 13.0, [1.0, 0.66, 0.36], 2.4);
            renderer.push_point_light(at + turn * Vec3::new(-3.5, 3.6, -5.5), 12.0, [0.34, 0.58, 1.0], 2.0);
        }
        self.render_order_marker(renderer);
        self.render_pointing(renderer);
        self.render_places(renderer);
        self.render_entry(renderer);
        self.render_cones(renderer);
        if self.editor.active && !self.menu.open {
            self.editor.render(renderer, &self.world, &self.camera, self.input.mouse_pos, self.screen_size());
        }
        if !self.hide_hud && self.editor.active {
            if !self.menu.open {
                self.editor.render_hud(renderer, &self.camera, self.input.mouse_pos, self.screen_size());
                self.editor.render_note(renderer);
            }
        } else if self.world.map_id == MapId::Devonian && !self.menu.open && !self.hide_hud {
            self.devonian.hud(renderer);
        } else if self.amoeba.active && !self.menu.open && !self.hide_hud {
            amoeba_hud::render(&self.amoeba, renderer, &self.camera, self.input.mouse_pos, self.screen_w, self.screen_h);
        } else if self.map_id() == MapId::Leo && !self.menu.open && !self.hide_hud && (self.leo.active || (self.player.scoped() && self.camera.is_fps() && self.player.alive && !self.shop.open && !self.bag.open)) {
            if !self.leo.active || self.leo.optic() {
                let progress = if self.leo.active { self.leo.opening() } else { (self.player.sights - 0.8) * 5.0 };
                leo::scope(renderer, self.screen_w / self.screen_h, self.screen_h, progress);
            }
        } else if !self.hide_hud && !self.menu.open {
            if self.player.scoped() && self.player.alive && self.camera.is_fps() && self.gear.camera.is_none() && !(self.menu.open || self.shop.open || self.bag.open || self.cinematic_active()) {
                hud::scope(renderer, (self.screen_w / self.screen_h).max(0.5), self.player.far_zoom);
            }
            if !self.arrival.active && !self.xeno_drop.active && !self.assault.active && !self.dday.active && !self.touchdown.active && !self.chimera.landing.active && !self.vault.active() {
                self.effects.submit_hud(
                    renderer,
                    self.display,
                    &self.camera,
                    &self.player,
                    &self.zombies,
                    &self.allies,
                    self.input.mouse_pos,
                    self.screen_w,
                    self.screen_h,
                    self.menu.open || self.shop.open || self.bag.open || self.cinematic_active() || self.gear.camera.is_some() || self.suit.on,
                );
            }
            if !(self.menu.open || self.shop.open || self.bag.open || self.cinematic_active()) {
                let contacts = hud::Contacts {
                    heading: hud::bearing(self.camera.forward_xz()),
                    time: self.elapsed,
                    aspect: (self.screen_w / self.screen_h).max(0.5),
                    hostiles: &self.contacts,
                    friends: &self.friends,
                    alert_friends: &self.alert_friends,
                    pings: &self.radar_pings_rel,
                };
                hud::compass(renderer, &contacts);
                hud::motion_tracker(renderer, &contacts);
                if !self.editor.active && !self.lab.active && self.gear.camera.is_none() {
                    self.render_places_hud(renderer);
                    self.render_tactics_hud(renderer);
                    self.render_entry_hud(renderer);
                    self.render_siege_hud(renderer);
                    self.render_hollow_hud(renderer);
                    self.render_vault_hud(renderer);
                    self.render_suit_hud(renderer);
                    self.render_infection_hud(renderer);
                    self.render_status_hud(renderer);
                    self.render_wounded_hud(renderer);
                }
            }
            if self.gear.camera.is_none() {
                self.render_rts_hud(renderer);
            }
            if !(self.menu.open || self.shop.open || self.bag.open || self.cinematic_active()) {
                self.render_targets(renderer);
                self.render_outpost_hud(renderer);
                self.render_made_hud(renderer);
                self.render_voyage_hud(renderer);
                self.render_gear_hud(renderer);
                self.render_loot_hud(renderer);
                self.render_gadget_hud(renderer);
                self.render_haul_hud(renderer);
                self.render_medevac_hud(renderer);
            }
            if !(self.menu.open || self.shop.open || self.bag.open || self.cinematic_active()) {
                self.editor.render_note(renderer);
            }
        }
        if !self.hide_hud {
            self.render_finish(renderer);
        }
        self.shop.ill = self.player.load > 0.0 || self.player.harm.needs_care();
        self.draw_shop(renderer);
        self.render_bag(renderer);
        self.render_quickslot(renderer);
        self.render_engineering_hud(renderer);
        self.render_pointing_hud(renderer);
        self.render_npc_hud(renderer);
        self.render_ground_notice(renderer);
        self.menu.render(renderer, self.cpu_assist);
        enter(Phase::Engine);
        let stats = renderer.render();
        enter(Phase::Outside);
        stats
    }

    fn leader(&self) -> Leader {
        let health = if self.player.alive { self.player.hp / self.player.max_hp } else { 0.0 };
        // For a medic, bad legs or poison are as much of a reason as an infection.
        let load = self.player.load.max(if self.player.harm.needs_care() { 0.2 } else { 0.0 });
        Leader { pos: self.player.position, y: self.player.world_pos().y, health, load }
    }

    /// X gets in and out of a vehicle, Z calls the squad aboard or sends it out, and the movement
    /// keys drive.
    fn update_vehicles(&mut self, dt: f32) {
        if !self.vehicles.list.is_empty() {
            self.drive_vehicles(dt);
            self.fire_dropship(dt);
        }
        self.update_streets(dt);
    }

    fn drive_vehicles(&mut self, dt: f32) {
        self.update_voyage(dt);
        if self.input.is_key_just_pressed(KeyCode::KeyX) && self.player.alive && !self.commands_postures() {
            self.board_or_leave();
        }
        if self.input.is_key_just_pressed(KeyCode::KeyZ) {
            if self.camera.is_command() {
                self.vehicles.load_or_unload_selected(&mut self.allies, &self.world);
            } else if let Some(v) = self.vehicles.driving.or(self.cabin.map(|c| c.ship)).or_else(|| self.vehicles.near(self.player.position, &self.world)) {
                self.vehicles.load_or_unload(v, &mut self.allies, &self.world);
            }
        }
        let axis = |plus: &[KeyCode], minus: &[KeyCode]| {
            let down = |keys: &[KeyCode]| keys.iter().any(|&k| self.input.is_key_down(k)) as i32 as f32;
            down(plus) - down(minus)
        };
        // The command view uses the same keys to move over the map.
        let controls = if self.camera.is_command() || self.gear.camera.is_some() { Controls::default() } else {
            let free = self.vehicles.six_dof.is_some() && self.vehicles.driving.is_some_and(|i| {
                let p = self.vehicles.list[i].pos;
                voyage::in_space(p) && !voyage::on_deck(p)
            });
            Controls {
                pitch: if free { axis(&[KeyCode::ArrowDown], &[KeyCode::ArrowUp]) } else { 0.0 },
                roll: if free { axis(&[KeyCode::ArrowLeft], &[KeyCode::ArrowRight]) } else { 0.0 },
                forward: if free { axis(&[KeyCode::KeyW], &[KeyCode::KeyS]) } else { axis(&[KeyCode::KeyW, KeyCode::ArrowUp], &[KeyCode::KeyS, KeyCode::ArrowDown]) },
                strafe: axis(&[KeyCode::KeyQ], &[KeyCode::KeyE]),
                turn: if free { axis(&[KeyCode::KeyA], &[KeyCode::KeyD]) } else { axis(&[KeyCode::KeyA, KeyCode::ArrowLeft], &[KeyCode::KeyD, KeyCode::ArrowRight]) },
                lift: axis(&[KeyCode::Space], &[KeyCode::ShiftLeft, KeyCode::ShiftRight]),
            }
        };
        let nav = &mut self.nav;
        self.vehicles.find_way(self.world.city.is_some(), |from, goal| nav.steer(from, goal));
        let heading = |g: &Self| g.vehicles.driving.map(|v| g.vehicles.list[v].yaw);
        let before = heading(self);
        let ship = self.cabin.map(|c| (c.ship, self.vehicles.list[c.ship].yaw));
        self.ram_props();
        self.vehicles.update(dt, controls, &self.world, &mut self.allies, &mut self.effects);
        for vehicle in &self.vehicles.list {
            match vehicle.water_contact {
                Some(vehicles::WaterContact::Impact(hit, size)) => water_contact::impact(&mut self.ordnance, &mut self.effects, hit, size),
                Some(vehicles::WaterContact::Wake(at, size, course)) => self.ordnance.water_wake(at, size, course),
                None => {}
            }
        }
        let turned = ship.map_or(0.0, |(v, yaw)| self.vehicles.list[v].yaw - yaw);
        if self.update_cabin(dt, turned) {
            return;
        }
        if let Some(v) = self.vehicles.driving {
            let car = &self.vehicles.list[v];
            let helm = car.helm();
            self.player.aboard = Some(helm);
            self.player.land();
            self.player.position = Vec2::new(helm.x, helm.z);
            self.player.yaw = car.yaw;
            self.player.velocity = Vec2::ZERO;
            self.player.is_moving = false;
            // First person turns with the vehicle; the chase view swings behind it.
            self.camera.fps_yaw += car.yaw - before.unwrap_or(car.yaw);
            // Only on the move, and not right after the player chose where to look.
            self.looked = if self.input.right_down { 0.0 } else { self.looked + dt };
            let moves = !car.kind.rolls() || car.speed() > 1.0;
            if moves && self.looked > LOOK_HOLD && !self.camera.is_command() {
                self.camera.chase(car.yaw, dt);
            }
        }
    }

    /// Traffic and people of BIG CITY, and the hulls of everything that drives.
    fn update_streets(&mut self, dt: f32) {
        self.list_people();
        let focus = if self.camera.is_command() { self.camera.target } else { self.player.world_pos() };
        let eye = self.camera.eye_position();
        let look = if self.camera.is_command() { Vec2::ZERO } else { Vec2::new(focus.x - eye.x, focus.z - eye.z).normalize_or(self.player.forward_xz()) };
        self.traffic.update(dt, Vec2::new(focus.x, focus.z), look, &self.world);
        for i in 0..self.vehicles.hits.len() {
            let (k, push) = self.vehicles.hits[i];
            self.traffic.hit(k, push);
        }
        self.world.clear_hulls();
        self.vehicles.list_hulls(&mut self.world);
        self.traffic.list_hulls(&mut self.world);
        if self.crowd.on {
            let crowd = &mut self.crowd;
            self.zombies.for_each_alive(|p, _| crowd.alarm(p, 13.0));
            let on_foot = if self.player.aboard.is_none() { self.player.position } else { Vec2::INFINITY };
            crowd.update(dt, Vec2::new(focus.x, focus.z), look, on_foot, self.traffic.time, &self.world);
        }
        if self.vehicles.has_wheels() {
            self.run_over(dt);
        }
        self.dodge_traffic(dt);
    }

    /// Whoever drivers have to look out for.
    fn list_people(&mut self) {
        let people = &mut self.world.people;
        people.clear();
        if self.player.alive && self.player.aboard.is_none() && self.player.world_pos().y < terrain_height(self.player.position.x, self.player.position.y) + 0.8 {
            people.push(self.player.position);
        }
        people.extend(self.allies.allies.iter().filter(|a| a.seat.is_none() && (self.world.city.is_none() || a.lift < 1.0)).map(|a| a.pos));
        people.extend(self.crowd.list.iter().filter(|c| c.alive()).map(|c| c.pos));
        let mut up = std::mem::take(&mut self.world.people_up);
        up.clear();
        if self.player.alive && self.player.aboard.is_none() && self.world.on_highway(self.player.world_pos()) {
            up.push(self.player.position);
        }
        up.extend(self.allies.allies.iter().filter(|a| a.seat.is_none() && a.lift > 0.4 && self.world.on_highway(a.feet())).map(|a| a.pos));
        self.world.people_up = up;
    }

    fn board_or_leave(&mut self) {
        if let Some(v) = self.vehicles.driving {
            if self.vehicles.list[v].docked(&self.world) {
                self.player.position = self.vehicles.exit(v, 0, &self.world);
                let lift = self.vehicles.exit_lift(v, self.player.position, &self.world);
                self.player.stand_at(self.player.world_pos().with_y(terrain_height(self.player.position.x, self.player.position.y) + lift));
                self.vehicles.list[v].ramp_down = true;
                self.leave_vehicle();
                self.camera.distance = self.camera.distance.min(22.0);
                self.camera.pitch = self.camera.pitch.max(0.80);
                // Who was left waiting follows again.
                for a in self.allies.allies.iter_mut().filter(|a| a.seat.is_none() && a.boarding.is_none()) {
                    a.order_pos = None;
                }
            }
        } else if let Some(c) = self.cabin {
            self.take_controls(c.ship);
        } else if let Some(v) = self.vehicles.near(self.player.position, &self.world) {
            self.drive_vehicle(v);
        }
    }

    fn leave_vehicle(&mut self) {
        (self.player.aboard, self.player.riding) = (None, false);
        self.vehicles.driving = None;
    }

    /// ENTER gets in and out of what has wheels, also of a car parked in the street. With soldiers
    /// selected it takes control of one of them instead. Returns whether the key was for this.
    fn update_wheels(&mut self) -> bool {
        if !self.input.is_key_just_pressed(KeyCode::Enter) || !self.player.alive || self.player.airborne || self.camera.is_command() {
            return false;
        }
        match self.vehicles.driving {
            Some(v) if self.vehicles.list[v].kind.rolls() => {
                self.board_or_leave();
                true
            }
            None if self.allies.selected_count() == 0 => self.take_wheels(PARKED_REACH),
            _ => false,
        }
    }

    /// Gets into the closest thing with wheels.
    pub fn take_wheels(&mut self, reach: f32) -> bool {
        let at = self.player.position;
        let feet = self.player.world_pos();
        let v = self.vehicles.wheels_near(feet).or_else(|| {
            if let Some((_, k)) = self.traffic.at_hand(feet, reach.min(PARKED_REACH)) {
                let car = self.traffic.cars[k].parked();
                self.traffic.take(k);
                // Its driver gets out on the other side.
                let away = (Vec2::new(car.pos.x, car.pos.z) - at).normalize_or(Vec2::X);
                self.crowd.driver(Vec2::new(car.pos.x, car.pos.z) + away * 1.9, at);
                return self.vehicles.take(&car, &mut self.world, &self.allies);
            }
            // Nothing is parked up on a highway
            let car = vehicles::parked(&self.world, at, reach).filter(|car| (car.pos.y - feet.y).abs() < 3.0)?;
            self.world_changed = true;
            self.vehicles.take(&car, &mut self.world, &self.allies)
        });
        v.map(|v| self.drive_vehicle(v)).is_some()
    }

    /// Whoever stands in the way of a car gets hit, and nobody walks through one.
    fn run_over(&mut self, dt: f32) {
        self.ram -= dt;
        for v in 0..self.vehicles.list.len() {
            let car = self.vehicles.list[v];
            if !car.kind.rolls() || car.speed() < if car.kind == VehicleKind::Dozer { 1.5 } else { 4.0 } || self.ram > 0.0 {
                continue;
            }
            let (nose, ahead) = car.headlight();
            let dir = Vec2::new(ahead.x, ahead.z).normalize_or(Vec2::Y);
            let from = Vec2::new(nose.x, nose.z) - dir * 0.7;
            if self.strike(Vec3::new(from.x, car.pos.y, from.y), dir, car.half_width() + 0.7, car.speed() * if car.kind == VehicleKind::Dozer { 30.0 } else { 9.0 }) {
                self.ram = 0.12;
                self.zombies.ram(from, car.pos.y, dir, car.half_width() + 0.7, car.speed());
                self.camera.add_shake(0.14, 0.10);
            }
        }
        let (cars, world) = (&self.vehicles, &self.world);
        self.zombies.keep_out(|p, r, _| cars.push_out(p, r, world));
    }

    /// Nobody walks through the traffic either.
    fn dodge_traffic(&mut self, dt: f32) {
        if self.traffic.cars.is_empty() && self.world.sherman().is_none() {
            return;
        }
        let world = &self.world;
        let aside = |p: Vec2, r: f32, moved: Vec2| world.go_around(p, r, terrain_height(p.x, p.y) + 0.05, moved, 4.0 * dt);
        self.zombies.keep_out(|p, r, vel| aside(p, r, vel * dt));
        for a in self.allies.allies.iter_mut().filter(|a| a.seat.is_none()) {
            // Farther than a step, it was put there
            let moved = Some(a.pos - a.was).filter(|m| m.length() < 1.0).unwrap_or_default();
            a.pos = if world.on_highway(a.feet()) { world.leave_hulls(a.pos, 0.42, a.feet().y + 0.05) } else { aside(a.pos, 0.42, moved) };
            a.was = a.pos;
        }
    }

    fn drive_vehicle(&mut self, v: usize) {
        self.vehicles.driving = Some(v);
        self.player_order = None;
        let kind = self.vehicles.list[v].kind;
        self.player.mount(matches!(kind, VehicleKind::Motorcycle | VehicleKind::JetSki));
        self.camera.distance = match kind {
            VehicleKind::Motorcycle => 6.5,
            VehicleKind::JetSki => 7.0,
            VehicleKind::Truck | VehicleKind::Bus | VehicleKind::SchoolBus | VehicleKind::Tank | VehicleKind::MediumTank => 15.0,
            VehicleKind::Dozer => 11.0,
            _ if kind.rolls() => 9.5,
            _ => self.camera.distance.max(30.0),
        };
        self.zoom = self.camera.distance;
        self.camera.pitch = if kind.rolls() { 0.20 } else { 0.36 };
        self.chase = self.camera.target;
        // Behind it from the start, instead of swinging around
        self.camera.yaw = self.vehicles.list[v].yaw + std::f32::consts::PI;
        self.looked = f32::MAX;
        self.camera.fps_yaw = self.vehicles.list[v].yaw;
        // The rest of the squad waits here instead of running after the vehicle.
        for a in self.allies.allies.iter_mut().filter(|a| a.seat.is_none() && a.boarding.is_none() && a.order_pos.is_none()) {
            a.order(a.pos, a.pos);
        }
    }

    /// What the keys do near or inside a vehicle.
    fn render_vehicle_hud(&self, renderer: &mut Renderer) {
        use std::fmt::Write;
        self.cannon_sight(renderer);
        if self.cabin.is_some() && !self.camera.is_command() {
            return self.render_cabin_hud(renderer);
        }
        let mut text = wiel_engine::font::StackText::<96>::new();
        if self.camera.is_command() {
            for (k, v) in self.vehicles.selected().take(3).enumerate() {
                let car = &self.vehicles.list[v];
                let state = if car.ordered() { "ON THE WAY" } else if car.docked(&self.world) { "LANDED" } else { "WAITING" };
                let _ = write!(text, "{}{} {}/{} {}", if k > 0 { "   " } else { "" }, car.name(), self.vehicles.aboard(v, &self.allies), car.seats().len(), if car.kind.flies() || car.ordered() { state } else { "READY" });
            }
            if !text.as_str().is_empty() {
                renderer.submit_hud_rect(0.14, 0.112, 0.72, 0.036, [0.03, 0.05, 0.07, 0.55]);
                draw_text_centered(renderer, text.as_str(), 0.5, 0.121, 0.0068, 0.018, [0.62, 1.0, 0.70, 0.95]);
            }
            return;
        }
        if let Some(v) = self.vehicles.driving {
            let car = &self.vehicles.list[v];
            let (on, seats) = (self.vehicles.aboard(v, &self.allies), car.seats().len());
            let knots = car.speed() * 1.944;
            let fuel = car.fuel * 100.0;
            let _ = match car.kind.flies() {
                _ if car.kind.rolls() => write!(text, "{}   {:.0} KM/H   ABOARD {on}/{seats}   FUEL {fuel:.0}%", car.name(), car.speed() * 3.6),
                true => write!(text, "ALTITUDE {:.0} M   SPEED {knots:.0} KT   ABOARD {on}/{seats}   FUEL {fuel:.0}%", (car.pos.y - terrain_height(car.pos.x, car.pos.z)).max(0.0)),
                false => write!(text, "SPEED {knots:.0} KT   ABOARD {on}/{seats}   FUEL {fuel:.0}%"),
            };
            renderer.submit_hud_rect(0.19, 0.105, 0.62, 0.040, [0.03, 0.05, 0.07, 0.55]);
            draw_text_centered(renderer, text.as_str(), 0.5, 0.115, 0.0080, 0.020, [0.62, 0.92, 1.0, 0.95]);
            renderer.submit_hud_rect(0.16, 0.922, 0.68, 0.028, [0.03, 0.05, 0.07, 0.55]);
            let keys = if car.kind.rolls() { "W/S ACCELERATE AND BRAKE   A/D STEER   SPACE FULL BRAKE   L LIGHTS   Z SQUAD   ENTER GET OUT" } else if car.has_ramp() { "W/S FLY   A/D TURN   Q/E STRAFE   SPACE UP   SHIFT DOWN   Z SQUAD   LMB FIRE   R RAMP   F CABIN   X EXIT" } else if car.kind.flies() { "W/S FLY   A/D TURN   Q/E STRAFE   SPACE UP   SHIFT DOWN   Z SQUAD   X EXIT" } else { "W/S THROTTLE   A/D RUDDER   Z SQUAD   X EXIT" };
            draw_text_centered(renderer, keys, 0.5, 0.928, 0.0062, 0.016, [0.92, 0.92, 0.84, 0.9]);
            if car.on_fire() {
                let mut alarm = wiel_engine::font::StackText::<64>::new();
                let _ = match car.until_blast() {
                    Some(left) => write!(alarm, "ON FIRE   ENTER: GET OUT   BLOWS UP IN {:.0} S", left.ceil()),
                    None => write!(alarm, "ON FIRE   ENTER: GET OUT"),
                };
                renderer.submit_hud_rect(0.25, 0.150, 0.50, 0.036, [0.30, 0.05, 0.02, 0.75]);
                draw_text_centered(renderer, alarm.as_str(), 0.5, 0.158, 0.0078, 0.020, [1.0, 0.72, 0.30, 1.0]);
            } else if car.on_side_or_roof() {
                renderer.submit_hud_rect(0.30, 0.150, 0.40, 0.036, [0.24, 0.12, 0.02, 0.72]);
                draw_text_centered(renderer, "OVERTURNED   ENTER: GET OUT", 0.5, 0.158, 0.0078, 0.020, [1.0, 0.82, 0.36, 1.0]);
            }
        } else if self.world.indoors(self.player.world_pos()) && !self.world.on_highway(self.player.world_pos()) {
            // Nothing to drive in there
        } else if let Some(v) = self.vehicles.near(self.player.position, &self.world) {
            let name = self.vehicles.list[v].spec().name;
            renderer.submit_hud_rect(0.24, 0.105, 0.52, 0.040, [0.03, 0.05, 0.07, 0.55]);
            let _ = write!(text, "X: PILOT {name}   Z: LOAD / UNLOAD SQUAD ({})", self.vehicles.aboard(v, &self.allies));
            draw_text_centered(renderer, text.as_str(), 0.5, 0.115, 0.0080, 0.020, [0.62, 0.92, 1.0, 0.95]);
        } else if self.allies.selected_count() == 0 && self.player.alive {
            let at = self.player.position;
            let feet = self.player.world_pos();
            let own = self.vehicles.wheels_near(feet).map(|v| self.vehicles.list[v].name());
            let passing = || self.traffic.at_hand(feet, PARKED_REACH).map(|(_, k)| self.traffic.cars[k].parked().name());
            if let Some(name) = own.or_else(passing).or_else(|| vehicles::parked(&self.world, at, PARKED_REACH).filter(|p| (p.pos.y - feet.y).abs() < 3.0).map(|p| p.name())) {
                renderer.submit_hud_rect(0.34, 0.105, 0.32, 0.040, [0.03, 0.05, 0.07, 0.55]);
                let _ = write!(text, "ENTER: DRIVE {name}");
                draw_text_centered(renderer, text.as_str(), 0.5, 0.115, 0.0080, 0.020, [0.62, 0.92, 1.0, 0.95]);
            } else if let Some(vi) = self.vehicles.overturned_near(feet) {
                let car = &self.vehicles.list[vi];
                let name = car.name();
                match car.right_need() {
                    Some(need) => {
                        let have = self.righting_helpers(vi, true);
                        renderer.submit_hud_rect(0.22, 0.105, 0.56, 0.040, [0.03, 0.05, 0.07, 0.60]);
                        if have >= need {
                            let _ = write!(text, "HOLD E: RIGHT {name} ({have}/{need})");
                        } else {
                            let _ = write!(text, "NEED {need} TO RIGHT {name} ({have}/{need}) — BRING SQUAD OR VEHICLE");
                        }
                        draw_text_centered(renderer, text.as_str(), 0.5, 0.115, 0.0074, 0.019, [1.0, 0.86, 0.42, 0.95]);
                        if car.tip.righting > 0.0 {
                            crate::game::ui::bar(renderer, [0.40, 0.148, 0.20, 0.010], car.tip.righting, crate::game::ui::AMBER);
                        }
                    }
                    None => {
                        renderer.submit_hud_rect(0.24, 0.105, 0.52, 0.040, [0.03, 0.05, 0.07, 0.60]);
                        let _ = write!(text, "{name} OVERTURNED — PUSH WITH ANOTHER VEHICLE");
                        draw_text_centered(renderer, text.as_str(), 0.5, 0.115, 0.0074, 0.019, [1.0, 0.72, 0.36, 0.95]);
                    }
                }
            }
            if self.player.can_climb(&self.world) {
                renderer.submit_hud_rect(0.34, 0.148, 0.32, 0.030, [0.03, 0.05, 0.07, 0.55]);
                draw_text_centered(renderer, "HOLD SPACE: CLIMB", 0.5, 0.155, 0.0066, 0.017, [0.92, 0.92, 0.84, 0.95]);
            }
        }
    }

    /// Everybody the hostiles can hunt this frame.
    fn list_prey(&mut self) {
        self.prey.clear();
        self.victims.clear();
        // At the wheel it is still in reach, half covered unless it rides a motorcycle.
        let wheels = self.vehicles.driving.map(|v| &self.vehicles.list[v]).filter(|v| v.kind.rolls());
        if !self.player.is_dead() && !self.dday.active && self.player_climb.is_none() && (self.player.aboard.is_none() || wheels.is_some()) {
            let (radius, exposure) = wheels.map_or((self.player.radius, self.player.exposure()), |v| (v.half_width() + 0.3, if v.kind.shows_driver() { 1.0 } else { 0.45 }));
            let feet = self.player.world_pos().y - terrain_height(self.player.position.x, self.player.position.y);
            let height = if wheels.is_some() { 0.0 } else { feet };
            self.prey.push(self.player_prey(radius, exposure, height, wheels.is_none()));
            self.victims.push(Victim::Player);
        }
        for i in 0..self.allies.allies.len() {
            let a = &self.allies.allies[i];
            if a.is_up() && a.seat.is_none() && a.climbing.is_none() {
                self.prey.push(self.ally_prey(i));
                self.victims.push(Victim::Ally(i));
            }
        }
        for (i, c) in self.civilians.list.iter().enumerate().filter(|(_, c)| c.exposed()) {
            self.prey.push(Prey { pos: c.pos, radius: civilians::RADIUS, exposure: 1.0, height: 0.0, ..Prey::default() });
            self.victims.push(Victim::Civilian(i));
        }
        for (i, h) in self.crew.list.iter().enumerate().filter(|(_, h)| h.alive() && h.pos.distance_squared(self.player.position) < 140.0 * 140.0) {
            self.prey.push(Prey { pos: h.pos, radius: crew::RADIUS, exposure: 1.0, height: 0.0, ..Prey::default() });
            self.victims.push(Victim::Hand(i));
        }
        for (i, s) in self.gadgets.sentries.iter().enumerate() {
            let pos = Vec2::new(s.at.x, s.at.z);
            let height = s.at.y - terrain_height(pos.x, pos.y);
            self.prey.push(Prey { pos, radius: 0.45, exposure: 0.6, height, tall: 1.0, stealth: self.tactics.stealth, shows: 0.5, ..Prey::default() });
            self.victims.push(Victim::Sentry(i));
        }
        // Only a few: each one costs a field of paths.
        for (i, pos) in self.crowd.exposed(self.player.position, 30.0).take(8) {
            self.prey.push(Prey { pos, radius: crowd::RADIUS, exposure: 1.0, height: 0.0, ..Prey::default() });
            self.victims.push(Victim::Passerby(i));
        }
        for (i, pos) in self.garrison.exposed(self.player.position, 40.0).take(8) {
            self.prey.push(Prey { pos, radius: garrison::RADIUS, exposure: 1.0, height: 0.0, ..Prey::default() });
            self.victims.push(Victim::Garrison(i));
        }
        for (i, pos) in self.beach.exposed(self.player.position, 30.0).take(8) {
            self.prey.push(Prey { pos, radius: beach::RADIUS, exposure: 1.0, height: 0.0, ..Prey::default() });
            self.victims.push(Victim::Bather(i));
        }
        if self.dday.on {
            self.zombies.hunted = self.prey.len();
            for (i, pos, exposure) in self.dday.exposed() {
                self.prey.push(Prey { pos, radius: 0.42, exposure, height: 0.0, ..Prey::default() });
                self.victims.push(Victim::Trooper(i));
            }
            for pos in self.dday.hulls() {
                self.prey.push(Prey { pos, radius: 1.6, exposure: 1.0, height: 0.0, ..Prey::default() });
                self.victims.push(Victim::Hull);
            }
        }
    }

    /// LV-2: calm in the warehouse, then the sirens, then what was in the containers.
    fn update_outbreak(&mut self, dt: f32) {
        const RESCUE_GOLD: u32 = 15;
        let rescued = self.civilians.update(dt, &self.world, &mut self.nav, self.player.position);
        if rescued > 0 {
            self.player.add_reward(RESCUE_GOLD * rescued, 5 * rescued);
        }
        match self.outbreak.update(dt, refinery::inside(self.player.position)) {
            Some(Incident::Alarm) => {
                self.world.alarm = true;
                self.civilians.panic();
            }
            Some(Incident::Breach) => {
                self.world.set_breached(true);
                self.world_changed = true;
                self.zombies.hold = false;
                for i in 0..refinery::BREACHES {
                    let p = self.world.spawn_points[i];
                    let at = Vec3::new(p.x, 1.2, p.y);
                    self.effects.spawn_sparks(at, Vec2::Y, 14);
                    self.effects.spawn_smoke(at, 1.6);
                    self.sound.play(Sfx::Boom, at);
                }
                self.camera.add_shake(0.5, 0.5);
            }
            None => {}
        }
    }

    /// A missile goes off at `at`.
    /// The landing on the island and the fire around it.
    fn update_assault(&mut self, dt: f32, skip: bool) -> CinematicEvent {
        let event = self.assault.update(dt, skip, &mut self.camera, &mut self.effects, &mut self.ordnance, &mut self.flak);
        self.air_targets.clear();
        if self.assault.active {
            self.assault.targets(&mut self.air_targets);
        } else {
            self.air_targets.extend(self.jets.flying());
            if self.flak.alive() > 0 {
                self.jets.evade(dt, &mut self.ordnance);
            }
        }
        self.update_barrage(dt);
        for i in 0..self.assault.noises.len() {
            let (sfx, at) = self.assault.noises[i];
            self.sound.play(sfx, at);
        }
        event
    }

    /// Guns, shells and rockets in the sky, with their noise. `air_targets` is what they shoot at.
    fn update_barrage(&mut self, dt: f32) {
        self.flak.update(dt, &self.air_targets, &mut self.ordnance);
        self.world.burn(dt, &mut self.ordnance);
        self.ordnance.update(dt);
        for i in 0..self.flak.noises.len() {
            let (sfx, at) = self.flak.noises[i];
            self.sound.play(sfx, at);
        }
        for i in 0..self.ordnance.bursts.len() {
            let b = self.ordnance.bursts[i];
            self.sound.play(Sfx::Boom, b.pos);
            if b.size >= 1.0 {
                let ear = self.camera.eye_position();
                self.camera.add_shake(0.5 * (1.0 - (ear.distance(b.pos) / 90.0).min(1.0)), 0.3);
            }
        }
    }

    /// Keys and one frame of the physics lab.
    fn update_lab(&mut self, dt: f32) {
        if !self.lab.active {
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::KeyT) {
            self.lab.reset(&self.world);
        }
        let aim = self.pick_ground();
        if let Some(at) = self.lab.controls(&self.input, aim) {
            self.explode(at);
        }
        let ray = self.cursor_ray();
        let hands = self.player.alive && !self.menu.open && !(self.camera.is_fps() && self.player.leans(&self.input));
        if hands {
            self.lab.look(ray.origin, ray.dir, self.camera.is_fps(), self.player.position);
        } else {
            self.lab.desks.aimed = None;
        }
        if self.input.is_key_just_pressed(KeyCode::KeyE) {
            if let Some((desk, action)) = self.lab.desks.aimed {
                self.lab.press(desk, action);
            }
        }
        self.answer_lab();
        self.lab.update(dt, self.player.alive.then(|| (self.player.world_pos(), self.player.radius)));
    }

    /// What the buttons of the lab asked for: its noise, an explosion or a trip.
    fn answer_lab(&mut self) {
        let asked = std::mem::take(&mut self.lab.desks.requests);
        if let Some(at) = asked.click {
            self.sound.play(Sfx::StepMetal, at);
        }
        if let Some((at, power)) = asked.boom {
            self.lab.set_blast_scale(power);
            self.explode(at);
            self.lab.set_blast_scale(1.0);
        }
        self.haul.strength = self.lab.desks.dial(lab::stations::GRAB);
        if asked.tidy {
            self.haul.thing = None;
            self.world.put_back();
            self.nav.rebuild(&self.world);
            self.world_changed = true;
        }
        if let Some(at) = asked.trip {
            self.player.position = at;
            self.player.yaw = std::f32::consts::PI;
            (self.camera.fps_yaw, self.camera.fps_pitch) = (self.player.yaw, -0.2);
            self.player.land();
        }
    }

    pub fn explode(&mut self, at: Vec3) {
        self.detonate(at, BLAST_RADIUS, BLAST_DAMAGE);
    }

    fn note_fallen(&mut self, boxes: &[(Vec2, Vec2)]) {
        for &(lo, hi) in boxes {
            self.nav.touch(&self.world, lo, hi);
            self.world.changes.note(lo, hi);
        }
        if !boxes.is_empty() {
            self.world_changed = true;
        }
    }

    fn topple_blast(&mut self, at: Vec3, radius: f32, damage: f32) {
        let mut boxes = [(Vec2::ZERO, Vec2::ZERO); 16];
        let mut n = 0usize;
        let (sound, effects) = (&mut self.sound, &mut self.effects);
        self.world.blast_props(at, radius, damage, |lo, hi, kind, base| {
            if n < boxes.len() {
                boxes[n] = (lo, hi);
                n += 1;
            }
            sound.play(if kind.is_wood() { Sfx::HitWood } else { Sfx::HitMetal }, base);
            if !kind.is_wood() {
                effects.spawn_sparks(base + Vec3::Y * 0.6, Vec2::Y, 6);
            }
        });
        self.note_fallen(&boxes[..n]);
    }

    pub fn topple_near(&mut self, center: Vec2, radius: f32) -> usize {
        let mut boxes = [(Vec2::ZERO, Vec2::ZERO); 16];
        let mut n = 0usize;
        let (sound, effects) = (&mut self.sound, &mut self.effects);
        let count = self.world.topple_near(center, radius, |lo, hi, kind, base| {
            if n < boxes.len() {
                boxes[n] = (lo, hi);
                n += 1;
            }
            sound.play(if kind.is_wood() { Sfx::HitWood } else { Sfx::HitMetal }, base);
            if !kind.is_wood() {
                effects.spawn_sparks(base + Vec3::Y * 0.6, Vec2::Y, 6);
            }
        });
        self.note_fallen(&boxes[..n]);
        count
    }

    fn ram_props(&mut self) {
        let mut boxes = [(Vec2::ZERO, Vec2::ZERO); 16];
        let mut n = 0usize;
        let mut loudest: Option<Vec3> = None;
        for i in 0..self.vehicles.list.len() {
            let v = &self.vehicles.list[i];
            if !v.kind.rolls() || v.overturned() || v.hp <= 0.0 {
                continue;
            }
            let vel3 = v.velocity();
            let vel = Vec2::new(vel3.x, vel3.z);
            if vel.length_squared() < 2.2 * 2.2 {
                continue;
            }
            let spec = v.spec();
            let ahead = Vec2::new(v.yaw.sin(), v.yaw.cos());
            let front = v.xz() + ahead * (spec.body.2 + 0.35);
            let kilos = v.kilos();
            let (sound, effects) = (&mut self.sound, &mut self.effects);
            let drag = self.world.ram_props(front, spec.body.0 + 0.35, vel, kilos, |lo, hi, kind, base| {
                if n < boxes.len() {
                    boxes[n] = (lo, hi);
                    n += 1;
                }
                loudest = Some(base);
                sound.play(if kind.is_wood() { Sfx::HitWood } else { Sfx::HitMetal }, base);
                if !kind.is_wood() {
                    effects.spawn_sparks(base + Vec3::Y * 0.8, ahead, 8);
                }
            });
            if drag > 0.0 {
                self.vehicles.list[i].slow_by(drag);
            }
        }
        self.note_fallen(&boxes[..n]);
        if let Some(at) = loudest {
            self.noise(at, 22.0);
        }
    }

    fn step_fallen(&mut self, dt: f32) {
        if self.world.fallen.is_empty() {
            return;
        }
        let mut boxes = [(Vec2::ZERO, Vec2::ZERO); 8];
        let mut n = 0usize;
        let mut loudest: Option<(Vec3, f32)> = None;
        let sound = &mut self.sound;
        self.world.step_fallen(
            dt,
            |k| {
                if k.speed > 1.4 {
                    if loudest.is_none_or(|l| k.speed > l.1) {
                        loudest = Some((k.at, k.speed));
                    }
                    sound.play(if k.wood { Sfx::HitWood } else { Sfx::HitMetal }, k.at);
                }
            },
            |lo, hi| {
                if n < boxes.len() {
                    boxes[n] = (lo, hi);
                    n += 1;
                }
            },
        );
        self.note_fallen(&boxes[..n]);
        if let Some((at, speed)) = loudest {
            self.noise(at, (speed * 2.5).min(24.0));
        }
        // Falling trunks and poles can crush hostiles standing underneath.
        for i in 0..self.world.fallen.len() {
            let f = &self.world.fallen[i];
            if f.still || f.struck || f.angle < 0.65 || f.omega < 0.7 {
                continue;
            }
            let (mid, tip, dir, speed, mass) = (
                f.point_along(0.48),
                f.point_along(0.78),
                f.dir,
                f.omega * f.length * 0.55,
                f.mass.min(180.0),
            );
            let mut hit_at = None;
            for sample in [mid, tip] {
                let p = Vec2::new(sample.x, sample.z);
                if self.zombies.find_nearest_alive(p, 2.0).is_some_and(|z| self.zombies.gap(z, p) < 0.95 && self.zombies.level_at(z, sample)) {
                    hit_at = Some(sample);
                    break;
                }
            }
            if let Some(at) = hit_at {
                self.crush(at, dir * speed, 1.0, mass);
                self.world.fallen[i].struck = true;
            }
        }
    }

    fn detonate(&mut self, at: Vec3, radius: f32, damage: f32) {
        self.noise(at, senses::EXPLOSION);
        self.nav.tactical.stamp_blast(Vec2::new(at.x, at.z), radius * 1.4, 140);
        self.rouse_parked(at, radius);
        self.vehicles.blast(at, radius, damage);
        self.lab.blast(at);
        self.limp.blast(at, radius);
        self.break_glass(at, radius * 1.6);
        self.ruins.blast(at, radius, damage);
        self.topple_blast(at, radius, damage);
        self.hazards.jolt(at, radius, &self.world);
        self.gadgets.jolt(at, radius, damage);
        self.crowd.alarm(Vec2::new(at.x, at.z), SHOT_ALARM * 1.5);
        self.dday.blast(at, radius);
        if self.flak.blast(at, radius + 1.5) > 0 {
            self.ordnance.explosion(at, 1.4);
            self.player.add_reward(80, 60);
        }
        self.effects.spawn_explosion(at);
        self.sound.play(Sfx::Boom, at);
        let near = 1.0 - (at.distance(self.player.world_pos()) / 30.0).min(1.0);
        self.camera.add_shake(0.45 * near, 0.25);
        self.blast_growths(at, radius, damage);
        self.zombies.blast(at, radius, damage, &self.world, &mut self.flame_hits_buf);
        // Explosions can also ignite surviving allies and the unarmored player nearby.
        let blast_xz = Vec2::new(at.x, at.z);
        for ally in &mut self.allies.allies {
            if ally.is_up() && ally.seat.is_none() && ally.pos.distance(blast_xz) < radius * 0.80 && self.world.in_sight(at + Vec3::Y * 0.3, ally.feet() + Vec3::Y * 1.0) {
                ally.harm.status.ignite();
            }
        }
        if self.player.alive && !self.suit.on && self.player.aboard.is_none() && self.player.position.distance(blast_xz) < radius * 0.75 && self.world.in_sight(at + Vec3::Y * 0.3, self.player.world_pos() + Vec3::Y * 1.0) {
            self.player.harm.status.ignite();
        }
        for i in 0..self.flame_hits_buf.len() {
            let hit = self.flame_hits_buf[i];
            if hit.killed {
                let (g, xp) = Self::kill_reward(hit.kind);
                self.player.add_reward(g, xp);
                self.sound.hit(hit.pos, hit.kind, true, self.world.map_id, true);
            }
        }
    }

    /// A stun grenade goes off: a flash and a bang that wound nobody.
    fn stun(&mut self, at: Vec3) {
        const RADIUS: f32 = 9.0;
        const SECONDS: f32 = 5.0;
        let at = at + Vec3::Y * 0.5;
        self.noise(at, senses::EXPLOSION);
        self.ordnance.flash(at + Vec3::Y, 30.0, 1.0);
        self.effects.spawn_sparks(at, Vec2::Y, 10);
        self.sound.play(Sfx::Boom, at);
        self.zombies.daze(at, RADIUS, SECONDS, &self.world);
        // Whoever threw it had better look away.
        let eye = self.player.eye_world_pos();
        let to = at - eye;
        let d = to.length();
        if self.player.alive && self.camera.is_fps() && d < RADIUS && to.normalize_or(Vec3::Y).dot(self.camera.fps_forward()) > 0.3 && self.world.seen(eye, at) {
            self.effects.dazzle = 2.4 * (1.0 - 0.6 * d / RADIUS);
        }
    }

    /// A flash and a bang: whoever sees it reels for a while.
    fn bang(&mut self, at: Vec3, radius: f32) {
        self.zombies.stun(at, radius, FLASH_TIME, &self.world);
        self.ordnance.explosion(at + Vec3::Y * 0.4, 0.25);
        self.sound.play(Sfx::Boom, at);
        self.noise(at, senses::EXPLOSION * 0.6);
        self.flash = Some((at + Vec3::Y * 0.8, 1.0));
        let near = 1.0 - (at.distance(self.player.world_pos()) / 14.0).min(1.0);
        self.camera.add_shake(0.30 * near, 0.2);
    }

    /// Hits of the grenades of the enemy that went off in this frame.
    fn feel_blasts(&mut self) {
        for b in self.munitions.blasts.iter().filter(|b| b.foe) {
            let (radius, damage, _) = b.round.blast();
            for (k, p) in self.prey.iter().enumerate() {
                let feet = Vec3::new(p.pos.x, terrain_height(p.pos.x, p.pos.y) + p.height, p.pos.y);
                let d = (feet + Vec3::Y * 0.8).distance(b.pos) - p.radius;
                if d > radius || !self.world.in_sight(b.pos + Vec3::Y * 0.25, feet + Vec3::Y * p.tall * 0.7) {
                    continue;
                }
                let kept = 1.0 - (d / radius).clamp(0.0, 1.0);
                self.bites.push(Bite { prey: k, damage: damage * FOE_BLAST * kept, infected: false });
            }
        }
    }

    /// A bolt of plasma lands: blinding ion detonation that sears everything in its radius.
    fn burn(&mut self, at: Vec3, radius: f32, damage: f32) {
        self.effects.spawn_plasma(at);
        self.hazards.torch(Vec2::new(at.x, at.z), radius, &self.world);
        self.warm_vehicles(at, radius * 0.5, 0.25);
        if let Some(town) = &mut self.world.town {
            town.heat_fire(at, radius.max(2.0), 0.45);
        }
        self.sound.play(impact_sfx(self.world.impact_material(at)), at);
        let near = 1.0 - (at.distance(self.player.world_pos()) / 18.0).min(1.0);
        if near > 0.05 {
            self.camera.add_shake(0.24 * near, 0.14);
        }
        self.zombies.blast(at, radius, damage, &self.world, &mut self.flame_hits_buf);
        // Explosions can also ignite surviving allies and the unarmored player nearby.
        let blast_xz = Vec2::new(at.x, at.z);
        for ally in &mut self.allies.allies {
            if ally.is_up() && ally.seat.is_none() && ally.pos.distance(blast_xz) < radius * 0.80 && self.world.in_sight(at + Vec3::Y * 0.3, ally.feet() + Vec3::Y * 1.0) {
                ally.harm.status.ignite();
            }
        }
        if self.player.alive && !self.suit.on && self.player.aboard.is_none() && self.player.position.distance(blast_xz) < radius * 0.75 && self.world.in_sight(at + Vec3::Y * 0.3, self.player.world_pos() + Vec3::Y * 1.0) {
            self.player.harm.status.ignite();
        }
        let mut killed = false;
        for i in 0..self.flame_hits_buf.len() {
            let hit = self.flame_hits_buf[i];
            let out = Vec2::new(hit.pos.x - at.x, hit.pos.z - at.z).normalize_or(Vec2::Y);
            let bkind = effects::BloodKind::of_hostile(hit.kind, hit.xeno);
            self.effects.spawn_hit_kind(hit.pos, out, hit.killed, false, bkind);
            self.project_splatter(hit.pos, Vec3::new(out.x, 0.1, out.y), hit.killed, bkind);
            self.sound.hit(hit.pos, hit.kind, hit.killed, self.world.map_id, true);
            if hit.killed {
                killed = true;
                let (g, xp) = Self::kill_reward(hit.kind);
                self.player.add_reward(g, xp);
            }
        }
        if !self.flame_hits_buf.is_empty() {
            self.effects.trigger_hit_marker(killed, false);
        }
    }

    pub fn spawn_drone(&mut self, kind: DroneKind) -> bool {
        self.drones.spawn(kind, self.player.world_pos())
    }

    /// Turns the first-person view, up to almost straight above.
    fn look(&mut self, dx: f32, dy: f32) {
        // Same feel as `TacticalCamera::fps_look`, which stops at 66 degrees.
        const SENSITIVITY: f32 = 0.0022;
        let c = &mut self.camera;
        let zoom = (70.0 + (c.sight_fov - 70.0) * c.sights) / 70.0;
        let pitch = (c.fps_pitch - dy * SENSITIVITY * zoom).clamp(-1.15, FPS_LOOK_UP);
        c.fps_look(dx, 0.0);
        c.fps_pitch = pitch;
    }

    /// Meters that the fog moves back so that zooming out does not hide the battle.
    fn haze_push(&self) -> f32 {
        if self.camera.is_fps() || self.camera.cinematic.is_some() { 0.0 } else { (self.camera.distance - 40.0).max(0.0) }
    }

    /// Middle of the selected soldiers and vehicles, the player's included.
    fn selected_center(&self) -> Option<Vec2> {
        let (mut sum, mut n) = self.allies.selected_center();
        if self.player_selected && self.player.alive {
            (sum, n) = (sum + self.player.position, n + 1.0);
        }
        for v in self.vehicles.selected() {
            (sum, n) = (sum + self.vehicles.list[v].xz(), n + 1.0);
        }
        (n > 0.0).then(|| sum / n)
    }

    /// F makes the command view follow what is selected, until the view is moved by hand.
    fn track_selected(&mut self, dt: f32) {
        if self.input.is_key_just_pressed(KeyCode::KeyF) {
            self.tracking = !self.tracking;
        }
        let Some(at) = self.selected_center().filter(|_| self.tracking) else {
            self.tracking = false;
            return;
        };
        let k = 1.0 - (-8.0 * dt).exp();
        self.focus.x += (at.x - self.focus.x) * k;
        self.focus.z += (at.y - self.focus.z) * k;
        self.zoom_to = None;
    }

    /// The next way of following, or with `far` the next distance at which they come.
    fn change_following(&mut self, far: bool) {
        use squad::follow::{Follow, REACHES};
        let q = &mut self.allies.squad;
        q.chosen = true;
        if far {
            q.reach = REACHES.into_iter().find(|r| *r > q.reach + 0.1).unwrap_or(REACHES[0]);
            q.follow = Follow::Bounds;
        } else {
            q.follow = q.follow.next();
        }
        let mut text = wiel_engine::font::StackText::<64>::new();
        use std::fmt::Write;
        let _ = match q.follow {
            Follow::Close => write!(text, "SQUAD: FOLLOWS STEP BY STEP"),
            Follow::Bounds => write!(text, "SQUAD: KEEPS ITS COVER UP TO {:.0} M", q.reach),
            Follow::Stay => write!(text, "SQUAD: STAYS ( F3 CALLS IT )"),
        };
        self.editor.say(text.as_str());
        self.sound.click();
    }

    /// C or Enter takes direct control of the selected unit. The rest of the selection goes along.
    fn take_control(&mut self, direct: bool) {
        if (!direct && !self.input.is_key_just_pressed(KeyCode::Enter)) || self.player.is_dead() || self.player.airborne || self.vehicles.driving.is_some() || self.cabin.is_some() {
            return;
        }
        let command = self.camera.is_command();
        let picked = self.vehicles.selected().next().filter(|_| command);
        if let Some(v) = picked.filter(|_| self.player.alive) {
            self.vehicles.halt_selected();
            self.allies.split_group();
            self.toggle_command();
            self.drive_vehicle(v);
            return;
        }
        let stays = command && self.player_selected && self.player.alive;
        let Some(center) = self.selected_center() else { return };
        // C uses rank then proximity. Enter keeps the original center preference.
        let rank = |hero: bool, outfit| if !direct { 0 } else if hero { 2 } else {
            u8::from(matches!(outfit, soldier::Outfit::Officer | soldier::Outfit::OfficerF))
        };
        let chosen = self.allies.allies.iter().enumerate()
            .filter(|(_, a)| a.selected && a.is_up() && a.seat.is_none() && a.climbing.is_none() && a.boarding.is_none())
            .min_by(|(_, a), (_, b)| rank(b.kit.role.is_none(), b.outfit).cmp(&rank(a.kit.role.is_none(), a.outfit))
                .then_with(|| a.pos.distance_squared(center).total_cmp(&b.pos.distance_squared(center))))
            .map(|(i, a)| (i, rank(a.kit.role.is_none(), a.outfit)));
        if let Some((i, _)) = chosen.filter(|&(_, r)| !stays || r > rank(self.player.role.is_none(), self.player.outfit)) {
            self.set_down();
            self.player.trade_places(&mut self.allies.allies[i]);
            self.allies.allies[i].selected = stays;
        } else if !stays {
            return;
        }
        if direct {
            self.allies.squad.follow = squad::follow::Follow::Close;
        }
        self.allies.split_group();
        self.player_order = None;
        if command {
            self.toggle_command();
            self.zoom = 14.0;
            self.camera.distance = 14.0;
            self.camera.pitch = 0.6;
        }
        if direct {
            self.shoulder_off();
            self.camera.fps_pitch = 0.0;
        }
        self.camera.yaw = self.player.yaw + std::f32::consts::PI;
        self.camera.fps_yaw = self.player.yaw;
        self.camera.target = self.player.world_pos() + Vec3::Y * 0.9;
        self.camera.set_fps_eye(self.player.eye_world_pos());
    }

    fn turn_wheel(&mut self) {
        let notches = self.input.scroll_delta;
        self.zoom = wheel_zoom(self.zoom, notches);
        if self.camera.is_command() {
            let m = self.input.mouse_pos;
            let ray = self.camera.screen_to_ray(m.x, m.y, self.screen_w, self.screen_h);
            self.zoom_to = (notches > 0.0).then(|| ray.intersect_ground_y(self.focus.y)).flatten().map(|p| Vec2::new(p.x, p.z));
        }
    }

    /// Whatever else moved the camera decides the new focus and zoom of the command view.
    fn sync_command_view(&mut self) {
        if self.camera.target.distance(self.placed) > 1e-3 {
            (self.focus, self.zoom_to) = (self.camera.target, None);
        }
        if (self.camera.distance - self.reined).abs() > 1e-4 {
            self.zoom = self.camera.distance;
        }
        (self.placed, self.reined) = (self.camera.target, self.camera.distance);
    }

    /// The command view turns around its focus. Below `LOW_VIEW` it stays in place and looks up.
    fn turn_command_view(&mut self, dyaw: f32, dpitch: f32) {
        self.sync_command_view();
        let c = &mut self.camera;
        let before = view_back(c.yaw, LOW_VIEW);
        c.yaw += dyaw;
        if c.pitch < LOW_VIEW {
            let slide = (before - view_back(c.yaw, LOW_VIEW)) * c.distance;
            self.focus += slide;
        }
        c.pitch = (c.pitch + dpitch).clamp(LOOK_UP, 1.35);
    }

    fn place_command_view(&mut self, dt: f32) {
        self.sync_command_view();
        self.zoom = self.zoom.clamp(COMMAND_NEAR, self.camera.command_reach);
        let now = self.camera.distance;
        let mut d = now + (self.zoom - now) * (1.0 - (-12.0 * dt).exp());
        if (d - self.zoom).abs() < 0.01 {
            d = self.zoom;
        }
        // What is under the cursor stays there while the view closes in.
        if let Some(at) = self.zoom_to {
            let k = (d / now.max(0.1)).min(1.0);
            let limit = Vec2::splat(self.camera.reach);
            let f = (at + (Vec2::new(self.focus.x, self.focus.z) - at) * k).clamp(-limit, limit);
            (self.focus.x, self.focus.z) = (f.x, f.y);
            if d == self.zoom {
                self.zoom_to = None;
            }
        }
        let floor = terrain_height(self.focus.x, self.focus.z).max(0.0) + 0.9 + self.storey.map_or(0.0, |k| k as f32 * crate::game::models::town::STOREY);
        self.focus.y += (floor - self.focus.y) * (1.0 - (-8.0 * dt).exp());
        let c = &mut self.camera;
        let mut eye = self.focus + view_back(c.yaw, c.pitch.max(LOW_VIEW)) * d;
        eye.y = eye.y.max(terrain_height(eye.x, eye.z) + 0.6);
        c.distance = d;
        c.target = eye - view_back(c.yaw, c.pitch) * d;
        (self.placed, self.reined) = (c.target, d);
    }

    /// Behind the vehicle at the wheel. Below `RIDE_VIEW` the camera stays where it is and turns up, or
    /// it would sink into the vehicle.
    fn follow_vehicle(&mut self, v: usize, dt: f32) {
        const RIDE_VIEW: f32 = 0.12;
        let car = &self.vehicles.list[v];
        // Over the roof of a car, which would cover the way ahead
        let height = if car.kind.rolls() { car.roof() + 0.5 } else { 0.9 };
        let base = if car.kind.rolls() { car.pos } else { self.player.world_pos() };
        self.chase = self.chase.lerp(base + Vec3::Y * height, 1.0 - (-8.0 * dt).exp());
        let (yaw, pitch) = (self.camera.yaw, self.camera.pitch);
        self.camera.target = self.chase;
        self.camera.pitch = pitch.max(RIDE_VIEW);
        self.rein_camera(0.0, dt);
        self.camera.pitch = pitch;
        self.camera.target = self.chase + (view_back(yaw, pitch.max(RIDE_VIEW)) - view_back(yaw, pitch)) * self.camera.distance;
    }

    /// Moves the camera to the distance chosen with the wheel. Brings it closer when the view drops to the horizon or looks up, so it
    /// stays over the ground and out of the walls. `up` is 1 with the view all the way down.
    fn rein_camera(&mut self, up: f32, dt: f32) {
        // Somebody else moved it: that is the new distance to come back to.
        if (self.camera.distance - self.reined).abs() > 1e-4 {
            self.zoom = self.camera.distance;
        }
        self.zoom = self.zoom.clamp(CHASE_ZOOM.0, CHASE_ZOOM.1);
        let (mut goal, mut limit) = (self.zoom, f32::MAX);
        // So are those of TOWN for whoever is out in the street; inside, the floors above are taken away.
        let feet = self.player.world_pos();
        let outdoors = self.world.town.as_ref().is_some_and(|t| t.inside(feet).is_none());
        // Between the buildings of BIG CITY the walls are in the way from any height.
        if (self.camera.pitch < LOW_VIEW || self.world.city.is_some() || outdoors || voyage::on_deck(self.camera.target)) && self.vehicles.driving.map_or(true, |v| self.vehicles.list[v].kind.rolls()) {
            // The wheel still counts, on a shorter scale.
            goal += (goal.min(4.0 + 0.15 * goal) - goal) * up;
            let sin = self.camera.pitch.sin();
            let back = view_back(self.camera.yaw, self.camera.pitch);
            if let Some((t, _)) = self.world.trace(self.camera.target, back, self.camera.distance.max(goal) + 0.4) {
                limit = (t - 0.4).max(0.8);
            }
            // At a shallow angle a margin along the view is almost no height.
            let at = self.camera.target;
            if sin < 0.0 {
                limit = limit.min(((at.y - terrain_height(at.x, at.z) - 0.35) / -sin).max(0.8));
            }
        }
        let now = self.camera.distance;
        let eased = now + (goal - now) * (1.0 - (-12.0 * dt).exp());
        // Eased toward the goal, but never through the ground or a wall
        self.camera.distance = if (eased - goal).abs() < 0.01 { goal } else { eased }.min(limit);
        self.reined = self.camera.distance;
    }

    /// In the command view X and Z are for the selected soldiers, unless a vehicle is selected too.
    fn commands_postures(&self) -> bool {
        (self.camera.is_command() || self.pointing.on) && (self.player_selected || self.allies.selected_count() > 0) && self.vehicles.selected().next().is_none()
    }

    /// The selected soldiers take a posture; if all of them have it already, they get up.
    pub fn posture_selected(&mut self, stance: Stance) {
        let lead = self.player_selected && self.player.alive && self.player.aboard.is_none();
        let all = self.allies.allies.iter().filter(|a| a.selected).all(|a| a.stance == stance) && (!lead || self.player.stance == stance);
        let stance = if all { Stance::Standing } else { stance };
        self.allies.command_stance_selected(stance);
        if lead {
            (self.player.stance, self.player_run) = (stance, false);
        }
    }

    /// The selected soldiers go at a walk, or at a run again if all of them walked.
    pub fn walk_selected(&mut self) {
        let lead = self.player_selected && self.player.alive && self.player.aboard.is_none();
        let all = self.allies.allies.iter().filter(|a| a.selected).all(|a| a.walk) && (!lead || self.player.walking);
        self.allies.allies.iter_mut().filter(|a| a.selected).for_each(|a| (a.walk, a.run) = (!all, false));
        if lead {
            (self.player.walking, self.player_run) = (!all, false);
        }
    }

    /// X kneels and Z lies down, unless a vehicle at hand uses those keys.
    fn update_stance(&mut self) {
        if self.commands_postures() {
            for (key, stance) in [(KeyCode::KeyX, Stance::Crouched), (KeyCode::KeyZ, Stance::Prone)] {
                if self.input.is_key_just_pressed(key) {
                    self.posture_selected(stance);
                }
            }
            if self.input.is_key_just_pressed(KeyCode::CapsLock) {
                self.walk_selected();
            }
            return;
        }
        if self.camera.is_command() || self.cabin.is_some() || self.vehicles.driving.is_some() || self.vehicles.near(self.player.position, &self.world).is_some() {
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::KeyX) {
            self.player.toggle_stance(Stance::Crouched);
        }
        if self.input.is_key_just_pressed(KeyCode::KeyZ) {
            self.player.toggle_stance(Stance::Prone);
        }
    }

    /// Blows and hand grenades of the player. With soldiers selected F is an order to them.
    fn update_close_combat(&mut self, aim: Option<Vec3>) {
        let at = self.player.position;
        if self.vehicles.driving.is_some() || self.cabin.is_some() || self.player.hands_full() {
            return;
        }
        let squad = self.allies.selected_count() > 0;
        let close = self.zombies.find_nearest_alive(at, 4.0).filter(|&i| self.zombies.gap(i, at) < MELEE_REACH && self.zombies.level_at(i, self.player.world_pos()));
        let blow = if self.camera.is_command() {
            // Nobody holds its hand: it defends itself like the rest of the squad.
            close.is_some_and(|i| self.zombies.gap(i, at) < MELEE_ALARM)
        } else {
            self.input.is_key_just_pressed(KeyCode::KeyF) && !(squad && self.camera.is_fps())
        };
        if blow && self.player.melee() {
            // Toward whoever is on top of the player, or else straight ahead.
            let ahead = self.player.forward_xz();
            let dir = close.map(|i| (self.zombies.position(i) - at).normalize_or(ahead)).filter(|d| self.camera.is_command() || d.dot(ahead) > 0.0).unwrap_or(ahead);
            self.sound.swing(self.player.eye_world_pos());
            if self.strike(self.player.world_pos(), dir, MELEE_REACH, Player::MELEE_DAMAGE * self.player.damage_multiplier()) {
                self.camera.add_shake(0.12, 0.10);
            }
        }
        if !self.input.is_key_just_pressed(KeyCode::KeyG) || self.camera.is_command() {
            return;
        }
        if self.input.is_key_down(KeyCode::ControlLeft) || self.input.is_key_down(KeyCode::ControlRight) {
            self.player.next_grenade();
            self.sound.play(Sfx::Click, self.player.eye_world_pos());
            return;
        }
        if let Some(round) = self.player.throw_grenade().map(Round::of) {
            let ahead = self.player.forward_xz();
            let from = self.player.eye_world_pos() + Vec3::new(ahead.x, 0.0, ahead.y) * 0.35;
            let vel = match aim {
                Some(p) if !self.camera.is_fps() => round.lob(from, Vec3::new(p.x, terrain_height(p.x, p.z), p.z)),
                _ => (self.camera.fps_forward() + Vec3::Y * 0.22).normalize() * round.speed(),
            };
            self.munitions.launch(round, from, vel);
            self.sound.swing(from);
        }
    }

    /// Resolves a blow: damage, push, blood and reward. Returns whether it hit anybody.
    fn strike(&mut self, from: Vec3, dir: Vec2, reach: f32, damage: f32) -> bool {
        // From a kick to a car.
        let push = Vec3::new(dir.x, 0.25, dir.y) * (damage * 0.6).clamp(35.0, 130.0);
        self.limp.strike(from, dir, reach, push);
        self.zombies.shove(Vec2::new(from.x, from.z), from.y, dir, reach, damage, &mut self.flame_hits_buf);
        for i in 0..self.flame_hits_buf.len() {
            let hit = self.flame_hits_buf[i];
            self.limp.hit(hit.pos, push);
            let bkind = effects::BloodKind::of_hostile(hit.kind, hit.xeno);
            self.effects.spawn_hit_kind(hit.pos, dir, hit.killed, false, bkind);
            self.project_splatter(hit.pos, Vec3::new(dir.x, 0.05, dir.y), hit.killed, bkind);
            self.sound.hit(hit.pos, hit.kind, hit.killed, self.world.map_id, false);
            if hit.killed {
                let (g, xp) = Self::kill_reward(hit.kind);
                self.player.add_reward(g, xp);
            }
        }
        !self.flame_hits_buf.is_empty()
    }

    /// Door of a kit in front of the player.
    fn door_ahead(&self) -> Option<(usize, usize)> {
        let eye = self.player.world_pos() + Vec3::Y * 1.55;
        let look = if self.camera.is_fps() { self.camera.fps_forward() } else { Vec3::new(self.player.yaw.sin(), 0.0, self.player.yaw.cos()) };
        self.kits.door_at(eye, look)
    }

    /// EFFECTS LAB: `O` sets off the next explosion, `U` stops them or lets them go on.
    fn run_effects_lab(&mut self, dt: f32) {
        if !self.effects_lab.active {
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::KeyU) {
            self.effects_lab.by_hand = !self.effects_lab.by_hand;
        }
        let now = if self.input.is_key_just_pressed(KeyCode::KeyO) { Some(self.effects_lab.next()) } else { self.effects_lab.update(dt) };
        if let Some(bay) = now {
            self.blow_bay(bay);
        }
    }

    /// Only to look at: it hurts nobody.
    fn blow_bay(&mut self, bay: usize) {
        let at = effects_lab::EffectsLab::blow(bay, &mut self.ordnance);
        self.sound.play(Sfx::Boom, at);
    }

    /// Doors and glass of the kits: `E` opens or shuts, `L` puts the glass back.
    fn use_kits(&mut self, dt: f32) {
        if self.model_lab.active && self.input.is_key_just_pressed(KeyCode::KeyE) {
            if let Some(door) = self.door_ahead() {
                self.kits.work(door);
                self.sound.play(Sfx::StepMetal, self.player.world_pos() + Vec3::Y);
            }
        }
        if self.model_lab.active && self.input.is_key_just_pressed(KeyCode::KeyL) {
            self.kits.mend();
        }
        self.kits.update(dt, &mut self.world);
    }

    /// What the organism and the bullets hit this frame in CHIMERA OUTBREAK, on the glass.
    fn knock_glass(&mut self) {
        while let Some(k) = self.amoeba.knocks.pop() {
            for vehicle in &mut self.amoeba.convoy {
                if let Some(pane) = vehicle.hit_glass(k) {
                    shatter(&mut self.effects, &mut self.sound, pane);
                }
            }
            match k {
                amoeba::Knock::Blow { at, radius } => self.break_glass(at, radius),
                amoeba::Knock::Shot { from, dir, reach } => {
                    self.effects.spawn_tracer(from, from + dir * reach, false);
                    self.kits.shoot(from, dir, reach, |c| shatter(&mut self.effects, &mut self.sound, c));
                    self.world.shoot_windows(from, dir, reach, |c| shatter(&mut self.effects, &mut self.sound, c));
                }
            }
        }
    }

    /// Breaks the panes of the kits, and the windows of the valley, closer than `radius` to `at`.
    pub fn break_glass(&mut self, at: Vec3, radius: f32) {
        self.kits.blast(at, radius, |c| shatter(&mut self.effects, &mut self.sound, c));
        self.world.blast_windows(at, radius, |c| shatter(&mut self.effects, &mut self.sound, c));
    }

    /// Traces a bullet, applies its damage, effects and reward. `muzzle` is where the tracer starts.
    fn project_splatter(&mut self, hit_pos: Vec3, dir: Vec3, heavy: bool, kind: effects::BloodKind) {
        use rand::Rng as _;
        let mut rng = crate::game::dice::dice();
        let fwd = dir.normalize_or(Vec3::Z);
        let right = fwd.cross(Vec3::Y).normalize_or(Vec3::X);
        let rays = if heavy { 4 } else { 2 };
        let max_dist = if heavy { 4.4 } else { 3.0 };
        for r in 0..rays {
            let spread_x = if r == 0 { 0.0 } else { rng.gen_range(-0.42..0.42) };
            let spread_y = rng.gen_range(-0.22..0.18);
            let ray_dir = (fwd + right * spread_x + Vec3::Y * spread_y).normalize_or(fwd);
            if let Some((t, Surface::Wall | Surface::Metal)) = self.world.trace(hit_pos, ray_dir, max_dist) {
                let wall_at = hit_pos + ray_dir * (t - 0.03).max(0.0);
                let normal = Vec3::new(-ray_dir.x, 0.05, -ray_dir.z).normalize_or(-ray_dir);
                let radius = if heavy { rng.gen_range(0.45..0.85) } else { rng.gen_range(0.24..0.48) };
                self.effects.splatter_wall(wall_at, normal, radius, kind);
            }
        }
        // Glossy reflective 3D liquid blood / acid / oil pools on the floor!
        // Heavy hits (kills/headshots) seep into a wide expanding death pool + exit-wound streak;
        // non-lethal hits still leave a crisp directional wet splatter so every shot looks liquid.
        let gy = terrain_height(hit_pos.x, hit_pos.z);
        if (hit_pos.y - gy).abs() < 3.0 {
            let dir_xz = Vec2::new(fwd.x, fwd.z).normalize_or(Vec2::Y);
            if heavy {
                let pool_r = match kind {
                    effects::BloodKind::MachineOil => rng.gen_range(0.85..1.25),
                    effects::BloodKind::AlienAcid => rng.gen_range(0.85..1.30),
                    _ => rng.gen_range(0.95..1.45),
                };
                self.gore.stain_pool(Vec3::new(hit_pos.x, gy, hit_pos.z), pool_r, kind);
                let behind = hit_pos + Vec3::new(dir_xz.x, 0.0, dir_xz.y) * rng.gen_range(0.85..1.75);
                let bgy = terrain_height(behind.x, behind.z);
                if (bgy - gy).abs() < 1.0 {
                    self.gore.stain_splatter(Vec3::new(behind.x, bgy, behind.z), rng.gen_range(0.45..0.78), dir_xz, kind);
                }
            } else {
                let spot = hit_pos + Vec3::new(dir_xz.x, 0.0, dir_xz.y) * rng.gen_range(0.25..0.85);
                let sgy = terrain_height(spot.x, spot.z);
                if (sgy - gy).abs() < 1.0 {
                    self.gore.stain_splatter(Vec3::new(spot.x, sgy, spot.z), rng.gen_range(0.30..0.52), dir_xz, kind);
                }
            }
        }
        if heavy {
            // Close-quarters kill/headshot splashes EBT blood droplets onto the camera lens!
            let cam_d2 = hit_pos.distance_squared(self.camera.eye_position());
            if cam_d2 < 5.5 * 5.5 {
                let proximity = (1.0 - cam_d2.sqrt() / 5.5).clamp(0.25, 1.0);
                self.effects.spawn_screen_blood(if proximity > 0.6 { 5 } else { 3 }, proximity, kind);
            }
        }
    }

    fn fire_bullet(&mut self, muzzle: Vec3, origin: Vec3, dir: Vec3, range: f32, damage: f32, weapon: Option<WeaponKind>, emit_muzzle: bool) -> Option<BulletHit> {
        let dir_xz = Vec2::new(dir.x, dir.z).normalize_or(Vec2::Y);
        let plasma = weapon == Some(WeaponKind::Plasma);
        if emit_muzzle {
            self.effects.spawn_weapon_muzzle(muzzle, dir, weapon.unwrap_or(WeaponKind::AssaultRifle));
        }
        let stop = self.world.trace(origin, dir, range);
        let near = stop.map_or(range, |s| s.0);
        // Low walls take the bullets that come under their top.
        let stop = self.world.trace_low(origin, dir, near).map(|t| (t, Surface::Wall)).or(stop);
        let near = stop.map_or(range, |s| s.0);
        let mut vehicle = self.vehicles.trace(origin, dir, near);
        let stop = vehicle.map(|(_,t)| (t, Surface::Metal)).or(stop);
        let near = stop.map_or(range, |s| s.0);
        let stop = self.world.trace_traffic(origin, dir, near).map(|t| (t, Surface::Metal)).or(stop);
        let reach = stop.map_or(range, |(t, _)| t);
        self.kits.shoot(origin, dir, reach, |c| shatter(&mut self.effects, &mut self.sound, c));
        if let Some(at) = self.lab.shoot(origin, dir, reach, damage) {
            if plasma {
                self.effects.spawn_plasma_tracer(muzzle, at);
            } else {
                self.effects.spawn_tracer(muzzle, at, false);
            }
            let mat = self.world.impact_material(at);
            self.effects.spawn_surface_impact(at, -dir_xz, mat, 5);
            self.sound.play(impact_sfx(mat), at);
            return None;
        }
        // Apply realistic distance falloff if weapon is known.
        let dmg = weapon.map_or(damage, |w| damage * w.falloff_damage(reach.min(range) * 0.5));
        if let Some(hit) = self.zombies.shoot(origin, dir, reach, dmg) {
            self.limp.bullet(hit.pos, dir, dmg);
            self.zombies.suppress_near(muzzle, hit.pos, 0.16);
            self.nav.tactical.stamp_fire(Vec2::new(muzzle.x, muzzle.z), Vec2::new(hit.pos.x, hit.pos.z), 42);
            if plasma {
                self.effects.spawn_plasma_tracer(muzzle, hit.pos);
            } else {
                self.effects.spawn_tracer(muzzle, hit.pos, true);
            }
            let bkind = effects::BloodKind::of_hostile(hit.kind, hit.xeno);
            self.effects.spawn_hit_kind(hit.pos, dir_xz, hit.killed, hit.zone == Zone::Head, bkind);
            self.project_splatter(hit.pos, dir, hit.killed || hit.zone == Zone::Head, bkind);
            self.sound.hit(hit.pos, hit.kind, hit.killed, self.world.map_id, false);
            if hit.killed {
                let (g, xp) = Self::kill_reward(hit.kind);
                self.player.add_reward(g, xp);
            }
            return Some(hit);
        }
        if let Some(at) = self.limp.shoot(origin, dir, reach, dmg) {
            if plasma {
                self.effects.spawn_plasma_tracer(muzzle, at);
            } else {
                self.effects.spawn_tracer(muzzle, at, true);
            }
            let alien_map = matches!(self.world.map_id, MapId::AlienHive | MapId::Terraformation | MapId::HiveWorld | MapId::Chimera | MapId::Vault);
            self.effects.acid_blood = alien_map;
            self.effects.spawn_blood(at, -dir_xz, false);
            self.sound.play(Sfx::HitFlesh, at);
            return None;
        }
        if let Some(at) = self.shoot_growth(origin, dir, reach, dmg) {
            if plasma {
                self.effects.spawn_plasma_tracer(muzzle, at);
            } else {
                self.effects.spawn_tracer(muzzle, at, true);
            }
            self.effects.acid_blood = true;
            self.effects.spawn_blood(at, -dir_xz, false);
            self.sound.play(Sfx::HitFlesh, at);
            return None;
        }
        let end = origin + dir * reach;
        // Promote a parked car only after the shot has cleared all closer targets.
        if vehicle.is_none() && matches!(stop, Some((_, Surface::Wall))) {
            if let Some(car) = vehicles::parked(&self.world, Vec2::new(end.x, end.z), 0.18) {
                if let Some(v) = vehicles::Vehicle::from_parked(&car) {
                    if (end.y - car.pos.y).abs() < v.roof() + 0.1 {
                        vehicle = self.vehicles.take(&car, &mut self.world, &self.allies).map(|i| (i,reach));
                        self.world_changed = true;
                    }
                }
            }
        }
        if let Some((i,_)) = vehicle.filter(|(_,t)| *t == reach) {
            let v = &mut self.vehicles.list[i];
            if let Some(crash) = v.shoot_pane(origin, dir, range) {
                shatter(&mut self.effects, &mut self.sound, crash);
            } else {
                v.strike(end, dir, dmg);
            }
        }
        self.zombies.suppress_near(muzzle, end, 0.14);
        self.nav.tactical.stamp_fire(Vec2::new(muzzle.x, muzzle.z), Vec2::new(end.x, end.z), 32);
        if plasma {
            self.effects.spawn_plasma_tracer(muzzle, end);
        } else {
            self.effects.spawn_tracer(muzzle, end, false);
        }
        match stop {
            Some((_, Surface::Wall)) => {
                // What a drum does when it is hit depends on what it holds.
                let drum = self.hazards.pierce(end, damage, &self.world);
                let mat = if drum { world::ImpactMaterial::Metal } else { self.world.impact_material(end) };
                self.effects.spawn_surface_impact(end, -dir_xz, mat, 7);
                self.chip(end, damage);
                self.sound.play(impact_sfx(mat), end);
            }
            Some((_, Surface::Metal)) => {
                self.effects.spawn_surface_impact(end, -dir_xz, world::ImpactMaterial::Metal, 7);
                self.sound.play(Sfx::HitMetal, end);
            }
            Some((_, Surface::Ground)) => self.effects.spawn_dirt(end),
            None => {}
        }
        None
    }

    /// The window lost the focus: nobody will say when what is down now is let go.
    pub fn release_input(&mut self) {
        let at = self.input.mouse_pos;
        self.input = InputState::new();
        if at != Vec2::ZERO {
            self.input.handle_cursor_moved(at.x, at.y);
        }
    }

    pub fn toggle_command(&mut self) {
        self.turn_held = [KeyCode::KeyQ, KeyCode::KeyE].map(|k| self.input.is_key_down(k));
        self.camera.toggle_command(self.player.world_pos() + Vec3::Y * 0.9);
        self.placed = Vec3::INFINITY;
        self.tracking = false;
        self.player_order = None;
        self.player_selected = self.camera.is_command() && self.vehicles.driving.is_none();
        self.vehicles.select(self.vehicles.driving.filter(|_| self.camera.is_command()), false);
        self.select_drag_start = None;
    }

    /// Keys, arrows and the edges of the screen move the command view; SPACE returns to the player.
    fn pan_command_view(&mut self, dt: f32) {
        const EDGE: f32 = 6.0;
        let key = |a, b| self.input.is_key_down(a) || self.input.is_key_down(b);
        let m = self.input.mouse_pos;
        // A cursor that never moved sits at the corner.
        let edges = m != Vec2::ZERO && !self.editor.active && self.select_drag_start.is_none() && !self.input.right_down && !self.input.middle_down;
        let axis = |plus: bool, minus: bool| plus as i32 as f32 - minus as i32 as f32;
        let step = Vec2::new(
            axis(key(KeyCode::KeyD, KeyCode::ArrowRight) || edges && m.x >= self.screen_w - EDGE, key(KeyCode::KeyA, KeyCode::ArrowLeft) || edges && m.x <= EDGE),
            axis(key(KeyCode::KeyW, KeyCode::ArrowUp) || edges && m.y <= EDGE, key(KeyCode::KeyS, KeyCode::ArrowDown) || edges && m.y >= self.screen_h - EDGE),
        );
        self.sync_command_view();
        if step != Vec2::ZERO {
            let (sin, cos) = self.camera.yaw.sin_cos();
            let step = step.normalize() * self.camera.distance.max(12.0) * 0.85 * dt;
            let reach = self.camera.reach;
            self.focus.x = (self.focus.x + cos * step.x - sin * step.y).clamp(-reach, reach);
            self.focus.z = (self.focus.z - sin * step.x - cos * step.y).clamp(-reach, reach);
            self.zoom_to = None;
            self.tracking = false;
        }
        if self.input.is_key_down(KeyCode::Space) {
            let at = self.player.world_pos() + Vec3::Y * 0.9;
            self.focus = self.focus.lerp(at, 1.0 - (-8.0 * dt).exp());
            self.zoom_to = None;
            self.tracking = false;
        }
    }

    /// What the last frame spent on the blocks of BIG CITY.
    pub fn loading(&self) -> bigcity::Loading {
        self.world.city.as_ref().map_or(Default::default(), |c| c.loading)
    }

    /// Sandbox: the player runs to a point on foot, through the streets, with the camera behind.
    fn run_across(&mut self, dt: f32) -> Option<Drive> {
        let goal = self.crossing?;
        if self.player.position.distance(goal) < 1.5 {
            self.crossing = None;
            println!("[console] crossed: at ({:.1},{:.1})", goal.x, goal.y);
            return None;
        }
        let dir = self.nav.steer(self.player.position, goal);
        self.player.breath = Breath::default();
        self.camera.chase(self.player.yaw, dt);
        Some(Drive { dir, run: true, aim: None, fire: false, aim_sights: false })
    }

    /// In the command view the player's soldier walks to its order and fires at what it sees.
    fn drive_player(&mut self, dt: f32) -> Drive {
        let at = self.player.position;
        let feet = self.player.world_pos();
        let rise = if self.world.town.is_some() || self.player_order_y > 2.0 || self.world.indoors(feet) { (feet.y - self.player_order_y).abs() * 2.0 } else { 0.0 };
        let left = self.player_order.map_or(0.0, |g| g.distance(at).max(rise));
        if left < 0.35 {
            self.player_order = None;
        }
        let through = self.climb_to_order();
        let dir = through.or(self.player_order.map(|g| self.nav.steer_to(feet, Vec3::new(g.x, self.player_order_y, g.y)))).unwrap_or_default();
        let weapon = self.player.inventory.active;
        let muzzle = self.player.world_pos() + Vec3::Y * 1.35;
        let range = weapon.stats().range.min(senses::soldier(weapon).sight.max(28.0));
        let near = if self.world.town.is_some() || self.zombies.closed || self.world.indoors(feet) { self.zombies.find_in_sight(muzzle, range.hypot((feet.y - terrain_height(at.x, at.y)) * 1.5).min(80.0), |p| self.world.in_sight(muzzle, p)) } else { self.zombies.find_nearest_alive(at, range) };
        let aim = near.map(|i| self.zombies.aim_point(i, Zone::Torso)).filter(|&p| {
            let to = p - muzzle;
            let d = to.length().max(0.01);
            !matches!(self.world.trace(muzzle, to / d, d - 0.6), Some((_, Surface::Wall)))
        });
        // On its knees or on the ground it goes on like that, unless it was told to run.
        let run = left > 0.35 && self.player_run;
        // Aim down sights when still or walking and target is beyond close hip-fire range.
        let aim_sights = !run
            && weapon.fires_bullets()
            && aim.is_some_and(|p| Vec2::new(p.x, p.z).distance(at) > weapon.hip_range() || self.player.stance != Stance::Standing);
        // With nothing to do it gives ground to what comes to bite, like the squad.
        let comfort = evade::comfort(weapon);
        let biters = evade::Biters::around(&self.zombies, feet, feet.y - terrain_height(at.x, at.y), comfort).filter(|_| self.player_order.is_none() && self.player.alive);
        if let Some(b) = biters {
            if let Some(out) = evade::way_out(&b, feet, at, 6.0, &self.nav) {
                let flees = evade::breaks(&b, self.player.is_sprinting) && self.player.breath.can_sprint();
                let dir = (out - at).normalize_or_zero();
                return Drive { dir, run: flees, aim: aim.filter(|_| !flees), fire: aim.is_some() && !flees && !(self.tactics.stealth && !self.zombies.alarmed), aim_sights: false };
            }
        }
        if let Some(f) = self.placing.leader.filter(|_| aim.is_none() && self.player_order.is_none()) {
            self.player.yaw = gait::track(self.player.yaw, f.x.atan2(f.y), 0.0, dt);
            if self.player.forward_xz().dot(f) > 0.999 {
                self.placing.leader = None;
            }
        }
        // Unseen it holds its fire, like the squad.
        Drive { dir, run, aim, fire: aim.is_some() && !(self.tactics.stealth && !self.zombies.alarmed), aim_sights }
    }

    /// What the cursor points at in the tactical view: the exact spot of a hostile (so its head and
    /// legs can be aimed at), or chest height over the ground.
    fn cursor_aim(&self) -> Option<Vec3> {
        let m = self.input.mouse_pos;
        let ray = self.camera.screen_to_ray(m.x, m.y, self.screen_w, self.screen_h);
        if let Some((_, _, t)) = self.zombies.trace(ray.origin, ray.dir, 220.0) {
            // A little past the surface, so the bullet does not graze it.
            return Some(ray.origin + ray.dir * (t + 0.08));
        }
        // Among floors, whatever the cursor is on; on its own floor, at the height of the chest.
        if self.world.town.is_some() {
            let feet = self.player.world_pos().y;
            let level = ray.intersect_ground_y(feet + 1.15);
            let below = self.world.trace(ray.origin, ray.dir, 220.0).map(|(t, _)| ray.origin + ray.dir * t).filter(|p| p.y < feet - 1.0);
            return below.map(|p| p + Vec3::Y * 0.4).filter(|_| feet > 2.5).or(level).or(Some(ray.origin + ray.dir * 150.0));
        }
        // Over the horizon it points at the sky.
        let Some(mut p) = ray.intersect_ground_y(terrain_height(self.player.position.x, self.player.position.y) + 1.15) else {
            return Some(ray.origin + ray.dir * 150.0);
        };
        p = ray.intersect_ground_y(terrain_height(p.x, p.z) + 1.15).unwrap_or(p);
        Some(p)
    }

    /// Sandbox: points the view (or the cursor, in the tactical camera) at the `n`-th live hostile.
    pub fn aim_at(&mut self, n: usize, zone: Zone) -> bool {
        let Some(i) = self.zombies.nth_alive(n) else { return false };
        let at = self.zombies.aim_point(i, zone);
        if self.camera.is_fps() {
            let d = at - self.camera.eye_position();
            self.camera.fps_yaw = d.x.atan2(d.z);
            self.camera.fps_pitch = d.y.atan2(Vec2::new(d.x, d.z).length());
        } else if let Some(uv) = self.camera.world_to_screen01(at) {
            self.input.mouse_pos = uv * Vec2::new(self.screen_w, self.screen_h);
        }
        true
    }

    /// The player fires one bullet of `damage` at living hostile `n`, whatever is in the hands.
    pub fn shoot_at(&mut self, n: usize, zone: Zone, damage: f32) -> bool {
        let Some(i) = self.zombies.nth_alive(n) else { return false };
        let from = self.player.world_pos() + Vec3::Y * 1.45;
        let dir = (self.zombies.aim_point(i, zone) - from).normalize_or(Vec3::Z);
        self.fire_bullet(from + dir * 0.6, from, dir, 60.0, damage, Some(self.player.inventory.active), true);
        true
    }

    /// Projects the mouse cursor (or FPS crosshair) onto the terrain.
    fn pick_ground(&self) -> Option<Vec2> {
        let ray = if self.camera.is_fps() {
            wiel_engine::math::Ray {
                origin: self.camera.eye_position(),
                dir: self.camera.fps_forward(),
            }
        } else {
            self.camera.screen_to_ray(
                self.input.mouse_pos.x,
                self.input.mouse_pos.y,
                self.screen_w,
                self.screen_h,
            )
        };
        raycast_ground(&ray, 900.0).map(|p| Vec2::new(p.x, p.z))
    }

    /// Building, floor or window of TOWN under the cursor. `None`: the street or anything else.
    fn pick_inside(&self) -> Option<town::Target> {
        let town = self.world.town.as_ref()?;
        let ray = self.cursor_ray();
        let ground = raycast_ground(&ray, 900.0);
        let found = town.pick(&ray, ground.map_or(900.0, |p| p.distance(ray.origin)));
        // The ground floor is seen when the ones over it are taken away.
        found.or_else(|| ground.filter(|p| town.inside(*p).is_some()).map(town::Target::Floor))
    }

    fn cursor_ray(&self) -> wiel_engine::math::Ray {
        if self.camera.is_fps() {
            return wiel_engine::math::Ray { origin: self.camera.eye_position(), dir: self.camera.fps_forward() };
        }
        let m = self.input.mouse_pos;
        self.camera.screen_to_ray(m.x, m.y, self.screen_w, self.screen_h)
    }

    /// Sends the selected soldiers, and the player's if `lead`, into a building: one to each window of
    /// that side, or around the point of a floor or roof.
    pub fn order_inside(&mut self, target: town::Target, lead: bool) {
        let (Some(town), Some(floors)) = (&self.world.town, &self.nav.floors) else { return };
        let n = self.allies.selected_count() as usize + lead as usize;
        self.posts.clear();
        let goal = match target {
            town::Target::Window(i) => {
                town.windows(i, &mut self.posts);
                town.ports[i].post
            }
            town::Target::Floor(p) => p,
        };
        floors.spread(goal, n, &mut self.posts);
        let Some(&first) = self.posts.first() else { return };
        let g = Vec2::new(first.x, first.z);
        let again = self.last_order.0 < DOUBLE_CLICK && self.last_order.1.distance(g) < 3.0;
        self.last_order = (if again { f32::MAX } else { 0.0 }, g);
        let rest = if lead { &self.posts[1..] } else { &self.posts[..] };
        self.allies.command_posts(rest);
        if again {
            self.allies.command_run_selected();
        }
        if lead {
            (self.player_order, self.player_order_y, self.player_run) = (Some(g), first.y, again);
        }
        self.order_marker = first;
        self.order_marker_timer = 1.0;
    }

    /// Page Up and Page Down choose the last floor that the command view shows.
    pub(super) fn choose_storey(&mut self) {
        const MOST: u8 = 4;
        if self.world.town.is_none() || !self.camera.is_command() {
            self.storey = None;
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::PageDown) {
            self.storey = Some(self.storey.map_or(MOST - 1, |k| k.saturating_sub(1)));
        }
        if self.input.is_key_just_pressed(KeyCode::PageUp) {
            self.storey = self.storey.map(|k| k + 1).filter(|&k| k < MOST);
        }
    }

    pub fn show_storey(&mut self, last: Option<u8>) {
        self.storey = last;
    }

    /// Sandbox: the selected soldiers go to a floor of a building, or to its windows.
    pub fn garrison(&mut self, building: usize, floor: Option<u8>, windows: bool) -> bool {
        let Some(town) = &self.world.town else { return false };
        let (Some(b), Some(k)) = (town.buildings.get(building), floor) else { return false };
        let at = (b.lo + b.hi) * 0.5;
        let window = town.ports.iter().position(|p| p.building as usize == building && p.storey == k && !p.door);
        let target = match window.filter(|_| windows) {
            Some(i) => town::Target::Window(i),
            None => town::Target::Floor(Vec3::new(at.x, b.base + k as f32 * crate::game::models::town::STOREY, at.y)),
        };
        let ok = k <= b.storeys && b.storeys > 0;
        if ok {
            self.order_inside(target, false);
        }
        ok
    }

    /// Tells TOWN who is where and what the camera looks at, so it draws only the insides that show.
    fn look_into_town(&mut self) {
        let feet = self.player.world_pos();
        let (view, night) = (self.camera.frustum(), self.menu.time_of_day == TimeOfDay::Night);
        let above = !self.camera.is_fps() && !self.camera.is_command() && self.camera.cinematic.is_none();
        let level = self.storey.filter(|_| self.camera.is_command());
        let Some(town) = &mut self.world.town else { return };
        (town.view, town.night, town.level) = (view, night, level);
        town.cut = if above { town.inside(feet) } else { None };
        town.clear_crowd();
        town.mark(feet);
        self.allies.allies.iter().for_each(|a| town.mark(a.feet()));
    }

    fn vehicle_at_cursor(&self) -> Option<usize> {
        if !self.camera.is_command() {
            return None;
        }
        let m = self.input.mouse_pos;
        self.vehicles.pick(&self.camera.screen_to_ray(m.x, m.y, self.screen_w, self.screen_h))
    }

    /// Where an order at the cursor sends the units: the ground, or firing distance of a hostile.
    fn order_target(&self) -> Option<Vec2> {
        const FIRING_DISTANCE: f32 = 13.0;
        if self.camera.is_command() {
            let m = self.input.mouse_pos;
            let ray = self.camera.screen_to_ray(m.x, m.y, self.screen_w, self.screen_h);
            if let Some((i, _, _)) = self.zombies.trace(ray.origin, ray.dir, 140.0) {
                let foe = self.zombies.position(i);
                let from = self.player.position - foe;
                return Some(foe + from.clamp_length_max(FIRING_DISTANCE));
            }
        }
        self.pick_ground()
    }

    /// RTS controls:
    /// - V: command view. LMB selects without CTRL, the player included; H holds the position
    /// - CTRL + LMB click / drag: select soldier / box-select (SHIFT adds)
    /// - RMB click (F in first person): move selected soldiers there. Dragged in the command view, it also says where
    ///   they look; with nobody selected it turns the camera
    /// - F1: select whole squad, F2: deselect, F3: the selected ones, or everybody, regroup on the player
    /// Returns `true` when the left mouse button is being used for selection.
    fn update_rts(&mut self, dt: f32) -> bool {
        self.order_marker_timer = (self.order_marker_timer - dt).max(0.0);
        let left = self.input.left_down;
        let right = self.input.right_down;
        let mouse = self.input.mouse_pos;
        let ctrl = self.input.is_key_down(KeyCode::ControlLeft)
            || self.input.is_key_down(KeyCode::ControlRight);
        let shift = self.input.is_key_down(KeyCode::ShiftLeft)
            || self.input.is_key_down(KeyCode::ShiftRight);

        let clicked = self.clicked_order();
        if clicked == Some(KeyCode::F1) || self.input.is_key_just_pressed(KeyCode::F1) {
            self.allies.select_all();
            self.player_selected = true;
        }
        if clicked == Some(KeyCode::F2) || self.input.is_key_just_pressed(KeyCode::F2) {
            self.allies.deselect_all();
            self.vehicles.select(None, false);
            self.player_selected = false;
        }
        if clicked == Some(KeyCode::F3) || self.input.is_key_just_pressed(KeyCode::F3) {
            if self.allies.selected_count() == 0 {
                self.allies.select_all();
            }
            self.allies.command_follow_selected();
            self.allies.deselect_all();
        }
        let alt = self.input.is_key_down(KeyCode::AltLeft) || self.input.is_key_down(KeyCode::AltRight);
        if clicked == Some(KeyCode::F4) || self.input.is_key_just_pressed(KeyCode::F4) && !alt {
            self.change_following(shift);
        }
        self.choose_storey();
        let command = self.camera.is_command();
        self.group_tap.0 = (self.group_tap.0 + dt).min(10.0);
        if command {
            // Control groups 1..5: Ctrl+1..5 saves selected squad, 1..5 selects (double-tap centers camera).
            const GROUP_KEYS: [KeyCode; 5] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];
            for (slot, &key) in GROUP_KEYS.iter().enumerate() {
                if self.input.is_key_just_pressed(key) {
                    if ctrl {
                        let mut mask = 0u32;
                        for (i, a) in self.allies.allies.iter().enumerate().take(32) {
                            if a.selected {
                                mask |= 1 << i;
                            }
                        }
                        self.control_groups[slot] = mask;
                        self.sound.click();
                    } else if self.control_groups[slot] != 0 {
                        let mask = self.control_groups[slot];
                        if !shift {
                            self.allies.deselect_all();
                            self.player_selected = false;
                        }
                        for (i, a) in self.allies.allies.iter_mut().enumerate().take(32) {
                            if (mask & (1 << i)) != 0 && a.is_up() {
                                a.selected = true;
                            }
                        }
                        if self.group_tap.1 == slot && self.group_tap.0 < 0.45 {
                            let (sum, n) = self.allies.selected_center();
                            if n > 0.0 {
                                let c = sum / n;
                                self.focus = Vec3::new(c.x, terrain_height(c.x, c.y) + 0.9, c.y);
                            }
                        }
                        self.group_tap = (0.0, slot);
                        self.sound.click();
                    }
                }
            }
            if (clicked == Some(KeyCode::KeyT) || self.input.is_key_just_pressed(KeyCode::KeyT)) && self.allies.cycle_fire_posture_selected().is_some() {
                self.sound.click();
            }
            if (clicked == Some(KeyCode::KeyR) || self.input.is_key_just_pressed(KeyCode::KeyR)) && self.allies.cycle_roe_selected().is_some() {
                self.sound.click();
            }
        }
        if command && shift && self.input.is_key_just_pressed(KeyCode::KeyH) {
            if let Some(free) = self.allies.toggle_free_selected() {
                self.editor.say(if free { "SELECTED: MAY MOVE UP" } else { "SELECTED: KEEP THEIR COVER" });
                self.sound.click();
            }
        } else if command && (clicked == Some(KeyCode::KeyH) || self.input.is_key_just_pressed(KeyCode::KeyH)) {
            self.allies.command_hold_selected();
            self.vehicles.halt_selected();
            if self.player_selected {
                self.player_order = None;
            }
        }

        self.last_order.0 += dt;
        let mut consumed = false;
        if !self.camera.is_fps() {
            if left && !self.prev_left_down && self.select_drag_start.is_none() {
                let unit = self.clicked_unit_card();
                match unit {
                    Some(combat_ui::UnitSlot::Leader) if self.player.alive => {
                        if !shift {
                            self.allies.deselect_all();
                            self.player_selected = true;
                        } else {
                            self.player_selected = !self.player_selected;
                        }
                        if command {
                            self.focus = self.player.world_pos() + Vec3::Y * 0.9;
                        }
                    }
                    Some(combat_ui::UnitSlot::Ally(idx)) if self.allies.allies[idx].is_up() => {
                        if !shift {
                            self.allies.deselect_all();
                            self.player_selected = false;
                            self.allies.allies[idx].selected = true;
                        } else {
                            self.allies.allies[idx].selected = !self.allies.allies[idx].selected;
                        }
                        if command {
                            let p = self.allies.allies[idx].pos;
                            self.focus = Vec3::new(p.x, terrain_height(p.x, p.y) + 0.9, p.y);
                        }
                    }
                    _ => {}
                }
                if (command && clicked.is_some()) || unit.is_some() {
                    self.prev_left_down = true;
                    self.prev_right_down = right;
                    return true;
                }
            }
            if left && !self.prev_left_down && (ctrl || command) {
                self.select_drag_start = Some(mouse);
            }
            if let Some(start) = self.select_drag_start {
                consumed = true;
                if !left {
                    if (mouse - start).length() < CLICK_SLOP_PX {
                        let car = self.vehicle_at_cursor();
                        // A soldier next to a vehicle only answers to a click right on it.
                        let near: f32 = if car.is_some() { 0.7 } else { 1.6 };
                        if let Some(g) = self.pick_ground() {
                            let ray = self.cursor_ray();
                            let chest = self.player.world_pos() + Vec3::Y * 0.9 - ray.origin;
                            let tall = self.world.has_floors();
                            let close = if tall { (chest - ray.dir * chest.dot(ray.dir)).length() < 0.8 } else { g.distance(self.player.position) < near.min(1.2) };
                            let me = command && self.player.aboard.is_none() && close;
                            let found = !me && if tall { self.allies.select_near_ray(&self.world, &ray, near.min(1.1), shift) } else { self.allies.select_near_world(g, near, shift) };
                            self.vehicles.select(car.filter(|_| !me && !found), shift);
                            if !found && !shift {
                                self.allies.deselect_all();
                            }
                            self.player_selected = me || shift && self.player_selected;
                        }
                    } else {
                        let inv = Vec2::new(1.0 / self.screen_w, 1.0 / self.screen_h);
                        self.allies
                            .select_in_screen_rect(&self.world, start * inv, mouse * inv, &self.camera, shift);
                        let (lo, hi) = ((start * inv).min(mouse * inv), (start * inv).max(mouse * inv));
                        let inside = !self.world.veiled(self.player.world_pos()) && self.camera.world_to_screen01(self.player.world_pos() + Vec3::Y * 0.9).is_some_and(|p| p.cmpge(lo).all() && p.cmple(hi).all());
                        self.player_selected = inside && self.player.aboard.is_none() || shift && self.player_selected;
                        if command {
                            self.vehicles.select_in_rect(lo, hi, &self.camera, shift);
                        }
                    }
                    self.select_drag_start = None;
                }
            }
        }

        let lead = command && self.player_selected;
        let troops = self.allies.selected_count() > 0;
        let fleet = command && self.vehicles.selected().next().is_some();

        if right && !self.prev_right_down {
            self.right_press_pos = mouse;
            self.start_placing();
        }
        if right {
            self.turn_placing();
        }
        let right_released = !right && self.prev_right_down;
        let placed = if right_released { self.end_placing() } else { None };
        let face = placed.and_then(|p| p.1).filter(|_| !shift);
        // In first person the right button raises the sights, so F gives the order.
        let ordered = if self.camera.is_fps() {
            self.input.is_key_just_pressed(KeyCode::KeyF) && self.ship_inside().is_none()
        } else {
            placed.is_some() || right_released && (mouse - self.right_press_pos).length() < CLICK_SLOP_PX
        };
        // Soldiers sent to a vehicle get on it; the leader alone sends whoever is near.
        let boarded = ordered && face.is_none() && (lead || troops) && self.vehicle_at_cursor().is_some_and(|v| {
            let v_docked = self.vehicles.list[v].docked(&self.world);
            v_docked && self.vehicles.call(v, &mut self.allies) > 0
        });
        if ordered && fleet && !boarded {
            if let Some(g) = self.pick_ground() {
                self.vehicles.send_selected(g, &self.world);
                self.order_marker = Vec3::new(g.x, terrain_height(g.x, g.y), g.y);
                self.order_marker_timer = 1.0;
            }
        }
        let hostile_hit = if ordered && !boarded && face.is_none() && troops && command {
            let r = self.cursor_ray();
            self.zombies.trace(r.origin, r.dir, 140.0).map(|(h, _, _)| (h, self.zombies.position(h)))
        } else {
            None
        };
        let inside = if ordered && !boarded && (lead || troops) && hostile_hit.is_none() { self.pick_inside() } else { None };
        let roof = if ordered && !boarded && (lead || troops) && hostile_hit.is_none() { self.pick_roof() } else { None };
        if let Some((h, h_pos)) = hostile_hit {
            self.allies.command_focus_selected(h, h_pos);
            self.order_marker = Vec3::new(h_pos.x, terrain_height(h_pos.x, h_pos.y), h_pos.y);
            self.order_marker_timer = 1.0;
            self.order_marker_hostile = true;
            self.sound.click();
        } else if let Some(target) = inside {
            self.order_inside(target, lead);
            self.order_marker_hostile = false;
        } else if let Some(target) = roof {
            self.order_roof(target, lead);
            self.order_marker_hostile = false;
        } else if ordered && !boarded && (lead || troops) {
            if let Some(g) = placed.filter(|_| face.is_some()).map(|p| p.0).or_else(|| self.order_target()) {
                let rescue = troops && face.is_none() && self.order_rescue_at(g);
                let g = self.world.resolve_circle(g, 0.5);
                let alt = self.input.is_key_down(KeyCode::AltLeft) || self.input.is_key_down(KeyCode::AltRight);
                if !rescue {
                    if shift && troops {
                        self.allies.command_queue_waypoint(g);
                    } else if alt && troops {
                        self.allies.command_attack_move_selected(g);
                        if let Some(f) = face {
                            self.allies.command_face_selected(&self.world, g, f);
                            self.allies.allies.iter_mut().filter(|a| a.selected).for_each(|a| a.attack_move = true);
                        }
                    } else {
                        self.order_walk(g, lead, face);
                    }
                }
                self.order_marker = Vec3::new(g.x, terrain_height(g.x, g.y), g.y);
                self.order_marker_timer = 1.0;
                self.order_marker_hostile = false;
            }
        }

        if placed.is_some() {
            self.input.mouse_pos = mouse;
        }
        self.preview_places(dt);
        self.prev_left_down = left;
        self.prev_right_down = right;
        consumed
    }

    /// Populates the PROVING STATION test map with mixed-gender squad, tools, armor, damaged APC,
    /// loot stashes, and 4 interactive recruitable NPCs.
    fn setup_station_test(&mut self) {
        use crate::game::allies::Role;
        use crate::game::items::{ArmorKind, Item, ItemKind, Pack, ToolKind};
        use crate::game::npc::{Npc, NpcRole, RecruitRule};
        use crate::game::soldier::{Gender, Outfit};


        self.allies.reset();
        self.engineer.reset();
        self.npcs.clear();
        self.vehicles.list.clear();
        self.zombies.reset();
        (self.zombies.hold, self.zombies.to_spawn) = (true, 0);

        // Player starting kit: gold, rifle + pistol, armor, grenades (frag/flash/breach), tools + planks
        self.player.gold = 400;
        self.player.inventory.unlock_and_equip(WeaponKind::AssaultRifle);
        self.player.inventory.wear_armor(ArmorKind::LightVest);
        for kind in [
            ItemKind::Flashbang,
            ItemKind::Flashbang,
            ItemKind::BreachCharge,
            ItemKind::Welder,
            ItemKind::RepairKit,
            ItemKind::Hammer,
            ItemKind::Planks,
            ItemKind::Planks,
            ItemKind::Medkit,
        ] {
            self.player.inventory.pack.add(Item::new(kind));
        }

        // 4 mixed-gender starting soldiers equipped with engineering tools for immediate RTS orders
        let roles = [Role::Rifleman, Role::Smg, Role::Medic, Role::Gunner];
        for (i, role) in roles.into_iter().enumerate() {
            self.allies.spawn_near(role, self.player.position, &self.world);
            if let Some(a) = self.allies.allies.last_mut() {
                a.kit.inventory.wear_armor(ArmorKind::LightVest);
                match i {
                    0 => {
                        a.kit.inventory.pack.add(Item::new(ItemKind::Welder));
                        a.kit.inventory.pack.add(Item::new(ItemKind::RepairKit));
                    }
                    1 => {
                        a.kit.inventory.pack.add(Item::new(ItemKind::Hammer));
                        a.kit.inventory.pack.add(Item::new(ItemKind::Planks));
                        a.kit.inventory.pack.add(Item::new(ItemKind::Planks));
                    }
                    2 => {
                        a.kit.inventory.pack.add(Item::new(ItemKind::Welder));
                    }
                    _ => {
                        a.kit.inventory.pack.add(Item::new(ItemKind::RepairKit));
                    }
                }
            }
        }

        // Damaged APC in the central yard ready for Repair Kit / Welder (player or RTS)
        self.vehicles.leave(MeshId::Apc, Vec2::new(12.0, 2.0), -0.6);
        self.vehicles.list.last_mut().unwrap().hp = 200.0;
        self.vehicles.leave(MeshId::Saloon, Vec2::new(-12.0, 2.0), 0.0);
        self.vehicles.leave(MeshId::Humvee, Vec2::new(-18.0, 2.0), 0.0);
        self.vehicles.leave(MeshId::Tank, Vec2::new(-25.0, 2.0), 0.0);

        // Two rich supply stashes in the yard (armors, weapons, grenades, tools, planks)
        let mut gear = Pack::default();
        for kind in [
            ItemKind::Armor(ArmorKind::TacticalPlate),
            ItemKind::Armor(ArmorKind::ExoRig),
            ItemKind::Weapon(WeaponKind::Shotgun),
            ItemKind::mag_of(WeaponKind::Shotgun),
            ItemKind::Flashbang,
            ItemKind::BreachCharge,
            ItemKind::Welder,
            ItemKind::RepairKit,
            ItemKind::Hammer,
            ItemKind::Extinguisher,
            ItemKind::Planks,
            ItemKind::Planks,
        ] {
            gear.add(Item::new(kind));
        }
        self.loot.push(Vec3::new(-4.5, 0.0, 2.5), "ARMORY CRATE", false, gear);

        // 4 interactive NPCs with varied recruitment rules (persuade, gold, item)
        self.npcs.push(Npc {
            name: "DR. ELENA VANCE",
            role: NpcRole::Scientist,
            gender: Gender::Female,
            outfit: Outfit::ScientistF,
            pos: Vec2::new(-3.5, 6.5),
            yaw: std::f32::consts::PI,
            greeting: "THE NORTH BULKHEAD DOORS CAN BE WELDED SHUT BEFORE A WAVE HITS.",
            intel: "I HAVE MEDICAL TRAINING. IF YOU NEED A MEDIC, I WILL FOLLOW YOUR SQUAD.",
            recruit: RecruitRule::Persuade,
            join_role: Role::Medic,
            join_weapon: WeaponKind::Smg,
            join_armor: Some(ArmorKind::LightVest),
            join_tool: None,
            recruited: false,
            talked: false,
        });
        self.npcs.push(Npc {
            name: "MARCUS COLE",
            role: NpcRole::Engineer,
            gender: Gender::Male,
            outfit: Outfit::Worker,
            pos: Vec2::new(7.0, 4.5),
            yaw: -1.8,
            greeting: "THAT APC TOOK A BEATING. GOT 120 GOLD FOR A FIELD ENGINEER?",
            intel: "I CARRY A WELDER AND REPAIR KIT. RIGHT CLICK VEHICLES OR DOORS IN V MODE.",
            recruit: RecruitRule::Gold(120),
            join_role: Role::Rifleman,
            join_weapon: WeaponKind::Shotgun,
            join_armor: Some(ArmorKind::LightVest),
            join_tool: Some(ToolKind::Welder),
            recruited: false,
            talked: false,
        });
        self.npcs.push(Npc {
            name: "SGT. SARAH REYES",
            role: NpcRole::Officer,
            gender: Gender::Female,
            outfit: Outfit::OfficerF,
            pos: Vec2::new(4.5, -5.0),
            yaw: -0.6,
            greeting: "OFFICER ON STATION. PAY 150 GOLD FOR GEAR AND I AM ON YOUR SIX.",
            intel: "USE Q TO SWITCH LOADOUT SLOTS AND CONFIGURE THEM IN INVENTORY (I).",
            recruit: RecruitRule::Gold(150),
            join_role: Role::Rifleman,
            join_weapon: WeaponKind::AssaultRifle,
            join_armor: Some(ArmorKind::TacticalPlate),
            join_tool: None,
            recruited: false,
            talked: false,
        });
        self.npcs.push(Npc {
            name: "TOMAS RIVERA",
            role: NpcRole::Civilian,
            gender: Gender::Male,
            outfit: Outfit::ScientistM,
            pos: Vec2::new(-5.0, -6.5),
            yaw: 0.7,
            greeting: "SPARE A MEDKIT? I CAN BOARD UP THE CABIN WINDOWS WITH MY HAMMER.",
            intel: "WOODEN DOORS AND WINDOWS TAKE UP TO 4 PLANKS EACH TO HOLD BACK ZOMBIES.",
            recruit: RecruitRule::Item(ItemKind::Medkit),
            join_role: Role::Smg,
            join_weapon: WeaponKind::Smg,
            join_armor: None,
            join_tool: Some(ToolKind::Hammer),
            recruited: false,
            talked: false,
        });
        self.engineer.say("PROVING STATION READY â€” PRESS O TO LAUNCH TEST WAVE");
    }

    /// Sends the selected soldiers, and the player's if `lead`, to a point in the posture they have.
    /// A second order at once on the same place gets them up to run.
    /// With `face` they stay there looking that way.
    fn order_walk(&mut self, g: Vec2, lead: bool, face: Option<Vec2>) {
        if face.is_none() && self.try_order_engineering(g) {
            return;
        }
        let again = self.last_order.0 < DOUBLE_CLICK && self.last_order.1.distance(g) < 3.0;
        self.last_order = (if again { f32::MAX } else { 0.0 }, g);
        match face {
            Some(f) => self.place_selected(g, f),
            None => {
                self.allies.command_move_selected(g);
                if again {
                    self.allies.command_run_selected();
                }
                self.order_cover(g, None);
            }
        }
        if lead {
            let g = self.leader_order(g, face);
            let ground = if self.world.town.is_some() { terrain_height(g.x, g.y) } else { 0.0 };
            (self.player_order, self.player_order_y, self.player_run) = (Some(g), ground, again);
            self.placing.leader = face;
            if again {
                self.player.stance = Stance::Standing;
            }
        }
    }

    fn render_order_marker(&self, renderer: &mut Renderer) {
        if self.order_marker_timer <= 0.0 {
            return;
        }
        let k = self.order_marker_timer;
        let r = 0.6 + (1.0 - k) * 0.9;
        let m = Mat4::from_scale_rotation_translation(
            Vec3::new(r, 0.03, r),
            Quat::IDENTITY,
            self.order_marker + Vec3::Y * 0.05,
        );
        let col = if self.order_marker_hostile {
            [1.4, 0.22, 0.16, 1.0 + 1.2 * k]
        } else {
            [0.2, 1.2, 0.35, 1.0 + 1.2 * k]
        };
        renderer.submit(
            MeshId::Cylinder,
            InstanceRaw::new(m, col),
            self.order_marker,
            r + 0.5,
        );
    }

    fn render_rts_hud(&self, renderer: &mut Renderer) {
        // Bands of the cinematic that is on, with its caption
        let lb = self.cinematic.letterbox();
        if lb > 0.0 {
            return ui::letterbox(renderer, lb, "LV-426  -  COLONIAL MARINES INSERTION", [0.36, 0.89, 0.45, 1.0]);
        }
        if self.siege.render_titles(renderer) || self.render_vault_titles(renderer) {
            return;
        }
        let lb = self.insertion.letterbox();
        if lb > 0.0 {
            return ui::letterbox(renderer, lb, self.insertion.title(), [0.45, 0.75, 1.0, 1.0]);
        }
        if self.touchdown.active {
            return ui::letterbox(renderer, 1.0, "TERRAFORMATION - THE LANDING", [0.36, 0.78, 1.0, 1.0]);
        }
        if self.chimera.landing.active {
            return ui::letterbox(renderer, 1.0, "CHIMERA - THE COLONISTS LAND", [0.70, 0.90, 0.18, 1.0]);
        }
        if self.xeno_drop.active {
            renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 0.0, self.xeno_drop.fade()]);
            return ui::letterbox(renderer, self.xeno_drop.letterbox(), self.xeno_drop.caption(), [0.26, 0.94, 0.64, 1.0]);
        }
        if self.arrival.active {
            renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 0.0, self.arrival.fade()]);
            return ui::letterbox(renderer, self.arrival.letterbox(), self.arrival.caption(), [0.90, 0.57, 0.18, 1.0]);
        }
        if self.assault.active {
            if self.assault.optics_hud(renderer, self.screen_w / self.screen_h) {
                return;
            }
            renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 0.0, self.assault.fade()]);
            return ui::letterbox(renderer, self.assault.letterbox(), self.assault.caption(), [0.90, 0.68, 0.32, 1.0]);
        }
        if self.dday.active {
            renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 0.0, self.dday.fade()]);
            return ui::letterbox(renderer, self.dday.letterbox(), self.dday.caption(), [0.80, 0.75, 0.57, 1.0]);
        }
        let lb = self.storm.letterbox();
        if lb > 0.0 {
            return ui::letterbox(renderer, lb, self.storm.caption(), [0.90, 0.15, 0.08, 1.0]);
        }
        if self.menu.open || self.shop.open {
            return;
        }
        if let Some((text, a)) = self.storm.banner() {
            draw_text_centered(renderer, "THE MACHINES ADAPT", 0.5, 0.16, 0.0075, 0.019, [0.90, 0.88, 0.84, 0.85 * a]);
            draw_text_centered(renderer, text, 0.5, 0.20, 0.012, 0.03, [1.0, 0.30, 0.18, a]);
        }

        if self.world.map_id == MapId::Refinery {
            self.render_mission_hud(renderer);
        }
        if self.world.map_id == MapId::Chimera && !self.editor.active {
            self.render_chimera_hud(renderer);
        }
        if self.dday.on && !self.editor.active {
            self.render_beach_hud(renderer);
        }
        if self.lab.active && !self.camera.is_command() {
            self.lab.render_hud(renderer);
        }
        if self.anim_lab.active && !self.camera.is_command() {
            self.anim_lab.render_hud(renderer);
        }
        if self.model_lab.active && !self.camera.is_command() {
            self.model_lab.render_hud(renderer);
            if let Some(door) = self.door_ahead() {
                draw_text_centered(renderer, if self.kits.is_open(door) { "E: CLOSE" } else { "E: OPEN" }, 0.5, 0.60, 0.0062, 0.016, [1.0, 0.86, 0.55, 0.95]);
            }
        }
        if self.effects_lab.active && !self.camera.is_command() {
            self.effects_lab.render_hud(renderer);
        }
        if self.model_showcase.active && !self.camera.is_command() {
            self.model_showcase.render_hud(renderer);
        }
        if self.texture_lab.active {
            self.texture_lab.render_hud(renderer, Vec3::new(self.player.position.x, 0.0, self.player.position.y), self.menu.hd_textures);
        }
        self.render_vehicle_hud(renderer);
        self.render_passage_hud(renderer);
        if self.jets.any() && self.vehicles.driving.is_none() && !self.camera.is_command() {
            draw_text_centered(renderer, if self.jets.active { "SHIFT+J: FIGHTERS ON PATROL (ORDER TO LAND)" } else { "SHIFT+J: FIGHTERS LANDED (ORDER TO TAKE OFF)" }, 0.5, 0.900, 0.0062, 0.016, [0.62, 0.92, 1.0, 0.8]);
        }

        // Box selection rectangle
        if let Some(start) = self.select_drag_start {
            let inv = Vec2::new(1.0 / self.screen_w, 1.0 / self.screen_h);
            let a = start * inv;
            let b = self.input.mouse_pos * inv;
            let lo = a.min(b);
            let size = (a.max(b) - lo).max(Vec2::splat(0.001));
            let c = [0.30, 1.0, 0.45, 0.9];
            let t = 0.002;
            renderer.submit_hud_rect(lo.x, lo.y, size.x, size.y, [0.2, 0.9, 0.35, 0.12]);
            renderer.submit_hud_rect(lo.x, lo.y, size.x, t * 1.6, c);
            renderer.submit_hud_rect(lo.x, lo.y + size.y - t * 1.6, size.x, t * 1.6, c);
            renderer.submit_hud_rect(lo.x, lo.y, t, size.y, c);
            renderer.submit_hud_rect(lo.x + size.x - t, lo.y, t, size.y, c);
        }

        if self.player.alive && !self.bag.open && !self.editor.active {
            self.operations(renderer);
        }
    }

    fn render_beach_hud(&self, renderer: &mut Renderer) {
        use std::fmt::Write;
        let (nests, guns) = self.dday.left();
        let mut text = wiel_engine::font::StackText::<64>::new();
        let _ = if self.dday.secured {
            write!(text, "HOLD THE BEACH AGAINST THE RESERVES")
        } else {
            write!(text, "SILENCE THE BLUFF:  NESTS {nests}  CANNONS {guns}")
        };
        ui::notice(renderer, text.as_str(), 0.102, 0.0170, ui::AMBER);
        if let Some((what, a)) = self.dday.banner() {
            draw_text_centered(renderer, what, 0.5, 0.20, 0.0120, 0.030, [1.0, 0.86, 0.42, a]);
        }
    }

    fn render_mission_hud(&self, renderer: &mut Renderer) {
        if let Some(a) = self.outbreak.banner() {
            ui::alert(renderer, "CONTAMINATION ALERT", "CONTAINMENT ACTIVATED", [1.0, 0.16, 0.05, a]);
        } else {
            let task = match self.outbreak.stage {
                Stage::Approach => "OBJECTIVE: ENTER THE MAIN WAREHOUSE",
                Stage::Calm(_) => "OBJECTIVE: INSPECT THE WAREHOUSE",
                Stage::Alarm(_) if self.civilians.tally()[0] > 0 => "OBJECTIVE: COVER THE EVACUATION",
                Stage::Alarm(_) => "OBJECTIVE: CONTAIN THE INFECTION",
            };
            ui::notice(renderer, task, 0.102, 0.0170, ui::AMBER);
        }
        if let Stage::Alarm(_) = self.outbreak.stage {
            use std::fmt::Write;
            let [out, safe, lost] = self.civilians.tally();
            let mut text = wiel_engine::font::StackText::<48>::new();
            let _ = write!(text, "CIVILIANS {out}   SAFE {safe}   LOST {lost}");
            ui::notice(renderer, text.as_str(), 0.139, 0.0155, ui::INK);
        }
    }

    pub fn time_of_day(&self) -> TimeOfDay {
        self.menu.time_of_day
    }

    pub fn wave(&self) -> u32 {
        self.zombies.wave
    }

    pub fn kills(&self) -> u32 {
        self.zombies.kills
    }

    pub fn alive_zombies(&self) -> u32 {
        self.zombies.alive_count()
    }

    pub fn player_ammo(&self) -> u32 {
        self.player.ammo
    }
}

#[cfg(test)]
mod mission_tests {
    use super::*;

    #[test]
    fn the_command_view_looks_up_and_zooms_further() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::WallStreet);
        game.skip_cinematic();
        game.zombies.to_spawn = 0;
        game.input.handle_cursor_moved(640.0, 360.0);
        for (command, farthest) in [(false, CHASE_ZOOM.1), (true, 220.0)] {
            if command {
                game.toggle_command();
            }
            assert_eq!(game.camera.is_command(), command);
            for (wheel, end) in [(-1.0, farthest), (1.0, if command { COMMAND_NEAR } else { CHASE_ZOOM.0 }), (-1.0, farthest)] {
                for _ in 0..120 {
                    game.input.handle_scroll(wheel);
                    game.step(0.016, 1280.0, 720.0);
                }
                assert!((game.camera.distance - end).abs() < 0.1, "command {command}: {} is not {end}", game.camera.distance);
            }
        }
        // The keys move it, and the player stays where it is.
        let (stood, from) = (game.player.position, game.camera.target);
        for (key, dir) in [(KeyCode::KeyW, -view_back(game.camera.yaw, 0.0)), (KeyCode::KeyD, Vec3::Y.cross(view_back(game.camera.yaw, 0.0)))] {
            let at = game.camera.target;
            game.input.handle_key(key, true);
            for _ in 0..20 {
                game.step(0.016, 1280.0, 720.0);
            }
            game.input.handle_key(key, false);
            game.step(0.016, 1280.0, 720.0);
            assert!((game.camera.target - at).dot(dir) > 5.0, "{key:?} moved {}", game.camera.target - at);
        }
        for _ in 0..60 {
            game.step(0.016, 1280.0, 720.0);
        }
        assert!(game.camera.target.distance(from) > 10.0, "it goes back to the player");
        assert_eq!(game.player.position, stood);
        // The wheel closes in on what is under the cursor.
        game.input.handle_cursor_moved(700.0, 300.0);
        game.step(0.016, 1280.0, 720.0);
        let spot = game.pick_ground().unwrap();
        for _ in 0..60 {
            game.input.handle_scroll(1.0);
            game.step(0.016, 1280.0, 720.0);
        }
        let (near, t) = (game.pick_ground().unwrap(), game.camera.target);
        assert!(game.camera.distance < COMMAND_NEAR + 0.1 && spot.distance(near) < 2.0, "from {spot} to {near}, looking at {t}");
        for _ in 0..120 {
            game.input.handle_scroll(-1.0);
            game.step(0.016, 1280.0, 720.0);
        }
        // Dragging with the right button looks at the sky, over the ground, and gives no order.
        let height = game.camera.target.y;
        let drag = |game: &mut Game, dy: f32| {
            game.input.handle_cursor_moved(640.0, 360.0);
            game.step(0.016, 1280.0, 720.0);
            game.input.handle_mouse_button(winit::event::MouseButton::Right, true);
            for k in 0..60 {
                game.input.handle_cursor_moved(640.0, 360.0 + dy * k as f32);
                game.step(0.016, 1280.0, 720.0);
                let c = &game.camera;
                let y = c.target.y + c.pitch.sin() * c.distance;
                assert!(y > 0.3, "eye at {y} with pitch {}", c.pitch);
            }
            game.input.handle_mouse_button(winit::event::MouseButton::Right, false);
            game.step(0.016, 1280.0, 720.0);
        };
        drag(&mut game, 10.0);
        assert!(game.camera.pitch < -0.8, "pitch {}", game.camera.pitch);
        assert!(game.player_order.is_none());
        drag(&mut game, -10.0);
        for _ in 0..120 {
            game.step(0.016, 1280.0, 720.0);
        }
        assert!((game.camera.target.y - height).abs() < 0.2);
        assert!(game.camera.distance > 80.0);
    }

    #[test]
    fn any_selected_soldier_can_be_controlled_and_the_group_goes_along() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::EarthOutpost);
        game.skip_cinematic();
        game.zombies.reset();
        game.zombies.to_spawn = 0;
        // Without waves: whoever fights does not only follow.
        game.zombies.hold = true;
        game.allies.reset();
        for _ in 0..6 {
            game.allies.spawn_near(allies::Role::Gunner, game.player.position, &game.world);
        }
        let press = |g: &mut Game, key: KeyCode| {
            g.input.handle_key(key, true);
            g.step(0.016, 1280.0, 720.0);
            g.input.handle_key(key, false);
            g.step(0.016, 1280.0, 720.0);
        };
        press(&mut game, KeyCode::KeyV);
        game.player_selected = false;
        for i in 0..3 {
            game.allies.allies[i].selected = true;
        }
        // The camera goes with them while they walk.
        press(&mut game, KeyCode::KeyF);
        game.allies.command_move_selected(Vec2::new(14.0, 6.0));
        for _ in 0..240 {
            game.step(0.016, 1280.0, 720.0);
        }
        let center = game.selected_center().unwrap();
        let t = game.camera.target;
        assert!(center.length() > 8.0 && Vec2::new(t.x, t.z).distance(center) < 1.0, "view at {t}, group at {center}");

        let hero = game.player.position;
        press(&mut game, KeyCode::Enter);
        assert!(!game.camera.is_command());
        assert!(game.player.position.distance(center) < 3.0 && game.player.role == Some(allies::Role::Gunner));
        assert_eq!(game.player.inventory.active, weapons::WeaponKind::M249);
        let list = &game.allies.allies;
        assert_eq!(list.len(), 6);
        assert_eq!(list.iter().filter(|a| a.order_pos.is_none()).count(), 2);
        let officer = list.iter().position(|a| a.outfit == soldier::Outfit::Officer).expect("the officer stays");
        assert!(list[officer].pos.distance(hero) < 0.5);

        game.allies.squad.follow = squad::follow::Follow::Close;
        // Only the group walks with the player. Face -X so backing up (S) moves into open ground away from the resting squad.
        let still: Vec<Vec2> = list.iter().map(|a| a.pos).collect();
        let follows: Vec<bool> = list.iter().map(|a| a.order_pos.is_none()).collect();
        game.camera.fps_yaw = -std::f32::consts::FRAC_PI_2;
        game.player.yaw = game.camera.fps_yaw;
        game.input.handle_key(KeyCode::KeyS, true);
        for _ in 0..180 {
            game.step(0.016, 1280.0, 720.0);
        }
        game.input.handle_key(KeyCode::KeyS, false);
        for (k, a) in game.allies.allies.iter().enumerate() {
            let moved = a.pos.distance(still[k]);
            // The player looks where that soldier was looking, and may walk into a wall: then they stay close.
            let near = a.pos.distance(game.player.position);
            assert!(if follows[k] { moved > 4.0 || near < 6.5 } else { moved < 2.0 }, "soldier {k} moved {moved} and is {near} m from the player");
        }

        // And back to the officer, with what it carried.
        game.allies.deselect_all();
        game.allies.allies[officer].selected = true;
        press(&mut game, KeyCode::Enter);
        assert!(game.player.role.is_none() && game.player.outfit == soldier::Outfit::Officer);
        assert_eq!(game.player.inventory.active, weapons::WeaponKind::Pistol);
        assert_eq!(game.allies.allies.len(), 6);
    }

    /// Once everything has its size, a battle runs without asking for memory: nine frames of ten at least.
    #[test]
    fn a_battle_does_not_allocate_every_frame() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::EarthOutpost);
        game.skip_cinematic();
        game.god_mode = true;
        for k in 0..18 {
            game.allies.spawn_near(allies::Role::ALL[k % 4], game.player.position, &game.world);
        }
        game.zombies.debug_spawn(200, &game.world, game.player.position);
        for _ in 0..240 {
            game.update(1.0 / 60.0, 1280.0, 720.0);
        }
        assert!(game.alive_zombies() > 50, "{} left: this is not a battle", game.alive_zombies());
        let count = || crate::alloc_meter::tally()[Phase::Update as usize].count;
        let dirty = (0..300).filter(|_| {
            let before = count();
            game.update(1.0 / 60.0, 1280.0, 720.0);
            count() != before
        });
        let dirty = dirty.count();
        assert!(dirty < 30, "{dirty} of 300 frames asked for memory");
    }

    #[test]
    fn a_soldier_pushes_away_whoever_comes_close() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::EarthOutpost);
        game.skip_cinematic();
        game.zombies.reset();
        game.zombies.to_spawn = 0;
        game.zombies.hold = true;
        // Deterministic Shambler in open ground so shove knockback is not skewed by random Brute rolls.
        let foe = Vec2::new(0.0, -5.0);
        game.zombies.settle(foe, zombie::ZombieKind::Shambler, 0);
        game.allies.reset();
        game.allies.post(allies::Role::Rifleman, foe + Vec2::new(0.0, 1.3), std::f32::consts::PI);
        let ally = &mut game.allies.allies[0];
        ally.fire_cooldown = 5.0;
        let start = ally.pos.distance(foe);
        let (mut struck, mut far) = (0, start);
        for _ in 0..40 {
            game.step(0.016, 1280.0, 720.0);
            struck += game.allies.strikes.len();
            if game.zombies.alive_count() > 0 {
                far = far.max(game.zombies.position(0).distance(game.allies.allies[0].pos));
            }
        }
        assert_eq!(struck, 1);
        assert!(far > start + 0.8, "from {start} to {far}");
    }

    #[test]
    fn who_follows_the_player_does_not_stay_behind_to_aim() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::EarthOutpost);
        game.skip_cinematic();
        game.god_mode = true;
        game.zombies.reset();
        game.zombies.to_spawn = 0;
        game.zombies.hold = true;
        game.allies.reset();
        game.allies.squad.follow = squad::follow::Follow::Close;
        game.player.position = Vec2::new(0.0, -10.0);
        game.allies.post(allies::Role::Rifleman, Vec2::new(1.5, -10.0), 0.0);
        // Place a visible hostile ahead while the player runs the opposite way.
        game.zombies.settle(Vec2::new(0.0, 14.0), zombie::ZombieKind::Shambler, 0);
        game.camera.fps_yaw = 0.0;
        game.player.yaw = 0.0;
        game.input.handle_key(KeyCode::KeyS, true);
        game.input.handle_key(KeyCode::ShiftLeft, true);
        for _ in 0..180 {
            game.step(0.016, 1280.0, 720.0);
        }
        game.input.handle_key(KeyCode::KeyS, false);
        game.input.handle_key(KeyCode::ShiftLeft, false);
        let moved = game.allies.allies[0].pos.distance(Vec2::new(1.5, -10.0));
        let gap = game.allies.allies[0].pos.distance(game.player.position);
        assert!(moved > 6.0 && gap < 9.0, "follower moved {moved:.1} m and lags {gap:.1} m behind");
    }

    #[test]
    fn hostiles_reach_the_player_in_the_big_city() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::BigCity);
        game.god_mode = true;
        game.zombies.reset();
        game.zombies.to_spawn = 0;
        game.zombies.hold = true;
        game.allies.reset();
        game.traffic.reset(false);
        game.crowd.reset(false);
        let target = Vec2::new(32.0, 96.0);
        game.player.position = target;
        game.world.stream_all(target);
        // Fixed street points around the intersection, including around two corners.
        let spots = [
            Vec2::new(32.0, 62.0),
            Vec2::new(32.0, 128.0),
            Vec2::new(64.0, 96.0),
            Vec2::new(0.0, 96.0),
            Vec2::new(96.0, 64.0),
            Vec2::new(-32.0, 64.0),
        ];
        for spot in spots {
            let p = game.world.resolve_circle(spot, 0.5);
            game.zombies.add(p, (target - p).normalize_or(Vec2::Y), zombie::ZombieKind::Shambler);
        }
        for _ in 0..900 {
            game.step(0.05, 1280.0, 720.0);
        }
        let max_dist = (0..spots.len()).map(|i| game.zombies.position(i).distance(target)).fold(0.0f32, f32::max);
        assert!(max_dist < 8.0, "slowest hostile still {max_dist:.1} m away from {target}");
    }

    #[test]
    fn the_view_reaches_the_sky_and_stays_over_the_ground() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::EarthOutpost);
        game.skip_cinematic();
        game.zombies.to_spawn = 0;
        for pitch in [0.88f32, 0.2, -0.4, LOOK_UP] {
            game.camera.pitch = pitch;
            for _ in 0..60 {
                game.step(0.016, 1280.0, 720.0);
            }
            let (c, d) = (&game.camera, game.camera.distance);
            let eye = c.target + Vec3::new(c.pitch.cos() * c.yaw.sin(), c.pitch.sin(), c.pitch.cos() * c.yaw.cos()) * d;
            assert!(eye.y > terrain_height(eye.x, eye.z) + 0.1, "pitch {pitch}: eye at {eye}, distance {d}");
        }
        let near = game.camera.distance;
        game.camera.pitch = 0.88;
        for _ in 0..180 {
            game.step(0.016, 1280.0, 720.0);
        }
        assert!(game.camera.distance > near + 5.0, "the zoom does not come back");

        game.camera.fps_pitch = 0.0;
        game.look(0.0, -5000.0);
        assert_eq!(game.camera.fps_pitch, FPS_LOOK_UP);
        game.look(0.0, 5000.0);
        assert!(game.camera.fps_pitch < -1.0);
    }

    #[test]
    fn restarting_the_island_plays_the_assault_and_dying_does_not() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Fortress);
        assert!(game.cinematic_active());
        let settle = |g: &mut Game| {
            g.skip_cinematic();
            g.step(0.016, 1280.0, 720.0);
        };
        settle(&mut game);
        assert!(!game.cinematic_active() && game.allies.count() == 10);
        game.restart();
        assert!(!game.cinematic_active() && game.allies.count() == 10);
        game.restart_mission();
        assert!(game.cinematic_active() && game.allies.count() == 0);
        settle(&mut game);
        assert!(!game.cinematic_active() && game.allies.count() == 10);
    }
}

#[cfg(test)]
mod editor_tests {
    use super::*;
    use crate::game::editor::palette::kit;

    const ALL: [MapId; 21] = [
        MapId::EarthOutpost, MapId::AlienHive, MapId::NeonCity, MapId::Blackstorm, MapId::Refinery,
        MapId::Carrier, MapId::Jungle, MapId::Antarctica, MapId::Fortress, MapId::PhysicsLab, MapId::WaterLab,
        MapId::WallStreet, MapId::Town, MapId::SnowTown, MapId::Siege, MapId::StationTest, MapId::Normandy, MapId::Chimera, MapId::ProvingGround, MapId::Hollow, MapId::Vault,
    ];

    fn press(game: &mut Game, key: KeyCode) {
        game.input.handle_key(key, true);
        game.step(0.016, 1280.0, 720.0);
        game.input.handle_key(key, false);
    }

    #[test]
    fn garage_shots_reach_a_tire_then_a_pane() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::StationTest);
        let i = game.vehicles.list.iter().position(|v| v.saloon()).unwrap();
        let car = game.vehicles.list[i].pos;
        for offset in [Vec3::new(3.0,0.35,1.62), Vec3::new(3.0,1.28,0.59)] {
            let origin = car + offset;
            game.fire_bullet(origin, origin, -Vec3::X, 10.0, 45.0, Some(WeaponKind::Pistol), false);
        }
        let v = &mut game.vehicles.list[i];
        assert_eq!((v.faults.flats,v.faults.glass), (2,2));
        assert_eq!(v.work_left(), 110.0);
        assert!(v.repair(110.0));
        assert!(!v.needs_repair());
    }

    #[test]
    fn every_map_can_be_edited_and_none_starts_with_entries_cut_off() {
        let mut game = Game::new(1280.0, 720.0);
        for map in ALL {
            game.switch_map(map);
            if game.cinematic_active() {
                assert!(!game.enter_editor());
                game.skip_cinematic();
                (0..3).for_each(|_| game.step(0.016, 1280.0, 720.0));
            }
            assert!(game.enter_editor(), "{map:?}");
            let time = game.zombies.wave;
            (0..5).for_each(|_| game.step(0.05, 1280.0, 720.0));
            assert_eq!(game.zombies.wave, time);
            game.leave_editor();
            assert!(!game.camera.is_command() && !game.cinematic_active());
            assert_eq!(game.cut_off_entries(), 0, "{map:?}");
        }
    }

    fn big_city() -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::BigCity);
        game
    }

    /// Nobody, but for whoever is jumping over something, may be inside a wall, under the ground or out of the city.
    fn everybody_is_in_place(game: &Game) {
        let all = game.allies.allies.iter().filter(|a| a.leap.is_none()).map(|a| a.pos).chain([game.player.position]).chain((0..game.zombies.alive_count() as usize).filter(|&i| game.zombies.lift[i] == 0.0).map(|i| game.zombies.position(i)));
        for p in all {
            assert!(p.is_finite() && p.abs().max_element() <= game.world.walk_half, "out of the city at {p}");
            assert!(game.world.resolve_circle(p, 0.1).distance(p) < 0.1, "inside a wall at {p}");
        }
    }

    #[test]
    fn a_key_held_from_before_does_not_turn_the_command_view() {
        let mut game = big_city();
        while game.cinematic_active() {
            game.skip_cinematic();
            game.step(0.016, 1280.0, 720.0);
        }
        let run = |g: &mut Game| {
            let before = g.camera.yaw;
            (0..30).for_each(|_| g.step(0.016, 1280.0, 720.0));
            (g.camera.yaw - before).abs()
        };
        // E opened a door and is still down when V comes
        game.input.handle_key(KeyCode::KeyE, true);
        game.step(0.016, 1280.0, 720.0);
        press(&mut game, KeyCode::KeyV);
        assert!(game.camera.is_command() && run(&mut game) < 1e-4);
        // Pressed again, it turns
        game.input.handle_key(KeyCode::KeyE, false);
        game.step(0.016, 1280.0, 720.0);
        game.input.handle_key(KeyCode::KeyE, true);
        assert!(run(&mut game) > 0.5);
        // And another window in front lets go of everything
        game.release_input();
        assert!(run(&mut game) < 1e-4);
    }

    #[test]
    fn a_squad_crosses_the_big_city_without_the_player() {
        let mut game = big_city();
        assert!(game.allies.allies.len() > 4 && game.zombies.alive_count() == 0);
        game.allies.select_all();
        // The player stays: the way goes far out of what is loaded around it
        let goal = Vec2::new(-352.0, -330.0);
        game.allies.command_move_selected(game.world.resolve_circle(goal, 0.5));
        let mut steps = 0;
        while game.allies.allies.iter().any(|a| a.pos.distance(goal) > 14.0) {
            game.step(0.05, 1280.0, 720.0);
            steps += 1;
            if steps % 20 == 0 {
                everybody_is_in_place(&game);
            }
            let late = || game.allies.allies.iter().map(|a| a.pos).filter(|p| p.distance(goal) > 14.0).collect::<Vec<_>>();
            assert!(steps < 6000, "still on the way: {:?}", late());
        }
        println!("{:.0} s", steps as f32 * 0.05);
    }

    #[test]
    fn a_stun_grenade_stops_whoever_sees_it() {
        let mut game = Game::new(1280.0, 720.0);
        game.zombies.reset();
        (game.zombies.to_spawn, game.zombies.hold) = (0, true);
        game.allies.allies.clear();
        let at = game.player.position;
        let run = |game: &mut Game| {
            for _ in 0..60 {
                game.step(1.0 / 60.0, 1280.0, 720.0);
            }
        };
        game.zombies.settle(at + Vec2::new(0.0, 14.0), ZombieKind::Shambler, 0);
        run(&mut game);
        let start = game.zombies.position(0);
        assert!(start.distance(at + Vec2::new(0.0, 14.0)) > 0.2, "it does not come");
        let feet = game.zombies.feet(0);
        game.stun(feet + Vec3::X * 2.0);
        run(&mut game);
        assert!(game.zombies.position(0).distance(start) < 0.8, "it goes on");
        for _ in 0..5 {
            run(&mut game);
        }
        assert!(game.zombies.position(0).distance(start) > 1.0, "it never recovers");
        // Ctrl+G chooses, G throws.
        game.input.handle_key(KeyCode::ControlLeft, true);
        game.input.handle_key(KeyCode::KeyG, true);
        game.step(1.0 / 60.0, 1280.0, 720.0);
        assert_eq!(game.player.ready, items::ItemKind::Smoke);
        game.input.handle_key(KeyCode::ControlLeft, false);
        game.input.handle_key(KeyCode::KeyG, false);
        game.input.handle_key(KeyCode::KeyG, true);
        for _ in 0..4 {
            run(&mut game);
        }
        assert!(!game.zombies.haze.is_empty() && game.player.inventory.pack.count(items::ItemKind::Smoke) == 0);
    }

    #[test]
    fn a_tank_waits_on_omaha_beach_and_can_reach_the_top() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Normandy);
        assert!(game.vehicles.list.is_empty(), "the tank is there before the landing");
        for _ in 0..2 {
            game.restart();
            assert!(game.vehicles.list.len() == 1 && game.vehicles.list[0].name() == "MEDIUM TANK");
        }
        let foot = game.player.position;
        assert!(game.vehicles.list[0].xz().distance(foot) < 80.0);
        assert!(game.world.resolve_circle(dday::Dday::tank().0, 2.8).distance(dday::Dday::tank().0) < 1e-3, "something stands where the tank is");
        game.god_mode = true;
        let goal = Vec2::new(-39.0, 84.0);
        game.vehicles.send(0, goal, &game.world);
        let mut near = f32::INFINITY;
        for _ in 0..(120.0 / 0.05) as usize {
            game.step(0.05, 1280.0, 720.0);
            near = near.min(game.vehicles.list[0].xz().distance(goal));
        }
        assert!(near < 9.0, "it stays {near} m away, at {}", game.vehicles.list[0].xz());
        // Its armor stops almost everything that hits whoever drives it.
        game.god_mode = false;
        let left = |game: &mut Game, drives: bool| {
            (game.vehicles.driving, game.player.hp) = (drives.then_some(0), game.player.max_hp);
            game.list_prey();
            let prey = game.victims.iter().position(|v| matches!(v, Victim::Player)).unwrap();
            game.bites.clear();
            game.bites.push(zombie::Bite { prey, damage: 40.0, infected: false });
            game.take_bites();
            game.player.max_hp - game.player.hp
        };
        assert!(left(&mut game, true) < 5.0 && left(&mut game, false) > 30.0);
    }

    #[test]
    fn the_editor_stays_closed_in_the_big_city() {
        let mut game = big_city();
        assert!(!game.enter_editor() && !game.editor.active);
        game.menu.open = true;
        game.switch_map(MapId::EarthOutpost);
        assert!(game.enter_editor());
    }

    #[test]
    fn soldiers_change_the_magazine_and_go_on_shooting() {
        let mut game = Game::new(1280.0, 720.0);
        game.zombies.reset();
        (game.zombies.to_spawn, game.zombies.hold) = (0, true);
        game.allies.reset();
        game.allies.spawn_near(allies::Role::Rifleman, game.player.position, &game.world);
        let mag = game.allies.allies[0].weapon.stats().mag;
        game.allies.allies[0].ammo = 0;
        let (mut seen, mut steps) = (0.0f32, 0);
        while game.allies.allies[0].ammo == 0 {
            game.step(0.05, 1280.0, 720.0);
            seen = seen.max(game.allies.allies[0].reload_progress());
            steps += 1;
            assert!(steps < 60, "never reloaded");
        }
        assert!(seen > 0.8 && game.allies.allies[0].ammo == mag && game.allies.allies[0].reload_progress() == 0.0);
        // In the quiet it also changes one that is nearly empty, but not one that is nearly full
        game.allies.allies[0].ammo = 5;
        (0..80).for_each(|_| game.step(0.05, 1280.0, 720.0));
        assert_eq!(game.allies.allies[0].ammo, mag);
        game.allies.allies[0].ammo = mag - 2;
        (0..80).for_each(|_| game.step(0.05, 1280.0, 720.0));
        assert_eq!(game.allies.allies[0].ammo, mag - 2);
    }

#[test]
    fn a_reload_goes_with_the_soldier_when_the_player_changes_bodies() {
        let mut game = Game::new(1280.0, 720.0);
        game.allies.reset();
        game.allies.spawn_near(allies::Role::Rifleman, game.player.position, &game.world);
        (game.allies.allies[0].ammo, game.allies.allies[0].reload) = (0, 0.7);
        game.player.trade_places(&mut game.allies.allies[0]);
        assert!(game.player.is_reloading() && game.player.ammo == 0);
        game.player.trade_places(&mut game.allies.allies[0]);
        assert!(!game.player.is_reloading() && game.allies.allies[0].reload == 0.7);
    }

    #[test]
    fn lights_goggles_and_body_cameras() {
        use gear::Goggles;
        let mut game = Game::new(1280.0, 720.0);
        game.zombies.reset();
        (game.zombies.to_spawn, game.zombies.hold) = (0, true);
        game.allies.reset();
        for _ in 0..2 {
            game.allies.spawn_near(allies::Role::Rifleman, game.player.position, &game.world);
        }
        // By day it is off; L turns on the player's and those of whoever is selected
        assert_eq!(game.flashlight(0.0), 0.0);
        game.allies.allies[1].selected = true;
        press(&mut game, KeyCode::KeyL);
        assert!(game.flashlight(0.0) == 1.0 && !game.allies.allies[0].light && game.allies.allies[1].light);
        press(&mut game, KeyCode::KeyL);
        assert!(game.flashlight(1.0) == 0.0 && !game.allies.allies[1].light);

        // Goggles only work once bought
        press(&mut game, KeyCode::KeyN);
        assert_eq!(game.gear.on, Goggles::None);
        game.gear.owned = [true; 3];
        for view in [Goggles::Night, Goggles::Thermal, Goggles::Combat, Goggles::None] {
            press(&mut game, KeyCode::KeyN);
            assert_eq!(game.gear.on, view);
        }

        // The selected one first, then the rest and back to the player
        game.allies.allies[1].selected = true;
        press(&mut game, KeyCode::KeyP);
        assert_eq!(game.gear.camera, Some(gear::Unit::Ally(1)));
        let eye = game.camera.eye_position();
        assert!(Vec2::new(eye.x, eye.z).distance(game.allies.allies[1].pos) < 0.6);
        press(&mut game, KeyCode::KeyP);
        assert!(game.gear.camera.is_none() && game.camera.cinematic.is_none());
        // Whoever falls loses the picture
        press(&mut game, KeyCode::KeyP);
        game.allies.hurt(1, 1e4);
        game.step(0.016, 1280.0, 720.0);
        assert!(game.gear.camera.is_none() && game.camera.cinematic.is_none());
    }

    /// The outpost without waves, the player with `weapon` and one hostile a few meters ahead.
    fn duel(weapon: WeaponKind) -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.zombies.reset();
        (game.zombies.to_spawn, game.zombies.hold) = (0, true);
        game.player.inventory.unlock_and_equip(weapon);
        game.player.equip_weapon(weapon);
        game.camera.toggle_mode(game.player.eye_world_pos(), 0.0);
        game.zombies.lineup(game.player.position + Vec2::new(0.0, 4.0));
        game
    }

    #[test]
    fn the_smart_gun_hits_without_aiming_and_the_visor_counts_everybody() {
        let mut game = duel(WeaponKind::SmartGun);
        // Well off the target, still inside its cone
        game.camera.fps_yaw = 0.35;
        game.camera.fps_pitch = 0.20;
        let health = |g: &Game| {
            let mut sum = 0.0;
            g.zombies.for_each_mark(Vec2::ZERO, 200.0, |m| sum += m.health);
            sum
        };
        let before = health(&game);
        game.step(0.016, 1280.0, 720.0);
        assert!(game.targeting.lock.is_some() && game.player.lock.is_some());
        game.input.left_down = true;
        for _ in 0..12 {
            (game.camera.fps_yaw, game.camera.fps_pitch) = (0.35, 0.20);
            game.step(0.016, 1280.0, 720.0);
        }
        assert!(health(&game) < before - 0.3, "{} -> {}", before, health(&game));
        // Looking away it lets go
        game.input.left_down = false;
        game.camera.fps_yaw = 3.0;
        game.step(0.016, 1280.0, 720.0);
        assert!(game.targeting.lock.is_none());
        // Without gun or visor nobody is marked; the visor sees all of them
        game.player.equip_weapon(WeaponKind::Pistol);
        game.list_marks();
        assert_eq!(game.targeting.count(), 0);
        game.gear.on = gear::Goggles::Thermal;
        game.list_marks();
        assert_eq!(game.targeting.count() as u32, game.zombies.alive_count());
        game.gear.on = gear::Goggles::Combat;
        game.list_marks();
        assert_eq!(game.targeting.count() as u32, game.zombies.alive_count());
    }

    #[test]
    fn the_rotary_gun_spins_up_and_plasma_burns_where_it_lands() {
        let mut game = duel(WeaponKind::Gatling);
        game.god_mode = true;
        game.input.left_down = true;
        for _ in 0..20 {
            game.step(0.016, 1280.0, 720.0);
        }
        assert_eq!(game.player.ammo, 400, "it fired before the barrels turned");
        for _ in 0..90 {
            game.step(0.016, 1280.0, 720.0);
        }
        assert!((330..375).contains(&game.player.ammo), "{}", game.player.ammo);

        let mut game = duel(WeaponKind::Plasma);
        game.god_mode = true;
        assert!(game.aim_at(1, Zone::Torso));
        game.input.left_down = true;
        for _ in 0..120 {
            game.aim_at(0, Zone::Torso);
            game.step(0.016, 1280.0, 720.0);
        }
        assert!(game.kills() > 0);
    }

    #[test]
    fn special_weapons_share_the_key_of_the_common_ones() {
        let mut game = duel(WeaponKind::M249);
        game.player.inventory.unlock_and_equip(WeaponKind::Gatling);
        for want in [WeaponKind::M249, WeaponKind::Gatling] {
            press(&mut game, KeyCode::Digit5);
            assert_eq!(game.player.inventory.active, want);
        }
        // Nothing else on this key: it stays
        press(&mut game, KeyCode::Digit1);
        press(&mut game, KeyCode::Digit1);
        assert_eq!(game.player.inventory.active, WeaponKind::Pistol);
        press(&mut game, KeyCode::Digit4);
        assert_eq!(game.player.inventory.active, WeaponKind::Pistol);
    }

    #[test]
    fn enter_gets_in_and_out_of_a_car_and_it_runs_hostiles_over() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::WallStreet);
        game.skip_cinematic();
        while game.cinematic_active() {
            game.step(0.016, 1280.0, 720.0);
        }
        game.zombies.reset();
        (game.zombies.to_spawn, game.zombies.hold) = (0, true);
        let at = game.player.position;
        game.vehicles.leave_motorcycle(at + Vec2::X * 1.2, 0.0);
        press(&mut game, KeyCode::Enter);
        assert!(game.vehicles.driving == Some(0) && game.player.riding && game.player.aboard.is_some());
        // In the command view the rider stays on it
        game.step(0.016, 1280.0, 720.0);
        press(&mut game, KeyCode::Enter);
        assert!(game.vehicles.driving.is_none() && !game.player.riding && game.player.aboard.is_none());
        assert!(game.player.position.distance(game.vehicles.list[0].xz()) > 0.6);

        // A car of the street is taken from the map, and the next battle has it back
        let solid = |g: &Game| g.world.colliders().count();
        let before = solid(&game);
        game.vehicles.list.clear();
        assert!(game.take_wheels(200.0));
        assert_eq!(solid(&game), before - 1);
        game.zombies.debug_spawn(1, &game.world, game.player.position);
        let full = game.zombies.alive_count();
        assert_eq!(full, 1);
        game.input.handle_key(KeyCode::KeyW, true);
        // Straight at the infected, from where nothing is in between. A blow makes it fly, maybe behind something: it
        // is put back, and the car comes again.
        let foe = game.zombies.position(0);
        let clear = |p: Vec2| (0..14).all(|k| { let q = p.lerp(foe, k as f32 / 14.0); game.world.resolve_circle(q, 1.6).distance(q) < 0.01 });
        let start = (0..64).map(|k| foe + Vec2::from_angle(k as f32 * 0.0982) * 14.0).find(|&p| clear(p)).expect("a clear way to it");
        for _ in 0..8 {
            game.zombies.keep_out(|_, _, _| foe);
            game.vehicles.list[0].pos = Vec3::new(start.x, terrain_height(start.x, start.y), start.y);
            for _ in 0..250 {
                let Some(to) = game.zombies.nth_alive(0).map(|i| game.zombies.position(i) - game.vehicles.list[0].xz()) else { break };
                game.vehicles.list[0].yaw = to.x.atan2(to.y);
                game.step(0.016, 1280.0, 720.0);
                game.update_limp();
            }
        }
        assert_eq!(game.zombies.alive_count(), 0, "it survived the car");
        game.restart();
        assert!(solid(&game) == before && game.vehicles.list.is_empty() && game.player.aboard.is_none());
    }

    #[test]
    fn at_the_wheel_the_view_goes_from_the_road_to_the_sky() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::BigCity);
        while game.cinematic_active() {
            game.skip_cinematic();
            game.step(0.016, 1280.0, 720.0);
        }
        game.zombies.reset();
        (game.zombies.to_spawn, game.zombies.hold) = (0, true);
        game.vehicles.leave_motorcycle(game.player.position + Vec2::X, 0.0);
        assert!(game.take_wheels(3.0));
        // The view starts behind it and does not turn by itself
        let behind = game.vehicles.list[0].yaw + std::f32::consts::PI;
        for _ in 0..60 {
            assert!((game.camera.yaw - behind).abs() < 1e-3, "the view turned to {}", game.camera.yaw);
            game.step(0.016, 1280.0, 720.0);
        }
        // Parked, it stays where the player leaves it; on the move it goes back after a while
        game.camera.yaw += 1.0;
        (0..200).for_each(|_| game.step(0.016, 1280.0, 720.0));
        assert!((game.camera.yaw - behind - 1.0).abs() < 1e-3);
        game.input.handle_key(KeyCode::KeyW, true);
        (0..200).for_each(|_| game.step(0.016, 1280.0, 720.0));
        assert!((game.camera.yaw - behind).abs() < 0.1, "the view did not go back");
        game.input.handle_key(KeyCode::KeyW, false);
        // Dragging with the right button
        game.input.right_down = true;
        for (drag, up) in [(900.0, 0.8), (-300.0, -0.2)] {
            for _ in 0..30 {
                game.input.mouse_delta = Vec2::new(0.0, drag / 30.0);
                game.step(0.016, 1280.0, 720.0);
            }
            let eye = game.camera.eye_position();
            let look = (game.camera.target - eye).normalize();
            assert!(if up > 0.0 { look.y > up } else { look.y < 0.5 }, "looks {look} after {drag}");
            let car = game.vehicles.list[0].pos;
            assert!(eye.y > car.y + 1.0 && eye.distance(car) > 2.0, "camera in the vehicle: {eye}");
        }
    }

    /// The whole game, without a vehicle of its own: the first version only moved the traffic at the wheel.
    #[test]
    fn the_city_lives_on_its_own_and_a_car_can_be_taken() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::BigCity);
        game.god_mode = true;
        game.skip_cinematic();
        for _ in 0..3000 {
            game.step(0.033, 1280.0, 720.0);
            if !game.cinematic_active() {
                break;
            }
        }
        assert!(game.vehicles.list.is_empty());
        let (mut driven, mut walked) = (0.0, 0.0);
        for _ in 0..900 {
            let at = game.crowd.list.first().map(|c| c.pos);
            game.step(0.033, 1280.0, 720.0);
            driven += game.traffic.cars.iter().map(|c| c.speed * 0.033).sum::<f32>();
            walked += at.zip(game.crowd.list.first()).map_or(0.0, |(a, c)| a.distance(c.pos).min(0.3));
        }
        println!("cars went {driven:.0} m in 30 s, one person {walked:.0} m");
        assert!(driven > 1200.0 && walked > 5.0);
        let cars = game.traffic.cars.len();
        let k = (0..cars).find(|&k| game.traffic.cars[k].speed < 1.0).expect("nobody waits at a light");
        let c = game.traffic.cars[k].clone();
        game.player.position = c.pos + Vec2::new(c.yaw.cos(), -c.yaw.sin()) * 1.9;
        press(&mut game, KeyCode::Enter);
        assert!(game.vehicles.driving.is_some(), "the car was not taken");
        assert!(game.crowd.exposed(c.pos, 5.0).next().is_some(), "its driver is gone");
        game.switch_map(MapId::EmptyCity);
        for _ in 0..60 {
            game.step(0.033, 1280.0, 720.0);
        }
        assert!(game.world.city.is_some() && game.allies.allies.len() > 5);
        assert!(game.traffic.cars.is_empty() && game.crowd.list.is_empty() && game.world.hulls.is_empty());
    }

    #[test]
    fn walling_the_player_in_is_noticed() {
        let mut game = Game::new(1280.0, 720.0);
        assert!(game.enter_editor());
        let at = game.player.position;
        for k in 0..40 {
            let p = at + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 40.0) * 6.0;
            game.editor.add(&mut game.world, kit("container").unwrap(), p, 0.0, 1.0);
        }
        game.leave_editor();
        assert_eq!(game.cut_off_entries(), 32);
    }

    #[test]
    fn unsaved_changes_need_a_second_confirmation() {
        let mut game = Game::new(1280.0, 720.0);
        assert!(game.enter_editor());
        game.editor.add(&mut game.world, kit("crate").unwrap(), Vec2::new(5.0, 5.0), 0.0, 1.0);
        // The first one only releases what is selected
        press(&mut game, KeyCode::Escape);
        press(&mut game, KeyCode::Escape);
        assert!(game.menu.open && game.menu.editing);
        game.menu.selected = crate::game::menu::MAP_INDEX;
        press(&mut game, KeyCode::Enter);
        press(&mut game, KeyCode::ArrowDown);
        press(&mut game, KeyCode::Enter);
        assert!(game.menu.open && game.editor.active && game.map_id() == MapId::EarthOutpost && game.menu.map_id == MapId::EarthOutpost);
        // The answer at hand keeps them
        press(&mut game, KeyCode::ArrowRight);
        press(&mut game, KeyCode::Enter);
        assert!(!game.editor.active && !game.menu.open && game.map_id() == MapId::AlienHive);
    }

    #[test]
    fn the_main_menu_waits_and_gives_way_to_the_chosen_map() {
        let mut game = Game::new(1280.0, 720.0);
        game.open_front();
        assert!(game.menu.open && game.menu.front && !game.cinematic_active() && game.camera.cinematic.is_some());
        let wave = game.zombies.remaining_in_wave();
        for _ in 0..30 {
            game.step(0.05, 1280.0, 720.0);
        }
        assert!(game.menu.open && game.zombies.remaining_in_wave() == wave && game.player.alive);
        // The first row is PLAY, and its list starts on LV-2
        press(&mut game, KeyCode::Enter);
        press(&mut game, KeyCode::Enter);
        assert!(!game.menu.open && !game.menu.front && game.map_id() == MapId::Refinery);
        assert!(game.menu.time_of_day == TimeOfDay::Day);
        // And back to it from the pause menu: it moves on to the next scene
        game.skip_cinematic();
        press(&mut game, KeyCode::Escape);
        game.menu.ask(MenuAction::Leave, false);
        press(&mut game, KeyCode::Enter);
        assert!(game.menu.open && game.menu.front && game.map_id() == front::SCENES[1].map);
    }

    #[test]
    fn explosion_ignites_survivors_and_burning_units_panic_run() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::EarthOutpost);
        game.zombies.reset();
        game.zombies.hold = true;
        // Spawn a tough zombie/brute and an ally near an explosion that wounds without killing
        let spot = Vec2::new(6.0, 6.0);
        game.zombies.settle(spot, ZombieKind::Brute, 0);
        game.allies.enlist(0, Vec2::new(8.0, 6.0), 0.0);
        let z0 = game.zombies.position(0);
        let a0 = game.allies.allies[0].pos;
        game.detonate(Vec3::new(7.0, 0.2, 10.0), 6.5, 45.0);
        assert!(game.zombies.burning_at(0), "explosion should ignite surviving organic hostile");
        assert!(game.allies.allies[0].harm.status.burning(), "explosion should ignite nearby ally");
        // Step 1.5 seconds: both burning units should panic-run away from their starting spots
        for _ in 0..75 {
            game.step(0.02, 1280.0, 720.0);
        }
        assert!(game.zombies.position(0).distance(z0) > 1.5, "burning hostile should panic-run");
        assert!(game.allies.allies[0].pos.distance(a0) > 1.5, "burning ally should panic-run");
        // After fire burns out (~4.5s total), flames extinguish
        for _ in 0..200 {
            game.step(0.02, 1280.0, 720.0);
        }
        assert!(!game.allies.allies[0].harm.status.burning(), "fire should eventually extinguish");
    }

    #[test]
    fn leaving_amoeba_during_intro_clears_space_sky_and_cinematic() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Amoeba);
        assert!(game.amoeba.active && game.amoeba.space().is_some() && game.cinematic_active());
        // Leaving mid-intro to another map must restore normal sky and gameplay HUD
        game.switch_map(MapId::EarthOutpost);
        assert!(!game.amoeba.active && game.amoeba.space().is_none() && !game.cinematic_active());
        // Same when returning to the main menu
        game.switch_map(MapId::Amoeba);
        assert!(game.amoeba.space().is_some() && game.cinematic_active());
        game.open_front();
        assert!(!game.amoeba.active && game.amoeba.space().is_none() && !game.cinematic_active());
    }

    #[test]
    fn proving_station_has_all_mechanics_and_mixed_gender_squad() {
        use crate::game::barriers::OpeningKind;
        use crate::game::soldier::Gender;

        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::StationTest);
        assert_eq!(game.world.barriers.list.len(), 9);
        assert_eq!(game.world.barriers.list.iter().filter(|o| o.kind == OpeningKind::SciFiDoor).count(), 3);
        assert_eq!(game.world.barriers.list.iter().filter(|o| o.kind == OpeningKind::Window).count(), 4);
        assert_eq!(game.npcs.list.len(), 4);
        assert!(game.allies.allies.iter().any(|a| a.gender == Gender::Female));
        assert!(game.allies.allies.iter().any(|a| a.gender == Gender::Male));
        assert!(game.vehicles.list.iter().any(|v| v.needs_repair()));
        assert!(game.player.inventory.loadout.armor.is_some());
    }

    #[test]
    fn armor_mitigates_damage_and_npc_recruitment_works() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::StationTest);
        let hp0 = game.player.hp;
        let arm0 = game.player.inventory.loadout.armor_hp().0;
        game.player.take_damage(40.0);
        assert!(game.player.hp > hp0 - 40.0, "armor should absorb part of the damage");
        assert!(game.player.inventory.loadout.armor_hp().0 < arm0, "armor durability should drop");

        // Recruit Marcus Cole (index 1, 120 Gold)
        let allies0 = game.allies.allies.len();
        let gold0 = game.player.gold;
        assert!(game.try_recruit_npc(1).is_ok());
        assert_eq!(game.allies.allies.len(), allies0 + 1);
        assert_eq!(game.player.gold, gold0 - 120);

        // Persuade Dr. Elena Vance (index 0): requires talking first
        assert!(game.try_recruit_npc(0).is_err());
        game.npcs.list[0].talked = true;
        assert!(game.try_recruit_npc(0).is_ok());
        assert_eq!(game.allies.allies.len(), allies0 + 2);

        // RTS engineering order on damaged APC and sci-fi door
        game.allies.select_all();
        assert!(game.try_order_engineering(Vec2::new(12.0, 2.0)));
        assert!(game.try_order_engineering(Vec2::new(0.0, 10.0)));
    }

    #[test]
    fn the_mouse_places_drags_and_deletes() {
        let mut game = Game::new(1280.0, 720.0);
        assert!(game.enter_editor());
        let n = game.world.props.len();
        let mouse = |g: &mut Game, x: f32, y: f32, down: bool| {
            g.input.handle_cursor_moved(x * 1280.0, y * 720.0);
            g.input.handle_mouse_button(winit::event::MouseButton::Left, down);
            g.step(0.016, 1280.0, 720.0);
        };
        // First model of the panel, then the ground
        g_step(&mut game);
        let first = editor_button(&game, "SANDBAGS");
        mouse(&mut game, first.x, first.y, true);
        mouse(&mut game, first.x, first.y, false);
        assert_eq!(game.world.props.len(), n);
        mouse(&mut game, 0.5, 0.5, true);
        mouse(&mut game, 0.5, 0.5, false);
        assert_eq!((game.world.props.len(), game.world.props[n].mesh), (n + 1, MeshId::Sandbag));
        game.input.handle_mouse_button(winit::event::MouseButton::Right, true);
        g_step(&mut game);
        game.input.handle_mouse_button(winit::event::MouseButton::Right, false);
        g_step(&mut game);
        let before = game.world.props[n].xz();
        mouse(&mut game, 0.5, 0.5, true);
        assert_eq!(game.editor.selected(), Some(n));
        mouse(&mut game, 0.6, 0.5, true);
        mouse(&mut game, 0.6, 0.5, false);
        g_step(&mut game);
        assert!(game.world.props[n].xz().distance(before) > 1.0 && game.world.held.is_empty());
        press(&mut game, KeyCode::Delete);
        assert!(game.world.props[n].is_removed());
        game.editor.undo(&mut game.world);
        game.editor.undo(&mut game.world);
        assert!(game.world.props[n].xz().distance(before) < 1e-4);
        // A box around it from an empty corner, and nothing else happens under the panel
        press(&mut game, KeyCode::Escape);
        assert!(game.editor.picks.is_empty() && !game.menu.open);
        press(&mut game, KeyCode::Escape);
        assert!(game.menu.open);
    }

    fn g_step(game: &mut Game) {
        game.step(0.016, 1280.0, 720.0);
    }

    fn editor_button(game: &Game, label: &str) -> Vec2 {
        game.editor.button(label).unwrap_or_else(|| panic!("no button {label}"))
    }

    /// F5 goes to the battle and comes back to the same view, with everything that can be undone.
    #[test]
    fn a_map_is_tried_and_edited_again() {
        let mut game = Game::new(1280.0, 720.0);
        assert!(game.enter_editor());
        game.editor.add(&mut game.world, kit("crate").unwrap(), Vec2::new(9.0, 9.0), 0.0, 1.0);
        let n = game.world.props.len();
        (0..3).for_each(|_| g_step(&mut game));
        let yaw = game.camera.yaw;
        press(&mut game, KeyCode::F5);
        assert!(!game.editor.active && !game.camera.is_command());
        (0..30).for_each(|_| g_step(&mut game));
        press(&mut game, KeyCode::F5);
        assert!(game.editor.active && game.camera.is_command() && (game.camera.yaw - yaw).abs() < 1e-4 && game.editor.dirty);
        game.editor.undo(&mut game.world);
        assert_eq!(game.world.props.len(), n - 1);
        assert!(!game.end_trial());
    }

    /// While a map is edited nobody moves, shoots nor is hurt. `START` wakes them up and `FINISH` puts everything back.
    #[test]
    fn units_only_fight_between_start_and_finish() {
        use crate::game::custom::{kind_named, Ground, Recipe, Shape, Size};
        let dir = std::env::temp_dir().join(format!("wiel_start_{}", std::process::id()));
        let mut game = Game::new(1280.0, 720.0);
        game.editor.dir = Some(dir.clone());
        game.create_made(0, Recipe { size: Size::Small, shape: Shape::Flat, ground: Ground::Grass, seed: 1 });
        for (name, x) in [("rifleman", -2.0), ("gunner", 0.0), ("soldier", 2.0), ("shambler", 4.0)] {
            let z = if x < 1.0 { 6.0 } else { 14.0 };
            game.editor.place(&mut game.world, kind_named(name).unwrap(), Vec2::new(x, z), 0.0);
        }
        g_step(&mut game);
        let units = |g: &Game| {
            let squad: Vec<_> = g.allies.allies.iter().map(|a| (a.pos, a.yaw, a.hp)).collect();
            let foes: Vec<_> = (0..g.zombies.slot_count()).map(|i| (g.zombies.position(i), g.zombies.health(i))).collect();
            (squad, foes, g.player.hp)
        };
        let before = units(&game);
        assert!(before.0.len() == 2 && before.1.len() == 2);
        (0..1800).for_each(|_| g_step(&mut game));
        assert!(units(&game) == before, "somebody acted while the map was edited");

        let start = editor_button(&game, "START") * game.screen_size();
        game.input.mouse_pos = start;
        game.input.handle_mouse_button(winit::event::MouseButton::Left, true);
        g_step(&mut game);
        game.input.handle_mouse_button(winit::event::MouseButton::Left, false);
        assert!(!game.editor.active && game.editor.testing.is_some());
        game.god_mode = true;
        (0..900).for_each(|_| g_step(&mut game));
        assert!(units(&game) != before, "nobody fought");

        // On foot the mouse is held: the button works from the command view.
        if !game.camera.is_command() {
            game.toggle_command();
        }
        let [x, y, w, h] = workshop::FINISH;
        game.input.mouse_pos = Vec2::new(x + w * 0.5, y + h * 0.5) * game.screen_size();
        assert!(game.over_finish());
        game.input.handle_mouse_button(winit::event::MouseButton::Left, true);
        g_step(&mut game);
        game.input.handle_mouse_button(winit::event::MouseButton::Left, false);
        assert!(game.editor.active && !game.over_finish());
        g_step(&mut game);
        assert!(units(&game) == before, "the battle left something behind");
        let _ = std::fs::remove_dir_all(dir);
    }

    fn town() -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Town);
        game.zombies.hold = true;
        game.zombies.to_spawn = 0;
        game.god_mode = true;
        game
    }

    fn building(game: &Game, kind: crate::game::models::town::Kind) -> usize {
        game.world.town.as_ref().unwrap().buildings.iter().position(|b| b.kind == kind).unwrap()
    }

    #[test]
    fn the_squad_takes_a_roof_and_the_windows_of_a_floor() {
        use crate::game::models::town::{Kind, STOREY};
        for kind in [Kind::Flats, Kind::Police, Kind::Hospital, Kind::Market, Kind::Burger, Kind::Station] {
            let mut game = town();
            let b = building(&game, kind);
            let (at, n) = { let b = &game.world.town.as_ref().unwrap().buildings[b]; (b.at, b.storeys) };
            game.toggle_command();
            game.allies.select_all();
            let roof = n as f32 * STOREY;
            game.order_inside(town::Target::Floor(Vec3::new(at.x + 2.0, roof, at.y + 1.0)), true);
            for _ in 0..60 * 60 {
                game.step(1.0 / 60.0, 1280.0, 720.0);
            }
            assert!((game.player.world_pos().y - roof).abs() < 0.05, "{kind:?}: the player is at {}", game.player.world_pos());
            for a in &game.allies.allies {
                assert!((a.lift - roof).abs() < 0.05, "{kind:?}: a soldier is at {}", a.feet());
            }
            // Down to the windows
            let w = game.world.town.as_ref().unwrap().ports.iter().position(|p| p.building as usize == b && p.storey == n - 1 && !p.door).unwrap();
            game.order_inside(town::Target::Window(w), false);
            let posts = game.posts.clone();
            for _ in 0..60 * 40 {
                game.step(1.0 / 60.0, 1280.0, 720.0);
            }
            for (a, p) in game.allies.allies.iter().zip(&posts) {
                assert!(a.feet().distance(*p) < 0.8, "{kind:?}: {} instead of {p}", a.feet());
            }
        }
    }

    #[test]
    fn hostiles_climb_to_whoever_is_on_a_roof_and_do_not_bite_through_the_floor() {
        use crate::game::models::town::{Kind, STOREY};
        let mut game = town();
        game.allies.reset();
        let at = game.world.town.as_ref().unwrap().buildings[building(&game, Kind::Flats)].at;
        game.player.stand_at(Vec3::new(at.x + 4.0, 4.0 * STOREY, at.y + 3.0));
        game.god_mode = false;
        // Right below, on the ground floor
        game.zombies.lineup(at + Vec2::new(4.0, -4.5));
        for _ in 0..60 * 3 {
            game.step(1.0 / 60.0, 1280.0, 720.0);
        }
        assert_eq!(game.player.hp, game.player.max_hp, "bitten through four floors");
        game.god_mode = true;
        let mut top = 0;
        for _ in 0..60 * 60 {
            game.step(1.0 / 60.0, 1280.0, 720.0);
            top = top.max((0..4).filter(|&i| game.zombies.feet(i).y > 4.0 * STOREY - 0.1).count());
        }
        assert_eq!(top, 4, "they are at {:?}", (0..4).map(|i| game.zombies.feet(i)).collect::<Vec<_>>());
    }

    #[test]
    fn soldiers_at_the_windows_hold_back_a_wave() {
        use crate::game::models::town::Kind;
        let mut game = town();
        let b = building(&game, Kind::Police);
        game.allies.select_all();
        let w = game.world.town.as_ref().unwrap().ports.iter().position(|p| p.building as usize == b && p.storey == 1 && !p.door).unwrap();
        game.order_inside(town::Target::Window(w), false);
        for _ in 0..60 * 35 {
            game.step(1.0 / 60.0, 1280.0, 720.0);
        }
        let at = game.world.town.as_ref().unwrap().buildings[b].at;
        for k in 0..4 {
            game.zombies.lineup(at + Vec2::new(24.0, -9.0 + k as f32 * 3.0));
        }
        let before = game.zombies.kills;
        for _ in 0..60 * 8 {
            game.step(1.0 / 60.0, 1280.0, 720.0);
        }
        assert!(game.zombies.kills - before >= 6, "only {} fell", game.zombies.kills - before);
    }

    #[test]
    fn the_patrol_car_the_school_bus_and_the_bulldozer_can_be_driven() {
        for mesh in [crate::game::ids::MeshId::PatrolCar, crate::game::ids::MeshId::SchoolBus, crate::game::ids::MeshId::Bulldozer] {
            let mut game = town();
            let at = game.world.props.iter().find(|p| p.mesh == mesh).unwrap().transform.position;
            let side = game.world.props.iter().find(|p| p.mesh == mesh).unwrap().transform.rotation * Vec3::X * 2.6;
            game.player.position = Vec2::new(at.x + side.x, at.z + side.z);
            assert!(game.take_wheels(4.0), "{mesh:?}");
            let from = game.vehicles.list[0].xz();
            game.input.handle_key(KeyCode::KeyW, true);
            for _ in 0..180 {
                game.step(1.0 / 60.0, 1280.0, 720.0);
            }
            assert!(game.vehicles.list[0].xz().distance(from) > 6.0, "{mesh:?} did not move");
        }
    }

    #[test]
    fn editor_camera_moves_with_wasd_after_gameplay() {
        let mut game = Game::new(1280.0, 720.0);
        game.menu.open = false;
        game.menu.front = false;
        for _ in 0..5 {
            game.step(1.0 / 60.0, 1280.0, 720.0);
        }
        assert!(game.enter_editor());
        let start_eye = game.camera.eye_position();
        game.input.handle_key(KeyCode::KeyW, true);
        for _ in 0..30 {
            game.step(1.0 / 60.0, 1280.0, 720.0);
        }
        let end_eye = game.camera.eye_position();
        assert!(
            end_eye.distance(start_eye) > 3.0,
            "editor camera stayed frozen after entering from gameplay: start={start_eye:?} end={end_eye:?}"
        );
    }
}
