//! Embedded samples and procedural effects, prepared at startup. Nothing is loaded from disk.

use std::f32::consts::{PI, TAU};

use wiel_engine::audio::{Bank, RATE};

/// One-shot sounds, in bank order.
#[repr(usize)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Sfx {
    Pistol,
    Smg,
    Rifle,
    M249,
    Reload,
    HitFlesh,
    HitMetal,
    HitWall,
    Hurt,
    Dash,
    StepDirt,
    StepHard,
    ZombieIdle,
    ZombieAttack,
    ZombieDeath,
    XenoIdle,
    XenoAttack,
    XenoDeath,
    BeastIdle,
    BeastAttack,
    BeastDeath,
    MachineIdle,
    MachineAttack,
    MachineDeath,
    Boom,
    Thunder,
    Click,
    /// Motion tracker contact.
    Blip,
    /// Bolt of the plasma rifle.
    Plasma,
    StepSnow,
    StepSand,
    StepWater,
    StepMetal,
    Shotgun,
    Sniper,
    Rocket,
    Rotor,
    Jet,
    Ambulance,
    HitWood,
    StepWood,
    RotorTakeoff,
    JetTakeoff,
    RotorCrash,
    JetCrash,
    Missile,
    Launcher,
    Revolver,
    BattleRifle,
    Colt,
    Heavy,
    Ignition,
    City,
    Hive,
    Police,
    Underwater,
    /// Instruments of the bars and discos, see `sound/club.rs`.
    Kick,
    Hat,
    Clap,
    Bass,
    Stab,
    /// A pane that breaks.
    Glass,
}

impl Sfx {
    pub const ALL: [Sfx; 62] = [
        Self::Pistol,
        Self::Smg,
        Self::Rifle,
        Self::M249,
        Self::Reload,
        Self::HitFlesh,
        Self::HitMetal,
        Self::HitWall,
        Self::Hurt,
        Self::Dash,
        Self::StepDirt,
        Self::StepHard,
        Self::ZombieIdle,
        Self::ZombieAttack,
        Self::ZombieDeath,
        Self::XenoIdle,
        Self::XenoAttack,
        Self::XenoDeath,
        Self::BeastIdle,
        Self::BeastAttack,
        Self::BeastDeath,
        Self::MachineIdle,
        Self::MachineAttack,
        Self::MachineDeath,
        Self::Boom,
        Self::Thunder,
        Self::Click,
        Self::Blip,
        Self::Plasma,
        Self::StepSnow,
        Self::StepSand,
        Self::StepWater,
        Self::StepMetal,
        Self::Shotgun,
        Self::Sniper,
        Self::Rocket,
        Self::Rotor,
        Self::Jet,
        Self::Ambulance,
        Self::HitWood,
        Self::StepWood,
        Self::RotorTakeoff,
        Self::JetTakeoff,
        Self::RotorCrash,
        Self::JetCrash,
        Self::Missile,
        Self::Launcher,
        Self::Revolver,
        Self::BattleRifle,
        Self::Colt,
        Self::Heavy,
        Self::Ignition,
        Self::City,
        Self::Hive,
        Self::Police,
        Self::Underwater,
        Self::Kick,
        Self::Hat,
        Self::Clap,
        Self::Bass,
        Self::Stab,
        Self::Glass,
    ];
}

/// Continuous sounds, in bank order.
#[repr(usize)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Loop {
    Wind, Watch, Dread, Storm, Siege, Engine, Flame, Surf,
}

impl Loop {
    pub const ALL: [Loop; 8] = [Self::Wind, Self::Watch, Self::Dread, Self::Storm, Self::Siege, Self::Engine, Self::Flame, Self::Surf];
}

// Mono PCM16 at 24 kHz. Interpolate once when the mixer bank is built.
macro_rules! pcm {
    ($name:literal) => {
        include_bytes!(concat!("../../../assets/audio/", $name, ".pcm"))
    };
}

fn samples(bytes: &[u8]) -> Vec<f32> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut previous = 0.0;
    for pair in bytes.chunks_exact(2) {
        let x = i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0;
        out.extend([(previous + x) * 0.5, x]);
        previous = x;
    }
    out
}

use crate::game::squad::Say;

/// Calls with a recorded voice, the first ones of `Say`: the rest only show their text.
pub const RADIO: [(Say, &[u8]); 26] = [
    (Say::Contact, pcm!("radio00")),
    (Say::Moving, pcm!("radio01")),
    (Say::Suppressing, pcm!("radio02")),
    (Say::Reloading, pcm!("radio03")),
    (Say::CoveringYou, pcm!("radio04")),
    (Say::BehindYou, pcm!("radio05")),
    (Say::TakingFire, pcm!("radio06")),
    (Say::FallingBack, pcm!("radio07")),
    (Say::FragOut, pcm!("radio08")),
    (Say::Grenade, pcm!("radio09")),
    (Say::Stacking, pcm!("radio10")),
    (Say::Stacked, pcm!("radio11")),
    (Say::Breaching, pcm!("radio12")),
    (Say::RoomClear, pcm!("radio13")),
    (Say::NoCover, pcm!("radio14")),
    (Say::Advancing, pcm!("radio15")),
    (Say::ManDown, pcm!("radio16")),
    (Say::OnMyWay, pcm!("radio17")),
    (Say::Clear, pcm!("radio18")),
    (Say::Quiet, pcm!("radio19")),
    (Say::Spotted, pcm!("radio20")),
    (Say::Dragging, pcm!("radio21")),
    (Say::Carrying, pcm!("radio22")),
    (Say::Aboard, pcm!("radio23")),
    (Say::Shock, pcm!("radio24")),
    (Say::Raised, pcm!("radio25")),
];

