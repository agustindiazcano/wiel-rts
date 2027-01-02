use glam::{Mat4, Vec2, Vec3};
use rand::Rng;
use winit::keyboard::KeyCode;

use wiel_engine::camera::TacticalCamera;
use wiel_engine::input::InputState;
use crate::game::models::terrain_height;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use crate::game::lean::{self, Hold};
use crate::game::gait::{self, Breath};
use crate::game::harm::Harm;
use crate::game::ids::{MapId, MeshId};
use crate::game::items::{self, ItemKind};
use crate::game::allies::{squad_tint, Ally, Kit, Role, STRIKE_TIME};
use crate::game::munitions::Round;
use crate::game::allies::rescue::RUSH_SPEED;
use crate::game::shoulder;
use crate::game::soldier::{self, Hauling, Offhand, Outfit, SoldierPose};
use crate::game::weapon_anim::WeaponAnim;
use crate::game::weapons::{Detail, FireMode, Inventory, WeaponKind};
use crate::game::world::hull::Owner;
use crate::game::pounce::Grip;
use crate::game::thrown::Toss;
use crate::game::wounded::Down;
use crate::game::world::World;

pub struct ShotFired {
    /// Where the flash and the tracer start.
    pub muzzle: Vec3,
    /// Where the bullet is traced from: the eye in first person, so it lands on the crosshair.
    pub origin: Vec3,
    pub dir: Vec3,
    pub damage: f32,
    pub shake: f32,
    /// Yaw and pitch added to the view.
    pub kick: Vec2,
    pub is_flame: bool,
    pub range: f32,
    /// Bullets of this shot and how far they spread.
    pub pellets: u32,
    pub spread: f32,
    pub round: Option<Round>,
}

/// How the command view drives the player's soldier.
#[derive(Copy, Clone, Debug, Default)]
pub struct Drive {
    pub dir: Vec2,
    pub run: bool,
    pub aim: Option<Vec3>,
    pub fire: bool,
    /// True when the AI driver wants to walk/stop and aim down sights for accuracy.
    pub aim_sights: bool,
}

/// On the way up an edge.
#[derive(Copy, Clone, Debug)]
struct Grab {
    from: Vec3,
    to: Vec3,
    owner: Option<Owner>,
    /// From 0 to 1, and how much it takes.
    t: f32,
    time: f32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Stance {
    Standing,
    Crouched,
    Prone,
    SwimSurface,
    SwimDive,
}

impl Stance {
    #[inline]
    pub fn is_swimming(self) -> bool {
        matches!(self, Self::SwimSurface | Self::SwimDive)
    }
}

/// Meters that somebody hidden behind a tall wall keeps to the end of it.
const INSIDE: f32 = 0.36;
/// Share of the field of view that the eye against the sights takes away, and each notch of the wheel.
const PEER_ZOOM: f32 = 0.34;
const PEER_NOTCH: f32 = 0.34;

pub struct Player {
    /// How the body was moving, to go on from there.
    moves: crate::game::clip::Moves,
    /// Where the feet are while driving a vehicle.
    pub aboard: Option<Vec3>,
    /// Astride a motorcycle, with both hands on the handlebar.
    pub riding: bool,
    pub position: Vec2,
    pub velocity: Vec2,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub breath: Breath,
    pub max_stamina: f32,
    /// Goes at a walk instead of a run (Caps Lock).
    pub walking: bool,
    pub inventory: Inventory,
    pub outfit: Outfit,
    pub(super) civilian: Option<super::custom::CivilianModel>,
    /// The first person looks from behind the shoulder, with the body in sight.
    pub behind: bool,
    /// Hull of the exosuit that takes the blows, and the meters that it adds to the eyes.
    pub hull: f32,
    pub tall: f32,
    /// Trade of the soldier under control; `None` for the officer the game starts with.
    pub role: Option<Role>,
    /// Shows the third-person model unarmed in T-pose (sandbox model inspection).
    pub bind_pose: bool,
    /// Shows only the active weapon, 1.4 m above the player position (sandbox model inspection).
    pub inspect_weapon: bool,
    pub ammo: u32,
    pub max_ammo: u32,
    pub reload_timer: f32,
    /// It is placing a structure, and R turns it.
    pub building: bool,
    pub reload_duration: f32,
    pub fire_cooldown: f32,
    pub walk_phase: f32,
    pub hit_flash: f32,
    pub muzzle_flash: f32,
    pub dash_timer: f32,
    pub dash_cooldown: f32,
    pub dash_dir: Vec2,
    /// Feet over the ground: jumping, or standing on a prop.
    pub(super) height: f32,
    climb: f32,
    pub airborne: bool,
    grab: Option<Grab>,
    /// Its feet on the hood of a car, under the top of the box that holds it.
    dip: f32,
    /// Vehicle under its feet.
    perch: Option<Owner>,
    /// Height of the last thing it stood on, and seconds with the jump key down.
    takeoff: f32,
    hold: f32,
    pub stance: Stance,
    /// The pose on its way to `stance`.
    crouch: f32,
    pub(super) prone: f32,
    /// Smoothed 3D swim velocity pitch in radians (`[-1.134, 1.134]`, positive = ascending).
    pub swim_pitch: f32,
    bubble_timer: f32,
    ripple_timer: f32,
    /// Queued underwater rising air-bubble emission point (mouth/head world pos) for `mod.rs` to drain.
    pub pending_bubble: Option<Vec3>,
    /// Queued surface swim ripple emission point (water surface world pos) for `mod.rs` to drain.
    pub pending_ripple: Option<Vec3>,
    /// Carries too much to run, and how much it slows down.
    pub burdened: bool,
    /// Part of its speed left with what it carries in its hands, or drags. Below 1 it cannot run.
    pub haul_pace: f32,
    /// Pinned to the ground by a pouncing predator (0 free, 1 pinned).
    pub pinned: f32,
    /// The struggle with whoever threw them down.
    pub grip: Grip,
    /// What a blast or a heavy blow does to them.
    pub thrown: Toss,
    /// On the ground, waiting for somebody. `alive` is false meanwhile.
    pub down: Option<Down>,
    /// Somebody of the squad could come: nobody dies at once.
    pub help: bool,
    /// Seconds of adrenaline left.
    pub rush: f32,
    /// How it holds that.
    pub haul: Option<Hauling>,
    /// How far the infection has gone, from 0 to 1.
    pub load: f32,
    /// Wounds of the legs, and what is on its body or in its blood.
    pub harm: Harm,
    /// An explosion left nothing to draw.
    pub torn: bool,
    /// The trigger was pulled in the last update without anything left to fire.
    pub dry: bool,
    /// Move of the left hand and how far along it is.
    pub(super) offhand: Option<(Offhand, f32)>,
    /// What the next throw takes from the belt.
    pub ready: ItemKind,
    offhand_cooldown: f32,
    pub alive: bool,
    pub radius: f32,
    pub is_moving: bool,
    pub is_sprinting: bool,
    pub recoil: f32,
    /// Speed of the barrels of the rotary gun (0 to 1) and their angle.
    pub spin: f32,
    barrel: f32,
    /// Where the smart gun aims by itself.
    pub lock: Option<Vec3>,
    /// Wall it is stuck to, how far it is along its normal, and how much it has come out to shoot.
    pub wall: Option<Hold>,
    plane: f32,
    pub out: f32,
    /// Leaning to a side: 1 all the way to the right, -1 to the left.
    pub tilt: f32,
    /// Lean set from the sandbox.
    pub posed: Option<f32>,
    /// 0 from the hip, 1 aiming down the sights.
    pub sights: f32,
    /// Active fire selector mode (Auto / Burst / Semi).
    pub fire_mode: FireMode,
    /// Remaining shots in an active burst.
    burst_left: u32,
    /// Whether the trigger was held on the previous frame (for Semi / Burst).
    trigger_held: bool,
    /// Holding breath while aiming down sights in FPS (uses `breath` to steady sway).
    pub holding_breath: bool,
    /// Breathing sway phase in radians.
    sway_phase: f32,
    /// Last computed spread angle (radians), used by the HUD crosshair.
    pub last_spread: f32,
    /// Pending vertical recoil pitch to elastically recover in FPS.
    pub recoil_recover_pitch: f32,
    /// Flashlight, once L was pressed; until then it depends on how dark the map is.
    pub light: Option<bool>,
    /// Second zoom of a telescopic sight, and how far it has turned.
    pub far_zoom: bool,
    pub(super) zoom: f32,
    /// How close the eye is to the sights of a weapon without a scope, from 0 to 1, and where the wheel
    /// takes it.
    peer: f32,
    pub peer_to: f32,
    recoil_kick: f32,
    /// Smooth spring-damper first-person weapon animation rig (sway, recoil, draw, cycle, reload).
    pub anim: WeaponAnim,
    pub death_progress: f32,
    pub gold: u32,
    pub xp: u32,
    pub level: u32,
    pub xp_to_next: u32,
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

impl Player {
    pub const DASH_SPEED: f32 = 14.0;
    pub const DASH_DURATION: f32 = 0.16;
    pub const DASH_COOLDOWN: f32 = 0.85;
    pub const DASH_COST: f32 = 26.0;
    /// Rises 1.2 m; with the feet tucked up it clears a wall of sandbags.
    const JUMP_SPEED: f32 = 6.2;
    const GRAVITY: f32 = 16.0;
    const JUMP_COST: f32 = 8.0;
    const TUCK: f32 = 0.25;
    /// How far up it reaches an edge from the ground, and after a jump.
    const REACH: f32 = 2.9;
    const JUMP_REACH: f32 = 3.4;
    /// Seconds with the key down that tell climbing from a jump.
    const GRAB_HOLD: f32 = 0.16;
    const CLIMB_COST: f32 = 6.0;
    pub const MAX_GRENADES: u32 = 6;
    /// Of smoke, and of stun, that the waves fill up to.
    pub const MAX_SPECIAL: u32 = 3;
    pub const MELEE_DAMAGE: f32 = 40.0;
    const THROW_TIME: f32 = 0.45;
    /// Seconds with the trigger down until the rotary gun fires.
    const SPIN_UP: f32 = 0.50;

