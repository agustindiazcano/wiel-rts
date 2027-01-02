//! Distance-driven creature locomotion. The renderer ABI remains unchanged: negative gait
//! samples encode a wrapped cycle and a quantized stride envelope; positive phases are legacy.
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GaitKind {
    Rex,
    Raptor,
    Alien,
    Runner,
}

impl GaitKind {
    /// Unscaled body-local distance per stride (two steps). Keep in sync with the rig shaders.
    pub(super) fn cycle_length(self) -> f32 {
        match self {
            Self::Rex => 1.36,
            Self::Raptor => 1.42,
            Self::Alien => std::f32::consts::TAU / 2.05,
            Self::Runner => std::f32::consts::TAU / 2.55,
        }
    }

    fn full_stride_speed(self) -> f32 {
        match self {
            Self::Rex => 2.1,
            Self::Raptor => 4.2,
            Self::Alien => 4.8,
            Self::Runner => 6.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct CreatureGait {
    previous: Vec2,
    cycle: f32,
    strength: f32,
    yaw: Option<f32>,
    speed: f32,
    response: Vec2,
    rate: Vec2,
    anchors: [Option<Vec2>; 2],
    offsets: u32,
    clock: f32,
}

impl CreatureGait {
    pub(super) fn new(pos: Vec2, phase: f32) -> Self {
        Self { previous: pos, cycle: (phase / std::f32::consts::TAU).rem_euclid(1.0), strength: 0.0,
            yaw: None, speed: 0., response: Vec2::ZERO, rate: Vec2::ZERO,
            anchors: [None; 2], offsets: 0x7777, clock: phase * 1.71 }
    }

    /// Sample the resolved position once per simulation tick, including branches that return
    /// early (feeding, dodging, steering, etc.). Discontinuities are not footsteps.
    pub(super) fn advance(&mut self, pos: Vec2, scale: f32, dt: f32, kind: GaitKind, grounded: bool) {
        let world_distance = pos.distance(self.previous);
        let distance = world_distance / scale.abs().max(0.01);
        self.previous = pos;
        if !grounded || !distance.is_finite() || distance > 0.35 + 18.0 * dt {
            self.strength = 0.0;
            return;
        }
        if dt <= 0.0 { return; }
        let speed = distance / dt;
        let desired = if speed < 0.035 { 0.0 } else { (speed / kind.full_stride_speed()).sqrt().min(1.0) };
        let a = 1.0 - (-12.0 * dt).exp();
        self.strength += (desired - self.strength) * a;
        if self.strength < 0.004 { self.strength = 0.0; }
        // Decode and solve with the same quantized stride length used by the shader.
        let stride = (self.strength * 255.0).round() / 255.0;
        if stride > 0.0 && distance > 0.0 {
            // The Runner is an authored gallop, not a contact-track trot. Preserve
            // its original distance cadence instead of accelerating smaller steps.
            let span = if matches!(kind, GaitKind::Runner | GaitKind::Alien) { 1.0 } else { stride.max(0.08) };
            let travel = if kind == GaitKind::Alien { world_distance } else { distance };
            self.cycle = (self.cycle + travel / (kind.cycle_length() * span)).rem_euclid(1.0);
        }
    }

    // One critically damped response per actor. Integrate the exact constant
    // target solution so hitches cannot destabilize steering or braking.
    pub(super) fn tick(&mut self, pos: Vec2, scale: f32, dt: f32, kind: GaitKind, grounded: bool, yaw: f32) {
        if dt <= 0.0 { return; }
        let size = scale.abs().max(0.01);
        let distance = pos.distance(self.previous) / size;
        self.advance(pos, scale, dt, kind, grounded);
        if !grounded || !distance.is_finite() || distance > 0.35 + 18.0 * dt {
            *self = Self::new(pos, self.cycle * std::f32::consts::TAU);
            return;
        }
        let speed = distance / dt;
        let turn = yaw - self.yaw.replace(yaw).unwrap_or(yaw);
        let turn = (turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let (frequency, period) = match kind {
            GaitKind::Rex => (9., 5.2), GaitKind::Raptor => (16., 3.1),
            GaitKind::Alien => (12., 4.0), GaitKind::Runner => (17., 3.6),
        };
        self.clock = (self.clock + dt).rem_euclid(period * 2.);
        // Look, hold and release. The gaze cue drives the neck and thorax at rest.
        let t = self.clock / period;
        let u = t.fract();
        let scan = ((u - 0.12) * 5.).clamp(0.,1.) * ((0.83-u)*4.).clamp(0.,1.);
        let gaze = scan * if t < 1. { 0.86 } else { -0.65 };
        let target = Vec2::new((speed-self.speed)/(dt*12.), turn/(dt*3.) + gaze*(1.-self.strength))
            .clamp(Vec2::splat(-1.),Vec2::ONE);
        self.speed = speed;
        let delta = self.response-target;
        let v = self.rate + frequency*delta;
        let decay = (-frequency*dt).exp();
        self.response = target + (delta + v*dt)*decay;
        self.rate = (self.rate - frequency*dt*v)*decay;
        if !matches!(kind, GaitKind::Rex | GaitKind::Raptor) { return; }
        let (duty, z0) = if kind == GaitKind::Rex { (0.62,-0.075) } else { (0.58,-0.14) };
        let (sn,cs) = yaw.sin_cos();
        let right = Vec2::new(cs,-sn);
        let forward = Vec2::new(sn,cs);
        self.offsets = 0;
        for side in 0..2 {
            let u = (self.cycle + side as f32 * 0.5).fract();
            let mut correction = Vec2::ZERO;
            if u < duty && self.strength > 0.16 {
                let z = z0 + kind.cycle_length()*self.strength*(duty*0.5-u);
                let nominal = pos + size*(right*(side as f32*0.4-0.2)+forward*z);
                let error = (*self.anchors[side].get_or_insert(nominal)-nominal)/size;
                let release = ((duty-u)/0.10).clamp(0.,1.);
                correction = Vec2::new(error.dot(right),error.dot(forward)).clamp_length_max(0.07)*release;
            } else { self.anchors[side] = None; }
            let quant = |v:f32| (7. + 100.*v).round().clamp(0.,14.) as u32;
            self.offsets |= (quant(correction.x) | (quant(correction.y)<<4)) << (side*8);
        }
    }

    // Only sent on the negative-phase branch. The fixed exponent prefix keeps
    // all bit patterns finite and distinct from untouched action states.
    pub(super) fn dynamics(&self) -> f32 {
        let q = |v:f32| (31.+31.*v).round().clamp(0.,62.) as u32;
        f32::from_bits(0x40000000 | self.offsets | (q(self.response.x)<<16) | (q(self.response.y)<<22))
    }

    pub(super) fn packed(self) -> f32 { pack(self.cycle, self.strength) }
}

/// Fractional part: cycle in [0, 1). Integer part: strength in 256 levels, plus one.
/// A small guard prevents rounding the fractional part into the next strength bucket.
pub(super) fn pack(cycle: f32, strength: f32) -> f32 {
    -(1.0 + (strength.clamp(0.0, 1.0) * 255.0).round() + cycle.rem_euclid(1.0).min(0.99995))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unpack(sample: f32) -> (f32, f32) {
        ((-sample).fract(), ((-sample).floor() - 1.0) / 255.0)
    }

    #[test]
    fn creature_response_wraps_yaw_and_clears_contacts_on_teleport() {
        let mut g = CreatureGait::new(Vec2::ZERO, 0.);
        for i in 0..100 {
            g.tick(Vec2::Y*i as f32*0.04,1.,0.02,GaitKind::Rex,true,if i<50 {3.141} else {-3.141});
            assert!(g.dynamics().is_finite() && g.response.abs().max_element() <= 1.001);
        }
        assert!(g.anchors.iter().any(Option::is_some));
        g.tick(Vec2::ZERO,1.,0.02,GaitKind::Rex,true,0.);
        assert_eq!(g.anchors,[None;2]);
        assert_eq!(g.response,Vec2::ZERO);
    }

    #[test]
    fn packed_cycle_never_spills_into_strength() {
        for strength in 0..=255 {
            for cycle in [0.0, 0.12345, 0.5, 0.9999999] {
                let (c, s) = unpack(pack(cycle, strength as f32 / 255.0));
                assert!((s * 255.0 - strength as f32).abs() < 0.001);
                assert!((c - cycle).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn no_distance_means_no_steps_and_envelope_settles() {
        let mut g = CreatureGait::new(Vec2::ZERO, 0.0);
        for i in 1..=120 {
            g.advance(Vec2::Y * i as f32 / 30.0, 2.0, 1.0 / 60.0, GaitKind::Rex, true);
        }
        let cycle = g.cycle;
        for _ in 0..120 { g.advance(Vec2::Y * 4.0, 2.0, 1.0 / 60.0, GaitKind::Rex, true); }
        assert_eq!(g.cycle, cycle);
        assert_eq!(unpack(g.packed()).1, 0.0);
    }

    #[test]
    fn runner_keeps_original_gallop_cadence() {
        let mut g = CreatureGait::new(Vec2::ZERO, 0.0);
        let dt = 1.0 / 60.0;
        for i in 1..=60 {
            g.advance(Vec2::Y * i as f32 * dt * 2.0, 1.0, dt, GaitKind::Runner, true);
        }
        assert!((g.cycle - 2.0 * 2.55 / std::f32::consts::TAU).abs() < 0.0002);
    }

    #[test]
    fn phase_uses_scaled_distance_and_rejects_teleports() {
        let mut g = CreatureGait::new(Vec2::ZERO, 0.0);
        g.strength = 1.0;
        let distance = 0.12;
        g.advance(Vec2::Y * distance, 2.0, 0.01, GaitKind::Rex, true);
        assert!((g.cycle - distance / (2.0 * GaitKind::Rex.cycle_length())).abs() < 1e-6);
        let cycle = g.cycle;
        g.advance(Vec2::Y * 100.0, 2.0, 0.01, GaitKind::Rex, true);
        assert_eq!(g.cycle, cycle);
        assert_eq!(g.strength, 0.0);
    }
}
