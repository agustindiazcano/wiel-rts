//! The mission by phases, the evolution of the organism, the answer of the valley and how it ends.

use super::nest::in_town;
use crate::game::world::amoeba::vehicles::Ride;
use super::*;
use crate::game::nav::Nav;

pub const COST_CHITIN: f32 = 35.0;
pub const COST_HEART: f32 = 40.0;
/// Biomass and seconds of rest of the active ability.
pub const COST_ABILITY: f32 = 6.0;
pub const ABILITY_REST: f32 = 9.0;
/// Seconds after which the next answer comes, even if the last one is not beaten.
const LOCKDOWN_TIME: f32 = 200.0;
const WAVE_TIME: f32 = 100.0;
/// Seconds that a phase lasts at least before the alert alone can end it.
const PHASE_TIME: f32 = 90.0;
pub const WAVES: u8 = 2;

/// Something to do in a phase, with how much of it is done.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Objective {
    pub label: &'static str,
    pub have: u32,
    pub need: u32,
}

impl Objective {
    fn new(label: &'static str, have: usize, need: usize) -> Self {
        Self { label, have: have.min(need) as u32, need: need as u32 }
    }

    pub fn done(&self) -> bool {
        self.have >= self.need
    }
}

impl Phase {
    pub fn title(self) -> &'static str {
        match self {
            Self::Origin => "I. AQUATIC ORIGIN",
            Self::Nest => "II. FIRST NEST",
            Self::Contagion => "III. CONTAGION",
            Self::Lockdown => "IV. POLICE LOCKDOWN",
            Self::War => "V. MILITARY PURGE",
        }
    }

    /// Least alert of the valley, and the most that what happens in the phase can raise it to.
    fn alert(self) -> (f32, f32) {
        match self {
            Self::Origin => (0.0, 24.0),
            Self::Nest => (0.0, 50.0),
            Self::Contagion => (25.0, 79.0),
            Self::Lockdown => (55.0, 79.0),
            Self::War => (80.0, 100.0),
        }
    }
}

impl AmoebaGame {
    /// The valley, the nest and everybody in them, one step.
    pub(super) fn simulate(&mut self, dt: f32, world: &mut World, nav: &mut Nav, ordnance: &mut Ordnance, sound: &mut Soundscape) {
        self.phase_time += dt;
        self.ability_cd = (self.ability_cd - dt).max(0.0);
        self.update_wildlife(dt, world);
        self.update_corpses(dt);
        self.update_nest_and_creep(dt);
        self.update_units(dt, world, nav);
        self.update_people(dt, world, nav, ordnance, sound);
        self.update_convoy(dt);
        self.update_spores(dt);
        if let Some(at) = self.dig_asked.take() {
            self.dig_tunnel(at, sound);
        }
        self.update_escalation(dt, world);
        self.check_outcome();
        self.play_cues(ordnance, sound);
    }

    /// What the player looks at: things close to it think more often.
    pub fn focus(&self) -> Vec2 {
        if self.rts {
            return self.rts_focus;
        }
        self.body_feet(self.body()).map_or(self.pos, |p| Vec2::new(p.x, p.z))
    }

    /// Current evolution stage (`1..=4`) derived from lifetime biomass and absorbed DNA.
    pub(super) fn refresh_stage(&mut self) {
        let mass = self.total_biomass;
        let next = if mass >= 420.0 && self.dna.count() >= 5 && self.phase >= Phase::Contagion {
            4
        } else if mass >= 190.0 || self.dna.human && mass >= 130.0 {
            3
        } else if mass >= 40.0 || self.dna.frog && mass >= 30.0 || self.dna.beast {
            2
        } else {
            1
        };
        if next <= self.stage {
            return;
        }
        self.stage = next;
        self.max_hp = [90.0, 145.0, 230.0, 340.0][next as usize - 1];
        self.hp = (self.hp + 45.0).min(self.max_hp);
        self.push_notice(match next {
            2 => "EVOLVED TO STAGE II: AMPHIBIOUS STALKER",
            3 => "EVOLVED TO STAGE III: CHIMERA PREDATOR",
            _ => "EVOLVED TO STAGE IV: APEX FORM",
        });
    }

    /// Raises the alert of the valley, up to what the phase allows.
    pub(super) fn raise(&mut self, points: f32) {
        let top = self.phase.alert().1;
        if self.alert < top {
            self.alert = (self.alert + points).min(top);
        }
    }