fn radio(bytes: &[u8]) -> Vec<f32> {
    let mut v = samples(bytes);
    let (mut low, mut high) = (Filter::default(), Filter::default());
    for x in &mut v {
        *x = (low.low(high.high(*x, 240.0), 3700.0) * 2.2).tanh();
    }
    finish(v)
}

// The order within each group is shared by playback and the sandbox exporter.
pub const PEOPLE: usize = Sfx::ALL.len() + RADIO.len();
pub const ALERTS: usize = PEOPLE + 4 * 16;
pub const ALARMS: usize = ALERTS + 14;
pub const MONSTERS: usize = ALARMS + 6;
pub const CLIPS: &[(&str, &[u8])] = &[
    ("man00", pcm!("man00")),
    ("man01", pcm!("man01")),
    ("man02", pcm!("man02")),
    ("man03", pcm!("man03")),
    ("man04", pcm!("man04")),
    ("man05", pcm!("man05")),
    ("man06", pcm!("man06")),
    ("man07", pcm!("man07")),
    ("man08", pcm!("man08")),
    ("man09", pcm!("man09")),
    ("man10", pcm!("man10")),
    ("man11", pcm!("man11")),
    ("man12", pcm!("man12")),
    ("man13", pcm!("man13")),
    ("man14", pcm!("man14")),
    ("man15", pcm!("man15")),
    ("woman00", pcm!("woman00")),
    ("woman01", pcm!("woman01")),
    ("woman02", pcm!("woman02")),
    ("woman03", pcm!("woman03")),
    ("woman04", pcm!("woman04")),
    ("woman05", pcm!("woman05")),
    ("woman06", pcm!("woman06")),
    ("woman07", pcm!("woman07")),
    ("woman08", pcm!("woman08")),
    ("woman09", pcm!("woman09")),
    ("woman10", pcm!("woman10")),
    ("woman11", pcm!("woman11")),
    ("woman12", pcm!("woman12")),
    ("woman13", pcm!("woman13")),
    ("woman14", pcm!("woman14")),
    ("woman15", pcm!("woman15")),
    ("doctor00", pcm!("doctor00")),
    ("doctor01", pcm!("doctor01")),
    ("doctor02", pcm!("doctor02")),
    ("doctor03", pcm!("doctor03")),
    ("doctor04", pcm!("doctor04")),
    ("doctor05", pcm!("doctor05")),
    ("doctor06", pcm!("doctor06")),
    ("doctor07", pcm!("doctor07")),
    ("doctor08", pcm!("doctor08")),
    ("doctor09", pcm!("doctor09")),
    ("doctor10", pcm!("doctor10")),
    ("doctor11", pcm!("doctor11")),
    ("doctor12", pcm!("doctor12")),
    ("doctor13", pcm!("doctor13")),
    ("doctor14", pcm!("doctor14")),
    ("doctor15", pcm!("doctor15")),
    ("researcher00", pcm!("researcher00")),
    ("researcher01", pcm!("researcher01")),
    ("researcher02", pcm!("researcher02")),
    ("researcher03", pcm!("researcher03")),
    ("researcher04", pcm!("researcher04")),
    ("researcher05", pcm!("researcher05")),
    ("researcher06", pcm!("researcher06")),
    ("researcher07", pcm!("researcher07")),
    ("researcher08", pcm!("researcher08")),
    ("researcher09", pcm!("researcher09")),
    ("researcher10", pcm!("researcher10")),
    ("researcher11", pcm!("researcher11")),
    ("researcher12", pcm!("researcher12")),
    ("researcher13", pcm!("researcher13")),
    ("researcher14", pcm!("researcher14")),
    ("researcher15", pcm!("researcher15")),
    ("system00", pcm!("system00")),
    ("system01", pcm!("system01")),
    ("system02", pcm!("system02")),
    ("system03", pcm!("system03")),
    ("system04", pcm!("system04")),
    ("system05", pcm!("system05")),
    ("system06", pcm!("system06")),
    ("system07", pcm!("system07")),
    ("system08", pcm!("system08")),
    ("system09", pcm!("system09")),
    ("system10", pcm!("system10")),
    ("system11", pcm!("system11")),
    ("system12", pcm!("system12")),
    ("system13", pcm!("system13")),
    ("facility00", pcm!("facility00")),
    ("facility01", pcm!("facility01")),
    ("facility02", pcm!("facility02")),
    ("facility03", pcm!("facility03")),
    ("facility04", pcm!("facility04")),
    ("facility05", pcm!("facility05")),
    ("undead0", pcm!("undead0")),
    ("undead1", pcm!("undead1")),
    ("undead3", pcm!("undead3")),
    ("snarl", pcm!("snarl")),
    ("ragged", pcm!("ragged")),
    ("undead2", pcm!("undead2")),
    ("undead4", pcm!("undead4")),
    ("howl", pcm!("howl")),
    ("predator0", pcm!("predator0")),
    ("predator3", pcm!("predator3")),
    ("chitter", pcm!("chitter")),
    ("predator1", pcm!("predator1")),
    ("predator4", pcm!("predator4")),
    ("predator2", pcm!("predator2")),
    ("predator5", pcm!("predator5")),
    ("RadioRoomClear", pcm!("radio13")),
    ("RadioBreaching", pcm!("radio12")),
    ("RadioStacked", pcm!("radio11")),
    ("RadioStacking", pcm!("radio10")),
    ("RadioGrenade", pcm!("radio09")),
    ("RadioFragOut", pcm!("radio08")),
    ("RadioFallingBack", pcm!("radio07")),
];

