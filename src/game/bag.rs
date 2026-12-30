//! Inventory screen (`I`): the backpack of a unit on the left and, on the right, whatever is at hand:
//! a body, things on the ground or another soldier. The battle waits while it is open.

use std::fmt::Write;

use glam::{Vec2, Vec3};
use winit::keyboard::KeyCode;

use wiel_engine::font::{draw_text, measure_width, StackText};
use wiel_engine::renderer::Renderer;

use crate::game::allies::Vital;
use crate::game::items::{ArmorKind, Food, Gadget, Item, ItemKind, Loadout, Spot, CARRY, COLS, ROWS};
use crate::game::loot::{ally_name, Refusal, Side};
use crate::game::ui;
use crate::game::weapons::WeaponKind;
use crate::game::Game;

/// Pixels that the mouse moves before a click becomes a drag, and seconds between two clicks.
const SLOP: f32 = 6.0;
const TWICE: f32 = 0.35;
/// How close to a bag the cursor of the command view has to be.
const POINTED: f32 = 1.6;

const ORDERS: [(&str, KeyCode); 5] = [("ENTER: USE", KeyCode::Enter), ("F: PASS", KeyCode::KeyF), ("X: DROP", KeyCode::KeyX), ("T: TAKE ALL", KeyCode::KeyT), ("I: CLOSE", KeyCode::KeyI)];
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Focus {
    All,
    Weapons,
    Ammo,
    Ordnance,
    Aid,
    Gear,
}

const TABS: [(Focus, &str); 6] = [
    (Focus::All, "ALL"),
    (Focus::Weapons, "WEAPONS"),
    (Focus::Ammo, "AMMO"),
    (Focus::Ordnance, "ORDNANCE"),
    (Focus::Aid, "AID"),
    (Focus::Gear, "GEAR"),
];

impl Focus {
    fn matches(self, kind: ItemKind) -> bool {
        use ItemKind::*;
        self == Self::All || self == match kind {
            Weapon(_) => Self::Weapons,
            Mag(_) => Self::Ammo,
            Grenade | Smoke | Stun | Flashbang | BreachCharge | Gadget(_) => Self::Ordnance,
            Food(_) | Ration | Bandage | Medkit | Defibrillator | Adrenaline => Self::Aid,
            Armor(_) | JerryCan | Welder | RepairKit | Hammer | Extinguisher | Planks => Self::Gear,
        }
    }
}

pub(super) fn model(kind:ItemKind) -> Option<super::ids::MeshId> {
            use super::ids::MeshId as M;
            use ItemKind::*;
            Some(match kind {
                Weapon(w)=>w.mesh(), Mag(w)=>w.mag_mesh(), Grenade=>M::HandGrenade,
                Stun | Flashbang=>M::StunGrenade, Smoke=>M::SmokeGrenade,
                Medkit=>M::MedCase, Bandage=>M::BandageRoll, JerryCan=>M::JerryCan,
                Ration=>M::FieldRation, Gadget(g)=>super::gadgets::mesh_of(g),
                Food(f)=>match f {
                    super::items::Food::Can=>M::TinCan, super::items::Food::Water=>M::WaterBottle,
                    super::items::Food::Bread=>M::Bread, super::items::Food::Apple=>M::Apple,
                    super::items::Food::Bananas=>M::Bananas,
                },
                _=>return None,
            })
        }

fn inside([x, y, w, h]: [f32; 4], at: Vec2) -> bool {
    (x..x + w).contains(&at.x) && (y..y + h).contains(&at.y)
}

/// An item on its way with the mouse.
#[derive(Copy, Clone, Debug)]
struct Held {
    from: Side,
    item: usize,
    turned: bool,
    press: Vec2,
    /// Cells from the corner of the item to the mouse.
    grip: Vec2,
    moved: bool,
}

#[derive(Debug)]
pub struct Bag {
    pub open: bool,
    focus: Focus,
    who: Side,
    other: Option<Side>,
    held: Option<Held>,
    picked: Option<(Side, usize)>,
    note: Refusal,
    pub(super) clock: f32,
    last_click: (f32, Option<(Side, usize)>),
    was: (bool, bool),
}

impl Default for Bag {
    fn default() -> Self {
        Self { open: false, focus: Focus::All, who: Side::Player, other: None, held: None, picked: None, note: "", clock: 0.0, last_click: (-1.0, None), was: (false, false) }
    }
}

/// Where the two grids are, as parts of the screen.
#[derive(Copy, Clone)]
struct Layout {
    left: Vec2,
    right: Vec2,
    cell: Vec2,
}

impl Layout {
    fn new(aspect: f32) -> Self {
        // Square cells, smaller on narrow screens
        let w = (0.060 / aspect).min(0.90 / (COLS as f32 * 2.0 + 1.5));
        let cell = Vec2::new(w, w * aspect);
        let (width, top) = (w * COLS as f32, 0.252);
        Self { left: Vec2::new(0.5 - w * 0.75 - width, top), right: Vec2::new(0.5 + w * 0.75, top), cell }
    }

    fn span(&self) -> f32 {
        1.0 - 2.0 * self.left.x
    }

    fn panel(&self) -> [f32; 4] {
        [self.left.x - 0.016, 0.028, self.span() + 0.032, 0.944]
    }

    fn strip(&self, i: usize, count: usize, y: f32, h: f32) -> [f32; 4] {
        let step = (self.span() + 0.004) / count as f32;
        [self.left.x + i as f32 * step, y, step - 0.004, h]
    }

    fn tab(&self, i: usize) -> [f32; 4] {
        self.strip(i, TABS.len(), 0.105, 0.047)
    }

    fn slot(&self, i: usize) -> [f32; 4] {
        self.strip(i, 7, 0.689, 0.067)
    }

    fn action(&self, i: usize) -> [f32; 4] {
        self.strip(i, ORDERS.len(), 0.861, 0.048)
    }

    /// Cell of the grid at `corner` under `at`, also outside of it.
    fn cell_at(&self, corner: Vec2, at: Vec2) -> Vec2 {
        (at - corner) / self.cell
    }

    fn holds(cell: Vec2) -> bool {
        cell.x >= 0.0 && cell.y >= 0.0 && cell.x < COLS as f32 && cell.y < ROWS as f32
    }
}

impl Game {
    /// Opens the backpack of `who`, next to `other` or to whatever is at hand.
    pub fn open_bag(&mut self, who: Side, other: Option<Side>) {
        self.allies.allies.iter_mut().filter(|a| !matches!(a.vital, Vital::Dead(_))).for_each(|a| a.stow());
        let other = other.or_else(|| self.at_hand(who, None, true));
        self.bag = Bag { open: true, who, other, was: (self.input.left_down, self.input.right_down), ..Bag::default() };
        self.sound.click();
    }

    /// I: the player's backpack; in the command view, that of the selected soldier, or the bag under the cursor.
    pub(super) fn toggle_bag(&mut self) {
        if self.bag.open {
            self.close_bag();
            return;
        }
        if self.lab.active || self.vehicles.driving.is_some() || self.cinematic_active() {
            return;
        }
        if !self.camera.is_command() {
            return self.open_bag(Side::Player, None);
        }
        let list = &self.allies.allies;
        let who = if self.player_selected { None } else { list.iter().position(|a| a.selected && a.is_up()) }.map_or(Side::Player, Side::Ally);
        let pointed = self.pick_ground().and_then(|p| {
            let far = |at: Vec3| Vec2::new(at.x, at.z).distance(p);
            self.loot.list.iter().filter(|s| !s.pack.is_empty() && far(s.pos) < POINTED).min_by(|a, b| far(a.pos).total_cmp(&far(b.pos)))
        });
        self.open_bag(who, pointed.map(|s| Side::Stash(s.id)));
    }

    pub(super) fn close_bag(&mut self) {
        self.bag.open = false;
        self.bag.held = None;
    }

    /// The next thing or unit within reach of `who` after `now`, or before it.
    fn at_hand(&self, who: Side, now: Option<Side>, forward: bool) -> Option<Side> {
        let stashes = self.loot.list.iter().filter(|s| !s.pack.is_empty()).map(|s| Side::Stash(s.id));
        let units = std::iter::once(Side::Player).chain((0..self.allies.allies.len()).map(Side::Ally));
        let near = || stashes.clone().chain(units.clone()).filter(|&s| s != who && self.reaches(who, s));
        let count = near().count();
        let next = match now.and_then(|n| near().position(|s| s == n)) {
            Some(k) => (k + if forward { 1 } else { count - 1 }) % count,
            // The closest one, bodies and things before people.
            None => {
                let at = self.feet_of(who)?;
                let far = |s: Side| self.feet_of(s).map_or(f32::MAX, |p| p.distance(at)) + if matches!(s, Side::Stash(_)) { 0.0 } else { 10.0 };
                return near().min_by(|&a, &b| far(a).total_cmp(&far(b)));
            }
        };
        near().nth(next)
    }

