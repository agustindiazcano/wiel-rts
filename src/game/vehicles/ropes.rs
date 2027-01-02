//! Helicopter fast-roping and sling-load winch ropes.
//!
//! All state uses fixed-capacity arrays and `Copy` structs so runtime stepping performs zero
//! heap allocations per frame.

use glam::{Vec2, Vec3};

use super::VehicleKind;

/// Minimum height above ground level (meters) to deploy fast-ropes.
pub const FAST_ROPE_MIN_ALT: f32 = 5.0;
/// Maximum height above ground level (meters) to deploy fast-ropes.
pub const FAST_ROPE_MAX_ALT: f32 = 30.0;
/// Maximum horizontal speed (m/s) allowed while deploying or holding fast-ropes.
pub const FAST_ROPE_MAX_HORIZ_SPEED: f32 = 4.5;
/// Descent speed (m/s) for personnel sliding down a fast-rope.
pub const FAST_ROPE_SPEED: f32 = 6.5;
/// Maximum number of riders descending simultaneously on one aircraft's fast-ropes.
pub const MAX_ROPE_RIDERS: usize = 8;

/// Minimum vertical height (meters) below the hook to attach a sling-load.
pub const SLING_MIN_ALT: f32 = 4.0;
/// Maximum vertical height (meters) below the hook to attach a sling-load.
pub const SLING_MAX_ALT: f32 = 18.0;
/// Maximum height above ground (meters) considered a safe sling-load release.
pub const SLING_SAFE_TOUCHDOWN_HEIGHT: f32 = 2.2;

const GRAVITY: f32 = 9.81;
const SLING_DAMPING: f32 = 1.6;
const SLING_MAX_SUBSTEP: f32 = 1.0 / 60.0;
const GROUND_FRICTION: f32 = 6.0;
const MIN_ROPE_LEN: f32 = 0.5;
const MIN_AGILITY_FACTOR: f32 = 0.55;

/// Identifier for a unit currently descending a fast-rope.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RopeRiderId {
    Player,
    Ally(u16),
}

/// Active rider state on a deployed fast-rope.
#[derive(Copy, Clone, Debug)]
pub struct RopeRider {
    pub id: RopeRiderId,
    /// Normalized descent progress in `0.0..=1.0` from door anchor to ground.
    pub progress: f32,
    /// Which rope anchor index (`0` or `1`) this rider is using.
    pub rope_idx: u8,
}

/// Per-aircraft fast-rope deployment and rider state.
#[derive(Copy, Clone, Debug)]
pub struct FastRopeState {
    pub deployed: bool,
    pub rope_len: f32,
    pub anchor_local: [Vec3; 2],
    pub rope_count: u8,
    riders: [Option<RopeRider>; MAX_ROPE_RIDERS],
    next_rope: u8,
}

impl Default for FastRopeState {
    fn default() -> Self {
        Self {
            deployed: false,
            rope_len: 0.0,
            anchor_local: [Vec3::ZERO; 2],
            rope_count: 0,
            riders: [None; MAX_ROPE_RIDERS],
            next_rope: 0,
        }
    }
}

impl FastRopeState {
    /// Returns `true` for aircraft equipped with fast-rope rigging.
    #[inline]
    pub fn supports_fast_rope(kind: VehicleKind) -> bool {
        matches!(kind, VehicleKind::BlackHawk | VehicleKind::Osprey)
    }

    /// Returns `true` if `kind` can deploy fast-ropes at the given altitude and speed.
    #[inline]
    pub fn can_deploy(kind: VehicleKind, agl: f32, horiz_speed: f32) -> bool {
        Self::supports_fast_rope(kind)
            && agl.is_finite()
            && horiz_speed.is_finite()
            && (FAST_ROPE_MIN_ALT..=FAST_ROPE_MAX_ALT).contains(&agl)
            && horiz_speed >= 0.0
            && horiz_speed < FAST_ROPE_MAX_HORIZ_SPEED
    }

