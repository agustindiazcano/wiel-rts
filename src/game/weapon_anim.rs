//! Smooth procedural first-person and third-person weapon animations.
//!
//! Uses second-order spring-damper physics (inspired by Modern Warfare 2019 / Escape from Tarkov)
//! for weapon weight, mouse-look sway, strafe banking, recoil recovery, landing impulses, equip/draw
//! arcs, post-shot pump/bolt cycling, and multi-phase per-weapon reload choreography with visible
//! magazine meshes in the support hand. Zero per-frame heap allocations.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Mat4, Quat, Vec3};

use crate::game::weapons::WeaponKind;

/// Critically/under-damped scalar second-order spring.
#[derive(Copy, Clone, Debug, Default)]
pub struct Spring1 {
    pub value: f32,
    pub vel: f32,
}

impl Spring1 {
    pub fn impulse(&mut self, dv: f32) {
        self.vel += dv;
    }

    pub fn step(&mut self, target: f32, stiffness: f32, damping: f32, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        // Two substeps keep stiff springs rock-solid even at low frame rates.
        let h = dt * 0.5;
        for _ in 0..2 {
            let acc = (target - self.value) * stiffness - self.vel * damping;
            self.vel += acc * h;
            self.value += self.vel * h;
        }
    }
}

/// Critically/under-damped 3D second-order spring.
#[derive(Copy, Clone, Debug, Default)]
pub struct Spring3 {
    pub value: Vec3,
    pub vel: Vec3,
}

impl Spring3 {
    pub fn impulse(&mut self, dv: Vec3) {
        self.vel += dv;
    }

    pub fn step(&mut self, target: Vec3, stiffness: f32, damping: f32, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        let h = dt * 0.5;
        for _ in 0..2 {
            let acc = (target - self.value) * stiffness - self.vel * damping;
            self.vel += acc * h;
            self.value += self.vel * h;
        }
    }
}

/// Reload archetype grouped by mechanical action across all 26 weapons.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ReloadStyle {
    /// Bottom-inserted detachable box magazine (rifles, SMGs, semi-auto pistols).
    BoxMag,
    /// Tube-fed pump shotgun loaded one shell at a time through the bottom gate.
    ShellTube,
    /// Swing-out cylinder revolver with dump and speedloader.
    Revolver,
    /// Heavy belt-fed / drum / ammo-can weapon.
    HeavyBox,
    /// Top-loading clip or bolt-action rifle.
    TopClip,
    /// Launchers, plasma cells, and fuel canisters.
    CanisterTube,
}

impl ReloadStyle {
    pub fn of(w: WeaponKind) -> Self {
        match w {
            WeaponKind::Shotgun | WeaponKind::TrenchGun => Self::ShellTube,
            WeaponKind::Revolver => Self::Revolver,
            WeaponKind::M249 | WeaponKind::Mg42 | WeaponKind::Gatling | WeaponKind::SmartGun => Self::HeavyBox,
            WeaponKind::Garand | WeaponKind::Springfield | WeaponKind::Kar98 | WeaponKind::Kar98Scope => Self::TopClip,
            WeaponKind::GrenadeLauncher | WeaponKind::MissileLauncher | WeaponKind::Bazooka | WeaponKind::Plasma | WeaponKind::Flamethrower | WeaponKind::MeltaGun => Self::CanisterTube,
            _ => Self::BoxMag,
        }
    }
}

/// Handling weight parameters for spring-damper inertia & equip timing.
#[derive(Copy, Clone, Debug)]
pub struct Handling {
    /// Equip/draw duration in seconds.
    pub draw_time: f32,
    /// Sway stiffness (lower = heavier inertia lag).
    pub sway_stiff: f32,
    /// Sway damping.
    pub sway_damp: f32,
    /// Recoil recovery stiffness.
    pub recoil_stiff: f32,
    /// Recoil recovery damping.
    pub recoil_damp: f32,
    /// Max look sway amplitude multiplier.
    pub sway_scale: f32,
}

