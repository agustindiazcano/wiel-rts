//! Water of the lab: waves with the spectrum of a wind sea, a current and a whirlpool, and what
//! they do to a body. The engine draws the same surface (`wiel_engine::sea`).

use glam::{Vec2, Vec3};
use wiel_engine::sea::{Optics, Sea, Wave, Whirlpool, MAX_WAVES};

/// Fresh water, in kg per cubic meter.
pub const DENSITY: f32 = 1000.0;
/// Of real water: waves at another gravity look wrong. The physics lab uses the one of the game.
pub const GRAVITY: f32 = 9.81;
/// Length of the tallest waves in meters.
const PEAK_LENGTH: f32 = 20.0;
/// Where the wind blows to: +X, a little towards the beach.
const HEADING: f32 = 0.35;
/// How narrow the spectrum is around its peak (JONSWAP).
const PEAK_ENHANCEMENT: f32 = 3.3;
/// Pitch of a golden spiral: how much of the turning speed goes inwards.
const INWARD: f32 = 0.41;
/// Share of the turning speed that sinks at the center.
const SINK: f32 = 0.6;
/// Seconds that waves and whirlpool take to change.
const SETTLE: f32 = 1.5;

/// Whose formulas move and light the water.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Style {
    /// JONSWAP waves, a whirlpool in balance and the optics of the engine.
    #[default]
    Standard,
    /// Agustin Diaz-Cano's: golden waves with Hooke crests, his whirlpool with its geyser, and his
    /// optics with the `area` reflection.
    Golden,
    /// The same with his `sapito` reflection.
    Sapito,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::Standard, Style::Golden, Style::Sapito];

    pub fn label(self) -> &'static str {
        match self {
            Style::Standard => "STANDARD",
            Style::Golden => "DIAZ-CANO AREA",
            Style::Sapito => "DIAZ-CANO SAPITO",
        }
    }
}

const PHI: f32 = 1.618_034;
/// Radius of a whirlpool in the units of his formulas.
const DEMO_RADIUS: f32 = 14.5;
/// Strength of his whirlpool for each meter of funnel: -20 s / 1.25 at the center.
const STRENGTH: f32 = 1.25 / 20.0;
/// His geyser: how deep under calm water, how near the center, and the speeds up and out.
const GEYSER: (f32, f32, f32, f32) = (5.0, 6.0, 14.0, 4.0);

pub struct Water {
    style: Style,
    /// Shape at this moment.
    pub sea: Sea,
    /// Height of each wave when the tallest has 1 m.
    share: [f32; MAX_WAVES],
    /// Radians per second.
    speed: [f32; MAX_WAVES],
    /// Meters per second, along x and z.
    pub current: Vec2,
    /// Height of the tallest wave, and the one it goes to.
    level: f32,
    pub target_level: f32,
    pub target_depth: f32,
    /// Weather wind coupling in `[0, 1]`: scales wave height `(1 + 0.9*w)`, speed `(1 + 0.35*w)` and `+3*w` current.
    pub wind: f32,
    /// Ice freeze factor in `[0, 1]`: scales waves and flow by `(1 - frozen)`.
    pub frozen: f32,
}

/// The water around a body.
#[derive(Copy, Clone, Debug, Default)]
pub struct Wet {
    /// Height of the surface over the body.
    pub surface: f32,
    /// Away from the water, perpendicular to the surface.
    pub up: Vec3,
    pub flow: Vec3,
}

impl Default for Water {
    fn default() -> Self {
        Self::new(Style::Standard)
    }
}

