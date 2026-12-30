//! REDLINE RIDGE: multi-stage tactical operation combining an enemy soldier garrison
//! inside hilltop buildings with 3 destructible Alien Hive clusters across a creek valley.
//!
//! Stages:
//! 1. CLEAR GARRISON  — Cross the shallow creek, storm the west-hill buildings, eliminate all 12 enemy soldiers.
//! 2. PURGE HIVES     — Push up the eastern ridge and destroy all 3 Alien Hive brood sacs.
//! 3. HOLD EXTRACTION — Survive the final brood counterattack for 30 s until extraction arrives.

use std::fmt::Write;

use glam::Vec2;
use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;

use crate::game::allies::Role;
use crate::game::ids::MapId;
use crate::game::weapons::WeaponKind;
use crate::game::world::redline::{garrison_soldiers, hive_centers, PLAYER_SPAWN};
use crate::game::zombie::{Post, ZombieKind};
use crate::game::Game;

const PI: f32 = std::f32::consts::PI;
const HIVE_REWARD: u32 = 300;
const FINAL_REWARD: u32 = 2000;
const EXTRACT_TIME: f32 = 30.0;
const MAX_ACTIVE_HIVE_ALIENS: usize = 14;
const SQUAD: [Role; 5] = [Role::Rifleman, Role::Smg, Role::Gunner, Role::Medic, Role::Rifleman];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    Garrison,
    Hives,
    Extract,
    Done,
}

pub struct Redline {
    pub on: bool,
    pub stage: Stage,
    pub garrison_left: usize,
    pub garrison_total: usize,
    pub hives_left: usize,
    pub hives_total: usize,
    pub extract_timer: f32,
    spawn_clock: f32,
    counter_clock: f32,
    banner_timer: f32,
    banner_text: &'static str,
    banner_color: [f32; 4],
}

impl Redline {
    pub fn new() -> Self {
        Self {
            on: false,
            stage: Stage::Garrison,
            garrison_left: 0,
            garrison_total: 0,
            hives_left: 0,
            hives_total: 3,
            extract_timer: EXTRACT_TIME,
            spawn_clock: 4.0,
            counter_clock: 0.0,
            banner_timer: 0.0,
            banner_text: "",
            banner_color: [0.95, 0.78, 0.32, 1.0],
        }
    }

    fn announce(&mut self, text: &'static str, color: [f32; 4], secs: f32) {
        self.banner_text = text;
        self.banner_color = color;
        self.banner_timer = secs;
    }
}

impl Game {
    /// Initializes REDLINE RIDGE: player & squad on the south ridge, enemy soldiers in the
    /// west-hill buildings, and 3 destructible Alien Hive brood sacs on the east ridge.
    pub(super) fn begin_redline(&mut self) {
        self.redline = Redline::new();
        self.redline.on = self.world.map_id == MapId::Redline;
        if !self.redline.on {
            return;
        }
        (self.zombies.hold, self.zombies.to_spawn) = (true, 0);

        // Place player & 5-marine tactical squad on the South LZ ridge looking north across the creek
        self.player.position = PLAYER_SPAWN;
        self.player.yaw = PI;
        for (k, role) in SQUAD.into_iter().enumerate() {
            let offset = Vec2::new(-3.2 + (k % 3) as f32 * 2.2, 2.2 + (k / 3) as f32 * 2.0);
            self.allies.post(role, PLAYER_SPAWN + offset, PI);
        }

        // Spawn 12 enemy soldiers inside the hilltop garrison buildings and sandbag perimeters
        for (k, (at, yaw)) in garrison_soldiers().enumerate() {
            let arm = match k % 4 {
                1 => WeaponKind::Smg,
                3 => WeaponKind::Shotgun,
                _ => WeaponKind::AssaultRifle,
            };
            self.zombies.guard(at, yaw, arm);
        }
        self.redline.garrison_total = self.zombies.manned(Post::Guard);
        self.redline.garrison_left = self.redline.garrison_total;

        // Spawn 3 destructible Alien Hive brood sacs + initial alien defenders on the eastern ridge
        let hives = hive_centers();
        for (idx, h) in hives.into_iter().enumerate() {
            self.zombies.settle_xeno(h, ZombieKind::Sac, (idx + 1) as u8);
            self.zombies.settle_xeno(h + Vec2::new(-2.4, 2.2), ZombieKind::Warrior, (idx + 1) as u8);
            self.zombies.settle_xeno(h + Vec2::new(2.2, 1.8), ZombieKind::Runner, (idx + 1) as u8);
        }
        self.zombies.multiply_health(ZombieKind::Sac, 1.5);
        self.redline.hives_total = self.zombies.count_of(ZombieKind::Sac);
        self.redline.hives_left = self.redline.hives_total;
        self.redline.announce(
            "OPERATION REDLINE  -  CROSS THE CREEK AND CLEAR THE WEST GARRISON",
            [0.98, 0.78, 0.34, 1.0],
            6.5,
        );
    }