    pub fn new() -> Self {
        let inventory = Inventory::new();
        let stats = inventory.active_stats();
        let ammo = inventory.active_ammo();
        Self {
            moves: Default::default(),
            aboard: None,
            riding: false,
            position: Vec2::ZERO,
            velocity: Vec2::ZERO,
            yaw: 0.0,
            hp: 100.0,
            max_hp: 100.0,
            breath: Breath::default(),
            max_stamina: gait::FULL,
            walking: false,
            inventory,
            outfit: Outfit::Officer,
            civilian: None,
            behind: false,
            hull: 0.0,
            tall: 0.0,
            role: None,
            bind_pose: false,
            inspect_weapon: false,
            ammo,
            max_ammo: stats.mag,
            reload_timer: 0.0,
            building: false,
            reload_duration: stats.reload_time,
            fire_cooldown: 0.0,
            walk_phase: 0.0,
            hit_flash: 0.0,
            muzzle_flash: 0.0,
            dash_timer: 0.0,
            dash_cooldown: 0.0,
            dash_dir: Vec2::Y,
            height: 0.0,
            climb: 0.0,
            airborne: false,
            grab: None,
            perch: None,
            dip: 0.0,
            takeoff: 0.0,
            hold: 0.0,
            stance: Stance::Standing,
            crouch: 0.0,
            prone: 0.0,
            swim_pitch: 0.0,
            bubble_timer: 0.0,
            ripple_timer: 0.0,
            pending_bubble: None,
            pending_ripple: None,
            burdened: false,
            haul_pace: 1.0,
            pinned: 0.0,
            grip: Grip::default(),
            thrown: Toss::default(),
            down: None,
            help: false,
            rush: 0.0,
            haul: None,
            load: 0.0,
            harm: Harm::default(),
            torn: false,
            dry: false,
            offhand: None,
            ready: ItemKind::Grenade,
            offhand_cooldown: 0.0,
            alive: true,
            radius: 0.46,
            is_moving: false,
            is_sprinting: false,
            recoil: 0.0,
            spin: 0.0,
            barrel: 0.0,
            lock: None,
            sights: 0.0,
            fire_mode: FireMode::Semi,
            burst_left: 0,
            trigger_held: false,
            holding_breath: false,
            sway_phase: 0.0,
            last_spread: 0.022,
            recoil_recover_pitch: 0.0,
            light: None,
            wall: None,
            plane: 0.0,
            out: 0.0,
            tilt: 0.0,
            posed: None,
            far_zoom: false,
            zoom: 0.0,
            peer: 0.0,
            peer_to: 0.0,
            recoil_kick: 0.0,
            anim: WeaponAnim::default(),
            death_progress: 0.0,
            gold: 120,
            xp: 0,
            level: 1,
            xp_to_next: 100,
        }
    }

    pub fn reset(&mut self) {
        self.civilian = None;
        self.aboard = None;
        self.riding = false;
        if self.role.take().is_some() {
            self.outfit = Outfit::Officer;
        }
        self.inventory.reset();
        self.ready = ItemKind::Grenade;
        let stats = self.inventory.active_stats();
        self.position = Vec2::ZERO;
        self.velocity = Vec2::ZERO;
        self.yaw = 0.0;
        self.load = 0.0;
        (self.hull, self.tall) = (0.0, 0.0);
        (self.harm, self.torn) = (Harm::default(), false);
        self.hp = 100.0;
        self.max_hp = 100.0;
        self.breath = Breath::default();
        self.max_stamina = gait::FULL;
        self.walking = false;
        self.ammo = self.inventory.active_ammo();
        self.max_ammo = stats.mag;
        self.reload_timer = 0.0;
        self.reload_duration = stats.reload_time;
        self.fire_cooldown = 0.0;
        self.walk_phase = 0.0;
        self.hit_flash = 0.0;
        self.muzzle_flash = 0.0;
        self.dash_timer = 0.0;
        self.dash_cooldown = 0.0;
        self.dash_dir = Vec2::Y;
        self.land();
        (self.burdened, self.dry) = (false, false);
        (self.haul_pace, self.haul, self.rush) = (1.0, None, 0.0);
        self.pinned = 0.0;
        (self.grip, self.thrown, self.down, self.help) = (Grip::default(), Toss::default(), None, false);
        self.offhand = None;
        self.offhand_cooldown = 0.0;
        self.alive = true;
        self.is_moving = false;
        self.is_sprinting = false;
        self.recoil = 0.0;
        (self.spin, self.lock) = (0.0, None);
        self.sights = 0.0;
        self.fire_mode = self.inventory.active.fire_modes()[0];
        self.burst_left = 0;
        self.trigger_held = false;
        self.holding_breath = false;
        self.sway_phase = 0.0;
        self.last_spread = self.inventory.active_stats().spread;
        self.recoil_recover_pitch = 0.0;
        (self.far_zoom, self.zoom) = (false, 0.0);
        (self.peer, self.peer_to) = (0.0, 0.0);
        self.light = None;
        self.recoil_kick = 0.0;
        self.anim.reset();
        self.death_progress = 0.0;
        self.gold = 120;
        self.xp = 0;
        self.level = 1;
        self.xp_to_next = 100;
    }

    /// Weapon that this soldier uses when nobody controls it: the squad only fires bullets.
    /// Looking through a telescopic sight.
    pub fn scoped(&self) -> bool {
        self.sights > 0.8 && self.inventory.active_stats().zoom_fov.is_some()
    }

    /// Aims with the eye against the sights: also from over the shoulder the view goes through them.
    pub fn peers(&self) -> bool {
        self.sights > 0.35 && self.peer_to > 0.0
    }

    /// Vertical field of view in degrees with the sights up.
    pub fn sight_fov(&self) -> f32 {
        let stats = self.inventory.active_stats();
        stats.zoom_fov.map_or(stats.sight_fov * (1.0 - PEER_ZOOM * self.peer), |far| stats.sight_fov * (far / stats.sight_fov).powf(self.zoom))
    }

    fn own_weapon(&self) -> WeaponKind {
        self.inventory.best_for_squad().unwrap_or(self.inventory.active)
    }

    /// Changes places with a soldier of the squad: body, health and weapons. Gold, experience and
    /// level belong to whoever commands.
    pub fn trade_places(&mut self, a: &mut Ally) {
        let mut left = Ally::new(self.role.unwrap_or(Role::Rifleman), self.position, self.yaw, a.formation_angle);
        left.civilian = self.civilian;
        (left.hp, left.max_hp, left.weapon, left.outfit, left.gender) = (self.hp, self.max_hp, self.own_weapon(), self.outfit, self.outfit.gender());
        left.ammo = self.inventory.rounds(left.weapon);
        left.reload = if left.weapon == self.inventory.active { self.reload_timer } else { 0.0 };
        (left.breath, left.walk) = (self.breath, self.walking);
        left.stance = self.stance;
        left.swim_pitch = self.swim_pitch;
        left.swim_y = self.world_pos().y;
        (left.load, left.harm) = (self.load, self.harm);
        left.light = self.light == Some(true);
        left.lift = self.height;
        left.kit = Kit { inventory: self.inventory, role: self.role };
        left.repack();
        if !self.alive {
            left.vital = if self.down.take().is_some() || self.role.is_none() {
                super::allies::Vital::Down(super::allies::BLEED_OUT)
            } else {
                super::allies::Vital::Dead(10.0)
            };
            self.alive = true;
            self.death_progress = 0.0;
        }
        let mut took = std::mem::replace(a, left);
        self.civilian = took.civilian;
        took.stow();

        let kit = took.kit;
        (self.position, self.yaw, self.hp, self.max_hp, self.outfit) = (took.pos, took.yaw, took.hp, took.max_hp, took.outfit);
        (self.inventory, self.role) = (kit.inventory, kit.role);
        let stats = self.inventory.active_stats();
        (self.ammo, self.max_ammo, self.reload_duration) = (self.inventory.active_ammo(), stats.mag, stats.reload_time);
        // A reload under way goes on in the same hands.
        self.reload_timer = if self.inventory.active == took.weapon { took.reload } else { 0.0 };
        (self.fire_cooldown, self.dash_timer) = (0.2, 0.0);
        (self.velocity, self.offhand, self.walk_phase) = (Vec2::ZERO, None, took.walk_phase);
        (self.breath, self.walking) = (took.breath, took.walk);
        self.land();
        self.stance = took.stance;
        self.swim_pitch = took.swim_pitch;
        self.light = took.light.then_some(true);
        (self.load, self.harm, self.torn) = (took.load, took.harm, false);
        (self.crouch, self.prone, self.height) = (took.crouch, took.prone, took.lift);
    }

    /// Uniform and weapons to start with on `map`.
    pub fn dress(&mut self, map: MapId) {
        if map == MapId::Normandy {
            self.outfit = Outfit::Gi;
            self.inventory = Inventory::with(WeaponKind::Garand);
            self.equip_weapon(WeaponKind::Garand);
        } else if map == MapId::Vault {
            // Under the exosuit, only a sidearm.
            self.outfit = Outfit::Marine;
            self.inventory = Inventory::with(WeaponKind::Pistol);
            self.inventory.stock(WeaponKind::Pistol, 3);
            self.equip_weapon(WeaponKind::Pistol);
        } else if map == MapId::Hollow {
            self.outfit = Outfit::Marine;
            self.inventory = Inventory::with(WeaponKind::AssaultRifle);
            self.equip_weapon(WeaponKind::AssaultRifle);
        } else if matches!(self.outfit, Outfit::Gi | Outfit::Marine) && self.role.is_none() {
            self.outfit = Outfit::Officer;
        }
        if map == MapId::Siege {
            self.inventory = Inventory::with(WeaponKind::Smg);
            self.equip_weapon(WeaponKind::Smg);
        }
    }

    pub fn world_pos(&self) -> Vec3 {
        self.aboard.unwrap_or_else(|| self.feet() - Vec3::Y * self.dip)
    }

    /// On top of the box that holds it.
    fn feet(&self) -> Vec3 {
        Vec3::new(self.position.x, terrain_height(self.position.x, self.position.y) + self.height, self.position.y)
    }

    pub fn eye_world_pos(&self) -> Vec3 {
        if self.riding {
            return self.world_pos() + Vec3::Y * 0.80;
        }
        let side = self.lean_out();
        self.world_pos() + Vec3::new(side.x, 1.52 + self.tall - (0.40 * self.crouch + 1.08 * self.prone).max(1.12 * self.grip.laid.max(self.thrown.sunk)) - 0.07 * self.tilt.abs(), side.y)
    }

    /// How far to a side the head is, leaning.
    pub fn lean_out(&self) -> Vec2 {
        lean::right_of(self.yaw) * (self.tilt * lean::OUT * (1.0 - 0.25 * self.crouch) * (1.0 - self.prone))
    }

    /// In first person, with the sights up or against a wall, Q and E lean.
    pub fn leans(&self, input: &InputState) -> bool {
        input.right_down || self.wall.is_some() || self.scoped()
    }

    fn leave_wall(&mut self) {
        if self.wall.take().is_some_and(|w| w.is_low()) && self.stance == Stance::Crouched {
            self.stance = Stance::Standing;
        }
    }