    /// Deploys fast-ropes when hover conditions satisfy [`Self::can_deploy`].
    pub fn deploy(&mut self, kind: VehicleKind, agl: f32, horiz_speed: f32) -> bool {
        if !Self::can_deploy(kind, agl, horiz_speed) {
            return false;
        }
        let anchors = match kind {
            VehicleKind::BlackHawk => [Vec3::new(-1.25, 0.2, 0.3), Vec3::new(1.25, 0.2, 0.3)],
            VehicleKind::Osprey => [Vec3::new(-0.55, 0.2, -3.2), Vec3::new(0.55, 0.2, -3.2)],
            _ => return false,
        };
        self.deployed = true;
        self.rope_len = agl;
        self.anchor_local = anchors;
        self.rope_count = 2;
        self.next_rope = 0;
        true
    }

    /// Enqueues a rider onto alternating rope `0` / `1`.
    ///
    /// Returns `false` if ropes are not deployed, no slots are free, or `id` is already descending.
    pub fn start_descent(&mut self, id: RopeRiderId) -> bool {
        if !self.deployed || self.rope_count == 0 {
            return false;
        }
        let mut free_slot = None;
        for (idx, slot) in self.riders.iter().enumerate() {
            match slot {
                Some(r) if r.id == id => return false,
                None if free_slot.is_none() => free_slot = Some(idx),
                _ => {}
            }
        }
        let Some(slot_idx) = free_slot else {
            return false;
        };
        let rope_idx = self.next_rope % self.rope_count;
        self.next_rope = (self.next_rope + 1) % self.rope_count;
        self.riders[slot_idx] = Some(RopeRider {
            id,
            progress: 0.0,
            rope_idx,
        });
        true
    }

    /// Advances active riders along the ropes and writes landed rider IDs into `landed_out`.
    ///
    /// Auto-retracts when no riders remain and the aircraft leaves the valid hover envelope.
    /// Returns the number of riders that touched down this step.
    pub fn step(
        &mut self,
        agl: f32,
        horiz_speed: f32,
        dt: f32,
        landed_out: &mut [Option<RopeRiderId>; MAX_ROPE_RIDERS],
    ) -> usize {
        *landed_out = [None; MAX_ROPE_RIDERS];
        if !self.deployed {
            return 0;
        }

        if agl.is_finite() && agl > 0.0 {
            self.rope_len = agl.max(MIN_ROPE_LEN);
        }

        let safe_dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
        let inv_len = 1.0 / self.rope_len.max(MIN_ROPE_LEN);
        let d_progress = FAST_ROPE_SPEED * inv_len * safe_dt;

        let mut landed = 0usize;
        let mut active = 0usize;

        for slot in &mut self.riders {
            if let Some(rider) = slot.as_mut() {
                rider.progress += d_progress;
                if rider.progress >= 1.0 {
                    rider.progress = 1.0;
                    if landed < MAX_ROPE_RIDERS {
                        landed_out[landed] = Some(rider.id);
                        landed += 1;
                    }
                    *slot = None;
                } else {
                    active += 1;
                }
            }
        }

        let out_of_envelope = !agl.is_finite()
            || !horiz_speed.is_finite()
            || agl < FAST_ROPE_MIN_ALT
            || agl > FAST_ROPE_MAX_ALT
            || horiz_speed >= FAST_ROPE_MAX_HORIZ_SPEED;
        if active == 0 && out_of_envelope {
            self.deployed = false;
            self.rope_len = 0.0;
        }

        landed
    }

    /// World position of a rider on a rope given the door anchor, rope length, and `progress`.
    #[inline]
    pub fn rider_world_pos(anchor_world: Vec3, rope_len: f32, progress: f32) -> Vec3 {
        let p = progress.clamp(0.0, 1.0);
        let len = rope_len.max(0.0);
        anchor_world - Vec3::Y * (len * p)
    }

    /// Read-only view of the fixed-capacity rider array.
    #[inline]
    pub fn riders(&self) -> &[Option<RopeRider>; MAX_ROPE_RIDERS] {
        &self.riders
    }

    /// Number of riders currently descending.
    #[inline]
    pub fn active_rider_count(&self) -> usize {
        self.riders.iter().filter(|s| s.is_some()).count()
    }

    /// Retracts the ropes immediately if no riders are currently descending.
    pub fn retract(&mut self) -> bool {
        if self.active_rider_count() > 0 {
            return false;
        }
        self.deployed = false;
        self.rope_len = 0.0;
        true
    }
}

/// Type of object suspended on a helicopter winch / sling-load cable.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SlingTarget {
    Vehicle(u16),
    Crate(u16),
    Personnel(u16),
}

