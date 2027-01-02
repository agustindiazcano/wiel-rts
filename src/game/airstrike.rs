//! Parachute drops and tactical air strike call-ins.
//!
//! All data structures are fixed-capacity, `Copy`, and zero-allocation so they
//! can step every frame without touching the heap.

use glam::{Vec2, Vec3};

/// Altitude above ground (meters) at which AI/auto-open parachutes deploy.
pub const AUTO_OPEN_AGL: f32 = 45.0;
/// Nominal steady vertical sink rate under an open canopy (m/s).
pub const CANOPY_SINK_MPS: f32 = 4.8;
/// Maximum forward glide speed under an open canopy (m/s).
pub const CANOPY_GLIDE_MPS: f32 = 9.5;

/// Gravitational acceleration (m/s^2).
const GRAVITY: f32 = 9.81;
/// Maximum freefall downward speed (m/s).
const FREEFALL_TERMINAL_MPS: f32 = 52.0;
/// Horizontal air drag factor during freefall (1/s).
const FREEFALL_DRAG: f32 = 0.08;
/// Canopy inflation speed (scale per second).
const CANOPY_DEPLOY_RATE: f32 = 1.6;
/// Canopy yaw turn rate (rad/s).
const CANOPY_TURN_RAD_S: f32 = 1.35;
/// Horizontal velocity blend rate under canopy (1/s).
const CANOPY_GLIDE_ACCEL: f32 = 5.0;
/// Vertical velocity blend rate under canopy (1/s).
const CANOPY_SINK_ACCEL: f32 = 8.0;

/// Maximum number of concurrent active air strike orders.
pub const MAX_ACTIVE_STRIKES: usize = 4;
/// Lead time (seconds) between strike call-in and attack pass.
const INBOUND_LEAD_S: f32 = 3.5;
/// Cooldown (seconds) between successive air strike requests.
const STRIKE_COOLDOWN_S: f32 = 12.0;

/// Number of autocannon rounds emitted by a gun strafing run.
const STRAFE_SHOTS: u8 = 18;
/// Time between consecutive strafe impacts (seconds).
const STRAFE_INTERVAL_S: f32 = 0.06;
/// Total ground span of a strafing burst along the heading line (meters).
const STRAFE_SPAN_M: f32 = 44.0;
/// Blast radius of a single strafe round (meters).
const STRAFE_RADIUS_M: f32 = 1.5;
/// Damage per strafe round.
const STRAFE_DAMAGE: f32 = 38.0;

/// Number of missiles emitted by a missile barrage.
const MISSILE_SHOTS: u8 = 6;
/// Time between consecutive missile impacts (seconds).
const MISSILE_INTERVAL_S: f32 = 0.16;
/// Blast radius of a single missile impact (meters).
const MISSILE_RADIUS_M: f32 = 8.5;
/// Damage per missile impact.
const MISSILE_DAMAGE: f32 = 160.0;

/// Distance behind target where the inbound jet begins its dive (meters).
const JET_APPROACH_DIST_M: f32 = 320.0;
/// Starting approach altitude above target elevation (meters).
const JET_APPROACH_ALT_M: f32 = 120.0;
/// Attack pass altitude above target elevation (meters).
const JET_PASS_ALT_M: f32 = 42.0;

/// Deterministic lateral offsets for the 6-missile saturation salvo.
const MISSILE_OFFSETS: [Vec2; 6] = [
    Vec2::new(-7.0, -14.0),
    Vec2::new(6.0, -9.0),
    Vec2::new(-3.0, -2.0),
    Vec2::new(7.5, 4.0),
    Vec2::new(-6.0, 10.0),
    Vec2::new(2.0, 15.0),
];

/// Current state of an airborne jumper's parachute descent.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ParachutePhase {
    Freefall,
    CanopyOpen,
    Landed,
}

/// Player or AI steering input for a parachute jump.
#[derive(Copy, Clone, Debug, Default)]
pub struct ParachuteInput {
    /// Forward/back pitch (`+1.0` dives faster forward, `-1.0` flares/slows).
    pub pitch: f32,
    /// Left/right yaw steering (`-1.0..=1.0`).
    pub turn: f32,
    /// Requests manual canopy deployment while in freefall.
    pub deploy: bool,
}

