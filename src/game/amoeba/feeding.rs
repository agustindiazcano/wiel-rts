//! Life, death and what the dead are worth: damage, corpses and eating them.

use super::*;

/// Meters from which a corpse can be eaten.
pub const EAT_REACH: f32 = 3.0;
/// Seconds that a corpse lasts if nobody eats it.
const KEEP: f32 = 420.0;
/// Share of a corpse between two bites that are heard.
const MOUTHFUL: f32 = 0.125;

/// Something to hear and see that happened where there is no access to the sound.
#[derive(Copy, Clone, Debug)]
pub struct Cue {
    pub sfx: Sfx,
    pub at: Vec3,
    /// Red mist of a bite or a wound.
    pub gore: bool,
}

pub const MAX_CUES: usize = 32;

impl CorpseKind {
    /// Health and biomass of the whole corpse, and the share of it that is eaten in a second.
    pub fn food(self) -> (f32, f32, f32) {
        match self {
            Self::Human(..) => (75.0, 14.0, 0.28),
            Self::Animal(WildlifeKind::Cow) => (110.0, 24.0, 0.20),
            Self::Animal(WildlifeKind::Dog) => (45.0, 14.0, 0.40),
            Self::Animal(k) => (16.0, k.biomass() * 0.6, 1.2),
            Self::Unit(k) => (50.0, k.cost() * 0.35, 0.35),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Human(role, _) => role.label(),
            Self::Animal(k) => k.label(),
            Self::Unit(k) => k.label(),
        }
    }
}

impl AmoebaGame {
    pub(super) fn cue(&mut self, sfx: Sfx, at: Vec3, gore: bool) {
        if self.cues.len() < MAX_CUES {
            self.cues.push(Cue { sfx, at, gore });
        }
    }

    pub(super) fn play_cues(&mut self, ordnance: &mut Ordnance, sound: &mut Soundscape) {
        while let Some(c) = self.cues.pop() {
            sound.play(c.sfx, c.at);
            if c.gore {
                ordnance.fume(c.at, 0.45, [0.30, 0.015, 0.02]);
            }
        }
    }

    /// Feet of a body, if it is there and alive.
    pub fn body_feet(&self, body: Body) -> Option<Vec3> {
        match body {
            Body::Alpha => {
                let ground = amoeba_height(self.pos.x, self.pos.y);
                let y = if lake_dist(self.pos.x, self.pos.y) < 1.0 { self.swim_y.max(ground) } else { ground };
                Some(Vec3::new(self.pos.x, y, self.pos.y))
            }
            Body::Unit(i) => self.units.get(i).filter(|u| u.alive).map(|u| Vec3::new(u.pos.x, u.y, u.pos.y)),
            Body::Host(i) => self.humans.get(i).filter(|h| matches!(h.state, HumanState::Infected { .. })).map(|h| Vec3::new(h.pos.x, h.y, h.pos.y)),
        }
    }

    /// Health of a body and the most that it can have.
    pub fn body_health(&self, body: Body) -> (f32, f32) {
        match body {
            Body::Alpha => (self.hp, self.max_hp),
            Body::Unit(i) => self.units.get(i).map_or((0.0, 1.0), |u| (u.hp, u.kind.max_hp())),
            Body::Host(i) => self.humans.get(i).map_or((0.0, 1.0), |h| (h.hp, h.host_max())),
        }
    }

    pub(super) fn heal_body(&mut self, body: Body, points: f32) {
        let (hp, max) = self.body_health(body);
        let now = (hp + points).min(max.max(hp));
        match body {
            Body::Alpha => self.hp = now,
            Body::Unit(i) => self.units[i].hp = now,
            Body::Host(i) => self.humans[i].hp = now,
        }
    }

    /// One moment of eating a corpse: it heals the body and leaves some biomass. False when there is nothing left or it
    /// is far.
    pub(super) fn eat_corpse(&mut self, body: Body, id: u32, dt: f32) -> bool {
        let (Some(k), Some(feet)) = (self.corpse_at(id), self.body_feet(body)) else { return false };
        let c = self.corpses[k];
        let gap = c.pos - feet;
        if Vec2::new(gap.x, gap.z).length() > EAT_REACH || gap.y.abs() > 4.0 {
            return false;
        }
        let (health, mass, pace) = c.kind.food();
        let left = (c.meat - pace * dt).max(0.0);
        let bite = c.meat - left;
        self.corpses[k].meat = left;
        self.heal_body(body, health * bite * if self.dna.flora { 1.25 } else { 1.0 });
        self.biomass += mass * bite;
        self.total_biomass += mass * bite;
        if (c.meat / MOUTHFUL).ceil() != (left / MOUTHFUL).ceil() {
            self.cue(Sfx::HitFlesh, c.pos + Vec3::Y * 0.3, true);
        }
        if left <= 0.0 {
            self.corpses.swap_remove(k);
            match c.kind {
                CorpseKind::Human(..) => self.dna.human = true,
                CorpseKind::Animal(a) => self.absorb(a),
                CorpseKind::Unit(_) => {}
            }
            self.eaten += 1;
            self.refresh_stage();
        }
        true
    }

