//! Vehicle rollover physics: center-of-mass stability, tipping from crashes, explosions, steep
//! slopes and sharp turns, settling on side or roof, and righting by people or another vehicle.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{EulerRot, Quat, Vec2, Vec3};

use super::*;
use crate::game::world::World;

const GRAVITY: f32 = 9.81;
/// Minimum roll angle (radians, ~55 deg) considered overturned rather than upright.
pub const OVERTURNED_ROLL: f32 = 0.96;
/// Seconds of sustained lateral overload before a fast turn breaks into a rollover.
const TURN_STRAIN: f32 = 0.22;
/// Seconds for the minimum number of people to heave an overturned vehicle back onto its wheels.
const RIGHT_TIME: f32 = 2.2;

/// Rollover and tumbling state stored inline on `Vehicle` (zero heap, `Copy`).
#[derive(Copy, Clone, Debug, Default)]
pub struct Tip {
    /// Roll angular velocity (rad/s) around local Z (forward).
    pub roll_vel: f32,
    /// Pitch angular velocity (rad/s) around local X (right).
    pub pitch_vel: f32,
    /// Yaw angular velocity (rad/s) around world Y while tumbling.
    pub yaw_vel: f32,
    /// True while tumbling or resting on its side/roof.
    pub over: bool,
    /// Progress (0..1) of soldiers/player heaving the vehicle upright.
    pub righting: f32,
    /// Accumulated seconds of lateral overload during a sharp turn.
    pub strain: f32,
}

/// Lowest world-Y offset of the rotated local bounding box `[-w, w] x [0, h] x [back, front]`.
fn box_min_y(rot: Quat, (w, back, front): (f32, f32, f32), h: f32) -> f32 {
    let up = rot.inverse() * Vec3::Y;
    let x = -w * up.x.abs();
    let y = if up.y >= 0.0 { 0.0 } else { h * up.y };
    let z = if up.z >= 0.0 { back * up.z } else { front * up.z };
    x + y + z
}

