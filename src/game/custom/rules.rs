//! Rules of a map made in the editor: who comes in the waves, bosses, difficulty and what has to be done.

use crate::game::zombie::ZombieKind;

/// One kind of enemy of a mix of its own.
pub struct Foe {
    /// Name in the files: never change it.
    pub name: &'static str,
    pub label: &'static str,
    pub kind: ZombieKind,
    /// The same creature, of the species of LV-426.
    pub xeno: bool,
    /// What a new mix has.
    weight: u8,
    from: u8,
}

const fn foe(name: &'static str, label: &'static str, kind: ZombieKind, xeno: bool, weight: u8, from: u8) -> Foe {
    Foe { name, label, kind, xeno, weight, from }
}

pub const FOES: [Foe; 17] = [
    foe("shambler", "INFECTED", ZombieKind::Shambler, false, 10, 1),
    foe("runner", "RUNNER", ZombieKind::Runner, false, 4, 2),
    foe("brute", "BRUTE", ZombieKind::Brute, false, 2, 3),
    foe("soldier", "SOLDIER", ZombieKind::Soldier, false, 0, 1),
    foe("raptor", "RAPTOR", ZombieKind::Raptor, false, 0, 1),
    foe("squid", "SQUID", ZombieKind::Squid, false, 0, 1),
    foe("rex", "REX", ZombieKind::Rex, false, 0, 1),
    foe("android", "ANDROID", ZombieKind::Android, false, 0, 1),
    foe("juggernaut", "JUGGERNAUT", ZombieKind::Juggernaut, false, 0, 1),
    foe("sentinel", "SENTINEL", ZombieKind::Sentinel, false, 0, 1),
    foe("walker", "WALKER", ZombieKind::Walker, false, 0, 1),
    foe("drone", "XENO DRONE", ZombieKind::Shambler, true, 0, 1),
    foe("warrior", "XENO WARRIOR", ZombieKind::Warrior, true, 0, 1),
    foe("scarab", "SCARAB", ZombieKind::Scarab, false, 0, 1),
    foe("mantis", "MANTIS", ZombieKind::Mantis, false, 0, 1),
    foe("worm", "WORM", ZombieKind::Worm, false, 0, 1),
    foe("tyrant", "TYRANT", ZombieKind::Tyrant, false, 0, 1),
];

/// Share of an enemy in the mix, the first wave where it comes, and whether it can be a boss.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub weight: u8,
    pub from: u8,
    pub boss: bool,
}

pub type Mix = [Part; FOES.len()];

pub const MOST_WEIGHT: u8 = 20;
pub const LAST_FROM: u8 = 30;

pub fn new_mix() -> Mix {
    std::array::from_fn(|k| Part { weight: FOES[k].weight, from: FOES[k].from, boss: matches!(FOES[k].kind, ZombieKind::Brute) })
}

pub fn foe_named(name: &str) -> Option<usize> {
    FOES.iter().position(|f| f.name == name)
}

/// What the waves of a made map follow. `ZombieManager` keeps it during the battle.
#[derive(Copy, Clone, Debug)]
pub struct Rules {
    pub first: u32,
    pub extra: u32,
    pub gap: f32,
    pub rest: f32,
    pub most: u32,
    /// Health and damage of every hostile.
    pub health: f32,
    pub damage: f32,
    /// 0 without bosses.
    pub boss_every: u32,
    pub mix: Mix,
    /// The mix decides who comes, and not the horde of another map.
    pub own_mix: bool,
}

impl Rules {
    pub fn count(&self, wave: u32) -> u32 {
        (self.first + self.extra * wave.saturating_sub(1)).max(1)
    }

    /// Who comes next in `wave`, for a `roll` from 0 to 1.
    pub fn pick(&self, wave: u32, roll: f32) -> usize {
        let share = |k: usize| if self.mix[k].from as u32 <= wave { self.mix[k].weight as f32 } else { 0.0 };
        let total: f32 = (0..FOES.len()).map(share).sum();
        let mut left = roll * total;
        for k in 0..FOES.len() {
            left -= share(k);
            if left < 0.0 {
                return k;
            }
        }
        // Nobody comes yet: the one that would come first.
        (0..FOES.len()).filter(|&k| self.mix[k].weight > 0).min_by_key(|&k| self.mix[k].from).unwrap_or(0)
    }

    pub fn boss(&self, roll: f32) -> usize {
        let n = self.mix.iter().filter(|p| p.boss).count();
        let k = ((roll * n as f32) as usize).min(n.saturating_sub(1));
        (0..FOES.len()).filter(|&i| self.mix[i].boss).nth(k).unwrap_or(2)
    }

    pub fn boss_in(&self, wave: u32) -> bool {
        self.boss_every > 0 && wave % self.boss_every == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mix_decides_who_comes() {
        let mut mix = new_mix();
        let rules = |mix| Rules { first: 10, extra: 5, gap: 0.1, rest: 1.0, most: 50, health: 1.0, damage: 1.0, boss_every: 3, mix, own_mix: true };
        assert!((0..50).all(|k| FOES[rules(mix).pick(1, k as f32 / 50.0)].name == "shambler"));
        assert!((0..50).any(|k| FOES[rules(mix).pick(3, k as f32 / 50.0)].name == "brute"));
        mix.iter_mut().for_each(|p| p.weight = 0);
        assert_eq!(rules(mix).pick(1, 0.99), 0);
        mix[4] = Part { weight: 1, from: 9, boss: false };
        assert_eq!(rules(mix).pick(1, 0.5), 4);
        assert_eq!((rules(mix).count(1), rules(mix).count(3), rules(mix).boss_in(3), rules(mix).boss_in(4)), (10, 20, true, false));
        assert_eq!(FOES[rules(mix).boss(0.9)].name, "brute");
    }
}
