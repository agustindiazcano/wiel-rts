//! Quick-select overlay (`Q`): hold `Q` to choose a configured weapon, grenade type or engineering
//! tool from the slots configured in the inventory (`I`). A short tap on `Q` quick-swaps weapons.

use std::fmt::Write as _;

use glam::Vec2;
use wiel_engine::font::StackText;
use crate::game::ui::{self, Tone, AMBER, FAINT, GREEN, INK};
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
        ui::panel(renderer, [0.195, 0.285, 0.610, 0.385]);
        ui::center(renderer, "QUICK LOADOUT", 0.5, 0.308, 0.0230, INK);

        let lo = &self.player.inventory.loadout;
        let pack = &self.player.inventory.pack;

        // Weapons row
        for i in 0..4usize {
            let pick = SlotPick::Weapon(i);
            let (x, y, w, h) = slot_rect(pick);
            let hovered = self.quickslot.hover == Some(pick);
            let weap = lo.weapons[i].filter(|&wk| self.player.inventory.is_owned(wk));
            let is_active = lo.active_tool.is_none() && weap == Some(self.player.inventory.active);
            let mut sub = StackText::<24>::new();
            if let Some(wk) = weap {
                let _ = write!(sub, "{}/{}", self.player.inventory.rounds(wk), wk.stats().mag);
            }
            slot(renderer, [x, y, w, h], i + 1, weap.map_or("EMPTY", |wk| wk.stats().name), sub.as_str(), weap.is_some(), is_active, hovered);
        }

        // Grenades row
        for i in 0..2usize {
            let pick = SlotPick::Grenade(i);
            let (x, y, w, h) = slot_rect(pick);
            let hovered = self.quickslot.hover == Some(pick);
            let g = lo.grenades[i].unwrap_or(if i == 0 { GrenadeKind::Frag } else { GrenadeKind::Flash });
            let count = self.player.inventory.grenades_of(g);
            let is_active = lo.active_grenade as usize == i;
            let mut sub = StackText::<24>::new();
            let _ = write!(sub, "X{}", count);
            slot(renderer, [x, y, w, h], i + 5, g.short(), sub.as_str(), count > 0, is_active, hovered);
        }

        // Tools row
        for i in 0..3usize {
            let pick = SlotPick::Tool(i);
            let (x, y, w, h) = slot_rect(pick);
            let hovered = self.quickslot.hover == Some(pick);
            let t = lo.tools[i].unwrap_or(ToolKind::ALL[i]);
            let item = pack.find(t.item_kind()).map(|k| pack.items()[k]);
            let is_active = lo.active_tool == Some(t);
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
            slot(renderer, [x, y, w, h], i + 7, t.short(), sub.as_str(), item.is_some(), is_active, hovered);
        }

        ui::keys_centered(renderer, &[("RELEASE Q", "EQUIP"), ("TAP Q", "SWAP"), ("I", "EDIT")], 0.5, 0.634, 0.0135);
    }
}

/// A place of the selector: its number, what is in it and how much is left.
#[allow(clippy::too_many_arguments)]
fn slot(r: &mut Renderer, rect: [f32; 4], number: usize, name: &str, left: &str, full: bool, active: bool, hovered: bool) {
    let [x, y, w, _] = rect;
    let ink = ui::row(r, rect, if active { Tone::Active } else { Tone::Plain }, hovered);
    let mut key = StackText::<8>::new();
    let _ = write!(key, "{number}");
    ui::text(r, key.as_str(), x + 0.009, y + 0.010, 0.0130, if hovered { AMBER } else { FAINT });
    let wide = ui::width(r, name, 0.0170).min(w - 0.040);
    ui::text_in(r, name, x + (w - wide) * 0.5, y + 0.013, wide, 0.0170, if full { ink } else { FAINT });
    ui::center(r, left, x + w * 0.5, y + 0.0385, 0.0150, if !full { FAINT } else if active { GREEN } else { AMBER });
}