    /// Those of the police or of the army that were sent: how many are out of the fight, and all of them.
    pub fn force(&self, army: bool) -> (usize, usize) {
        let ours = |h: &&Human| h.sent && (h.role != HumanRole::Police) == army;
        let inside: usize = self.convoy.iter().filter(|v| v.army == army).flat_map(|v| v.crew).map(usize::from).sum();
        let all = self.humans.iter().filter(ours);
        (all.clone().filter(|h| h.state != HumanState::Alive).count(), all.count() + inside)
    }

    /// What there is to do now.
    pub fn objectives(&self) -> [Objective; 3] {
        let o = Objective::new;
        match self.phase {
            Phase::Origin => [
                o("DEVOUR LAKE LIFE", self.eaten as usize, 10),
                o("ABSORB KINDS OF DNA", self.dna.count(), 3),
                o("EVOLVE TO STAGE II", self.stage as usize - 1, 1),
            ],
            Phase::Nest => [
                o("DIG THE NEST ON THE SHORE", self.nest_built as usize, 1),
                o("GLUE HUMANS TO THE WALL", self.captured as usize, 2),
                o("OPEN A HIDDEN TUNNEL", self.tunnels.len().saturating_sub(1), 1),
            ],
            Phase::Contagion => [
                o("INFECT TOWNSPEOPLE", self.turned as usize, 4),
                o("RAISE STRAINS", self.raised as usize, 4),
                o("TUNNEL INTO THE TOWN", self.tunnels.iter().filter(|t| in_town(t.pos)).count(), 1),
            ],
            Phase::Lockdown => {
                let (down, all) = self.force(false);
                [
                    o("BREAK THE POLICE CORDON", down, (all * 7).div_ceil(10).max(1)),
                    o("INFECT TOWNSPEOPLE", self.turned as usize, 9),
                    o("KEEP YOUR PRISONERS", self.wall_victims(), 1),
                ]
            }
            Phase::War => {
                let (down, all) = self.force(true);
                [
                    o("DESTROY THE CONVOY", down, all.max(1)),
                    o("CONVOYS ARRIVED", self.wave as usize, WAVES as usize),
                    o("KEEP THE HEART ALIVE", (self.heart_hp > 0.0) as usize, 1),
                ]
            }
        }
    }

    /// Goes to a phase, with what the valley does when it starts.
    pub fn set_phase(&mut self, phase: Phase) {
        self.phase = phase;
        self.phase_time = 0.0;
        self.alert = self.alert.max(phase.alert().0);
        match phase {
            Phase::Origin => {}
            Phase::Nest => self.push_notice("LEAVE THE WATER: DIG A NEST AND TAKE THE FARM (N)"),
            Phase::Contagion => self.push_notice("THE NEST LIVES — SPREAD INTO THE TOWN"),
            Phase::Lockdown => {
                self.police_dispatched = true;
                for (k, (kind, share)) in [(Ride::Patrol, 1.0), (Ride::Swat, 0.72), (Ride::Patrol, 0.45)].into_iter().enumerate() {
                    self.send(Vehicle::new(kind, false, k as f32 * 2.2, share, [3, 0, 0]));
                }
                // Park the ambulance behind the roadblock, clear of the combat vehicles.
                self.send(Vehicle::new(Ride::Ambulance, false, 7.0, 0.34, [0; 3]));
                self.push_notice("POLICE LOCKDOWN: SIRENS, ROADBLOCKS AND A SEARCH FOR YOUR TUNNELS");
            }
            Phase::War => {
                self.military_arrived = true;
                self.wave = 0;
                self.next_wave();
            }
        }
    }

    fn next_wave(&mut self) {
        self.wave += 1;
        let first: [(Ride, [u8; 3]); 3] = [(Ride::Humvee, [0, 3, 0]), (Ride::Cargo, [0, 5, 1]), (Ride::Cargo, [0, 3, 3])];
        let second: [(Ride, [u8; 3]); 3] = [(Ride::Apc, [0, 2, 1]), (Ride::Cargo, [0, 5, 2]), (Ride::Humvee, [0, 1, 2])];
        let first_one = self.wave == 1;
        for (k, (kind, crew)) in if first_one { first } else { second }.into_iter().enumerate() {
            // The second one parks behind the first.
            let share = 1.0 - k as f32 * 0.10 - if first_one { 0.0 } else { 0.30 };
            self.send(Vehicle::new(kind, true, k as f32 * 2.6, share, crew));
        }
        self.push_notice(if first_one { "MILITARY CONVOY WITH FLAMETHROWERS ON THE ACCESS ROAD!" } else { "A SECOND CONVOY IS COMING — THIS IS ALL THEY HAVE LEFT" });
    }