impl Water {
    pub fn new(style: Style) -> Self {
        let mut water = Self {
            style,
            sea: Sea::default(),
            share: [0.0; MAX_WAVES],
            speed: [0.0; MAX_WAVES],
            current: Vec2::ZERO,
            level: 0.0,
            target_level: 0.0,
            target_depth: 0.0,
            wind: 0.0,
            frozen: 0.0,
        };
        if style != Style::Standard {
            water.golden_waves();
            return water;
        }
        // JONSWAP spectrum: S(w) = w^-5 exp(-1.25 (wp/w)^4) g^r. On a log scale the band of each wave
        // is proportional to w, so its height goes with sqrt(S w).
        let peak = std::f32::consts::TAU / PEAK_LENGTH;
        let wp = (GRAVITY * peak).sqrt();
        for i in 0..MAX_WAVES {
            let k = peak * 0.7 * 1.38f32.powi(i as i32);
            // Deep water: long waves travel faster.
            let w = (GRAVITY * k).sqrt();
            let sigma = if w <= wp { 0.07 } else { 0.09 };
            let r = (-(w - wp).powi(2) / (2.0 * (sigma * wp).powi(2))).exp();
            water.share[i] = (w.powi(-5) * (-1.25 * (wp / w).powi(4)).exp() * PEAK_ENHANCEMENT.powf(r) * w).sqrt();
            water.speed[i] = w;
            // Short waves spread wider around the wind.
            let spread = (0.45 * (1.0 + 0.35 * i as f32)).min(std::f32::consts::FRAC_PI_2);
            let heading = HEADING + ((i as f32 * 0.618_034 + 0.3).fract() - 0.5) * 2.0 * spread;
            water.sea.waves[i] = Wave { number: Vec2::from_angle(heading) * k, phase: i as f32 * 2.4, height: 0.0, pressure: 1.0 };
        }
        let top = water.share.iter().copied().fold(0.0, f32::max);
        water.share.iter_mut().for_each(|s| *s /= top);
        water
    }

    pub fn style(&self) -> Style {
        self.style
    }

    /// The same water with other formulas.
    pub fn restyle(&mut self, style: Style) {
        let old = std::mem::replace(self, Self::new(style));
        (self.current, self.level) = (old.current, old.level);
        (self.target_level, self.target_depth) = (old.target_level, old.target_depth);
        (self.wind, self.frozen) = (old.wind, old.frozen);
        for (w, o) in self.sea.whirlpools.iter_mut().zip(old.sea.whirlpools) {
            *w = Whirlpool { saturation: w.saturation, ..o };
        }
    }

    /// "Golden-ratio wave scaling": directions by the golden angle, leaning to +Z, and each wave
    /// lower, shorter, faster and sharper than the one before. The numbers of his `game.json`.
    fn golden_waves(&mut self) {
        let golden_angle = std::f32::consts::TAU * (1.0 - 1.0 / PHI);
        (self.sea.hooke, self.sea.silk) = (0.65, 0.273);
        self.sea.optics = if self.style == Style::Sapito { Optics::Sapito } else { Optics::Golden };
        self.sea.whirlpools.iter_mut().for_each(|w| w.saturation = 0.25);
        let (mut height, mut number, mut speed, mut pressure) = (1.0f32, 0.065f32, 2.1f32, 1.25f32);
        for i in 0..MAX_WAVES {
            let toward = (Vec2::from_angle(i as f32 * golden_angle) * 0.62 + Vec2::Y * 0.38).normalize();
            self.share[i] = height;
            // His phase grows with the time, so the waves run against their direction.
            self.speed[i] = -speed;
            self.sea.waves[i] = Wave { number: toward * number, phase: 0.0, height: 0.0, pressure };
            height *= 1.18 / PHI;
            number *= PHI * 0.88;
            speed *= 1.12;
            pressure *= 1.08;
        }
    }

    /// Share of the current that carries the waves.
    fn drift(&self) -> f32 {
        if self.style == Style::Standard { 1.0 } else { 0.12 }
    }

    /// Speed that his whirlpool gives to what sank too deep in its core: it is shot back up.
    pub fn geyser(&self, p: Vec3) -> Option<Vec3> {
        if self.style == Style::Standard || p.y > -GEYSER.0 {
            return None;
        }
        let w = self.sea.whirlpools.iter().find(|w| w.depth > 0.5 && Vec2::new(p.x, p.z).distance(w.at) / w.radius * DEMO_RADIUS < GEYSER.1)?;
        let out = (Vec2::new(p.x, p.z) - w.at).normalize_or_zero() * GEYSER.3;
        Some(Vec3::new(out.x, GEYSER.2 + 8.0 * w.depth * STRENGTH, out.y))
    }