/// Wrap angle to `[-PI, PI]`.
fn wrap_pi(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

impl Vehicle {
    /// Height of the center of mass above the ground (meters), by vehicle class.
    pub fn cg_height(&self) -> f32 {
        use VehicleKind::*;
        let h = self.roof();
        let share = match self.kind {
            Tank | MediumTank | Dozer | Earthmover | Apc => 0.34,
            Car | Hatchback | Rover => 0.40,
            Suv | Humvee => 0.44,
            Van | PanelVan | Truck | Bus | SchoolBus => 0.48,
            Motorcycle => 0.50,
            _ => 0.42,
        };
        h * share
    }

    /// Static Stability Factor (`half_width / cg_height`). Lower means easier to tip.
    pub fn stability(&self) -> f32 {
        self.half_width() / self.cg_height().max(0.2)
    }

    /// World-space center of mass.
    pub fn center(&self) -> Vec3 {
        self.pos + self.rotation() * Vec3::new(0.0, self.cg_height(), 0.0)
    }

    /// True when the vehicle is on its side, upside down, or actively tumbling.
    pub fn overturned(&self) -> bool {
        self.tip.over
    }

    /// True when it has settled past ~55 degrees and is resting on its side or roof.
    pub fn on_side_or_roof(&self) -> bool {
        self.tip.over && self.roll.abs() >= OVERTURNED_ROLL
    }

    /// How many people on foot are needed to heave this vehicle upright, or `None` if too heavy
    /// (requires another vehicle to push it back over).
    pub fn right_need(&self) -> Option<usize> {
        let m = self.kilos();
        if m <= 500.0 {
            Some(1)
        } else if m <= 2_500.0 {
            Some(2)
        } else if m <= 4_500.0 {
            Some(3)
        } else if m <= 14_000.0 {
            Some(4)
        } else {
            None
        }
    }

    /// Rotated bounding box in the vehicle's yaw frame: `(center_xz, (half, back, front), height, base_y)`.
    /// When upright, matches the exact unrotated `spec().body` and `pos.y`.
    pub(crate) fn hull_box(&self) -> (Vec2, (f32, f32, f32), f32, f32) {
        let body = self.spec().body;
        let h = self.roof();
        if !self.tip.over && self.roll.abs() < 0.25 && self.pitch.abs() < 0.25 {
            return (self.xz(), body, h, self.pos.y);
        }
        let rot = Quat::from_euler(EulerRot::YXZ, 0.0, self.pitch, self.roll);
        let (w, back, front) = body;
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for x in [-w, w] {
            for y in [0.0, h] {
                for z in [back, front] {
                    let p = rot * Vec3::new(x, y, z);
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
            }
        }
        let mid_x = (lo.x + hi.x) * 0.5;
        let half = ((hi.x - lo.x) * 0.5).max(0.35);
        let ahead = Vec2::new(self.yaw.sin(), self.yaw.cos());
        let left = Vec2::new(ahead.y, -ahead.x);
        let center_xz = self.xz() + left * mid_x;
        (center_xz, (half, lo.z, hi.z), (hi.y - lo.y).max(0.5), self.pos.y + lo.y)
    }

    /// Force-flips the vehicle onto its side (`roof = false`) or roof (`roof = true`), for tests
    /// and the `garage flip` console command.
    pub fn flip(&mut self, roof: bool, world: &World) {
        if !self.kind.rolls() || self.sunk > 0.0 {
            return;
        }
        let angle = if roof { PI } else { FRAC_PI_2 };
        self.roll = angle;
        self.pitch = 0.0;
        self.vel = Vec3::ZERO;
        self.power = 0.0;
        self.order = None;
        self.braking = false;
        self.tip = Tip { over: true, ..Tip::default() };
        let ground = world.road(self.xz(), self.pos);
        let min_y = box_min_y(self.rotation(), self.spec().body, self.roof());
        self.pos.y = ground - min_y;
    }

    /// Begins a rollover with the given roll/pitch/yaw angular velocities and linear impulse.
    pub(crate) fn launch_roll(&mut self, dv: Vec3, roll_vel: f32, pitch_vel: f32, yaw_vel: f32) {
        if !self.kind.rolls() || self.sunk > 0.0 {
            return;
        }
        self.vel += dv;
        self.tip.roll_vel = (self.tip.roll_vel + roll_vel).clamp(-8.0, 8.0);
        self.tip.pitch_vel = (self.tip.pitch_vel + pitch_vel).clamp(-5.0, 5.0);
        self.tip.yaw_vel = (self.tip.yaw_vel + yaw_vel).clamp(-5.0, 5.0);
        self.tip.over = true;
        self.tip.righting = 0.0;
        self.tip.strain = 0.0;
        self.order = None;
        self.power = 0.0;
        self.braking = false;
    }

    /// Checks whether lateral cornering force or a steep side slope tips the vehicle.
    /// `lat_accel` is the actual tire-generated lateral acceleration (m/s^2), already scaled by
    /// surface traction, so tall vehicles roll on high-grip asphalt while sliding on ice/mud.
    /// Returns `true` if rollover just started.
    pub(super) fn check_tip_drive(&mut self, dt: f32, along: f32, lat_accel: f32, turn: f32, slope_roll: f32) -> bool {
        if self.kind == VehicleKind::Motorcycle {
            // Motorcycles lean into turns; only extreme slopes tip them when stopped.
            if slope_roll.abs() > 0.85 && along.abs() < 2.0 {
                self.launch_roll(Vec3::ZERO, slope_roll.signum() * 3.0, 0.0, 0.0);
                return true;
            }
            return false;
        }
        let ssf = self.stability();
        let tip_slope = ssf.atan();
        // Steep side slope tips even when parked or crawling.
        if slope_roll.abs() > tip_slope {
            let excess = (slope_roll.abs() - tip_slope).min(0.8);
            let dir = slope_roll.signum();
            let ahead = Vec2::new(self.yaw.sin(), self.yaw.cos());
            let downhill = Vec2::new(-ahead.y, ahead.x) * dir;
            self.launch_roll(
                Vec3::new(downhill.x * 1.4, 0.4, downhill.y * 1.4),
                dir * (2.6 + excess * 4.0),
                0.0,
                0.0,
            );
            return true;
        }
        // High-speed sharp turn: traction-coupled lateral G-load + side slope.
        let lat_g = lat_accel / GRAVITY;
        let demand = lat_g + slope_roll.sin();
        if along.abs() > 8.5 && demand.abs() > ssf * 0.90 {
            self.tip.strain += dt;
            if self.tip.strain >= TURN_STRAIN {
                let dir = demand.signum();
                let over_ratio = (demand.abs() / ssf).clamp(0.9, 2.2);
                let ahead = Vec2::new(self.yaw.sin(), self.yaw.cos());
                let out_xz = Vec2::new(-ahead.y, ahead.x) * dir;
                self.launch_roll(
                    Vec3::new(out_xz.x * 2.2, 0.85, out_xz.y * 2.2),
                    dir * (2.8 + 1.4 * over_ratio),
                    0.0,
                    turn * 0.4,
                );
                return true;
            }
        } else {
            self.tip.strain = (self.tip.strain - dt * 2.0).max(0.0);
        }
        false
    }

    /// Advances a tumbling or overturned vehicle for `dt` seconds.
    pub(super) fn step_rollover(&mut self, dt: f32, world: &World) {
        if self.founder(dt) {
            return;
        }
        self.power = 0.0;
        self.order = None;
        self.braking = false;

        let cg = self.cg_height();
        let body = self.spec().body;
        let h = self.roof();
        let w = body.0;

        // Integrate center of mass under gravity.
        let rot0 = self.rotation();
        let mut com = self.pos + rot0 * Vec3::new(0.0, cg, 0.0);

        self.vel.y -= GRAVITY * dt;
        com += self.vel * dt;

        self.roll = wrap_pi(self.roll + self.tip.roll_vel * dt);
        self.pitch = (self.pitch + self.tip.pitch_vel * dt).clamp(-1.35, 1.35);
        self.yaw = wrap_pi(self.yaw + self.tip.yaw_vel * dt);

        // Reconstruct bottom-center `pos` from rotated center of mass.
        let rot = self.rotation();
        self.pos = com - rot * Vec3::new(0.0, cg, 0.0);

        // Keep out of walls / buildings while sliding or tumbling.
        let limit = world.arena_half_size - w - 1.0;
        self.pos.x = self.pos.x.clamp(-limit, limit);
        self.pos.z = self.pos.z.clamp(-limit, limit);
        let at = self.xz();
        let held = world.hold(at, w * 0.95, self.pos);
        if held.distance_squared(at) > 1e-6 {
            let push = held - at;
            let n = push.normalize();
            self.pos.x = held.x;
            self.pos.z = held.y;
            let vn = self.vel.x * n.x + self.vel.z * n.y;
            if vn < 0.0 {
                self.vel.x -= 1.25 * vn * n.x;
                self.vel.z -= 1.25 * vn * n.y;
                self.tip.yaw_vel += (vn * 0.15).clamp(-1.5, 1.5);
            }
        }

        // Ground contact using the exact lowest corner of the rotated box.
        let ground = world.road(self.xz(), self.pos);
        let min_y = box_min_y(rot, body, h);
        let bottom = self.pos.y + min_y;
        if bottom <= ground + 0.015 {
            self.pos.y = ground - min_y;
            if self.vel.y < -2.4 {
                self.vel.y = -self.vel.y * 0.20;
                // Hard roof/side slam breaks glass and lightly dents the hull.
                if self.saloon() {
                    self.faults.glass = 63;
                }
            } else if self.vel.y < 0.0 {
                self.vel.y = 0.0;
            }
            if self.vel.y > 0.15 {
                // Still lifting off the ground from an impulse: do not damp or clamp it back down.
                return;
            }

            // Sliding friction on the ground.
            let drag = (-3.4 * dt).exp();
            self.vel.x *= drag;
            self.vel.z *= drag;
            self.tip.yaw_vel *= (-4.2 * dt).exp();
            self.tip.pitch_vel *= (-4.5 * dt).exp();
            self.pitch *= (-5.0 * dt).exp();

            // Gravity settling torque toward upright (0), side (+/- PI/2), or roof (+/- PI).
            let a = self.roll.abs();
            let s = if self.roll == 0.0 { 1.0 } else { self.roll.signum() };
            let edge_low = (w / cg.max(0.2)).atan();
            let edge_high = PI - (w / (h - cg).max(0.2)).atan();
            let target = if a < edge_low {
                0.0
            } else if a < edge_high {
                s * FRAC_PI_2
            } else {
                s * PI
            };
            let diff = wrap_pi(target - self.roll);
            self.tip.roll_vel += diff * 14.0 * dt;
            self.tip.roll_vel *= (-4.2 * dt).exp();

            // Settle cleanly onto wheels if back upright.
            if self.roll.abs() < 0.28 && self.tip.roll_vel.abs() < 0.7 && self.vel.y.abs() < 0.4 {
                self.roll = 0.0;
                self.pitch = 0.0;
                self.pos.y = ground;
                self.tip = Tip::default();
                return;
            }

            // Snap to quiet rest on side or roof when nearly still.
            if diff.abs() < 0.04 && self.tip.roll_vel.abs() < 0.12 && self.vel.length_squared() < 0.04 {
                self.roll = target;
                self.tip.roll_vel = 0.0;
                self.tip.pitch_vel = 0.0;
                self.tip.yaw_vel = 0.0;
                self.vel = Vec3::ZERO;
                let rest_min_y = box_min_y(self.rotation(), body, h);
                self.pos.y = ground - rest_min_y;
            }
        }
    }

    /// Blast impulse from an explosion at `at` with `radius` and `damage`.
    /// Heavy tanks barely budge; light cars, SUVs, vans and motorcycles can flip onto their side or roof.
    pub(crate) fn blast_impulse(&mut self, at: Vec3, radius: f32, damage: f32) {
        if !self.kind.rolls() || self.sunk > 0.0 || radius <= 0.0 || damage <= 0.0 {
            return;
        }
        let center = self.center();
        let diff = center - at;
        let dist = diff.length();
        let p = self.rotation().inverse() * (at - self.pos);
        let (w, b, f) = self.spec().body;
        let closest = p.clamp(Vec3::new(-w, 0.0, b), Vec3::new(w, self.roof(), f));
        let gap = p.distance(closest);
        if gap >= radius {
            return;
        }
        let strength = damage * (1.0 - gap / radius).max(0.0);
        if strength < 25.0 {
            return;
        }

        // Linear delta-v inversely proportional to mass.
        let mass = self.kilos().max(200.0);
        let away = if dist > 0.1 { diff / dist } else { Vec3::new(1.0, 0.4, 0.0).normalize() };
        let dv_mag = (strength * 72.0 / mass).min(11.0);
        if dv_mag < 1.2 {
            return;
        }

        // Lateral component drives roll; longitudinal component drives pitch.
        let ahead = Vec2::new(self.yaw.sin(), self.yaw.cos());
        let left = Vec2::new(ahead.y, -ahead.x);
        let away_xz = Vec2::new(away.x, away.z);
        let mut lat = away_xz.dot(left);
        // A blast almost directly underneath still tips sideways rather than bouncing straight up.
        if lat.abs() < 0.25 {
            lat = 0.45f32.copysign(if p.x >= 0.0 { -1.0 } else { 1.0 });
        }
        let lon = away_xz.dot(ahead);

        // Positive `lat` pushes toward +X (left), rolling around +Z in the negative direction.
        let ssf = self.stability().max(0.4);
        let roll_vel = (-lat * dv_mag * 0.62 / (self.half_width() * ssf.sqrt())).clamp(-4.8, 4.8);
        let pitch_vel = (lon * dv_mag * 0.22 / self.half_width()).clamp(-2.0, 2.0);
        let up_v = (dv_mag * 0.30).min(3.4);

        // Only break into rollover if the blast can actually lift the vehicle over its stability factor.
        if self.tip.over || roll_vel.abs() > 2.0 * ssf.sqrt() {
            self.launch_roll(
                Vec3::new(away.x * dv_mag * 0.70, up_v, away.z * dv_mag * 0.70),
                roll_vel,
                pitch_vel,
                (lat * lon * dv_mag * 0.18).clamp(-1.8, 1.8),
            );
        }
    }

    /// Heaves an overturned vehicle back onto its wheels when `helpers` people push for `dt` seconds.
    /// Returns `true` on the frame it tips back upright.
    pub fn heave(&mut self, helpers: usize, dt: f32) -> bool {
        if !self.on_side_or_roof() || self.on_fire() || self.sunk > 0.0 || self.speed() > 0.8 {
            self.tip.righting = 0.0;
            return false;
        }
        let Some(need) = self.right_need() else {
            self.tip.righting = 0.0;
            return false;
        };
        if helpers < need {
            self.tip.righting = (self.tip.righting - dt * 0.8).max(0.0);
            return false;
        }
        let rate = (helpers as f32 / need as f32).min(2.5) / RIGHT_TIME;
        self.tip.righting = (self.tip.righting + dt * rate).min(1.0);
        if self.tip.righting >= 1.0 {
            let dir = if self.roll == 0.0 { 1.0 } else { -self.roll.signum() };
            // Controlled roll back onto the wheels without overshooting to the other side.
            self.roll = -dir * 0.40;
            self.tip.roll_vel = dir * 1.6;
            self.tip.pitch_vel = 0.0;
            self.tip.yaw_vel = 0.0;
            self.tip.righting = 0.0;
            self.vel = Vec3::new(0.0, 0.35, 0.0);
            return true;
        }
        false
    }

    /// Mass-based impulse between two wheeled/tracked vehicles `a` and `b`.
    /// Handles momentum exchange, rollover from heavy/side impacts, and righting an overturned
    /// vehicle by pushing it with another vehicle.
    pub(super) fn collide_pair(a: &mut Vehicle, b: &mut Vehicle) {
        let (ac, (ah, ab, af), _, _) = a.hull_box();
        let (bc, (bh, bb, bf), _, _) = b.hull_box();
        let max_r = af.max(-ab) + bf.max(-bb) + ah + bh;
        if ac.distance_squared(bc) > max_r * max_r || (a.pos.y - b.pos.y).abs() > 3.5 {
            return;
        }

        // Probe 3 points along `a` against `b`, and 3 along `b` against `a`, to find deepest overlap.
        let ahead_a = Vec2::new(a.yaw.sin(), a.yaw.cos());
        let ahead_b = Vec2::new(b.yaw.sin(), b.yaw.cos());
        let mut best_push = Vec2::ZERO;
        let mut best_depth = 0.0_f32;
        for reach in [af - ah, 0.0, ab + ah] {
            let p = ac + ahead_a * reach;
            if let Some(q) = b.hull(p, ah) {
                let d = q - p;
                let len = d.length();
                if len > best_depth {
                    best_depth = len;
                    best_push = d;
                }
            }
        }
        for reach in [bf - bh, 0.0, bb + bh] {
            let p = bc + ahead_b * reach;
            if let Some(q) = a.hull(p, bh) {
                let d = p - q; // push on `a`
                let len = d.length();
                if len > best_depth {
                    best_depth = len;
                    best_push = d;
                }
            }
        }
        if best_depth < 1e-4 {
            return;
        }

        let n = best_push / best_depth; // points from `b` toward `a`
        let ma = a.kilos().max(200.0);
        let mb = b.kilos().max(200.0);
        let inv_a = 1.0 / ma;
        let inv_b = 1.0 / mb;
        let inv_sum = inv_a + inv_b;

        // Positional separation weighted by inverse mass (heavy barely moves, light yields).
        let sep = best_push * 1.02;
        let shift_a = sep * (inv_a / inv_sum);
        let shift_b = -sep * (inv_b / inv_sum);
        a.pos.x += shift_a.x;
        a.pos.z += shift_a.y;
        b.pos.x += shift_b.x;
        b.pos.z += shift_b.y;

        // Relative velocity along contact normal.
        let va = Vec2::new(a.vel.x, a.vel.z);
        let vb = Vec2::new(b.vel.x, b.vel.z);
        let closing = -(va - vb).dot(n);
        if closing <= 0.05 {
            return;
        }

        // Momentum-conserving impulse with restitution.
        const RESTITUTION: f32 = 0.22;
        let j = (1.0 + RESTITUTION) * closing / inv_sum;
        let dv_a = n * (j * inv_a);
        let dv_b = -n * (j * inv_b);

        // Apply velocity change and check rollover or righting for each side.
        apply_crash_impulse(a, dv_a, mb, closing);
        apply_crash_impulse(b, dv_b, ma, closing);
    }
}

fn apply_crash_impulse(v: &mut Vehicle, dv: Vec2, other_mass: f32, closing: f32) {
    let ahead = Vec2::new(v.yaw.sin(), v.yaw.cos());
    let left = Vec2::new(ahead.y, -ahead.x);
    let dv_mag = dv.length();

    // Case 1: Vehicle is already overturned — another vehicle pushing it can right it!
    if v.on_side_or_roof() {
        let momentum_ok = other_mass * closing >= v.kilos() * 1.8;
        if momentum_ok {
            let on_roof = v.roll.abs() > 2.25;
            let dir = if v.roll.abs() > 2.65 {
                // Upside down: roll in the direction of the push.
                let side = dv.dot(left);
                if side.abs() > 0.1 { -side.signum() } else { 1.0 }
            } else {
                -v.roll.signum()
            };
            let kick = if on_roof {
                (4.0 + (closing * 0.18).min(1.4)) * dir
            } else {
                (2.4 + (closing * 0.15).min(1.2)) * dir
            };
            v.tip.roll_vel = kick;
            v.vel.x += dv.x * 0.55;
            v.vel.z += dv.y * 0.55;
            v.vel.y = v.vel.y.max(if on_roof { 1.6 } else { 1.0 });
            v.tip.righting = 0.0;
        } else {
            v.vel.x += dv.x * 0.5;
            v.vel.z += dv.y * 0.5;
        }
        return;
    }

    // Case 2: Upright vehicle hit hard from the side or by a much heavier vehicle -> rollover!
    let lat_dv = dv.dot(left);
    let ssf = v.stability().max(0.4);
    // Lateral speed change needed to tip scales with stability and track width.
    let tip_dv = 4.6 * ssf;
    if lat_dv.abs() > tip_dv {
        let roll_vel = (-lat_dv * 0.50 / v.half_width()).clamp(-5.0, 5.0);
        let up_v = (lat_dv.abs() * 0.20).min(3.2);
        v.launch_roll(
            Vec3::new(dv.x, up_v, dv.y),
            roll_vel,
            0.0,
            (dv.dot(ahead) * 0.12).clamp(-2.0, 2.0),
        );
    } else if v.tip.over {
        v.vel.x += dv.x;
        v.vel.z += dv.y;
    } else {
        // Stay upright: apply longitudinal change and small yaw kick.
        let along = Vec2::new(v.vel.x, v.vel.z).dot(ahead) + dv.dot(ahead);
        v.vel = Vec3::new(ahead.x, 0.0, ahead.y) * along;
        v.yaw += (lat_dv * 0.025).clamp(-0.18, 0.18);
    }

    // High-energy impacts damage the hull (light bumps do not).
    if dv_mag > 7.5 && v.hp > 0.0 {
        let loss = ((dv_mag - 7.5) * 8.0 * v.kind.armor()).min(v.max_hp * 0.45);
        v.hurt_hull(loss, dv.dot(ahead) < -6.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::{MapId, MeshId};
    use crate::game::models::{set_ground_profile, GroundProfile};

    const DT: f32 = 1.0 / 60.0;

    fn flat_lab() -> World {
        set_ground_profile(GroundProfile::Lab);
        let mut world = World::generate(MapId::PhysicsLab);
        world.props.clear();
        world.index_colliders();
        world
    }

    fn settle(cars: &mut Vehicles, world: &World, seconds: f32) {
        let (mut squad, mut fx) = (AllyManager::new(), Effects::new());
        for _ in 0..(seconds / DT) as usize {
            cars.update(DT, Controls::default(), world, &mut squad, &mut fx);
        }
    }

    #[test]
    fn heavy_crash_flips_light_car_and_conserves_momentum() {
        let world = flat_lab();
        let mut cars = Vehicles::default();
        // Stationary saloon facing +Z at origin; battle tank coming from -X at 14 m/s (T-bone).
        cars.leave(MeshId::Saloon, Vec2::ZERO, 0.0);
        cars.leave(MeshId::Tank, Vec2::new(-5.0, 0.0), FRAC_PI_2);
        cars.list[1].vel = Vec3::new(14.0, 0.0, 0.0);
        let tank_before = cars.list[1].speed();
        let (mut squad, mut fx) = (AllyManager::new(), Effects::new());
        for _ in 0..240 {
            // Keep the tank rolling forward until impact.
            let c = Controls { forward: 1.0, ..Default::default() };
            cars.driving = Some(1);
            cars.update(DT, c, &world, &mut squad, &mut fx);
            if cars.list[0].overturned() {
                cars.driving = None;
                break;
            }
        }
        assert!(cars.list[0].overturned(), "T-bone by a tank must flip the saloon");
        assert!(cars.list[1].speed() > tank_before * 0.7, "heavy tank barely slows down");
        assert!(!cars.list[1].overturned(), "tank stays upright");
        settle(&mut cars, &world, 4.0);
        assert!(cars.list[0].on_side_or_roof(), "saloon settles on side or roof: roll={}", cars.list[0].roll);
        // Resting bottom must touch the ground (not sunk underground).
        let (_, _, _, base_y) = cars.list[0].hull_box();
        let ground = world.road(cars.list[0].xz(), cars.list[0].pos);
        assert!((base_y - ground).abs() < 0.08, "base_y={base_y} ground={ground}");
    }

    #[test]
    fn blast_flips_car_but_not_tank() {
        let world = flat_lab();
        let mut cars = Vehicles::default();
        cars.leave(MeshId::Saloon, Vec2::new(0.0, 0.0), 0.0);
        cars.leave(MeshId::Tank, Vec2::new(20.0, 0.0), 0.0);
        // Strong explosion beside each vehicle.
        let car_at = cars.list[0].pos + Vec3::new(1.8, 0.4, 0.0);
        let tank_at = cars.list[1].pos + Vec3::new(2.2, 0.4, 0.0);
        cars.blast(car_at, 7.0, 260.0);
        cars.blast(tank_at, 7.0, 260.0);
        assert!(cars.list[0].overturned(), "strong blast flips a saloon");
        assert!(!cars.list[1].overturned(), "same blast does not flip a 60t tank");
        settle(&mut cars, &world, 4.0);
        assert!(cars.list[0].on_side_or_roof(), "roll={}", cars.list[0].roll);
    }

    #[test]
    fn steep_slope_tips_tall_van_before_low_tank() {
        let mut van = Vehicle::new(VehicleKind::Van, Vec2::ZERO, 0.0);
        let mut tank = Vehicle::new(VehicleKind::Tank, Vec2::ZERO, 0.0);
        // 50-degree side slope: beyond a tall ambulance's stability angle, within a tank's.
        let slope = 50.0_f32.to_radians();
        assert!(van.check_tip_drive(DT, 0.0, 0.0, 0.0, slope), "tall van must tip on a 50 deg slope");
        assert!(!tank.check_tip_drive(DT, 0.0, 0.0, 0.0, slope), "low wide tank holds a 50 deg slope");
        assert!(van.overturned() && !tank.overturned());
    }

    #[test]
    fn ice_slides_instead_of_rolling_while_asphalt_rolls() {
        // On high-grip asphalt (PhysicsLab), a tall ambulance at 25 m/s in a sharp turn rolls.
        let dry_world = flat_lab();
        let mut dry_van = Vehicle::new(VehicleKind::Van, Vec2::ZERO, 0.0);
        dry_van.look = (MeshId::Ambulance, 1.0, [1.0; 4]);
        dry_van.vel = Vec3::new(0.0, 0.0, 25.0);

        // On low-grip ice (Antarctica frozen lake at origin), lateral grip is capped by ice traction,
        // so the same tall ambulance slides sideways instead of flipping.
        set_ground_profile(GroundProfile::Antarctica);
        let ice_world = World::generate(MapId::Antarctica);
        let mut ice_van = Vehicle::new(VehicleKind::Van, Vec2::ZERO, 0.0);
        ice_van.look = (MeshId::Ambulance, 1.0, [1.0; 4]);
        ice_van.vel = Vec3::new(0.0, 0.0, 25.0);

        let hard_turn = Controls { forward: 1.0, turn: 1.0, ..Default::default() };
        for _ in 0..120 {
            dry_van.roll_on(DT, Some(hard_turn), &dry_world);
            ice_van.roll_on(DT, Some(hard_turn), &ice_world);
        }
        assert!(dry_van.overturned(), "ambulance on high-grip asphalt must roll in a sharp 25 m/s turn");
        assert!(!ice_van.overturned(), "ambulance on low-grip ice must slide instead of rolling");
    }

    #[test]
    fn fast_sharp_turn_tips_tall_van_but_not_tank() {
        let world = flat_lab();
        let mut van = Vehicle::new(VehicleKind::Van, Vec2::ZERO, 0.0);
        van.look = (MeshId::Ambulance, 1.0, [1.0; 4]);
        van.vel = Vec3::new(0.0, 0.0, 25.0);
        let mut tank = Vehicle::new(VehicleKind::Tank, Vec2::ZERO, 0.0);
        tank.look = (MeshId::Tank, 1.0, [1.0; 4]);
        tank.vel = Vec3::new(0.0, 0.0, 17.0);
        let hard_turn = Controls { forward: 1.0, turn: 1.0, ..Default::default() };
        for _ in 0..120 {
            van.roll_on(DT, Some(hard_turn), &world);
            tank.roll_on(DT, Some(hard_turn), &world);
        }
        assert!(van.overturned(), "ambulance at high speed in full turn must roll");
        assert!(!tank.overturned(), "tank stays upright in full turn");
    }

    #[test]
    fn overturned_car_provides_cover_and_cannot_be_boarded() {
        let mut world = flat_lab();
        let mut cars = Vehicles::default();
        cars.leave(MeshId::Saloon, Vec2::ZERO, 0.0);
        cars.list[0].flip(false, &world);
        assert!(cars.list[0].on_side_or_roof());
        assert!(cars.wheels_near(Vec3::new(2.0, 0.0, 0.0)).is_none(), "cannot drive an overturned car");
        assert_eq!(cars.overturned_near(Vec3::new(2.0, 0.0, 0.0)), Some(0));

        world.clear_hulls();
        cars.list_hulls(&mut world);
        let mut shield_height = 0.0_f32;
        world.shields(Vec2::ZERO, 6.0, |b| shield_height = shield_height.max(b.max.y - b.min.y));
        assert!(shield_height > 1.8, "car on its side gives tall cover: {shield_height}");

        // Overturned car can still burn and explode with fuel.
        cars.list[0].fuel = 0.5;
        cars.list[0].ignite();
        let mut blew = false;
        for _ in 0..900 {
            if cars.list[0].burn(DT) == Flare::Blast {
                blew = true;
                break;
            }
        }
        assert!(blew, "overturned car with fuel must still explode when burning");
    }

    #[test]
    fn righted_by_squad_and_by_another_vehicle() {
        let world = flat_lab();
        // 1. Righting by people: 1 person is not enough for a car; 2 people right it.
        let mut cars = Vehicles::default();
        cars.leave(MeshId::Saloon, Vec2::ZERO, 0.0);
        cars.list[0].flip(false, &world);
        for _ in 0..180 {
            assert!(!cars.list[0].heave(1, DT));
        }
        assert!(cars.list[0].on_side_or_roof(), "one person cannot right a saloon alone");
        let mut tipped_back = false;
        for _ in 0..240 {
            if cars.list[0].heave(2, DT) {
                tipped_back = true;
                break;
            }
        }
        assert!(tipped_back, "two people must right a saloon");
        settle(&mut cars, &world, 2.5);
        assert!(!cars.list[0].overturned() && cars.list[0].roll.abs() < 0.1, "saloon lands back on its wheels: roll={}", cars.list[0].roll);

        // 2. Righting by another vehicle pushing it.
        let mut cars = Vehicles::default();
        cars.leave(MeshId::Saloon, Vec2::ZERO, 0.0);
        cars.list[0].flip(false, &world);
        cars.leave(MeshId::Humvee, Vec2::new(-5.0, 0.0), FRAC_PI_2);
        cars.list[1].vel = Vec3::new(6.0, 0.0, 0.0);
        let (mut squad, mut fx) = (AllyManager::new(), Effects::new());
        cars.driving = Some(1);
        for _ in 0..120 {
            cars.update(DT, Controls { forward: 0.7, ..Default::default() }, &world, &mut squad, &mut fx);
            if cars.list[0].tip.roll_vel.abs() > 1.0 {
                cars.driving = None;
                break;
            }
        }
        settle(&mut cars, &world, 4.0);
        assert!(!cars.list[0].overturned(), "pushed by a Humvee, the saloon rolls back upright: roll={}", cars.list[0].roll);
    }
}