    pub(super) fn update_escalation(&mut self, dt: f32, world: &mut World) {
        // The valley calms down while nobody sees anything.
        if !self.humans.iter().any(|h| h.state == HumanState::Alive && h.foe.is_some()) {
            let floor = self.phase.alert().0;
            if self.alert > floor {
                self.alert = (self.alert - 0.12 * dt).max(floor);
            }
        }
        if self.alert >= 25.0 && !self.police_dispatched {
            self.police_dispatched = true;
            self.send(Vehicle::new(Ride::Patrol, false, 0.0, 0.9, [2, 0, 0]));
            self.push_notice("MISSING PERSONS: A PATROL COMES TO LOOK AROUND");
        }
        let done = self.objectives().iter().all(Objective::done);
        let next = match self.phase {
            _ if self.alert >= 80.0 && self.phase != Phase::War => Some(Phase::War),
            Phase::Origin | Phase::Nest | Phase::Contagion if self.alert >= 55.0 && self.phase_time > PHASE_TIME => Some(Phase::Lockdown),
            Phase::Origin if done => Some(Phase::Nest),
            Phase::Nest if done => Some(Phase::Contagion),
            Phase::Contagion if done => Some(Phase::Lockdown),
            Phase::Lockdown if self.objectives()[0].done() || self.phase_time > LOCKDOWN_TIME => Some(Phase::War),
            _ => None,
        };
        if let Some(p) = next {
            self.set_phase(p);
        }
        if self.phase == Phase::War && self.wave < WAVES {
            let (down, all) = self.force(true);
            if self.phase_time > WAVE_TIME || down * 10 >= all * 7 {
                self.next_wave();
            }
        }
        if self.phase >= Phase::Lockdown {
            world.alarm = true;
        }
    }

    pub(super) fn check_outcome(&mut self) {
        if self.nest_built && self.heart_hp <= 0.0 {
            self.outcome = Outcome::Defeat;
            self.push_notice("THE ARMY BURNED THE HEART OF YOUR NEST");
            return;
        }
        if self.hp <= 0.0 {
            if !self.nest_built {
                self.outcome = Outcome::Defeat;
                self.push_notice("ORGANISM ERADICATED");
                return;
            }
            // The Heart grows another body, and pays for it.
            self.hp = self.max_hp * 0.7;
            self.heat = 99.0;
            self.biomass = (self.biomass - 20.0).max(0.0);
            self.heart_hp = (self.heart_hp - 60.0).max(1.0);
            self.layer = Layer::Nest;
            self.nest_pos = Vec2::new(NEST_POS.x, NEST_POS.z + 6.0);
            // It comes back up by the closest mouth, not among those who killed it.
            if let Some((t, _)) = self.nearest_tunnel(self.pos) {
                self.pos = self.tunnels[t].pos + Vec2::new(1.6, 0.0);
                self.feet = amoeba_height(self.pos.x, self.pos.y).max(0.0);
            }
            if let Some(h) = self.dragging.take().and_then(|i| self.humans.get_mut(i)) {
                h.state = HumanState::Alive;
            }
            self.push_notice("ALPHA BODY LOST — REGROWN AT THE HEART (-20 BIOMASS, -60 HEART)");
            return;
        }
        let (down, all) = self.force(true);
        if self.phase == Phase::War && self.wave >= WAVES && down >= all {
            self.outcome = Outcome::Victory;
            self.push_notice("NOBODY IS LEFT TO STOP YOU — THE VALLEY IS YOURS");
        }
    }

    /// Buys a row of the nest menu, counted from 0.
    pub fn menu_pick(&mut self, row: usize, sound: &mut Soundscape) {
        match row {
            0 => {
                let at = self.focus();
                self.dig_tunnel(at, sound);
            }
            1 => drop(self.spawn_unit(UnitKind::Leaper, sound)),
            2 => drop(self.spawn_unit(UnitKind::Abductor, sound)),
            3 => drop(self.spawn_unit(UnitKind::Spitter, sound)),
            4 => drop(self.spawn_unit(UnitKind::Brute, sound)),
            5 => self.cycle_wall_mode(),
            6..=8 => self.mutate_dna(row - 6),
            _ => {}
        }
    }