    /// Effective current including wind drift (`+3 * wind` along +X) and freeze damping (`1 - frozen`).
    pub fn effective_current(&self) -> Vec2 {
        let melt = (1.0 - self.frozen.clamp(0.0, 1.0)).max(0.0);
        let wind = self.wind.clamp(0.0, 1.0);
        (self.current + Vec2::new(3.0 * wind, 0.0)) * melt
    }

    /// Moves the surface.
    pub fn advance(&mut self, dt: f32) {
        let wind = self.wind.clamp(0.0, 1.0);
        let melt = (1.0 - self.frozen.clamp(0.0, 1.0)).max(0.0);
        let speed_scale = 1.0 + 0.35 * wind;
        let height_scale = (1.0 + 0.9 * wind) * melt;
        let drift = self.effective_current() * self.drift();
        for (w, speed) in self.sea.waves.iter_mut().zip(self.speed) {
            // The current carries the waves.
            w.phase = (w.phase + (speed * speed_scale + w.number.dot(drift)) * dt).rem_euclid(std::f32::consts::TAU);
        }
        let near = 1.0 - (-dt / SETTLE * 3.0).exp();
        self.level += (self.target_level - self.level) * near;
        for (w, share) in self.sea.waves.iter_mut().zip(self.share) {
            w.height = share * self.level * height_scale;
        }
        let turn = whirl_speed(&self.sea.whirlpools[0]) / self.sea.whirlpools[0].radius.max(0.01);
        let w = &mut self.sea.whirlpools[0];
        w.depth += (self.target_depth * melt - w.depth) * near;
        if self.target_depth * melt == 0.0 && w.depth < 0.01 {
            w.depth = 0.0;
        }
        let turn = if self.style == Style::Standard { 3.0 * turn } else { 3.4 };
        w.turn = (w.turn + turn * dt).rem_euclid(std::f32::consts::TAU);
    }

    /// What the C17 kernels need to know about the water at this moment.
    #[cfg(feature = "c-kernels")]
    pub fn shape(&self) -> wiel_engine::physics::WaterShape {
        use wiel_engine::physics::{WaterShape, Whirl};
        let each = |f: fn(&Wave) -> f32| std::array::from_fn(|i| f(&self.sea.waves[i]));
        let cur = self.effective_current();
        WaterShape {
            number_x: each(|w| w.number.x),
            number_z: each(|w| w.number.y),
            phase: each(|w| w.phase),
            height: each(|w| w.height),
            pressure: each(|w| w.pressure),
            speed: self.speed,
            whirlpools: self.sea.whirlpools.map(|w| Whirl { x: w.at.x, z: w.at.y, radius: w.radius, depth: w.depth, turn: w.turn, saturation: w.saturation }),
            hooke: self.sea.hooke,
            silk: self.sea.silk,
            current: cur.to_array(),
            density: DENSITY,
            gravity: GRAVITY,
            standard: (self.style == Style::Standard) as u32,
        }
    }

    /// Shape `dt` seconds ago.
    pub fn sea_ago(&self, dt: f32) -> Sea {
        let mut sea = self.sea;
        for (w, speed) in sea.waves.iter_mut().zip(self.speed) {
            w.phase -= (speed + w.number.dot(self.current) * self.drift()) * dt;
        }
        sea
    }

    pub fn sample(&self, p: Vec3) -> Wet {
        let xz = Vec2::new(p.x, p.z);
        let s = self.sea.surface(xz);
        let mut flow = Vec3::new(self.current.x, 0.0, self.current.y);
        // Under a wave the water goes round in circles that shrink with the depth.
        let deep = (p.y - s.x).min(0.0);
        // His waves only lift: the water under them has the speed of the current.
        let rolls = self.style == Style::Standard;
        for (w, speed) in self.sea.waves.iter().zip(self.speed).filter(|(w, _)| rolls && w.height > 0.001) {
            let k = w.number.length();
            let (sin, cos) = (w.number.dot(xz) - w.phase).sin_cos();
            let v = w.height * speed * (k * deep).exp();
            let ahead = w.number / k * (sin * v);
            flow += Vec3::new(ahead.x, -cos * v, ahead.y);
        }
        for w in self.sea.whirlpools.iter().filter(|w| w.depth > 0.0) {
            flow += if rolls { whirl(w, xz) } else { golden_whirl(w, xz) };
        }
        Wet { surface: s.x, up: Vec3::new(-s.y, 1.0, -s.z).normalize(), flow }
    }
}

