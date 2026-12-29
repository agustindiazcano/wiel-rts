//! Command view (`V`): panning, selection and orders.

use super::*;

impl AmoebaGame {
    pub(super) fn update_rts_controls(
        &mut self,
        dt: f32,
        input: &InputState,
        camera: &TacticalCamera,
        _world: &World,
        screen_w: f32,
        screen_h: f32,
    ) {
        // Pan camera with WASD / arrows
        let mut pan = Vec2::ZERO;
        if input.is_key_down(KeyCode::KeyW) || input.is_key_down(KeyCode::ArrowUp) {
            pan.y += 1.0;
        }
        if input.is_key_down(KeyCode::KeyS) || input.is_key_down(KeyCode::ArrowDown) {
            pan.y -= 1.0;
        }
        if input.is_key_down(KeyCode::KeyD) || input.is_key_down(KeyCode::ArrowRight) {
            pan.x -= 1.0;
        }
        if input.is_key_down(KeyCode::KeyA) || input.is_key_down(KeyCode::ArrowLeft) {
            pan.x += 1.0;
        }
        let spd = self.rts_zoom * 0.95;
        if self.layer == Layer::Nest {
            let center = Vec2::new(NEST_POS.x, NEST_POS.z);
            let next = self.rts_focus + pan.normalize_or_zero() * (spd * 0.45) * dt;
            let rel = next - center;
            self.rts_focus = if rel.length() > NEST_RADIUS - 3.5 {
                center + rel.normalize() * (NEST_RADIUS - 3.5)
            } else {
                next
            };
        } else {
            self.rts_focus = (self.rts_focus + pan.normalize_or_zero() * spd * dt)
                .clamp(Vec2::splat(-ARENA), Vec2::splat(ARENA));
        }
        if input.scroll_delta.abs() > 0.01 {
            self.rts_zoom = (self.rts_zoom * 0.88f32.powf(input.scroll_delta)).clamp(14.0, 95.0);
        }

        // F1 selects all units & infected humans; F2 clears
        if input.is_key_just_pressed(KeyCode::F1) {
            for u in &mut self.units {
                u.selected = u.alive;
            }
            for h in &mut self.humans {
                if let HumanState::Infected { selected, .. } = &mut h.state {
                    *selected = true;
                }
            }
        }
        if input.is_key_just_pressed(KeyCode::F2) {
            for u in &mut self.units {
                u.selected = false;
            }
            for h in &mut self.humans {
                if let HumanState::Infected { selected, .. } = &mut h.state {
                    *selected = false;
                }
            }
        }

        // Left-click / drag box selection
        if input.left_just_pressed {
            self.drag_start = Some(input.mouse_pos);
        }
        if !input.left_down {
            if let Some(start) = self.drag_start.take() {
                let end = input.mouse_pos;
                let lo = start.min(end);
                let hi = start.max(end);
                let click = (end - start).length() < 8.0;
                for u in &mut self.units {
                    if !u.alive {
                        continue;
                    }
                    let wp = Vec3::new(u.pos.x, amoeba_height(u.pos.x, u.pos.y).max(0.0) + 0.5, u.pos.y);
                    if let Some(s) = camera.world_to_screen01(wp) {
                        let px = Vec2::new(s.x * screen_w, s.y * screen_h);
                        u.selected = if click { px.distance(end) < 30.0 } else { px.x >= lo.x && px.x <= hi.x && px.y >= lo.y && px.y <= hi.y };
                    }
                }
                for h in &mut self.humans {
                    if let HumanState::Infected { selected, .. } = &mut h.state {
                        let wp = Vec3::new(h.pos.x, 1.0, h.pos.y);
                        if let Some(s) = camera.world_to_screen01(wp) {
                            let px = Vec2::new(s.x * screen_w, s.y * screen_h);
                            *selected = if click { px.distance(end) < 30.0 } else { px.x >= lo.x && px.x <= hi.x && px.y >= lo.y && px.y <= hi.y };
                        }
                    }
                }
            }
        }

        // Right-click orders selected units & infected hosts (Shift+RMB or capture_order = Capture Alive!)
        let right_just_pressed = input.right_down && !self.prev_right;
        self.prev_right = input.right_down;
        if right_just_pressed {
            let ray = camera.screen_to_ray(input.mouse_pos.x, input.mouse_pos.y, screen_w, screen_h);
            let plane_y = if self.layer == Layer::Nest { NEST_POS.y } else { 0.0 };
            if ray.dir.y.abs() > 1e-4 {
                let t = (plane_y - ray.origin.y) / ray.dir.y;
                if t > 0.0 {
                    let hit = ray.origin + ray.dir * t;
                    let goal = Vec2::new(hit.x, hit.z).clamp(Vec2::splat(-ARENA + 2.0), Vec2::splat(ARENA - 2.0));
                    let cap = self.capture_order || input.is_key_down(KeyCode::ShiftLeft);
                    for u in &mut self.units {
                        if u.alive && u.selected {
                            u.order = Some(goal);
                            u.capture_mode = cap || u.kind == UnitKind::Abductor;
                        }
                    }
                    for h in &mut self.humans {
                        if let HumanState::Infected { selected: true, order, .. } = &mut h.state {
                            *order = Some(goal);
                        }
                    }
                }
            }
        }
    }
}