/// Static sling-load capability for an aircraft.
#[derive(Copy, Clone, Debug)]
pub struct SlingSpec {
    pub max_kilos: f32,
    pub hook_local: Vec3,
}

/// Returns the sling-load specification for supported aircraft.
#[inline]
pub fn sling_spec(kind: VehicleKind) -> Option<SlingSpec> {
    match kind {
        VehicleKind::BlackHawk => Some(SlingSpec {
            max_kilos: 3_500.0,
            hook_local: Vec3::new(0.0, -1.0, 0.0),
        }),
        VehicleKind::Osprey => Some(SlingSpec {
            max_kilos: 6_800.0,
            hook_local: Vec3::new(0.0, -1.35, -0.2),
        }),
        _ => None,
    }
}

/// Heavy-lift sling-load specification helper for the Chinook transport helicopter.
#[inline]
pub fn chinook_sling_spec() -> SlingSpec {
    SlingSpec {
        max_kilos: 12_000.0,
        hook_local: Vec3::new(0.0, -1.6, 0.0),
    }
}

/// Runtime state of a suspended sling-load cable and damped pendulum mass.
#[derive(Copy, Clone, Debug, Default)]
pub struct SlingLoadState {
    pub attached: Option<SlingTarget>,
    pub mass_kg: f32,
    pub rope_len: f32,
    pub load_pos: Vec3,
    pub load_vel: Vec3,
    pub swing_angle: Vec2,
}

impl SlingLoadState {
    /// Latches onto `target` if the hook is empty, cargo mass is within `spec.max_kilos`, and
    /// vertical separation is within `SLING_MIN_ALT..=SLING_MAX_ALT`.
    pub fn attach(
        &mut self,
        spec: SlingSpec,
        target: SlingTarget,
        mass_kg: f32,
        hook_world: Vec3,
        target_world: Vec3,
    ) -> bool {
        if self.attached.is_some() {
            return false;
        }
        if !mass_kg.is_finite()
            || !spec.max_kilos.is_finite()
            || mass_kg <= 0.0
            || mass_kg > spec.max_kilos
        {
            return false;
        }
        if !hook_world.is_finite() || !target_world.is_finite() {
            return false;
        }
        let vert_dist = hook_world.y - target_world.y;
        if !(SLING_MIN_ALT..=SLING_MAX_ALT).contains(&vert_dist) {
            return false;
        }

        let rope_len = hook_world.distance(target_world).max(SLING_MIN_ALT);
        self.attached = Some(target);
        self.mass_kg = mass_kg;
        self.rope_len = rope_len;
        self.load_pos = target_world;
        self.load_vel = Vec3::ZERO;
        self.swing_angle = compute_swing_angle(hook_world, target_world);
        true
    }

    /// Advances the damped pendulum simulation, keeping `load_pos` suspended at `rope_len`
    /// below `hook_world` and never penetrating below `ground_y`.
    pub fn step(&mut self, hook_world: Vec3, ground_y: f32, dt: f32) -> Vec3 {
        if self.attached.is_none() || !dt.is_finite() || dt <= 0.0 {
            return self.load_pos;
        }
        if !hook_world.is_finite() || !ground_y.is_finite() {
            return self.load_pos;
        }

        let rope_len = self.rope_len.max(MIN_ROPE_LEN);
        let mut remaining = dt;

        while remaining > 0.0 {
            let sub_dt = remaining.min(SLING_MAX_SUBSTEP);
            remaining -= sub_dt;

            self.load_vel.y -= GRAVITY * sub_dt;
            let damp = (-SLING_DAMPING * sub_dt).exp();
            self.load_vel *= damp;

            let mut pos = self.load_pos + self.load_vel * sub_dt;

            let offset = pos - hook_world;
            let dist = offset.length();
            if dist > 1e-4 {
                let dir = offset / dist;
                pos = hook_world + dir * rope_len;
                let radial_v = self.load_vel.dot(dir);
                self.load_vel -= dir * radial_v;
            } else {
                pos = hook_world - Vec3::Y * rope_len;
                self.load_vel = Vec3::ZERO;
            }

            if pos.y < ground_y {
                pos.y = ground_y;
                if self.load_vel.y < 0.0 {
                    self.load_vel.y = 0.0;
                }
                let ground_damp = (-GROUND_FRICTION * sub_dt).exp();
                self.load_vel.x *= ground_damp;
                self.load_vel.z *= ground_damp;
            }

            if !pos.is_finite() || !self.load_vel.is_finite() {
                let fallback_y = (hook_world.y - rope_len).max(ground_y);
                self.load_pos = Vec3::new(hook_world.x, fallback_y, hook_world.z);
                self.load_vel = Vec3::ZERO;
                self.swing_angle = Vec2::ZERO;
                return self.load_pos;
            }

            self.load_pos = pos;
        }

        self.swing_angle = compute_swing_angle(hook_world, self.load_pos);
        self.load_pos
    }

