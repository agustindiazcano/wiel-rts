//! Quick-select overlay (`Q`): hold `Q` to choose a configured weapon, grenade type or engineering
//! tool from the slots configured in the inventory (`I`). A short tap on `Q` quick-swaps weapons.

use std::fmt::Write as _;

use glam::Vec2;
use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use winit::keyboard::KeyCode;

use crate::game::items::{GrenadeKind, ToolKind};
use crate::game::Game;

/// Seconds `Q` must be held before the quick-select panel opens (shorter = quick-swap).
const HOLD_DELAY: f32 = 0.16;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SlotPick {
    Weapon(usize),
    Grenade(usize),
    Tool(usize),
}

#[derive(Default, Debug)]
pub struct QuickSlot {
    pub open: bool,
    held: f32,
    down: bool,
    hover: Option<SlotPick>,
}

impl QuickSlot {
    pub fn close(&mut self) {
        self.open = false;
        self.held = 0.0;
        self.hover = None;
    }
}

/// Geometry of the 3-row quick-select overlay in normalized screen coordinates.
fn slot_rect(pick: SlotPick) -> (f32, f32, f32, f32) {
    match pick {
        SlotPick::Weapon(i) => {
            let w = 0.135;
            let gap = 0.010;
            let total = 4.0 * w + 3.0 * gap;
            let x0 = 0.5 - total * 0.5;
            (x0 + i as f32 * (w + gap), 0.36, w, 0.068)
        }
        SlotPick::Grenade(i) => {
            let w = 0.165;
            let gap = 0.014;
            let total = 2.0 * w + gap;
            let x0 = 0.5 - total * 0.5;
            (x0 + i as f32 * (w + gap), 0.455, w, 0.062)
        }
        SlotPick::Tool(i) => {
            let w = 0.145;
            let gap = 0.012;
            let total = 3.0 * w + 2.0 * gap;
            let x0 = 0.5 - total * 0.5;
            (x0 + i as f32 * (w + gap), 0.545, w, 0.062)
        }
    }
}

fn pick_at(at: Vec2) -> Option<SlotPick> {
    let all = [
        SlotPick::Weapon(0),
        SlotPick::Weapon(1),
        SlotPick::Weapon(2),
        SlotPick::Weapon(3),
        SlotPick::Grenade(0),
        SlotPick::Grenade(1),
        SlotPick::Tool(0),
        SlotPick::Tool(1),
        SlotPick::Tool(2),
    ];
    all.into_iter().find(|&p| {
        let (x, y, w, h) = slot_rect(p);
        at.x >= x && at.x <= x + w && at.y >= y && at.y <= y + h
    })
}

impl Game {
    /// Whether `Q` is available for the quick-select wheel right now.
    pub(super) fn quickslot_allowed(&self) -> bool {
        if !self.player.alive
            || self.camera.is_command()
            || self.vehicles.driving.is_some()
            || self.menu.open
            || self.shop.open
            || self.bag.open
            || self.editor.active
            || self.lab.active
            || self.cinematic_active()
            || self.gear.camera.is_some()
        {
            return false;
        }
        // In FPS while aiming down sights or stuck to cover, Q leans left.
        if self.camera.is_fps() && self.player.leans(&self.input) {
            return false;
        }
        true
    }