pub fn build() -> Bank {
    let shots = Sfx::ALL.into_iter().map(shot).chain(RADIO.iter().map(|(_, b)| radio(b)))
        .chain(CLIPS.iter().map(|(_, b)| finish(samples(b)))).collect();
    Bank { shots, loops: Loop::ALL.map(looped).into() }
}

struct Noise(u32);

impl Noise {
    /// White noise, -1..1.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }
}

/// State variable filter (Simper). Stable while its cutoff moves.
#[derive(Default, Copy, Clone)]
struct Filter {
    a: f32,
    b: f32,
}

impl Filter {
    /// Returns (low, band, high). The band output has unit gain at the cutoff.
    fn step(&mut self, x: f32, cutoff: f32, q: f32) -> (f32, f32, f32) {
        let g = (PI * cutoff.clamp(10.0, RATE * 0.45) / RATE).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * (self.a + g * v3);
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v2, v1 * k, x - k * v1 - v2)
    }

    fn low(&mut self, x: f32, cutoff: f32) -> f32 {
        self.step(x, cutoff, 0.707).0
    }

    fn band(&mut self, x: f32, cutoff: f32, q: f32) -> f32 {
        self.step(x, cutoff, q).1
    }

    fn high(&mut self, x: f32, cutoff: f32) -> f32 {
        self.step(x, cutoff, 0.707).2
    }
}

/// Oscillator phase, 0..1.
#[derive(Default)]
struct Osc(f32);

impl Osc {
    fn step(&mut self, hz: f32) -> f32 {
        self.0 = (self.0 + hz / RATE).fract();
        self.0
    }

    fn sine(&mut self, hz: f32) -> f32 {
        (self.step(hz) * TAU).sin()
    }

    fn saw(&mut self, hz: f32) -> f32 {
        self.step(hz) * 2.0 - 1.0
    }
}

fn render(seconds: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..(seconds * RATE) as usize).map(|i| f(i as f32 / RATE)).collect()
}

/// Exponential decay that starts at `at` and loses 63% every `life` seconds.
fn decay(t: f32, at: f32, life: f32) -> f32 {
    if t < at { 0.0 } else { (-(t - at) / life).exp() }
}

/// Straight line from `a` to `b` over 0..1.
fn slide(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k.clamp(0.0, 1.0)
}

/// Rises over `attack` and falls over the last `release` seconds of `len`.
fn swell(t: f32, len: f32, attack: f32, release: f32) -> f32 {
    (t / attack).min(1.0) * ((len - t) / release).clamp(0.0, 1.0)
}

/// Removes the offset, fades the last 5 ms and scales the peak to 0.9.
fn finish(mut v: Vec<f32>) -> Vec<f32> {
    let mut dc = Filter::default();
    v.iter_mut().for_each(|s| *s = dc.high(*s, 25.0));
    let fade = (0.005 * RATE) as usize;
    let len = v.len();
    for (i, s) in v[len - fade..].iter_mut().enumerate() {
        *s *= 1.0 - (i + 1) as f32 / fade as f32;
    }
    let peak = v.iter().fold(1e-6_f32, |m, s| m.max(s.abs()));
    v.iter_mut().for_each(|s| *s *= 0.9 / peak);
    v
}

/// Crossfades the end of `v` into its start, so it repeats without a seam, and levels its power.
fn seamless(mut v: Vec<f32>, fade_seconds: f32) -> Vec<f32> {
    let fade = (fade_seconds * RATE) as usize;
    let len = v.len() - fade;
    for i in 0..fade {
        let k = i as f32 / fade as f32;
        // Equal power: both ends are uncorrelated.
        v[i] = v[i] * k.sqrt() + v[len + i] * (1.0 - k).sqrt();
    }
    v.truncate(len);
    let rms = (v.iter().map(|s| s * s).sum::<f32>() / len as f32).sqrt().max(1e-6);
    let peak = v.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    let scale = (0.2 / rms).min(0.95 / peak);
    v.iter_mut().for_each(|s| *s *= scale);
    v
}

struct Gun {
    seed: u32,
    /// Lowest pitch of the muzzle thump.
    body: f32,
    /// Life of the blast, in seconds.
    blast: f32,
    /// Cutoff the blast starts from: higher is sharper.
    bright: f32,
    /// Level of the echo that comes back from the field.
    tail: f32,
    len: f32,
}

fn gun(g: Gun) -> Vec<f32> {
    let mut n = Noise(g.seed);
    let (mut crack, mut blast, mut rumble, mut bolt, mut echo) =
        (Filter::default(), Filter::default(), Filter::default(), Filter::default(), Filter::default());
    let mut thump = Osc::default();
    finish(render(g.len, |t| {
        let w = n.next();
        let snap = crack.high(w, 2200.0) * decay(t, 0.0, 0.006) * 1.6;
        let burst = blast.low(w, 350.0 + g.bright * decay(t, 0.0, g.blast * 0.6)) * decay(t, 0.0, g.blast) * 5.0;
        let low = rumble.low(w, 320.0) * decay(t, 0.0, g.blast * 2.2) * 2.4;
        let punch = thump.sine(g.body + 170.0 * decay(t, 0.0, 0.014)) * decay(t, 0.0, 0.040) * 0.7;
        let action = bolt.band(w, 3400.0, 6.0) * decay(t, 0.036, 0.008) * 0.5;
        // Reflections from the field, darker than the shot.
        let back = decay(t, 0.075, 0.07) + 0.6 * decay(t, 0.16, 0.12) + 0.35 * decay(t, 0.27, 0.16);
        let field = echo.low(w, 900.0) * back * g.tail;
        ((snap + burst + low + punch) * 1.5).tanh() + action + field
    }))
}