/// Zero-allocation physics state for a single parachutist.
#[derive(Copy, Clone, Debug)]
pub struct ParachuteState {
    pub phase: ParachutePhase,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    /// Visual canopy scale in `0.0..=1.0` during inflation.
    pub canopy_scale: f32,
    /// If true, automatically deploys when AGL drops to [`AUTO_OPEN_AGL`].
    pub auto_open: bool,
}

impl ParachuteState {
    /// Creates a new airborne jump starting in freefall.
    pub fn start_jump(pos: Vec3, inherit_vel: Vec3, yaw: f32, auto_open: bool) -> Self {
        Self {
            phase: ParachutePhase::Freefall,
            pos,
            vel: inherit_vel,
            yaw,
            canopy_scale: 0.0,
            auto_open,
        }
    }

    /// Advances parachute physics by `dt` seconds.
    ///
    /// Returns `true` on the single frame the jumper touches down on `ground_y`.
    pub fn step(&mut self, input: ParachuteInput, ground_y: f32, dt: f32) -> bool {
        if self.phase == ParachutePhase::Landed || dt <= 0.0 || !dt.is_finite() {
            return false;
        }
        let dt = dt.min(0.2);
        let agl = (self.pos.y - ground_y).max(0.0);

        match self.phase {
            ParachutePhase::Freefall => {
                if input.deploy || (self.auto_open && agl <= AUTO_OPEN_AGL) {
                    self.phase = ParachutePhase::CanopyOpen;
                    self.canopy_scale = (self.canopy_scale + CANOPY_DEPLOY_RATE * dt).min(1.0);
                    self.step_canopy(input, dt);
                } else {
                    let drag = (1.0 - FREEFALL_DRAG * dt).max(0.0);
                    self.vel.x *= drag;
                    self.vel.z *= drag;
                    self.vel.y = (self.vel.y - GRAVITY * dt).max(-FREEFALL_TERMINAL_MPS);
                    self.pos += self.vel * dt;
                }
            }
            ParachutePhase::CanopyOpen => {
                self.canopy_scale = (self.canopy_scale + CANOPY_DEPLOY_RATE * dt).min(1.0);
                self.step_canopy(input, dt);
            }
            ParachutePhase::Landed => return false,
        }

        if self.pos.y <= ground_y {
            self.pos.y = ground_y;
            self.vel = Vec3::ZERO;
            self.canopy_scale = 0.0;
            self.phase = ParachutePhase::Landed;
            return true;
        }

        false
    }

    fn step_canopy(&mut self, input: ParachuteInput, dt: f32) {
        let turn = input.turn.clamp(-1.0, 1.0);
        let pitch = input.pitch.clamp(-1.0, 1.0);

        self.yaw += turn * CANOPY_TURN_RAD_S * dt;

        // Forward direction on the XZ plane for standard yaw about +Y.
        let forward = Vec2::new(self.yaw.sin(), self.yaw.cos());

        let glide_frac = if pitch >= 0.0 {
            0.55 + 0.45 * pitch
        } else {
            0.55 + 0.40 * pitch
        };
        let target_speed = CANOPY_GLIDE_MPS * glide_frac;
        let target_sink = if pitch >= 0.0 {
            CANOPY_SINK_MPS * (1.0 + 0.15 * pitch)
        } else {
            CANOPY_SINK_MPS * (1.0 + 0.28 * pitch)
        };

        let authority = 0.25 + 0.75 * self.canopy_scale;
        let h_blend = (CANOPY_GLIDE_ACCEL * authority * dt).min(1.0);
        let v_blend = (CANOPY_SINK_ACCEL * authority * dt).min(1.0);

        let target_vx = forward.x * target_speed;
        let target_vz = forward.y * target_speed;
        let target_vy = -target_sink;

        self.vel.x += (target_vx - self.vel.x) * h_blend;
        self.vel.z += (target_vz - self.vel.z) * h_blend;
        self.vel.y += (target_vy - self.vel.y) * v_blend;

        self.pos += self.vel * dt;
    }
}

/// Available tactical air strike ordnance profiles.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StrikeMode {
    Strafe,
    MissileBarrage,
}