    /// Stuck to a wall it hides, and comes out of it only while it aims: up over a low one, and to the
    /// side at the corner of a tall one. Returns the way it slides along it, and whether it can shoot.
    fn take_cover(&mut self, dt: f32, input: &InputState, fps: bool, aims: bool, ahead: Vec2, way: Vec2, driven: bool, world: &World) -> (Option<Vec2>, bool) {
        let ctrl = input.is_key_just_pressed(KeyCode::ControlLeft) && !driven;
        if ctrl && self.wall.is_some() {
            self.leave_wall();
        } else if ctrl && !self.airborne && self.stance != Stance::Prone && self.haul.is_none() {
            if let Some((hold, at)) = Hold::find(world, self.feet(), self.radius) {
                (self.wall, self.plane) = (Some(hold), at.dot(hold.out));
            }
        }
        // Against the wall, although it may still be on the way
        let feet = self.feet() + self.wall.map_or(Vec3::ZERO, |w| Vec3::new(w.out.x, 0.0, w.out.y) * (self.plane - self.position.dot(w.out)));
        self.wall = self.wall.and_then(|w| w.at(world, feet, self.radius).or_else(|| {
            // Past the end, or it is gone
            self.stance = if w.is_low() { Stance::Standing } else { self.stance };
            None
        }));
        let off = driven || self.airborne || self.harm.crippled() || self.dash_timer > 0.0 || self.stance == Stance::Prone || self.wall.is_some_and(|w| way.dot(w.out) > 0.8);
        if off {
            self.leave_wall();
        }
        let mut tilt = 0.0;
        let (mut slide, mut clear) = (None, true);
        if let Some(w) = self.wall {
            let aims = aims && self.reload_timer <= 0.0 && w.faces(ahead);
            let along = w.out.perp();
            let mut go = along * way.dot(along);
            let corner = w.corner(ahead).filter(|_| !w.is_low());
            if w.is_low() {
                let over = if w.top < 0.92 { Stance::Crouched } else { Stance::Standing };
                self.stance = if aims || !w.faces(ahead) && input.left_down { over } else { Stance::Crouched };
            } else if let Some((side, far)) = corner.filter(|_| aims) {
                // To the very end, and then the trunk out of it
                go = side * (far * 5.0).min(1.4) * (far > 0.06) as u32 as f32 / gait::WALK;
                if far < 0.30 {
                    tilt = side.dot(lean::right_of(self.yaw)).signum();
                }
            }
            for (k, end) in w.ends.iter().enumerate() {
                // Nobody walks past the end of the wall, and whoever leaned out of it goes back in.
                let toward = along * if k == 0 { 1.0 } else { -1.0 };
                let coming_out = tilt != 0.0 || aims && corner.is_some();
                if !coming_out && *end < INSIDE && go.dot(toward) > -0.1 && !w.is_low() {
                    go = -toward * ((INSIDE - end) * 6.0).min(1.0);
                } else if *end <= 0.06 && go.dot(toward) > 0.0 {
                    go = Vec2::ZERO;
                }
            }
            let ready = aims && (w.is_low() || corner.is_some());
            self.out = (self.out + if ready { dt * 5.0 } else { -dt * 5.0 }).clamp(0.0, 1.0);
            clear = !w.faces(ahead) || self.out > 0.7 && (w.is_low() || self.tilt.abs() > 0.6);
            slide = Some(go);
        } else {
            self.out = 0.0;
        }
        if fps && self.leans(input) && !driven && self.stance != Stance::Prone && !self.is_sprinting {
            let hand = input.is_key_down(KeyCode::KeyE) as i32 - input.is_key_down(KeyCode::KeyQ) as i32;
            if hand != 0 {
                tilt = hand as f32;
            }
        }
        if tilt != 0.0 {
            let eye = self.world_pos() + Vec3::Y * (1.45 - 0.40 * self.crouch);
            tilt = lean::room(world, eye, self.yaw, tilt);
        }
        let tilt = self.posed.unwrap_or(tilt);
        self.tilt += (tilt - self.tilt) * (1.0 - (-10.0 * dt).exp());
        if self.tilt.abs() < 1e-3 {
            self.tilt = 0.0;
        }
        (slide, clear)
    }

    pub fn damage_multiplier(&self) -> f32 {
        1.0 + (self.level.saturating_sub(1) as f32) * 0.10
    }

    pub fn add_reward(&mut self, gold: u32, xp: u32) -> bool {
        self.gold = self.gold.saturating_add(gold);
        self.xp = self.xp.saturating_add(xp);
        let mut leveled_up = false;
        while self.xp >= self.xp_to_next {
            self.xp -= self.xp_to_next;
            self.level += 1;
            self.xp_to_next = 100 + (self.level - 1) * 45;
            self.max_hp += 15.0;
            self.hp = (self.hp + 25.0).min(self.max_hp);
            leveled_up = true;
        }
        leveled_up
    }

    pub fn equip_weapon(&mut self, w: WeaponKind) -> bool {
        if self.inventory.equip(w) {
            self.reload_timer = 0.0;
            let stats = self.inventory.active_stats();
            self.max_ammo = stats.mag;
            self.reload_duration = stats.reload_time;
            self.ammo = self.inventory.active_ammo();
            self.fire_mode = w.fire_modes()[0];
            self.burst_left = 0;
            self.anim.trigger_draw(w);
            true
        } else {
            false
        }
    }

    /// Cycles the fire selector mode of the active weapon (Auto / Burst / Semi).
    pub fn cycle_fire_mode(&mut self) -> bool {
        let modes = self.inventory.active.fire_modes();
        if modes.len() <= 1 {
            return false;
        }
        let pos = modes.iter().position(|&m| m == self.fire_mode).unwrap_or(0);
        self.fire_mode = modes[(pos + 1) % modes.len()];
        self.burst_left = 0;
        true
    }

    /// Begins reloading the active weapon, applying tactical-reload speed or per-shell timing.
    fn start_reload(&mut self) {
        let w = self.inventory.active;
        let stats = self.inventory.active_stats();
        self.reload_duration = if w.is_shell_fed() {
            (stats.reload_time / stats.mag.max(1) as f32).max(0.28)
        } else if self.ammo > 0 && w.has_chamber() {
            // Tactical reload: round already chambered, no slide/bolt rack needed.
            stats.reload_time * 0.80
        } else {
            stats.reload_time
        };
        self.reload_timer = self.reload_duration;
    }

    /// Current FPS weapon sway offset `(yaw_rad, pitch_rad)` while aiming down sights.
    pub fn aim_sway(&self) -> Vec2 {
        if self.sights < 0.05 || self.holding_breath {
            return Vec2::ZERO;
        }
        let fatigue = 1.0 + (1.0 - (self.breath.left / self.max_stamina.max(1.0)).clamp(0.0, 1.0)) * 1.1;
        let posture = 1.0 - 0.45 * self.crouch - 0.78 * self.prone;
        let amp = if self.inventory.active.is_scoped() { 0.0042 } else { 0.0018 } * self.sights * fatigue * posture;
        Vec2::new(self.sway_phase.sin() * amp, (self.sway_phase * 2.0).sin() * amp * 0.65)
    }

    pub fn forward_xz(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }

    pub fn is_reloading(&self) -> bool {
        self.reload_timer > 0.0
    }

    pub fn reload_progress(&self) -> f32 {
        if self.reload_timer <= 0.0 || self.reload_duration <= 0.0 {
            0.0
        } else {
            1.0 - (self.reload_timer / self.reload_duration).clamp(0.0, 1.0)
        }
    }

    pub fn take_damage(&mut self, amount: f32) -> bool {
        if !self.alive {
            return self.hurt_down(amount);
        }
        if self.hull > 0.0 {
            // Whoever loses the suit does not lose anything else with it.
            self.hull = (self.hull - amount).max(0.0);
            return false;
        }
        // Brief damage reduction while mid-dash, then equipped armor absorbs its share.
        let scaled = if self.dash_timer > 0.0 {
            amount * 0.25
        } else {
            amount
        };
        let after_armor = self.inventory.loadout.absorb_damage(scaled);
        self.hp = (self.hp - after_armor).max(0.0);
        self.hit_flash = 1.0;
        if self.hp <= 0.0 {
            self.alive = false;
            self.falls_wounded(amount);
            return true;
        }
        false
    }

    /// A wound in the legs: it hurts, but it does not kill.
    pub fn hurt_legs(&mut self, amount: f32) {
        if self.hull > 0.0 {
            self.take_damage(amount);
        } else if self.down.is_some() {
            self.hurt_down(amount);
        } else if self.alive {
            self.hp = self.harm.hit_legs(self.hp, self.max_hp, amount);
            self.hit_flash = 1.0;
        }
    }

    /// Medicine: health, legs and blood. `share` from 0 to 1.
    pub fn treat(&mut self, health: f32, share: f32) {
        self.hp = (self.hp + health).min(self.max_hp);
        self.harm.mend(share * 1.6);
        self.harm.status.cure(share);
    }

    /// Has something that medicine can do something about.
    pub fn needs_care(&self) -> bool {
        self.hp < self.max_hp - 0.5 || self.load > 0.0 || self.harm.needs_care()
    }

    /// Puts the player on some floor.
    pub fn stand_at(&mut self, feet: Vec3) {
        self.land();
        (self.position, self.height) = (Vec2::new(feet.x, feet.z), feet.y - terrain_height(feet.x, feet.z));
    }

    /// Back on the ground at once, as when boarding a vehicle.
    pub fn land(&mut self) {
        self.height = 0.0;
        self.climb = 0.0;
        self.airborne = false;
        (self.grab, self.perch) = (None, None);
        (self.wall, self.out, self.tilt) = (None, 0.0, 0.0);
        self.stance = Stance::Standing;
        self.swim_pitch = 0.0;
        self.bubble_timer = 0.0;
        self.ripple_timer = 0.0;
        self.pending_bubble = None;
        self.pending_ripple = None;
    }

    /// Drains queued underwater air-bubble and surface ripple emission points for VFX/water-contact hooks.
    pub fn take_swim_fx(&mut self) -> (Option<Vec3>, Option<Vec3>) {
        (self.pending_bubble.take(), self.pending_ripple.take())
    }

    /// Gets into a vehicle, on its feet and with nothing in between.
    pub fn mount(&mut self, riding: bool) {
        self.land();
        self.dip = 0.0;
        (self.crouch, self.prone, self.sights, self.reload_timer) = (0.0, 0.0, 0.0, 0.0);
        (self.riding, self.muzzle_flash, self.velocity) = (riding, 0.0, Vec2::ZERO);
    }

    /// Takes a stance, or stands up again if it is already in it.
    pub fn toggle_stance(&mut self, stance: Stance) {
        if self.harm.crippled() {
            // On the knees at most
            self.stance = if stance == Stance::Crouched && self.stance != Stance::Crouched { stance } else { Stance::Prone };
            return;
        }
        if self.wall.is_some_and(|w| w.is_low() || stance == Stance::Prone) {
            self.leave_wall();
        }
        if self.alive && !self.airborne && !self.stance.is_swimming() {
            self.stance = if self.stance == stance { Stance::Standing } else { stance };
        }
    }

    /// Share of the body that a bullet can reach.
    pub fn exposure(&self) -> f32 {
        1.0 - 0.35 * self.crouch - 0.65 * self.prone
    }

    /// How steady the weapon is: spread and recoil against standing.
    fn steadiness(&self) -> f32 {
        self.brace().spread
    }

    fn brace(&self) -> crate::game::weapons::Brace {
        self.inventory.active.brace(self.crouch, self.prone, self.velocity.length())
    }

    /// The pose on its way to the stance: how much it kneels and how much it lies.
    pub fn pose(&self) -> (f32, f32) {
        (self.crouch, self.prone)
    }

    fn use_offhand(&mut self, what: Offhand, time: f32, pause: f32) -> bool {
        if !self.alive || self.aboard.is_some() || self.offhand_cooldown > 0.0 || self.is_reloading() {
            return false;
        }
        self.offhand = Some((what, 0.0));
        self.offhand_cooldown = time + pause;
        self.fire_cooldown = self.fire_cooldown.max(time);
        true
    }

    /// Starts a blow. The caller resolves who gets it.
    pub fn melee(&mut self) -> bool {
        self.use_offhand(Offhand::Knife, STRIKE_TIME, 0.2)
    }

    /// Quick-swaps to the last weapon or next weapon in the configured Q loadout.
    pub fn quick_swap(&mut self) -> bool {
        if let Some(w) = self.inventory.quick_swap() {
            let stats = w.stats();
            self.ammo = self.inventory.active_ammo();
            self.max_ammo = stats.mag;
            self.reload_timer = 0.0;
            self.reload_duration = 0.0;
            self.zoom = 0.0;
            true
        } else {
            false
        }
    }

