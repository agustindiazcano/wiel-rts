//! Inventory screen (`I`): the backpack of a unit on the left and, on the right, whatever is at hand:
//! a body, things on the ground or another soldier. The battle waits while it is open.

use std::fmt::Write;

use glam::{Vec2, Vec3};
use winit::keyboard::KeyCode;

use wiel_engine::font::{draw_text, draw_text_centered, measure_width, StackText};
use wiel_engine::renderer::Renderer;

use crate::game::allies::Vital;
use crate::game::items::{Food, Item, ItemKind, Spot, CARRY, COLS, ROWS, Gadget};
use crate::game::loot::{ally_name, Refusal, Side};
use crate::game::weapons::WeaponKind;
use crate::game::Game;

/// Pixels that the mouse moves before a click becomes a drag, and seconds between two clicks.
const SLOP: f32 = 6.0;
const TWICE: f32 = 0.35;
/// How close to a bag the cursor of the command view has to be.
const POINTED: f32 = 1.6;

const ORDERS: [(&str, KeyCode); 5] = [("ENTER: USE", KeyCode::Enter), ("F: PASS", KeyCode::KeyF), ("X: DROP", KeyCode::KeyX), ("T: TAKE ALL", KeyCode::KeyT), ("I: CLOSE", KeyCode::KeyI)];
const ORDERS_Y: f32 = 0.845;
const ORDER_W: f32 = 0.125;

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
    who: Side,
    other: Option<Side>,
    held: Option<Held>,
    picked: Option<(Side, usize)>,
    note: Refusal,
    clock: f32,
    last_click: (f32, Option<(Side, usize)>),
    was: (bool, bool),
}

