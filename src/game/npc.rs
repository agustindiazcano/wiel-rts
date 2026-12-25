//! Interactive NPCs: talk to civilians, scientists, engineers and officers, ask for intel, and
//! convince or pay/trade with them to join the player's squad as full allied units.

use std::fmt::Write as _;

use glam::{Vec2, Vec3};
use wiel_engine::font::{draw_text, draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use winit::keyboard::KeyCode;

use crate::game::allies::{Ally, Kit, Role};
use crate::game::items::{ArmorKind, Item, ItemKind, ToolKind};
use crate::game::models::terrain_height;
use crate::game::soldier::{self, Gender, Outfit, SoldierPose};
use crate::game::weapons::WeaponKind;
use crate::game::Game;

const TALK_REACH: f32 = 2.9;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NpcRole {
    Civilian,
    Scientist,
    Engineer,
    Officer,
    Medic,
    Mercenary,
}

impl NpcRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Civilian => "CIVILIAN",
            Self::Scientist => "SCIENTIST",
            Self::Engineer => "ENGINEER",
            Self::Officer => "OFFICER",
            Self::Medic => "MEDIC",
            Self::Mercenary => "MERCENARY",
        }
    }
}

/// Configurable recruitment condition for an interactive NPC.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RecruitRule {
    /// Joins immediately when asked.
    Free,
    /// Joins if the player pays this much gold.
    Gold(u32),
    /// Joins if the player hands over one item of this kind from their backpack.
    Item(ItemKind),
    /// Joins after persuasion (e.g. if the player asks for intel or convinces them).
    Persuade,
    /// Cannot be recruited (information / ambient NPC only).
    Refuse,
}

#[derive(Copy, Clone, Debug)]
pub struct Npc {
    pub name: &'static str,
    pub role: NpcRole,
    pub gender: Gender,
    pub outfit: Outfit,
    pub pos: Vec2,
    pub yaw: f32,
    pub greeting: &'static str,
    pub intel: &'static str,
    pub recruit: RecruitRule,
    pub join_role: Role,
    pub join_weapon: WeaponKind,
    pub join_armor: Option<ArmorKind>,
    pub join_tool: Option<ToolKind>,
    pub recruited: bool,
    pub talked: bool,
}

pub struct Npcs {
    pub list: Vec<Npc>,
    pub active: Option<usize>,
    pub line: &'static str,
    pub note: &'static str,
}

impl Default for Npcs {
    fn default() -> Self {
        Self {
            list: Vec::with_capacity(16),
            active: None,
            line: "",
            note: "",
        }
    }
}

impl Npcs {
    pub fn clear(&mut self) {
        self.list.clear();
        self.active = None;
        self.line = "";
        self.note = "";
    }

    pub fn push(&mut self, npc: Npc) {
        if self.list.len() < 16 {
            self.list.push(npc);
        }
    }

    pub fn nearest_unrecruited(&self, p: Vec2, max_dist: f32) -> Option<usize> {
        self.list
            .iter()
            .enumerate()
            .filter(|(_, n)| !n.recruited && n.pos.distance(p) <= max_dist)
            .min_by(|(_, a), (_, b)| a.pos.distance_squared(p).total_cmp(&b.pos.distance_squared(p)))
            .map(|(i, _)| i)
    }
}

impl Game {
    pub fn npc_dialog_open(&self) -> bool {
        self.npcs.active.is_some()
    }

    pub(super) fn update_npc_dialog(&mut self) {
        let Some(idx) = self.npcs.active else { return };
        if idx >= self.npcs.list.len() || self.npcs.list[idx].recruited {
            self.npcs.active = None;
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::Escape) || self.input.is_key_just_pressed(KeyCode::Digit3) {
            self.npcs.active = None;
            self.sound.click();
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::Digit2) {
            self.npcs.list[idx].talked = true;
            self.npcs.line = self.npcs.list[idx].intel;
            self.npcs.note = "";
            self.sound.click();
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::Digit1) || self.input.is_key_just_pressed(KeyCode::Enter) {
            match self.try_recruit_npc(idx) {
                Ok(()) => {
                    self.npcs.active = None;
                    self.sound.click();
                }
                Err(why) => {
                    self.npcs.note = why;
                }
            }
        }
    }

    /// Checks whether the player presses `E` near an NPC to open dialogue.
    pub(super) fn check_npc_interact(&mut self) {
        if !self.player.alive
            || self.vehicles.driving.is_some()
            || self.camera.is_command()
            || self.menu.open
            || self.shop.open
            || self.bag.open
            || self.quickslot.open
            || self.npcs.active.is_some()
            || self.player.inventory.loadout.active_tool.is_some()
        {
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::KeyE) {
            if let Some(idx) = self.npcs.nearest_unrecruited(self.player.position, TALK_REACH) {
                self.npcs.active = Some(idx);
                self.npcs.line = self.npcs.list[idx].greeting;
                self.npcs.note = "";
                // Turn NPC to face the player
                let to_player = self.player.position - self.npcs.list[idx].pos;
                self.npcs.list[idx].yaw = to_player.x.atan2(to_player.y);
                self.sound.click();
            }
        }
    }

