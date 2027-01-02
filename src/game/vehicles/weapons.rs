//! Unified FPS-like direct-control vehicle weapons and AI loiter/orbit steering.
//!
//! Zero-allocation runtime types shared by ground armor, utility mounts, helicopters,
//! and dropships. See `docs/VEHICLE_ARCHITECTURE_PLAN.md` (Sections 5 and 8.2).

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use super::VehicleKind;

/// Standard bottom-bar control hint for armed direct-control vehicles.
pub const DEFAULT_WEAPON_HINTS: &str = "LMB FIRE | RMB ZOOM | Q WEAPON | R AMMO | 1-4 SEATS";

/// Weapon station group selectable via `Q` / mouse wheel.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WeaponGroup {
    PrimaryGun,
    SecondaryCoax,
    Missiles,
    Autocannon25,
    Bofors40,
    Howitzer105,
}

impl WeaponGroup {
    pub fn label(self) -> &'static str {
        match self {
            WeaponGroup::PrimaryGun => "PRIMARY GUN",
            WeaponGroup::SecondaryCoax => "COAX MG",
            WeaponGroup::Missiles => "MISSILES",
            WeaponGroup::Autocannon25 => "25MM AUTOCANNON",
            WeaponGroup::Bofors40 => "40MM BOFORS",
            WeaponGroup::Howitzer105 => "105MM HOWITZER",
        }
    }
}

/// Ammunition type selectable via `R`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AmmoType {
    Standard,
    He,
    Ap,
    Smoke,
}

impl AmmoType {
    pub fn label(self) -> &'static str {
        match self {
            AmmoType::Standard => "STD",
            AmmoType::He => "HE",
            AmmoType::Ap => "AP",
            AmmoType::Smoke => "SMOKE",
        }
    }
}

/// Per-frame player input for direct-control vehicle weapons.
#[derive(Copy, Clone, Debug, Default)]
pub struct DirectFireInput {
    pub aim_world: Vec3,
    pub fire_primary: bool,
    pub fire_secondary: bool,
    pub zoom_optics: bool,
    pub cycle_group: bool,
    pub cycle_ammo: bool,
    pub manual_reload: bool,
}

/// Static capability table for an armed vehicle weapon mount.
#[derive(Copy, Clone, Debug)]
pub struct WeaponMountSpec {
    pub groups: &'static [WeaponGroup],
    pub ammo_types: &'static [AmmoType],
    /// Maximum turret/gimbal slew rate in radians per second.
    pub turn_rate: f32,
    /// `(min_pitch, max_pitch)` in radians relative to horizontal.
    pub pitch_limits: (f32, f32),
    /// Base reload or shell-cycle duration in seconds (at `loader_mult = 1.0`).
    pub base_reload: f32,
    /// Seconds between shots for the secondary/coaxial mount.
    pub coax_cooldown: f32,
    /// Effective engagement range in meters.
    pub range: f32,
    /// Whether this vehicle has a dedicated loader crew station.
    pub has_loader: bool,
}

static TANK_GROUPS: [WeaponGroup; 2] = [WeaponGroup::PrimaryGun, WeaponGroup::SecondaryCoax];
static TANK_AMMO: [AmmoType; 3] = [AmmoType::He, AmmoType::Ap, AmmoType::Smoke];

static APC_GROUPS: [WeaponGroup; 2] = [WeaponGroup::Autocannon25, WeaponGroup::SecondaryCoax];
static APC_AMMO: [AmmoType; 2] = [AmmoType::Ap, AmmoType::He];

static MG_GROUPS: [WeaponGroup; 1] = [WeaponGroup::PrimaryGun];
static STD_AMMO: [AmmoType; 1] = [AmmoType::Standard];

static AIR_ATTACK_GROUPS: [WeaponGroup; 2] = [WeaponGroup::PrimaryGun, WeaponGroup::Missiles];
static AIR_AMMO: [AmmoType; 2] = [AmmoType::Standard, AmmoType::He];

