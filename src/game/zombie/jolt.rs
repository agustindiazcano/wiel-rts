//! How a hostile feels a blow: a jerk of what was hit, a step back, or a fall when it is strong for its weight.
//! The rigs of the shaders draw the jerk (`struck` in `anim_*.wgsl`), and `soldier::struck` that of the soldiers.

use glam::{Vec2, Vec3};

use super::{Post, ZombieKind, ZombieManager, Zone};

/// Where a blow went, in the low bits of the flash that the shaders get. 0 is none.
pub const HEAD_BACK: u8 = 1;
pub const HEAD_AHEAD: u8 = 2;
/// Hit on the +X shoulder, which is the left one, or on the other.
pub const LEFT_BACK: u8 = 3;
pub const RIGHT_BACK: u8 = 4;
pub const AHEAD: u8 = 5;
pub const LEFT_LEG: u8 = 6;
pub const RIGHT_LEG: u8 = 7;

/// Blows are measured in points of damage on somebody of this weight, in kilos.
const PERSON: f32 = 80.0;
/// A bullet that does less than this is not noticed.
const FELT: f32 = 5.0;
/// Blows add up, and this share of them is forgotten each second.
const FORGET: f32 = 5.0;
const STEPS: f32 = 34.0;
const FALLS: f32 = 95.0;
/// Seconds before the next step back, and on its feet before the next fall.
const NEXT_STEP: f32 = 0.7;
const NEXT_FALL: f32 = 3.5;
/// Seconds on the ground, at least and at most, and those that getting up takes.
const DOWN: (f32, f32) = (1.0, 1.8);
const RISE: f32 = 0.4;

#[derive(Copy, Clone, Debug, Default)]
pub struct Jolt {
    pub mark: u8,
    /// Blows of the last moments.
    load: f32,
    /// Seconds left on the ground.
    pub down: f32,
    /// Seconds until a blow can move it, or throw it down, again.
    step: f32,
    firm: f32,
}

impl Jolt {
    pub fn tick(&mut self, dt: f32) {
        self.load *= (-FORGET * dt).exp();
        for t in [&mut self.down, &mut self.step, &mut self.firm] {
            *t = (*t - dt).max(0.0);
        }
    }

    /// Back on its feet: it holds on them for a while.
    pub fn got_up(&mut self) {
        (self.load, self.down, self.firm) = (0.0, 0.0, NEXT_FALL);
    }
}

impl ZombieKind {
    /// Kilos of one of the usual size.
    pub(super) fn weight(self, xeno: bool) -> f32 {
        match self {
            Self::Shambler => if xeno { 85.0 } else { 70.0 },
            Self::Runner => if xeno { 65.0 } else { 58.0 },
            Self::Warrior => if xeno { 110.0 } else { 90.0 },
            Self::Spitter => 92.0,
            Self::Brute => if xeno { 260.0 } else { 190.0 },
            // With all they wear
            Self::Soldier => 95.0,
            Self::Raptor => 75.0,
            Self::Scarab => 40.0,
            Self::Harpy => 45.0,
            Self::Sentinel => 110.0,
            Self::Android => 120.0,
            Self::Amalgam => 140.0,
            Self::Mantis => 170.0,
            Self::Sower => 220.0,
            Self::Lurker => 260.0,
            Self::Juggernaut => 380.0,
            Self::Squid => 400.0,
            Self::Worm => 900.0,
            Self::Rex | Self::Queen | Self::Tyrant => 3000.0,
            Self::Walker | Self::Sac | Self::Heart => 9000.0,
        }
    }
}

impl ZombieManager {
    /// Those that may be too heavy for ice, with their radius and kilos.
    pub fn loads(&self, mut f: impl FnMut(Vec2, f32, f32)) {
        for i in 0..self.death_timer.len() {
            let kilos = self.kind[i].weight(self.kind[i].is_xeno(self.kin(i)));
            if kilos > 300.0 && self.death_timer[i] < 0.0 && self.lift[i].abs() < 0.1 && !self.hidden(i) {
                f(self.position(i), self.radius[i], kilos);
            }
        }
    }

    /// Those that `falls` says, by their place and how much the water holds them, had the ice under the feet.
    pub fn drop_in(&mut self, falls: impl Fn(Vec2, f32) -> bool) {
        for i in 0..self.death_timer.len() {
            if self.lift[i] == 0.0 && falls(self.position(i), self.flesh[i].harm.status.bog) {
                self.lift[i] = -crate::game::models::ice::AFLOAT;
            }
        }
    }