    /// Throws a grenade of the kind that is ready (or selected in Q loadout), or of the next one that is left.
    pub fn throw_grenade(&mut self) -> Option<ItemKind> {
        if self.inventory.pack.count(self.ready) == 0 {
            self.next_grenade();
        }
        let kind = self.ready;
        let held = match kind {
            ItemKind::Smoke => MeshId::SmokeGrenade,
            ItemKind::Stun | ItemKind::Flashbang => MeshId::StunGrenade,
            _ => MeshId::HandGrenade,
        };
        let thrown = self.inventory.pack.count(kind) > 0 && self.use_offhand(Offhand::Throw(held), Self::THROW_TIME, 0.3);
        let thrown = thrown && self.inventory.use_grenade(kind);
        if thrown && self.inventory.pack.count(kind) == 0 {
            self.next_grenade();
        }
        thrown.then_some(kind)
    }

    /// Changes what G throws to the next kind that is on the belt.
    pub fn next_grenade(&mut self) {
        let all = ItemKind::THROWN;
        let now = all.iter().position(|&k| k == self.ready).unwrap_or(0);
        if let Some(next) = (1..=all.len()).map(|k| all[(now + k) % all.len()]).find(|&k| self.inventory.pack.count(k) > 0) {
            self.ready = next;
        }
    }

    fn jump(&mut self) {
        if self.stance.is_swimming() {
            return;
        }
        if self.stance != Stance::Standing {
            self.stance = Stance::Standing;
            return;
        }
        if !self.airborne && self.breath.pay(Self::JUMP_COST) {
            self.takeoff = self.feet().y;
            self.climb = Self::JUMP_SPEED;
            self.airborne = true;
        }
    }

    /// Edge in reach toward `dir`: where the feet would end.
    fn ledge(&self, dir: Vec2, world: &World) -> Option<(Vec3, Option<Owner>)> {
        let feet = self.feet().y;
        let high = if self.airborne { self.takeoff + Self::JUMP_REACH } else { feet + Self::REACH };
        world.ledge(self.position, dir, self.radius, feet + 0.35, high)
    }

    /// There is something in front that it can climb and would not just step over.
    pub fn can_climb(&self, world: &World) -> bool {
        self.alive && self.aboard.is_none() && self.grab.is_none() && !self.airborne && self.ledge(self.forward_xz(), world).is_some()
    }

    pub fn climbing(&self) -> bool {
        self.grab.is_some()
    }

    fn start_climb(&mut self, dir: Vec2, world: &World) {
        let Some((to, owner)) = self.ledge(dir, world) else { return };
        if !self.breath.pay(Self::CLIMB_COST) {
            return;
        }
        let from = self.feet();
        self.grab = Some(Grab { from, to, owner, t: 0.0, time: 0.22 + 0.26 * (to.y - from.y) });
        self.yaw = dir.x.atan2(dir.y);
        (self.stance, self.velocity, self.climb, self.airborne) = (Stance::Standing, Vec2::ZERO, 0.0, true);
        (self.sights, self.reload_timer, self.offhand) = (0.0, 0.0, None);
    }

    /// Pulls itself up to the edge, and then over it.
    fn haul(&mut self, dt: f32, mut g: Grab, world: &World) {
        if let Some(owner) = g.owner {
            (g.from, g.to) = (world.carried(owner, g.from), world.carried(owner, g.to));
        }
        g.t = (g.t + dt / g.time).min(1.0);
        let ease = |a: f32, b: f32| {
            let k = ((g.t - a) / (b - a)).clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        };
        let (up, over) = (ease(0.0, 0.78), ease(0.55, 1.0));
        let (from, to) = (Vec2::new(g.from.x, g.from.z), Vec2::new(g.to.x, g.to.z));
        self.position = from.lerp(to, over);
        let feet = g.from.y + (g.to.y - g.from.y) * up;
        self.height = feet - terrain_height(self.position.x, self.position.y);
        self.crouch = (g.t * std::f32::consts::PI).sin().max(0.0) * over;
        self.grab = Some(g);
        if g.t >= 1.0 {
            let height = self.height;
            self.land();
            (self.height, self.perch) = (height, g.owner);
        }
    }

    /// The feet follow the shape of a car.
    fn settle(&mut self, dt: f32, world: &World) {
        let dip = if self.height > 0.5 { world.dip(self.position, self.feet().y) } else { 0.0 };
        self.dip += (dip - self.dip) * (1.0 - (-16.0 * dt).exp());
    }

    /// Moves to `next`, over what the feet clear, and lets gravity act.
    pub(super) fn travel(&mut self, dt: f32, next: Vec2, world: &World) {
        let mut next = next;
        // What it stands on may have moved
        if let Some(owner) = self.perch.take() {
            let (old, new) = (self.feet(), world.carried(owner, self.feet()));
            next += Vec2::new(new.x - old.x, new.z - old.z);
            self.position += Vec2::new(new.x - old.x, new.z - old.z);
            self.height = new.y - terrain_height(self.position.x, self.position.y);
        }
        let feet = terrain_height(self.position.x, self.position.y) + self.height;
        if world.town.is_some() || world.indoors(Vec3::new(next.x, feet, next.y)) || world.indoors(self.feet()) {
            return self.travel_floors(dt, next, feet, world);
        }
        if !self.airborne && self.height <= 0.0 {
            self.position = world.leave_hulls(world.resolve_circle_swimmable(next, self.radius, f32::NEG_INFINITY), self.radius, feet);
            let new_base = terrain_height(self.position.x, self.position.y);
            if new_base < feet - 0.65 && world.water_sample(self.position).is_some_and(|w| w.swimmable) {
                // Stepped off a high edge (e.g. aircraft carrier deck) into water: fall under gravity.
                self.takeoff = feet;
                self.airborne = true;
                self.climb = 0.0;
                self.height = feet - new_base;
            }
            return;
        }
        let reach = feet + if self.airborne { Self::TUCK } else { 0.05 };
        self.position = world.leave_hulls(world.resolve_circle_swimmable(next, self.radius, reach), self.radius, reach);
        let base = terrain_height(self.position.x, self.position.y);
        let water_floor = world
            .water_sample(self.position)
            .filter(|w| w.swimmable && w.depth >= 0.85)
            .map(|w| w.bed_y);
        let ground = world.support(self.position, reach);
        let ground = water_floor.map_or(ground, |bed| if (ground - base).abs() < 0.05 { bed.min(ground) } else { ground });
        let roof = world.hull_roof(self.position, reach);
        let support = roof.map_or(ground, |r| r.1.max(ground));
        let perch = roof.filter(|r| r.1 >= ground).map(|r| r.0);
        if self.airborne {
            self.climb -= Self::GRAVITY * dt;
            let feet = feet + self.climb * dt;
            if self.climb <= 0.0 && feet <= support {
                self.land();
                (self.height, self.perch) = (support - base, perch);
            } else {
                let min_height = water_floor.map_or(0.0, |bed| (bed - base).min(0.0));
                self.height = (feet - base).max(min_height);
            }
        } else if support < feet - 0.05 {
            // Walked off the edge
            self.takeoff = feet;
            self.airborne = true;
            self.climb = 0.0;
            let min_height = water_floor.map_or(0.0, |bed| (bed - base).min(0.0));
            self.height = (feet - base).max(min_height);
        } else {
            (self.height, self.perch) = (support - base, perch);
        }
    }

    /// Water on any swimmable map holds the soldier above its bed and allows surface swimming and diving.
    fn swim(&mut self, dt: f32, movement: Vec2, vertical: f32, sprint: bool, world: &World) -> bool {
        if self.perch.is_some() || world.map_id == MapId::Devonian {
            return false;
        }
        let feet = self.feet();
        if world.indoors(feet) {
            return false;
        }
        const SWIM_MIN_DEPTH: f32 = 0.85;
        let can_swim_at = |p: Vec2| {
            world.water_sample(p).filter(|w| {
                w.swimmable
                    && w.depth >= SWIM_MIN_DEPTH
                    && (feet.y < w.surface_y - 0.55
                        || (self.airborne && feet.y < w.surface_y)
                        || (!self.airborne && feet.y <= w.surface_y + 0.05))
            })
        };
        let sprinting = sprint && self.breath.can_sprint() && movement.length_squared() > 0.01 && vertical >= 0.0;
        let speed = if vertical < 0.0 {
            2.5
        } else if sprinting {
            3.4
        } else {
            2.8
        };
        let next = world.clear_of_walls(self.position + movement * (speed * dt), self.radius);
        let (at, water) = if let Some(water) = can_swim_at(next) {
            (next, water)
        } else if let Some(water) = can_swim_at(self.position) {
            let shore_y = terrain_height(next.x, next.y);
            let shallow_or_dry = world
                .water_sample(next)
                .map_or(true, |w| !w.swimmable || w.depth < SWIM_MIN_DEPTH);
            if shallow_or_dry && shore_y <= water.surface_y + 0.55 && shore_y <= feet.y + 1.45 {
                self.position = next;
                self.land();
                return true;
            }
            (self.position, water)
        } else {
            return false;
        };
        let base = terrain_height(at.x, at.y);
        let floor = water.bed_y + 0.25;
        let surface_feet = (water.surface_y - 1.25).max(water.bed_y);
        let max_feet = (water.surface_y - 0.75).max(water.bed_y);
        let start_y = if self.airborne && self.climb < -2.0 {
            // Splash dive momentum when plunging into water from a height (e.g. carrier flight deck).
            (feet.y + self.climb.clamp(-12.0, 0.0) * 0.10).clamp(floor.min(max_feet), max_feet)
        } else {
            feet.y
        };
        let y = if vertical == 0.0 {
            if start_y < surface_feet {
                start_y + (surface_feet - start_y).clamp(0.0, 1.65 * dt)
            } else {
                start_y + (surface_feet - start_y).clamp(-2.0 * dt, 0.0)
            }
        } else {
            start_y + vertical * 2.4 * dt
        };
        self.velocity = (at - self.position) / dt.max(0.001);
        self.position = at;
        let prev_pitch = self.swim_pitch;
        let prev_bubble = self.bubble_timer;
        let prev_ripple = self.ripple_timer;
        self.land();
        let clamped_y = y.clamp(floor.min(max_feet), max_feet);
        self.height = clamped_y - base;
        let submerged = clamped_y < surface_feet - 0.20 || (vertical < 0.0 && clamped_y < surface_feet - 0.05);
        self.stance = if submerged { Stance::SwimDive } else { Stance::SwimSurface };
        let vy = (clamped_y - start_y) / dt.max(0.001);
        let target_pitch = if submerged {
            vy.atan2(self.velocity.length().max(0.25)).clamp(-1.134, 1.134)
        } else {
            0.0
        };
        self.swim_pitch = prev_pitch + (target_pitch - prev_pitch) * (1.0 - (-8.0 * dt).exp());
        if submerged {
            self.bubble_timer = prev_bubble + dt;
            if self.bubble_timer >= 0.42 {
                self.bubble_timer -= 0.42;
                let fwd = self.forward_xz();
                self.pending_bubble = Some(self.eye_world_pos() + Vec3::new(fwd.x * 0.14, -0.05, fwd.y * 0.14));
            }
            self.ripple_timer = 0.0;
        } else {
            let interval = if self.velocity.length_squared() > 0.25 { 0.28 } else { 0.55 };
            self.ripple_timer = prev_ripple + dt;
            if self.ripple_timer >= interval {
                self.ripple_timer -= interval;
                self.pending_ripple = Some(Vec3::new(at.x, water.surface_y, at.y));
            }
            self.bubble_timer = 0.0;
        }
        self.is_sprinting = sprinting;
        self.dash_timer = 0.0;
        true
    }

