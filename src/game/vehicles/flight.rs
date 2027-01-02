//! Fixed-wing aerodynamics, takeoff & landing system, and dual control modes.
//!
//! Covers all five fixed-wing archetypes defined in Section 7 of `docs/VEHICLE_ARCHITECTURE_PLAN.md`:
//! - [`PlaneArchetype::LightPlane2`] (2-seat bush/trainer, fixed landing gear)
//! - [`PlaneArchetype::UtilityPlane8`] (8-seat commuter/paradrop transport)
//! - [`PlaneArchetype::FighterJet`] (VTOL-capable supersonic interceptor with afterburner)
//! - [`PlaneArchetype::Ac130`] (heavy gunship orbit platform)
//! - [`PlaneArchetype::MilitaryDrone`] (unmanned tactical UAV)
//!
//! Everything in this module is `Copy` and zero-allocation per frame.

use std::f32::consts::{PI, TAU};

use glam::Vec3;

const GRAVITY: f32 = 9.81;
const THROTTLE_RATE: f32 = 0.55;
const GEAR_DEPLOY_RATE: f32 = 0.65;
const WHEEL_ROLL_DRAG: f32 = 0.55;
const WHEEL_BRAKE_DECEL: f32 = 12.0;
const BELLY_SCRAPE_DECEL: f32 = 18.0;
const ROTATE_PITCH_MIN: f32 = 0.07; // ~4 deg nose-up triggers liftoff at or above rotate_speed
const STALL_NOSE_TARGET: f32 = -0.28; // ~-16 deg gentle nose-down recovery
const MAX_PITCH: f32 = 1.35; // ~77 deg, avoids gimbal singularity

/// Fixed-wing aircraft archetypes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PlaneArchetype {
    LightPlane2,
    UtilityPlane8,
    FighterJet,
    Ac130,
    MilitaryDrone,
}

/// Flight control scheme toggle.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ControlMode {
    /// Point-and-fly flight computer that smoothly banks and pitches toward `aim_dir`.
    MouseAssisted,
    /// Direct pitch, roll, and rudder rates for manual stick feel.
    ManualStick,
}

/// Runway takeoff/landing approach status reported on the HUD.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ApproachStatus {
    Grounded,
    RotateReady,
    Airborne,
    ApproachOk,
    TooFast,
    GearUpWarning,
}

/// Static aerodynamic and handling parameters for a fixed-wing archetype.
#[derive(Copy, Clone, Debug)]
pub struct FixedWingSpec {
    pub name: &'static str,
    pub max_speed: f32,
    pub cruise_speed: f32,
    pub stall_speed: f32,
    pub rotate_speed: f32,
    pub max_thrust: f32,
    pub afterburner_mult: f32,
    pub wing_lift: f32,
    pub flap_lift_bonus: f32,
    pub flap_drag_bonus: f32,
    pub retractable_gear: bool,
    pub vtol_capable: bool,
    pub pitch_rate: f32,
    pub roll_rate: f32,
    pub yaw_rate: f32,
}

const LIGHT_PLANE_2_SPEC: FixedWingSpec = FixedWingSpec {
    name: "Light Plane",
    max_speed: 72.0,
    cruise_speed: 54.0,
    stall_speed: 24.0,
    rotate_speed: 28.0,
    max_thrust: 5.5,
    afterburner_mult: 1.0,
    // Calibrated so lift ≈ GRAVITY at cruise_speed (54 m/s) in level flight.
    wing_lift: 0.00336,
    flap_lift_bonus: 0.35,
    flap_drag_bonus: 0.45,
    retractable_gear: false,
    vtol_capable: false,
    pitch_rate: 1.35,
    roll_rate: 1.80,
    yaw_rate: 0.95,
};

const UTILITY_PLANE_8_SPEC: FixedWingSpec = FixedWingSpec {
    name: "Utility Plane",
    max_speed: 98.0,
    cruise_speed: 76.0,
    stall_speed: 31.0,
    rotate_speed: 36.0,
    max_thrust: 6.2,
    afterburner_mult: 1.0,
    wing_lift: 0.00170,
    flap_lift_bonus: 0.38,
    flap_drag_bonus: 0.50,
    retractable_gear: true,
    vtol_capable: false,
    pitch_rate: 1.05,
    roll_rate: 1.35,
    yaw_rate: 0.80,
};