/// Returns the static weapon mount specification for an armed `VehicleKind`, or `None` if unarmed.
pub fn mount_spec(kind: VehicleKind) -> Option<WeaponMountSpec> {
    match kind {
        VehicleKind::Tank => Some(WeaponMountSpec {
            groups: &TANK_GROUPS,
            ammo_types: &TANK_AMMO,
            turn_rate: 1.1,
            pitch_limits: (-0.17, 0.35),
            base_reload: 5.0,
            coax_cooldown: 0.11,
            range: 90.0,
            has_loader: true,
        }),
        VehicleKind::MediumTank => Some(WeaponMountSpec {
            groups: &TANK_GROUPS,
            ammo_types: &TANK_AMMO,
            turn_rate: 0.45,
            pitch_limits: (-0.17, 0.43),
            base_reload: 4.0,
            coax_cooldown: 0.12,
            range: 75.0,
            has_loader: true,
        }),
        VehicleKind::Apc => Some(WeaponMountSpec {
            groups: &APC_GROUPS,
            ammo_types: &APC_AMMO,
            turn_rate: 3.6,
            pitch_limits: (-0.25, 0.85),
            base_reload: 0.28,
            coax_cooldown: 0.1,
            range: 46.0,
            has_loader: false,
        }),
        VehicleKind::Humvee => Some(WeaponMountSpec {
            groups: &MG_GROUPS,
            ammo_types: &STD_AMMO,
            turn_rate: 4.0,
            pitch_limits: (-0.25, 1.0),
            base_reload: 0.1,
            coax_cooldown: 0.1,
            range: 55.0,
            has_loader: false,
        }),
        VehicleKind::BlackHawk => Some(WeaponMountSpec {
            groups: &MG_GROUPS,
            ammo_types: &STD_AMMO,
            turn_rate: 3.2,
            pitch_limits: (-0.75, 0.25),
            base_reload: 0.08,
            coax_cooldown: 0.08,
            range: 120.0,
            has_loader: false,
        }),
        VehicleKind::LittleBird => Some(WeaponMountSpec {
            groups: &AIR_ATTACK_GROUPS,
            ammo_types: &AIR_AMMO,
            turn_rate: 2.8,
            pitch_limits: (-0.55, 0.2),
            base_reload: 0.07,
            coax_cooldown: 0.65,
            range: 140.0,
            has_loader: false,
        }),
        VehicleKind::Dropship => Some(WeaponMountSpec {
            groups: &AIR_ATTACK_GROUPS,
            ammo_types: &AIR_AMMO,
            turn_rate: 2.4,
            pitch_limits: (-0.45, 0.35),
            base_reload: 0.18,
            coax_cooldown: 0.8,
            range: 180.0,
            has_loader: false,
        }),
        _ => None,
    }
}

/// Output emitted by [`DirectWeaponState::step`] for spawning tracers, shells, or missiles.
#[derive(Copy, Clone, Debug)]
pub struct FireEvent {
    pub fired_primary: bool,
    pub fired_secondary: bool,
    pub active_group: WeaponGroup,
    pub active_ammo: AmmoType,
    /// Unit vector in world space pointing along the physical barrel bore.
    pub muzzle_dir: Vec3,
}

/// Fixed-size, zero-allocation snapshot driving the bottom-center weapon HUD bar.
#[derive(Copy, Clone, Debug)]
pub struct HudWeaponStrip {
    pub active_group: &'static str,
    pub active_ammo: &'static str,
    pub ammo_remaining: u16,
    pub ammo_capacity: u16,
    /// Reload completion in `0.0..=1.0` (`1.0` when ready to fire).
    pub reload_progress: f32,
    pub reloading: bool,
    pub zoomed: bool,
    pub loader_active: bool,
    pub slow_reload_warning: bool,
    pub hints: &'static str,
}

/// Default ammunition capacity for a given weapon specification.
fn default_capacity(spec: WeaponMountSpec) -> u16 {
    if spec.has_loader {
        40
    } else if spec.groups.contains(&WeaponGroup::Autocannon25) {
        240
    } else {
        400
    }
}

/// Zero-allocation runtime state for an armed vehicle's direct-control weapon mount.
#[derive(Copy, Clone, Debug)]
pub struct DirectWeaponState {
    /// Physical turret yaw relative to hull forward (radians).
    pub turret_yaw: f32,
    /// Physical gun elevation angle relative to horizontal (radians).
    pub gun_pitch: f32,
    /// Desired aim yaw relative to hull forward (radians).
    pub target_yaw: f32,
    /// Desired aim elevation angle relative to horizontal (radians).
    pub target_pitch: f32,
    pub group_idx: u8,
    pub ammo_idx: u8,
    pub reload_left: f32,
    pub reload_total: f32,
    pub coax_left: f32,
    pub zoomed: bool,
    pub ammo_remaining: u16,
    pub ammo_capacity: u16,
}

