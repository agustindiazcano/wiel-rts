//! Where the camera is in each view.

use super::*;

impl AmoebaGame {
    pub(super) fn update_camera(&mut self, dt: f32, input: &InputState, camera: &mut TacticalCamera) {
        if self.rts {
            if self.layer == Layer::Nest {
                // Stay well inside the underground cavern dome (below the -4.15 m lakebed!)
                let target = Vec3::new(self.rts_focus.x, NEST_POS.y + 0.5, self.rts_focus.y);
                let dist = self.rts_zoom.clamp(7.5, 10.2);
                let eye = target + Vec3::new(0.0, dist * 0.68, -dist * 0.76);
                camera.cinematic = Some((eye, target));
            } else {
                let target = Vec3::new(self.rts_focus.x, 0.0, self.rts_focus.y);
                let dist = self.rts_zoom.clamp(16.0, 95.0);
                let eye = target + Vec3::new(0.0, dist * 0.92, -dist * 0.58);
                camera.cinematic = Some((eye, target));
            }
            return;
        }

        // Smooth 3rd-person orbit camera around Alpha Amoeba or possessed host
        if input.right_down {
            camera.yaw -= input.mouse_delta.x * 0.0055;
            camera.pitch = (camera.pitch + input.mouse_delta.y * 0.0045).clamp(0.18, 1.18);
        }
        if input.scroll_delta.abs() > 0.01 {
            self.rts_zoom = (self.rts_zoom * 0.90f32.powf(input.scroll_delta)).clamp(5.5, 26.0);
        }
        let dist = if self.layer == Layer::Nest {
            self.rts_zoom.clamp(5.2, 8.6)
        } else {
            self.rts_zoom.clamp(6.5, 16.0)
        };
        let focus = self.controlled_world_pos() + Vec3::Y * 0.85;
        let back = Vec3::new(
            camera.pitch.cos() * camera.yaw.sin(),
            camera.pitch.sin(),
            camera.pitch.cos() * camera.yaw.cos(),
        );
        let mut eye = focus + back * dist;
        if self.layer == Layer::Nest {
            // Keep camera inside cavern walls and safely below lakebed
            eye.y = eye.y.min(NEST_POS.y + 7.8);
            let rel = Vec2::new(eye.x - NEST_POS.x, eye.z - NEST_POS.z);
            if rel.length() > NEST_RADIUS - 1.4 {
                let clamped = rel.normalize() * (NEST_RADIUS - 1.4);
                eye.x = NEST_POS.x + clamped.x;
                eye.z = NEST_POS.z + clamped.y;
            }
        }
        // Snap immediately when switching Surface <-> Underground Nest so we never lerp through terrain
        let smooth_eye = match camera.cinematic {
            Some((prev, _)) if (prev.y - eye.y).abs() <= 6.0 => prev.lerp(eye, (10.0 * dt).min(1.0)),
            _ => eye,
        };
        camera.cinematic = Some((smooth_eye, focus));
    }
}
