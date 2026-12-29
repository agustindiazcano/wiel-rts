//! Opening of CHIMERA: the ship of the colonists and the dropship of the marines come down on the
//! colony. Both stay there for the whole game.

use glam::{Mat4, Quat, Vec2, Vec3};
use std::f32::consts::PI;

use wiel_engine::camera::TacticalCamera;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::cinematic::{draw_dropship, CinematicEvent};
use crate::game::effects::Effects;
use crate::game::ids::MeshId;
use crate::game::models::chimera::{CAMP, DROPSHIP, HEART, LANDER};
use crate::game::models::machines::{ENGINES, HOLD_Y, HOLD_Z};
use crate::game::models::terrain_height;
use crate::game::ordnance::Ordnance;
use crate::game::track::{motion, Knot};

/// Seconds: the dropship and the big ship touch down, the ramp of each one is on the ground.
const T_DROP: f32 = 9.0;
pub const T_LAND: f32 = 11.0;
const T_RAMP: f32 = 13.6;
/// The marines are out, and the end.
const T_MARINES: f32 = 11.8;
const T_END: f32 = 26.0;
/// Angle of the ramp of the big ship, shut and on the ground.
const SHUT: f32 = -1.42;
const DOWN: f32 = 0.292;
/// Where the marines step on the ground.
pub const FOOT: Vec2 = Vec2::new(DROPSHIP.x, DROPSHIP.y + 8.8);

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn ground(p: Vec2) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y), p.y)
}

#[derive(Default)]
pub struct Landing {
    pub active: bool,
    t: f32,
    deployed: bool,
    puff: f32,
}

impl Landing {
    pub fn start(&mut self) {
        *self = Self { active: true, ..Self::default() };
    }

    pub fn settle(&mut self) {
        *self = Self::default();
    }

    /// The big ship is on the ground, still shut.
    pub fn landed(&self) -> bool {
        !self.active || self.t >= T_LAND
    }

    pub fn marines_visible(&self) -> bool {
        !self.active || self.t >= T_MARINES
    }

    /// The big engines and their power.
    pub fn engine(&self) -> Option<(Vec3, f32)> {
        self.active.then(|| (self.ship().0, Self::fade(self.t, T_LAND)))
    }

    fn fade(t: f32, landed: f32) -> f32 {
        (1.0 - (t - landed) / 1.8).clamp(0.0, 1.0)
    }

    /// Position and pitch of the big ship.
    fn ship(&self) -> (Vec3, f32) {
        let pad = ground(LANDER);
        if self.landed() {
            return (pad, 0.0);
        }
        let knot = |t: f32, x: f32, y: f32, z: f32| Knot { t, p: pad + Vec3::new(x, y, z), stop: t == T_LAND };
        let path = [knot(0.0, 40.0, 96.0, -230.0), knot(5.0, 12.0, 56.0, -70.0), knot(7.8, 0.0, 27.0, -10.0), knot(T_LAND, 0.0, 0.0, 0.0)];
        (motion(&path, self.t).pos, -0.09 * smooth((self.t - 2.0) / 3.0) * smooth((9.5 - self.t) / 2.5))
    }

    /// Position, attitude and power of the dropship. Its ramp looks to the colony.
    fn dropship(&self) -> (Vec3, Quat, f32) {
        let pad = ground(DROPSHIP);
        if !self.active || self.t >= T_DROP + 1.6 {
            return (pad, Quat::from_rotation_y(PI), 0.0);
        }
        let knot = |t: f32, x: f32, y: f32, z: f32| Knot { t, p: pad + Vec3::new(x, y, z), stop: t == T_DROP };
        // It passes over the lake and the pit, and turns to land.
        let path = [knot(0.0, 120.0, 44.0, 150.0), knot(3.2, 46.0, 34.0, 84.0), knot(6.2, 6.0, 20.0, 22.0), knot(T_DROP, 0.0, 0.0, 0.0)];
        let step = motion(&path, self.t.min(T_DROP));
        // Nose along its way, and the ramp to the colony at the end: its front is +Z
        let along = step.vel.x.atan2(step.vel.z);
        let turn = (PI - along + PI).rem_euclid(2.0 * PI) - PI;
        let k = smooth((self.t - 4.6) / 3.4);
        let rot = Quat::from_rotation_y(along + turn * k) * Quat::from_rotation_x(0.10 * (1.0 - k)) * Quat::from_rotation_z(-0.22 * smooth(self.t / 4.0) * (1.0 - k));
        (step.pos, rot, Self::fade(self.t, T_DROP))
    }

    pub fn update(&mut self, dt: f32, skip: bool, camera: &mut TacticalCamera, effects: &mut Effects, ordnance: &mut Ordnance) -> CinematicEvent {
        if !self.active {
            return CinematicEvent::None;
        }
        let before = self.t;
        self.t = if skip { T_END } else { self.t + dt };
        let t = self.t;
        let (ship, _) = self.ship();
        let (small, _, small_power) = self.dropship();
        self.puff -= dt;
        if self.puff <= 0.0 && !skip {
            self.puff = 0.045;
            // Dust runs away from the engines over the ground.
            let mut blow = |at: Vec3, power: f32, reach: f32| {
                let floor = terrain_height(at.x, at.z);
                if at.y - floor < 26.0 && power > 0.1 {
                    let out = Vec2::from_angle(t * 31.0);
                    let p = Vec2::new(at.x, at.z) + out * reach;
                    effects.spawn_dash_dust(p, out);
                    ordnance.smoke(Vec3::new(p.x, floor + 0.6, p.y), Vec3::new(out.x * 9.0, 0.7, out.y * 9.0), 2.2, 2.0, 0.38);
                }
            };
            for e in ENGINES {
                blow(ship + e, Self::fade(t, T_LAND), 4.0);
            }
            blow(small, small_power, 5.0);
        }
        for (beat, force) in [(T_DROP, 0.3), (T_LAND, 0.8), (T_RAMP, 0.25)] {
            if before < beat && t >= beat && !skip {
                camera.add_shake(force, 0.5);
            }
        }
        camera.cinematic = Some(self.shot(ship, small));
        if !self.deployed && t >= T_MARINES {
            self.deployed = true;
            return CinematicEvent::Deploy;
        }
        if t >= T_END {
            self.active = false;
            camera.cinematic = None;
            return CinematicEvent::Finished;
        }
        CinematicEvent::None
    }