    pub(super) fn update_quickslot(&mut self, dt: f32) {
        if !self.quickslot_allowed() {
            self.quickslot.close();
            self.quickslot.down = false;
            return;
        }
        let q_down = self.input.is_key_down(KeyCode::KeyQ);
        let was_down = self.quickslot.down;
        self.quickslot.down = q_down;

        if q_down {
            self.quickslot.held += dt;
            if self.quickslot.held >= HOLD_DELAY {
                self.quickslot.open = true;
                let mouse = self.input.mouse_pos / Vec2::new(self.screen_w.max(1.0), self.screen_h.max(1.0));
                if let Some(p) = pick_at(mouse) {
                    self.quickslot.hover = Some(p);
                }
                // Keyboard shortcuts while holding Q
                for (key, pick) in [
                    (KeyCode::Digit1, SlotPick::Weapon(0)),
                    (KeyCode::Digit2, SlotPick::Weapon(1)),
                    (KeyCode::Digit3, SlotPick::Weapon(2)),
                    (KeyCode::Digit4, SlotPick::Weapon(3)),
                    (KeyCode::Digit5, SlotPick::Grenade(0)),
                    (KeyCode::Digit6, SlotPick::Grenade(1)),
                    (KeyCode::Digit7, SlotPick::Tool(0)),
                    (KeyCode::Digit8, SlotPick::Tool(1)),
                    (KeyCode::Digit9, SlotPick::Tool(2)),
                ] {
                    if self.input.is_key_just_pressed(key) {
                        self.apply_quickslot(pick);
                        self.quickslot.close();
                        return;
                    }
                }
            }
        } else if was_down {
            if self.quickslot.open {
                if let Some(pick) = self.quickslot.hover {
                    self.apply_quickslot(pick);
                }
            } else {
                // Short tap on Q: quick-swap weapon
                if self.player.quick_swap() {
                    self.sound.click();
                }
            }
            self.quickslot.close();
        }
    }

    pub fn apply_quickslot(&mut self, pick: SlotPick) {
        match pick {
            SlotPick::Weapon(i) => {
                if let Some(w) = self.player.inventory.loadout.weapons.get(i).copied().flatten() {
                    if self.player.equip_weapon(w) {
                        self.sound.click();
                    }
                }
            }
            SlotPick::Grenade(i) => {
                if i < self.player.inventory.loadout.grenades.len() {
                    self.player.inventory.loadout.active_grenade = i as u8;
                    self.player.ready = self.player.inventory.loadout.active_grenade_kind().item_kind();
                    self.sound.click();
                }
            }
            SlotPick::Tool(i) => {
                if let Some(t) = self.player.inventory.loadout.tools.get(i).copied().flatten() {
                    if self.player.inventory.equip_tool(t) {
                        self.sound.click();
                    }
                }
            }
        }
    }

