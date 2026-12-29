//! Animals and plants of the valley: where they live and how they move. Those far from everybody who looks
//! stay as they are.

use super::draw::rig;
use super::*;
use crate::game::models::amoeba::{road_gap, CORRAL};

/// Meters from the player, or from the middle of the command view, where animals move and are drawn.
pub(super) const ALIVE_RANGE: f32 = 95.0;
/// What a fish keeps from the surface and from the bed.
const TOP: f32 = -0.45;
const BED: f32 = 0.40;

/// Point of the lake at the angle `a` where `lake_dist` is `share`.
fn on_lake(a: f32, share: f32) -> Vec2 {
    let dir = Vec2::from_angle(a);
    // The shore is the same share of the radius all the way out from the middle.
    let unit = LAKE + dir * 10.0;
    LAKE + dir * (10.0 * share / lake_dist(unit.x, unit.y).max(1e-3))
}

fn fish_depth(p: Vec2, wanted: f32) -> f32 {
    wanted.max(amoeba_height(p.x, p.y) + BED).min(TOP)
}

impl Wildlife {
    fn new(kind: WildlifeKind, p: Vec2, yaw: f32, phase: f32) -> Self {
        let ground = amoeba_height(p.x, p.y);
        // Each fish has its own depth, between the surface and the bed
        let y = match kind {
            WildlifeKind::Fish => fish_depth(p, TOP + (ground + BED - TOP) * (phase * 0.618).fract()),
            WildlifeKind::Insect => ground.max(0.0) + 0.8,
            _ => ground.max(-0.05),
        };
        Self { kind, pos: p, home: p, y, home_y: y, yaw, phase, pace: 0.0, alive: true, respawn: 0.0 }
    }

    /// Goes to `goal` at `speed`, turning little by little, and says how much it moved.
    fn go(&mut self, goal: Vec2, speed: f32, turn: f32, dt: f32) -> f32 {
        let d = goal - self.pos;
        if d.length_squared() < 0.04 {
            self.pace += (0.0 - self.pace) * (4.0 * dt).min(1.0);
            return 0.0;
        }
        let want = d.x.atan2(d.y);
        let gap = (want - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw += gap.clamp(-turn * dt, turn * dt);
        let step = speed * (1.0 - gap.abs() / PI).max(0.15) * dt;
        self.pos += Vec2::new(self.yaw.sin(), self.yaw.cos()) * step;
        self.pace += (1.0 - self.pace) * (4.0 * dt).min(1.0);
        step
    }
}

impl AmoebaGame {
    pub(super) fn seed_wildlife(&mut self) {
        let mut add = |kind, p: Vec2, yaw: f32, phase: f32| self.wildlife.push(Wildlife::new(kind, p, yaw, phase));
        // Fish all over the lake; the first ones, close to where the larva wakes up
        for k in 0..6 {
            let p = START + Vec2::from_angle(k as f32 * 1.05) * (4.0 + (k % 3) as f32 * 2.5);
            add(WildlifeKind::Fish, p, k as f32, k as f32 * 0.7);
        }
        for k in 0..20 {
            let a = k as f32 * 2.399;
            add(WildlifeKind::Fish, on_lake(a, 0.14 + 0.66 * ((k as f32 + 0.5) / 20.0).sqrt()), a, k as f32 * 1.3);
        }
        for k in 0..14 {
            let a = k as f32 / 14.0 * TAU + 0.15;
            add(WildlifeKind::Frog, on_lake(a, 1.02 + 0.03 * (k % 3) as f32), a, k as f32 * 1.1);
        }
        for k in 0..12 {
            let a = k as f32 / 12.0 * TAU + 0.4;
            add(WildlifeKind::Insect, on_lake(a, 1.0 + 0.05 * (k % 4) as f32), a, k as f32 * 1.9);
        }
        for k in 0..16 {
            let a = k as f32 / 16.0 * TAU + 0.27;
            let p = on_lake(a, 1.05 + 0.04 * (k % 3) as f32);
            if road_gap(p.x, p.y) > 1.0 {
                add(WildlifeKind::Plant, p, a, k as f32 * 0.4);
            }
        }
        // Two dogs around the barn, and the cattle in its corral
        for (x, z) in [(9.0, -9.0), (-10.0, -4.0)] {
            add(WildlifeKind::Dog, BARN + Vec2::new(x, z), x * 0.3, z);
        }
        let (lo, hi) = CORRAL;
        for k in 0..7 {
            let at = Vec2::new(0.2 + 0.6 * ((k as f32 * 0.618).fract()), 0.14 + 0.72 * k as f32 / 6.0);
            add(WildlifeKind::Cow, lo + (hi - lo) * at, k as f32 * 2.1, k as f32 * 3.7);
        }
    }