    /// The next living unit of the squad.
    fn next_unit(&self, forward: bool) -> Side {
        let n = self.allies.allies.len() + 1;
        let place = |s: Side| if let Side::Ally(i) = s { i + 1 } else { 0 };
        let side = |k: usize| if k == 0 { Side::Player } else { Side::Ally(k - 1) };
        let step = if forward { 1 } else { n - 1 };
        let alive = |s: Side| match s {
            Side::Ally(i) => !matches!(self.allies.allies[i].vital, Vital::Dead(_)),
            _ => true,
        };
        (1..=n).map(|k| side((place(self.bag.who) + k * step) % n)).find(|&s| alive(s)).unwrap_or(Side::Player)
    }

    fn aspect(&self) -> f32 {
        (self.screen_w / self.screen_h).max(0.5)
    }

    /// Grid and cell under the mouse.
    fn pointed_cell(&self, at: Vec2) -> Option<(Side, Vec2)> {
        let l = Layout::new(self.aspect());
        [(Some(self.bag.who), l.left), (self.bag.other, l.right)].into_iter().find_map(|(side, corner)| {
            let cell = l.cell_at(corner, at);
            side.filter(|_| Layout::holds(cell)).map(|s| (s, cell))
        })
    }

    /// The grid next to `side`.
    fn across(&self, side: Side) -> Option<Side> {
        if side == self.bag.who { self.bag.other } else { Some(self.bag.who) }
    }

    fn pass(&mut self, from: Side, k: usize, to: Side, spot: Option<Spot>) -> Result<(), Refusal> {
        if !self.reaches(self.bag.who, from) || !self.reaches(self.bag.who, to) {
            return Err("TOO FAR: GO THERE TO TAKE IT");
        }
        self.move_item(from, k, to, spot)
    }

    fn drop_picked(&mut self, from: Side, k: usize) -> Result<(), Refusal> {
        let id = self.drop_item(from, k)?;
        if from == self.bag.who && self.bag.other.is_none_or(|o| matches!(o, Side::Stash(s) if self.loot.get(s).is_none())) {
            self.bag.other = Some(Side::Stash(id));
        }
        Ok(())
    }

    fn bag_order(&mut self, key: KeyCode) -> Result<(), Refusal> {
        const NONE: Refusal = "CHOOSE SOMETHING FIRST";
        let picked = self.bag.picked;
        match key {
            KeyCode::Enter => {
                let (side, k) = picked.ok_or(NONE)?;
                self.use_item(side, k)
            }
            KeyCode::KeyF => {
                let (side, k) = picked.ok_or(NONE)?;
                let to = self.across(side).ok_or("NOTHING AT HAND: X DROPS IT")?;
                self.pass(side, k, to, None)
            }
            KeyCode::KeyX => {
                let (side, k) = picked.ok_or(NONE)?;
                self.drop_picked(side, k)
            }
            KeyCode::KeyT => {
                let from = self.bag.other.ok_or("NOTHING AT HAND")?;
                if !self.reaches(self.bag.who, from) {
                    return Err("TOO FAR: GO THERE TO TAKE IT");
                }
                if self.take_all(from, self.bag.who) == 0 { Err("NO ROOM THERE") } else { Ok(()) }
            }
            _ => {
                self.close_bag();
                Ok(())
            }
        }
    }

    fn loadout_of(&self, side: Side) -> Option<&Loadout> {
        match side {
            Side::Player => Some(&self.player.inventory.loadout),
            Side::Ally(i) => self.allies.allies.get(i).map(|a| &a.kit.inventory.loadout),
            Side::Stash(_) => None,
        }
    }

    fn loadout_mut(&mut self, side: Side) -> Option<&mut Loadout> {
        match side {
            Side::Player => Some(&mut self.player.inventory.loadout),
            Side::Ally(i) => self.allies.allies.get_mut(i).map(|a| &mut a.kit.inventory.loadout),
            Side::Stash(_) => None,
        }
    }

    /// Assigns the picked/hovered item to a Q-wheel quick slot (digits 1-4 for weapons, 5-6 for grenades).
    fn assign_quick_slot(&mut self, slot: usize, is_grenade: bool) -> Result<(), Refusal> {
        let (side, k) = self.bag.picked.ok_or("CHOOSE AN ITEM FIRST")?;
        if side != self.bag.who {
            return Err("TAKE IT INTO YOUR BACKPACK FIRST");
        }
        let kind = self.pack_of(side).and_then(|p| p.items().get(k)).map(|i| i.kind).ok_or("NOTHING THERE")?;
        if is_grenade {
            let g = kind.grenade_kind().ok_or("NOT A GRENADE")?;
            if let Some(lo) = self.loadout_mut(side) {
                lo.assign_grenade(slot, g);
                lo.active_grenade = slot as u8;
            }
        } else if let ItemKind::Weapon(w) = kind {
            if let Some(lo) = self.loadout_mut(side) {
                lo.assign_weapon(slot, w);
            }
        } else if let Some(t) = kind.tool_kind() {
            if slot >= 3 {
                return Err("USE SLOTS 1 TO 3 FOR TOOLS");
            }
            if let Some(lo) = self.loadout_mut(side) {
                lo.assign_tool(slot, t);
            }
        } else {
            return Err("ONLY WEAPONS OR TOOLS FIT HERE");
        }
        self.bag.note = "";
        self.sound.click();
        Ok(())
    }