pub fn handling(w: WeaponKind) -> Handling {
    if w.is_handgun() {
        Handling { draw_time: 0.26, sway_stiff: 170.0, sway_damp: 19.0, recoil_stiff: 260.0, recoil_damp: 22.0, sway_scale: 0.72 }
    } else if matches!(w, WeaponKind::Smg | WeaponKind::Thompson | WeaponKind::Mp40 | WeaponKind::CarbineM1) {
        Handling { draw_time: 0.32, sway_stiff: 145.0, sway_damp: 17.5, recoil_stiff: 230.0, recoil_damp: 21.0, sway_scale: 0.88 }
    } else if w.is_heavy() || matches!(w, WeaponKind::MissileLauncher | WeaponKind::Bazooka | WeaponKind::Flamethrower | WeaponKind::MeltaGun) {
        Handling { draw_time: 0.50, sway_stiff: 88.0, sway_damp: 14.0, recoil_stiff: 155.0, recoil_damp: 17.0, sway_scale: 1.30 }
    } else if w.is_scoped() || matches!(w, WeaponKind::Shotgun | WeaponKind::TrenchGun | WeaponKind::GrenadeLauncher) {
        Handling { draw_time: 0.42, sway_stiff: 108.0, sway_damp: 15.5, recoil_stiff: 175.0, recoil_damp: 18.0, sway_scale: 1.12 }
    } else {
        Handling { draw_time: 0.36, sway_stiff: 125.0, sway_damp: 16.5, recoil_stiff: 205.0, recoil_damp: 19.5, sway_scale: 1.00 }
    }
}

/// Output of the multi-phase reload choreography for a given progress `t` in `0..=1`.
#[derive(Copy, Clone, Debug)]
pub struct ReloadPose {
    /// Weapon translation offset in view space (`-right, up, forward`).
    pub gun_pos: Vec3,
    /// Weapon Euler rotation `(pitch_x, yaw_y, roll_z)` in radians.
    pub gun_rot: Vec3,
    /// Support (left) hand target in weapon-local space.
    pub left_hand: Vec3,
    /// Support palm normal direction in weapon-local space.
    pub left_palm: Vec3,
    /// If `Some((offset, rot_euler))`, renders `weapon.mag_mesh()` attached to the support hand.
    pub mag_in_hand: Option<(Vec3, Vec3)>,
    /// Discrete mechanical phase index (0..=4) for firing tactile spring jolts on transitions.
    pub beat: u8,
}

#[inline]
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn bell(a: f32, b: f32, x: f32) -> f32 {
    if x <= a || x >= b {
        0.0
    } else {
        (((x - a) / (b - a)) * PI).sin()
    }
}