    pub(super) fn render_quickslot(&self, renderer: &mut Renderer) {
        if !self.quickslot.open {
            return;
        }
        let amber = [0.96, 0.74, 0.24, 1.0];
        let pale = [0.92, 0.93, 0.86, 0.96];
        let muted = [0.60, 0.64, 0.56, 0.90];
        let active_green = [0.32, 0.84, 0.44, 1.0];
        let active_cyan = [0.34, 0.82, 0.96, 1.0];

        renderer.submit_hud_rect(0.20, 0.30, 0.60, 0.355, [0.04, 0.05, 0.05, 0.86]);
        renderer.submit_hud_rect(0.20, 0.30, 0.60, 0.005, amber);
        draw_text_centered(renderer, "QUICK LOADOUT (CONFIGURE IN INVENTORY: I)", 0.5, 0.318, 0.0068, 0.018, amber);

        let lo = &self.player.inventory.loadout;
        let pack = &self.player.inventory.pack;

        // Weapons row
        for i in 0..4usize {
            let pick = SlotPick::Weapon(i);
            let (x, y, w, h) = slot_rect(pick);
            let hovered = self.quickslot.hover == Some(pick);
            let weap = lo.weapons[i].filter(|&wk| self.player.inventory.is_owned(wk));
            let is_active = lo.active_tool.is_none() && weap == Some(self.player.inventory.active);
            let border = if hovered { amber } else if is_active { active_green } else { [0.28, 0.30, 0.24, 0.9] };
            renderer.submit_hud_rect(x, y, w, h, border);
            renderer.submit_hud_rect(x + 0.002, y + 0.003, w - 0.004, h - 0.006, [0.10, 0.11, 0.10, 0.95]);
            let mut top = StackText::<24>::new();
            let _ = write!(top, "[{}] {}", i + 1, weap.map_or("EMPTY", |wk| wk.stats().name));
            draw_text_centered(renderer, top.as_str(), x + w * 0.5, y + 0.015, 0.0048, 0.013, if weap.is_some() { pale } else { muted });
            if let Some(wk) = weap {
                let mut sub = StackText::<24>::new();
                let _ = write!(sub, "{}/{}", self.player.inventory.rounds(wk), wk.stats().mag);
                draw_text_centered(renderer, sub.as_str(), x + w * 0.5, y + 0.040, 0.0046, 0.012, amber);
            }
        }

        // Grenades row
        for i in 0..2usize {
            let pick = SlotPick::Grenade(i);
            let (x, y, w, h) = slot_rect(pick);
            let hovered = self.quickslot.hover == Some(pick);
            let g = lo.grenades[i].unwrap_or(if i == 0 { GrenadeKind::Frag } else { GrenadeKind::Flash });
            let count = self.player.inventory.grenades_of(g);
            let is_active = lo.active_grenade as usize == i;
            let border = if hovered { amber } else if is_active { amber } else { [0.28, 0.30, 0.24, 0.9] };
            renderer.submit_hud_rect(x, y, w, h, border);
            renderer.submit_hud_rect(x + 0.002, y + 0.003, w - 0.004, h - 0.006, [0.11, 0.11, 0.09, 0.95]);
            let mut top = StackText::<24>::new();
            let _ = write!(top, "[G{}] {}", i + 1, g.short());
            draw_text_centered(renderer, top.as_str(), x + w * 0.5, y + 0.013, 0.0050, 0.013, if count > 0 { pale } else { muted });
            let mut sub = StackText::<16>::new();
            let _ = write!(sub, "X{}", count);
            draw_text_centered(renderer, sub.as_str(), x + w * 0.5, y + 0.036, 0.0048, 0.012, if count > 0 { amber } else { muted });
        }

        // Tools row
        for i in 0..3usize {
            let pick = SlotPick::Tool(i);
            let (x, y, w, h) = slot_rect(pick);
            let hovered = self.quickslot.hover == Some(pick);
            let t = lo.tools[i].unwrap_or(ToolKind::ALL[i]);
            let item = pack.find(t.item_kind()).map(|k| pack.items()[k]);
            let is_active = lo.active_tool == Some(t);
            let border = if hovered { amber } else if is_active { active_cyan } else { [0.28, 0.30, 0.24, 0.9] };
            renderer.submit_hud_rect(x, y, w, h, border);
            renderer.submit_hud_rect(x + 0.002, y + 0.003, w - 0.004, h - 0.006, [0.09, 0.11, 0.12, 0.95]);
            let mut top = StackText::<24>::new();
            let _ = write!(top, "[{}] {}", i + 7, t.short());
            draw_text_centered(renderer, top.as_str(), x + w * 0.5, y + 0.013, 0.0050, 0.013, if item.is_some() { pale } else { muted });
            let mut sub = StackText::<16>::new();
            match item {
                Some(_it) if t == ToolKind::Hammer => {
                    let planks: u32 = pack.items().iter().filter(|x| x.kind == crate::game::items::ItemKind::Planks).map(|x| x.count as u32).sum();
                    let _ = write!(sub, "PLANKS: {}", planks);
                }
                Some(it) => {
                    let _ = write!(sub, "{}%", it.count);
                }
                None => {
                    let _ = sub.write_str("NONE");
                }
            }
            draw_text_centered(renderer, sub.as_str(), x + w * 0.5, y + 0.036, 0.0046, 0.012, if item.is_some() { active_cyan } else { muted });
        }

        draw_text_centered(renderer, "RELEASE Q TO EQUIP   TAP Q: QUICK SWAP   I: EDIT SLOTS", 0.5, 0.625, 0.0048, 0.013, muted);
    }
}
