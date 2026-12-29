//! Evolution, escalation of the valley and how it ends.

use super::*;

impl AmoebaGame {
    /// Current evolution stage (`1..=3`) derived from lifetime biomass and absorbed DNA.
    pub(super) fn refresh_stage(&mut self) {
        let next = if self.total_biomass >= 95.0 || (self.dna.human && self.total_biomass >= 65.0) {
            3
        } else if self.total_biomass >= 30.0 || self.dna.frog || self.dna.beast {
            2
        } else {
            1
        };
        if next > self.stage {
            self.stage = next;
            self.max_hp = match next {
                2 => 145.0,
                3 => 230.0,
                _ => 90.0,
            };
            self.hp = (self.hp + 45.0).min(self.max_hp);
            let msg = if next == 2 {
                "EVOLVED TO STAGE II: AMPHIBIOUS STALKER — PRESS N TO DIG UNDERGROUND NEST"
            } else {
                "EVOLVED TO STAGE III: APEX CHIMERA — ABDUCT, POSSESS & CONSUME THE TOWN"
            };
            self.push_notice(msg);
        }
    }

    pub(super) fn update_escalation(&mut self, world: &mut World, sound: &mut Soundscape) {
        if self.alert >= 25.0 && !self.police_dispatched {
            self.police_dispatched = true;
            self.push_notice("ALERT 25%: POLICE PATROL INVESTIGATING THE BARN & LAKE");
        }
        if self.alert >= 55.0 && !world.alarm {
            world.alarm = true;
            self.push_notice("ALERT 55%: TOWN SIRENS ACTIVE — ARMED POLICE MOBILIZED");
        }
        if self.alert >= 80.0 && !self.military_arrived {
            self.military_arrived = true;
            self.truck_pos = Some(Vec2::new(MAIN_X, 71.0));
            let base = self.humans.len();
            for k in 0..8 {
                let role = if k >= 6 { HumanRole::Flamer } else { HumanRole::Soldier };
                let p = CONVOY_ENTRY + Vec2::new((k % 4) as f32 * 2.2 - 3.3, -((k / 4) as f32) * 2.4 - 4.0);
                self.humans.push(Human {
                    role,
                    pos: p,
                    home: TOWN_CENTER,
                    yaw: PI,
                    hp: role.max_hp(),
                    phase: k as f32,
                    speed: 0.0,
                    fire_cd: 0.5,
                    state: HumanState::Alive,
                    seed: base + k,
                    alert_seen: true,
                });
            }
            sound.play(Sfx::Boom, Vec3::new(MAIN_X, 1.0, 72.0));
            self.push_notice("ALERT 80%: MILITARY CONVOY & FLAMETHROWERS ENTERING FROM NORTH!");
        }
    }

    pub(super) fn check_outcome(&mut self) {
        if self.hp <= 0.0 {
            if self.nest_built && self.heart_hp > 0.0 {
                // Respawn Alpha Amoeba from the underground nest heart at a biomass cost!
                self.hp = self.max_hp * 0.7;
                self.layer = Layer::Nest;
                self.nest_pos = Vec2::new(NEST_POS.x, NEST_POS.z + 4.5);
                self.possessed = None;
                self.dragging = None;
                self.push_notice("ALPHA BODY LOST — REGENERATED AT THE UNDERGROUND HEART");
            } else {
                self.outcome = Outcome::Defeat;
                self.push_notice("ORGANISM ERADICATED — PRESS ESC TO RESTART");
            }
            return;
        }
        if self.nest_built && self.heart_hp <= 0.0 {
            self.outcome = Outcome::Defeat;
            self.push_notice("THE MILITARY PURGED YOUR UNDERGROUND HEART — DEFEAT");
            return;
        }
        let total = self.humans.len();
        let remaining = self.alive_humans();
        let military_alive = self
            .humans
            .iter()
            .any(|h| matches!(h.role, HumanRole::Soldier | HumanRole::Flamer) && h.state == HumanState::Alive);
        if total > 0 && remaining * 4 <= total && (!self.military_arrived || !military_alive) {
            self.outcome = Outcome::Victory;
            self.push_notice("THE VALLEY IS CONSUMED — CHIMERA OUTBREAK VICTORY!");
        }
    }
}