    /// Whoever lives feels a blow of `damage` points that came along `dir` and met it at `at`.
    pub(super) fn feel(&mut self, i: usize, zone: Zone, at: Vec3, dir: Vec3, damage: f32) {
        let kind = self.kind[i];
        let force = damage * PERSON / self.kilos(i);
        // Whoever is a ragdoll is pushed as one: `Limp::hit`.
        if !self.fights(i) || force < FELT || self.flesh[i].tumble.active() {
            return;
        }
        let front = Vec2::new(self.yaw[i].sin(), self.yaw[i].cos());
        let push = Vec2::new(dir.x, dir.z).normalize_or(-front);
        let off = Vec2::new(at.x, at.z) - self.position(i);
        let left = off.x * front.y - off.y * front.x >= 0.0;
        let back = push.dot(front) < 0.0;
        self.flesh[i].jolt.mark = match zone {
            Zone::Head => if back { HEAD_BACK } else { HEAD_AHEAD },
            Zone::Torso if !back => AHEAD,
            Zone::Torso => if left { LEFT_BACK } else { RIGHT_BACK },
            Zone::Legs => if left { LEFT_LEG } else { RIGHT_LEG },
        };
        let jolt = &mut self.flesh[i].jolt;
        jolt.load += force * match zone {
            Zone::Head => 1.2,
            Zone::Torso => 1.0,
            // They take the ground from under it.
            Zone::Legs => 1.35,
        };
        let load = jolt.load;
        // In the air, behind its embrasure or up a wall it only shakes.
        if load < STEPS || self.lift[i] > 0.05 && !self.storeys || self.mind[i].leap.is_some_and(|l| l.run_up().is_none()) || matches!(self.post[i], Post::Nest(_)) || self.cling(i) != 0 || self.ducted(i) {
            return;
        }
        let jolt = &mut self.flesh[i].jolt;
        let falls = load >= FALLS && jolt.firm <= 0.0 && kind.crawls();
        if !falls && (jolt.step > 0.0 || jolt.down > 0.0) {
            return;
        }
        jolt.step = NEXT_STEP;
        if falls {
            let speed = 3.4 * (load / FALLS).min(1.6);
            return self.knock_down(i, Vec3::new(push.x * speed, 1.0, push.y * speed), DOWN.0 * load / FALLS);
        }
        let (time, speed) = (0.16 + 0.12 * (load / FALLS).min(1.0), 1.5 + 1.8 * (load / FALLS).min(1.0));
        self.stagger[i] = self.stagger[i].max(time);
        self.attack_cooldown[i] = self.attack_cooldown[i].max(time);
        self.hold_fire[i] = 0.0;
        (self.vel_x[i], self.vel_z[i]) = (push * speed).into();
    }

    /// Kilos of `i`, for whatever pushes it. Nothing stops the one that hunts nor a boss for long.
    pub(super) fn kilos(&self, i: usize) -> f32 {
        let tough = if self.boss[i] || self.home[i] == super::HUNTER { 2.5 } else { 1.0 };
        self.kind[i].weight(self.kind[i].is_xeno(self.kin(i))) * tough
    }

    /// It falls with `push` as speed for `stay` seconds: as a ragdoll, if it can be one and there is room (`stumble`
    /// says so in this same frame), or on its face.
    pub(super) fn knock_down(&mut self, i: usize, push: Vec3, stay: f32) {
        let stay = stay.min(DOWN.1);
        self.flesh[i].tumble.fall(push, stay);
        let jolt = &mut self.flesh[i].jolt;
        jolt.down = jolt.down.max(stay);
        jolt.firm = jolt.down + RISE + NEXT_FALL;
        let time = jolt.down + RISE;
        self.stagger[i] = self.stagger[i].max(time);
        self.attack_cooldown[i] = self.attack_cooldown[i].max(time);
        self.hold_fire[i] = 0.0;
        let along = Vec2::new(push.x, push.z).clamp_length_max(5.5);
        (self.vel_x[i], self.vel_z[i]) = along.into();
    }

    /// Whether a blow has it on the ground.
    pub fn is_down(&self, i: usize) -> bool {
        self.flesh[i].jolt.down > 0.0 || self.flesh[i].tumble.active()
    }

    /// The flash of a hit for the shaders: five bits of light and three that say where the blow went.
    pub(super) fn flash_bits(&self, i: usize) -> u8 {
        let light = (self.hit_flash[i].clamp(0.0, 1.0) * 31.0).round() as u8;
        if light == 0 { 0 } else { light << 3 | self.flesh[i].jolt.mark }
    }
}