struct Voice {
    seed: u32,
    len: f32,
    /// Pitch at the start, middle and end.
    pitch: [f32; 3],
    /// Resonances of the throat in Hz.
    throat: [f32; 3],
    /// Share of breath in the source.
    breath: f32,
    /// Speed and depth of the growl.
    growl: (f32, f32),
    attack: f32,
    release: f32,
}

/// Creature voice: a rough pulse and breath through three resonances.
fn voice(v: Voice) -> Vec<f32> {
    let mut n = Noise(v.seed);
    let (mut cord, mut sub, mut beat) = (Osc::default(), Osc::default(), Osc::default());
    let mut throat = [Filter::default(); 3];
    let (mut wobble, mut air) = (Filter::default(), Filter::default());
    finish(render(v.len, |t| {
        let k = t / v.len;
        let w = n.next();
        let base = if k < 0.5 { slide(v.pitch[0], v.pitch[1], k * 2.0) } else { slide(v.pitch[1], v.pitch[2], k * 2.0 - 1.0) };
        // Slow random drift keeps the pitch from sounding electronic.
        let hz = base * (1.0 + wobble.low(w, 14.0) * 5.0).clamp(0.6, 1.6);
        let source = (cord.saw(hz) + 0.6 * sub.saw(hz * 0.5)) * (1.0 - v.breath) + air.high(w, 500.0) * v.breath * 1.4;
        let rough = 1.0 - v.growl.1 * (0.5 + 0.5 * beat.sine(v.growl.0 * (1.0 + 0.3 * (k * 9.0).sin())));
        // The mouth opens and closes once.
        let open = 0.85 + 0.35 * (k * PI).sin();
        let mut out = 0.0;
        for (i, f) in throat.iter_mut().enumerate() {
            out += f.band(source, v.throat[i] * open, 5.0) * [1.0, 0.7, 0.4][i];
        }
        (out * rough * 2.2).tanh() * swell(t, v.len, v.attack, v.release)
    }))
}

struct Servo {
    seed: u32,
    len: f32,
    pitch: [f32; 2],
    /// Level of the electric crackle.
    sparks: f32,
}

/// Machine voice: a detuned motor with metallic sidebands.
fn servo(s: Servo) -> Vec<f32> {
    let mut n = Noise(s.seed);
    let (mut a, mut b, mut ring) = (Osc::default(), Osc::default(), Osc::default());
    let (mut tone, mut spark) = (Filter::default(), Filter::default());
    let mut arc = 0.0_f32;
    finish(render(s.len, |t| {
        let k = t / s.len;
        let w = n.next();
        let hz = slide(s.pitch[0], s.pitch[1], k * (2.0 - k));
        let motor = (a.saw(hz) + b.saw(hz * 1.507)) * (0.6 + 0.4 * ring.sine(hz * 2.76));
        // Rare impulses that ring for a moment.
        arc = if w > 0.9985 { 1.0 } else { arc * 0.9985 };
        let crackle = spark.band(n.next(), 3200.0, 1.0) * arc * s.sparks;
        (tone.low(motor, 700.0 + hz * 3.0) * 0.8 + crackle * 1.5) * swell(t, s.len, 0.02, s.len * 0.45)
    }))
}

fn step(seed: u32, thud: f32, scrape_hz: f32, scrape: f32, click: f32) -> Vec<f32> {
    let mut n = Noise(seed);
    let (mut body, mut grit, mut heel) = (Osc::default(), Filter::default(), Filter::default());
    finish(render(0.2, |t| {
        let w = n.next();
        // Heel first, then the sole.
        let sole = decay(t, 0.0, 0.018) + 0.7 * decay(t, 0.055, 0.03);
        body.sine(thud) * decay(t, 0.0, 0.020) * 0.35
            + grit.band(w, scrape_hz, 0.8) * sole * scrape * 3.0
            + heel.high(w, 3000.0) * decay(t, 0.0, 0.003) * click
    }))
}

fn bed(mut data: Vec<f32>, fade: f32) -> Vec<f32> {
    let len = data.len() as f32 / RATE;
    for (i, x) in data.iter_mut().enumerate() {
        *x *= swell(i as f32 / RATE, len, fade, fade).sqrt();
    }
    finish(data)
}

fn overlay(mut body: Vec<f32>, layer: Vec<f32>, gain: f32) -> Vec<f32> {
    body.resize(body.len().max(layer.len()), 0.0);
    for (x, y) in body.iter_mut().zip(layer) { *x += gain * y; }
    finish(body)
}