    /// `travel` between the floors of a building: up steps and flights of stairs, under ceilings, and
    /// down when it walks off an edge.
    fn travel_floors(&mut self, dt: f32, next: Vec2, feet: f32, world: &World) {
        let low = feet + 0.05;
        if let Some(y) = super::soil::climb_out(self.position, next, feet, dt).filter(|_| !self.airborne) {
            self.height = y - terrain_height(self.position.x, self.position.y);
            return;
        }
        self.position = world.leave_hulls(world.settle(next, self.radius, feet), self.radius, low);
        let roof = world.hull_roof(self.position, low);
        let base = terrain_height(self.position.x, self.position.y);
        let ground = world.rest(Vec3::new(self.position.x, feet, self.position.y)).max(world.support(self.position, low));
        let support = roof.map_or(ground, |r| r.1.max(ground));
        let perch = roof.filter(|r| r.1 >= ground).map(|r| r.0);
        if self.airborne {
            self.climb -= Self::GRAVITY * dt;
            let mut feet = feet + self.climb * dt;
            // The head stops at the ceiling.
            if let Some(most) = world.ceiling(self.position, feet) {
                if feet > most && self.climb > 0.0 {
                    (feet, self.climb) = (most, 0.0);
                }
            }
            if self.climb <= 0.0 && feet <= support {
                self.land();
                (self.height, self.perch) = (support - base, perch);
            } else {
                self.height = (feet - base).max(0.0);
            }
        } else if support < feet - 0.30 {
            (self.takeoff, self.airborne, self.climb, self.height) = (feet, true, 0.0, feet - base);
        } else {
            (self.height, self.perch) = (support - base, perch);
        }
    }

    /// `aim` is the point under the cursor in the tactical view. `drive` replaces the movement and
    /// fire keys in the command view.
    pub fn update(
        &mut self,
        dt: f32,
        input: &InputState,
        camera: &TacticalCamera,
        world: &World,
        aim: Option<Vec3>,
        drive: Option<Drive>,
    ) -> Option<ShotFired> {
        let aim = drive.map_or(aim, |d| d.aim);
        let tap = drive.is_none() && self.fire_mode == FireMode::Semi && input.left_just_pressed;
        let trigger = drive.map_or(input.left_down || tap, |d| d.fire);
        let was_airborne = self.airborne;
        self.dry = false;
        self.burdened = self.inventory.pack.weight() > items::CARRY;
        let (_, recoil_recover) = self.inventory.active.recoil_profile();
        self.hit_flash = (self.hit_flash - dt * 4.5).max(0.0);
        self.muzzle_flash = (self.muzzle_flash - dt * 16.0).max(0.0);
        self.recoil = (self.recoil - dt * recoil_recover * if camera.is_fps() { 0.39 } else { 1.0 }).max(0.0);
        self.recoil_kick = (self.recoil_kick - dt * 11.0).max(0.0);
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);
        self.dash_cooldown = (self.dash_cooldown - dt).max(0.0);
        self.sway_phase = (self.sway_phase + dt * 1.65) % std::f32::consts::TAU;

        self.offhand_cooldown = (self.offhand_cooldown - dt).max(0.0);
        self.offhand = self.offhand.and_then(|(what, t)| {
            let t = t + dt / if what == Offhand::Knife { STRIKE_TIME } else { Self::THROW_TIME };
            (t < 1.0).then_some((what, t))
        });
        let crawls = self.harm.crippled() && self.aboard.is_none();
        if self.alive {
            self.harm.rest(dt);
        }
        if crawls && self.stance == Stance::Standing {
            self.stance = Stance::Prone;
        }
        let ease = 1.0 - (-9.0 * dt).exp();
        self.crouch += ((self.stance == Stance::Crouched) as u32 as f32 - self.crouch) * ease;
        self.prone += ((self.stance == Stance::Prone) as u32 as f32 - self.prone) * ease;

        if self.is_tossed(dt, world) {
            return None;
        }
        if self.down.is_some() {
            self.drag(dt, drive.map_or(Vec2::ZERO, |d| d.dir), camera, world);
            return None;
        }
        if !self.alive {
            self.velocity = Vec2::ZERO;
            self.travel(dt, self.position, world);
            self.death_progress = (self.death_progress + dt * 2.5).min(1.0);
            return None;
        }

        // Aim down the sights: RMB in first person, or AI driver in command view (while stationary/walking).
        let raise = if let Some(d) = drive {
            d.aim_sights && self.velocity.length() <= gait::WALK * 1.25 && self.reload_timer <= 0.0
        } else {
            input.right_down && camera.is_fps() && self.reload_timer <= 0.0 && self.dash_timer <= 0.0
        };
        self.sights = self.inventory.active.update_sights(self.sights, raise, dt);

        // Hold breath (Shift while ADS in FPS) to eliminate sight sway at the cost of breath.
        let shift_down = input.is_key_down(KeyCode::ShiftLeft) || input.is_key_down(KeyCode::ShiftRight);
        if camera.is_fps() && drive.is_none() && self.sights > 0.7 && shift_down && self.breath.can_sprint() {
            self.holding_breath = true;
            self.breath.pay(14.0 * dt);
            if self.breath.left <= 0.5 {
                self.breath.spent = true;
                self.holding_breath = false;
            }
        } else {
            self.holding_breath = false;
        }

        // Fire mode selector (Period on all maps; K outside construction maps).
        let build_map = matches!(world.map_id, MapId::Desert | MapId::Terraformation);
        if drive.is_none() && (input.is_key_just_pressed(KeyCode::Period) || (!build_map && input.is_key_just_pressed(KeyCode::KeyK))) {
            self.cycle_fire_mode();
        }

        // The wheel changes the zoom of a telescopic sight
        if self.scoped() {
            if input.scroll_delta.abs() > 1e-4 {
                self.far_zoom = input.scroll_delta > 0.0;
            }
        } else if self.inventory.active_stats().zoom_fov.is_none() && self.sights > 0.35 && camera.is_fps() && drive.is_none() {
            // Without a scope, it brings the eye closer to the sights.
            if input.scroll_delta.abs() > 1e-4 {
                self.peer_to = (self.peer_to + PEER_NOTCH * input.scroll_delta.signum()).clamp(0.0, 1.0);
            }
        } else if self.sights < 0.05 {
            self.peer_to = 0.0;
        }
        self.peer += (self.peer_to - self.peer) * (1.0 - (-11.0 * dt).exp());
        self.zoom += (self.far_zoom as u32 as f32 - self.zoom) * (1.0 - (-14.0 * dt).exp());

        // Quick-equip weapons with Digit1..Digit9 and Digit0
        const WEAPON_KEYS: [KeyCode; 10] = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
            KeyCode::Digit0,
        ];
        if drive.is_none() {
            for (i, &key) in WEAPON_KEYS.iter().enumerate() {
                if input.is_key_just_pressed(key) {
                    if let Some(w) = self.inventory.choose((i + 1) % 10) {
                        self.equip_weapon(w);
                    }
                }
            }
        }

        // Keep cached ammo/reload stats synced in case inventory changed externally (e.g. shop)
        let stats = self.inventory.active_stats();
        self.max_ammo = stats.mag;
        if self.reload_timer <= 0.0 {
            self.reload_duration = stats.reload_time;
        }
        self.ammo = self.inventory.active_ammo();

        // The barrels need a moment to turn before the first round, and to stop.
        let turning = trigger && self.inventory.active == WeaponKind::Gatling && self.reload_timer <= 0.0 && self.ammo > 0;
        self.spin = if turning { (self.spin + dt / Self::SPIN_UP).min(1.0) } else { (self.spin - dt * 1.1).max(0.0) };
        self.barrel = (self.barrel + self.spin * 34.0 * dt) % std::f32::consts::TAU;

        // Handle reload timer (shell-by-shell for tube shotguns, full mag swap for magazine guns).
        if self.reload_timer > 0.0 {
            // Pulling the trigger with a shell already chambered interrupts a shotgun shell-by-shell reload.
            if trigger && self.inventory.active.is_shell_fed() && self.ammo > 0 {
                self.reload_timer = 0.0;
            } else {
                self.reload_timer -= dt;
                if self.reload_timer <= 0.0 {
                    if self.inventory.active.is_shell_fed() {
                        if self.inventory.load_one_shell() && self.inventory.active_ammo() < stats.mag && self.inventory.can_reload() {
                            self.reload_timer = self.reload_duration;
                        } else {
                            self.reload_timer = 0.0;
                        }
                    } else {
                        self.reload_timer = 0.0;
                        self.inventory.reload();
                    }
                    self.ammo = self.inventory.active_ammo();
                }
            }
        }

        // Manual reload trigger
        if drive.is_none()
            && input.is_key_just_pressed(KeyCode::KeyR)
            && !self.building
            && self.reload_timer <= 0.0
            && self.inventory.can_reload()
        {
            self.start_reload();
        }

        // Camera-relative movement direction on XZ plane
        let cam_fwd = camera.forward_xz().normalize_or_zero();
        let cam_right = camera.right_xz().normalize_or_zero();

        let mut move_input = Vec2::ZERO;
        if input.is_key_down(KeyCode::KeyW) || input.is_key_down(KeyCode::ArrowUp) {
            move_input += cam_fwd;
        }
        if input.is_key_down(KeyCode::KeyS) || input.is_key_down(KeyCode::ArrowDown) {
            move_input -= cam_fwd;
        }
        if input.is_key_down(KeyCode::KeyD) || input.is_key_down(KeyCode::ArrowRight) {
            move_input += cam_right;
        }
        if input.is_key_down(KeyCode::KeyA) || input.is_key_down(KeyCode::ArrowLeft) {
            move_input -= cam_right;
        }

        if let Some(d) = drive {
            move_input = d.dir;
        }

        // Against a wall
        let ahead = if camera.is_fps() {
            Vec2::new(camera.fps_yaw.sin(), camera.fps_yaw.cos())
        } else {
            aim.map_or(self.forward_xz(), |a| Vec2::new(a.x - self.position.x, a.z - self.position.y).normalize_or(self.forward_xz()))
        };
        let run = input.is_key_down(KeyCode::ShiftLeft) || input.is_key_down(KeyCode::ShiftRight);
        let aims = input.right_down || trigger;
        let (slide, clear) = self.take_cover(dt, input, camera.is_fps(), aims, ahead, move_input.normalize_or_zero(), drive.is_some() || run && move_input != Vec2::ZERO, world);
        let trigger = trigger && clear;
        if let Some(w) = self.wall {
            self.position += w.out * (self.plane - self.position.dot(w.out)) * (1.0 - (-14.0 * dt).exp());
        }

        let has_move = move_input.length_squared() > 0.001;
        if has_move {
            move_input = move_input.normalize();
        }
        self.is_moving = has_move;