    /// Mucus, plates or heart.
    fn mutate_dna(&mut self, which: usize) {
        let (has, dna, cost, need, got) = match which {
            0 => (self.dna.fireproof, self.dna.aquatic, COST_FIREPROOF, "EAT LAKE FISH FIRST (AQUATIC DNA)", "FIRE-RESISTANT MUCUS: -60% FIRE DAMAGE FOR ALL THE SWARM"),
            1 => (self.dna.chitin, self.dna.insect, COST_CHITIN, "EAT INSECTS FIRST (INSECT DNA)", "CHITIN PLATES: -45% BULLET DAMAGE FOR ALL THE SWARM"),
            _ => (self.dna.heart, self.dna.human && self.nest_built, COST_HEART, "TAKE A HUMAN TO THE NEST FIRST (HUMAN DNA)", "THE HEART GROWS: +300 HEALTH"),
        };
        if has {
            return self.push_notice("ALREADY EVOLVED");
        }
        if !dna {
            return self.push_notice(need);
        }
        if self.biomass < cost {
            return self.push_notice("NOT ENOUGH BIOMASS FOR THIS MUTATION");
        }
        self.biomass -= cost;
        match which {
            0 => self.dna.fireproof = true,
            1 => self.dna.chitin = true,
            _ => {
                self.dna.heart = true;
                self.heart_max_hp += 300.0;
                self.heart_hp += 300.0;
            }
        }
        self.push_notice(got);
    }