/// Computes smooth, multi-phase weapon & support-hand choreography for any weapon reload.
pub fn reload_pose(weapon: WeaponKind, t: f32) -> ReloadPose {
    let hold = Vec3::from_array(weapon.support_local());
    let mag = Vec3::from_array(weapon.reload_local());
    let default_palm = if weapon.is_handgun() {
        Vec3::new(-1.0, 0.25, 0.0)
    } else {
        Vec3::new(-0.35, 1.0, 0.0)
    };
    if t <= 0.001 || t >= 0.999 {
        return ReloadPose {
            gun_pos: Vec3::ZERO,
            gun_rot: Vec3::ZERO,
            left_hand: hold,
            left_palm: default_palm,
            mag_in_hand: None,
            beat: 0,
        };
    }

    let style = ReloadStyle::of(weapon);
    let pouch = mag + Vec3::new(0.14, -0.34, -0.10);
    let bolt = Vec3::new(0.04, 0.06, 0.02);

    match style {
        ReloadStyle::BoxMag => {
            // Envelope: lift & cant weapon into "workspace" (MW2019 / Tarkov style).
            let work = smoothstep(0.0, 0.16, t) * (1.0 - smoothstep(0.84, 1.0, t));
            let seat_bump = bell(0.62, 0.76, t);
            let rack_pull = bell(0.76, 0.90, t);

            let gun_pos = Vec3::new(0.025 * work, -0.028 * work + 0.016 * seat_bump, -0.022 * work - 0.024 * rack_pull);
            let gun_rot = Vec3::new(
                -0.22 * work - 0.10 * seat_bump + 0.08 * rack_pull,
                0.18 * work,
                0.56 * work - 0.12 * rack_pull,
            );

            let (left_hand, mag_in_hand, beat) = if t < 0.16 {
                let k = smoothstep(0.0, 0.16, t);
                (hold.lerp(mag, k), None, 0)
            } else if t < 0.38 {
                // Pull spent mag straight down out of magwell and drop toward pouch.
                let k = smoothstep(0.16, 0.38, t);
                let out = mag + Vec3::new(0.0, -0.14, 0.0);
                let p = if k < 0.45 { mag.lerp(out, k / 0.45) } else { out.lerp(pouch, (k - 0.45) / 0.55) };
                (p, Some((Vec3::new(0.0, -0.04, 0.01), Vec3::new(0.15 * k, 0.0, 0.0))), 1)
            } else if t < 0.64 {
                // Bring fresh mag up from belt pouch to magwell mouth.
                let k = smoothstep(0.38, 0.64, t);
                let below = mag + Vec3::new(0.0, -0.12, 0.0);
                (pouch.lerp(below, k), Some((Vec3::new(0.0, -0.03, 0.01), Vec3::ZERO)), 2)
            } else if t < 0.76 {
                // Seat fresh mag firmly upward into magwell.
                let k = smoothstep(0.64, 0.76, t);
                let below = mag + Vec3::new(0.0, -0.12, 0.0);
                (below.lerp(mag, k), (k < 0.72).then_some((Vec3::new(0.0, -0.02, 0.0), Vec3::ZERO)), 3)
            } else if t < 0.90 {
                // Rack charging handle / slide back and release.
                let k = bell(0.76, 0.90, t);
                let p = mag.lerp(bolt, smoothstep(0.76, 0.82, t)) + Vec3::new(0.0, 0.0, -0.09 * k);
                (p, None, 4)
            } else {
                let k = smoothstep(0.90, 1.0, t);
                (bolt.lerp(hold, k), None, 4)
            };

            ReloadPose { gun_pos, gun_rot, left_hand, left_palm: default_palm, mag_in_hand, beat }
        }
        ReloadStyle::ShellTube => {
            // Roll shotgun to expose bottom loading gate, push single shell up with tactile bump.
            let cant = smoothstep(0.0, 0.22, t) * (1.0 - smoothstep(0.82, 1.0, t));
            let push = bell(0.45, 0.78, t);
            let gun_pos = Vec3::new(0.03 * cant, -0.022 * cant + 0.018 * push, -0.015 * cant);
            let gun_rot = Vec3::new(-0.34 * cant - 0.08 * push, 0.14 * cant, 0.88 * cant);

            let gate = mag + Vec3::new(0.0, -0.03, 0.04);
            let below = gate + Vec3::new(0.08, -0.22, -0.04);
            let (left_hand, mag_in_hand, beat) = if t < 0.35 {
                let k = smoothstep(0.0, 0.35, t);
                (hold.lerp(below, k), Some((Vec3::new(0.0, -0.02, 0.02), Vec3::new(FRAC_PI_2, 0.0, 0.0))), 1)
            } else if t < 0.75 {
                let k = smoothstep(0.35, 0.75, t);
                (below.lerp(gate, k), (k < 0.78).then_some((Vec3::new(0.0, -0.01, 0.02), Vec3::new(FRAC_PI_2, 0.0, 0.0))), 3)
            } else {
                let k = smoothstep(0.75, 1.0, t);
                (gate.lerp(hold, k), None, 4)
            };

            ReloadPose { gun_pos, gun_rot, left_hand, left_palm: Vec3::new(-0.2, 1.0, 0.15), mag_in_hand, beat }
        }
        ReloadStyle::Revolver => {
            // Tilt left + dump casings, speedloader insert, crisp wrist-flick snap shut.
            let work = smoothstep(0.0, 0.14, t) * (1.0 - smoothstep(0.86, 1.0, t));
            let dump = bell(0.18, 0.36, t);
            let load = bell(0.56, 0.74, t);
            let snap = bell(0.76, 0.90, t);

            let gun_pos = Vec3::new(0.02 * work, -0.018 * work + 0.025 * dump, -0.02 * work);
            let gun_rot = Vec3::new(
                -0.42 * dump + 0.22 * load - 0.10 * work,
                0.15 * work,
                0.78 * work - 0.62 * snap,
            );

            let cyl = mag + Vec3::new(0.04, 0.02, 0.05);
            let (left_hand, mag_in_hand, beat) = if t < 0.36 {
                let k = smoothstep(0.0, 0.36, t);
                (hold.lerp(pouch, k), None, if t > 0.18 { 1 } else { 0 })
            } else if t < 0.68 {
                let k = smoothstep(0.36, 0.68, t);
                (pouch.lerp(cyl, k), Some((Vec3::new(0.0, 0.0, 0.02), Vec3::ZERO)), 3)
            } else if t < 0.84 {
                let k = smoothstep(0.68, 0.84, t);
                (cyl.lerp(cyl + Vec3::new(0.05, -0.06, -0.04), k), None, 4)
            } else {
                let k = smoothstep(0.84, 1.0, t);
                ((cyl + Vec3::new(0.05, -0.06, -0.04)).lerp(hold, k), None, 4)
            };

            ReloadPose { gun_pos, gun_rot, left_hand, left_palm: default_palm, mag_in_hand, beat }
        }
        ReloadStyle::HeavyBox => {
            // Heavy LMG ammo box detach, heave new box up with weighty thud, pull charging handle.
            let work = smoothstep(0.0, 0.18, t) * (1.0 - smoothstep(0.84, 1.0, t));
            let thud = bell(0.60, 0.76, t);
            let charge = bell(0.76, 0.90, t);

            let gun_pos = Vec3::new(0.03 * work, -0.045 * work + 0.024 * thud, -0.03 * work - 0.03 * charge);
            let gun_rot = Vec3::new(-0.18 * work - 0.12 * thud + 0.10 * charge, 0.22 * work, 0.42 * work);

            let (left_hand, mag_in_hand, beat) = if t < 0.18 {
                (hold.lerp(mag, smoothstep(0.0, 0.18, t)), None, 0)
            } else if t < 0.40 {
                let k = smoothstep(0.18, 0.40, t);
                (mag.lerp(pouch, k), Some((Vec3::new(0.0, -0.06, 0.0), Vec3::ZERO)), 1)
            } else if t < 0.72 {
                let k = smoothstep(0.40, 0.72, t);
                (pouch.lerp(mag, k), (k < 0.85).then_some((Vec3::new(0.0, -0.06, 0.0), Vec3::ZERO)), if k > 0.65 { 3 } else { 2 })
            } else if t < 0.88 {
                let k = bell(0.72, 0.88, t);
                (mag.lerp(bolt, smoothstep(0.72, 0.79, t)) + Vec3::new(0.0, 0.0, -0.11 * k), None, 4)
            } else {
                (bolt.lerp(hold, smoothstep(0.88, 1.0, t)), None, 4)
            };

            ReloadPose { gun_pos, gun_rot, left_hand, left_palm: default_palm, mag_in_hand, beat }
        }
        ReloadStyle::TopClip => {
            // Cant right to expose top receiver, thumb clip downward into breech, close bolt.
            let work = smoothstep(0.0, 0.18, t) * (1.0 - smoothstep(0.84, 1.0, t));
            let press = bell(0.56, 0.74, t);
            let close = bell(0.74, 0.88, t);

            let gun_pos = Vec3::new(0.02 * work, -0.032 * work - 0.014 * press, -0.02 * work - 0.018 * close);
            let gun_rot = Vec3::new(-0.24 * work + 0.08 * press, 0.16 * work, -0.46 * work);

            let breech = Vec3::new(0.0, 0.09, 0.08);
            let above = breech + Vec3::new(0.06, 0.14, 0.0);
            let (left_hand, mag_in_hand, beat) = if t < 0.32 {
                (hold.lerp(pouch, smoothstep(0.0, 0.32, t)), None, 1)
            } else if t < 0.56 {
                let k = smoothstep(0.32, 0.56, t);
                (pouch.lerp(above, k), Some((Vec3::new(0.0, -0.02, 0.0), Vec3::ZERO)), 2)
            } else if t < 0.74 {
                let k = smoothstep(0.56, 0.74, t);
                (above.lerp(breech, k), (k < 0.70).then_some((Vec3::new(0.0, -0.02, 0.0), Vec3::ZERO)), 3)
            } else if t < 0.88 {
                let k = bell(0.74, 0.88, t);
                (breech + Vec3::new(-0.04, 0.0, -0.07 * k), None, 4)
            } else {
                (breech.lerp(hold, smoothstep(0.88, 1.0, t)), None, 4)
            };

            ReloadPose { gun_pos, gun_rot, left_hand, left_palm: Vec3::new(0.0, -1.0, 0.2), mag_in_hand, beat }
        }
        ReloadStyle::CanisterTube => {
            // Dip/cant launcher or canister weapon, swap shell/cell/tank, heave back onto shoulder.
            let work = smoothstep(0.0, 0.20, t) * (1.0 - smoothstep(0.82, 1.0, t));
            let seat = bell(0.58, 0.76, t);

            let gun_pos = Vec3::new(0.02 * work, -0.055 * work + 0.022 * seat, -0.04 * work);
            let gun_rot = Vec3::new(-0.32 * work - 0.10 * seat, 0.20 * work, 0.48 * work);

            let (left_hand, mag_in_hand, beat) = if t < 0.36 {
                let k = smoothstep(0.0, 0.36, t);
                (hold.lerp(pouch, k), (k > 0.35).then_some((Vec3::new(0.0, -0.03, 0.0), Vec3::ZERO)), 1)
            } else if t < 0.74 {
                let k = smoothstep(0.36, 0.74, t);
                (pouch.lerp(mag, k), (k < 0.82).then_some((Vec3::new(0.0, -0.03, 0.0), Vec3::ZERO)), if k > 0.60 { 3 } else { 2 })
            } else {
                (mag.lerp(hold, smoothstep(0.74, 1.0, t)), None, 4)
            };

            ReloadPose { gun_pos, gun_rot, left_hand, left_palm: default_palm, mag_in_hand, beat }
        }
    }
}