/// Turning speed at one radius: the one that keeps the slope of the funnel, v^2 = g r dh/dr.
fn whirl_speed(w: &Whirlpool) -> f32 {
    (GRAVITY * w.depth * 1.65 / 4.0).max(0.0).sqrt()
}

/// Water carried by a whirlpool: around, inwards and, at the center, down.
fn whirl(w: &Whirlpool, p: Vec2) -> Vec3 {
    let q = p - w.at;
    let r = q.length();
    let s = r / w.radius;
    if s >= Whirlpool::REACH {
        return Vec3::ZERO;
    }
    let out = q / r.max(1e-3);
    // Slower far away, and still at the very center.
    let v = whirl_speed(w) * w.fade(r) * (s * 3.0).min(1.0) / (s * s + 0.15).powf(0.25);
    let around = Vec2::new(-out.y, out.x) * v - out * (v * INWARD);
    let sink = whirl_speed(w) * SINK * (1.0 - s).max(0.0);
    Vec3::new(around.x, -sink, around.y)
}

/// His whirlpool: `28 s / sqrt(r)` around and, by the pitch of a golden spiral, inwards.
fn golden_whirl(w: &Whirlpool, p: Vec2) -> Vec3 {
    let q = p - w.at;
    let r = q.length();
    let rn = r / w.radius * DEMO_RADIUS;
    let around = 28.0 * w.depth * STRENGTH / (rn * rn + 32.0).sqrt().sqrt() * w.fade(r);
    let inward = around * (2.0 * PHI.ln() / std::f32::consts::PI) * 1.35;
    let out = q / (r + 0.001);
    let v = Vec2::new(-out.y, out.x) * around - out * inward;
    Vec3::new(v.x, 0.0, v.y)
}