        let ascend = input.is_key_down(KeyCode::Space);
        let descend = input.is_key_down(KeyCode::ControlLeft) || input.is_key_down(KeyCode::ControlRight);
        let swimming = drive.is_none() && self.grab.is_none() && !crawls
            && self.swim(dt, move_input, ascend as u8 as f32 - descend as u8 as f32, run, world);

        if !swimming && self.stance.is_swimming() {
            self.stance = Stance::Standing;
            self.swim_pitch = 0.0;
        }

        if !swimming && input.is_key_just_pressed(KeyCode::Space) && drive.is_none() {
            if crawls {
                self.stance = Stance::Crouched;
            } else {
                self.jump();
            }
        }
        self.hold = if !swimming && ascend && drive.is_none() && !crawls { self.hold + dt } else { 0.0 };
        if self.hold > Self::GRAB_HOLD && self.grab.is_none() {
            self.start_climb(if has_move { move_input } else { self.forward_xz() }, world);
        }
        if let Some(g) = self.grab {
            self.haul(dt, g, world);
            self.settle(dt, world);
            return None;
        }

        // Tactical dash (T, which rebuilds the experiment in the labs)
        if !swimming && input.is_key_just_pressed(KeyCode::KeyT)
            && drive.is_none()
            && !matches!(world.map_id, MapId::PhysicsLab | MapId::WaterLab)
            && self.dash_cooldown <= 0.0
            && self.breath.left >= Self::DASH_COST
            && !self.burdened
            && self.haul_pace >= 1.0
            && !crawls
        {
            self.stance = Stance::Standing;
            self.dash_timer = Self::DASH_DURATION;
            self.dash_cooldown = Self::DASH_COOLDOWN;
            self.breath.pay(Self::DASH_COST);
            self.dash_dir = if has_move {
                move_input
            } else {
                self.forward_xz()
            };
        }

        if input.is_key_just_pressed(KeyCode::CapsLock) && drive.is_none() {
            self.walking = !self.walking;
        }

        // Sprint logic (Shift)
        let wants_sprint = !swimming && has_move
            && !crawls
            && drive.map_or(input.is_key_down(KeyCode::ShiftLeft) || input.is_key_down(KeyCode::ShiftRight), |d| d.run);
        // Nobody runs on their knees.
        if wants_sprint {
            self.stance = Stance::Standing;
        }
        if swimming {
            self.breath.go(dt, self.velocity.length(), self.max_stamina);
        } else if self.dash_timer > 0.0 {
            self.dash_timer -= dt;
            self.is_sprinting = false;
            self.velocity = self.dash_dir * Self::DASH_SPEED;
        } else {
            // Whoever shoots slows down to a run.
            let shooting = trigger && drive.is_none();
            let can_sprint = wants_sprint && self.breath.can_sprint() && self.sights < 0.5 && !shooting && !self.burdened && self.haul_pace >= 1.0;
            self.is_sprinting = can_sprint;
            let target_speed = match self.stance {
                Stance::Standing if can_sprint => gait::SPRINT,
                Stance::Standing if self.walking && !wants_sprint => gait::WALK,
                Stance::Standing => gait::RUN * self.breath.legs(),
                Stance::Crouched if !crawls => gait::CROUCH,
                Stance::SwimSurface => 2.8,
                Stance::SwimDive => 2.5,
                _ => gait::CRAWL,
            };
            self.breath.go(dt, if has_move { target_speed } else { 0.0 }, self.max_stamina);
            // The rotary gun weighs, and more while it turns
            let load = if self.inventory.active == WeaponKind::Gatling { 0.84 - 0.30 * self.spin } else { 1.0 };
            let load = if self.burdened { load * items::BURDENED } else { load } * super::infection::pace(self.load) * self.harm.status.pace();
            self.rush = (self.rush - dt).max(0.0);
            let load = load * self.haul_pace * if self.rush > 0.0 { RUSH_SPEED } else { 1.0 } * (1.0 - 0.85 * self.pinned);
            let mut target_vel = move_input * target_speed * load * (1.0 - 0.45 * self.sights);
            if raise || drive.is_some_and(|d| d.aim_sights) || self.sights > 0.4 {
                target_vel = target_vel.clamp_length_max(gait::WALK);
            }
            let (grip, pace) = if self.airborne { (1.0, 1.0) } else {
                super::harm::footing(world.map_id, self.position, self.height, target_vel)
            };
            target_vel *= pace;
            let accel = 1.0 - (if self.airborne { -4.0 } else { -7.0 * grip } * dt).exp();
            // Along a wall there is no momentum that takes anybody past its end.
            self.velocity = slide.map_or(self.velocity.lerp(target_vel, accel), |s| s * gait::WALK);
        }

        if !swimming {
            self.travel(dt, self.position + self.velocity * dt, world);
        }
        self.settle(dt, world);
        if was_airborne && !self.airborne {
            self.anim.trigger_land(1.0);
        }
        let r_xz = camera.fps_right();
        let strafe = self.velocity.dot(Vec2::new(r_xz.x, r_xz.z).normalize_or(Vec2::X));
        let reload_prog = self.reload_progress();
        self.anim.update(
            dt,
            self.inventory.active,
            camera.fps_yaw,
            camera.fps_pitch,
            strafe,
            self.is_sprinting,
            self.sights,
            reload_prog,
        );

        let speed = self.velocity.length();
        if swimming {
            self.walk_phase += dt * (1.8 + speed * 1.35);
        } else if self.airborne {
            // The legs hold the stride until the landing
        } else if speed > 0.35 {
            self.walk_phase += dt * speed * gait::cadence(speed);
        } else {
            // Gently settle legs back toward neutral
            self.walk_phase += dt * 1.5;
        }

        let mut aligned = false;
        // Aiming
        let aim = if camera.is_fps() { aim } else { self.lock.or(aim) };
        if camera.is_fps() {
            self.yaw = camera.fps_yaw;
        } else if let Some(w) = self.wall.filter(|w| !aims && w.faces(ahead)) {
            // Its back against the wall
            let turn = (w.out.x.atan2(w.out.y) - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            self.yaw += turn * (1.0 - (-12.0 * dt).exp());
        } else {
            if let Some(aim) = aim {
                let to_aim = Vec2::new(aim.x - self.position.x, aim.z - self.position.y);
                if to_aim.length_squared() > 0.04 {
                    let goal = to_aim.x.atan2(to_aim.y);
                    if let Some(d) = drive {
                        self.yaw = gait::track(self.yaw, goal, self.sights, dt);
                        aligned = gait::lined_up(self.yaw, goal, speed, self.sights, d.aim_sights);
                    } else {
                        self.yaw = goal;
                    }
                }
            } else if speed > 0.5 {
                self.yaw = self.velocity.x.atan2(self.velocity.y);
            }
        }

        // Shooting (LMB) with fire mode selector (Auto / Burst / Semi)
        let just_pulled = trigger && (tap || !self.trigger_held);
        self.trigger_held = trigger;
        if just_pulled && self.fire_mode == FireMode::Burst && drive.is_none() {
            self.burst_left = 3;
        }
        let wants_fire = if drive.is_some() {
            trigger && aligned
        } else {
            match self.fire_mode {
                FireMode::Auto => trigger,
                FireMode::Semi => just_pulled,
                FireMode::Burst => self.burst_left > 0,
            }
        };
        let move_mult = if self.is_sprinting {
            1.65
        } else if self.is_moving {
            1.28
        } else {
            1.0
        };
        // Through a telescopic sight the bullet goes where the cross points.
        let steady = if stats.zoom_fov.is_some() { 0.985 } else { 0.82 };
        let steady_scope = world.map_id == super::ids::MapId::Leo && self.scoped();
        let cone = if camera.is_fps() && stats.pellets == 1 { 0.36 + self.recoil * 1.42 } else { 0.55 + self.recoil * 1.25 };
        let max_spread = (if steady_scope { 0.001 } else { stats.spread }) * move_mult * cone * (1.0 - steady * self.sights) * self.steadiness();
        self.last_spread = max_spread;

        let ready = self.inventory.active != WeaponKind::Gatling || self.spin >= 1.0;
        if wants_fire && ready && self.fire_cooldown <= 0.0 && self.reload_timer <= 0.0 {
            if !self.inventory.consume_ammo() {
                self.ammo = 0;
                self.burst_left = 0;
                if self.inventory.can_reload() {
                    self.start_reload();
                } else {
                    (self.dry, self.fire_cooldown) = (true, 0.45);
                    // Nobody chooses for it in the command view.
                    if let Some(w) = self.inventory.loaded_weapon().filter(|_| drive.is_some()) {
                        self.equip_weapon(w);
                    }
                }
                return None;
            }

            self.ammo = self.inventory.active_ammo();
            self.burst_left = self.burst_left.saturating_sub(1);
            // Self-loading actions cycle between clicks. Pumps, bolts and launchers still need time.
            let click = drive.is_none() && self.fire_mode == FireMode::Semi && matches!(self.inventory.active,
                WeaponKind::Pistol | WeaponKind::Colt | WeaponKind::Luger | WeaponKind::Garand | WeaponKind::CarbineM1 |
                WeaponKind::AssaultRifle | WeaponKind::Smg | WeaponKind::Thompson | WeaponKind::Mp40);
            self.fire_cooldown = if click { 0.0 } else { stats.fire_interval };
            self.muzzle_flash = 1.0;
            let (recoil_step, _) = self.inventory.active.recoil_profile();
            self.recoil = (self.recoil + recoil_step).min(1.0);
            self.recoil_kick = 1.0;
            let jitter = crate::game::dice::dice().gen_range(-1.0..1.0f32);
            self.anim.trigger_shot(self.inventory.active, self.sights, jitter);

            if self.ammo == 0 && self.inventory.can_reload() {
                self.start_reload();
            }

            let mut rng = crate::game::dice::dice();
            let damage = stats.damage * self.damage_multiplier() * self.brace().damage;

            let (muzzle, origin, base) = if camera.is_fps() && self.behind {
                let fwd = camera.fps_forward().normalize_or(Vec3::Z);
                let right = camera.fps_right().normalize_or(Vec3::X);
                let sway = self.aim_sway() * if steady_scope { 0.04 } else { 1.0 };
                let swayed = (fwd + right * sway.x + right.cross(fwd) * sway.y).normalize_or(fwd);
                let muzzle = soldier::leaning_muzzle(self.world_pos(), self.yaw, self.inventory.active, self.crouch, self.prone, self.tilt);
                let origin = shoulder::sight_line(camera.eye_position(), fwd, self.eye_world_pos());
                let ahead = self.lock.map_or(swayed, |at| (at - origin).normalize_or(swayed));
                // Bullets follow the crosshair; what flies or burns leaves the barrel toward the same point.
                let slow = stats.round.is_some() || stats.is_flame;
                (muzzle, origin, if slow { shoulder::converge(world, muzzle, origin, ahead) } else { ahead })
            } else if camera.is_fps() {
                let fwd = camera.fps_forward().normalize_or(Vec3::Z);
                let right = camera.fps_right().normalize_or(Vec3::X);
                let up = right.cross(fwd).normalize_or(Vec3::Y);
                let sway = self.aim_sway() * if steady_scope { 0.04 } else { 1.0 };
                let swayed = (fwd + right * sway.x + up * sway.y).normalize_or(fwd);
                let hip = 1.0 - self.sights;
                let eye = camera.eye_position();
                // Under the view of a telescopic sight, so its flash does not cover the target
                let drop = if self.scoped() { 0.40 } else { 0.05 };
                (eye + swayed * 0.65 + right * 0.14 * hip - Vec3::Y * (drop + 0.07 * hip), eye, self.lock.map_or(swayed, |at| (at - eye).normalize_or(swayed)))
            } else {
                let muzzle = soldier::leaning_muzzle(self.world_pos(), self.yaw, self.inventory.active, self.crouch, self.prone, self.tilt);
                let forward = self.forward_xz();
                let mut dir = Vec3::new(forward.x, 0.0, forward.y);
                if let Some(aim) = aim {
                    let to = aim - muzzle;
                    // A target at arm's length must not tilt the barrel into the ground.
                    dir.y = (to.y / Vec2::new(to.x, to.z).length().max(1.5)).clamp(-1.2, 1.2);
                }
                if let Some(at) = self.lock {
                    dir = (at - muzzle).normalize_or(dir);
                }
                (muzzle, muzzle, dir.normalize())
            };
            let side = base.cross(Vec3::Y).normalize_or(Vec3::X);
            let offset = Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU)) * max_spread * rng.gen::<f32>().sqrt();
            let dir = (base + side * offset.x + side.cross(base) * offset.y).normalize_or(base);
            let grip = (1.0 - 0.45 * self.sights) * self.steadiness() * if steady_scope { 0.20 } else { 1.0 };
            let kick = Vec2::new(rng.gen_range(-1.0..1.0) * stats.kick[1], rng.gen_range(0.75..1.25) * stats.kick[0]) * grip;
            let kick = if camera.is_fps() {
                self.recoil_recover_pitch = (self.recoil_recover_pitch + kick.y * 0.78).min(0.14);
                kick * Vec2::new(0.38 + self.recoil, 1.0 + 0.36 * self.recoil)
            } else { kick };

