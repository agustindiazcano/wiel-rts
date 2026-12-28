//! Leo Ridge. All distances are in meters. The road runs east to west.
use super::{
    graphics::Level,
    ids::{MapId, MeshId},
    world::{push_prop, World},
    Game, Stance, WeaponKind,
};
use glam::{Vec2, Vec3};
use wiel_engine::{
    camera::CameraMode,
    mesh::{builder::*, grid::grid},
    renderer::Renderer,
    types::*,
};
use winit::keyboard::KeyCode;

// Position along the road, start of the dash, shot.
pub(super) const ACTION: [(f32, f32, f32); 5] = [
    (10., 5., 7.6),
    (-3.1, 9., 12.6),
    (-14.9, 32., 35.6),
    (-27.9, 40., 46.5),
    (-44.8, 52., 56.7),
];
pub(super) const ROAD: f32 = 160.;
const END: f32 = 57.2;
const WRECK: f32 = 20.;
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub(super) fn height(x: f32, z: f32) -> f32 {
    let verge = smooth(((z - ROAD).abs() - 10.) / 24.);
    let shelf = 1. - smooth((z + 213. + (x * 0.035).sin() * 8.) / 85.);
    let rim = smooth((z.max(x.abs()) - 245.) / 150.);
    let dunes = 2.4 * (x * 0.032 + z * 0.082).sin()
        + 1.5 * (z * 0.16 + (x * 0.06).sin()).cos()
        + 0.65 * (x * 0.17 - z * 0.08).sin();
    verge
        * (39. * shelf
            + dunes * (1. - shelf)
            + rim
                * (16.
                    + 12. * noise3(Vec3::new(x * 0.024, 1., z * 0.037))
                    + 4. * (z * 0.1 + x * 0.06).cos()
                    + 2. * (x * 0.22).cos()))
}
pub(super) fn terrain() -> MeshData {
    grid(800., MAT_ROCK, height, |x, y, z, n| {
        let p = Vec3::new(x, y, z);
        let sand = lerp_rgb(
            srgb(0.59, 0.46, 0.34),
            srgb(0.93, 0.83, 0.71),
            fbm3(p * 0.047, 4),
        );
        let stone = srgb(0.42, 0.32, 0.26);
        mul_rgb(
            lerp_rgb(
                sand,
                stone,
                ((1. - n.y) * 2.2 + 0.27 * smooth(y / 39.)).min(1.),
            ),
            0.56 + 0.70 * noise3(p * 0.56),
        )
    })
}
/// Bed dimensions follow traffic::car. The lower rails hug the outer bed
/// walls and the luggage is strapped above the cab on the forward crossbars.
pub(super) fn rack() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let steel = srgb(0.24, 0.20, 0.16);
    let pipe = |b: &mut MeshBuilder, a, z| b.cyl(a, z, 0.034, 0.034, 8, steel);
    for s in [-0.83, 0.83] {
        for z in [-2.44, -1.48, -0.56] {
            pipe(&mut b, v3(s, 1.14, z), v3(s, 1.65, z));
        }
        for y in [1.35, 1.62] {
            pipe(&mut b, v3(s, y, -2.44), v3(s, y, -0.56));
        }
        pipe(&mut b, v3(s, 1.62, -0.56), v3(s * 0.86, 1.69, 0.68));
        pipe(&mut b, v3(s * 0.86, 1.69, 0.68), v3(s, 0.99, 1.18));
    }
    for z in [-0.5, -0.12, 0.26, 0.63] {
        pipe(&mut b, v3(-0.77, 1.68, z), v3(0.77, 1.68, z));
    }
    b.mat(MAT_WOOD);
    for s in [-0.36, 0.36] {
        b.rbox(
            v3(s, 1.88, 0.05),
            v3(0.68, 0.34, 0.96),
            0.055,
            srgb(0.43, 0.38, 0.26),
        );
        for x in [s - 0.21, s + 0.21] {
            b.rbox(v3(x, 1.88, 0.05), v3(0.055, 0.37, 0.99), 0.016, steel);
        }
    }
    b.finish_raw()
}

