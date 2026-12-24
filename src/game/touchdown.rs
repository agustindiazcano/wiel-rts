//! Opening of TERRAFORMATION: the big lander comes down between two dropships, lowers its ramp and
//! the vehicles and the marines leave its hold. Afterwards it stays there for the whole battle.

use glam::{Mat4, Quat, Vec2, Vec3};

use wiel_engine::camera::TacticalCamera;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::cinematic::{draw_dropship, CinematicEvent};
use crate::game::effects::Effects;
use crate::game::ids::MeshId;
use crate::game::models::machines::{APC_GUN, ENGINES, HOLD_Y, HOLD_Z, RAMP};
use crate::game::models::planet::LANDING;
use crate::game::models::terrain_height;
use crate::game::ordnance::Ordnance;
use crate::game::track::{motion, Knot};

/// Seconds: the big ship touches down, its ramp is on the ground, the marines come out, the end.
const T_LAND: f32 = 11.0;
const T_RAMP: f32 = 14.0;
const T_MARINES: f32 = 18.6;
const T_END: f32 = 25.0;
/// Angle of the ramp shut and on the ground.
const SHUT: f32 = -1.42;
const DOWN: f32 = 0.292;

/// Where the dropships and the vehicles end up: place and heading.
pub const ESCORTS: [(Vec2, f32); 2] = [(Vec2::new(-37.0, -40.0), 0.0), (Vec2::new(37.0, -40.0), 0.0)];
pub const APC_POST: (Vec2, f32) = (Vec2::new(-5.0, 5.0), 0.0);
pub const ROVER_POST: (Vec2, f32) = (Vec2::new(6.0, 4.0), 0.0);

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Default)]
pub struct Touchdown {
    pub active: bool,
    t: f32,
    deployed: bool,
    puff: f32,
}

/// Path of something that leaves the hold: down the ramp and to its post.
fn roll_out(post: Vec2, since: f32) -> Option<(Vec3, Quat)> {
    if since < 0.0 {
        return None;
    }
    let start = LANDING + Vec2::new(0.0, 6.0);
    let edge = LANDING.y + HOLD_Z;
    let foot = edge + RAMP * 0.95;
    let k = smooth(since / 5.5);
    // Straight until it leaves the ramp, then to its side
    let z = start.y + (post.y - start.y) * k;
    let aside = smooth((z - foot) / (post.y - foot).max(1.0));
    let x = start.x + (post.x - start.x) * aside;
    let height = |z: f32| if z < edge { HOLD_Y } else { HOLD_Y * (1.0 - ((z - edge) / (foot - edge)).min(1.0)) };
    let (rear, nose) = (height(z - 2.4), height(z + 2.4));
    let pitch = ((rear - nose) / 4.8).atan();
    let yaw = (aside * std::f32::consts::PI).sin() * 0.5 * (post.x - start.x).signum() * (1.0 - k);
    Some((Vec3::new(x, (rear + nose) * 0.5, z), Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch)))
}

impl Touchdown {
    pub fn start(&mut self) {
        *self = Self { active: true, ..Default::default() };
    }

    pub fn settle(&mut self) {
        *self = Self::default();
    }

    /// The marines and the player are out.
    pub fn marines_visible(&self) -> bool {
        !self.active || self.t >= T_MARINES
    }

    /// The closest engines and their power.
    pub fn engine(&self) -> Option<(Vec3, f32)> {
        self.active.then(|| (self.ship().0, self.thrust()))
    }

    fn thrust(&self) -> f32 {
        (1.0 - (self.t - T_LAND) / 1.8).clamp(0.0, 1.0)
    }

    /// Position and pitch of the big ship.
    fn ship(&self) -> (Vec3, f32) {
        let pad = Vec3::new(LANDING.x, 0.0, LANDING.y);
        if !self.active || self.t >= T_LAND {
            return (pad, 0.0);
        }
        let knot = |t: f32, x: f32, y: f32, z: f32| Knot { t, p: pad + Vec3::new(x, y, z), stop: t == T_LAND };
        let path = [knot(0.0, 26.0, 78.0, -210.0), knot(5.0, 8.0, 48.0, -62.0), knot(7.6, 0.0, 26.0, -10.0), knot(T_LAND, 0.0, 0.0, 0.0)];
        let at = motion(&path, self.t).pos;
        (at, -0.09 * smooth((self.t - 2.0) / 3.0) * smooth((9.5 - self.t) / 2.5))
    }