impl Default for DirectWeaponState {
    fn default() -> Self {
        Self {
            turret_yaw: 0.0,
            gun_pitch: 0.0,
            target_yaw: 0.0,
            target_pitch: 0.0,
            group_idx: 0,
            ammo_idx: 0,
            reload_left: 0.0,
            reload_total: 0.0,
            coax_left: 0.0,
            zoomed: false,
            ammo_remaining: 0,
            ammo_capacity: 0,
        }
    }
}

impl DirectWeaponState {
    /// Initializes state from a mount specification with a full ammunition load.
    pub fn new(spec: WeaponMountSpec) -> Self {
        let cap = default_capacity(spec);
        Self {
            ammo_remaining: cap,
            ammo_capacity: cap,
            reload_total: spec.base_reload.max(0.0),
            ..Self::default()
        }
    }

    /// Active weapon group selected by the operator.
    pub fn active_group(&self, spec: WeaponMountSpec) -> WeaponGroup {
        if spec.groups.is_empty() {
            return WeaponGroup::PrimaryGun;
        }
        spec.groups[self.group_idx as usize % spec.groups.len()]
    }

    /// Active ammunition type selected by the operator.
    pub fn active_ammo(&self, spec: WeaponMountSpec) -> AmmoType {
        if spec.ammo_types.is_empty() {
            return AmmoType::Standard;
        }
        spec.ammo_types[self.ammo_idx as usize % spec.ammo_types.len()]
    }

    /// Advances turret slew, cycling, cooldowns, and firing by `dt` seconds.
    ///
    /// `loader_mult` scales reload time (`1.0` with an active loader, `1.65` without).
    pub fn step(
        &mut self,
        spec: WeaponMountSpec,
        hull_pos: Vec3,
        hull_yaw: f32,
        input: DirectFireInput,
        loader_mult: f32,
        dt: f32,
    ) -> FireEvent {
        let dt = dt.max(0.0);
        let loader_mult = loader_mult.max(0.1);

        if input.cycle_group && !spec.groups.is_empty() {
            self.group_idx = ((self.group_idx as usize + 1) % spec.groups.len()) as u8;
        } else if !spec.groups.is_empty() {
            self.group_idx = (self.group_idx as usize % spec.groups.len()) as u8;
        }

        if input.cycle_ammo && !spec.ammo_types.is_empty() {
            self.ammo_idx = ((self.ammo_idx as usize + 1) % spec.ammo_types.len()) as u8;
        } else if !spec.ammo_types.is_empty() {
            self.ammo_idx = (self.ammo_idx as usize % spec.ammo_types.len()) as u8;
        }

        self.zoomed = input.zoom_optics;
        self.reload_left = (self.reload_left - dt).max(0.0);
        self.coax_left = (self.coax_left - dt).max(0.0);

        // Compute desired hull-relative aim angles from world aim point.
        let to_target = input.aim_world - hull_pos;
        let horiz = Vec2::new(to_target.x, to_target.z).length();
        if horiz > 1e-4 || to_target.y.abs() > 1e-4 {
            let world_yaw = to_target.x.atan2(to_target.z);
            self.target_yaw = wrap_angle(world_yaw - hull_yaw);
            let raw_pitch = to_target.y.atan2(horiz.max(1e-4));
            self.target_pitch = raw_pitch.clamp(spec.pitch_limits.0, spec.pitch_limits.1);
        }

        // Slew turret yaw and gun pitch at the mount's maximum angular speed.
        let max_step = spec.turn_rate.max(0.0) * dt;
        let yaw_delta = wrap_angle(self.target_yaw - self.turret_yaw).clamp(-max_step, max_step);
        self.turret_yaw = wrap_angle(self.turret_yaw + yaw_delta);

        let pitch_delta = (self.target_pitch - self.gun_pitch).clamp(-max_step, max_step);
        self.gun_pitch = (self.gun_pitch + pitch_delta).clamp(spec.pitch_limits.0, spec.pitch_limits.1);

        let active_group = self.active_group(spec);
        let active_ammo = self.active_ammo(spec);

        let mut fired_primary = false;
        let mut fired_secondary = false;

        if input.manual_reload && self.reload_left <= 0.0 && spec.base_reload > 0.0 {
            let duration = spec.base_reload * loader_mult;
            self.reload_total = duration;
            self.reload_left = duration;
        } else if input.fire_primary {
            if active_group == WeaponGroup::SecondaryCoax {
                if self.coax_left <= 0.0 {
                    fired_secondary = true;
                    self.coax_left = spec.coax_cooldown.max(0.0);
                }
            } else if self.reload_left <= 0.0 && (self.ammo_capacity == 0 || self.ammo_remaining > 0) {
                fired_primary = true;
                if self.ammo_remaining > 0 {
                    self.ammo_remaining -= 1;
                }
                let duration = spec.base_reload * loader_mult;
                self.reload_total = duration;
                self.reload_left = duration;
            }
        }

        if input.fire_secondary && !fired_secondary && self.coax_left <= 0.0 {
            fired_secondary = true;
            self.coax_left = spec.coax_cooldown.max(0.0);
        }

        let world_yaw = hull_yaw + self.turret_yaw;
        let cos_p = self.gun_pitch.cos();
        let muzzle_dir = Vec3::new(world_yaw.sin() * cos_p, self.gun_pitch.sin(), world_yaw.cos() * cos_p);

        FireEvent {
            fired_primary,
            fired_secondary,
            active_group,
            active_ammo,
            muzzle_dir,
        }
    }

