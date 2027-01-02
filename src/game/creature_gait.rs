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
}

impl CreatureGait {
    pub(super) fn new(pos: Vec2, phase: f32) -> Self {
        Self { previous: pos, cycle: (phase / std::f32::consts::TAU).rem_euclid(1.0), strength: 0.0 }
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