    /// Name of the active ability that the DNA gives now.
    pub fn ability(&self) -> Option<&'static str> {
        match (self.stage, self.dna.flora, self.dna.beast) {
            (4.., true, true) => Some("APEX FRENZY"),
            (3.., _, true) => Some("SHRIEK"),
            (2.., true, _) => Some("SPORE BURST"),
            _ => None,
        }
    }

    /// Spores around with flora DNA; from stage III, a shriek that stuns with beast DNA; at stage IV it also heals the swarm.
    pub fn use_ability(&mut self) -> bool {
        let (Some(_), Some(at)) = (self.ability(), self.body_feet(self.body())) else {
            self.push_notice("NO ACTIVE ABILITY YET: STAGE II AND FLORA DNA");
            return false;
        };
        if self.ability_cd > 0.0 || self.layer == Layer::Nest {
            return false;
        }
        if self.biomass < COST_ABILITY {
            self.push_notice("NEED 6 BIOMASS FOR THE ABILITY");
            return false;
        }
        self.biomass -= COST_ABILITY;
        self.ability_cd = ABILITY_REST;
        let p = Vec2::new(at.x, at.z);
        if self.dna.flora {
            self.puff_spores(p, 5.0, 5.0);
        }
        if self.stage >= 3 && self.dna.beast {
            for h in self.humans.iter_mut().filter(|h| h.state == HumanState::Alive && h.pos.distance(p) < 11.0) {
                h.stun = 2.8;
            }
            self.knock(Knock::Blow { at: at + Vec3::Y * 1.2, radius: 8.0 });
        }
        if self.stage >= 4 {
            for u in self.units.iter_mut().filter(|u| u.alive && u.pos.distance(p) < 20.0) {
                u.hp = (u.hp + 40.0).min(u.kind.max_hp());
                u.attack_cd = 0.0;
            }
        }
        self.raise(4.0);
        self.cue(Sfx::BeastAttack, at + Vec3::Y, false);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};

    fn valley() -> (AmoebaGame, World, Nav, Ordnance, Soundscape) {
        set_ground_profile(GroundProfile::Amoeba);
        let world = World::generate(MapId::Amoeba);
        let nav = Nav::new(&world);
        let mut g = AmoebaGame::default();
        g.start(false);
        (g, world, nav, Ordnance::default(), Soundscape::new())
    }

    fn run(g: &mut AmoebaGame, world: &mut World, nav: &mut Nav, seconds: f32) {
        let (mut ordnance, mut sound) = (Ordnance::default(), Soundscape::new());
        for _ in 0..(seconds / 0.05) as usize {
            g.elapsed += 0.05;
            nav.begin_frame();
            g.simulate(0.05, world, nav, &mut ordnance, &mut sound);
        }
    }

    #[test]
    fn each_phase_leads_to_the_next_until_the_victory() {
        let (mut g, mut world, _, _, mut sound) = valley();
        g.update_escalation(0.0, &mut world);
        assert_eq!(g.phase, Phase::Origin);
        for k in [WildlifeKind::Fish, WildlifeKind::Fish, WildlifeKind::Frog, WildlifeKind::Frog, WildlifeKind::Insect, WildlifeKind::Insect, WildlifeKind::Plant, WildlifeKind::Fish, WildlifeKind::Fish, WildlifeKind::Frog] {
            g.swallow(k);
        }
        g.update_escalation(0.0, &mut world);
        assert_eq!(g.phase, Phase::Nest);
        g.biomass = 200.0;
        assert!(g.dig_tunnel(FARMERS[0], &mut sound));
        assert!(g.cocoon_on_wall(0, &mut sound) && g.cocoon_on_wall(1, &mut sound));
        assert!(g.dig_tunnel(TOWN_CENTER, &mut sound));
        g.update_escalation(0.0, &mut world);
        assert_eq!(g.phase, Phase::Contagion);
        for i in 2..6 {
            g.turn_human(i, false);
            assert!(g.spawn_unit(UnitKind::Leaper, &mut sound));
        }
        g.update_escalation(0.0, &mut world);
        assert_eq!(g.phase, Phase::Lockdown);
        assert!(world.alarm && g.force(false).1 >= 9);
        // The cordon falls
        g.humans.iter_mut().filter(|h| h.sent).for_each(|h| h.state = HumanState::Dead);
        g.convoy.clear();
        g.phase_time = LOCKDOWN_TIME + 1.0;
        g.update_escalation(0.0, &mut world);
        assert_eq!((g.phase, g.wave), (Phase::War, 1));
        g.phase_time = WAVE_TIME + 1.0;
        g.update_escalation(0.0, &mut world);
        assert_eq!(g.wave, 2);
        g.check_outcome();
        assert_eq!(g.outcome, Outcome::Playing);
        g.convoy.iter_mut().for_each(|v| v.crew = [0; 3]);
        g.check_outcome();
        assert_eq!(g.outcome, Outcome::Victory);
    }

    #[test]
    fn it_ends_without_a_nest_or_without_a_heart() {
        let (mut g, _, _, _, mut sound) = valley();
        g.hurt_alpha(1000.0, false);
        g.check_outcome();
        assert_eq!(g.outcome, Outcome::Defeat);
        let (mut g, ..) = valley();
        g.biomass = 50.0;
        assert!(g.dig_tunnel(FARMERS[0], &mut sound));
        g.hurt_alpha(1000.0, false);
        g.check_outcome();
        assert!(g.outcome == Outcome::Playing && g.hp > 0.0 && g.heart_hp < g.heart_max_hp);
        for _ in 0..2000 {
            g.burn_tunnel(0, 0.05);
        }
        g.check_outcome();
        assert_eq!(g.outcome, Outcome::Defeat);
    }

    #[test]
    fn the_convoy_arrives_and_its_people_find_and_burn_the_tunnel() {
        let (mut g, mut world, mut nav, _, mut sound) = valley();
        g.biomass = 50.0;
        // Far from the player, close to where they stop
        assert!(g.dig_tunnel(TOWN_CENTER, &mut sound));
        g.set_phase(Phase::War);
        run(&mut g, &mut world, &mut nav, 90.0);
        assert!(g.force(true).1 >= 15 && g.humans.iter().any(|h| h.role == HumanRole::Flamer), "{:?}", g.convoy);
        assert!(g.tunnels[0].found && g.tunnels[0].hp < TUNNEL_HP, "{:?}", g.tunnels[0]);
    }

    #[test]
    fn the_police_take_prisoners_back_from_a_tunnel_that_they_found() {
        let (mut g, mut world, mut nav, _, mut sound) = valley();
        g.biomass = 50.0;
        assert!(g.dig_tunnel(TOWN_CENTER, &mut sound) && g.cocoon_on_wall(3, &mut sound));
        g.set_phase(Phase::Lockdown);
        g.tunnels[0].found = true;
        run(&mut g, &mut world, &mut nav, 90.0);
        assert!(g.freed == 1 && g.wall_victims() == 0, "{} {:?}", g.freed, g.convoy);
    }

    #[test]
    fn the_dna_changes_what_hurts_and_what_can_be_done() {
        let (mut g, _, _, _, mut sound) = valley();
        g.hp = 90.0;
        g.hurt_alpha(10.0, true);
        assert_eq!(g.hp, 80.0);
        g.biomass = 200.0;
        g.menu_pick(6, &mut sound);
        assert!(!g.dna.fireproof, "it takes the DNA of the fish");
        (g.dna.aquatic, g.dna.insect) = (true, true);
        g.menu_pick(6, &mut sound);
        g.menu_pick(7, &mut sound);
        assert!(g.dna.fireproof && g.dna.chitin);
        assert!(g.exposure(true) < 0.5 && g.exposure(false) < 0.6);
        assert!(!g.use_ability());
        (g.dna.flora, g.dna.beast, g.stage) = (true, true, 3);
        g.pos = g.humans[4].pos;
        assert!(g.use_ability() && g.humans[4].stun > 0.0 && !g.spores.is_empty());
        assert!(!g.use_ability(), "it has to rest");
        assert!(g.fury() > 1.0);
    }

    #[test]
    fn the_alert_stays_within_its_phase() {
        let (mut g, ..) = valley();
        for _ in 0..100 {
            g.raise(5.0);
        }
        assert_eq!(g.alert, 24.0);
    }
}