    /// Point around which animals are awake.
    pub(super) fn looked_at(&self) -> Vec2 {
        if self.rts { self.rts_focus } else { self.surface_actor_pos() }
    }

    pub(super) fn update_wildlife(&mut self, dt: f32, world: &World) {
        self.follow_steps(dt);
        let eye = self.looked_at();
        let time = self.elapsed;
        for w in &mut self.wildlife {
            if !w.alive {
                w.respawn -= dt;
                if w.respawn <= 0.0 && matches!(w.kind, WildlifeKind::Fish | WildlifeKind::Frog | WildlifeKind::Insect | WildlifeKind::Plant) {
                    (w.alive, w.pos, w.y) = (true, w.home, w.home_y);
                }
                continue;
            }
            if w.pos.distance_squared(eye) > ALIVE_RANGE * ALIVE_RANGE {
                continue;
            }
            let near = w.pos.distance(eye);
            match w.kind {
                WildlifeKind::Fish => {
                    let a = time * 0.32 + w.home.x * 0.7 + w.home_y;
                    let mut goal = w.home + Vec2::new(a.cos() * 5.0, (a * 1.3).sin() * 4.2);
                    let mut speed = 1.5 + 0.5 * (time * 0.8 + w.home.y).sin();
                    // They dart away from whoever comes too close, but not faster than a larva swims
                    if near < 3.0 && !self.rts {
                        goal = w.pos + (w.pos - eye).normalize_or(Vec2::X) * 3.0;
                        speed = 3.6;
                    }
                    let before = w.pos;
                    w.go(goal, speed, 3.2, dt);
                    if lake_dist(w.pos.x, w.pos.y) > 0.90 {
                        w.pos = before + (LAKE - before).normalize_or_zero() * speed * dt;
                    }
                    let depth = fish_depth(w.pos, w.home_y + (time * 0.4 + w.home.y).sin() * 0.6);
                    w.y += (depth - w.y).clamp(-1.2 * dt, 1.2 * dt);
                    w.y = fish_depth(w.pos, w.y);
                    w.phase += dt * (5.0 + speed * 3.2);
                }
                WildlifeKind::Frog => {
                    // It waits, hops and waits again
                    w.phase += dt * 2.4;
                    let hop = w.phase.sin();
                    if hop > 0.0 {
                        let a = (w.phase / TAU).floor() * 2.399 + w.home.x;
                        w.go(w.home + Vec2::from_angle(a) * 1.8, 2.0, 7.0, dt);
                    }
                    w.y = amoeba_height(w.pos.x, w.pos.y).max(-0.05) + hop.max(0.0) * 0.42;
                }
                WildlifeKind::Insect => {
                    w.phase += dt * 8.5;
                    let a = time * 1.6 + w.home.x;
                    let next = w.home + Vec2::new(a.cos() * 2.8, (a * 1.7).sin() * 2.4);
                    let d = next - w.pos;
                    if d.length_squared() > 1e-8 {
                        w.yaw = d.x.atan2(d.y);
                    }
                    w.pos = next;
                    w.y = amoeba_height(next.x, next.y).max(0.0) + 0.85 + (a * 2.3).sin() * 0.28;
                }
                WildlifeKind::Plant => w.phase += dt * 1.2,
                WildlifeKind::Dog => {
                    let a = time * 0.30 + w.home.x;
                    let rest = (time * 0.21 + w.home.y).sin() > 0.45;
                    let goal = if rest { w.pos } else { w.home + Vec2::new(a.cos() * 6.0, a.sin() * 4.5) };
                    let step = w.go(goal, 2.2, 3.0, dt);
                    w.phase += step * PI / 0.36;
                    w.pos = world.resolve_circle(w.pos, 0.35);
                    w.y = amoeba_height(w.pos.x, w.pos.y);
                }
                WildlifeKind::Cow => {
                    // Some steps to another mouthful of grass
                    let turn = ((time * 0.045 + w.home.y).floor() * 2.399 + w.home.x).sin_cos();
                    let (lo, hi) = CORRAL;
                    let goal = (w.home + Vec2::new(turn.0, turn.1) * 2.6).clamp(lo + 1.8, hi - 1.8);
                    let step = w.go(goal, 0.65, 0.8, dt);
                    w.phase += step * PI / 0.52;
                    w.pos = world.resolve_circle(w.pos, 0.7);
                    w.y = amoeba_height(w.pos.x, w.pos.y);
                }
            }
        }
    }