const FIGHTER_JET_SPEC: FixedWingSpec = FixedWingSpec {
    name: "Fighter Jet",
    max_speed: 280.0,
    cruise_speed: 165.0,
    stall_speed: 58.0,
    rotate_speed: 68.0,
    max_thrust: 18.5,
    afterburner_mult: 1.55,
    wing_lift: 0.00036,
    flap_lift_bonus: 0.32,
    flap_drag_bonus: 0.42,
    retractable_gear: true,
    vtol_capable: true,
    pitch_rate: 2.35,
    roll_rate: 3.40,
    yaw_rate: 1.15,
};

const AC130_SPEC: FixedWingSpec = FixedWingSpec {
    name: "AC-130 Gunship",
    max_speed: 135.0,
    cruise_speed: 96.0,
    stall_speed: 44.0,
    rotate_speed: 52.0,
    max_thrust: 6.8,
    afterburner_mult: 1.0,
    wing_lift: 0.00106,
    flap_lift_bonus: 0.40,
    flap_drag_bonus: 0.55,
    retractable_gear: true,
    vtol_capable: false,
    pitch_rate: 0.72,
    roll_rate: 0.85,
    yaw_rate: 0.55,
};

const MILITARY_DRONE_SPEC: FixedWingSpec = FixedWingSpec {
    name: "Military Drone",
    max_speed: 105.0,
    cruise_speed: 62.0,
    stall_speed: 22.0,
    rotate_speed: 27.0,
    max_thrust: 7.5,
    afterburner_mult: 1.0,
    wing_lift: 0.00255,
    flap_lift_bonus: 0.30,
    flap_drag_bonus: 0.35,
    retractable_gear: true,
    vtol_capable: false,
    pitch_rate: 1.65,
    roll_rate: 2.15,
    yaw_rate: 1.20,
};

/// Returns the static aerodynamic specification for `kind`.
pub fn spec(kind: PlaneArchetype) -> &'static FixedWingSpec {
    match kind {
        PlaneArchetype::LightPlane2 => &LIGHT_PLANE_2_SPEC,
        PlaneArchetype::UtilityPlane8 => &UTILITY_PLANE_8_SPEC,
        PlaneArchetype::FighterJet => &FIGHTER_JET_SPEC,
        PlaneArchetype::Ac130 => &AC130_SPEC,
        PlaneArchetype::MilitaryDrone => &MILITARY_DRONE_SPEC,
    }
}

/// Per-frame pilot control inputs for fixed-wing flight.
#[derive(Copy, Clone, Debug, Default)]
pub struct FlightInput {
    pub throttle_delta: f32,
    pub afterburner: bool,
    pub pitch: f32,
    pub roll: f32,
    pub yaw: f32,
    pub aim_dir: Option<Vec3>,
    pub toggle_gear: bool,
    pub toggle_flaps: bool,
    pub brakes: bool,
    pub toggle_control_mode: bool,
}

/// Zero-allocation telemetry snapshot returned from [`FixedWingState::step`].
#[derive(Copy, Clone, Debug)]
pub struct FlightHudSnapshot {
    pub airspeed_mps: f32,
    pub altitude_agl: f32,
    pub throttle_pct: f32,
    pub gear_down: bool,
    pub flaps_down: bool,
    pub stalling: bool,
    pub approach: ApproachStatus,
    pub control_mode: ControlMode,
}

/// Dynamic kinematic state for a single fixed-wing aircraft.
#[derive(Copy, Clone, Debug)]
pub struct FixedWingState {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub throttle: f32,
    pub gear_down: bool,
    pub gear_deploy: f32,
    pub flaps_down: bool,
    pub on_ground: bool,
    pub control_mode: ControlMode,
}