impl StrikeMode {
    /// Short HUD label for this strike mode.
    pub fn label(self) -> &'static str {
        match self {
            StrikeMode::Strafe => "STRAFE",
            StrikeMode::MissileBarrage => "MISSILE BARRAGE",
        }
    }

    fn total_shots(self) -> u8 {
        match self {
            StrikeMode::Strafe => STRAFE_SHOTS,
            StrikeMode::MissileBarrage => MISSILE_SHOTS,
        }
    }

    fn shot_interval(self) -> f32 {
        match self {
            StrikeMode::Strafe => STRAFE_INTERVAL_S,
            StrikeMode::MissileBarrage => MISSILE_INTERVAL_S,
        }
    }

    fn blast_radius(self) -> f32 {
        match self {
            StrikeMode::Strafe => STRAFE_RADIUS_M,
            StrikeMode::MissileBarrage => MISSILE_RADIUS_M,
        }
    }

    fn damage(self) -> f32 {
        match self {
            StrikeMode::Strafe => STRAFE_DAMAGE,
            StrikeMode::MissileBarrage => MISSILE_DAMAGE,
        }
    }
}

/// Queued tactical air strike order tracked by [`AirStrikeManager`].
#[derive(Copy, Clone, Debug)]
pub struct AirStrikeOrder {
    pub mode: StrikeMode,
    pub target: Vec3,
    pub heading_dir: Vec2,
    pub timer: f32,
    pub active: bool,
    pub shots_fired: u8,
    pub total_shots: u8,
    pub shot_accum: f32,
}

/// Single timed impact emitted during an active air strike attack pass.
#[derive(Copy, Clone, Debug)]
pub struct StrikeImpact {
    pub mode: StrikeMode,
    pub origin: Vec3,
    pub target: Vec3,
    pub blast_radius: f32,
    pub damage: f32,
}

/// Fixed-capacity, zero-allocation manager for tactical air strike call-ins.
#[derive(Copy, Clone, Debug)]
pub struct AirStrikeManager {
    pub cooldown: f32,
    pub charges: u8,
    pub max_charges: u8,
    orders: [Option<AirStrikeOrder>; MAX_ACTIVE_STRIKES],
}

impl AirStrikeManager {
    /// Creates a new manager with the given number of available strike charges.
    pub fn new(charges: u8) -> Self {
        Self {
            cooldown: 0.0,
            charges,
            max_charges: charges,
            orders: [None; MAX_ACTIVE_STRIKES],
        }
    }

    /// Requests a new air strike along `heading_dir` centered on `target`.
    ///
    /// Returns `false` if on cooldown, out of charges, or all strike slots are busy.
    pub fn request(&mut self, mode: StrikeMode, target: Vec3, heading_dir: Vec2) -> bool {
        if self.cooldown > 0.0 || self.charges == 0 {
            return false;
        }
        let Some(slot) = self.orders.iter_mut().find(|o| o.is_none()) else {
            return false;
        };

        let dir = if heading_dir.length_squared() > 1e-6 && heading_dir.is_finite() {
            heading_dir.normalize()
        } else {
            Vec2::new(0.0, 1.0)
        };

        self.charges -= 1;
        self.cooldown = STRIKE_COOLDOWN_S;
        *slot = Some(AirStrikeOrder {
            mode,
            target,
            heading_dir: dir,
            timer: INBOUND_LEAD_S,
            active: true,
            shots_fired: 0,
            total_shots: mode.total_shots(),
            shot_accum: 0.0,
        });
        true
    }