    fn shot(&self, ship: Vec3, small: Vec3) -> (Vec3, Vec3) {
        let t = self.t;
        let (pad, marines) = (ground(LANDER), ground(DROPSHIP));
        if t < 4.4 {
            // Behind the dropship, over the lake
            let k = smooth(t / 4.4);
            (small + Vec3::new(17.0 - 7.0 * k, 7.0 - 1.0 * k, 21.0 - 4.0 * k), small + Vec3::new(-10.0, -3.0, -16.0))
        } else if t < 8.0 {
            // From the colony: both come down
            let k = smooth((t - 4.4) / 3.6);
            (ground(CAMP) + Vec3::new(-7.0 + 3.0 * k, 3.2, 1.0), ship.lerp(small, 0.35) + Vec3::Y * 4.0)
        } else if t < 13.0 {
            let k = smooth((t - 8.0) / 5.0);
            (pad + Vec3::new(-15.0 + 2.0 * k, 5.0 - 1.5 * k, 46.0 - 3.0 * k), ship.lerp(pad, k) + Vec3::new(2.0, 7.0 - 3.0 * k, 4.0 + 8.0 * k))
        } else if t < 19.0 {
            // The colonists on the ramp
            let k = smooth((t - 13.0) / 6.0);
            (pad + Vec3::new(-7.0 - 2.0 * k, 2.3 + 0.6 * k, 33.0 + 5.0 * k), pad + Vec3::new(0.0, 3.4 - 1.6 * k, 17.0 + 9.0 * k))
        } else {
            // The marines, and past the colony the pit
            let k = smooth((t - 19.0) / 7.0);
            (marines + Vec3::new(-7.0 + 5.0 * k, 4.0 + 8.0 * k, -3.0 - 3.0 * k), marines.lerp(ground(HEART), 0.35 + 0.2 * k) + Vec3::Y * (1.0 - 1.0 * k))
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let (pos, pitch) = self.ship();
        let model = Mat4::from_rotation_translation(Quat::from_rotation_x(pitch), pos);
        let open = if self.active { smooth((self.t - T_LAND - 0.6) / (T_RAMP - T_LAND - 0.6)) } else { 1.0 };
        let ramp = model * Mat4::from_translation(Vec3::new(0.0, HOLD_Y, HOLD_Z)) * Mat4::from_rotation_x(SHUT + (DOWN - SHUT) * open);
        for (mesh, m, middle, radius) in [(MeshId::Lander, model, pos + Vec3::Y * 8.0, 32.0), (MeshId::LanderRamp, ramp, ramp.transform_point3(Vec3::Z * 4.8), 8.5)] {
            let instance = InstanceRaw::new(m, [1.0; 4]);
            if self.active {
                renderer.submit(mesh, instance, middle, radius);
            } else {
                renderer.submit_static(mesh, instance, middle, radius);
            }
        }
        // Light of the hold
        renderer.push_point_light(model.transform_point3(Vec3::new(0.0, 7.5, 8.0)), 17.0, [1.0, 0.80, 0.55], 2.4 * open);
        let power = Self::fade(self.t, T_LAND);
        if self.active && power > 0.05 {
            for e in ENGINES {
                let at = model.transform_point3(e - Vec3::Y * 1.2);
                let m = Mat4::from_scale_rotation_translation(Vec3::new(2.0, 0.8 + power, 2.0), Quat::IDENTITY, at);
                renderer.submit(MeshId::Particle, InstanceRaw::new(m, [0.55, 0.78, 1.0, 1.0 + 2.6 * power]), at, 3.0);
            }
            renderer.push_point_light(pos + Vec3::Y, 40.0, [0.6, 0.8, 1.0], 3.0 * power);
        }
        let (at, rot, power) = self.dropship();
        let ramp = if self.active { smooth((self.t - T_DROP - 0.6) / 1.6) } else { 1.0 };
        draw_dropship(renderer, at, rot, power, ramp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn the_ships_fly_without_jumps_over_the_ground_to_their_pads() {
        set_ground_profile(GroundProfile::Chimera);
        let mut l = Landing::default();
        l.start();
        let mut last: Option<(Vec3, Vec3, Quat)> = None;
        while l.t < T_END {
            let (big, _) = l.ship();
            let (small, rot, _) = l.dropship();
            for p in [big, small] {
                assert!(p.y >= terrain_height(p.x, p.z) - 0.05, "{p} is under the ground at {}", l.t);
            }
            if let Some((b, s, r)) = last {
                assert!(b.distance(big) < 1.4 && s.distance(small) < 1.6, "jump at {}", l.t);
                assert!(r.angle_between(rot) < 0.06, "spins at {}", l.t);
            }
            last = Some((big, small, rot));
            l.t += 1.0 / 60.0;
        }
        let (big, small, _) = last.expect("it flew");
        assert!(big.distance(ground(LANDER)) < 0.01 && small.distance(ground(DROPSHIP)) < 0.01);
    }
}