impl FixedWingState {
    /// Initializes an aircraft stationary on a runway with landing gear down.
    pub fn new_on_runway(_spec: &FixedWingSpec, pos: Vec3, yaw: f32) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            yaw: wrap_angle(yaw),
            pitch: 0.0,
            roll: 0.0,
            throttle: 0.0,
            gear_down: true,
            gear_deploy: 1.0,
            flaps_down: false,
            on_ground: true,
            control_mode: ControlMode::MouseAssisted,
        }
    }

    /// Current airspeed in meters per second.
    #[inline]
    pub fn airspeed(&self) -> f32 {
        self.vel.length()
    }

    /// Unit forward vector derived from current yaw and pitch (right-handed Y-up, yaw=0 -> +Z).
    #[inline]
    fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, cy * cp)
    }

    /// Horizontal unit forward vector (pitch = 0).
    #[inline]
    fn flat_forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        Vec3::new(sy, 0.0, cy)
    }

    /// Evaluates runway takeoff or landing approach status given above-ground altitude `agl`.
    pub fn approach_status(&self, spec: &FixedWingSpec, agl: f32) -> ApproachStatus {
        let speed = self.airspeed();
        if self.on_ground {
            if speed >= spec.rotate_speed {
                ApproachStatus::RotateReady
            } else {
                ApproachStatus::Grounded
            }
        } else {
            let descending = self.vel.y < -0.5;
            if agl < 45.0 && descending && !self.gear_down {
                ApproachStatus::GearUpWarning
            } else if agl < 120.0 && descending && speed > spec.stall_speed * 1.45 {
                ApproachStatus::TooFast
            } else if agl < 120.0
                && descending
                && self.gear_down
                && self.roll.abs() < 0.45
                && self.pitch > -0.35
                && self.pitch < 0.25
            {
                ApproachStatus::ApproachOk
            } else {
                ApproachStatus::Airborne
            }
        }
    }

    /// Advances fixed-wing aerodynamics and ground rollout by `dt` seconds.
    pub fn step(
        &mut self,
        spec: &FixedWingSpec,
        input: FlightInput,
        ground_y: f32,
        dt: f32,
    ) -> FlightHudSnapshot {
        let dt = if dt.is_finite() && dt > 0.0 {
            dt.min(0.05)
        } else {
            0.0
        };

        if input.toggle_control_mode {
            self.control_mode = match self.control_mode {
                ControlMode::MouseAssisted => ControlMode::ManualStick,
                ControlMode::ManualStick => ControlMode::MouseAssisted,
            };
        }

        if spec.retractable_gear {
            if input.toggle_gear {
                self.gear_down = !self.gear_down;
            }
            let target_gear = if self.gear_down { 1.0 } else { 0.0 };
            self.gear_deploy = move_toward(self.gear_deploy, target_gear, GEAR_DEPLOY_RATE * dt);
        } else {
            // Fixed landing gear cannot retract.
            self.gear_down = true;
            self.gear_deploy = 1.0;
        }

        if input.toggle_flaps {
            self.flaps_down = !self.flaps_down;
        }

        self.throttle = (self.throttle + input.throttle_delta * THROTTLE_RATE * dt).clamp(0.0, 1.0);

        if dt > 0.0 {
            if self.on_ground {
                self.step_ground(spec, input, ground_y, dt);
            } else {
                self.step_airborne(spec, input, ground_y, dt);
            }
        }

        let airspeed_mps = self.airspeed();
        let altitude_agl = (self.pos.y - ground_y).max(0.0);
        let stalling = !self.on_ground && airspeed_mps < spec.stall_speed;
        let approach = self.approach_status(spec, altitude_agl);

        FlightHudSnapshot {
            airspeed_mps,
            altitude_agl,
            throttle_pct: (self.throttle * 100.0).clamp(0.0, 100.0),
            gear_down: self.gear_down,
            flaps_down: self.flaps_down,
            stalling,
            approach,
            control_mode: self.control_mode,
        }
    }

    fn step_ground(&mut self, spec: &FixedWingSpec, input: FlightInput, ground_y: f32, dt: f32) {
        let mut speed = Vec3::new(self.vel.x, 0.0, self.vel.z).length();

        // Nosewheel steering on runway.
        let steer_authority = (speed / (spec.rotate_speed * 0.35).max(1.0)).clamp(0.15, 1.0);
        let yaw_cmd = input.yaw.clamp(-1.0, 1.0);
        self.yaw = wrap_angle(self.yaw - yaw_cmd * spec.yaw_rate * 0.7 * steer_authority * dt);

        // Nose rotation becomes effective as airspeed builds past 65% of rotate speed.
        let pitch_cmd = input.pitch.clamp(-1.0, 1.0);
        if speed >= spec.rotate_speed * 0.65 && pitch_cmd > 0.0 {
            self.pitch = (self.pitch + pitch_cmd * spec.pitch_rate * 0.75 * dt).clamp(-0.08, 0.30);
        } else {
            self.pitch = move_toward(self.pitch, 0.0, 1.5 * dt);
        }
        self.roll = move_toward(self.roll, 0.0, 3.0 * dt);

        let ab = if input.afterburner {
            spec.afterburner_mult
        } else {
            1.0
        };
        let thrust = self.throttle * spec.max_thrust * ab;
        let flap_drag = if self.flaps_down {
            1.0 + spec.flap_drag_bonus
        } else {
            1.0
        };
        let cd = spec.max_thrust / (spec.max_speed * spec.max_speed).max(1.0);
        let aero_drag = cd * speed * speed * flap_drag;
        let brake_decel = if input.brakes {
            WHEEL_BRAKE_DECEL
        } else {
            0.0
        };
        let scrape_decel = if !self.gear_down {
            BELLY_SCRAPE_DECEL
        } else {
            0.0
        };

        let decel = aero_drag + WHEEL_ROLL_DRAG + brake_decel + scrape_decel;
        speed = (speed + (thrust - decel) * dt).clamp(0.0, spec.max_speed * ab);

        let flat_fwd = self.flat_forward();
        self.vel = flat_fwd * speed;
        self.pos += self.vel * dt;
        self.pos.y = ground_y;

        // Liftoff when above rotate speed and nose pitched up.
        if speed >= spec.rotate_speed && self.pitch >= ROTATE_PITCH_MIN {
            self.on_ground = false;
            self.vel.y = (speed * self.pitch.sin()).max(2.0);
        }
    }

    fn step_airborne(&mut self, spec: &FixedWingSpec, input: FlightInput, ground_y: f32, dt: f32) {
        let speed = self.airspeed();
        let stalling = speed < spec.stall_speed;

        // Apply pilot attitude commands (MouseAssisted or ManualStick).
        match self.control_mode {
            ControlMode::MouseAssisted => {
                if let Some(dir) = input.aim_dir {
                    if dir.length_squared() > 1.0e-6 && dir.is_finite() {
                        let d = dir.normalize();
                        let desired_yaw = d.x.atan2(d.z);
                        let desired_pitch = d.y.clamp(-0.98, 0.98).asin();
                        let yaw_err = wrap_angle(desired_yaw - self.yaw);
                        let pitch_err = desired_pitch - self.pitch;

                        let target_roll = (-yaw_err * 1.8).clamp(-1.05, 1.05);
                        self.roll = move_toward(self.roll, target_roll, spec.roll_rate * dt);
                        self.yaw = wrap_angle(self.yaw + yaw_err.clamp(-1.0, 1.0) * spec.yaw_rate * 1.4 * dt);
                        self.pitch = (self.pitch
                            + pitch_err.clamp(-1.0, 1.0) * spec.pitch_rate * dt)
                            .clamp(-MAX_PITCH, MAX_PITCH);
                    } else {
                        self.apply_manual_rates(spec, input, dt);
                    }
                } else {
                    self.apply_manual_rates(spec, input, dt);
                }
            }
            ControlMode::ManualStick => {
                self.apply_manual_rates(spec, input, dt);
            }
        }

        // Gentle nose-down stall recovery below stall speed (never snaps or produces NaN).
        if stalling {
            let recovery_rate = (0.85 * (1.0 - speed / spec.stall_speed.max(1.0))).max(0.25);
            self.pitch = move_toward(self.pitch, STALL_NOSE_TARGET, recovery_rate * dt);
            self.roll = move_toward(self.roll, 0.0, 0.55 * dt);
        }

        let forward = self.forward();
        let ab = if input.afterburner {
            spec.afterburner_mult
        } else {
            1.0
        };
        let thrust = forward * (self.throttle * spec.max_thrust * ab);

        let flap_lift = if self.flaps_down {
            1.0 + spec.flap_lift_bonus
        } else {
            1.0
        };
        let flap_drag = if self.flaps_down {
            1.0 + spec.flap_drag_bonus
        } else {
            1.0
        };
        let gear_drag = 1.0 + 0.25 * self.gear_deploy;
        let airbrake = if input.brakes { 1.45 } else { 1.0 };

        let speed_sq = speed * speed;
        let aoa_factor = (1.0 + (self.pitch * 1.8).clamp(-0.6, 1.4)).max(0.2);
        let lift_mag = (speed_sq * spec.wing_lift * flap_lift * aoa_factor).min(GRAVITY * 2.2);

        // Tilt lift vector with roll angle so banking naturally produces coordinated turns.
        let (sr, cr) = self.roll.sin_cos();
        let flat_right = Vec3::new(-self.yaw.cos(), 0.0, self.yaw.sin());
        let lift_dir = (Vec3::Y * cr + flat_right * sr).normalize_or_zero();
        let lift = lift_dir * lift_mag;

        let cd = spec.max_thrust / (spec.max_speed * spec.max_speed).max(1.0);
        let drag_dir = if speed > 1.0e-3 {
            -self.vel / speed
        } else {
            Vec3::ZERO
        };
        let drag = drag_dir * (cd * speed_sq * flap_drag * gear_drag * airbrake);

        let accel = thrust + lift + drag + Vec3::NEG_Y * GRAVITY;
        self.vel += accel * dt;

        // Smoothly weathervane velocity toward the nose direction proportional to airspeed.
        let new_speed = self.vel.length().min(spec.max_speed * ab);
        if new_speed > 1.0e-3 {
            let align = (new_speed / spec.cruise_speed.max(1.0)).clamp(0.0, 1.0) * 2.2 * dt;
            let blended = (self.vel / self.vel.length()).lerp(forward, align.clamp(0.0, 1.0));
            let dir = blended.normalize_or_zero();
            if dir.length_squared() > 0.5 {
                self.vel = dir * new_speed;
            }
        }

        // Guard against any non-finite numerical drift.
        if !self.vel.is_finite() {
            self.vel = Vec3::ZERO;
        }
        self.pos += self.vel * dt;

        // Touchdown on runway / ground.
        if self.pos.y <= ground_y {
            self.pos.y = ground_y;
            self.on_ground = true;
            self.vel.y = 0.0;
            self.roll = 0.0;
            self.pitch = self.pitch.clamp(-0.08, 0.18);
            if !self.gear_down {
                let hs = Vec3::new(self.vel.x, 0.0, self.vel.z).length();
                let next_hs = (hs - BELLY_SCRAPE_DECEL * dt).max(0.0);
                if hs > 1.0e-3 {
                    let scale = next_hs / hs;
                    self.vel.x *= scale;
                    self.vel.z *= scale;
                }
            }
        }
    }

    fn apply_manual_rates(&mut self, spec: &FixedWingSpec, input: FlightInput, dt: f32) {
        let pitch_cmd = input.pitch.clamp(-1.0, 1.0);
        let roll_cmd = input.roll.clamp(-1.0, 1.0);
        let yaw_cmd = input.yaw.clamp(-1.0, 1.0);

        self.pitch = (self.pitch + pitch_cmd * spec.pitch_rate * dt).clamp(-MAX_PITCH, MAX_PITCH);
        self.roll = wrap_angle(self.roll + roll_cmd * spec.roll_rate * dt);
        // Gentle bank-to-turn yaw coupling plus explicit rudder input.
        let bank_turn = -self.roll.sin() * 0.45 * spec.yaw_rate;
        self.yaw = wrap_angle(self.yaw + (bank_turn - yaw_cmd * spec.yaw_rate) * dt);
    }
}