            return Some(ShotFired {
                muzzle,
                origin,
                dir,
                damage,
                shake: stats.shake * grip,
                kick,
                is_flame: stats.is_flame,
                range: if steady_scope { 650.0 } else { stats.range },
                pellets: stats.pellets,
                spread: max_spread,
                round: stats.round,
            });
        }

        None
    }

    /// Steps of somebody who walks inside a vehicle, which decides where they are.
    pub fn pace(&mut self, dt: f32, velocity: Vec2) {
        self.velocity = velocity;
        let speed = velocity.length();
        self.is_moving = speed > 0.3;
        if self.is_moving {
            self.walk_phase += dt * speed * gait::cadence(speed);
        }
    }

    /// How the body is now, with this stride.
    pub(super) fn pose_now(&self, stride: f32) -> SoldierPose {
        let plain = if self.role.is_some() { squad_tint(self.outfit) } else { [1.0; 4] };
        let tint = if !self.is_dead() { lerp_col(plain, [1.65, 0.35, 0.25, 1.0], self.hit_flash) } else { [0.62, 0.55, 0.54, 1.0] };
        SoldierPose {
            ground: self.world_pos(),
            yaw: self.yaw,
            stride,
            phase: self.walk_phase,
            move_angle: self.velocity.x.atan2(self.velocity.y) - self.yaw,
            lean: if self.riding { 0.30 } else if self.dash_timer > 0.0 { 0.38 } else { 0.10 * stride },
            recoil: self.recoil_kick,
            reload: self.reload_progress(),
            death: self.death_progress,
            weapon: self.inventory.active,
            // Hands up to the edge, and down again to push on it
            unarmed: if let Some(g) = self.grab { Some((1.5 - 1.7 * g.t).clamp(0.0, 1.0)) } else if self.down.is_some() { Some(0.0) } else { self.riding.then_some(0.0) },
            seated: self.riding,
            crouch: self.crouch,
            prone: self.prone,
            sights: self.sights,
            tilt: self.tilt,
            offhand: self.offhand,
            haul: if self.grip.laid > 0.05 { Some(Hauling::Pinned(self.grip.laid)) } else { self.haul },
            outfit: self.outfit,
            tint,
        }
    }

    pub fn render(&self, renderer: &mut Renderer, camera: &TacticalCamera) {
        let weapon = self.inventory.active;
        let flash_col = [1.65, 0.35, 0.25, 1.0];
        let fps = camera.is_fps() && !self.behind;
        let run = gait::stride(self.velocity.length());
        // In the air one knee stays up
        let stride = if self.climbing() { 0.5 } else if self.airborne && !fps { 0.9 } else { run };

        let weapon_mat = if fps {
            if !self.alive || self.thrown.off() {
                return;
            }
            if self.scoped() || matches!(self.haul, Some(Hauling::Load(_) | Hauling::Shoulder)) {
                return;
            }
            let fwd = camera.fps_forward().normalize_or(Vec3::Z);
            let right = camera.fps_right().normalize_or(Vec3::X);
            let up = right.cross(fwd).normalize_or(Vec3::Y);
            // Eye space (-right, up, forward): determinant +1 keeps front-face winding.
            let view = Mat4::from_cols((-right).extend(0.0), up.extend(0.0), fwd.extend(0.0), camera.eye_position().extend(1.0));
            if self.stance.is_swimming() && (self.stance == Stance::SwimDive || self.is_moving || !weapon.is_handgun()) {
                let ph = self.walk_phase;
                let hands = if self.stance == Stance::SwimDive {
                    let reach = ph.cos() * 0.5 + 0.5;
                    let sweep = ph.sin().max(0.0);
                    [
                        Vec3::new(-(0.16 + 0.24 * sweep), -0.22 + 0.14 * reach, 0.28 + 0.24 * reach),
                        Vec3::new(0.16 + 0.24 * sweep, -0.22 + 0.14 * reach, 0.28 + 0.24 * reach),
                    ]
                } else {
                    let move_k = run.clamp(0.0, 1.0);
                    let r_a = -ph + std::f32::consts::PI;
                    let l_a = -ph;
                    [
                        Vec3::new(-0.22 - 0.08 * move_k, -0.26 + 0.18 * r_a.sin() * move_k, 0.30 + 0.22 * r_a.cos() * move_k),
                        Vec3::new(0.22 + 0.08 * move_k, -0.26 + 0.18 * l_a.sin() * move_k, 0.30 + 0.22 * l_a.cos() * move_k),
                    ]
                };
                soldier::submit_bare_hands(renderer, view, hands, self.outfit, lerp_col([1.0; 4], flash_col, self.hit_flash * 0.5));
                return;
            }

            // First-person viewmodels are scaled up and framed closer to the eye so weapons feel
            // substantial and readable against the wide FPS field of view, while keeping iron
            // sights dead-center on the crosshair in ADS.
            let fps_scale = match weapon {
                w if w.is_handgun() => 1.32,
                WeaponKind::MissileLauncher | WeaponKind::Bazooka => 1.15,
                WeaponKind::Flamethrower | WeaponKind::M249 | WeaponKind::Gatling | WeaponKind::SmartGun | WeaponKind::Bar | WeaponKind::Mg42 => 1.18,
                _ => 1.24,
            };
            let base = match weapon {
                w if w.is_handgun() => Vec3::new(-0.115, -0.140, 0.35),
                WeaponKind::Flamethrower | WeaponKind::M249 | WeaponKind::Gatling | WeaponKind::SmartGun | WeaponKind::Bar | WeaponKind::Mg42 => Vec3::new(-0.165, -0.220, 0.31),
                WeaponKind::MissileLauncher | WeaponKind::Bazooka => Vec3::new(-0.215, -0.295, 0.34),
                _ => Vec3::new(-0.138, -0.180, 0.30),
            };
            let sight_y = Detail::of(renderer).sight_height(weapon, self.outfit.weapon(weapon)) * fps_scale;
            let k = self.sights * self.sights * (3.0 - 2.0 * self.sights);
            let base = base.lerp(Vec3::new(0.0, -sight_y, if weapon.is_handgun() { 0.45 - 0.14 * self.peer } else { 0.28 - 0.10 * self.peer }), k);
            let hip = 1.0 - 0.85 * self.sights;
            let local = self.anim.viewmodel_matrix(weapon, base, self.walk_phase, stride, k, self.reload_progress())
                * Mat4::from_scale(Vec3::splat(fps_scale));
            // The smart gun turns by itself toward its target.
            let local = match self.lock {
                Some(at) => {
                    let d = view.inverse().transform_point3(at).normalize_or(Vec3::Z);
                    local * Mat4::from_rotation_y(d.x.atan2(d.z).clamp(-0.45, 0.45) * hip) * Mat4::from_rotation_x((-d.y).clamp(-0.35, 0.35) * hip)
                }
                None => local,
            };
            soldier::submit_viewmodel(renderer, view, local, weapon, self.reload_progress(), self.anim.pump_offset(weapon), self.offhand, self.outfit, lerp_col([1.0; 4], flash_col, self.hit_flash * 0.5))
        } else if self.thrown.drawn() {
            return;
        } else {
            let plain = if self.role.is_some() { squad_tint(self.outfit) } else { [1.0; 4] };
            let tint = if !self.is_dead() { lerp_col(plain, flash_col, self.hit_flash) } else { [0.62, 0.55, 0.54, 1.0] };
            if self.inspect_weapon {
                let at = self.world_pos() + Vec3::Y * 1.4;
                let model = Mat4::from_translation(at) * Mat4::from_rotation_y(self.yaw);
                let gun = Detail::of(renderer).pick(self.outfit.weapon(weapon));
                return renderer.submit(gun, InstanceRaw::new(model, tint), at, 1.0);
            }
            if self.bind_pose {
                return soldier::submit_bind_pose(renderer, self.world_pos(), self.yaw, self.outfit, tint);
            }
            if self.stance.is_swimming() {
                soldier::submit_swimming(
                    renderer,
                    &self.pose_now(stride),
                    self.stance,
                    self.swim_pitch,
                    Some(&self.moves),
                )
            } else {
                soldier::submit_moving(
                    renderer,
                    &self.pose_now(stride),
                    &self.moves,
                )
            }
        };

        if weapon == WeaponKind::Gatling && !self.climbing() && !self.riding {
            soldier::submit_barrels(renderer, weapon_mat, self.barrel, fps);
        }
        if self.muzzle_flash > 0.05 && self.alive {
            soldier::submit_muzzle_flash(renderer, weapon_mat, weapon, self.muzzle_flash, fps);
        }
    }
}