    /// Advances cooldowns and active orders, emitting timed [`StrikeImpact`]s into `out_impacts`.
    ///
    /// Returns the number of impacts written into `out_impacts`.
    pub fn step(&mut self, dt: f32, out_impacts: &mut [Option<StrikeImpact>; 8]) -> usize {
        for slot in out_impacts.iter_mut() {
            *slot = None;
        }
        if dt <= 0.0 || !dt.is_finite() {
            return 0;
        }

        self.cooldown = (self.cooldown - dt).max(0.0);
        let mut emitted = 0usize;

        for slot in self.orders.iter_mut() {
            let Some(order) = slot.as_mut() else {
                continue;
            };
            if !order.active {
                *slot = None;
                continue;
            }

            if order.timer > 0.0 {
                order.timer -= dt;
                if order.timer <= 0.0 {
                    order.shot_accum += -order.timer;
                    order.timer = 0.0;
                } else {
                    continue;
                }
            } else {
                order.shot_accum += dt;
            }

            let interval = order.mode.shot_interval();
            let jet_origin = Self::order_jet_position(order);

            while order.shot_accum >= interval
                && order.shots_fired < order.total_shots
                && emitted < out_impacts.len()
            {
                order.shot_accum -= interval;
                let impact_target = Self::impact_point(order, order.shots_fired);
                out_impacts[emitted] = Some(StrikeImpact {
                    mode: order.mode,
                    origin: jet_origin,
                    target: impact_target,
                    blast_radius: order.mode.blast_radius(),
                    damage: order.mode.damage(),
                });
                emitted += 1;
                order.shots_fired += 1;
            }

            if order.shots_fired >= order.total_shots {
                order.active = false;
                *slot = None;
            }
        }

        emitted
    }

    /// Computes the world-space position and yaw of the jet flying `slot`, if active.
    pub fn active_jet_pose(&self, slot: usize) -> Option<(Vec3, f32)> {
        let order = self.orders.get(slot)?.as_ref()?;
        if !order.active {
            return None;
        }
        let pos = Self::order_jet_position(order);
        let yaw = order.heading_dir.x.atan2(order.heading_dir.y);
        Some((pos, yaw))
    }

    fn order_jet_position(order: &AirStrikeOrder) -> Vec3 {
        let dir = order.heading_dir;
        if order.timer > 0.0 {
            let t = (1.0 - order.timer / INBOUND_LEAD_S).clamp(0.0, 1.0);
            let dist = JET_APPROACH_DIST_M * (1.0 - t) + 55.0 * t;
            let alt = JET_APPROACH_ALT_M + (JET_PASS_ALT_M - JET_APPROACH_ALT_M) * (t * t);
            Vec3::new(
                order.target.x - dir.x * dist,
                order.target.y + alt,
                order.target.z - dir.y * dist,
            )
        } else {
            let pass_t = if order.total_shots > 0 {
                order.shots_fired as f32 / order.total_shots as f32
            } else {
                1.0
            };
            let along = -55.0 + 135.0 * pass_t;
            let pull_up = pass_t * pass_t * 28.0;
            Vec3::new(
                order.target.x + dir.x * along,
                order.target.y + JET_PASS_ALT_M + pull_up,
                order.target.z + dir.y * along,
            )
        }
    }