pub(super) fn generate() -> World {
    let mut props = Vec::new();
    let mut add = |mesh, x, z, yaw, scale, color, solid| {
        push_prop(
            &mut props,
            mesh,
            Vec2::new(x, z),
            yaw,
            scale,
            color,
            solid,
            solid.is_some(),
        )
    };
    for i in 0..2300 {
        let h = |j| hash2(i, j);
        let (x, z) = match i {
            0..=549 => ((h(1) - 0.5) * 92., -218. + h(2) * 55.),
            550..=1399 => ((h(1) - 0.5) * 235., 102. + h(2) * 160.),
            _ => ((h(1) - 0.5) * 630., -195. + h(2) * 460.),
        };
        if (z - ROAD).abs() < 5. || ((-37.0..5.0).contains(&x) && (z + 200.).abs() < 9.) {
            continue;
        }
        let yaw = 6.28 * h(3);
        if h(4) < 0.45 {
            add(
                MeshId::Sagebrush,
                x,
                z,
                yaw,
                Vec3::splat(0.28 + h(5) * 1.25),
                [1., 0.92, 0.82, 1.],
                None,
            );
        } else {
            let s = 0.035 + h(5).powi(5) * if i < 550 { 0.64 } else { 0.92 };
            let scale = Vec3::new(1., 0.42 + 0.44 * h(6), 0.85) * s;
            add(
                if s > 0.52 {
                    MeshId::Boulder
                } else {
                    MeshId::Rock
                },
                x,
                z,
                yaw,
                scale,
                [0.52, 0.83, 1.04, 1.],
                (s > 0.8).then_some(scale * Vec3::new(2.6, 1.45, 2.)),
            );
        }
    }
    for (dz, w, y, c) in [
        (0., 7.8, 0.022, [0.31, 0.245, 0.18, 1.]),
        (0., 6.1, 0.042, [0.145, 0.125, 0.115, 1.]),
        (-2.85, 0.09, 0.055, [0.58, 0.47, 0.31, 1.]),
        (2.85, 0.09, 0.055, [0.58, 0.47, 0.31, 1.]),
    ] {
        add(
            MeshId::Box,
            0.,
            ROAD + dz,
            0.,
            Vec3::new(480., y, w),
            c,
            None,
        );
    }
    for k in -5..=5 {
        let x = 9. + k as f32 * 43.;
        add(
            MeshId::Box,
            x,
            ROAD + 5.,
            0.,
            Vec3::new(0.17, 6., 0.17),
            [0.13, 0.09, 0.06, 1.],
            Some(Vec3::new(0.17, 6., 0.17)),
        );
    }
    for (x, col) in [
        (WRECK, [0.45, 0.36, 0.29, 1.]),
        (13., [0.76, 0.55, 0.35, 1.]),
        (0., [0.72, 0.43, 0.23, 1.]),
        (-18., [0.28, 0.24, 0.20, 1.]),
        (-12., [0.36, 0.50, 0.54, 1.]),
        (-25., [0.82, 0.50, 0.21, 1.]),
        (-42., [0.51, 0.38, 0.22, 1.]),
    ] {
        add(
            if x == WRECK || x == -18. {
                MeshId::BurntCar
            } else {
                MeshId::Pickup
            },
            x,
            ROAD,
            1.571,
            Vec3::ONE,
            col,
            Some(Vec3::new(2., 1.52, 5.2)),
        );
        // Contact patch under the axle line beyond the cascaded shadows.
        add(
            MeshId::Cylinder,
            x,
            ROAD,
            0.,
            Vec3::new(5.7, 0.064, 2.2),
            [0.038, 0.029, 0.025, 1.],
            None,
        );
        if matches!(x as i32, 0 | -25 | -42) {
            add(
                MeshId::LeoRack,
                x,
                ROAD,
                std::f32::consts::FRAC_PI_2,
                Vec3::ONE,
                [1.; 4],
                None,
            );
        }
    }
    World::finalize(props, 235., MapId::Leo, [1.; 4])
}