    /// Attempts to recruit NPC `idx` according to its `RecruitRule`.
    pub fn try_recruit_npc(&mut self, idx: usize) -> Result<(), &'static str> {
        let Some(&npc) = self.npcs.list.get(idx) else {
            return Err("NO NPC SELECTED");
        };
        if npc.recruited {
            return Err("ALREADY IN YOUR SQUAD");
        }
        match npc.recruit {
            RecruitRule::Free => {}
            RecruitRule::Gold(cost) => {
                if self.player.gold < cost {
                    return Err("NOT ENOUGH GOLD");
                }
                self.player.gold -= cost;
            }
            RecruitRule::Item(kind) => {
                let Some(k) = self.player.inventory.pack.find(kind) else {
                    return Err("YOU DO NOT HAVE THE REQUESTED ITEM");
                };
                self.player.inventory.pack.remove(k);
            }
            RecruitRule::Persuade => {
                if !npc.talked {
                    return Err("ASK FOR INTEL FIRST (2) TO EARN TRUST");
                }
            }
            RecruitRule::Refuse => {
                return Err("THIS PERSON CANNOT JOIN COMBAT");
            }
        }

        // Convert NPC into a full Ally preserving gender, outfit, weapon, armor and tools
        let mut ally = Ally::new(npc.join_role, npc.pos, npc.yaw, idx as f32 * 1.1);
        ally.gender = npc.gender;
        ally.outfit = npc.outfit;
        ally.weapon = npc.join_weapon;
        ally.ammo = npc.join_weapon.stats().mag;
        ally.kit = Kit::of(npc.join_role, npc.join_weapon);
        if let Some(armor) = npc.join_armor {
            ally.kit.inventory.wear_armor(armor);
        }
        if let Some(tool) = npc.join_tool {
            ally.kit.inventory.pack.add(Item::new(tool.item_kind()));
            if tool == ToolKind::Hammer {
                ally.kit.inventory.pack.add(Item::new(ItemKind::Planks));
            }
        }
        self.allies.allies.push(ally);
        self.npcs.list[idx].recruited = true;
        self.engineer.say("NEW SQUAD MEMBER RECRUITED!");
        Ok(())
    }

    pub(super) fn render_npcs(&self, renderer: &mut Renderer) {
        for npc in &self.npcs.list {
            if npc.recruited {
                continue;
            }
            let y = terrain_height(npc.pos.x, npc.pos.y);
            soldier::submit_soldier(
                renderer,
                &SoldierPose {
                    ground: Vec3::new(npc.pos.x, y, npc.pos.y),
                    yaw: npc.yaw,
                    stride: 0.0,
                    phase: 0.0,
                    move_angle: 0.0,
                    lean: 0.0,
                    recoil: 0.0,
                    reload: 0.0,
                    death: 0.0,
                    weapon: WeaponKind::Pistol,
                    unarmed: Some(0.0),
                    seated: false,
                    crouch: 0.0,
                    prone: 0.0,
                    sights: 0.0,
                    tilt: 0.0,
                    offhand: None,
                    haul: None,
                    outfit: npc.outfit,
                    tint: [1.0; 4],
                },
            );
        }
    }

    pub(super) fn render_npc_hud(&self, renderer: &mut Renderer) {
        let amber = [0.96, 0.74, 0.24, 1.0];
        let pale = [0.92, 0.94, 0.88, 0.96];
        let muted = [0.64, 0.68, 0.60, 0.92];

        if let Some(idx) = self.npcs.active {
            if let Some(npc) = self.npcs.list.get(idx) {
                renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.02, 0.03, 0.04, 0.45]);
                renderer.submit_hud_rect(0.18, 0.56, 0.64, 0.28, [0.06, 0.08, 0.08, 0.95]);
                renderer.submit_hud_rect(0.18, 0.56, 0.64, 0.006, amber);

                let mut header = StackText::<64>::new();
                let g = if npc.gender == Gender::Female { "F" } else { "M" };
                let _ = write!(header, "{} — {} ({})", npc.name, npc.role.label(), g);
                draw_text(renderer, header.as_str(), 0.205, 0.582, 0.0082, 0.022, amber);
                draw_text(renderer, self.npcs.line, 0.205, 0.625, 0.0064, 0.017, pale);

                let mut opt1 = StackText::<64>::new();
                let _ = match npc.recruit {
                    RecruitRule::Free => opt1.write_str("[1] RECRUIT TO SQUAD (FREE)"),
                    RecruitRule::Gold(c) => write!(opt1, "[1] HIRE FOR {} GOLD (YOU HAVE {})", c, self.player.gold),
                    RecruitRule::Item(k) => write!(opt1, "[1] GIVE {} TO RECRUIT", k.name()),
                    RecruitRule::Persuade => opt1.write_str("[1] CONVINCE TO FOLLOW YOU"),
                    RecruitRule::Refuse => opt1.write_str("[1] ASK TO JOIN (WILL REFUSE)"),
                };
                draw_text(renderer, opt1.as_str(), 0.205, 0.690, 0.0064, 0.017, [0.46, 0.90, 0.52, 0.98]);
                draw_text(renderer, "[2] ASK FOR INTEL / TALK", 0.205, 0.728, 0.0064, 0.017, pale);
                draw_text(renderer, "[3 / ESC] LEAVE", 0.205, 0.766, 0.0064, 0.017, muted);

                if !self.npcs.note.is_empty() {
                    draw_text_centered(renderer, self.npcs.note, 0.5, 0.810, 0.0064, 0.017, [0.98, 0.42, 0.26, 0.98]);
                }
            }
            return;
        }

        // Proximity prompt when not in dialogue
        if self.player.alive && !self.camera.is_command() && self.vehicles.driving.is_none() && !self.bag.open && !self.menu.open && !self.quickslot.open {
            if let Some(idx) = self.npcs.nearest_unrecruited(self.player.position, TALK_REACH) {
                let npc = self.npcs.list[idx];
                let mut prompt = StackText::<64>::new();
                let _ = write!(prompt, "[E] TALK TO {} ({})", npc.name, npc.role.label());
                draw_text_centered(renderer, prompt.as_str(), 0.5, 0.74, 0.0062, 0.017, amber);
            }
        }
    }
}