    /// Angular error in radians between the player's aim and the physical barrel bore.
    pub fn alignment_error_rad(&self) -> f32 {
        let dy = wrap_angle(self.target_yaw - self.turret_yaw);
        let dp = self.target_pitch - self.gun_pitch;
        (dy * dy + dp * dp).sqrt()
    }

    /// Normalized reload completion in `0.0..=1.0` (`1.0` when ready to fire).
    pub fn reload_progress(&self) -> f32 {
        if self.reload_left <= 0.0 || self.reload_total <= 1e-6 {
            return 1.0;
        }
        (1.0 - self.reload_left / self.reload_total).clamp(0.0, 1.0)
    }

    /// Builds a zero-allocation HUD status strip for the active weapon mount.
    pub fn hud_strip(&self, spec: WeaponMountSpec, loader_active: bool) -> HudWeaponStrip {
        let active_group = self.active_group(spec);
        let active_ammo = self.active_ammo(spec);
        let reloading = self.reload_left > 0.0;
        let slow_reload_warning = spec.has_loader && !loader_active;

        HudWeaponStrip {
            active_group: active_group.label(),
            active_ammo: active_ammo.label(),
            ammo_remaining: self.ammo_remaining,
            ammo_capacity: self.ammo_capacity,
            reload_progress: self.reload_progress(),
            reloading,
            zoomed: self.zoomed,
            loader_active: spec.has_loader && loader_active,
            slow_reload_warning,
            hints: DEFAULT_WEAPON_HINTS,
        }
    }
}

/// Selectable AI behavior mode for crewed vehicles and linked UAVs.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum AiBehavior {
    Idle,
    Hold { anchor: Vec3 },
    Orbit { center: Vec2, radius: f32, altitude: f32, clockwise: bool },
    MoveTo { goal: Vec2, land: bool },
    Follow,
}

impl AiBehavior {
    pub fn label(self) -> &'static str {
        match self {
            AiBehavior::Idle => "IDLE",
            AiBehavior::Hold { .. } => "HOLD",
            AiBehavior::Orbit { .. } => "ORBIT",
            AiBehavior::MoveTo { land: true, .. } => "LAND",
            AiBehavior::MoveTo { land: false, .. } => "MOVE TO",
            AiBehavior::Follow => "FOLLOW",
        }
    }
}

/// Steering output produced by [`step_ai_behavior`].
#[derive(Copy, Clone, Debug, Default)]
pub struct AiSteerOutput {
    pub desired_vel: Vec3,
    pub desired_yaw: f32,
    pub hold_position: bool,
}