/// Stateful per-player FPS weapon animation rig driven by spring-damper physics.
#[derive(Clone, Debug)]
pub struct WeaponAnim {
    pub recoil_pos: Spring3,
    pub recoil_rot: Spring3,
    pub sway_pos: Spring3,
    pub sway_rot: Spring3,
    pub jolt_pos: Spring3,
    pub jolt_rot: Spring3,
    pub land: Spring1,
    pub sprint: Spring1,
    /// Remaining weapon draw/equip time in seconds.
    pub draw_timer: f32,
    pub draw_duration: f32,
    /// Post-shot bolt/pump cycle progress (`0` idle, `> 0` counting down).
    pub cycle_timer: f32,
    pub cycle_duration: f32,
    /// Previous frame look angles to compute smooth angular velocity for mouse sway.
    prev_yaw: f32,
    prev_pitch: f32,
    has_prev_look: bool,
    /// Previous reload beat index so phase transitions trigger tactile jolts once.
    last_reload_beat: u8,
    /// Subtle living idle breathing clock.
    pub breath_time: f32,
}

impl Default for WeaponAnim {
    fn default() -> Self {
        Self {
            recoil_pos: Spring3::default(),
            recoil_rot: Spring3::default(),
            sway_pos: Spring3::default(),
            sway_rot: Spring3::default(),
            jolt_pos: Spring3::default(),
            jolt_rot: Spring3::default(),
            land: Spring1::default(),
            sprint: Spring1::default(),
            draw_timer: 0.0,
            draw_duration: 0.36,
            cycle_timer: 0.0,
            cycle_duration: 0.0,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            has_prev_look: false,
            last_reload_beat: 0,
            breath_time: 0.0,
        }
    }
}