    fn impact_point(order: &AirStrikeOrder, shot_index: u8) -> Vec3 {
        let dir = order.heading_dir;
        let right = Vec2::new(dir.y, -dir.x);

        match order.mode {
            StrikeMode::Strafe => {
                let denom = (order.total_shots.saturating_sub(1)).max(1) as f32;
                let frac = shot_index as f32 / denom - 0.5;
                let along = frac * STRAFE_SPAN_M;
                Vec3::new(
                    order.target.x + dir.x * along,
                    order.target.y,
                    order.target.z + dir.y * along,
                )
            }
            StrikeMode::MissileBarrage => {
                let idx = (shot_index as usize) % MISSILE_OFFSETS.len();
                let off = MISSILE_OFFSETS[idx];
                Vec3::new(
                    order.target.x + right.x * off.x + dir.x * off.y,
                    order.target.y,
                    order.target.z + right.y * off.x + dir.y * off.y,
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parachute_freefall_auto_opens_and_lands_safely() {
        let mut p = ParachuteState::start_jump(Vec3::new(0.0, 120.0, 0.0), Vec3::ZERO, 0.0, true);
        let mut opened = false;
        let mut landed = false;
        let dt = 0.05;

        for _ in 0..800 {
            let touched_down = p.step(ParachuteInput::default(), 0.0, dt);
            assert!(p.pos.is_finite(), "position must remain finite");
            assert!(p.vel.is_finite(), "velocity must remain finite");
            assert!(p.yaw.is_finite(), "yaw must remain finite");
            if p.phase == ParachutePhase::CanopyOpen && !opened {
                opened = true;
                assert!(
                    p.pos.y <= AUTO_OPEN_AGL + 0.1,
                    "auto-open should trigger at or below AUTO_OPEN_AGL, got {}",
                    p.pos.y
                );
            }
            if touched_down {
                landed = true;
                break;
            }
        }

        assert!(opened, "parachute should auto-open");
        assert!(landed, "parachute should land within simulation window");
        assert_eq!(p.phase, ParachutePhase::Landed);
        assert_eq!(p.pos.y, 0.0);
        assert_eq!(p.vel, Vec3::ZERO);
    }

    #[test]
    fn parachute_manual_deploy_and_steering_turn_glide() {
        let mut p = ParachuteState::start_jump(Vec3::new(0.0, 200.0, 0.0), Vec3::ZERO, 0.0, false);
        let input = ParachuteInput {
            pitch: 1.0,
            turn: 1.0,
            deploy: true,
        };
        let dt = 0.05;
        let mut total_horiz = 0.0;
        let start_xz = Vec2::new(p.pos.x, p.pos.z);

        for _ in 0..40 {
            p.step(input, 0.0, dt);
            let cur_xz = Vec2::new(p.pos.x, p.pos.z);
            total_horiz = (cur_xz - start_xz).length();
        }

        assert_eq!(p.phase, ParachutePhase::CanopyOpen);
        assert!(p.canopy_scale > 0.9, "canopy should inflate fully");
        assert!(p.yaw > 0.5, "steering turn should change yaw heading");
        assert!(
            total_horiz > 5.0,
            "gliding forward under canopy should cover horizontal distance"
        );
    }

    #[test]
    fn airstrike_strafe_emits_18_impacts_along_heading_and_consumes_charge() {
        let mut mgr = AirStrikeManager::new(2);
        let target = Vec3::new(100.0, 10.0, 50.0);
        let heading = Vec2::new(1.0, 0.0);

        assert!(mgr.request(StrikeMode::Strafe, target, heading));
        assert_eq!(mgr.charges, 1);
        assert!(mgr.active_jet_pose(0).is_some());

        let mut impacts_buf = [None; 8];
        let mut count = 0usize;
        let mut first_x = 0.0f32;
        let mut last_x = 0.0f32;

        for _ in 0..160 {
            let n = mgr.step(0.05, &mut impacts_buf);
            for slot in impacts_buf.iter().take(n) {
                let imp = slot.expect("emitted impact must be Some");
                assert_eq!(imp.mode, StrikeMode::Strafe);
                assert!((imp.target.z - target.z).abs() < 1e-3);
                if count == 0 {
                    first_x = imp.target.x;
                }
                last_x = imp.target.x;
                count += 1;
            }
        }

        assert_eq!(count, 18);
        assert!(last_x > first_x + 30.0, "strafe should walk along +X heading");
        assert!(mgr.active_jet_pose(0).is_none());
    }

    #[test]
    fn airstrike_missile_barrage_emits_6_impacts_and_enforces_cooldown_and_charges() {
        let mut mgr = AirStrikeManager::new(1);
        let target = Vec3::new(0.0, 0.0, 0.0);
        let heading = Vec2::new(0.0, 1.0);

        assert!(mgr.request(StrikeMode::MissileBarrage, target, heading));
        assert_eq!(mgr.charges, 0);
        // Immediate second request must fail (cooldown and 0 charges).
        assert!(!mgr.request(StrikeMode::Strafe, target, heading));

        let mut impacts_buf = [None; 8];
        let mut count = 0usize;

        for _ in 0..300 {
            let n = mgr.step(0.05, &mut impacts_buf);
            for slot in impacts_buf.iter().take(n) {
                let imp = slot.expect("emitted impact must be Some");
                assert_eq!(imp.mode, StrikeMode::MissileBarrage);
                assert!(imp.damage >= 150.0);
                assert!(imp.blast_radius >= 8.0);
                count += 1;
            }
        }

        assert_eq!(count, 6);
        assert_eq!(mgr.cooldown, 0.0);
        // Still cannot request with 0 charges left.
        assert!(!mgr.request(StrikeMode::MissileBarrage, target, heading));
    }
}