#[inline]
fn lerp_col(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    const DT: f32 = 1.0 / 60.0;

    fn street() -> (World, TacticalCamera, Player) {
        set_ground_profile(GroundProfile::WallStreet);
        let mut player = Player::new();
        player.position = Vec2::new(0.0, -20.0);
        (World::generate(MapId::WallStreet), TacticalCamera::new(1.6), player)
    }

    fn walk(p: &mut Player, world: &World, camera: &TacticalCamera, dir: Vec2) {
        p.update(DT, &InputState::new(), camera, world, None, Some(Drive { dir, ..Drive::default() }));
    }

    #[test]
    fn rapid_pistol_clicks_and_held_trigger() {
        let (world, camera, mut p) = street();
        let mut input = InputState::new();
        input.left_down = true;
        let before = p.ammo;
        assert!(p.update(DT, &input, &camera, &world, None, None).is_some());
        assert!(p.update(DT, &input, &camera, &world, None, None).is_none());
        input.left_just_pressed = true;
        input.left_down = false;
        assert!(p.update(DT, &input, &camera, &world, None, None).is_some());
        assert_eq!(p.ammo, before - 2);
    }

    #[test]
    fn space_jumps_once_and_comes_back_down() {
        let (world, camera, mut p) = street();
        let mut input = InputState::new();
        input.handle_key(KeyCode::Space, true);
        let (mut top, mut frames) = (0.0f32, 0);
        loop {
            p.update(DT, &input, &camera, &world, None, None);
            input.end_frame();
            top = top.max(p.height);
            frames += 1;
            if !p.airborne {
                break;
            }
            // Asking again in the air does nothing
            p.jump();
            assert!(frames < 120, "never lands");
        }
        assert!((1.0..1.35).contains(&top), "{top}");
        assert_eq!(p.height, 0.0);
        assert!(p.breath.left > 90.0);
    }

    #[test]
    fn a_jump_clears_a_barrier_that_stops_a_walk() {
        let (world, camera, mut p) = street();
        let lane = world.props.iter().find(|p| p.mesh == MeshId::StripedBarrier).unwrap().collider.unwrap();
        let z = (lane.min.z + lane.max.z) * 0.5;
        let start = Vec2::new(lane.max.x + 2.0, z);
        p.position = start;
        for _ in 0..120 {
            walk(&mut p, &world, &camera, Vec2::NEG_X);
        }
        assert!(p.position.x > lane.max.x, "walked through");
        p.position = start;
        let mut jumped = false;
        for _ in 0..140 {
            if !jumped && p.position.x < lane.max.x + 1.2 {
                p.jump();
                jumped = true;
            }
            walk(&mut p, &world, &camera, Vec2::NEG_X);
        }
        assert!(p.position.x < lane.min.x, "stopped at {}", p.position);
        assert_eq!(p.height, 0.0);
    }

    /// Walks toward `dir` with the jump key down until it stands on something, or time runs out.
    fn scale(p: &mut Player, world: &World, dir: Vec2) -> f32 {
        let (mut camera, mut input) = (TacticalCamera::new(1.6), InputState::new());
        camera.yaw = dir.x.atan2(dir.y) + std::f32::consts::PI;
        p.yaw = dir.x.atan2(dir.y);
        input.handle_key(KeyCode::KeyW, true);
        input.handle_key(KeyCode::Space, true);
        for _ in 0..150 {
            p.update(DT, &input, &camera, world, None, None);
            input.end_frame();
            if !p.airborne && p.height > 0.3 {
                break;
            }
        }
        p.height
    }

    #[test]
    fn holding_the_jump_key_climbs_what_is_in_reach() {
        let (mut world, _, mut p) = street();
        world.props.clear();
        let mut put = |x: f32, high: f32| {
            let size = Vec3::new(3.0, high, 3.0);
            crate::game::world::push_prop(&mut world.props, MeshId::Crate, Vec2::new(x, 0.0), 0.0, Vec3::ONE, [1.0; 4], Some(size), true);
        };
        let heights = [0.9f32, 1.6, 2.6, 3.2, 3.9];
        heights.iter().enumerate().for_each(|(k, &h)| put(k as f32 * 10.0, h));
        world.index_colliders();
        for (k, h) in heights.into_iter().enumerate() {
            p.land();
            (p.position, p.breath) = (Vec2::new(k as f32 * 10.0, -3.0), Breath::default());
            let top = scale(&mut p, &world, Vec2::Y);
            assert!((top - if h > 3.5 { 0.0 } else { h }).abs() < 0.02, "{h} m: it stands at {top}");
        }
        // Without holding the key a jump does not get there
        p.land();
        p.position = Vec2::new(20.0, -3.0);
        let camera = TacticalCamera::new(1.6);
        p.jump();
        (0..90).for_each(|_| walk(&mut p, &world, &camera, Vec2::Y));
        assert!(p.height == 0.0 && p.position.y < -1.4);
    }

    #[test]
    fn a_car_carries_whoever_stands_on_its_roof() {
        use crate::game::world::hull::Hull;
        let (mut world, camera, mut p) = street();
        world.props.clear();
        world.index_colliders();
        let place = |world: &mut World, k: f32| {
            world.clear_hulls();
            world.add_hull(Hull::new(Owner::Traffic(3), Vec3::new(k * 0.1, 0.0, 0.0), k * 0.01, (1.0, -2.6, 2.6), 1.5, Vec2::X * 6.0));
        };
        place(&mut world, 0.0);
        p.position = Vec2::new(0.0, -4.5);
        assert!((scale(&mut p, &world, Vec2::Y) - 1.5).abs() < 0.02 && p.perch.is_some());
        let near = p.position.length();
        for k in 1..100 {
            place(&mut world, k as f32);
            p.update(DT, &InputState::new(), &camera, &world, None, None);
        }
        assert!((p.position.distance(Vec2::new(9.9, 0.0)) - near).abs() < 0.3, "left behind at {}", p.position);
        assert!((p.height - 1.5).abs() < 0.02);
        // And whoever is on the ground is pushed aside
        p.land();
        p.position = Vec2::new(9.9, 0.0);
        p.update(DT, &InputState::new(), &camera, &world, None, None);
        assert!(world.hulls[0].gap(p.position) > 0.4);
    }

    #[test]
    fn low_stances_are_slow_and_low_and_a_jump_stands_up() {
        let (world, camera, mut p) = street();
        let run = |p: &mut Player| {
            p.position = Vec2::new(0.0, -20.0);
            for _ in 0..60 {
                let mut input = InputState::new();
                input.handle_key(KeyCode::KeyW, true);
                p.update(DT, &input, &camera, &world, None, None);
            }
            (p.position.distance(Vec2::new(0.0, -20.0)), p.eye_world_pos().y)
        };
        let up = run(&mut p);
        p.toggle_stance(Stance::Crouched);
        let low = run(&mut p);
        p.toggle_stance(Stance::Prone);
        let flat = run(&mut p);
        assert!(up.0 > low.0 * 1.5 && low.0 > flat.0 * 1.5, "{up:?} {low:?} {flat:?}");
        assert!(up.1 > low.1 + 0.3 && low.1 > flat.1 + 0.5 && flat.1 > 0.3, "{up:?} {low:?} {flat:?}");
        assert!(p.exposure() < 0.4);
        p.jump();
        assert!(p.stance == Stance::Standing && !p.airborne);
        p.jump();
        assert!(p.airborne);
    }

    #[test]
    fn the_next_grenade_is_one_that_is_left() {
        let (_, _, mut p) = street();
        assert_eq!(p.ready, ItemKind::Grenade);
        p.next_grenade();
        assert_eq!(p.ready, ItemKind::Smoke);
        assert_eq!(p.throw_grenade(), Some(ItemKind::Smoke));
        // That was the last one of smoke.
        for next in [ItemKind::Stun, ItemKind::Grenade, ItemKind::Stun] {
            assert_eq!(p.ready, next);
            p.next_grenade();
        }
    }

    #[test]
    fn three_paces_and_a_sprint_that_ends() {
        let (world, camera, mut p) = street();
        let pace = |p: &mut Player, shift: bool, caps: bool, seconds: f32| {
            let mut input = InputState::new();
            input.handle_key(KeyCode::KeyW, true);
            input.handle_key(KeyCode::ShiftLeft, shift);
            input.handle_key(KeyCode::CapsLock, caps);
            for _ in 0..(seconds * 60.0) as usize {
                p.position = Vec2::new(0.0, -20.0);
                p.update(DT, &input, &camera, &world, None, None);
                input.end_frame();
            }
            p.velocity.length()
        };
        let run = pace(&mut p, false, false, 1.0);
        let sprint = pace(&mut p, true, false, 1.0);
        let walk = pace(&mut p, false, true, 1.0);
        assert!((walk - gait::WALK).abs() < 0.1 && (run - gait::RUN).abs() < 0.1 && (sprint - gait::SPRINT).abs() < 0.1, "{walk} {run} {sprint}");
        let tired = pace(&mut p, true, false, 9.0);
        assert!(tired < gait::RUN && p.breath.spent, "{tired} with {:?}", p.breath);
        pace(&mut p, false, false, 6.0);
        assert!(p.breath.can_sprint());
    }

    #[test]
    fn grenades_run_out() {
        let (world, camera, mut p) = street();
        let mut thrown = 0;
        for _ in 0..600 {
            thrown += p.throw_grenade().is_some() as u32;
            walk(&mut p, &world, &camera, Vec2::ZERO);
        }
        // Then what is left on the belt: one of smoke and one of stun.
        assert_eq!((thrown, p.inventory.grenades()), (5, 0));
        assert!(p.melee());
    }

    #[test]
    fn lands_on_top_and_falls_off_the_edge() {
        let (world, camera, mut p) = street();
        let lane = world.props.iter().find(|p| p.mesh == MeshId::StripedBarrier).unwrap().collider.unwrap();
        p.position = Vec2::new((lane.min.x + lane.max.x) * 0.5, (lane.min.z + lane.max.z) * 0.5);
        p.height = 1.5;
        p.airborne = true;
        for _ in 0..60 {
            walk(&mut p, &world, &camera, Vec2::ZERO);
        }
        assert!(!p.airborne && (p.world_pos().y - lane.max.y).abs() < 1e-3, "{}", p.height);
        for _ in 0..60 {
            walk(&mut p, &world, &camera, Vec2::X);
        }
        assert!(!p.airborne && p.height == 0.0 && p.position.x > lane.max.x);
    }

    #[test]
    fn jumps_off_carrier_deck_into_swimming_and_diving() {
        set_ground_profile(GroundProfile::Carrier);
        let world = World::generate(MapId::Carrier);
        let mut camera = TacticalCamera::new(1.6);
        camera.yaw = std::f32::consts::FRAC_PI_2;
        let mut p = Player::new();
        p.position = Vec2::new(-23.0, 40.0);
        let mut input = InputState::new();
        input.handle_key(KeyCode::KeyW, true);
        // Walk off the starboard edge (-X < -24.0) and fall into the sea.
        for _ in 0..180 {
            p.update(DT, &input, &camera, &world, None, None);
            input.end_frame();
        }
        assert!(p.position.x < -25.0, "expected player off carrier deck, got {}", p.position);
        assert!(!p.airborne && p.world_pos().y < -0.5, "expected player swimming in sea, got y={} airborne={}", p.world_pos().y, p.airborne);
        let surface_y = p.world_pos().y;
        // Dive underwater with Ctrl.
        input.handle_key(KeyCode::ControlLeft, true);
        for _ in 0..60 {
            p.update(DT, &input, &camera, &world, None, None);
            input.end_frame();
        }
        let dived_y = p.world_pos().y;
        assert!(dived_y < surface_y - 1.5, "expected player to dive deeper: surface={surface_y}, dived={dived_y}");
        assert!(world.submersion(p.eye_world_pos()).is_some(), "expected eye underwater after diving");
        // Ascend back toward the surface with Space.
        input.handle_key(KeyCode::ControlLeft, false);
        input.handle_key(KeyCode::Space, true);
        for _ in 0..60 {
            p.update(DT, &input, &camera, &world, None, None);
            input.end_frame();
        }
        assert!(p.world_pos().y > dived_y + 1.5, "expected player to ascend: dived={dived_y}, now={}", p.world_pos().y);
    }
}
