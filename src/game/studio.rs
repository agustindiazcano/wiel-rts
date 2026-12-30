//! A tabletop for the loadout and a flight scene for the front screen.
//! Both use the live game meshes and a separate camera while the world is paused.
use super::*;
use wiel_engine::math::Frustum;

pub(super) struct Studio<'a> {
    pub r: &'a mut Renderer,
    bounds: &'a [(Vec3, Vec3)],
    aspect: f32,
}

fn fit(lo: Vec3, hi: Vec3, rotation: Quat, size: Vec2, center: Vec3) -> Mat4 {
    let axes = glam::Mat3::from_quat(rotation);
    let span = axes.x_axis.abs() * (hi.x - lo.x)
        + axes.y_axis.abs() * (hi.y - lo.y)
        + axes.z_axis.abs() * (hi.z - lo.z);
    let scale = (size / span.truncate().max(Vec2::splat(0.0001))).min_element();
    Mat4::from_scale_rotation_translation(Vec3::splat(scale), rotation, center)
        * Mat4::from_translation(-(lo + hi) * 0.5)
}

impl Studio<'_> {
    pub fn object(&mut self, mesh: MeshId, rect: [f32; 4], rot: Quat, tint: [f32; 4]) {
        let Some(&(lo, hi)) = self.bounds.get(mesh as usize) else {
            return;
        };
        let [x, y, w, h] = rect;
        let center = Vec3::new((x + w * 0.5 - 0.5) * self.aspect, 0.5 - y - h * 0.5, 0.0);
        let model = fit(lo, hi, rot, Vec2::new(w * self.aspect, h), center);
        self.r
            .submit_uncullable(mesh, InstanceRaw::new(model, tint));
        if mesh == MeshId::JetVtol {
            let nozzle = model * Mat4::from_translation(models::jets::NOZZLE);
            self.r
                .submit_uncullable(MeshId::JetNozzle, InstanceRaw::new(nozzle, tint));
        }
    }

    fn block(&mut self, mesh: MeshId, pos: Vec3, size: Vec3, rot: Quat, color: [f32; 4]) {
        let (lo, hi) = self.bounds[mesh as usize];
        let model = Mat4::from_scale_rotation_translation(size / (hi - lo), rot, pos)
            * Mat4::from_translation(-(lo + hi) * 0.5);
        self.r
            .submit_uncullable(mesh, InstanceRaw::new(model, color));
    }

    fn flight(&mut self, t: f32, mouse: Vec2) {
        let a = self.aspect;
        let sun = Vec3::new(0.22 * a, 0.065, -0.89);
        self.block(
            MeshId::Cylinder,
            sun,
            Vec3::new(0.722, 0.015, 0.722),
            Quat::from_rotation_x(1.5708),
            [1.0, 0.071, 0.035, 1.15],
        );
        for i in 0..2 {
            let d = 0.754 + i as f32 * 0.016;
            for j in 0..76 {
                let angle = j as f32 * std::f32::consts::TAU / 76.0 + t * 0.03;
                let rot = Quat::from_rotation_z(angle);
                self.block(
                    MeshId::Box,
                    sun + rot * Vec3::X * d * 0.5,
                    Vec3::new(0.0015, if i == 0 { 0.0315 } else { 0.002 }, 0.001),
                    rot,
                    [0.85, 0.47, 0.36, 1.25],
                );
            }
        }
        for i in 0..40 {
            let k = i as f32;
            let x = (k * 0.618 + 0.01 * t).fract();
            let y = 0.5 + 0.34 * (k * 2.4).cos() + 0.16 * (x - 0.55);
            let s = 0.008 + 0.055 * (k * 7.1).sin().powi(6);
            self.object(
                MeshId::Rock,
                [0.29 + 0.72 * x, y, s / a, s],
                Quat::from_rotation_z(k + t * 0.1),
                [0.105, 0.11, 0.23, 1.0],
            );
        }
        let turn = -1.02 + 0.20 * (t * 0.32).sin() + mouse.x * 0.44;
        let pitch = 0.69 + 0.10 * (t * 0.51).cos() + mouse.y * 0.32;
        let rot = Quat::from_rotation_z(-0.12)
            * Quat::from_rotation_x(pitch)
            * Quat::from_rotation_y(turn);
        self.object(
            MeshId::JetVtol,
            [0.345, 0.139 + 0.018 * (t * 0.92).sin(), 0.646, 0.62],
            rot,
            [1.11, 1.06, 1.27, 1.0],
        );
        self.r
            .push_point_light(Vec3::new(0.5, 0.28, 0.1), 0.87, [1.0, 0.22, 0.08], 2.8);
        self.r
            .push_point_light(Vec3::new(-0.12, -0.3, 0.2), 0.92, [0.18, 0.36, 1.0], 3.2);
    }
}