    pub(super) fn update_redline(&mut self, dt: f32) {
        if !self.redline.on {
            return;
        }
        self.redline.banner_timer = (self.redline.banner_timer - dt).max(0.0);
        self.redline.garrison_left = self.zombies.manned(Post::Guard);

        let prev_hives = self.redline.hives_left;
        let now_hives = self.zombies.count_of(ZombieKind::Sac);
        if now_hives < prev_hives {
            let destroyed = (prev_hives - now_hives) as u32;
            self.player.gold += destroyed * HIVE_REWARD;
            self.sound.click();
            self.redline.hives_left = now_hives;
            if now_hives > 0 {
                self.redline.announce("ALIEN HIVE DESTROYED  +300 GOLD", [0.48, 0.98, 0.56, 1.0], 4.5);
            }
        }

        // Living hives periodically hatch alien defenders when the player approaches the eastern half
        if self.redline.hives_left > 0 && self.redline.stage != Stage::Done {
            self.redline.spawn_clock -= dt;
            if self.redline.spawn_clock <= 0.0 {
                self.redline.spawn_clock = 9.5;
                let active_xenos = self.zombies.count_of(ZombieKind::Warrior)
                    + self.zombies.count_of(ZombieKind::Runner)
                    + self.zombies.count_of(ZombieKind::Spitter);
                if active_xenos < MAX_ACTIVE_HIVE_ALIENS {
                    let target = self.player.position;
                    for n in 0..self.redline.hives_left {
                        if let Some(hp) = self.zombies.place_of(ZombieKind::Sac, n) {
                            if hp.distance_squared(target) < 58.0 * 58.0 {
                                let kind = match (n + active_xenos) % 3 {
                                    0 => ZombieKind::Runner,
                                    1 => ZombieKind::Warrior,
                                    _ => ZombieKind::Spitter,
                                };
                                self.zombies.hatch_xeno(hp + Vec2::new(0.0, 2.2), target, kind);
                            }
                        }
                    }
                }
            }
        }

        match self.redline.stage {
            Stage::Garrison => {
                if self.redline.garrison_left == 0 {
                    if self.redline.hives_left == 0 {
                        self.start_redline_extraction();
                    } else {
                        self.redline.stage = Stage::Hives;
                        self.player.gold += 500;
                        self.sound.click();
                        self.redline.announce(
                            "GARRISON CLEARED  -  PUSH EAST AND PURGE ALL 3 ALIEN HIVES",
                            [0.45, 0.96, 0.55, 1.0],
                            6.5,
                        );
                    }
                }
            }
            Stage::Hives => {
                if self.redline.hives_left == 0 {
                    self.start_redline_extraction();
                }
            }
            Stage::Extract => {
                self.redline.extract_timer = (self.redline.extract_timer - dt).max(0.0);
                self.redline.counter_clock -= dt;
                if self.redline.counter_clock <= 0.0 && self.redline.extract_timer > 4.0 {
                    self.redline.counter_clock = 7.5;
                    let target = self.player.position;
                    let hives = hive_centers();
                    let spawn = hives[(self.redline.extract_timer as usize) % hives.len()];
                    self.zombies.hatch_xeno(spawn, target, ZombieKind::Runner);
                    self.zombies.hatch_xeno(spawn + Vec2::new(-2.0, 1.5), target, ZombieKind::Warrior);
                }
                if self.redline.extract_timer <= 0.0 {
                    self.redline.stage = Stage::Done;
                    self.player.gold += FINAL_REWARD;
                    self.sound.click();
                    self.redline.announce(
                        "REDLINE RIDGE SECURED  -  MISSION COMPLETE  +2000 GOLD",
                        [0.42, 0.98, 0.62, 1.0],
                        10.0,
                    );
                }
            }
            Stage::Done => {}
        }
    }