/// 5-point wave riding (`rideWaves`): samples center, bow, stern, port, and starboard heights
/// to return `(mean_height, pitch_rad, roll_rad)` for a boat or ship hull.
pub fn ride_waves_5pt(
    center: Vec2,
    forward: Vec2,
    half_len: f32,
    half_beam: f32,
    surface: impl Fn(Vec2) -> f32,
) -> (f32, f32, f32) {
    let fwd = forward.normalize_or(Vec2::Y);
    let right = Vec2::new(fwd.y, -fwd.x);
    let hc = surface(center);
    let h_bow = surface(center + fwd * half_len);
    let h_stern = surface(center - fwd * half_len);
    let h_port = surface(center - right * half_beam);
    let h_stbd = surface(center + right * half_beam);
    let mean = (hc + h_bow + h_stern + h_port + h_stbd) * 0.2;
    let pitch = ((h_stern - h_bow) / (2.0 * half_len).max(0.1)).atan();
    let roll = ((h_port - h_stbd) / (2.0 * half_beam).max(0.1)).atan();
    (mean, pitch, roll)
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "c-kernels")]
    use glam::Vec3Swizzles;

    use super::*;

    #[test]
    fn long_waves_travel_faster_and_the_peak_is_the_tallest() {
        let mut w = Water { target_level: 0.4, ..Water::default() };
        (0..600).for_each(|_| w.advance(1.0 / 60.0));
        let tall = w.sea.waves.iter().max_by(|a, b| a.height.total_cmp(&b.height)).unwrap();
        assert!((tall.height - 0.4).abs() < 0.01);
        let length = std::f32::consts::TAU / tall.number.length();
        assert!((15.0..30.0).contains(&length), "{length} m");
        for (a, b) in w.sea.waves.iter().zip(&w.speed).zip(w.sea.waves[1..].iter().zip(&w.speed[1..])).map(|(a, b)| ((a.1 / a.0.number.length()), (b.1 / b.0.number.length()))) {
            assert!(a > b, "{a} m/s and {b} m/s");
        }
    }

    #[test]
    fn golden_waves_follow_the_ratios_of_the_original() {
        let mut w = Water::new(Style::Golden);
        w.target_level = 0.65;
        (0..900).for_each(|_| w.advance(1.0 / 60.0));
        for (a, b) in w.sea.waves.iter().zip(&w.sea.waves[1..]) {
            assert!((b.height / a.height - 1.18 / PHI).abs() < 1e-3);
            assert!((b.number.length() / a.number.length() - PHI * 0.88).abs() < 1e-3);
        }
        // Changing the style keeps the sea and the whirlpool.
        w.target_depth = 3.0;
        (0..600).for_each(|_| w.advance(1.0 / 60.0));
        w.restyle(Style::Standard);
        assert!((w.level - 0.65).abs() < 0.01 && (w.sea.whirlpools[0].depth - 3.0).abs() < 0.01);
        assert!(w.sea.hooke == 0.0 && w.sea.whirlpools[0].saturation == 0.0);
    }

    /// The surface goes up where the water under it goes up.
    #[test]
    fn the_flow_moves_the_surface() {
        let mut w = Water { target_level: 0.3, ..Water::default() };
        (0..900).for_each(|_| w.advance(1.0 / 60.0));
        for k in 0..60 {
            let p = Vec2::from_angle(k as f32) * k as f32 * 0.5;
            let before = w.sea.surface(p).x;
            let v = w.sample(Vec3::new(p.x, before, p.y)).flow.y;
            w.advance(0.01);
            let real = (w.sea.surface(p).x - before) / 0.01;
            assert!((v - real).abs() < 0.05, "{v} vs {real}");
        }
    }

    /// The kernels have their own copy of the formulas, here and in `wiel_engine::sea`.
    #[cfg(feature = "c-kernels")]
    #[test]
    fn the_kernels_see_the_same_water() {
        use wiel_engine::physics::{sample_water, Isa};
        for style in Style::ALL {
            let mut w = Water::new(style);
            (w.target_level, w.target_depth, w.current) = (0.42, 4.5, Vec2::new(1.5, -0.4));
            (w.sea.whirlpools[0].at, w.sea.whirlpools[0].radius) = (Vec2::new(6.0, -4.0), 4.5);
            (0..400).for_each(|_| w.advance(1.0 / 60.0));
            let places: Vec<Vec3> = (0..603).map(|k| (Vec2::from_angle(k as f32 * 2.4) * (k as f32).sqrt() * 1.8).extend(k as f32 % 7.0 - 5.0).xzy()).collect();
            for isa in [Isa::Scalar, Isa::Sse2, Isa::Avx2] {
                for (p, (surface, up, flow)) in places.iter().zip(sample_water(&w.shape(), isa, &places)) {
                    let real = w.sample(*p);
                    assert!((surface - real.surface).abs() < 2e-3, "{style:?} {isa:?} {p}: {surface} and {}", real.surface);
                    assert!(up.distance(real.up) < 0.02 && flow.distance(real.flow) < 5e-3, "{style:?} {isa:?} {p}: {up} {flow} and {real:?}");
                }
            }
        }
    }

    #[test]
    fn wind_amplifies_and_frozen_calms_water() {
        let mut w = Water { target_level: 0.4, wind: 0.5, ..Water::default() };
        (0..400).for_each(|_| w.advance(1.0 / 60.0));
        let top_wind = w.sea.waves[0].height;
        assert!(w.effective_current().x > 1.4);
        w.frozen = 1.0;
        (0..400).for_each(|_| w.advance(1.0 / 60.0));
        assert!(w.sea.waves[0].height < 1e-4 && top_wind > 0.1);
        assert!(w.effective_current().length() < 1e-5);
    }

    #[test]
    fn boat_rides_5pt_wave_slope() {
        // Sloped surface rising along +Z (+Y in Vec2): bow higher than stern -> negative pitch.
        let (mean, pitch, roll) = ride_waves_5pt(Vec2::ZERO, Vec2::Y, 4.0, 1.5, |p| 0.25 * p.y + 0.1 * p.x);
        assert!(mean.abs() < 1e-5);
        assert!(pitch < -0.20, "expected bow-up pitch, got {pitch}");
        assert!(roll < -0.05, "expected roll from cross-slope, got {roll}");
    }
}