    /// Returns a multiplier in `[0.55, 1.0]` scaling helicopter agility by suspended payload.
    #[inline]
    pub fn agility_factor(&self, spec: SlingSpec) -> f32 {
        if self.attached.is_none() || !spec.max_kilos.is_finite() || spec.max_kilos <= 0.0 {
            return 1.0;
        }
        let ratio = (self.mass_kg / spec.max_kilos).clamp(0.0, 1.0);
        1.0 - (1.0 - MIN_AGILITY_FACTOR) * ratio
    }

    /// Releases the attached load, returning `(target, safe_touchdown)`.
    ///
    /// `safe_touchdown` is `true` when the load is within `2.2 m` of `ground_y`.
    pub fn release(&mut self, ground_y: f32) -> Option<(SlingTarget, bool)> {
        let target = self.attached.take()?;
        let safe_touchdown = (self.load_pos.y - ground_y) <= SLING_SAFE_TOUCHDOWN_HEIGHT;
        self.mass_kg = 0.0;
        self.rope_len = 0.0;
        self.load_vel = Vec3::ZERO;
        self.swing_angle = Vec2::ZERO;
        Some((target, safe_touchdown))
    }
}

#[inline]
fn compute_swing_angle(hook_world: Vec3, load_pos: Vec3) -> Vec2 {
    let rel = load_pos - hook_world;
    let down = (-rel.y).max(0.001);
    Vec2::new(rel.x.atan2(down), rel.z.atan2(down))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_rope_deploy_bounds() {
        assert!(FastRopeState::supports_fast_rope(VehicleKind::BlackHawk));
        assert!(FastRopeState::supports_fast_rope(VehicleKind::Osprey));
        assert!(!FastRopeState::supports_fast_rope(VehicleKind::LittleBird));
        assert!(!FastRopeState::supports_fast_rope(VehicleKind::Tank));

        let mut state = FastRopeState::default();
        assert!(!state.deploy(VehicleKind::BlackHawk, 4.9, 0.0));
        assert!(!state.deploy(VehicleKind::BlackHawk, 30.1, 0.0));
        assert!(!state.deploy(VehicleKind::BlackHawk, 15.0, 4.5));
        assert!(!state.deploy(VehicleKind::LittleBird, 15.0, 0.0));
        assert!(!state.deployed);

        assert!(state.deploy(VehicleKind::BlackHawk, 15.0, 1.2));
        assert!(state.deployed);
        assert!((state.rope_len - 15.0).abs() < 1e-4);
        assert_eq!(state.rope_count, 2);
    }

    #[test]
    fn fast_rope_riders_descend_at_speed_and_detach() {
        let mut state = FastRopeState::default();
        assert!(state.deploy(VehicleKind::Osprey, 13.0, 0.0));
        assert!(state.start_descent(RopeRiderId::Player));
        assert!(state.start_descent(RopeRiderId::Ally(1)));
        // Duplicate rider rejected.
        assert!(!state.start_descent(RopeRiderId::Ally(1)));
        assert_eq!(state.riders()[0].unwrap().rope_idx, 0);
        assert_eq!(state.riders()[1].unwrap().rope_idx, 1);

        let mut landed = [None; MAX_ROPE_RIDERS];
        // At 6.5 m/s down a 13.0 m rope, 1.0 s reaches halfway (progress = 0.5).
        let n = state.step(13.0, 0.0, 1.0, &mut landed);
        assert_eq!(n, 0);
        let p = state.riders()[0].unwrap().progress;
        assert!((p - 0.5).abs() < 1e-4);
        let anchor = Vec3::new(10.0, 13.0, 5.0);
        let pos = FastRopeState::rider_world_pos(anchor, 13.0, p);
        assert!((pos.y - 6.5).abs() < 1e-4);

        // Another 1.0 s lands both riders cleanly.
        let n = state.step(13.0, 0.0, 1.0, &mut landed);
        assert_eq!(n, 2);
        assert_eq!(landed[0], Some(RopeRiderId::Player));
        assert_eq!(landed[1], Some(RopeRiderId::Ally(1)));
        assert_eq!(state.active_rider_count(), 0);

        // Moving away while empty auto-retracts.
        let n = state.step(13.0, 8.0, 0.1, &mut landed);
        assert_eq!(n, 0);
        assert!(!state.deployed);
    }

    #[test]
    fn sling_load_validation_and_pendulum_settle() {
        let bh = sling_spec(VehicleKind::BlackHawk).expect("BlackHawk supports sling");
        assert!((bh.max_kilos - 3_500.0).abs() < 1e-3);
        let osp = sling_spec(VehicleKind::Osprey).expect("Osprey supports sling");
        assert!((osp.max_kilos - 6_800.0).abs() < 1e-3);
        assert!((chinook_sling_spec().max_kilos - 12_000.0).abs() < 1e-3);
        assert!(sling_spec(VehicleKind::Car).is_none());

        let mut sling = SlingLoadState::default();
        let hook = Vec3::new(0.0, 12.0, 0.0);

        // Overweight rejected.
        assert!(!sling.attach(bh, SlingTarget::Vehicle(1), 4_000.0, hook, Vec3::ZERO));
        // Out-of-range altitude rejected.
        assert!(!sling.attach(bh, SlingTarget::Crate(2), 500.0, Vec3::new(0.0, 3.0, 0.0), Vec3::ZERO));
        assert!(!sling.attach(bh, SlingTarget::Crate(2), 500.0, Vec3::new(0.0, 20.0, 0.0), Vec3::ZERO));
        assert!(sling.attached.is_none());

        // Attach offset load so the pendulum swings and settles.
        let start = Vec3::new(3.0, 2.0, 0.0);
        assert!(sling.attach(bh, SlingTarget::Crate(7), 1_750.0, hook, start));
        assert!(sling.swing_angle.x > 0.1);

        let mut last = start;
        for _ in 0..600 {
            last = sling.step(hook, 0.0, 1.0 / 60.0);
            assert!(last.is_finite());
            assert!(last.y >= 0.0);
        }

        // After 10 seconds of damping, swing should have settled close to vertical.
        assert!(sling.swing_angle.length() < 0.05);
        assert!(last.x.abs() < 0.5);
    }

    #[test]
    fn sling_load_ground_clamp_and_release_modes() {
        let spec = chinook_sling_spec();
        let mut sling = SlingLoadState::default();

        // Safe touchdown release (load at y = 2.0, ground = 0.0).
        let hook_low = Vec3::new(0.0, 8.0, 0.0);
        assert!(sling.attach(spec, SlingTarget::Vehicle(9), 6_000.0, hook_low, Vec3::new(0.0, 2.0, 0.0)));
        let pos = sling.step(hook_low, 0.0, 0.1);
        assert!(pos.y >= 0.0);
        assert_eq!(sling.release(0.0), Some((SlingTarget::Vehicle(9), true)));
        assert!(sling.attached.is_none());

        // Mid-air emergency drop (load at y = 6.0, ground = 0.0).
        let hook_high = Vec3::new(0.0, 14.0, 0.0);
        assert!(sling.attach(spec, SlingTarget::Personnel(3), 120.0, hook_high, Vec3::new(0.0, 6.0, 0.0)));
        assert_eq!(sling.release(0.0), Some((SlingTarget::Personnel(3), false)));
    }

    #[test]
    fn sling_load_agility_factor_scales_with_mass() {
        let spec = sling_spec(VehicleKind::Osprey).unwrap();
        let mut sling = SlingLoadState::default();
        assert!((sling.agility_factor(spec) - 1.0).abs() < 1e-5);

        let hook = Vec3::new(0.0, 10.0, 0.0);
        assert!(sling.attach(spec, SlingTarget::Crate(1), spec.max_kilos * 0.5, hook, Vec3::ZERO));
        assert!((sling.agility_factor(spec) - 0.775).abs() < 1e-4);

        let _ = sling.release(0.0);
        assert!(sling.attach(spec, SlingTarget::Vehicle(2), spec.max_kilos, hook, Vec3::ZERO));
        assert!((sling.agility_factor(spec) - 0.55).abs() < 1e-4);
    }
}