    fn escort(&self, k: usize) -> (Vec3, Quat, f32) {
        let (post, yaw) = ESCORTS[k];
        let side = if k == 0 { -1.0 } else { 1.0 };
        let pad = Vec3::new(post.x, terrain_height(post.x, post.y), post.y);
        // They circle over the ship while it lands and come down after it.
        let land = 14.5 + k as f32 * 1.1;
        let knot = |t: f32, x: f32, y: f32, z: f32| Knot { t, p: pad + Vec3::new(x, y, z), stop: t == land };
        let path = [knot(0.0, 26.0 + side * 6.0, 86.0, -196.0), knot(5.0, side * 4.0, 53.0, -46.0), knot(8.0, side * 12.0, 30.0, 16.0), knot(11.4, side * 3.0, 15.0, 5.0), knot(land, 0.0, 0.0, 0.0)];
        let step = motion(&path, self.t.min(land));
        let (at, vel) = (step.pos, step.vel);
        let bank = (-vel.x * 0.012).clamp(-0.35, 0.35);
        let pitch = (vel.z * 0.004).clamp(-0.15, 0.22);
        let power = (1.0 - (self.t - land) / 1.5).clamp(0.0, 1.0);
        (at, Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(bank), power)
    }

    pub fn update(&mut self, dt: f32, skip: bool, camera: &mut TacticalCamera, effects: &mut Effects, ordnance: &mut Ordnance) -> CinematicEvent {
        if !self.active {
            return CinematicEvent::None;
        }
        let before = self.t;
        self.t = if skip { T_END } else { self.t + dt };
        let (ship, _) = self.ship();
        self.puff -= dt;
        if self.puff <= 0.0 && !skip {
            self.puff = 0.045;
            // Dust runs away from the engines over the ground.
            let mut blow = | at: Vec3, power: f32, reach: f32| {
                let floor = terrain_height(at.x, at.z);
                if at.y - floor < 26.0 && power > 0.1 {
                    let out = Vec2::from_angle(self.t * 31.0);
                    let p = Vec2::new(at.x, at.z) + out * reach;
                    effects.spawn_dash_dust(p, out);
                    ordnance.smoke(Vec3::new(p.x, floor + 0.6, p.y), Vec3::new(out.x * 9.0, 0.7, out.y * 9.0), 2.2, 2.0, 0.42);
                }
            };
            for e in ENGINES {
                blow(ship + e, self.thrust(), 4.0);
            }
            for k in 0..2 {
                let (at, _, power) = self.escort(k);
                blow(at, power, 5.0);
            }
        }
        for beat in [T_LAND, T_RAMP] {
            if before < beat && self.t >= beat && !skip {
                camera.add_shake(if beat == T_LAND { 0.8 } else { 0.25 }, 0.5);
            }
        }
        let pad = Vec3::new(LANDING.x, 0.0, LANDING.y);
        let t = self.t;
        camera.cinematic = Some(if t < 6.2 {
            // From the ground: they come over the hills.
            let k = smooth(t / 6.2);
            (pad + Vec3::new(34.0 - 6.0 * k, 4.0, 26.0 + 8.0 * k), ship + Vec3::Y * (6.0 - 2.0 * k))
        } else if t < 12.4 {
            let k = smooth((t - 6.2) / 6.2);
            (pad + Vec3::new(-52.0 + 8.0 * k, 9.0 - 3.0 * k, 50.0 - 6.0 * k), ship.lerp(pad, 0.4 * k) + Vec3::Y * 8.0)
        } else if t < 18.2 {
            // In front of the ramp
            let k = smooth((t - 12.4) / 5.8);
            (pad + Vec3::new(12.0 + 3.0 * k, 2.6 + 1.6 * k, 45.0 + 5.0 * k), pad + Vec3::new(0.0, 4.2 - 2.0 * k, 18.0 + 10.0 * k))
        } else {
            let k = smooth((t - 18.2) / 6.8);
            (pad + Vec3::new(-14.0 + 6.0 * k, 4.5 + 7.0 * k, 56.0 + 3.0 * k), pad + Vec3::new(0.0, 2.6, 26.0 + 4.0 * k))
        });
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

    /// The big ship always; the rest only until the player can drive it.
    pub fn render(&self, renderer: &mut Renderer) {
        let (pos, pitch) = self.ship();
        let model = Mat4::from_rotation_translation(Quat::from_rotation_x(pitch), pos);
        let plain = |m: Mat4| InstanceRaw::new(m, [1.0; 4]);
        let open = if self.active { smooth((self.t - T_LAND - 0.8) / (T_RAMP - T_LAND - 0.8)) } else { 1.0 };
        let ramp = model * Mat4::from_translation(Vec3::new(0.0, HOLD_Y, HOLD_Z)) * Mat4::from_rotation_x(SHUT + (DOWN - SHUT) * open);
        let mut draw = |mesh: MeshId, m: Mat4, middle: Vec3, radius: f32| {
            if self.active {
                renderer.submit(mesh, plain(m), middle, radius);
            } else {
                renderer.submit_static(mesh, plain(m), middle, radius);
            }
        };
        draw(MeshId::Lander, model, pos + Vec3::Y * 8.0, 32.0);
        draw(MeshId::LanderRamp, ramp, ramp.transform_point3(Vec3::Z * 4.8), 8.5);
        // Light of the hold
        renderer.push_point_light(model.transform_point3(Vec3::new(0.0, 7.5, 8.0)), 17.0, [1.0, 0.80, 0.55], 2.4 * open);
        if !self.active {
            return;
        }
        let thrust = self.thrust();
        if thrust > 0.05 {
            for e in ENGINES {
                let at = model.transform_point3(e - Vec3::Y * 1.2);
                let m = Mat4::from_scale_rotation_translation(Vec3::new(2.0, 0.8 + thrust, 2.0), Quat::IDENTITY, at);
                renderer.submit(MeshId::Particle, InstanceRaw::new(m, [0.55, 0.78, 1.0, 1.0 + 2.6 * thrust]), at, 3.0);
            }
            renderer.push_point_light(pos + Vec3::Y * 1.0, 40.0, [0.6, 0.8, 1.0], 3.0 * thrust);
        }
        for k in 0..2 {
            let (at, rot, power) = self.escort(k);
            let ramp = smooth((self.t - 15.0 - k as f32 * 1.1) / 1.4);
            draw_dropship(renderer, at, rot, power, ramp);
        }
        for (mesh, post, since) in [(MeshId::Apc, APC_POST.0, self.t - T_RAMP), (MeshId::Rover, ROVER_POST.0, self.t - T_RAMP - 2.4)] {
            // Before the ramp opens they wait inside, one behind the other.
            let (at, rot) = roll_out(post, since.max(0.0)).unwrap_or_default();
            let queue = if since < 0.0 && mesh == MeshId::Rover { Vec3::new(0.0, 0.0, -7.0) } else { Vec3::ZERO };
            if self.t < T_LAND {
                continue;
            }
            let m = Mat4::from_rotation_translation(rot, at + queue);
            renderer.submit(mesh, plain(m), at + queue + Vec3::Y * 1.5, 5.0);
            if mesh == MeshId::Apc {
                let gun = m * Mat4::from_translation(APC_GUN);
                renderer.submit(MeshId::ApcTurret, plain(gun), gun.w_axis.truncate(), 2.8);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_leaves_the_hold_goes_down_the_ramp_to_its_post() {
        for (post, _) in [APC_POST, ROVER_POST] {
            let mut last = f32::MAX;
            for k in 0..=60 {
                let (at, _) = roll_out(post, k as f32 * 0.1).expect("on its way");
                assert!(at.y <= last + 1e-3 && at.y >= -1e-3, "climbs at {at}");
                // Between the walls of the hold until it is out
                assert!(at.z > LANDING.y + HOLD_Z + RAMP * 0.9 || at.x.abs() < 0.8, "through the wall at {at}");
                last = at.y;
            }
            let (end, _) = roll_out(post, 9.0).expect("there");
            assert!(Vec2::new(end.x, end.z).distance(post) < 0.1 && end.y < 0.01);
        }
        assert!(roll_out(APC_POST.0, -0.1).is_none());
    }
}