/// How far a jerk is, from the flash that falls from 1 to 0: it starts at once and comes back slowly.
/// The same as in `anim_*.wgsl`.
pub fn swing(flash: f32) -> f32 {
    flash.max(0.0).sqrt() * ((1.0 - flash) * 6.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::nav::Nav;
    use crate::game::world::World;
    use crate::game::zombie::Prey;

    struct Range {
        world: World,
        nav: Nav,
        foes: ZombieManager,
        prey: [Prey; 1],
    }

    /// One of `kind` in front of somebody at the origin, too healthy to die.
    fn range(kind: ZombieKind) -> Range {
        let world = World::generate(MapId::EarthOutpost);
        let nav = Nav::new(&world);
        let mut foes = ZombieManager::new();
        foes.set_map(&world);
        foes.hold = true;
        foes.add(Vec2::new(0.0, 5.0), Vec2::NEG_Y, kind);
        (foes.hp[0], foes.max_hp[0]) = (1e5, 1e5);
        foes.rebuild_grid();
        Range { world, nav, foes, prey: [Prey { radius: 0.5, exposure: 1.0, ..Prey::default() }] }
    }

    impl Range {
        fn shoot(&mut self, zone: Zone, damage: f32) {
            let from = Vec3::Y * 1.5;
            let dir = (self.foes.aim_point(0, zone) - from).normalize();
            let hit = self.foes.shoot(from, dir, 40.0, damage).expect("missed").zone;
            // On the ground, one part covers another
            assert!(hit == zone || self.foes.flesh[0].crawl > 0.0, "{hit:?}");
        }

        /// Returns how many times it struck.
        fn run(&mut self, seconds: f32) -> usize {
            let mut bites = Vec::new();
            (0..(seconds * 60.0) as usize).map(|_| {
                self.foes.update(1.0 / 60.0, Vec2::ZERO, &self.prey, &self.world, &mut self.nav, &mut bites);
                bites.len()
            }).sum()
        }
    }

    #[test]
    fn a_pistol_shakes_what_it_hits_and_does_not_stop_it() {
        for (zone, marks) in [(Zone::Head, [HEAD_BACK; 2]), (Zone::Torso, [LEFT_BACK, RIGHT_BACK]), (Zone::Legs, [LEFT_LEG, RIGHT_LEG])] {
            let mut r = range(ZombieKind::Shambler);
            r.shoot(zone, 20.0);
            assert!(marks.contains(&r.foes.flesh[0].jolt.mark), "{zone:?}: {}", r.foes.flesh[0].jolt.mark);
            assert_eq!(r.foes.stagger[0], 0.0);
            assert_eq!(r.foes.flash_bits(0) & 7, r.foes.flesh[0].jolt.mark);
            r.run(0.5);
            assert_eq!(r.foes.flash_bits(0), 0);
        }
    }

    #[test]
    fn a_shotgun_throws_down_by_weight_and_they_get_up() {
        let blast = |kind| {
            let mut r = range(kind);
            (0..9).for_each(|_| r.shoot(Zone::Torso, 15.0));
            r
        };
        let mut r = blast(ZombieKind::Warrior);
        assert!(r.foes.is_down(0));
        let was = r.foes.position(0).y;
        assert_eq!(r.run(1.0), 0);
        assert!(r.foes.flesh[0].crawl == 1.0 && r.foes.position(0).y > was + 0.3, "{}", r.foes.position(0).y);
        r.run(1.5);
        assert!(!r.foes.is_down(0) && r.foes.flesh[0].crawl == 0.0);
        assert!(r.run(6.0) > 0, "it never comes back");

        let r = blast(ZombieKind::Brute);
        assert!(!r.foes.is_down(0) && r.foes.stagger[0] > 0.0, "it only steps back");
        let r = blast(ZombieKind::Tyrant);
        assert!(r.foes.stagger[0] == 0.0 && r.foes.flesh[0].jolt.mark == 0, "it does not notice");
    }

    #[test]
    fn a_machine_gun_does_not_hold_them_on_the_ground() {
        let mut r = range(ZombieKind::Warrior);
        let (mut down, mut steps) = (0, 0);
        for _ in 0..150 {
            r.shoot(Zone::Torso, 38.0);
            r.run(0.0721);
            down += r.foes.is_down(0) as u32;
            steps += 1;
            // It stays where it can be hit
            (r.foes.pos_x[0], r.foes.pos_z[0]) = (0.0, 5.0);
            r.foes.rebuild_grid();
        }
        assert!(down > 0 && down * 2 < steps, "down {down} of {steps}");
    }

    /// Whoever hides behind an embrasure stays there.
    #[test]
    fn a_post_is_not_left_by_a_blow() {
        let mut r = range(ZombieKind::Soldier);
        r.foes.post[0] = Post::Nest(0);
        let was = r.foes.position(0);
        (0..9).for_each(|_| r.shoot(Zone::Torso, 20.0));
        assert!(!r.foes.is_down(0) && r.foes.flesh[0].jolt.mark != 0);
        r.run(0.5);
        assert_eq!(r.foes.position(0), was);
    }
}