/// Computes desired velocity and heading for a vehicle executing `mode`.
pub fn step_ai_behavior(
    mode: AiBehavior,
    pos: Vec3,
    yaw: f32,
    cruise_speed: f32,
    is_air: bool,
) -> AiSteerOutput {
    let cruise_speed = cruise_speed.max(0.0);
    match mode {
        AiBehavior::Idle => AiSteerOutput {
            desired_vel: Vec3::ZERO,
            desired_yaw: yaw,
            hold_position: false,
        },
        AiBehavior::Hold { anchor } => {
            let delta = anchor - pos;
            let horiz = Vec2::new(delta.x, delta.z);
            let horiz_gain = if is_air { 1.5 } else { 2.0 };
            let mut desired_h = horiz * horiz_gain;
            if desired_h.length() > cruise_speed && cruise_speed > 0.0 {
                desired_h = desired_h.normalize() * cruise_speed;
            }
            let vy = if is_air {
                (delta.y * 1.5).clamp(-cruise_speed * 0.5, cruise_speed * 0.5)
            } else {
                0.0
            };
            AiSteerOutput {
                desired_vel: Vec3::new(desired_h.x, vy, desired_h.y),
                desired_yaw: yaw,
                hold_position: true,
            }
        }
        AiBehavior::Orbit {
            center,
            radius,
            altitude,
            clockwise,
        } => {
            let target_r = radius.max(1.0);
            let rel = Vec2::new(pos.x - center.x, pos.z - center.y);
            let dist = rel.length();
            let radial = if dist > 1e-4 {
                rel / dist
            } else {
                Vec2::X
            };
            // Tangent aligned with clockwise or counter-clockwise orbit around +Y.
            let tangent = if clockwise {
                Vec2::new(radial.y, -radial.x)
            } else {
                Vec2::new(-radial.y, radial.x)
            };
            let radial_err = dist - target_r;
            let radial_corr = (-radial_err * 0.6).clamp(-cruise_speed * 0.75, cruise_speed * 0.75);
            let mut horiz = tangent * cruise_speed + radial * radial_corr;
            if horiz.length() > cruise_speed && cruise_speed > 0.0 {
                horiz = horiz.normalize() * cruise_speed;
            }
            let vy = if is_air {
                let alt_err = altitude - pos.y;
                (alt_err * 1.2).clamp(-cruise_speed * 0.6, cruise_speed * 0.6)
            } else {
                0.0
            };
            let desired_yaw = if tangent.length_squared() > 1e-6 {
                tangent.x.atan2(tangent.y)
            } else {
                yaw
            };
            AiSteerOutput {
                desired_vel: Vec3::new(horiz.x, vy, horiz.y),
                desired_yaw,
                hold_position: false,
            }
        }
        AiBehavior::MoveTo { goal, land } => {
            let to_goal = goal - Vec2::new(pos.x, pos.z);
            let dist = to_goal.length();
            if dist < 0.5 && (!land || !is_air) {
                return AiSteerOutput {
                    desired_vel: Vec3::ZERO,
                    desired_yaw: yaw,
                    hold_position: true,
                };
            }
            let dir = if dist > 1e-4 { to_goal / dist } else { Vec2::ZERO };
            let speed = (dist * 1.2).min(cruise_speed);
            let horiz = dir * speed;
            let vy = if is_air && land && dist < 8.0 {
                (-pos.y * 0.8).clamp(-6.0, 0.0)
            } else {
                0.0
            };
            let desired_yaw = if dist > 0.5 {
                dir.x.atan2(dir.y)
            } else {
                yaw
            };
            AiSteerOutput {
                desired_vel: Vec3::new(horiz.x, vy, horiz.y),
                desired_yaw,
                hold_position: dist < 0.5,
            }
        }
        AiBehavior::Follow => AiSteerOutput {
            desired_vel: Vec3::ZERO,
            desired_yaw: yaw,
            hold_position: false,
        },
    }
}