    /// One frame of the screen, with the battle stopped.
    pub(super) fn update_bag(&mut self, dt: f32) {
        self.bag.clock += dt;
        let pressed = |g: &Self, k: KeyCode| g.input.is_key_just_pressed(k);
        for (key, forward) in [(KeyCode::KeyA, false), (KeyCode::KeyD, true)] {
            if pressed(self, key) {
                let who = self.next_unit(forward);
                (self.bag.who, self.bag.held, self.bag.picked) = (who, None, None);
                self.bag.other = self.at_hand(who, None, true);
                self.sound.click();
            }
        }
        for (key, forward) in [(KeyCode::KeyQ, false), (KeyCode::KeyE, true)] {
            if pressed(self, key) {
                (self.bag.held, self.bag.picked) = (None, None);
                self.bag.other = self.at_hand(self.bag.who, self.bag.other, forward);
                self.sound.click();
            }
        }
        if let Some(h) = self.bag.held.as_mut().filter(|_| self.input.is_key_just_pressed(KeyCode::KeyR)) {
            (h.turned, h.grip) = (!h.turned, Vec2::new(h.grip.y, h.grip.x));
        }

        let mouse = self.input.mouse_pos;
        let at = mouse / Vec2::new(self.screen_w, self.screen_h);
        let (left, right) = (self.input.left_down, self.input.right_down);
        let was = std::mem::replace(&mut self.bag.was, (left, right));
        let under = self.pointed_cell(at).and_then(|(side, cell)| self.pack_of(side)?.at(cell.x as u8, cell.y as u8).map(|k| (side, k, cell)));
        let mut order = ORDERS.iter().map(|o| o.1).find(|&k| k != KeyCode::KeyI && pressed(self, k));
        let mut result = Ok(());

        // Digit keys 1..4 assign weapon/tool quick slots; 5..6 assign grenade quick slots.
        for (key, slot, is_g) in [
            (KeyCode::Digit1, 0, false),
            (KeyCode::Digit2, 1, false),
            (KeyCode::Digit3, 2, false),
            (KeyCode::Digit4, 3, false),
            (KeyCode::Digit5, 0, true),
            (KeyCode::Digit6, 1, true),
        ] {
            if pressed(self, key) {
                if let Some((s, k, _)) = under {
                    self.bag.picked = Some((s, k));
                }
                result = self.assign_quick_slot(slot, is_g);
            }
        }

        let layout = Layout::new(self.aspect());
        if left && !was.0 {
            if let Some(i) = (0..TABS.len()).find(|&i| inside(layout.tab(i), at)) {
                self.bag.focus = TABS[i].0;
                self.bag.last_click.1 = None;
                self.sound.click();
            } else if let Some(idx) = (0..7).find(|&i| inside(layout.slot(i), at)) {
                match idx {
                    0..=3 => {
                        if self.bag.picked.is_some() {
                            result = self.assign_quick_slot(idx, false);
                        }
                    }
                    4..=5 => {
                        let gslot = idx - 4;
                        if self.bag.picked.is_some() {
                            result = self.assign_quick_slot(gslot, true);
                        } else if let Some(lo) = self.loadout_mut(self.bag.who) {
                            lo.active_grenade = gslot as u8;
                            self.sound.click();
                        }
                    }
                    6 => {
                        // Armor slot: unequip worn armor if nothing is picked, or equip picked armor
                        if let Some((s, k)) = self.bag.picked {
                            if s != self.bag.who {
                                result = Err("TAKE IT INTO YOUR BACKPACK FIRST");
                            } else if matches!(self.pack_of(s).and_then(|p| p.items().get(k)).map(|i| i.kind), Some(ItemKind::Armor(_))) {
                                result = self.use_item(s, k);
                                if result.is_ok() {
                                    self.bag.picked = None;
                                }
                            } else {
                                result = Err("SELECT ARMOR TO EQUIP IT");
                            }
                        } else {
                            let ok = match self.bag.who {
                                Side::Player => self.player.inventory.unequip_armor(),
                                Side::Ally(i) => self.allies.allies[i].kit.inventory.unequip_armor(),
                                Side::Stash(_) => false,
                            };
                            if ok {
                                self.sound.click();
                            } else if self.loadout_of(self.bag.who).is_some_and(|lo| lo.armor.is_some()) {
                                result = Err("NO ROOM IN BACKPACK FOR ARMOR");
                            }
                        }
                    }
                    _ => {}
                }
            } else if let Some(i) = (0..ORDERS.len()).find(|&i| inside(layout.action(i), at)) {
                // Keep the selected item until the command has consumed it.
                order = Some(ORDERS[i].1);
            } else {
                self.bag.picked = under.map(|(s, k, _)| (s, k));
                if let Some((from, item, cell)) = under {
                    let i = self.pack_of(from).map_or(Item::new(ItemKind::Bandage), |p| p.items()[item]);
                    self.bag.held = Some(Held { from, item, turned: i.turned, press: mouse, grip: cell - Vec2::new(i.x as f32, i.y as f32), moved: false });
                }
            }
        }
        if let Some(h) = &mut self.bag.held {
            h.moved |= h.press.distance(mouse) > SLOP;
        }
        if !left {
            if let Some(h) = self.bag.held.take() {
                let twice = self.bag.last_click.1 == Some((h.from, h.item)) && self.bag.clock - self.bag.last_click.0 < TWICE;
                self.bag.last_click = (self.bag.clock, Some((h.from, h.item)));
                if h.moved {
                    result = self.let_go(h, at);
                } else if twice {
                    order = Some(KeyCode::Enter);
                }
            }
        }
        if let Some((side, k, _)) = under.filter(|_| right && !was.1 && self.bag.held.is_none()) {
            self.bag.picked = Some((side, k));
            order = Some(KeyCode::KeyF);
        }
        if let Some(key) = order {
            result = self.bag_order(key);
            if result.is_ok() {
                (self.bag.picked, self.bag.held) = (None, None);
            }
        }
        match result {
            Err(why) => self.bag.note = why,
            Ok(()) if order.is_some() || left && !was.0 => self.bag.note = "",
            Ok(()) => {}
        }
        // An empty bag on the ground is no longer there.
        if let Some(Side::Stash(id)) = self.bag.other {
            if self.loot.get(id).is_none_or(|s| s.pack.is_empty() && !s.body) {
                self.bag.other = self.at_hand(self.bag.who, None, true);
            }
        }
    }

    /// Where the corner of the held item would go.
    fn landing(h: &Held, cell: Vec2) -> Option<Spot> {
        let corner = (cell - h.grip).round();
        (corner.x >= 0.0 && corner.y >= 0.0).then_some((corner.x as u8, corner.y as u8, h.turned))
    }

    fn let_go(&mut self, h: Held, at: Vec2) -> Result<(), Refusal> {
        self.bag.picked = None;
        if let Some((to, cell)) = self.pointed_cell(at) {
            let spot = Self::landing(&h, cell).ok_or("NO ROOM THERE")?;
            return self.pass(h.from, h.item, to, Some(spot));
        }
        let l = Layout::new(self.aspect());
        if inside(l.panel(), at) { Ok(()) } else { self.drop_picked(h.from, h.item) }
    }

    fn side_name(&self, side: Side, out: &mut StackText<64>) {
        let _ = match side {
            Side::Player => write!(out, "{} (YOU)   HP {:.0}/{:.0}", self.player.role.map_or("OFFICER", |r| match r {
                crate::game::allies::Role::Rifleman => "RIFLEMAN",
                crate::game::allies::Role::Smg => "SMG SOLDIER",
                crate::game::allies::Role::Gunner => "GUNNER",
                crate::game::allies::Role::Medic => "MEDIC",
            }), self.player.hp, self.player.max_hp),
            Side::Ally(i) => {
                let a = &self.allies.allies[i];
                write!(out, "{} {}   {}", ally_name(a), i + 1, if a.is_up() { "HP " } else { "WOUNDED" }).and_then(|_| if a.is_up() { write!(out, "{:.0}/{:.0}", a.hp, a.max_hp) } else { Ok(()) })
            }
            Side::Stash(id) => match self.loot.get(id) {
                Some(s) if s.body => write!(out, "{} (DEAD)", s.name),
                Some(s) => write!(out, "{}", s.name),
                None => Ok(()),
            },
        };
    }