    /// Remembers how the Alpha and the strains have been moving, for their legs.
    fn follow_steps(&mut self, dt: f32) {
        let at = self.controlled_world_pos();
        if self.body() == Body::Alpha {
            self.steps.alpha.follow(at, draw::alpha_build(self.stage).0.step, 0.0, dt);
        }
        for (u, s) in self.units.iter().zip(self.steps.units.iter_mut()) {
            s.follow(Vec3::new(u.pos.x, u.y, u.pos.y), draw::strain_build(u.kind).0.step, u.attack_cd, dt);
        }
    }
}

/// Room for the memory of the strains: the ones over it glide without steps.
const MAX_STEPS: usize = 64;

pub(super) struct Steps {
    pub alpha: rig::Step,
    pub units: [rig::Step; MAX_STEPS],
}

impl Default for Steps {
    fn default() -> Self {
        Self { alpha: rig::Step::default(), units: [rig::Step::default(); MAX_STEPS] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn everybody_starts_and_stays_where_it_lives() {
        set_ground_profile(GroundProfile::Amoeba);
        let world = World::generate(MapId::Amoeba);
        let mut g = AmoebaGame::default();
        g.start(false);
        let check = |g: &AmoebaGame, when: &str| {
            for w in &g.wildlife {
                let (l, ground) = (lake_dist(w.pos.x, w.pos.y), amoeba_height(w.pos.x, w.pos.y));
                match w.kind {
                    WildlifeKind::Fish => assert!(l < 0.93 && w.y <= TOP && w.y >= ground.min(TOP) - 0.01, "{when}: fish at {l} {} over {ground}", w.y),
                    WildlifeKind::Frog => assert!((0.93..1.25).contains(&l), "{when}: frog at {l}"),
                    WildlifeKind::Cow => assert!(w.pos.cmpge(CORRAL.0).all() && w.pos.cmple(CORRAL.1).all(), "{when}: cow at {}", w.pos),
                    _ => assert!(w.pos.is_finite()),
                }
            }
        };
        check(&g, "at first");
        let depths = g.wildlife.iter().filter(|w| w.kind == WildlifeKind::Fish).map(|w| w.y);
        assert!(depths.clone().fold(0.0, f32::min) < -4.0 && depths.fold(-20.0, f32::max) > -1.5, "all the fish are at the same depth");
        // From the middle of the lake and from the corral
        for p in [LAKE, (CORRAL.0 + CORRAL.1) * 0.5] {
            g.pos = p;
            for _ in 0..1200 {
                g.elapsed += 0.025;
                g.update_wildlife(0.025, &world);
            }
            check(&g, "after a while");
        }
    }

    #[test]
    fn far_animals_do_not_move() {
        set_ground_profile(GroundProfile::Amoeba);
        let world = World::generate(MapId::Amoeba);
        let mut g = AmoebaGame::default();
        g.start(false);
        g.pos = Vec2::new(ARENA - 5.0, ARENA - 5.0);
        let fish = g.wildlife.iter().position(|w| w.kind == WildlifeKind::Fish).unwrap();
        let before = g.wildlife[fish].pos;
        g.elapsed = 3.0;
        g.update_wildlife(0.05, &world);
        assert_eq!(g.wildlife[fish].pos, before);
        g.pos = before + Vec2::X * 10.0;
        g.update_wildlife(0.05, &world);
        assert_ne!(g.wildlife[fish].pos, before);
    }
}