/// Wraps an angle in radians into `(-PI, PI]`.
fn wrap_angle(mut a: f32) -> f32 {
    while a > PI {
        a -= TAU;
    }
    while a <= -PI {
        a += TAU;
    }
    a
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    #[test]
    fn turret_slews_smoothly_toward_90_degree_target() {
        let spec = mount_spec(VehicleKind::Tank).expect("tank is armed");
        let mut state = DirectWeaponState::new(spec);
        let input = DirectFireInput {
            aim_world: Vec3::new(50.0, 0.0, 0.0), // +X is +90 deg from +Z hull forward
            ..DirectFireInput::default()
        };

        let dt = 0.05;
        let mut prev_err = FRAC_PI_2;
        for _ in 0..40 {
            state.step(spec, Vec3::ZERO, 0.0, input, 1.0, dt);
            let err = state.alignment_error_rad();
            assert!(
                err <= prev_err + 1e-5,
                "alignment error increased: {prev_err} -> {err}"
            );
            prev_err = err;
        }
        assert!(
            state.alignment_error_rad() < 1e-3,
            "turret failed to converge, error = {}",
            state.alignment_error_rad()
        );
    }

    #[test]
    fn cycles_weapon_groups_and_ammo_types() {
        let spec = mount_spec(VehicleKind::Tank).expect("tank is armed");
        let mut state = DirectWeaponState::new(spec);
        assert_eq!(state.active_group(spec), WeaponGroup::PrimaryGun);
        assert_eq!(state.active_ammo(spec), AmmoType::He);

        let cycle = DirectFireInput {
            aim_world: Vec3::Z * 20.0,
            cycle_group: true,
            cycle_ammo: true,
            ..DirectFireInput::default()
        };
        state.step(spec, Vec3::ZERO, 0.0, cycle, 1.0, 0.016);
        assert_eq!(state.active_group(spec), WeaponGroup::SecondaryCoax);
        assert_eq!(state.active_ammo(spec), AmmoType::Ap);

        state.step(spec, Vec3::ZERO, 0.0, cycle, 1.0, 0.016);
        assert_eq!(state.active_group(spec), WeaponGroup::PrimaryGun);
        assert_eq!(state.active_ammo(spec), AmmoType::Smoke);

        state.step(spec, Vec3::ZERO, 0.0, cycle, 1.0, 0.016);
        assert_eq!(state.active_ammo(spec), AmmoType::He);
    }

    #[test]
    fn loader_multiplier_scales_reload_and_warning() {
        let spec = mount_spec(VehicleKind::Tank).expect("tank is armed");
        let fire = DirectFireInput {
            aim_world: Vec3::Z * 30.0,
            fire_primary: true,
            ..DirectFireInput::default()
        };

        let mut loaded = DirectWeaponState::new(spec);
        let ev_loaded = loaded.step(spec, Vec3::ZERO, 0.0, fire, 1.0, 0.016);
        assert!(ev_loaded.fired_primary);
        assert!((loaded.reload_total - spec.base_reload).abs() < 1e-4);
        let hud_loaded = loaded.hud_strip(spec, true);
        assert!(hud_loaded.loader_active);
        assert!(!hud_loaded.slow_reload_warning);

        let mut solo = DirectWeaponState::new(spec);
        let ev_solo = solo.step(spec, Vec3::ZERO, 0.0, fire, 1.65, 0.016);
        assert!(ev_solo.fired_primary);
        assert!((solo.reload_total - spec.base_reload * 1.65).abs() < 1e-4);
        let hud_solo = solo.hud_strip(spec, false);
        assert!(!hud_solo.loader_active);
        assert!(hud_solo.slow_reload_warning);
    }

    #[test]
    fn orbit_maintains_radius_and_altitude() {
        let center = Vec2::new(10.0, -5.0);
        let radius = 80.0;
        let altitude = 60.0;
        let mode = AiBehavior::Orbit {
            center,
            radius,
            altitude,
            clockwise: true,
        };

        let mut pos = Vec3::new(center.x + radius + 12.0, altitude - 10.0, center.y);
        let mut yaw = 0.0;
        let dt = 0.1;
        for _ in 0..200 {
            let out = step_ai_behavior(mode, pos, yaw, 25.0, true);
            pos += out.desired_vel * dt;
            yaw = out.desired_yaw;
            assert!(pos.is_finite());
        }

        let final_r = Vec2::new(pos.x - center.x, pos.z - center.y).length();
        assert!(
            (final_r - radius).abs() < 2.5,
            "orbit radius drifted: {final_r} vs {radius}"
        );
        assert!(
            (pos.y - altitude).abs() < 1.0,
            "orbit altitude drifted: {} vs {altitude}",
            pos.y
        );
    }

    #[test]
    fn hold_converges_to_anchor() {
        let anchor = Vec3::new(15.0, 30.0, -20.0);
        let mode = AiBehavior::Hold { anchor };

        let mut pos = Vec3::new(5.0, 18.0, -8.0);
        let dt = 0.1;
        for _ in 0..120 {
            let out = step_ai_behavior(mode, pos, 0.5, 20.0, true);
            assert!(out.hold_position);
            pos += out.desired_vel * dt;
        }

        assert!(
            pos.distance(anchor) < 0.25,
            "hold did not converge: {pos:?} vs {anchor:?}"
        );
    }
}