    /// DNA of an animal or a plant.
    pub(super) fn absorb(&mut self, kind: WildlifeKind) {
        match kind {
            WildlifeKind::Fish => self.dna.aquatic = true,
            WildlifeKind::Frog => self.dna.frog = true,
            WildlifeKind::Insect => self.dna.insect = true,
            WildlifeKind::Plant => self.dna.flora = true,
            WildlifeKind::Dog | WildlifeKind::Cow => self.dna.beast = true,
        }
    }

    /// Something small swallowed whole by the body under control: biomass, health and DNA at once.
    pub(super) fn swallow(&mut self, kind: WildlifeKind) {
        let gain = kind.biomass();
        self.biomass += gain;
        self.total_biomass += gain;
        self.heal_body(self.body(), gain * 1.2);
        self.absorb(kind);
        self.eaten += 1;
        self.refresh_stage();
    }

    /// Closest corpse to somebody, with its distance.
    pub fn nearest_corpse(&self, feet: Vec3, reach: f32) -> Option<(u32, f32)> {
        let near = self.corpses.iter().map(|c| (c.id, c.pos.distance(feet))).filter(|c| c.1 < reach);
        near.min_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub(super) fn update_corpses(&mut self, dt: f32) {
        for c in &mut self.corpses {
            c.age += dt;
        }
        self.corpses.retain(|c| c.age < KEEP && c.meat > 0.0);
    }

    /// Somebody dies, whoever they were with: what they carried is let go and they leave a corpse.
    pub(super) fn kill_human(&mut self, i: usize) {
        let Some(&h) = self.humans.get(i) else { return };
        if h.state == HumanState::Dead {
            return;
        }
        self.humans[i].state = HumanState::Dead;
        self.humans[i].hp = 0.0;
        if self.possessed == Some(i) {
            self.possessed = None;
        }
        if self.dragging == Some(i) {
            self.dragging = None;
        }
        for u in &mut self.units {
            if u.carrying == Some(i) {
                u.carrying = None;
            }
        }
        // Whoever dies on the wall of the nest stays in the resin.
        if !matches!(h.state, HumanState::Cocooned { .. }) {
            self.leave_corpse(CorpseKind::Human(h.role, h.seed), Vec3::new(h.pos.x, h.y, h.pos.y), h.yaw);
        }
    }

    pub(super) fn kill_unit(&mut self, i: usize) {
        let Some(&u) = self.units.get(i) else { return };
        if !u.alive {
            return;
        }
        let gone = &mut self.units[i];
        (gone.alive, gone.hp, gone.selected, gone.order) = (false, 0.0, false, None);
        if let Some(h) = gone.carrying.take().and_then(|h| self.humans.get_mut(h)) {
            h.state = HumanState::Alive;
        }
        if self.driven == Some(i) {
            self.driven = None;
        }
        self.leave_corpse(CorpseKind::Unit(u.kind), Vec3::new(u.pos.x, u.y, u.pos.y), u.yaw);
        self.cue(Sfx::XenoDeath, Vec3::new(u.pos.x, u.y + 0.8, u.pos.y), true);
    }

    pub(super) fn kill_animal(&mut self, i: usize) {
        let Some(&w) = self.wildlife.get(i) else { return };
        if !w.alive {
            return;
        }
        self.wildlife[i].alive = false;
        self.wildlife[i].respawn = 60.0;
        let y = amoeba_height(w.pos.x, w.pos.y);
        // What dies in the lake floats.
        let y = if lake_dist(w.pos.x, w.pos.y) < 1.0 { y.max(-0.25) } else { y };
        self.leave_corpse(CorpseKind::Animal(w.kind), Vec3::new(w.pos.x, y, w.pos.y), w.yaw);
    }

    /// Damage to somebody, healthy or not. True when they die, and then their corpse stays.
    pub(super) fn hurt_human(&mut self, i: usize, points: f32) -> bool {
        let Some(h) = self.humans.get_mut(i).filter(|h| h.state != HumanState::Dead) else { return false };
        h.hp -= points;
        if h.hp > 0.0 {
            return false;
        }
        self.kill_human(i);
        true
    }

    /// Somebody healthy becomes one of ours, already changed or still in disguise.
    pub(super) fn turn_human(&mut self, i: usize, covert: bool) {
        let Some(h) = self.humans.get_mut(i) else { return };
        if !matches!(h.state, HumanState::Alive | HumanState::Grabbed(_)) {
            return;
        }
        h.state = HumanState::Infected { covert, mutated: !covert, selected: false, order: None };
        h.hp = h.host_max();
        (h.foe, h.aware) = (None, 0.0);
        self.turned += 1;
        self.dna.human = true;
        self.biomass += 8.0;
        self.total_biomass += 8.0;
        self.refresh_stage();
    }

    /// Share of a blow that goes through the skin, by the DNA.
    pub fn exposure(&self, fire: bool) -> f32 {
        match (fire, self.dna.fireproof, self.dna.chitin) {
            (true, true, _) => 0.40,
            (false, _, true) => 0.55,
            (false, _, false) if self.dna.insect => 0.88,
            _ => 1.0,
        }
    }

    pub(super) fn hurt_alpha(&mut self, points: f32, fire: bool) {
        self.hp = (self.hp - points * self.exposure(fire)).max(0.0);
        self.heat = 0.0;
    }

    pub(super) fn hurt_unit(&mut self, i: usize, points: f32, fire: bool) {
        let points = points * self.exposure(fire);
        let Some(u) = self.units.get_mut(i).filter(|u| u.alive) else { return };
        u.hp -= points;
        u.heat = 0.0;
        if u.hp <= 0.0 {
            self.kill_unit(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    fn valley() -> (AmoebaGame, World, Nav) {
        set_ground_profile(GroundProfile::Amoeba);
        let world = World::generate(MapId::Amoeba);
        let nav = Nav::new(&world);
        let mut g = AmoebaGame::default();
        g.start(false);
        (g, world, nav)
    }

    #[test]
    fn the_player_heals_by_eating_a_corpse() {
        let (mut g, ..) = valley();
        g.pos = g.humans[0].pos;
        g.kill_human(0);
        assert_eq!(g.humans[0].state, HumanState::Dead);
        let id = g.corpses[0].id;
        g.hp = 20.0;
        let mass = g.biomass;
        let mut time = 0.0;
        while g.eat_corpse(Body::Alpha, id, 0.05) {
            time += 0.05;
        }
        assert!((3.0..4.5).contains(&time), "{time}");
        assert!(g.hp > 85.0 && g.biomass > mass + 13.0 && g.dna.human && g.corpses.is_empty());
        assert!(!g.eat_corpse(Body::Alpha, id, 0.05));
    }

    #[test]
    fn a_corpse_that_is_far_cannot_be_eaten_and_lasts_minutes() {
        let (mut g, ..) = valley();
        g.kill_human(0);
        let id = g.corpses[0].id;
        assert!(!g.eat_corpse(Body::Alpha, id, 0.05));
        g.update_corpses(KEEP - 1.0);
        assert!(g.corpse_at(id).is_some());
        g.update_corpses(2.0);
        assert!(g.corpse_at(id).is_none());
    }

    #[test]
    fn a_wounded_unit_goes_to_eat_by_itself_only_out_of_the_fire() {
        let (mut g, world, mut nav) = valley();
        let at = g.humans[0].pos;
        g.kill_human(0);
        // Nobody else around to hunt
        g.humans.iter_mut().for_each(|h| h.state = HumanState::Dead);
        let mut u = ChimeraUnit::new(UnitKind::Brute, at + Vec2::new(5.0, 0.0));
        (u.hp, u.heat) = (40.0, 0.0);
        g.add_unit(u);
        nav.begin_frame();
        g.update_units(0.05, &world, &mut nav);
        assert!(g.units[0].meal.is_none());
        for _ in 0..400 {
            nav.begin_frame();
            g.update_units(0.05, &world, &mut nav);
        }
        assert!(g.units[0].hp > 100.0 && g.corpses.is_empty(), "{:?}", g.units[0]);
    }

    #[test]
    fn everybody_that_dies_leaves_a_corpse() {
        let (mut g, ..) = valley();
        g.add_unit(ChimeraUnit::new(UnitKind::Leaper, g.pos));
        g.driven = Some(0);
        g.hurt_unit(0, 500.0, false);
        g.kill_animal(0);
        assert!(g.hurt_human(1, 500.0));
        assert_eq!(g.corpses.len(), 3);
        assert_eq!(g.body(), Body::Alpha);
    }
}