    pub(super) fn render_bag(&self, renderer: &mut Renderer) {
        if !self.bag.open {
            return;
        }
        let aspect = self.aspect();
        let l = Layout::new(aspect);
        let width = l.cell.x * COLS as f32;
        let (amber, pale, muted, warn) = (ui::AMBER, ui::INK, ui::DIM, ui::RED);
        let bg=l.panel();
        renderer.submit_hud_round(bg,ui::R,ui::hex(0x437184,0.08),ui::hex(0x12202B,0.04));

        let start = l.left.x;
        let end = start + l.span();
        ui::heading(renderer, "INVENTORY", start, 0.040, l.span() * 0.50, 0.055, pale);
        ui::right(renderer, "BATTLE PAUSED", end, 0.061, 0.017, ui::CYAN);

        let mouse = self.input.mouse_pos / Vec2::new(self.screen_w, self.screen_h);
        let under = self.pointed_cell(mouse);
        let held = self.bag.held.filter(|h| h.moved);
        let selected = self.bag.picked;
        let shown = self.bag.held.map(|h| (h.from, h.item))
            .or_else(|| under.and_then(|(s, c)| Some((s, self.pack_of(s)?.at(c.x as u8, c.y as u8)?))))
            .or(selected);
        let current = self.inspected();
        let sides = [Some(self.bag.who), self.bag.other];
        for (i, &(category, label)) in TABS.iter().enumerate() {
            let count = sides.iter().flatten().filter_map(|s| self.pack_of(*s))
                .flat_map(|p| p.items()).filter(|item| category.matches(item.kind)).count();
            let mut text = StackText::<32>::new();
            let _ = write!(text, "{label}  {count}");
            let rect = l.tab(i);
            let active = self.bag.focus == category;
            let over = inside(rect, mouse);
            let ink = if active { ui::AMBER } else if over { ui::INK } else { ui::DIM };
            ui::center(renderer, text.as_str(), rect[0]+rect[2]*0.5, rect[1]+0.012, 0.0165, ink);
            renderer.submit_hud_rect(rect[0],rect[1]+rect[3]-0.004,rect[2],if active {0.004} else {0.0016},
                if active || over {ink} else {ui::fade(ink,0.3)});

        }

        for (side, corner, keys) in [(sides[0], l.left, "A/D   UNIT"), (sides[1], l.right, "Q/E   NEARBY")] {
            let mut name = StackText::<64>::new();
            match side {
                Some(s) => self.side_name(s, &mut name),
                None => drop(name.write_str("INSPECTION")),
            }
            ui::heading(renderer, name.as_str(), corner.x, 0.173, width * 0.70, 0.022, pale);
            ui::right(renderer, keys, corner.x + width, 0.176, 0.015, ui::CYAN);
            let Some((side, pack)) = side.and_then(|s| Some((s, self.pack_of(s)?))) else {
                self.pack_report(renderer, &l);
                continue;
            };
            let far = !self.reaches(self.bag.who, side);
            let stash = matches!(side, Side::Stash(_));
            let kilos = pack.weight() + self.loadout_of(side).map_or(0.0, Loadout::armor_weight);
            let occupied: u8 = pack.items().iter().map(|i| {
                let (w, h) = i.extent();
                w * h
            }).sum();
            let mut text = StackText::<64>::new();
            let share = if stash {
                let _ = write!(text, "{kilos:.1} KG");
                occupied as f32 / (COLS * ROWS) as f32
            } else {
                let _ = write!(text, "{kilos:.1} / {CARRY:.0} KG");
                kilos / CARRY
            };
            let color = if far || share > 1.0 { warn } else if share > 0.8 { amber } else { ui::CYAN };
            ui::text_in(renderer, text.as_str(), corner.x, 0.207, width * 0.45, 0.017, color);
            let mut space = StackText::<32>::new();
            let _ = write!(space, "{} FREE CELLS", COLS * ROWS - occupied);
            let status = if far { "TOO FAR / VIEW ONLY" } else if share > 1.0 { "TOO HEAVY TO RUN" } else { space.as_str() };
            ui::right(renderer, status, corner.x + width, 0.207, 0.015, if far || share > 1.0 { warn } else { muted });
            ui::segments(renderer, [corner.x, 0.233, width, 0.007], 30, share, color);

            for y in 0..ROWS {
                for x in 0..COLS {
                    let at = corner + Vec2::new(x as f32, y as f32) * l.cell;
                    renderer.submit_hud_round([at.x + l.cell.x * 0.035, at.y + l.cell.y * 0.035, l.cell.x * 0.93, l.cell.y * 0.93],0.002,ui::hex(0xBBD5DB,0.045),ui::hex(0x738E93,0.025));
                }
            }
            // Where the held item would lie
            if let Some((h, cell)) = held.and_then(|h| under.filter(|u| u.0 == side).map(|u| (h, u.1))) {
                if let Some((kind, (x, y, turned))) = self.pack_of(h.from).map(|p| p.items()[h.item].kind).zip(Self::landing(&h, cell)) {
                    let fits = pack.fits(kind, (x, y, turned), (h.from == side).then_some(h.item)) && !far;
                    let (w, t) = Item { turned, ..Item::new(kind) }.extent();
                    let (w, t) = (w.min(COLS.saturating_sub(x)), t.min(ROWS.saturating_sub(y)));
                    let at = corner + Vec2::new(x as f32, y as f32) * l.cell;
                    let color = ui::fade(if fits { ui::GREEN } else { warn }, 0.45);
                    renderer.submit_hud_round([at.x, at.y, w as f32 * l.cell.x, t as f32 * l.cell.y], ui::R_SMALL, color, color);
                }
            }
            let hands = match side {
                Side::Player => Some(self.player.inventory.active),
                Side::Ally(i) => Some(self.allies.allies[i].weapon),
                Side::Stash(_) => None,
            }
            .and_then(|w| pack.find(ItemKind::Weapon(w)));
            for (k, item) in pack.items().iter().enumerate() {
                if held.is_some_and(|h| (h.from, h.item) == (side, k)) {
                    continue;
                }
                let hover = under.is_some_and(|(s, c)| s == side && pack.at(c.x as u8, c.y as u8) == Some(k));
                let picked = selected == Some((side, k));
                let focused = self.bag.focus.matches(item.kind);
                let edge = if picked || hover { amber } else if hands == Some(k) { ui::CYAN } else { ui::hex(0xA7C9CD, 0.38) };
                let at = corner + Vec2::new(item.x as f32, item.y as f32) * l.cell;
                draw_item(renderer, item, at, l.cell, edge, self.editor.bounds.is_empty());
                let (w, h) = item.extent();
                if hands == Some(k) || picked {
                    renderer.submit_hud_rect(at.x + 0.002, at.y + 0.002, w as f32 * l.cell.x - 0.004, 0.004, edge);
                }
                if !focused && !hover && !picked {
                    renderer.submit_hud_rect(at.x, at.y, w as f32 * l.cell.x, h as f32 * l.cell.y, ui::fade(ui::DARK, 0.72));
                }
            }
        }

        self.quick_slots(renderer, &l, mouse);

        ui::well(renderer, [start, 0.769, l.span(), 0.078]);
        let (x, span) = (start + 0.010, l.span() - 0.020);
        if let Some(item) = current {
            let mut caption = StackText::<128>::new();
            let (w, h) = item.extent();
            let _ = write!(caption, "{}    {:.1} KG    {} X {}", item.kind.name(), item.weight(), w, h);
            let chosen = shown == selected;
            ui::text_in(renderer, caption.as_str(), x, 0.778, span * 0.61, 0.022, if chosen { amber } else { pale });
            let mut detail = StackText::<128>::new();
            let _ = describe(item, &mut detail);
            ui::text_in(renderer, detail.as_str(), x, 0.814, span, 0.018, muted);
        } else {
            ui::text_in(renderer, "SELECT AN ITEM", x, 0.778, span * 0.55, 0.020, pale);
            ui::text_in(renderer, "CLICK A CATEGORY TO HIGHLIGHT ITEMS   /   CLICK A SLOT TO ASSIGN", x, 0.814, span, 0.017, muted);
        }
        if !self.bag.note.is_empty() {
            ui::text_in(renderer, self.bag.note, x + span * 0.62, 0.780, span * 0.38, 0.017, warn);
        } else if let Some((s, k)) = selected {
            if let Some(item) = self.pack_of(s).and_then(|p| p.items().get(k)) {
                let mut label = StackText::<64>::new();
                let _ = write!(label, "SELECTED   {}", item.kind.name());
                ui::text_in(renderer, label.as_str(), x + span * 0.62, 0.780, span * 0.38, 0.016, amber);
            }
        }

        for (k, &(label, key)) in ORDERS.iter().enumerate() {
            let rect = l.action(k);
            let tone = match key {
                KeyCode::KeyX => ui::Tone::Danger,
                KeyCode::KeyF if self.bag.other.is_some() => ui::Tone::Active,
                _ => ui::Tone::Plain,
            };
            let label = if key == KeyCode::KeyF && selected.is_some_and(|(s, _)| s != self.bag.who) { "F: TAKE" } else { label };
            ui::button(renderer, rect, label, 0.018, tone, inside(rect, mouse));
        }
        ui::text_in(renderer, "DRAG TO MOVE     R  ROTATE     RIGHT CLICK  PASS     DOUBLE CLICK  USE", start, 0.932, l.span(), 0.016, muted);

        if let Some((h, item)) = held.and_then(|h| Some((h, *self.pack_of(h.from)?.items().get(h.item)?))) {
            draw_item(renderer, &Item { turned: h.turned, ..item }, mouse - h.grip * l.cell, l.cell, amber, true);
        }
    }

    /// The object under the mouse takes priority over the selected slot.
    fn inspected(&self) -> Option<&Item> {
        let hover = self.pointed_cell(self.input.mouse_pos / self.screen_size())
            .and_then(|(s,c)| Some((s,self.pack_of(s)?.at(c.x as u8,c.y as u8)?)));
        let (s,k)=self.bag.held.map(|h|(h.from,h.item)).or(hover)
            .or(self.bag.picked).unwrap_or((self.bag.who,0));
        self.pack_of(s)?.items().get(k)
    }