impl WeaponAnim {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Triggers a smooth weapon draw/equip raise animation.
    pub fn trigger_draw(&mut self, weapon: WeaponKind) {
        let h = handling(weapon);
        self.draw_duration = h.draw_time;
        self.draw_timer = h.draw_time;
        self.cycle_timer = 0.0;
        self.last_reload_beat = 0;
        self.jolt_rot.impulse(Vec3::new(-1.4, 0.0, -0.8));
    }

    /// Fires a snappy spring-damper recoil impulse tailored to `weapon` and `sights` (0..1).
    pub fn trigger_shot(&mut self, weapon: WeaponKind, sights: f32, jitter: f32) {
        let ads = 1.0 - 0.42 * sights;
        let (back, climb, roll) = if weapon.is_handgun() {
            (0.45, 2.2, 0.7)
        } else if matches!(weapon, WeaponKind::Shotgun | WeaponKind::TrenchGun) {
            (1.15, 3.4, 1.3)
        } else if weapon.is_scoped() || matches!(weapon, WeaponKind::Garand | WeaponKind::Kar98) {
            (0.95, 2.8, 0.9)
        } else if weapon.is_heavy() {
            (0.55, 1.6, 0.85)
        } else if weapon.stats().round.is_some() || weapon.is_melta() {
            (1.30, 3.1, 1.1)
        } else if weapon.stats().is_flame {
            (0.14, 0.35, 0.25)
        } else {
            (0.62, 1.9, 0.75)
        };
        self.recoil_pos.impulse(Vec3::new(jitter * 0.08 * ads, 0.08 * ads, -back * ads));
        self.recoil_rot.impulse(Vec3::new(-climb * ads, jitter * 0.55 * ads, jitter * roll * ads));

        // Pump-action shotguns and bolt-action rifles visibly cycle between shots.
        if matches!(weapon, WeaponKind::Shotgun | WeaponKind::TrenchGun) {
            self.cycle_duration = 0.34;
            self.cycle_timer = 0.34;
        } else if matches!(weapon, WeaponKind::Sniper | WeaponKind::Springfield | WeaponKind::Kar98 | WeaponKind::Kar98Scope) {
            self.cycle_duration = 0.52;
            self.cycle_timer = 0.52;
        }
    }