#[derive(Default)]
pub(super) struct Sequence {
    pub active: bool,
    pub(super) t: f32,
    old_fov: f32,
}
impl Sequence {
    pub fn opening(&self) -> f32 {
        (self.t - if self.t < 21. { 1.6 } else { 29.6 }) / 0.52
    }
    pub fn optic(&self) -> bool {
        self.active && ((1.6..21.).contains(&self.t) || self.t >= 29.6)
    }
}
pub(super) fn fov(zoom: f32) -> f32 {
    4.6 * (0.94_f32 / 4.6).powf(zoom)
}
// Time, horizontal position on the road, height, magnification blend.
const TRACK: &[(f32, f32, f32, f32)] = &[
    (1.6, 14., 1., 0.),
    (3., 14., 1., 0.),
    (5., 19., 1., 0.56),
    (7.5, 10., 1., 0.6),
    (10., 0., 1., 0.64),
    (12.5, -3.1, 1., 0.82),
    (15., -2., 1., 0.97),
    (17., -3., 1., 1.),
    (20., -6., 1., 0.28),
    (29.6, -4., -14., 0.05),
    (31., -5., 1., 0.),
    (33., -9., 1., 0.28),
    (35.5, -14.9, 1., 0.9),
    (37., -17., 1., 0.7),
    (40., -24., 1., 0.72),
    (45., -26., 1., 1.),
    (47., -28., 1., 0.91),
    (49., -18., 1., 0.42),
    (51., -21., 1., 0.28),
    (53., -42., 1., 0.42),
    (55., -44.8, 1.7, 1.),
    (END, -44.8, 1.7, 1.),
];
fn track(t: f32) -> (Vec3, f32) {
    let i = TRACK.partition_point(|a| a.0 < t).clamp(1, TRACK.len() - 1);
    let (a, x, y, r) = TRACK[i - 1];
    let (b, u, v, s) = TRACK[i];
    let k = smooth((t - a) / (b - a));
    (
        Vec3::new(x + (u - x) * k, y + (v - y) * k, ROAD),
        fov(r + (s - r) * k),
    )
}
impl Game {
    pub(super) fn begin_leo(&mut self, opening: bool) {
        if self.leo.active {
            self.camera.fov_y = self.leo.old_fov;
        }
        self.leo = Sequence::default();
        if self.map_id() != MapId::Leo {
            return;
        }
        self.leo = Sequence {
            active: opening,
            t: 0.,
            old_fov: self.camera.fov_y,
        };
        self.allies.reset();
        if opening {
            self.station_convoy();
        }
        self.player.outfit = super::soldier::Outfit::MarineDesert;
        self.player.inventory.unlock_and_equip(WeaponKind::Sniper);
        self.player.equip_weapon(WeaponKind::Sniper);
        self.player.position = Vec2::new(0., -200.);
        self.player.yaw = 0.;
        self.player.stance = Stance::Prone;
        self.player.prone = 1.;
        self.shoulder = Default::default();
        self.camera.far = self.far;
        self.camera.mode = CameraMode::Tactical3rd;
        self.pending_skip = false;
        if !opening {
            self.end_leo();
        }
    }
    fn station_convoy(&mut self) {
        self.zombies.hold = true;
        for (x, _, _) in ACTION {
            self.zombies.station(
                Vec2::new(x, ROAD - 1.7),
                std::f32::consts::PI,
                WeaponKind::AssaultRifle,
                super::zombie::Post::Guard,
            );
        }
        self.zombies.rebuild_grid();
    }
    fn end_leo(&mut self) {
        // Replay the ambush with live targets after the flythrough.
        self.zombies.reset();
        self.station_convoy();
        self.leo.active = false;
        self.camera.fov_y = self.leo.old_fov;
        self.camera.cinematic = None;
        self.camera.mode = CameraMode::FirstPerson;
        self.player.pace(0., Vec2::ZERO);
        self.player.prone = 1.;
        self.player.stance = Stance::Prone;
        self.player.yaw = 0.;
        let eye = self.player.eye_world_pos();
        self.camera.set_fps_eye(eye);
        let d = Vec3::new(-3.1, 1.1, ROAD - 1.7) - eye;
        self.camera.fps_yaw = d.x.atan2(d.z);
        self.camera.fps_pitch = d.y.atan2(d.x.hypot(d.z));
    }
    pub(super) fn seek_leo(&mut self, t: f32) {
        self.switch_map(MapId::Leo);
        self.leo.t = t.clamp(0., END);
        self.step_leo(0.);
    }
    pub(super) fn step_leo(&mut self, dt: f32) {
        self.elapsed += dt;
        self.leo.t += dt;
        let t = self.leo.t;
        if std::mem::take(&mut self.pending_skip)
            || self.input.is_key_just_pressed(KeyCode::Space)
            || self.input.is_key_just_pressed(KeyCode::Enter)
            || t >= END
        {
            self.end_leo();
            return;
        }
        self.zombies.convoy(t);
        let run = (21.0..28.8).contains(&t);
        self.player.position.x = -4. * (t - 21.).clamp(0., 7.8);
        self.player.prone = if run { 0. } else { 1. };
        self.player.yaw = if run { -1.57 } else { 0. };
        self.player
            .pace(dt, if run { -Vec2::X * 4. } else { Vec2::ZERO });
        let at = self.player.world_pos();
        let (eye, target, angle) = if self.leo.optic() {
            let (mut target, angle) = track(t);
            for (_, _, cue) in ACTION {
                let age = t - cue;
                if (0.0..dt).contains(&age) {
                    self.sound
                        .gunshot(WeaponKind::Sniper, self.player.eye_world_pos());
                }
                if (0.0..0.5).contains(&age) {
                    target.y += 1.8 * (-age * 9.).exp();
                }
            }
            for cue in [3.9, 36.2] {
                if (0.0..dt).contains(&(t - cue)) {
                    self.sound.play(
                        super::Sfx::Boom,
                        self.player.eye_world_pos() + Vec3::Z * 15.,
                    );
                }
            }
            let zoom = smooth(self.leo.opening());
            (
                self.player.eye_world_pos(),
                target,
                29.0 * (angle / 29.0).powf(zoom),
            )
        } else if run {
            let offset = if t < 24. {
                -Vec3::X
            } else if t < 26. {
                Vec3::X
            } else {
                Vec3::new(0.7, 0., -0.7)
            };
            (at + offset * 4. + Vec3::Y * 1.95, at + Vec3::Y * 1.1, 47.)
        } else {
            (
                at + Vec3::new(-0.32, 1.22, -2.6),
                at + Vec3::new(0., 0.14, 5.),
                42.,
            )
        };
        self.camera.cinematic = Some((eye, target));
        self.camera.fov_y = angle.to_radians();
        self.camera.update(dt);
    }
}
// The dark rim expands past the corners as the eye meets the optic.
pub(super) fn scope(r: &mut Renderer, aspect: f32, height: f32, progress: f32) {
    let k = smooth(progress);
    if k < 1. {
        let radius = 0.18 + k * (0.52 * aspect.hypot(1.) - 0.18);
        for row in 0..112 {
            let y = row as f32 / 112.;
            let half = (radius * radius - (y - 0.5).powi(2)).max(0.).sqrt() / aspect;
            let span = (0.5 - half).max(0.);
            if span > 0. {
                let rim = [0.023, 0.017, 0.012, 0.96];
                r.submit_hud_rect(0., y, span, 1. / 112. + 0.00015, rim);
                r.submit_hud_rect(1. - span, y, span, 1. / 112. + 0.00015, rim);
            }
        }
    }

    let w = 1.0 / height.max(1.0);
    let center = (height * 0.5).floor() * w;
    let mid = (height * aspect * 0.5).floor() * w / aspect;
    let ink = [0.04, 0.022, 0.012, 0.62];
    for i in 0..32 {
        let d = i as f32 * 0.006;
        let c = [0.09, 0.035, 0.016, 0.38 * (1. - i as f32 / 32.)];
        for y in [d, 1. - d - 0.006] {
            r.submit_hud_rect(0., y, 1., 0.006, c);
        }
        for x in [d, 1. - d - 0.006] {
            r.submit_hud_rect(x, 0., 0.006, 1., c);
        }
    }
    r.submit_hud_rect(0., center, 1., w, ink);
    r.submit_hud_rect(mid, 0., w / aspect, 1., ink);
    for i in -8_i32..=8 {
        let h = if i % 2 == 0 { 0.018 } else { 0.009 };
        if i != 0 {
            r.submit_hud_rect(
                0.5 + i as f32 * 0.075 / aspect,
                0.5 - h / 2.,
                w / aspect,
                h,
                ink,
            );
            r.submit_hud_rect(
                0.5 - h / 2. / aspect,
                0.5 + i as f32 * 0.075,
                h / aspect,
                w,
                ink,
            );
        }
    }
}