    pub(super) fn catalogue(&self, stage:&mut super::studio::Studio<'_>) {
        use glam::Quat;
        use super::ids::MeshId as M;
        let l=Layout::new(self.aspect());
        for (side,corner) in [(Some(self.bag.who),l.left),(self.bag.other,l.right)] {
            let Some(s)=side else {continue};
            let Some(pack)=self.pack_of(s) else {continue};
            for (k,item) in pack.items().iter().enumerate() {
                if self.bag.held.is_some_and(|h| h.moved && h.from==s && h.item==k) {continue}
                let Some(m)=model(item.kind) else {continue};
                let at=corner+Vec2::new(item.x as f32,item.y as f32)*l.cell;
                let (w,h)=item.extent();
                let angle=if matches!(item.kind, ItemKind::Weapon(_)) {1.49} else {0.53};
                let q=Quat::from_rotation_z(if item.turned {-1.5708} else {0.0})
                    *Quat::from_rotation_x(0.26)*Quat::from_rotation_y(angle);
                stage.object(m,[at.x+l.cell.x*0.10,at.y+l.cell.y*0.08,
                    (w as f32-0.20)*l.cell.x,(h as f32-0.20)*l.cell.y],q,[1.38,1.38,1.48,1.0]);
            }
        }
        if self.bag.other.is_none() {
            let item=self.inspected();
            let Some(m)=item.map_or(Some(M::Backpack), |i|model(i.kind)) else {return};
            let cursor=self.input.mouse_pos/self.screen_size();
            let yaw=1.16+0.47*(self.bag.clock*1.37).sin()
                +((cursor.x-l.right.x)/(l.cell.x*10.0)).clamp(0.0,1.0)*6.283185;
            let q=Quat::from_rotation_z(0.22)*Quat::from_rotation_x(0.35)*Quat::from_rotation_y(yaw);
            stage.object(m,[l.right.x+0.012,0.26,10.0*l.cell.x-0.024,0.277],q,[1.45,1.40,1.51,1.0]);
            stage.r.push_point_light(Vec3::new(0.2,0.21,0.18),0.52,[0.25,0.48,1.0],1.5);
            stage.r.push_point_light(Vec3::new(0.56,0.0,0.1),0.38,[1.0,0.16,0.31],1.4);
        }
    }

    fn pack_report(&self, r: &mut Renderer, l: &Layout) {
        let Some(pack)=self.pack_of(self.bag.who) else {return};
        let width = l.cell.x * COLS as f32;
        let x=l.right.x;
        let name=self.inspected().map_or("BACKPACK",|i|i.kind.name());
        ui::text_in(r,name,x,0.209,width*0.63,0.021,ui::INK);
        if let Some(item)=self.inspected().filter(|i|model(i.kind).is_none()) {
            let (w,h)=item.extent();
            let scale=(0.21/h as f32).min(width*self.aspect()*0.65/w as f32);
            let cell=Vec2::new(scale/self.aspect(),scale);
            let center=Vec2::new(x+width*0.5,0.40);
            draw_item(r,item,center-Vec2::new(w as f32,h as f32)*cell*0.5,cell,ui::CYAN,true);
        } else {
            ui::right(r,"MOVE TO ROTATE",x+width,0.212,0.013,ui::DIM);
        }
        let well=[x,0.246,width,0.309];
        r.submit_hud_round(well,ui::R,ui::hex(0x7DDCD6,0.08),ui::hex(0x235865,0.04));

        let armor=self.loadout_of(self.bag.who).map_or(0.0,Loadout::armor_weight);
        let total=(pack.weight()+armor).max(0.01);
        let palette=[ui::CYAN,ui::AMBER,ui::RED,ui::GREEN,ui::hex(0xC390FF,1.0)];
        for (i,&(focus,label)) in TABS.iter().skip(1).enumerate() {
            let kg=pack.items().iter().filter(|t|focus.matches(t.kind)).map(Item::weight).sum::<f32>()
                + if focus==Focus::Gear {armor} else {0.0};
            let w=width/5.0;
            let left=x+w*i as f32;
            let mut mass=StackText::<16>::new();
            let _=write!(mass,"{kg:.1} KG");
            ui::bar(r,[left,0.577,w*0.92,0.007],kg/total,palette[i]);
            ui::text_in(r,label,left,0.597,w*0.94,0.0135,palette[i]);
            ui::text_in(r,mass.as_str(),left,0.625,w*0.94,0.017,ui::INK);
        }
    }

    fn quick_slots(&self, r: &mut Renderer, l: &Layout, mouse: Vec2) {
        let Some(lo) = self.loadout_of(self.bag.who) else { return };
        let tool = self.bag.picked.and_then(|(s, k)| self.pack_of(s)?.items().get(k))
            .is_some_and(|i| i.kind.tool_kind().is_some());
        for i in 0..7 {
            let rect = l.slot(i);
            let hover = inside(rect, mouse);
            let active = i == 4 + lo.active_grenade as usize || i == 6 && lo.armor.is_some();
            ui::row(r, rect, if active { ui::Tone::Active } else { ui::Tone::Plain }, hover);
            let mut title = StackText::<32>::new();
            let (kind, name) = match i {
                0..=2 if tool => ("TOOL", lo.tools[i].map(|t| t.short())),
                0..=3 => ("WEAPON", lo.weapons[i].map(|w| w.stats().name)),
                4..=5 => ("GRENADE", lo.grenades[i - 4].map(|g| g.short())),
                _ => ("ARMOR", lo.armor.map(|(a, _)| a.name())),
            };
            if i < 6 {
                let _ = write!(title, "{}  {kind}", i + 1);
            } else if let Some((_, hp)) = lo.armor {
                let _ = write!(title, "ARMOR  {hp:.0}");
            } else {
                let _ = title.write_str(kind);
            }
            let (x, w) = (rect[0] + 0.006, rect[2] - 0.010);
            ui::text_in(r, title.as_str(), x, rect[1] + 0.009, w, 0.014, if hover { ui::AMBER } else { ui::CYAN });
            ui::text_in(r, name.unwrap_or("EMPTY"), x, rect[1] + 0.035, w, 0.017, if name.is_some() { ui::INK } else { ui::DIM });
        }
    }

    /// Sandbox: puts the mouse over item `k` of a grid, `true` for the one on the right.
    pub fn point_at_item(&mut self, right: bool, k: usize) -> bool {
        let l = Layout::new(self.aspect());
        let side = if right { self.bag.other } else { Some(self.bag.who) };
        let Some(i) = side.and_then(|s| self.pack_of(s)).and_then(|p| p.items().get(k)) else { return false };
        let at = if right { l.right } else { l.left } + (Vec2::new(i.x as f32, i.y as f32) + 0.5) * l.cell;
        self.input.mouse_pos = at * Vec2::new(self.screen_w, self.screen_h);
        true
    }
}

fn describe(i: &Item, out: &mut StackText<128>) -> std::fmt::Result {
    match i.kind {
        ItemKind::Weapon(w) => {
            let s = w.stats();
            write!(out, "LOADED {}/{}   DAMAGE {:.0}   RANGE {:.0} M   USES: {}", i.count, s.mag, s.damage * s.pellets as f32, s.range, ItemKind::mag_of(w).name())
        }
        ItemKind::Mag(_) => write!(out, "{} OF {} ROUNDS", i.count, i.kind.full()),
        ItemKind::JerryCan => write!(out, "{}/{} LITERS   FILLS A VEHICLE OR POURS   COMMA THROWS IT", i.count, i.kind.full()),
        ItemKind::Gadget(Gadget::Sentry) => write!(out, "{} OF {} ROUNDS   USE: SETS IT UP   H PACKS IT", i.count, i.kind.full()),
        ItemKind::Gadget(Gadget::Claymore) => out.write_str("USE: PLANTS IT LOOKING AHEAD   GOES OFF BY ITSELF"),
        ItemKind::Gadget(_) => out.write_str("USE: PLANTS IT   BACKSPACE SETS IT OFF"),
        ItemKind::Grenade => out.write_str("G THROWS IT   CTRL+G: NEXT   5/6: ASSIGN TO Q GRENADE SLOT"),
        ItemKind::Smoke => out.write_str("NOBODY SEES THROUGH ITS CLOUD   USED: G THROWS IT"),
        ItemKind::Stun => out.write_str("BLINDS WHOEVER SEES IT GO OFF   USED: G THROWS IT"),
        ItemKind::Flashbang => out.write_str("STUNS ENEMIES IN A BLAST   G THROWS IT   5/6: Q SLOT"),
        ItemKind::BreachCharge => out.write_str("HEAVY EXPLOSIVE FOR DOORS AND BARRICADES   5/6: Q SLOT"),
        ItemKind::Armor(a) => write!(out, "DURABILITY {}/{}   ABSORBS {:.0}% DAMAGE   DOUBLE CLICK TO WEAR", i.count, a.max_durability(), a.mitigation() * 100.0),
        ItemKind::Welder => write!(out, "FUEL {}/100   WELD/UNWELD DOORS AND REPAIR METAL", i.count),
        ItemKind::RepairKit => write!(out, "PARTS {}/100   REPAIRS VEHICLES AND CONSTRUCTIONS", i.count),
        ItemKind::Hammer => out.write_str("BARRICADE WINDOWS AND WOOD DOORS WITH PLANKS"),
        ItemKind::Extinguisher => write!(out, "LEFT {}/100   PUTS OUT VEHICLES, FIRES AND PEOPLE", i.count),
        ItemKind::Planks => write!(out, "{} PLANKS   USED BY HAMMER TO BARRICADE OPENINGS", i.count),
        ItemKind::Food(_) => {
            let (heal, rest) = i.kind.relief().unwrap_or_default();
            write!(out, "RECOVERS {:.0}% OF THE STAMINA AND HEALS {heal:.0}", rest * 100.0)
        }
        ItemKind::Bandage => out.write_str("HEALS 25 AND CLEANS A BITE"),
        ItemKind::Medkit => out.write_str("HEALS 70, RAISES THE WOUNDED, FIGHTS INFECTION"),
        ItemKind::Defibrillator => out.write_str("HOLD H BY A WOUNDED WITHOUT PULSE"),
        ItemKind::Adrenaline => out.write_str("HOLD H BY A WOUNDED: RAISES THEM   USED: SPEED FOR A WHILE"),
        ItemKind::Ration => out.write_str("RECOVERS THE STAMINA AND HEALS 10"),
    }
}

