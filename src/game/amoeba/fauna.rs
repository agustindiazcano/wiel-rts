//! Animals and plants of the valley.

use super::*;

impl AmoebaGame {
    pub(super) fn update_wildlife(&mut self, dt: f32, world: &World) {
        for w in &mut self.wildlife {
            if !w.alive {
                w.respawn -= dt;
                if w.respawn <= 0.0 && matches!(w.kind, WildlifeKind::Fish | WildlifeKind::Frog | WildlifeKind::Insect | WildlifeKind::Plant) {
                    w.alive = true;
                    w.pos = w.home;
                }
                continue;
            }
            w.phase += dt * match w.kind {
                WildlifeKind::Fish => 4.2,
                WildlifeKind::Frog => 3.5,
                WildlifeKind::Insect => 8.5,
                WildlifeKind::Plant => 1.2,
                WildlifeKind::Dog => 5.0,
                WildlifeKind::Cow => 1.8,
            };
            match w.kind {
                WildlifeKind::Fish => {
                    let a = self.elapsed * 0.45 + w.home.x * 0.2;
                    let target = w.home + Vec2::new(a.cos() * 4.5, a.sin() * 3.8);
                    let d = target - w.pos;
                    w.pos += d.normalize_or_zero() * 2.1 * dt;
                    w.yaw = d.x.atan2(d.y);
                }
                WildlifeKind::Frog => {
                    let hop = (w.phase.sin()).max(0.0);
                    let a = (self.elapsed * 0.3 + w.home.y).sin() * 1.4;
                    let target = w.home + Vec2::from_angle(a) * 2.5;
                    let d = target - w.pos;
                    w.pos += d.normalize_or_zero() * (1.8 * hop) * dt;
                    w.yaw = d.x.atan2(d.y);
                }
                WildlifeKind::Insect => {
                    let a = self.elapsed * 1.6 + w.home.x;
                    w.pos = w.home + Vec2::new(a.cos() * 2.8, (a * 1.7).sin() * 2.4);
                    w.yaw = a + PI * 0.5;
                }
                WildlifeKind::Plant => {}
                WildlifeKind::Dog => {
                    let a = self.elapsed * 0.35;
                    let patrol = w.home + Vec2::new(a.cos() * 5.0, a.sin() * 3.5);
                    let d = patrol - w.pos;
                    w.pos = world.resolve_circle(w.pos + d.normalize_or_zero() * 2.2 * dt, 0.35);
                    w.yaw = d.x.atan2(d.y);
                }
                WildlifeKind::Cow => {
                    let a = self.elapsed * 0.12 + w.home.x;
                    let graze = w.home + Vec2::new(a.cos() * 1.8, a.sin() * 1.4);
                    let d = graze - w.pos;
                    w.pos = world.resolve_circle(w.pos + d.normalize_or_zero() * 0.6 * dt, 0.65);
                    w.yaw = d.x.atan2(d.y);
                }
            }
        }
    }
}