    fn start_redline_extraction(&mut self) {
        self.redline.stage = Stage::Extract;
        self.redline.extract_timer = EXTRACT_TIME;
        self.redline.counter_clock = 1.5;
        self.sound.click();
        self.redline.announce(
            "ALL HIVES PURGED  -  BROOD COUNTERATTACK INCOMING! HOLD FOR 30s",
            [1.0, 0.45, 0.32, 1.0],
            6.5,
        );
        // Immediate counterattack surge from the ridge
        let target = self.player.position;
        for (idx, h) in hive_centers().into_iter().enumerate() {
            let kind = if idx == 1 { ZombieKind::Spitter } else { ZombieKind::Warrior };
            self.zombies.hatch_xeno(h, target, kind);
        }
    }

    pub(super) fn render_redline_hud(&self, renderer: &mut Renderer) {
        if !self.redline.on {
            return;
        }
        let mut line = StackText::<96>::new();
        let accent = match self.redline.stage {
            Stage::Garrison => {
                let _ = write!(
                    line,
                    "STAGE 1/3  -  CLEAR ENEMY GARRISON  ({}/{} LEFT)",
                    self.redline.garrison_left, self.redline.garrison_total
                );
                [0.98, 0.78, 0.34, 1.0]
            }
            Stage::Hives => {
                let _ = write!(
                    line,
                    "STAGE 2/3  -  PURGE ALIEN HIVES  ({}/{} REMAINING)",
                    self.redline.hives_left, self.redline.hives_total
                );
                [0.46, 0.96, 0.52, 1.0]
            }
            Stage::Extract => {
                let _ = write!(
                    line,
                    "STAGE 3/3  -  HOLD RIDGE FOR EXTRACTION  ({:.0}s)",
                    self.redline.extract_timer.ceil()
                );
                [1.0, 0.48, 0.34, 1.0]
            }
            Stage::Done => {
                let _ = write!(line, "REDLINE RIDGE SECURED  -  MISSION COMPLETE");
                [0.44, 0.98, 0.64, 1.0]
            }
        };
        draw_text_centered(renderer, line.as_str(), 0.5, 0.088, 0.0078, 0.019, accent);

        if self.redline.banner_timer > 0.0 && !self.redline.banner_text.is_empty() {
            let alpha = (self.redline.banner_timer / 0.8).clamp(0.0, 1.0);
            let mut col = self.redline.banner_color;
            col[3] = alpha;
            draw_text_centered(renderer, self.redline.banner_text, 0.5, 0.145, 0.0068, 0.016, col);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{redline as terrain_redline, set_ground_profile, GroundProfile};
    use crate::game::world::World;

    #[test]
    fn redline_world_has_hills_creek_buildings_garrison_and_hives() {
        set_ground_profile(GroundProfile::Redline);
        let world = World::generate(MapId::Redline);
        assert_eq!(world.map_id, MapId::Redline);
        let town = world.town.as_ref().expect("Redline Ridge should have enterable buildings");
        assert_eq!(town.buildings.len(), 3, "expected Garrison HQ, Guardhouse, and Overlook Cabin");

        // Creek dips below water level while hills rise well above it
        let creek_y = terrain_redline::height(-14.0, 12.0 + 7.5 * (-14.0f32 * 0.048).sin() + 2.2 * (-14.0f32 * 0.11).cos());
        let ridge_y = terrain_redline::height(28.0, -30.0);
        assert!(creek_y < terrain_redline::WATER_LEVEL, "creek bed should dip under water level: {creek_y}");
        assert!(ridge_y > 3.5, "eastern alien hive ridge should rise into a distinct hill: {ridge_y}");

        // Garrison soldiers and 3 hive centers are valid and within the arena
        assert_eq!(garrison_soldiers().count(), 12);
        for h in hive_centers() {
            assert!(world.walkable(h), "hive center {h:?} should be walkable");
        }
    }
}