    /// Triggers a smooth downward dip impulse when landing from a jump or fall.
    pub fn trigger_land(&mut self, impact: f32) {
        self.land.impulse(-impact.clamp(0.4, 2.2) * 1.4);
    }

    /// Steps all procedural springs and phase timers.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f32,
        weapon: WeaponKind,
        look_yaw: f32,
        look_pitch: f32,
        strafe_speed: f32,
        sprinting: bool,
        sights: f32,
        reload_progress: f32,
    ) {
        let h = handling(weapon);
        self.breath_time += dt;

        // 1. Draw / equip timer
        if self.draw_timer > 0.0 {
            let prev = self.draw_timer;
            self.draw_timer = (self.draw_timer - dt).max(0.0);
            if prev > 0.0 && self.draw_timer == 0.0 {
                // Crisp settle bump when the weapon locks into ready position.
                self.jolt_pos.impulse(Vec3::new(0.0, -0.14, 0.06));
                self.jolt_rot.impulse(Vec3::new(0.45, 0.0, 0.0));
            }
        }

        // 2. Post-shot pump / bolt cycle timer
        if self.cycle_timer > 0.0 {
            self.cycle_timer = (self.cycle_timer - dt).max(0.0);
        }

        // 3. Reload beat transition jolts (gives MW2019-style tactile weight to mag out / seat / rack)
        if reload_progress > 0.0 && reload_progress < 1.0 {
            let beat = reload_pose(weapon, reload_progress).beat;
            if beat != self.last_reload_beat {
                match beat {
                    1 => {
                        // Mag release tug
                        self.jolt_pos.impulse(Vec3::new(0.0, -0.16, 0.0));
                        self.jolt_rot.impulse(Vec3::new(0.45, 0.0, 0.35));
                    }
                    3 => {
                        // Magazine / shell / clip seated firmly!
                        self.jolt_pos.impulse(Vec3::new(0.0, 0.32, 0.08));
                        self.jolt_rot.impulse(Vec3::new(-0.95, 0.0, -0.45));
                    }
                    4 => {
                        // Bolt release / slide rack / cylinder snap!
                        self.jolt_pos.impulse(Vec3::new(0.0, -0.08, -0.26));
                        self.jolt_rot.impulse(Vec3::new(0.70, 0.0, -0.65));
                    }
                    _ => {}
                }
                self.last_reload_beat = beat;
            }
        } else {
            self.last_reload_beat = 0;
        }

        // 4. Mouse-look rotational sway & strafe banking targets
        let (dyaw, dpitch) = if self.has_prev_look && dt > 1e-4 {
            let mut dy = look_yaw - self.prev_yaw;
            while dy > PI {
                dy -= 2.0 * PI;
            }
            while dy < -PI {
                dy += 2.0 * PI;
            }
            ((dy / dt).clamp(-9.0, 9.0), ((look_pitch - self.prev_pitch) / dt).clamp(-9.0, 9.0))
        } else {
            (0.0, 0.0)
        };
        self.prev_yaw = look_yaw;
        self.prev_pitch = look_pitch;
        self.has_prev_look = true;

        let hip = 1.0 - 0.80 * sights;
        let sw = h.sway_scale * hip;
        let target_sway_pos = Vec3::new(
            (dyaw * 0.0042 - strafe_speed * 0.0038).clamp(-0.028, 0.028) * sw,
            (-dpitch * 0.0036).clamp(-0.022, 0.022) * sw,
            0.0,
        );
        let target_sway_rot = Vec3::new(
            (-dpitch * 0.018).clamp(-0.11, 0.11) * sw,
            (dyaw * 0.022).clamp(-0.14, 0.14) * sw,
            (-dyaw * 0.016 - strafe_speed * 0.020).clamp(-0.14, 0.14) * sw,
        );

        self.sway_pos.step(target_sway_pos, h.sway_stiff, h.sway_damp, dt);
        self.sway_rot.step(target_sway_rot, h.sway_stiff, h.sway_damp, dt);
        self.recoil_pos.step(Vec3::ZERO, h.recoil_stiff, h.recoil_damp, dt);
        self.recoil_rot.step(Vec3::ZERO, h.recoil_stiff, h.recoil_damp, dt);
        self.jolt_pos.step(Vec3::ZERO, 190.0, 17.5, dt);
        self.jolt_rot.step(Vec3::ZERO, 180.0, 17.0, dt);
        self.land.step(0.0, 130.0, 14.5, dt);

        let sprint_target = if sprinting && sights < 0.15 && reload_progress <= 0.0 { 1.0 } else { 0.0 };
        self.sprint.step(sprint_target, 95.0, 15.5, dt);
    }

    /// Computes the combined FPS weapon viewmodel local transform (`-right, up, forward` eye space).
    #[allow(clippy::too_many_arguments)]
    pub fn viewmodel_matrix(
        &self,
        weapon: WeaponKind,
        base: Vec3,
        walk_phase: f32,
        stride: f32,
        sights: f32,
        reload_progress: f32,
    ) -> Mat4 {
        let hip = 1.0 - 0.86 * sights;

        // 1. Smooth figure-8 Lissajous walk/run bob + subtle living idle breathing.
        let move_k = stride.clamp(0.0, 1.35) * hip;
        let bob_x = walk_phase.sin() * 0.011 * move_k;
        let bob_y = (walk_phase * 2.0).cos() * 0.0085 * move_k - 0.005 * move_k;
        let bob_roll = walk_phase.sin() * 0.022 * move_k;
        let breath_x = (self.breath_time * 1.15).sin() * 0.0018 * (0.25 + 0.75 * hip);
        let breath_y = (self.breath_time * 2.30).cos() * 0.0022 * (0.25 + 0.75 * hip);

        // 2. Smooth tactical sprint carry (cross-body cant for rifles, high-ready for handguns).
        let sp = self.sprint.value.clamp(0.0, 1.2) * (1.0 - sights);
        let (sp_pos, sp_rot) = if weapon.is_handgun() {
            (Vec3::new(0.018, -0.025, -0.02) * sp, Vec3::new(-0.32, 0.12, 0.16) * sp)
        } else {
            (Vec3::new(0.055, -0.042, -0.03) * sp, Vec3::new(0.18, 0.48, 0.34) * sp)
        };

        // 3. Equip / draw raise arc.
        let draw_k = if self.draw_duration > 0.0 {
            let p = (self.draw_timer / self.draw_duration).clamp(0.0, 1.0);
            p * p * (3.0 - 2.0 * p)
        } else {
            0.0
        };
        let draw_pos = Vec3::new(-0.04 * draw_k, -0.22 * draw_k, -0.08 * draw_k);
        let draw_rot = Vec3::new(0.75 * draw_k, -0.18 * draw_k, -0.35 * draw_k);

        // 4. Multi-phase reload choreography.
        let rel = reload_pose(weapon, reload_progress);

        // 5. Post-shot pump / bolt cycle gesture.
        let mut cyc_pos = Vec3::ZERO;
        let mut cyc_rot = Vec3::ZERO;
        if self.cycle_timer > 0.0 && self.cycle_duration > 0.0 && reload_progress <= 0.0 {
            let ct = 1.0 - (self.cycle_timer / self.cycle_duration).clamp(0.0, 1.0);
            let b = bell(0.12, 0.88, ct);
            if matches!(weapon, WeaponKind::Shotgun | WeaponKind::TrenchGun) {
                // Crisp pump-action pull back and snap forward.
                let pull = bell(0.22, 0.72, ct);
                cyc_pos = Vec3::new(0.01 * b, 0.012 * b, -0.038 * pull);
                cyc_rot = Vec3::new(-0.14 * b, 0.06 * b, 0.24 * b);
            } else {
                // Bolt-action cant & pull cycle.
                cyc_pos = Vec3::new(0.016 * b, -0.010 * b, -0.025 * b);
                cyc_rot = Vec3::new(-0.16 * b, 0.12 * b, -0.36 * b);
            }
        }

        let pos = base
            + Vec3::new(bob_x + breath_x, bob_y + breath_y + self.land.value * 0.035, 0.0)
            + self.sway_pos.value
            + self.recoil_pos.value
            + self.jolt_pos.value
            + sp_pos
            + draw_pos
            + rel.gun_pos
            + cyc_pos;

        let rot = Vec3::new(self.land.value * 0.08, 0.0, bob_roll)
            + self.sway_rot.value
            + self.recoil_rot.value
            + self.jolt_rot.value
            + sp_rot
            + draw_rot
            + rel.gun_rot
            + cyc_rot;

        Mat4::from_translation(pos)
            * Mat4::from_quat(Quat::from_rotation_y(rot.y) * Quat::from_rotation_x(rot.x) * Quat::from_rotation_z(rot.z))
    }

    /// Optional support-hand pump offset along weapon-local Z during shotgun cycling.
    pub fn pump_offset(&self, weapon: WeaponKind) -> f32 {
        if self.cycle_timer > 0.0 && self.cycle_duration > 0.0 && matches!(weapon, WeaponKind::Shotgun | WeaponKind::TrenchGun) {
            let ct = 1.0 - (self.cycle_timer / self.cycle_duration).clamp(0.0, 1.0);
            -0.095 * bell(0.20, 0.72, ct)
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_settles_smoothly_without_nan() {
        let mut s = Spring3::default();
        s.impulse(Vec3::new(0.2, 0.5, -1.0));
        for _ in 0..180 {
            s.step(Vec3::ZERO, 200.0, 20.0, 1.0 / 60.0);
            assert!(s.value.is_finite() && s.vel.is_finite());
        }
        assert!(s.value.length() < 1e-3);
    }

    #[test]
    fn every_weapon_has_finite_reload_choreography_and_mag_in_hand() {
        for w in WeaponKind::ALL {
            let mut saw_mag = false;
            let mut max_beat = 0u8;
            for step in 0..=50 {
                let t = step as f32 / 50.0;
                let p = reload_pose(w, t);
                assert!(p.gun_pos.is_finite() && p.gun_rot.is_finite() && p.left_hand.is_finite());
                saw_mag |= p.mag_in_hand.is_some();
                max_beat = max_beat.max(p.beat);
            }
            assert!(saw_mag, "{w:?} should visibly hold its magazine/shell/canister during reload");
            assert!(max_beat >= 3, "{w:?} should progress through multi-phase reload beats");
        }
    }

    #[test]
    fn weapon_anim_draw_shot_and_sway_produce_valid_matrices() {
        let mut anim = WeaponAnim::default();
        anim.trigger_draw(WeaponKind::Shotgun);
        anim.trigger_shot(WeaponKind::Shotgun, 0.0, 0.4);
        anim.trigger_land(1.2);
        for k in 0..60 {
            anim.update(1.0 / 60.0, WeaponKind::Shotgun, k as f32 * 0.02, 0.0, 2.5, false, 0.0, 0.0);
            let m = anim.viewmodel_matrix(WeaponKind::Shotgun, Vec3::new(-0.12, -0.19, 0.34), k as f32 * 0.1, 0.8, 0.0, 0.0);
            assert!(m.is_finite());
        }
        assert_eq!(anim.draw_timer, 0.0);
    }
}