/// Parts of a drawing in a box of 1 by 1: x, y, width, height and shade.
type Strokes = &'static [[f32; 5]];

fn drawing(kind: ItemKind) -> (Strokes, [f32; 3]) {
    use WeaponKind::*;
    const STEEL: [f32; 3] = [0.62, 0.65, 0.66];
    const HANDGUN: Strokes = &[[0.22, 0.24, 0.62, 0.24, 1.0], [0.22, 0.48, 0.42, 0.08, 0.7], [0.24, 0.48, 0.17, 0.36, 0.6], [0.45, 0.56, 0.12, 0.10, 0.5]];
    const SMG: Strokes = &[[0.28, 0.32, 0.42, 0.20, 1.0], [0.70, 0.37, 0.20, 0.08, 0.8], [0.08, 0.35, 0.20, 0.06, 0.7], [0.08, 0.35, 0.04, 0.22, 0.7], [0.52, 0.52, 0.08, 0.34, 0.6], [0.32, 0.52, 0.09, 0.22, 0.6]];
    const RIFLE: Strokes = &[[0.32, 0.36, 0.30, 0.18, 1.0], [0.62, 0.38, 0.18, 0.14, 0.75], [0.80, 0.42, 0.15, 0.05, 0.9], [0.05, 0.38, 0.14, 0.24, 0.65], [0.19, 0.40, 0.13, 0.10, 0.7], [0.50, 0.54, 0.07, 0.26, 0.6], [0.35, 0.54, 0.06, 0.18, 0.6], [0.38, 0.28, 0.16, 0.05, 0.8]];
    const LONG: Strokes = &[[0.30, 0.44, 0.34, 0.12, 1.0], [0.64, 0.46, 0.32, 0.05, 0.9], [0.05, 0.46, 0.25, 0.18, 0.6], [0.36, 0.28, 0.22, 0.09, 0.8], [0.42, 0.37, 0.03, 0.07, 0.7], [0.45, 0.56, 0.08, 0.10, 0.6]];
    const PUMP: Strokes = &[[0.28, 0.34, 0.20, 0.24, 1.0], [0.48, 0.34, 0.47, 0.09, 0.9], [0.55, 0.45, 0.22, 0.14, 0.6], [0.05, 0.40, 0.23, 0.26, 0.6]];
    const HEAVY: Strokes = &[[0.26, 0.32, 0.34, 0.24, 1.0], [0.60, 0.38, 0.35, 0.07, 0.9], [0.05, 0.36, 0.21, 0.22, 0.6], [0.38, 0.56, 0.18, 0.26, 0.55], [0.74, 0.45, 0.03, 0.32, 0.7], [0.80, 0.45, 0.03, 0.32, 0.7], [0.29, 0.56, 0.05, 0.18, 0.6]];
    const TUBE: Strokes = &[[0.06, 0.34, 0.88, 0.20, 1.0], [0.06, 0.30, 0.05, 0.28, 0.7], [0.89, 0.30, 0.05, 0.28, 0.7], [0.42, 0.54, 0.05, 0.24, 0.6], [0.56, 0.54, 0.05, 0.20, 0.6], [0.44, 0.22, 0.12, 0.12, 0.7]];
    const ROTARY: Strokes = &[[0.10, 0.34, 0.32, 0.36, 1.0], [0.42, 0.38, 0.50, 0.06, 0.9], [0.42, 0.48, 0.50, 0.06, 0.75], [0.42, 0.58, 0.50, 0.06, 0.9], [0.62, 0.35, 0.04, 0.32, 0.7], [0.88, 0.35, 0.04, 0.32, 0.7], [0.18, 0.22, 0.20, 0.06, 0.7], [0.16, 0.70, 0.16, 0.16, 0.55]];
    const DRUM: Strokes = &[[0.40, 0.30, 0.22, 0.40, 1.0], [0.62, 0.38, 0.30, 0.16, 0.8], [0.08, 0.40, 0.18, 0.20, 0.6], [0.26, 0.42, 0.14, 0.10, 0.7], [0.32, 0.54, 0.06, 0.24, 0.6]];
    const MAG: Strokes = &[[0.34, 0.14, 0.32, 0.62, 1.0], [0.38, 0.06, 0.20, 0.08, 1.5], [0.30, 0.72, 0.40, 0.09, 0.7]];
    const BELT: Strokes = &[[0.16, 0.34, 0.68, 0.48, 1.0], [0.16, 0.30, 0.68, 0.05, 0.7], [0.40, 0.20, 0.20, 0.05, 0.7], [0.24, 0.46, 0.52, 0.06, 1.5]];
    const ROCKET: Strokes = &[[0.18, 0.40, 0.56, 0.20, 1.0], [0.74, 0.44, 0.14, 0.12, 1.4], [0.10, 0.28, 0.08, 0.44, 0.7]];
    const SHELLS: Strokes = &[[0.20, 0.24, 0.16, 0.40, 1.0], [0.20, 0.64, 0.16, 0.14, 1.8], [0.42, 0.24, 0.16, 0.40, 1.0], [0.42, 0.64, 0.16, 0.14, 1.8], [0.64, 0.24, 0.16, 0.40, 1.0], [0.64, 0.64, 0.16, 0.14, 1.8]];
    match kind {
        ItemKind::Weapon(w) => (
            match w {
                Pistol | Revolver | Colt | Luger => HANDGUN,
                Smg | Mp40 | Thompson => SMG,
                Shotgun | TrenchGun => PUMP,
                Sniper | Springfield | Kar98 | Kar98Scope | Garand | CarbineM1 => LONG,
                M249 | Mg42 | Bar | SmartGun => HEAVY,
                MissileLauncher | Bazooka => TUBE,
                Gatling => ROTARY,
                GrenadeLauncher | Flamethrower | MeltaGun => DRUM,
                AssaultRifle | Plasma => RIFLE,
            },
            if w == Plasma {
                [0.45, 0.72, 0.85]
            } else if w == MeltaGun {
                [0.92, 0.56, 0.18]
            } else {
                STEEL
            },
        ),
        ItemKind::Mag(w) => match w {
            M249 | Mg42 | SmartGun | Gatling | Flamethrower => (BELT, [0.42, 0.46, 0.30]),
            MeltaGun => (BELT, [0.85, 0.46, 0.14]),
            MissileLauncher | Bazooka => (ROCKET, [0.46, 0.50, 0.34]),
            Shotgun | TrenchGun | GrenadeLauncher | Revolver => (SHELLS, if matches!(w, Shotgun | TrenchGun) { [0.70, 0.18, 0.14] } else { [0.56, 0.48, 0.28] }),
            Plasma => (MAG, [0.35, 0.65, 0.85]),
            _ => (MAG, [0.52, 0.52, 0.48]),
        },
        ItemKind::Grenade => (&[[0.32, 0.36, 0.36, 0.44, 1.0], [0.38, 0.30, 0.24, 0.56, 1.0], [0.42, 0.16, 0.16, 0.14, 1.6], [0.56, 0.18, 0.10, 0.34, 1.6]], [0.32, 0.42, 0.24]),
        ItemKind::Smoke => (&[[0.34, 0.30, 0.32, 0.56, 1.0], [0.34, 0.42, 0.32, 0.07, 1.8], [0.42, 0.16, 0.16, 0.14, 1.5], [0.56, 0.18, 0.09, 0.34, 1.5]], [0.50, 0.54, 0.50]),
        ItemKind::Stun => (&[[0.38, 0.26, 0.24, 0.60, 1.0], [0.34, 0.26, 0.32, 0.08, 1.4], [0.34, 0.78, 0.32, 0.08, 1.4], [0.44, 0.40, 0.12, 0.07, 0.4], [0.44, 0.56, 0.12, 0.07, 0.4], [0.42, 0.12, 0.16, 0.14, 1.8], [0.56, 0.14, 0.09, 0.32, 1.8]], [0.40, 0.43, 0.46]),
        ItemKind::Flashbang => (&[[0.34, 0.26, 0.32, 0.56, 1.0], [0.34, 0.42, 0.32, 0.12, 1.6], [0.42, 0.14, 0.16, 0.12, 1.4]], [0.35, 0.58, 0.78]),
        ItemKind::BreachCharge => (&[[0.14, 0.30, 0.72, 0.42, 1.0], [0.22, 0.38, 0.20, 0.24, 1.5], [0.58, 0.38, 0.20, 0.24, 0.5], [0.46, 0.22, 0.08, 0.08, 0.0]], [0.68, 0.22, 0.18]),
        ItemKind::Armor(a) => (
            &[[0.22, 0.16, 0.56, 0.68, 1.0], [0.14, 0.24, 0.12, 0.48, 0.8], [0.74, 0.24, 0.12, 0.48, 0.8], [0.32, 0.28, 0.36, 0.24, 1.35], [0.32, 0.56, 0.36, 0.14, 0.75]],
            match a {
                ArmorKind::LightVest => [0.28, 0.42, 0.58],
                ArmorKind::TacticalPlate => [0.24, 0.34, 0.28],
                ArmorKind::ExoRig => [0.36, 0.52, 0.68],
            },
        ),
        ItemKind::Welder => (&[[0.14, 0.42, 0.52, 0.22, 1.0], [0.66, 0.46, 0.24, 0.10, 1.5], [0.26, 0.64, 0.14, 0.24, 0.7], [0.84, 0.42, 0.10, 0.18, 2.0]], [0.86, 0.46, 0.14]),
        ItemKind::RepairKit => (&[[0.12, 0.28, 0.76, 0.54, 1.0], [0.36, 0.16, 0.28, 0.12, 0.7], [0.24, 0.48, 0.52, 0.10, 1.6], [0.44, 0.36, 0.12, 0.34, 1.4]], [0.72, 0.22, 0.18]),
        ItemKind::Hammer => (&[[0.16, 0.48, 0.54, 0.14, 1.0], [0.66, 0.22, 0.20, 0.56, 1.4]], [0.58, 0.40, 0.22]),
        ItemKind::Extinguisher => (&[[0.30, 0.24, 0.40, 0.66, 1.0], [0.40, 0.14, 0.20, 0.10, 0.4], [0.58, 0.10, 0.22, 0.06, 0.3], [0.30, 0.44, 0.40, 0.16, 2.0]], [0.78, 0.10, 0.08]),
        ItemKind::Planks => (&[[0.08, 0.22, 0.84, 0.18, 1.0], [0.08, 0.44, 0.84, 0.18, 0.85], [0.08, 0.66, 0.84, 0.18, 1.1]], [0.64, 0.46, 0.24]),
        ItemKind::Bandage => (&[[0.18, 0.30, 0.64, 0.40, 1.0], [0.44, 0.36, 0.12, 0.28, 0.0], [0.36, 0.44, 0.28, 0.12, 0.0]], [0.88, 0.86, 0.78]),
        ItemKind::Medkit => (&[[0.12, 0.26, 0.76, 0.56, 1.0], [0.38, 0.17, 0.24, 0.09, 0.6], [0.44, 0.36, 0.12, 0.36, 0.0], [0.32, 0.48, 0.36, 0.12, 0.0]], [0.88, 0.88, 0.84]),
        ItemKind::Defibrillator => (&[[0.12, 0.24, 0.76, 0.60, 1.0], [0.38, 0.15, 0.24, 0.09, 0.6], [0.20, 0.34, 0.60, 0.20, 0.25], [0.28, 0.43, 0.14, 0.03, 2.4], [0.42, 0.37, 0.05, 0.14, 2.4], [0.47, 0.43, 0.25, 0.03, 2.4], [0.20, 0.62, 0.18, 0.14, 1.8], [0.62, 0.62, 0.18, 0.14, 1.8]], [0.78, 0.40, 0.10]),
        ItemKind::Adrenaline => (&[[0.40, 0.22, 0.20, 0.48, 1.0], [0.32, 0.16, 0.36, 0.06, 0.6], [0.44, 0.34, 0.12, 0.28, 1.6], [0.48, 0.70, 0.04, 0.20, 1.8]], [0.86, 0.72, 0.18]),
        ItemKind::Ration => (&[[0.16, 0.26, 0.68, 0.48, 1.0], [0.16, 0.44, 0.68, 0.10, 1.6]], [0.46, 0.37, 0.22]),
        ItemKind::Food(f) => match f {
            Food::Can => (&[[0.28, 0.16, 0.44, 0.68, 1.0], [0.28, 0.36, 0.44, 0.26, 2.2], [0.26, 0.13, 0.48, 0.05, 1.6], [0.26, 0.82, 0.48, 0.05, 1.6]], [0.62, 0.17, 0.13]),
            Food::Water => (&[[0.30, 0.24, 0.40, 0.68, 1.0], [0.38, 0.15, 0.24, 0.09, 0.9], [0.40, 0.08, 0.20, 0.07, 0.5], [0.30, 0.44, 0.40, 0.22, 0.45]], [0.56, 0.76, 0.88]),
            Food::Bread => (&[[0.12, 0.36, 0.76, 0.40, 1.0], [0.20, 0.27, 0.60, 0.09, 1.1], [0.30, 0.30, 0.05, 0.22, 1.5], [0.48, 0.30, 0.05, 0.22, 1.5], [0.66, 0.30, 0.05, 0.22, 1.5]], [0.64, 0.42, 0.20]),
            Food::Apple => (&[[0.24, 0.36, 0.52, 0.38, 1.0], [0.32, 0.30, 0.36, 0.52, 1.0], [0.48, 0.16, 0.05, 0.16, 0.4], [0.34, 0.38, 0.08, 0.14, 1.5]], [0.72, 0.16, 0.12]),
            Food::Bananas => (&[[0.18, 0.20, 0.14, 0.34, 1.0], [0.26, 0.44, 0.18, 0.24, 1.0], [0.40, 0.58, 0.34, 0.18, 0.92], [0.74, 0.56, 0.08, 0.10, 0.4], [0.20, 0.12, 0.08, 0.09, 0.4]], [0.92, 0.76, 0.22]),
        },
        ItemKind::Gadget(g) => match g {
            Gadget::C4 => (&[[0.10, 0.28, 0.80, 0.46, 1.0], [0.30, 0.26, 0.06, 0.50, 0.3], [0.64, 0.26, 0.06, 0.50, 0.3], [0.42, 0.36, 0.16, 0.24, 0.4], [0.56, 0.10, 0.02, 0.28, 0.5]], [0.76, 0.70, 0.54]),
            Gadget::Fire => (&[[0.10, 0.28, 0.80, 0.46, 1.0], [0.10, 0.44, 0.80, 0.10, 1.6], [0.42, 0.34, 0.16, 0.30, 0.3], [0.56, 0.10, 0.02, 0.28, 0.5]], [0.74, 0.27, 0.10]),
            Gadget::Gas => (&[[0.10, 0.28, 0.80, 0.46, 1.0], [0.10, 0.44, 0.80, 0.10, 1.7], [0.42, 0.34, 0.16, 0.30, 0.3], [0.56, 0.10, 0.02, 0.28, 0.5]], [0.40, 0.55, 0.16]),
            Gadget::Claymore => (&[[0.14, 0.24, 0.72, 0.40, 1.0], [0.10, 0.28, 0.06, 0.32, 0.8], [0.84, 0.28, 0.06, 0.32, 0.8], [0.26, 0.64, 0.04, 0.20, 0.6], [0.70, 0.64, 0.04, 0.20, 0.6], [0.24, 0.40, 0.52, 0.05, 1.7]], [0.36, 0.44, 0.24]),
            Gadget::Sentry => (&[[0.22, 0.22, 0.42, 0.24, 1.0], [0.64, 0.28, 0.30, 0.05, 0.8], [0.64, 0.37, 0.30, 0.05, 0.8], [0.12, 0.28, 0.12, 0.22, 0.7], [0.40, 0.46, 0.08, 0.20, 0.7], [0.28, 0.64, 0.10, 0.24, 0.7], [0.50, 0.64, 0.10, 0.24, 0.7], [0.42, 0.66, 0.05, 0.24, 0.6], [0.52, 0.14, 0.10, 0.08, 1.8]], [0.42, 0.48, 0.30]),
        },
        ItemKind::JerryCan => (&[[0.16, 0.24, 0.68, 0.64, 1.0], [0.20, 0.12, 0.44, 0.05, 0.8], [0.20, 0.12, 0.06, 0.12, 0.8], [0.58, 0.12, 0.06, 0.12, 0.8], [0.70, 0.10, 0.12, 0.14, 1.4], [0.26, 0.54, 0.48, 0.03, 0.6], [0.48, 0.32, 0.03, 0.48, 0.6]], [0.62, 0.22, 0.14]),
    }
}