#[inline]
fn move_toward(current: f32, target: f32, max_delta: f32) -> f32 {
    if (target - current).abs() <= max_delta {
        target
    } else {
        current + (target - current).signum() * max_delta
    }
}

#[inline]
fn wrap_angle(angle: f32) -> f32 {
    let mut a = angle % TAU;
    if a > PI {
        a -= TAU;
    } else if a < -PI {
        a += TAU;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_cover_all_archetypes() {
        let light = spec(PlaneArchetype::LightPlane2);
        let util = spec(PlaneArchetype::UtilityPlane8);
        let jet = spec(PlaneArchetype::FighterJet);
        let ac = spec(PlaneArchetype::Ac130);
        let drone = spec(PlaneArchetype::MilitaryDrone);

        assert!(!light.retractable_gear);
        assert!(util.retractable_gear);
        assert!(jet.retractable_gear && jet.vtol_capable && jet.afterburner_mult > 1.0);
        assert!(ac.retractable_gear);
        assert!(drone.retractable_gear);
    }

    #[test]
    fn runway_takeoff_sequence_rotates_and_lifts_off() {
        let s = spec(PlaneArchetype::LightPlane2);
        let mut state = FixedWingState::new_on_runway(s, Vec3::ZERO, 0.0);
        assert!(state.on_ground);
        assert_eq!(state.approach_status(s, 0.0), ApproachStatus::Grounded);

        let dt = 1.0 / 60.0;
        let mut saw_rotate_ready = false;

        // Throttle up and accelerate along the runway until rotate speed is reached.
        for _ in 0..900 {
            let snap = state.step(
                s,
                FlightInput {
                    throttle_delta: 1.0,
                    pitch: if saw_rotate_ready { 0.85 } else { 0.0 },
                    ..Default::default()
                },
                0.0,
                dt,
            );
            if snap.approach == ApproachStatus::RotateReady {
                saw_rotate_ready = true;
            }
            if !state.on_ground {
                break;
            }
        }

        assert!(saw_rotate_ready, "aircraft should reach RotateReady on runway");
        assert!(!state.on_ground, "aircraft should lift off after pitching up");
        assert!(state.vel.y > 0.0);
    }

    #[test]
    fn gear_toggle_respects_retractable_flag() {
        let dt = 1.0 / 60.0;

        // FighterJet has retractable gear.
        let jet_spec = spec(PlaneArchetype::FighterJet);
        let mut jet = FixedWingState::new_on_runway(jet_spec, Vec3::new(0.0, 200.0, 0.0), 0.0);
        jet.on_ground = false;
        jet.vel = Vec3::new(0.0, 0.0, jet_spec.cruise_speed);
        let snap = jet.step(
            jet_spec,
            FlightInput {
                toggle_gear: true,
                ..Default::default()
            },
            0.0,
            dt,
        );
        assert!(!snap.gear_down);

        // UtilityPlane8 has retractable gear.
        let util_spec = spec(PlaneArchetype::UtilityPlane8);
        let mut util = FixedWingState::new_on_runway(util_spec, Vec3::new(0.0, 200.0, 0.0), 0.0);
        util.on_ground = false;
        util.vel = Vec3::new(0.0, 0.0, util_spec.cruise_speed);
        let snap = util.step(
            util_spec,
            FlightInput {
                toggle_gear: true,
                ..Default::default()
            },
            0.0,
            dt,
        );
        assert!(!snap.gear_down);

        // LightPlane2 has fixed gear that stays down.
        let light_spec = spec(PlaneArchetype::LightPlane2);
        let mut light = FixedWingState::new_on_runway(light_spec, Vec3::new(0.0, 120.0, 0.0), 0.0);
        light.on_ground = false;
        light.vel = Vec3::new(0.0, 0.0, light_spec.cruise_speed);
        let snap = light.step(
            light_spec,
            FlightInput {
                toggle_gear: true,
                ..Default::default()
            },
            0.0,
            dt,
        );
        assert!(snap.gear_down);
        assert!((light.gear_deploy - 1.0).abs() < 1.0e-5);
    }

    #[test]
    fn stall_recovery_pitches_nose_down_without_nan() {
        let s = spec(PlaneArchetype::LightPlane2);
        let mut state = FixedWingState::new_on_runway(s, Vec3::new(0.0, 300.0, 0.0), 0.0);
        state.on_ground = false;
        state.pitch = 0.25;
        state.vel = Vec3::new(0.0, 0.0, s.stall_speed * 0.5);
        state.control_mode = ControlMode::ManualStick;

        let initial_pitch = state.pitch;
        let dt = 1.0 / 60.0;
        let mut last_snap = state.step(s, FlightInput::default(), 0.0, dt);
        for _ in 0..30 {
            last_snap = state.step(s, FlightInput::default(), 0.0, dt);
        }

        assert!(last_snap.stalling);
        assert!(state.pitch < initial_pitch, "stall should pitch nose gently down");
        assert!(state.pos.is_finite() && state.vel.is_finite());
        assert!(state.pitch.is_finite() && state.roll.is_finite() && state.yaw.is_finite());
    }

    #[test]
    fn landing_approach_warnings_and_braking_stop() {
        let s = spec(PlaneArchetype::UtilityPlane8);
        let mut state = FixedWingState::new_on_runway(s, Vec3::new(0.0, 35.0, 0.0), 0.0);
        state.on_ground = false;
        state.gear_down = false;
        state.gear_deploy = 0.0;
        state.vel = Vec3::new(0.0, -3.5, s.stall_speed * 1.15);

        assert_eq!(state.approach_status(s, 35.0), ApproachStatus::GearUpWarning);

        // Deploy gear -> transitions to ApproachOk.
        let dt = 1.0 / 60.0;
        let snap = state.step(
            s,
            FlightInput {
                toggle_gear: true,
                ..Default::default()
            },
            0.0,
            dt,
        );
        assert!(snap.gear_down);
        assert_eq!(snap.approach, ApproachStatus::ApproachOk);

        // Touch down and brake to a stop.
        state.pos.y = 0.5;
        state.vel = Vec3::new(0.0, -2.0, s.stall_speed * 1.1);
        state.throttle = 0.0;
        for _ in 0..600 {
            state.step(
                s,
                FlightInput {
                    brakes: true,
                    ..Default::default()
                },
                0.0,
                dt,
            );
        }
        assert!(state.on_ground);
        assert!(state.airspeed() < 0.5, "brakes should stop the aircraft on the runway");
    }
}