fn shot(sfx: Sfx) -> Vec<f32> {
    match sfx {
        Sfx::City => {
            let mut n = Noise(227);
            let mut mains: [Osc; 3] = Default::default();
            let (mut traffic, mut air) = (Filter::default(), Filter::default());
            bed(render(10.0, |t| {
                let w = n.next();
                let pass = 0.7 + 0.3 * (t * TAU / 9.0).sin();
                // Neon transformers over distant traffic.
                let neon = (mains[0].sine(100.0) + 0.5 * mains[1].sine(200.0) + 0.3 * mains[2].sine(300.0)) * 0.07;
                traffic.low(w, 260.0) * pass * 2.0 + air.band(w, 800.0, 0.7) * 0.35 + neon
            }), 1.0)
        }
        Sfx::Hive => {
            let mut n = Noise(223);
            let mut hum: [Osc; 4] = Default::default();
            let (mut breath, mut drip) = (Filter::default(), Filter::default());
            let (mut ring, mut pitch) = (0.0_f32, 900.0_f32);
            bed(render(11.0, |t| {
                let w = n.next();
                let slow = 0.5 + 0.5 * (t * TAU / 5.0).sin();
                let drone = hum[0].sine(43.0) + 0.7 * hum[1].sine(57.5) * slow + 0.35 * hum[2].sine(86.6) * (1.0 - slow);
                // Wet clicks at random moments and pitches.
                if w > 0.99996 {
                    ring = 1.0;
                    pitch = 700.0 + 900.0 * n.next().abs();
                }
                ring *= 0.9992;
                drone * 0.12 + hum[3].saw(86.0) * 0.05 * slow + breath.band(w, 330.0 + 260.0 * slow, 1.5) * (0.4 + slow) * 1.6 + drip.band(w, pitch, 14.0) * ring * 1.2
            }), 1.0)
        }
        Sfx::Police => {
            let mut o = Osc::default();
            let mut horn = Filter::default();
            // One wail per second: the loop holds two, and the fade hides the phase jump.
            bed(render(2.25, |t| {
                let wail = 0.5 - 0.5 * (t * TAU).cos();
                horn.band((o.sine(620.0 + 620.0 * wail) * 2.0).tanh(), 1100.0, 1.2)
            }), 0.25)
        }
        Sfx::StepWood => shot(Sfx::StepHard),
        Sfx::HitWood => shot(Sfx::HitWall),
        Sfx::Underwater => bed(samples(&pcm!("depth")[..72_000]), 0.25),
        Sfx::JetTakeoff => finish(samples(pcm!("jet_launch"))),
        Sfx::RotorTakeoff => {
            let mut blades = samples(pcm!("rotor"));
            for (i, x) in blades.iter_mut().enumerate() {
                *x *= slide(0.1, 1.0, i as f32 / RATE);
            }
            overlay(samples(pcm!("jet_launch")), blades, 1.5)
        }
        Sfx::JetCrash => overlay(samples(pcm!("dive")), samples(pcm!("wreck")), 0.8),
        Sfx::RotorCrash => overlay(samples(pcm!("wreck")), samples(pcm!("rotor")), 0.8),
        Sfx::Missile => {
            let mut n = Noise(309);
            let mut air = Filter::default();
            let mut motor = Osc::default();
            finish(render(1.8, |t| {
                let f = slide(580.0, 1800.0, t * 2.3);
                (air.band(n.next(), f, 0.65) + 0.05 * motor.sine(f)) * decay(t, 0.0, 0.46)
            }))
        }
        Sfx::Ignition => {
            let mut n = Noise(311);
            let mut gust = Filter::default();
            finish(render(0.4, |t| gust.low(n.next(), 450.0 + 4800.0 * decay(t, 0.0, 0.04)) * decay(t, 0.0, 0.16)))
        }
        Sfx::Launcher => gun(Gun { seed: 313, body: 83.0, blast: 0.08, bright: 1250.0, tail: 0.35, len: 0.46 }),
        Sfx::Revolver => overlay(gun(Gun { seed: 317, body: 67.0, blast: 0.064, bright: 7600.0, tail: 0.91, len: 1.1 }), samples(pcm!("report")), 0.64),
        Sfx::Colt => gun(Gun { seed: 331, body: 80.0, blast: 0.04, bright: 3900.0, tail: 0.55, len: 0.7 }),
        Sfx::BattleRifle => gun(Gun { seed: 337, body: 62.0, blast: 0.055, bright: 8700.0, tail: 0.88, len: 1.15 }),
        Sfx::Heavy => gun(Gun { seed: 347, body: 46.0, blast: 0.075, bright: 6200.0, tail: 1.1, len: 1.25 }),
        Sfx::StepSnow => step(271, 92.0, 2700.0, 1.45, 0.08),
        Sfx::StepSand => step(277, 75.0, 1150.0, 1.35, 0.02),
        Sfx::StepMetal => {
            let mut v = step(281, 175.0, 2400.0, 0.65, 1.1);
            for (i, x) in v.iter_mut().enumerate() {
                let t = i as f32 / RATE;
                *x += 0.15 * ((TAU * 465.0 * t).sin() + (TAU * 744.0 * t).sin()) * decay(t, 0.0, 0.05);
            }
            finish(v)
        }
        Sfx::StepWater => {
            let mut n = Noise(283);
            let (mut splash, mut drop) = (Filter::default(), Osc::default());
            finish(render(0.38, |t| {
                let wash = splash.band(n.next(), 500.0 + 3900.0 * t, 0.65);
                wash * (decay(t, 0.0, 0.055) + 0.42 * decay(t, 0.10, 0.08))
                    + 0.08 * drop.sine(350.0 + 2500.0 * t) * decay(t, 0.08, 0.04)
            }))
        }
        Sfx::Shotgun => finish(samples(pcm!("shotgun"))),
        Sfx::Sniper => gun(Gun { seed: 293, body: 54.0, blast: 0.068, bright: 9500.0, tail: 1.2, len: 1.5 }),
        Sfx::Rocket => {
            let mut n = Noise(307);
            let mut exhaust = Filter::default();
            finish(render(0.94, |t| {
                exhaust.low(n.next(), 420.0 + 3400.0 * decay(t, 0.0, 0.21)) * decay(t, 0.0, 0.28)
            }))
        }
        Sfx::Rotor => finish(samples(pcm!("rotor"))),
        Sfx::Jet => finish(samples(pcm!("jet"))),
        Sfx::Ambulance => {
            let mut horn = Osc::default();
            finish(render(1.5, |t| {
                let note = if t < 0.625 { 960.0 } else { 720.0 };
                horn.sine(note) * swell(t, 1.5, 0.25, 0.25)
            }))
        }
        Sfx::Pistol => gun(Gun { seed: 11, body: 95.0, blast: 0.030, bright: 5200.0, tail: 0.50, len: 0.60 }),
        Sfx::Smg => gun(Gun { seed: 23, body: 115.0, blast: 0.022, bright: 6200.0, tail: 0.32, len: 0.45 }),
        Sfx::Rifle => gun(Gun { seed: 37, body: 72.0, blast: 0.045, bright: 7000.0, tail: 0.75, len: 0.80 }),
        Sfx::M249 => gun(Gun { seed: 41, body: 58.0, blast: 0.052, bright: 5000.0, tail: 0.60, len: 0.70 }),
        Sfx::Reload => {
            let mut n = Noise(53);
            let (mut metal, mut slide_) = (Filter::default(), Filter::default());
            finish(render(0.85, |t| {
                let w = n.next();
                // Magazine out, magazine in, bolt back and forward.
                let clicks = 0.6 * decay(t, 0.02, 0.012) + decay(t, 0.42, 0.016) + 0.7 * decay(t, 0.66, 0.010) + decay(t, 0.75, 0.014);
                let drag = if (0.66..0.75).contains(&t) { 0.12 } else { 0.0 };
                metal.band(w, 2600.0, 4.0) * clicks + slide_.band(w, 1500.0, 1.5) * drag
            }))
        }
        Sfx::HitFlesh => {
            let mut n = Noise(61);
            let (mut wet, mut body) = (Filter::default(), Filter::default());
            finish(render(0.18, |t| {
                let w = n.next();
                body.low(w, 420.0) * decay(t, 0.0, 0.030) * 3.0 + wet.band(w, 1500.0 - 4500.0 * t, 2.5) * decay(t, 0.008, 0.035)
            }))
        }
        Sfx::Glass => {
            let mut n = Noise(173);
            let (mut crack, mut rain) = (Filter::default(), Filter::default());
            let mut modes: [Osc; 14] = Default::default();
            finish(render(0.95, |t| {
                // The crack, and then the pieces that ring one by one as they land.
                let w = n.next();
                let ring: f32 = modes.iter_mut().enumerate()
                    .map(|(i, o)| {
                        let k = i as f32;
                        o.sine(2300.0 + 613.0 * k + 170.0 * (k * 2.7).sin()) * decay(t, 0.02 + 0.047 * k + 0.02 * (k * 5.1).sin().abs(), 0.045) * 0.16
                    })
                    .sum();
                crack.high(w, 3200.0) * decay(t, 0.0, 0.030) * 0.9 + rain.high(w, 5200.0) * decay(t, 0.05, 0.16) * 0.28 + ring
            }))
        }
        Sfx::HitMetal => {
            let mut n = Noise(67);
            let mut modes: [Osc; 5] = Default::default();
            let mut tick = Filter::default();
            finish(render(0.45, |t| {
                // Inharmonic partials, the higher ones die first.
                let ring: f32 = modes.iter_mut().zip([830.0, 1710.0, 2640.0, 3890.0, 5230.0]).enumerate()
                    .map(|(i, (o, hz))| o.sine(hz) * decay(t, 0.0, 0.13 / (1.0 + i as f32 * 0.6)) * 0.4)
                    .sum();
                ring + tick.high(n.next(), 2500.0) * decay(t, 0.0, 0.004)
            }))
        }
        Sfx::HitWall => {
            let mut n = Noise(71);
            let (mut chip, mut dust) = (Filter::default(), Filter::default());
            finish(render(0.28, |t| {
                let w = n.next();
                chip.band(w, 2100.0, 1.4) * decay(t, 0.0, 0.010) * 2.0 + dust.band(w, 900.0, 0.8) * decay(t, 0.012, 0.060) * 0.5
            }))
        }
        Sfx::Hurt => {
            let grunt = voice(Voice { seed: 73, len: 0.32, pitch: [150.0, 125.0, 90.0], throat: [560.0, 1050.0, 2500.0], breath: 0.25, growl: (31.0, 0.25), attack: 0.01, release: 0.2 });
            let mut thump = Osc::default();
            let mut i = 0;
            finish(render(0.32, |t| {
                i += 1;
                grunt[i - 1] + thump.sine(90.0 + 70.0 * decay(t, 0.0, 0.03)) * decay(t, 0.0, 0.05) * 0.6
            }))
        }
        Sfx::Dash => {
            let mut n = Noise(79);
            let mut air = Filter::default();
            finish(render(0.32, |t| air.band(n.next(), 500.0 + 1500.0 * (t / 0.32 * PI).sin(), 1.3) * (t / 0.32 * PI).sin()))
        }
        Sfx::StepDirt => step(83, 110.0, 850.0, 0.9, 0.05),
        Sfx::StepHard => step(89, 160.0, 1900.0, 0.7, 0.8),
        Sfx::ZombieIdle => voice(Voice { seed: 97, len: 1.4, pitch: [72.0, 84.0, 58.0], throat: [430.0, 880.0, 2100.0], breath: 0.30, growl: (21.0, 0.65), attack: 0.18, release: 0.6 }),
        Sfx::ZombieAttack => finish(samples(pcm!("infected"))),
        Sfx::ZombieDeath => voice(Voice { seed: 103, len: 1.2, pitch: [140.0, 90.0, 45.0], throat: [560.0, 1000.0, 2300.0], breath: 0.40, growl: (19.0, 0.7), attack: 0.02, release: 0.8 }),
        Sfx::XenoIdle => voice(Voice { seed: 107, len: 1.1, pitch: [210.0, 260.0, 190.0], throat: [1900.0, 3600.0, 6400.0], breath: 0.90, growl: (38.0, 0.75), attack: 0.12, release: 0.6 }),
        Sfx::XenoAttack => finish(samples(pcm!("alien"))),
        Sfx::XenoDeath => voice(Voice { seed: 113, len: 1.3, pitch: [1500.0, 900.0, 260.0], throat: [1700.0, 2900.0, 5200.0], breath: 0.50, growl: (29.0, 0.6), attack: 0.02, release: 0.8 }),
        Sfx::BeastIdle => voice(Voice { seed: 127, len: 1.5, pitch: [52.0, 64.0, 40.0], throat: [260.0, 620.0, 1300.0], breath: 0.25, growl: (15.0, 0.7), attack: 0.15, release: 0.7 }),
        Sfx::BeastAttack => voice(Voice { seed: 131, len: 1.0, pitch: [90.0, 150.0, 62.0], throat: [420.0, 900.0, 1900.0], breath: 0.30, growl: (27.0, 0.5), attack: 0.03, release: 0.45 }),
        Sfx::BeastDeath => voice(Voice { seed: 137, len: 1.7, pitch: [125.0, 75.0, 34.0], throat: [340.0, 760.0, 1600.0], breath: 0.35, growl: (14.0, 0.7), attack: 0.03, release: 1.1 }),
        Sfx::MachineIdle => servo(Servo { seed: 139, len: 0.7, pitch: [150.0, 205.0], sparks: 0.0 }),
        Sfx::MachineAttack => servo(Servo { seed: 149, len: 0.4, pitch: [190.0, 520.0], sparks: 0.4 }),
        Sfx::MachineDeath => servo(Servo { seed: 151, len: 1.3, pitch: [420.0, 32.0], sparks: 0.9 }),
        Sfx::Boom => {
            let mut n = Noise(157);
            let (mut blast, mut rumble, mut debris) = (Filter::default(), Filter::default(), Filter::default());
            let mut sub = Osc::default();
            let mut blast_sample = samples(pcm!("boom")).into_iter();
            finish(render(2.2, |t| {
                let w = n.next();
                let hit = blast.low(w, 200.0 + 3800.0 * decay(t, 0.0, 0.09)) * decay(t, 0.0, 0.20) * 6.0;
                let push = sub.sine(42.0 + 80.0 * decay(t, 0.0, 0.05)) * decay(t, 0.0, 0.18) * 0.7;
                let roll = rumble.low(w, 260.0) * decay(t, 0.05, 0.60) * 4.0;
                let fall = debris.band(n.next(), 1700.0, 1.0) * decay(t, 0.25, 0.35) * 0.14 * (0.5 + 0.5 * (t * 61.0).sin() * (t * 23.0).sin());
                ((hit + push + roll) * 1.2).tanh() + fall + 0.95 * blast_sample.next().unwrap_or_default()
            }))
        }
        Sfx::Thunder => {
            let mut n = Noise(163);
            let (mut tear, mut roll, mut deep) = (Filter::default(), Filter::default(), Filter::default());
            finish(render(4.2, |t| {
                let w = n.next();
                // The bolt tears the air, then the sound of its far end keeps arriving.
                let flicker = 0.5 + 0.5 * (t * 97.0).sin() * (t * 41.0).sin();
                let rip = tear.band(w, 1900.0, 0.6) * decay(t, 0.0, 0.11) * flicker * 2.2;
                let waves: f32 = [(0.03, 1.0), (0.45, 0.6), (0.95, 0.75), (1.7, 0.45), (2.5, 0.25)].iter().map(|&(at, g)| decay(t, at, 0.42) * ((t - at) / 0.05).clamp(0.0, 1.0) * g).sum();
                let body = roll.low(w, 260.0 + 1100.0 * decay(t, 0.0, 0.35)) * waves * 2.6;
                let sub = deep.low(w, 90.0) * waves * 2.5;
                (rip + body + sub).tanh() * swell(t, 4.2, 0.002, 1.2)
            }))
        }
        Sfx::Kick => {
            let (mut o, mut n) = (Osc::default(), Noise(311));
            finish(render(0.30, |t| o.sine(47.0 + 130.0 * decay(t, 0.0, 0.030)) * decay(t, 0.0, 0.11) + n.next() * decay(t, 0.0, 0.002) * 0.25))
        }
        Sfx::Hat => {
            let (mut n, mut f) = (Noise(313), Filter::default());
            finish(render(0.09, |t| f.high(n.next(), 7000.0) * decay(t, 0.0, 0.024)))
        }
        Sfx::Clap => {
            let (mut n, mut f) = (Noise(317), Filter::default());
            // Several hands, not quite together
            finish(render(0.24, |t| f.band(n.next(), 1500.0, 1.1) * (decay(t, 0.0, 0.006) + decay(t, 0.011, 0.006) + decay(t, 0.023, 0.060))))
        }
        Sfx::Bass => {
            let (mut a, mut b, mut f) = (Osc::default(), Osc::default(), Filter::default());
            finish(render(0.24, |t| f.low(a.saw(55.0) + 0.6 * b.sine(55.0), 190.0 + 900.0 * decay(t, 0.0, 0.05)) * decay(t, 0.0, 0.13)))
        }
        Sfx::Stab => {
            // Minor chord with two detuned voices per note
            let mut o: [Osc; 6] = Default::default();
            let mut f = Filter::default();
            finish(render(0.42, |t| {
                let chord: f32 = [220.0, 221.3, 261.6, 262.9, 329.6, 331.0].into_iter().zip(&mut o).map(|(hz, o)| o.saw(hz)).sum();
                f.low(chord, 500.0 + 2600.0 * decay(t, 0.0, 0.07)) * decay(t, 0.0, 0.12)
            }))
        }
        Sfx::Click => {
            let mut o = Osc::default();
            finish(render(0.05, |t| o.sine(1150.0) * decay(t, 0.0, 0.009)))
        }
        Sfx::Plasma => {
            let mut n = Noise(179);
            let (mut o, mut ring, mut air) = (Osc::default(), Osc::default(), Filter::default());
            finish(render(0.55, |t| {
                let fall = slide(1500.0, 130.0, (t / 0.22).min(1.0));
                let body = (o.saw(fall) * 0.7 + ring.sine(fall * 1.51)) * decay(t, 0.0, 0.10);
                let hiss = air.band(n.next(), 3200.0 - 2400.0 * (t / 0.55), 1.6) * decay(t, 0.0, 0.16) * 0.8;
                (body + hiss).tanh()
            }))
        }
        Sfx::Blip => {
            let (mut o, mut high) = (Osc::default(), Osc::default());
            finish(render(0.14, |t| (o.sine(1480.0) + 0.3 * high.sine(2960.0)) * swell(t, 0.14, 0.004, 0.09)))
        }
    }
}