fn draw_item(renderer: &mut Renderer, item: &Item, at: Vec2, cell: Vec2, edge: [f32; 4], floating: bool) {
    let (w, h) = item.extent();
    let size = Vec2::new(w as f32, h as f32) * cell;
    let rim = cell * 0.04;
    let rect = [at.x + rim.x * 0.5, at.y + rim.y * 0.5, size.x - rim.x, size.y - rim.y];
    renderer.submit_hud_round(rect, ui::R_SMALL, ui::hex(0x85C9C5, 0.13), ui::hex(0x20414A, 0.06));
    renderer.submit_hud_ring(rect, ui::R_SMALL, edge);
    if floating || model(item.kind).is_none() {
    let (strokes, color) = drawing(item.kind);
    for &[x, y, sw, sh, shade] in strokes {
        // Lying on its side it points down.
        let [x, y, sw, sh] = if item.turned { [1.0 - y - sh, x, sh, sw] } else { [x, y, sw, sh] };
        // Shade 0 is the red of a cross.
        let c = if shade == 0.0 { [0.80, 0.08, 0.07, 1.0] } else { [(color[0] * shade).min(1.0), (color[1] * shade).min(1.0), (color[2] * shade).min(1.0), 1.0] };
        renderer.submit_hud_rect(at.x + x * size.x, at.y + y * size.y, sw * size.x, sh * size.y, c);
    }
    }
    if matches!(item.kind, ItemKind::Weapon(_) | ItemKind::Mag(_) | ItemKind::JerryCan | ItemKind::Gadget(Gadget::Sentry) | ItemKind::Armor(_) | ItemKind::Welder | ItemKind::RepairKit | ItemKind::Planks) {
        let mut text = StackText::<8>::new();
        let _ = write!(text, "{}", item.count);
        let (cw, ch) = (cell.x * 0.17, cell.y * 0.23);
        let color = if item.count == 0 { [0.98, 0.40, 0.26, 1.0] } else { [0.96, 0.94, 0.80, 1.0] };
        let label_width = measure_width(text.as_str(), cw);
        let x = at.x + size.x - label_width - rim.x * 2.0;
        let y = at.y + size.y - ch - rim.y * 2.0;
        renderer.submit_hud_rect(x - rim.x, y - rim.y, label_width + 2.0 * rim.x, ch + 2.0 * rim.y, ui::fade(ui::DARK, 0.90));
        draw_text(renderer, text.as_str(), x, y, cw, ch, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::allies::Role;
    use crate::game::items::Pack;

    fn frame(game: &mut Game) {
        game.step(0.016, 1280.0, 720.0);
    }

    fn press(game: &mut Game, key: KeyCode) {
        game.input.handle_key(key, true);
        frame(game);
        game.input.handle_key(key, false);
    }

    fn open_with_a_body() -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.zombies.reset();
        (game.zombies.to_spawn, game.zombies.hold) = (0, true);
        frame(&mut game);
        game.loot.list.clear();
        let mut pack = Pack::default();
        pack.add(Item::new(ItemKind::Weapon(WeaponKind::AssaultRifle)));
        pack.add(Item::new(ItemKind::Medkit));
        game.loot.push(game.player.world_pos(), "ENEMY SOLDIER", true, pack);
        game
    }

    #[test]
    fn focus_preserves_selection_and_the_take_button_transfers_the_selected_item() {
        let mut game = open_with_a_body();
        press(&mut game, KeyCode::KeyH);
        assert!(game.point_at_item(true, 1));
        let click = |game: &mut Game| {
            game.input.left_down = true;
            frame(game);
            game.input.left_down = false;
            frame(game);
        };
        click(&mut game);
        let picked = game.bag.picked;
        let layout = Layout::new(game.aspect());
        let center = |[x, y, w, h]: [f32; 4]| Vec2::new((x + w * 0.5) * 1280.0, (y + h * 0.5) * 720.0);
        game.input.mouse_pos = center(layout.tab(4));
        click(&mut game);
        assert_eq!(game.bag.focus, Focus::Aid);
        assert_eq!(game.bag.picked, picked);
        assert!(game.bag.focus.matches(ItemKind::Medkit));
        assert!(!game.bag.focus.matches(ItemKind::Mag(WeaponKind::Pistol)));
        let count = game.player.inventory.pack.count(ItemKind::Medkit);
        game.input.mouse_pos = center(layout.action(1));
        click(&mut game);
        assert_eq!(game.player.inventory.pack.count(ItemKind::Medkit), count + 1);
        assert_eq!(game.bag.picked, None);
    }

    #[test]
    fn controls_clear_both_grids_from_four_by_three_to_ultrawide() {
        for aspect in [4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0] {
            let layout = Layout::new(aspect);
            assert!(layout.left.x > 0.0 && layout.right.x + layout.cell.x * (COLS as f32) < 1.0);
            assert!(layout.left.y + layout.cell.y * ROWS as f32 <= layout.slot(0)[1]);
            assert!(layout.tab(0)[1] + layout.tab(0)[3] <= layout.left.y);
            assert!(layout.slot(0)[1] + layout.slot(0)[3] <= layout.action(0)[1]);
        }
    }

    #[test]
    fn the_battle_waits_while_a_body_is_searched_with_the_mouse() {
        let mut game = open_with_a_body();
        press(&mut game, KeyCode::KeyH);
        assert!(game.bag.open && matches!(game.bag.other, Some(Side::Stash(_))));
        let time = game.elapsed;
        // Right click passes the rifle
        assert!(game.point_at_item(true, 0));
        game.input.right_down = true;
        frame(&mut game);
        game.input.right_down = false;
        frame(&mut game);
        assert!(game.player.inventory.is_owned(WeaponKind::AssaultRifle), "{}", game.bag.note);
        // Dragging the medkit to a corner of the backpack
        assert!(game.point_at_item(true, 0));
        game.input.left_down = true;
        frame(&mut game);
        let l = Layout::new(game.aspect());
        game.input.mouse_pos = (l.left + Vec2::new(8.5, 5.5) * l.cell) * Vec2::new(1280.0, 720.0);
        frame(&mut game);
        game.input.left_down = false;
        frame(&mut game);
        let k = game.player.inventory.pack.at(9, 6).expect("nothing in the corner");
        assert_eq!(game.player.inventory.pack.items()[k].kind, ItemKind::Medkit);
        assert_eq!(game.elapsed, time);
        press(&mut game, KeyCode::KeyI);
        assert!(!game.bag.open);
        press(&mut game, KeyCode::KeyI);
        assert!(game.bag.open);
        press(&mut game, KeyCode::Escape);
        assert!(!game.bag.open && !game.menu.open);
    }

    #[test]
    fn from_the_command_view_a_far_body_can_only_be_looked_at() {
        let mut game = open_with_a_body();
        game.allies.reset();
        game.allies.spawn_near(Role::Rifleman, game.player.position, &game.world);
        game.allies.allies[0].pos = game.player.position + Vec2::X * 2.0;
        game.loot.list[0].pos.x += 15.0;
        let body = Side::Stash(game.loot.list[0].id);
        game.open_bag(Side::Ally(0), Some(body));
        press(&mut game, KeyCode::KeyT);
        assert_eq!(game.pack_of(body).unwrap().items().len(), 2);
        assert!(game.bag.note.starts_with("TOO FAR"));
        press(&mut game, KeyCode::KeyA);
        assert_eq!(game.bag.who, Side::Player);
        assert_eq!(game.bag.other, Some(Side::Ally(0)), "the soldier next to the player");
    }
}
