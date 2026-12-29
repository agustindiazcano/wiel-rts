//! What the player sees of the body under control from its eyes: claws, tentacles, blades or hands.

use super::*;
use rig::Arc;

/// One side of what is in front of the eyes, in their space: x to the right, y up, z ahead.
struct Limb {
    /// Elbow and wrist at rest, and where the wrist gets in a blow.
    elbow: Vec3,
    wrist: Vec3,
    reach: Vec3,
    thick: f32,
    tool: MeshId,
    /// Length and width of the tool, and which way it points.
    size: f32,
    point: Vec3,
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const STALKER: Limb = Limb { elbow: v(0.42, -0.52, 0.25), wrist: v(0.30, -0.36, 0.62), reach: v(0.06, -0.14, 1.05), thick: 0.060, tool: MeshId::AmoebaFoot, size: 0.24, point: v(-0.15, 0.05, 1.0) };
const PREDATOR: Limb = Limb { elbow: v(0.58, -0.60, 0.28), wrist: v(0.42, -0.42, 0.72), reach: v(0.05, -0.16, 1.25), thick: 0.095, tool: MeshId::AmoebaFoot, size: 0.38, point: v(-0.12, 0.10, 1.0) };
const APEX: Limb = Limb { elbow: v(0.72, -0.62, 0.35), wrist: v(0.60, -0.36, 0.85), reach: v(0.18, -0.10, 1.35), thick: 0.105, tool: MeshId::AmoebaBlade, size: 1.05, point: v(-0.42, 0.22, 1.0) };
const LEAPER: Limb = Limb { elbow: v(0.38, -0.50, 0.24), wrist: v(0.27, -0.34, 0.58), reach: v(0.04, -0.10, 1.00), thick: 0.042, tool: MeshId::AmoebaFoot, size: 0.22, point: v(-0.12, 0.10, 1.0) };
const ABDUCTOR: Limb = Limb { elbow: v(0.50, -0.52, 0.35), wrist: v(0.40, -0.30, 0.75), reach: v(0.12, -0.12, 1.10), thick: 0.045, tool: MeshId::AmoebaBlade, size: 0.60, point: v(-0.35, 0.18, 1.0) };
const SPITTER: Limb = Limb { elbow: v(0.40, -0.54, 0.24), wrist: v(0.30, -0.42, 0.56), reach: v(0.12, -0.26, 0.90), thick: 0.060, tool: MeshId::AmoebaFoot, size: 0.22, point: v(-0.10, 0.05, 1.0) };
const BRUTE: Limb = Limb { elbow: v(0.75, -0.72, 0.35), wrist: v(0.58, -0.50, 0.85), reach: v(0.12, -0.18, 1.35), thick: 0.155, tool: MeshId::AmoebaFist, size: 0.22, point: v(0.0, 0.0, 1.0) };

/// Tentacles at each side of the eyes: how many, how long and how thick.
type Tentacles = (usize, f32, f32);

impl AmoebaGame {
    pub(super) fn render_own_hands(&self, renderer: &mut Renderer, camera: &TacticalCamera) {
        if !self.body_hidden() || self.view != View::First {
            return;
        }
        // From the space of the eyes to the world: x to the right, y up, z ahead
        let inv = camera.view_matrix().inverse();
        let place = Eyes { right: inv.x_axis.truncate(), up: inv.y_axis.truncate(), ahead: -inv.z_axis.truncate(), at: inv.w_axis.truncate() };
        match self.body() {
            Body::Alpha => {
                let flesh = alpha_build(self.stage).0.flesh;
                let (limb, tentacles): (Option<&Limb>, Tentacles) = match self.stage {
                    0 | 1 => (None, (3, 0.72, 0.024)),
                    2 => (Some(&STALKER), (1, 0.70, 0.026)),
                    3 => (Some(&PREDATOR), (2, 1.00, 0.036)),
                    _ => (Some(&APEX), (3, 1.15, 0.040)),
                };
                self.render_side_limbs(renderer, &place, limb, tentacles, flesh, self.steps.alpha.phase, self.steps.alpha.speed);
            }
            Body::Unit(i) => {
                let Some(u) = self.units.get(i) else { return };
                let (limb, tentacles): (&Limb, Tentacles) = match u.kind {
                    UnitKind::Leaper => (&LEAPER, (0, 0.0, 0.0)),
                    UnitKind::Abductor => (&ABDUCTOR, (2, 1.10, 0.032)),
                    UnitKind::Spitter => (&SPITTER, (1, 0.55, 0.024)),
                    UnitKind::Brute => (&BRUTE, (0, 0.0, 0.0)),
                };
                let s = self.steps.units.get(i).copied().unwrap_or_default();
                self.render_side_limbs(renderer, &place, Some(limb), tentacles, strain_build(u.kind).0.flesh, s.phase, s.speed);
            }
            Body::Host(i) => self.render_host_hands(renderer, &place, i),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_side_limbs(&self, renderer: &mut Renderer, eyes: &Eyes, limb: Option<&Limb>, (count, long, thick): Tentacles, flesh: [f32; 4], phase: f32, speed: f32) {
        let t = self.elapsed;
        let hit = rig::blow(self.strike);
        let gait = (speed / 3.0).min(1.0);
        for side in [1.0f32, -1.0] {
            let half = if side > 0.0 { 0.0 } else { PI };
            if let Some(l) = limb {
                let mine = rig::blow((self.strike * 1.2 - if side > 0.0 { 0.0 } else { 0.2 }).clamp(0.0, 1.0));
                let step = Vec3::new(0.0, (phase + half).cos() * 0.035 * gait, (phase + half).sin() * 0.09 * gait);
                let calm = Vec3::Y * ((t * 1.7 + half * 0.3).sin() * 0.008);
                let flip = |p: Vec3| Vec3::new(p.x * side, p.y, p.z);
                let elbow = eyes.world(flip(l.elbow + (l.reach - l.wrist) * mine * 0.45) + step * 0.5);
                let wrist = eyes.world(flip(l.wrist.lerp(l.reach, mine)) + step + calm);
                let start = eyes.world(flip(Vec3::new(l.elbow.x * 1.25, l.elbow.y - 0.42, l.elbow.z - 0.32)));
                for (a, b, r) in [(start, elbow, l.thick * 1.2), (elbow, wrist, l.thick)] {
                    renderer.submit_uncullable(MeshId::AmoebaLimb, InstanceRaw::new(rig::stretch(a, b, eyes.up, r), flesh));
                }
                let d = eyes.dir(flip(l.point).lerp(Vec3::new(-0.25 * side, -0.12, 1.0), mine));
                renderer.submit_uncullable(l.tool, InstanceRaw::new(rig::stretch(wrist, wrist + d * l.size, eyes.up, l.size), flesh));
            }
            for k in 0..count {
                let f = k as f32;
                // They hang at the edges of the view and close over what is ahead in a blow
                let root = Vec3::new(side * (0.46 + 0.10 * f), -0.42 + 0.26 * f * if limb.is_some() { 1.2 } else { 0.8 }, 0.34);
                let rest = Vec3::new(side * 0.10, 0.22 - 0.12 * f, 0.9);
                Arc {
                    root: eyes.world(root),
                    dir: eyes.dir(rest.lerp(Vec3::new(-side * 0.42, 0.10 - 0.16 * f, 1.0), hit)),
                    side: eyes.dir(Vec3::Y),
                    links: 7,
                    long: long * (0.80 + 0.45 * hit),
                    thick,
                    curl: -side * (0.05 + 0.10 * hit),
                    sway: 0.13 * (1.0 - 0.6 * hit),
                    time: t * (2.0 + gait * 2.0) + f * 1.6 + half * 0.6,
                }
                .each(|mesh, m| renderer.submit_uncullable(mesh, InstanceRaw::new(m, flesh)));
            }
        }
    }

    fn render_host_hands(&self, renderer: &mut Renderer, eyes: &Eyes, i: usize) {
        let Some(h) = self.humans.get(i) else { return };
        let HumanState::Infected { mutated, .. } = h.state else { return };
        let hit = rig::blow(self.strike);
        let walk = h.phase.sin() * 0.012 * (h.speed / 3.0).min(1.0);
        if mutated {
            const ARM: Limb = Limb { elbow: v(0.50, -0.54, 0.32), wrist: v(0.38, -0.34, 0.68), reach: v(0.10, -0.12, 1.05), thick: 0.085, tool: MeshId::AmoebaBlade, size: 0.85, point: v(-0.32, 0.20, 1.0) };
            let flesh = [1.05, 0.42, 0.40, 1.0];
            self.render_side_limbs(renderer, eyes, Some(&ARM), (2, 0.85, 0.028), flesh, h.phase, h.speed);
            return;
        }
        if h.role.armed() {
            // The view model has its own axes: x to the left
            let view = Mat4::from_cols((-eyes.right).extend(0.0), eyes.up.extend(0.0), eyes.ahead.extend(0.0), eyes.at.extend(1.0));
            let gun = Mat4::from_translation(Vec3::new(-0.15, -0.20 + walk, 0.40 - 0.05 * self.strike)) * Mat4::from_rotation_x(-0.05 * self.strike);
            soldier::submit_viewmodel(renderer, view, gun, h.role.weapon(), 0.0, None, h.role.outfit(h.seed), [1.0; 4]);
            return;
        }
        // Bare hands of a neighbor
        for side in [1.0f32, -1.0] {
            let elbow = eyes.world(Vec3::new(side * 0.30, -0.36 + walk * side, 0.24 + 0.20 * hit));
            let hand = eyes.world(Vec3::new(side * (0.19 - 0.10 * hit), -0.22 + 0.08 * hit - walk * side, 0.52 + 0.34 * hit));
            // The arm hangs along -Y
            let y = (elbow - hand).normalize_or(Vec3::Y);
            let x = y.cross(eyes.up).normalize_or(eyes.right);
            let m = Mat4::from_cols(x.extend(0.0), y.extend(0.0), x.cross(y).extend(0.0), elbow.extend(1.0));
            renderer.submit_uncullable(MeshId::CivicForearm, InstanceRaw::new(m, [0.10, 0.15, 0.27, 1.0]));
            renderer.submit_uncullable(MeshId::CivicHand, InstanceRaw::new(m, [0.46, 0.28, 0.20, 1.0]));
        }
    }
}

/// Axes of the eyes in the world.
struct Eyes {
    right: Vec3,
    up: Vec3,
    ahead: Vec3,
    at: Vec3,
}

impl Eyes {
    fn dir(&self, p: Vec3) -> Vec3 {
        (self.right * p.x + self.up * p.y + self.ahead * p.z).normalize_or(self.ahead)
    }

    fn world(&self, p: Vec3) -> Vec3 {
        self.at + self.right * p.x + self.up * p.y + self.ahead * p.z
    }
}
