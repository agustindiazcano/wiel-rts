//! Vehicles that drive into the valley: patrol cars with their sirens, and the trucks and the armor of the convoy.

use std::f32::consts::TAU;

use glam::{Mat4, Quat, Vec3};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::super::{draw_siren, Siren, SirenKind};
use crate::game::ids::MeshId;
use crate::game::kits::Crash;
use crate::game::models::chassis::{self, Motion};
use crate::game::models::fleet::SWAT_BAR;
use crate::game::models::machines::APC_GUN;
use crate::game::models::traffic::LIGHT_BAR;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Ride {
    /// Car of the police.
    Patrol,
    /// Armored truck of the police.
    Swat,
    Ambulance,
    Humvee,
    /// Truck of the army.
    Cargo,
    /// Armored carrier with a turret.
    Apc,
}

struct Look {
    mesh: MeshId,
    scale: f32,
    /// Half its width, its height and half its length.
    half: Vec3,
    /// Meters that a wheel goes forward each radian.
    wheel: f32,
    bar: Option<(Vec3, SirenKind)>,
}

impl Ride {
    /// The same tilted rectangle drives the reflection, the hit and the remaining shards.
    pub fn windshield(self, pos: Vec3, yaw: f32) -> Option<Crash> {
        // Width, bottom and top of the cab, and depth at those two heights.
        let (width, low, high, front, rear) = match self {
            Ride::Patrol => (1.28, 1.00, 1.42, 1.25, 0.53),
            Ride::Swat => (1.56, 1.72, 2.40, 2.10, 1.76),
            Ride::Ambulance => (1.35, 1.46, 2.08, 2.69, 2.15),
            Ride::Humvee => (1.54, 1.29, 1.81, 0.96, 0.68),
            Ride::Cargo => (1.68, 1.90, 2.44, 2.18, 2.01),
            Ride::Apc => return None,
        };
        let rot = Quat::from_rotation_y(yaw);
        let half = self.look().scale * 0.5;
        Some(Crash {
            at: pos + rot * Vec3::new(0.0, low + high, front + rear) * half,
            sides: [rot * Vec3::X * width * half, rot * Vec3::new(0.0, high - low, rear - front) * half],
        })
    }

    fn look(self) -> Look {
        let look = |mesh, scale, half: (f32, f32, f32), wheel, bar| Look { mesh, scale, half: Vec3::from(half), wheel, bar };
        match self {
            Ride::Patrol => look(MeshId::PatrolCar, 1.10, (1.08, 1.75, 2.92), 0.385, Some((LIGHT_BAR, SirenKind::Police))),
            Ride::Swat => look(MeshId::SwatTruck, 1.0, (1.25, 2.85, 3.30), 0.50, Some((SWAT_BAR, SirenKind::Police))),
            Ride::Ambulance => look(MeshId::Ambulance, 1.10, (1.22, 3.10, 3.45), 0.42, Some((Vec3::new(0.0, 2.86, 2.0), SirenKind::Ambulance))),
            Ride::Humvee => look(MeshId::Humvee, 1.0, (1.38, 3.10, 2.60), 0.48, None),
            Ride::Cargo => look(MeshId::CargoTruck, 1.0, (1.25, 2.95, 4.10), 0.56, None),
            Ride::Apc => look(MeshId::Apc, 1.0, (1.58, 4.01, 4.02), 0.55, None),
        }
    }

    /// Half its width, its height and half its length, for whoever bumps into it.
    pub fn half(self) -> Vec3 {
        self.look().half
    }
}

/// Draws a vehicle on the ground at `pos`, heading `yaw`, whose wheels have gone `rolled` meters. `lights` turns on
/// its headlights, and the siren of those that have one.
pub fn draw_vehicle(renderer: &mut Renderer, kind: Ride, pos: Vec3, yaw: f32, rolled: f32, lights: bool, time: f32, broken: bool) {
    let look = kind.look();
    let rot = Quat::from_rotation_y(yaw);
    let m = Mat4::from_scale_rotation_translation(Vec3::splat(look.scale), rot, pos);
    let (center, radius) = (pos + Vec3::Y * look.half.y * 0.5, look.half.length());
    let motion = Motion { roll: (rolled / look.wheel).rem_euclid(TAU), ..Motion::default() };
    chassis::draw(renderer, look.mesh, &m, [1.0; 4], center, radius, motion, false);
    if let Some(Crash { at, sides: [u, v] }) = kind.windshield(pos, yaw) {
        let pane = Mat4::from_cols((2.0 * u).extend(0.0), (2.0 * v).extend(0.0), u.cross(v).normalize().extend(0.0), at.extend(1.0));
        let id = if broken { MeshId::AmoebaShards } else { MeshId::AmoebaPane };
        renderer.submit(id, InstanceRaw::new(pane, [1.0; 4]), at, 1.5);
    }
    if kind == Ride::Apc {
        let gun = m * Mat4::from_translation(APC_GUN);
        renderer.submit(MeshId::ApcTurret, InstanceRaw::new(gun, [1.0; 4]), gun.w_axis.truncate(), 2.8);
    }
    if let Some((bar, kind)) = look.bar {
        // Out of step with the others by its heading, which hardly changes on the way
        let phase = (yaw * 0.29 + look.half.z * 0.37).rem_euclid(1.0);
        draw_siren(renderer, &Siren { pos: pos + rot * bar * look.scale, rot, kind, phase }, time, lights);
    }
    if lights {
        for s in [-1.0f32, 1.0] {
            let lamp = pos + rot * Vec3::new(s * look.half.x * 0.68, 0.82, look.half.z + 0.02);
            let glow = Mat4::from_scale_rotation_translation(Vec3::new(0.20, 0.13, 0.05), rot, lamp);
            renderer.submit(MeshId::Box, InstanceRaw::new(glow, [1.0, 0.93, 0.78, 3.0]), lamp, 0.3);
        }
        renderer.push_point_light(pos + rot * Vec3::new(0.0, 1.1, look.half.z + 3.8), 12.0, [1.0, 0.95, 0.82], 1.6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The boxes given to whoever bumps into them match the models.
    #[test]
    fn vehicles_have_the_size_of_their_models() {
        for kind in [Ride::Patrol, Ride::Swat, Ride::Ambulance, Ride::Humvee, Ride::Cargo, Ride::Apc] {
            let look = kind.look();
            let mesh = crate::game::models::build(look.mesh as usize);
            let (lo, hi) = mesh.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| {
                let p = Vec3::from_slice(&v.position[..3]) * look.scale;
                (lo.min(p), hi.max(p))
            });
            let half = Vec3::new(hi.x.max(-lo.x), hi.y, hi.z.max(-lo.z));
            assert!((half - look.half).abs().max_element() < 0.35, "{kind:?}: {half} and not {}", look.half);
        }
    }
}