impl Default for Bag {
    fn default() -> Self {
        Self { open: false, who: Side::Player, other: None, held: None, picked: None, note: "", clock: 0.0, last_click: (-1.0, None), was: (false, false) }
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
        let (width, top) = (w * COLS as f32, 0.255);
        Self { left: Vec2::new(0.5 - w * 0.75 - width, top), right: Vec2::new(0.5 + w * 0.75, top), cell }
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

        if left && !was.0 {
            self.bag.picked = under.map(|(s, k, _)| (s, k));
            if let Some((from, item, cell)) = under {
                let i = self.pack_of(from).map_or(Item::new(ItemKind::Bandage), |p| p.items()[item]);
                self.bag.held = Some(Held { from, item, turned: i.turned, press: mouse, grip: cell - Vec2::new(i.x as f32, i.y as f32), moved: false });
            } else if at.y > ORDERS_Y && at.y < ORDERS_Y + 0.040 {
                let k = ((at.x - 0.5) / ORDER_W + ORDERS.len() as f32 * 0.5).floor();
                order = ORDERS.get(k as usize).filter(|_| k >= 0.0).map(|o| o.1);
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
        let inside = at.x > l.left.x && at.x < l.right.x + l.cell.x * COLS as f32 && at.y > 0.08 && at.y < 0.92;
        if inside { Ok(()) } else { self.drop_picked(h.from, h.item) }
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
        let amber = [0.95, 0.72, 0.24, 1.0];
        let pale = [0.92, 0.92, 0.84, 0.96];
        let muted = [0.64, 0.67, 0.58, 0.92];
        renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.02, 0.03, 0.04, 0.60]);
        let (x0, x1) = (l.left.x - 0.02, l.right.x + width + 0.02);
        renderer.submit_hud_rect(x0 - 0.0026, 0.0754, x1 - x0 + 0.0052, 0.8492, [0.46, 0.48, 0.30, 0.95]);
        renderer.submit_hud_rect(x0, 0.08, x1 - x0, 0.84, [0.06, 0.07, 0.07, 0.95]);
        renderer.submit_hud_rect(x0, 0.08, x1 - x0, 0.006, amber);
        draw_text_centered(renderer, "INVENTORY", 0.5, 0.104, 0.0125, 0.030, amber);

        let mouse = self.input.mouse_pos / Vec2::new(self.screen_w, self.screen_h);
        let under = self.pointed_cell(mouse);
        let held = self.bag.held.filter(|h| h.moved);
        for (side, corner, keys) in [(Some(self.bag.who), l.left, "A/D: NEXT UNIT"), (self.bag.other, l.right, "Q/E: NEXT AT HAND")] {
            let mut name = StackText::<64>::new();
            match side {
                Some(s) => self.side_name(s, &mut name),
                None => drop(name.write_str("NOTHING AT HAND")),
            }
            draw_text(renderer, name.as_str(), corner.x, 0.158, 0.0076, 0.020, pale);
            draw_text(renderer, keys, corner.x + width - measure_width(keys, 0.0052), 0.162, 0.0052, 0.013, muted);
            let Some((side, pack)) = side.and_then(|s| Some((s, self.pack_of(s)?))) else { continue };
            let far = !self.reaches(self.bag.who, side);

            // Weight, against what can be carried
            let mut text = StackText::<64>::new();
            let kilos = pack.weight();
            if matches!(side, Side::Stash(_)) {
                let _ = write!(text, "{kilos:.1} KG{}", if far { "   TOO FAR: ONLY LOOKING" } else { "" });
            } else {
                let share = (kilos / CARRY).min(1.0);
                let color = if kilos > CARRY { [0.95, 0.30, 0.20, 1.0] } else if share > 0.8 { amber } else { [0.40, 0.72, 0.40, 1.0] };
                renderer.submit_hud_rect(corner.x, 0.214, width, 0.010, [0.12, 0.13, 0.12, 1.0]);
                renderer.submit_hud_rect(corner.x, 0.214, width * share, 0.010, color);
                let _ = write!(text, "{kilos:.1} / {CARRY:.0} KG{}", if kilos > CARRY { "   TOO HEAVY TO RUN" } else { "" });
            }
            draw_text(renderer, text.as_str(), corner.x, 0.190, 0.0060, 0.0155, if far || kilos > CARRY { [0.98, 0.48, 0.30, 1.0] } else { muted });

            for y in 0..ROWS {
                for x in 0..COLS {
                    let at = corner + Vec2::new(x as f32, y as f32) * l.cell;
                    renderer.submit_hud_rect(at.x + l.cell.x * 0.02, at.y + l.cell.y * 0.02, l.cell.x * 0.96, l.cell.y * 0.96, [0.11, 0.12, 0.11, 0.95]);
                }
            }
            // Where the held item would lie
            if let Some((h, cell)) = held.and_then(|h| under.filter(|u| u.0 == side).map(|u| (h, u.1))) {
                if let Some((kind, (x, y, turned))) = self.pack_of(h.from).map(|p| p.items()[h.item].kind).zip(Self::landing(&h, cell)) {
                    let fits = pack.fits(kind, (x, y, turned), (h.from == side).then_some(h.item)) && !far;
                    let (w, t) = Item { turned, ..Item::new(kind) }.extent();
                    let (w, t) = (w.min(COLS.saturating_sub(x)), t.min(ROWS.saturating_sub(y)));
                    let at = corner + Vec2::new(x as f32, y as f32) * l.cell;
                    renderer.submit_hud_rect(at.x, at.y, w as f32 * l.cell.x, t as f32 * l.cell.y, if fits { [0.20, 0.55, 0.26, 0.75] } else { [0.60, 0.16, 0.12, 0.75] });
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
                let edge = if self.bag.picked == Some((side, k)) { amber } else if hands == Some(k) { [0.38, 0.85, 0.46, 1.0] } else if hover { [0.70, 0.74, 0.60, 1.0] } else { [0.30, 0.33, 0.25, 1.0] };
                draw_item(renderer, item, corner + Vec2::new(item.x as f32, item.y as f32) * l.cell, l.cell, edge);
            }
        }

        // What it is
        let shown = self.bag.held.map(|h| (h.from, h.item)).or_else(|| under.and_then(|(s, c)| Some((s, self.pack_of(s)?.at(c.x as u8, c.y as u8)?)))).or(self.bag.picked);
        let below = l.left.y + l.cell.y * ROWS as f32 + 0.022;
        if let Some(i) = shown.and_then(|(s, k)| self.pack_of(s)?.items().get(k)) {
            let mut text = StackText::<128>::new();
            let _ = write!(text, "{}   {:.1} KG", i.kind.name(), i.weight());
            draw_text(renderer, text.as_str(), l.left.x, below, 0.0080, 0.021, pale);
            let mut text = StackText::<128>::new();
            let _ = describe(i, &mut text);
            draw_text(renderer, text.as_str(), l.left.x, below + 0.032, 0.0062, 0.016, muted);
        }
        if !self.bag.note.is_empty() {
            draw_text(renderer, self.bag.note, x1 - 0.02 - measure_width(self.bag.note, 0.0070), below, 0.0070, 0.018, [0.98, 0.48, 0.30, 1.0]);
        }

        for (k, (label, _)) in ORDERS.iter().enumerate() {
            let x = 0.5 + (k as f32 - ORDERS.len() as f32 * 0.5) * ORDER_W + 0.004;
            let over = mouse.x > x && mouse.x < x + ORDER_W - 0.008 && mouse.y > ORDERS_Y && mouse.y < ORDERS_Y + 0.040;
            renderer.submit_hud_rect(x, ORDERS_Y, ORDER_W - 0.008, 0.040, if over { [0.26, 0.27, 0.15, 1.0] } else { [0.13, 0.14, 0.12, 1.0] });
            draw_text_centered(renderer, label, x + ORDER_W * 0.5 - 0.004, ORDERS_Y + 0.012, 0.0064, 0.0165, if over { amber } else { pale });
        }
        draw_text_centered(renderer, "DRAG TO MOVE   R: TURN WHILE DRAGGING   RIGHT CLICK: PASS   DOUBLE CLICK: USE   DRAG OUT: DROP", 0.5, 0.897, 0.0052, 0.0135, muted);

        if let Some((h, item)) = held.and_then(|h| Some((h, *self.pack_of(h.from)?.items().get(h.item)?))) {
            draw_item(renderer, &Item { turned: h.turned, ..item }, mouse - h.grip * l.cell, l.cell, amber);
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
        ItemKind::JerryCan => write!(out, "{}/{} LITERS   FILLS A VEHICLE OR POURS   . THROWS IT", i.count, i.kind.full()),
        ItemKind::Gadget(Gadget::Sentry) => write!(out, "{} OF {} ROUNDS   USE: SETS IT UP   H PACKS IT", i.count, i.kind.full()),
        ItemKind::Gadget(Gadget::Claymore) => out.write_str("USE: PLANTS IT LOOKING AHEAD   GOES OFF BY ITSELF"),
        ItemKind::Gadget(_) => out.write_str("USE: PLANTS IT   BACKSPACE SETS IT OFF"),
        ItemKind::Grenade => out.write_str("G THROWS IT"),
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
                GrenadeLauncher | Flamethrower => DRUM,
                AssaultRifle | Plasma => RIFLE,
            },
            if w == Plasma { [0.45, 0.72, 0.85] } else { STEEL },
        ),
        ItemKind::Mag(w) => match w {
            M249 | Mg42 | SmartGun | Gatling | Flamethrower => (BELT, [0.42, 0.46, 0.30]),
            MissileLauncher | Bazooka => (ROCKET, [0.46, 0.50, 0.34]),
            Shotgun | TrenchGun | GrenadeLauncher | Revolver => (SHELLS, if matches!(w, Shotgun | TrenchGun) { [0.70, 0.18, 0.14] } else { [0.56, 0.48, 0.28] }),
            Plasma => (MAG, [0.35, 0.65, 0.85]),
            _ => (MAG, [0.52, 0.52, 0.48]),
        },
        ItemKind::Grenade => (&[[0.32, 0.36, 0.36, 0.44, 1.0], [0.38, 0.30, 0.24, 0.56, 1.0], [0.42, 0.16, 0.16, 0.14, 1.6], [0.56, 0.18, 0.10, 0.34, 1.6]], [0.32, 0.42, 0.24]),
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

fn draw_item(renderer: &mut Renderer, item: &Item, at: Vec2, cell: Vec2, edge: [f32; 4]) {
    let (w, h) = item.extent();
    let size = Vec2::new(w as f32, h as f32) * cell;
    let rim = cell * 0.04;
    renderer.submit_hud_rect(at.x, at.y, size.x, size.y, edge);
    renderer.submit_hud_rect(at.x + rim.x, at.y + rim.y, size.x - rim.x * 2.0, size.y - rim.y * 2.0, [0.17, 0.19, 0.16, 1.0]);
    let (strokes, color) = drawing(item.kind);
    for &[x, y, sw, sh, shade] in strokes {
        // Lying on its side it points down.
        let [x, y, sw, sh] = if item.turned { [1.0 - y - sh, x, sh, sw] } else { [x, y, sw, sh] };
        // Shade 0 is the red of a cross.
        let c = if shade == 0.0 { [0.80, 0.08, 0.07, 1.0] } else { [(color[0] * shade).min(1.0), (color[1] * shade).min(1.0), (color[2] * shade).min(1.0), 1.0] };
        renderer.submit_hud_rect(at.x + x * size.x, at.y + y * size.y, sw * size.x, sh * size.y, c);
    }
    if matches!(item.kind, ItemKind::Weapon(_) | ItemKind::Mag(_) | ItemKind::JerryCan | ItemKind::Gadget(Gadget::Sentry)) {
        let mut text = StackText::<8>::new();
        let _ = write!(text, "{}", item.count);
        let (cw, ch) = (cell.x * 0.17, cell.y * 0.23);
        let color = if item.count == 0 { [0.98, 0.40, 0.26, 1.0] } else { [0.96, 0.94, 0.80, 1.0] };
        draw_text(renderer, text.as_str(), at.x + size.x - measure_width(text.as_str(), cw) - rim.x * 2.0, at.y + size.y - ch - rim.y * 2.0, cw, ch, color);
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