// Analytic plume. A particle's birth index is stable across frame rates and seeks.
// Each successive tier adds curls around the same rising core.
fn layers(level: Level) -> i32 {
    match level {
        Level::Toaster => 1,
        Level::Classic | Level::Low => 2,
        Level::Medium | Level::Custom => 3,
        Level::ClassicUltra | Level::High => 4,
        Level::Ultra => 6,
        Level::Overdrive => 8,
    }
}
impl Game {
    pub(super) fn leo_fire(&self, r: &mut Renderer) {
        let t = self.leo.t;
        let n = layers(self.menu.graphics.level());
        for (x, start) in [(WRECK, 3.9), (-18., 36.2)] {
            let age = t - start;
            if age < 0. {
                continue;
            }
            let base = Vec3::new(x, 0.55, ROAD);
            let flash = (1. - age * 2.6).max(0.);
            r.push_point_light(
                base + Vec3::Y * 1.5,
                10. + 12. * flash,
                [1., 0.31, 0.055],
                0.85 + flash * 7. + (t * 19.).sin() * 0.25,
            );
            let mut puff = |offset: Vec3, size: f32, color: [u8; 4], heat, turn, erosion| {
                r.submit_sprite(Sprite {
                    pos: (base + offset).to_array(),
                    size,
                    color,
                    heat,
                    turn,
                    erosion,
                });
            };
            // Farthest parts first. Lift slows as soot cools and the wind shears the top.
            let tick = (age * 5.).floor() as i32;
            for i in (tick - 49).max(0)..=tick {
                let a = age - i as f32 * 0.2;
                let u = a * 0.1;
                let width = 1.35 + 0.86 * a;
                let drift = Vec3::new(-a * (0.55 + 0.22 * a), a * (5.3 - 0.2 * a), 0.35 * a);
                for j in 0..n {
                    let h = |k| hash2(i + j * 113, k);
                    let angle = 6.28 * h(3) + a * (h(2) - 0.5);
                    let radius = width * (0.17 + 0.93 * h(4));
                    let curl =
                        Vec3::new(angle.cos(), 0.48 * (angle + a).sin(), angle.sin()) * radius;
                    let shade = (12. + 44. * u + 38. * h(7) + 22. * angle.cos()) as u8;
                    let alpha = 230. * (1. - u * u) * (a * 3.).min(1.) / (n as f32).sqrt();
                    puff(
                        drift + curl,
                        width * (2.45 - 1.25 * j as f32 / n as f32),
                        [shade, shade, shade.saturating_add(3), alpha as u8],
                        (0.42 - a * 0.36).max(0.),
                        angle,
                        0.34 + 0.55 * u,
                    );
                }
            }
            // Expanding dust curtain and short-lived fireball.
            if age < 4. {
                for i in 0..(8 + 4 * n) {
                    let theta = i as f32 * 2.4;
                    let d = Vec3::new(theta.cos(), 0., theta.sin());
                    let h = hash2(i, 9);
                    puff(
                        d * (1. - (-age * 1.8).exp()) * (6. + h * 7.),
                        2. + age * 2.,
                        [183, 149, 109, (145. * (1. - age / 4.).powi(2)) as u8],
                        0.,
                        theta,
                        0.46,
                    );
                    if age < 1.7 {
                        puff(
                            (d * 2. + Vec3::Y * h * 6.) * (1. - (-age * 4.).exp()),
                            1.8 + age * 4.,
                            [39, 32, 28, (235. * (1. - age / 1.7)) as u8],
                            (1.25 - age * (0.85 + h)).max(0.),
                            theta + age,
                            0.32,
                        );
                    }
                }
            }
            for k in 0..(4 + 3 * n) {
                let a = (age * 1.1 + hash2(k, 16)).fract();
                let h = hash2(k, 6);
                let offset = Vec3::new(
                    (h - 0.5) * 3.4 - a * 0.6,
                    a * (2.3 + hash2(k, 11) * 2.),
                    -0.8 - h,
                );
                puff(
                    offset,
                    1.15 + 1.25 * a,
                    [51, 36, 25, (246. * (1. - a * a)) as u8],
                    0.90 - 0.88 * a,
                    7. * h + a,
                    0.38 + 0.52 * a,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leo_sight_lines() {
        for x in [0., -31.2] {
            for goal in [-44.8, -3.1, 10.] {
                let eye = Vec3::new(x, height(x, -200.) + 0.44, -200.);
                let target = Vec3::new(goal, 1.1, ROAD - 1.7);
                for k in 1..360 {
                    let p = eye.lerp(target, k as f32 / 360.);
                    assert!(p.y > height(p.x, p.z), "blocked at {p:?}");
                }
            }
        }
    }
    #[test]
    fn leo_optics_and_smoke() {
        assert!(fov(1.) < 1. && fov(0.) > 4.);
        assert!(layers(Level::Toaster) < layers(Level::High));
        assert!(layers(Level::High) < layers(Level::Overdrive));
        assert!(TRACK.windows(2).all(|p| p[0].0 < p[1].0));
    }
}