impl Game {
    pub(super) fn draw_shop(&self, renderer: &mut Renderer) {
        self.shop.render(
            renderer,
            self.player.gold,
            self.player.level,
            self.player.xp,
            self.player.xp_to_next,
            self.allies.count(),
            &self.player.inventory,
            self.player.hp,
            self.player.max_hp,
            [
                self.drones.count(DroneKind::Gun),
                self.drones.count(DroneKind::Missile),
            ],
            self.player.inventory.grenades(),
            self.gear.owned,
        );
    }

    pub(super) fn studio(&mut self, r: &mut Renderer) -> RenderStats {
        // The studio uses an orthographic camera and fixed tabletop lighting; always draw it in
        // classic Photoreal so world presets (e.g. Medium SSILVB AO) cannot black out 3D previews.
        r.set_quality(wiel_engine::quality::Quality {
            cache_mode: r.quality().cache_mode,
            ..wiel_engine::quality::Quality::default()
        });
        let a = (self.screen_w / self.screen_h).max(0.5);
        let eye = Vec3::Z * 3.0;
        let vp = Mat4::orthographic_rh(-a * 0.5, a * 0.5, -0.5, 0.5, 0.05, 10.0)
            * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        let mut look = lighting::look(
            TimeOfDay::Day,
            MapId::EarthOutpost,
            0.0,
            0.0,
            None,
            wiel_engine::lighting::View::Eye,
            None,
        );
        look.lighting.sun_dir = Vec3::new(-0.34, 0.72, 0.61).normalize();
        look.lighting.sun_color = [1.65, 1.57, 1.83];
        look.lighting.ambient = 0.74;
        look.lighting.sky_color = [0.56, 0.62, 1.0];
        look.lighting.ground_color = [0.38, 0.32, 0.65];
        let time = if self.bag.open {
            self.bag.clock
        } else {
            self.menu.time
        };
        r.begin_frame(
            eye,
            Vec3::ZERO,
            vp,
            Frustum::from_view_proj(vp),
            GraphicsMode::Photoreal,
            &look,
            time,
            eye,
            -Vec3::Z,
            0.0,
        );
        let mut stage = Studio {
            r,
            bounds: &self.editor.bounds,
            aspect: a,
        };
        stage.block(
            MeshId::Box,
            Vec3::new(0.0, 0.0, -1.6),
            Vec3::new(a * 1.1, 1.1, 0.02),
            Quat::IDENTITY,
            [0.001, 0.002, 0.008, 1.01],
        );
        if self.bag.open {
            self.catalogue(&mut stage);
            self.render_bag(r);
        } else if self.shop.open {
            if let Some(mesh) = self.shop.preview() {
                let yaw = 1.35 + 0.6 * (self.input.mouse_pos.x / self.screen_w - 0.5);
                stage.object(
                    mesh,
                    [0.368, 0.044, 0.23, 0.133],
                    Quat::from_rotation_z(0.13)
                        * Quat::from_rotation_x(0.26)
                        * Quat::from_rotation_y(yaw),
                    [1.35, 1.3, 1.51, 1.0],
                );
            }
            self.draw_shop(r);
        } else {
            let cursor =
                (self.input.mouse_pos / self.screen_size()).clamp(Vec2::ZERO, Vec2::ONE) - 0.5;
            stage.flight(time, cursor);
            self.menu.render(r, self.cpu_assist);
        }
        enter(Phase::Engine);
        let stats = r.render();
        enter(Phase::Outside);
        stats
    }
}

#[test]
fn rotated_preview_stays_in_its_slot() {
    let hi = Vec3::new(1.2, 0.22, 0.16);
    for i in 0..22 {
        let q = Quat::from_rotation_y(i as f32) * Quat::from_rotation_z(0.35);
        let m = fit(Vec3::ZERO, hi, q, Vec2::new(0.4, 0.2), Vec3::ZERO);
        for x in [0.0, hi.x] {
            for y in [0.0, hi.y] {
                for z in [0.0, hi.z] {
                    let p = m.transform_point3(Vec3::new(x, y, z)).abs();
                    assert!(p.x <= 0.20001 && p.y <= 0.10001);
                }
            }
        }
    }
}