fn looped(l: Loop) -> Vec<f32> {
    match l {
        Loop::Watch => seamless(samples(pcm!("watch")), 1.8),
        Loop::Dread => seamless(samples(pcm!("dread")), 2.0),
        Loop::Siege => seamless(samples(pcm!("siege")), 0.36),
        Loop::Surf => seamless(samples(pcm!("surf")), 1.0),
        Loop::Wind => {
            let mut n = Noise(211);
            let (mut body, mut whistle) = (Filter::default(), Filter::default());
            seamless(render(9.0, |t| {
                let w = n.next();
                let gust = 0.6 + 0.25 * (t * TAU / 8.0).sin() + 0.15 * (t * TAU * 3.0 / 8.0).sin();
                body.low(w, 180.0 + 260.0 * gust) * gust * 2.0 + whistle.band(w, 620.0 + 260.0 * gust, 9.0) * gust * gust * 0.22
            }), 1.0)
        }
        Loop::Storm => {
            let mut n = Noise(229);
            let mut drops = samples(pcm!("downpour")).into_iter().cycle();
            let (mut body, mut howl, mut rain) = (Filter::default(), Filter::default(), Filter::default());
            seamless(render(9.0, |t| {
                let w = n.next();
                let gust = 0.65 + 0.25 * (t * TAU / 4.0).sin() + 0.10 * (t * TAU * 5.0 / 8.0).sin();
                body.low(w, 240.0 + 420.0 * gust) * gust * 2.0 + howl.band(w, 420.0 + 380.0 * gust, 8.0) * gust * 0.4 + rain.high(w, 3500.0) * 0.05 + drops.next().unwrap_or_default() * 0.42
            }), 1.0)
        }
        Loop::Engine => {
            let mut n = Noise(233);
            let (mut roar, mut hiss) = (Filter::default(), Filter::default());
            let (mut whine, mut upper, mut blade) = (Osc::default(), Osc::default(), Osc::default());
            seamless(render(4.5, |_| {
                let w = n.next();
                let chop = 0.75 + 0.25 * blade.sine(18.0);
                (roar.low(w, 320.0) * 3.0 + hiss.band(w, 2400.0, 0.8) * 0.18) * chop + whine.sine(870.0) * 0.05 + upper.sine(1312.0) * 0.03
            }), 0.5)
        }
        Loop::Flame => {
            let mut n = Noise(239);
            let (mut roar, mut jet, mut crackle) = (Filter::default(), Filter::default(), Filter::default());
            let mut pop = 0.0_f32;
            seamless(render(3.4, |t| {
                let w = n.next();
                pop = if w > 0.9996 { 1.0 } else { pop * 0.997 };
                let flutter = 0.8 + 0.2 * (t * TAU * 11.0).sin() * (t * TAU * 7.0).sin();
                roar.low(w, 520.0) * flutter * 2.0 + jet.band(w, 1700.0, 0.7) * 0.30 + crackle.high(n.next(), 2000.0) * pop * 0.35
            }), 0.4)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_matches_the_squad_and_mixer() {
        assert_eq!(RATE, 48_000.0);
        assert!(Loop::ALL.len() <= wiel_engine::audio::MAX_LOOPS);
        for (i, (say, bytes)) in RADIO.iter().enumerate() {
            assert_eq!(*say as usize, i);
            let v = radio(bytes);
            assert_eq!(v.len(), bytes.len());
            assert!(v.iter().any(|x| x.abs() > 0.5));
            assert!(v.len() < 3 * RATE as usize);
        }
    }

    #[test]
    fn one_shots_are_audible_clean_and_end_in_silence() {
        for sfx in Sfx::ALL {
            let v = shot(sfx);
            assert!(v.iter().all(|s| s.is_finite() && s.abs() <= 0.901), "{sfx:?}");
            let rms = (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt();
            assert!(rms > 0.02, "{sfx:?} rms {rms}");
            assert!(v.last().unwrap().abs() < 1e-3, "{sfx:?} ends with a click");
            assert_eq!(Sfx::ALL[sfx as usize], sfx);
        }
    }

    #[test]
    fn loops_have_no_seam_and_no_quiet_sound() {
        for l in Loop::ALL {
            let v = looped(l);
            assert!(v.iter().all(|s| s.is_finite() && s.abs() <= 0.951), "{l:?}");
            let largest = v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0_f32, f32::max);
            assert!((v[0] - v[v.len() - 1]).abs() <= largest, "{l:?} clicks when it repeats");
            let rms = (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt();
            assert!(rms > if matches!(l, Loop::Dread | Loop::Watch | Loop::Siege) { 0.025 } else { 0.08 }, "{l:?} rms {rms}");
            assert_eq!(Loop::ALL[l as usize], l);
        }
    }
}
