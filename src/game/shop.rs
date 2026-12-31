use core::fmt::{self, Write as _};
use winit::keyboard::KeyCode;

use wiel_engine::hud::Color;
use wiel_engine::input::InputState;
use wiel_engine::renderer::Renderer;
use crate::game::allies::Role;
use crate::game::ids::MapId;
use crate::game::drones::{DroneKind, MAX_EACH};
use crate::game::gear::GOGGLES;
use crate::game::items::{Gadget, ItemKind, CARRY, COLS, ROWS};
use crate::game::player::Player;
use crate::game::ui::{self, Tone, AMBER, CYAN, DIM, GREEN, INK, RED};
use crate::game::weapons::{Inventory, WeaponKind};

pub const XP_COST: u32 = 80;
pub const XP_AMOUNT: u32 = 100;
pub const MEDKIT_COST: u32 = 60;
pub const GRENADES_COST: u32 = 60;
pub const BARRAGE_COST: u32 = 260;
pub const SMOKE_COST: u32 = 90;

pub fn drone_cost(kind: DroneKind) -> u32 {
    match kind {
        DroneKind::Gun => 250,
        DroneKind::Missile => 400,
    }
}

/// Three more magazines for a weapon.
pub fn mags_cost(w: WeaponKind) -> u32 {
    15 + w.stats().cost / 10
}

/// Left column: weapons. Right column: soldiers, drones, support and goggles.
const ITEM_COUNT: usize = CLOSE + 1;
const WEAPONS: usize = WeaponKind::SLOTS;
const SOLDIERS: usize = WEAPONS;
const DRONES: usize = SOLDIERS + 4;
const MISSILE_DRONE: usize = DRONES + 1;
const XP: usize = DRONES + 2;
const MEDKIT: usize = XP + 1;
const GRENADES: usize = XP + 2;
const NIGHT_VISION: usize = XP + 3;
const VISOR: usize = NIGHT_VISION + GOGGLES.len() - 1;
/// Turns to the page of `GEAR`.
const TURN: usize = VISOR + 1;
const CLOSE: usize = VISOR + 2;

/// Second page: what is planted, thrown or used. The last one fills up a sentry gun.
const GEAR: [(&str, u32, &str); 10] = [
    ("C4 CHARGE", Gadget::C4.price(), "BACKSPACE SETS IT OFF. STICKS TO WALLS IN FIRST PERSON"),
    ("INCENDIARY CHARGE", Gadget::Fire.price(), "BACKSPACE SETS IT OFF. LEAVES BURNING FUEL"),
    ("GAS CHARGE", Gadget::Gas.price(), "BACKSPACE SETS IT OFF. TOXIC. A FLAME BLOWS IT UP"),
    ("CLAYMORE", Gadget::Claymore.price(), "GOES OFF WHEN A HOSTILE PASSES IN FRONT"),
    ("SENTRY GUN", Gadget::Sentry.price(), "FIRES BY ITSELF. H PACKS IT UP AGAIN"),
    ("250 ROUNDS FOR A SENTRY", 60, "FOR ONE THAT IS IN YOUR BACKPACK"),
    ("JERRY CAN", 45, "THROW IT - OR USE IT TO POUR FUEL OR FILL A VEHICLE"),
    ("BANDAGE", 15, "HEALS 25. HELPS THE LEGS"),
    ("MEDKIT", 70, "HEALS 70. MENDS LEGS. CLEANS POISON AND RADIATION"),
    ("FIRE EXTINGUISHER", 40, "PUTS OUT VEHICLES, FIRES AND PEOPLE. USE IT AS A TOOL"),
];
const GEAR_ROUNDS: usize = 5;
const GEAR_TURN: usize = GEAR.len();
const GEAR_CLOSE: usize = GEAR.len() + 1;
const GEAR_START_Y: f32 = 0.252;
const GEAR_STEP_Y: f32 = 0.0498;

/// What row `k` of `GEAR` puts in the backpack.
fn gear_item(k: usize) -> ItemKind {
    match k {
        0..=4 => ItemKind::Gadget(Gadget::ALL[k]),
        GEAR_ROUNDS => ItemKind::Gadget(Gadget::Sentry),
        6 => ItemKind::JerryCan,
        7 => ItemKind::Bandage,
        8 => ItemKind::Medkit,
        _ => ItemKind::Extinguisher,
    }
}

const PANEL_W: f32 = 0.86;
const PANEL_H: f32 = 0.897;
const PANEL_X: f32 = 0.5 - PANEL_W * 0.5;
const PANEL_Y: f32 = 0.023;

const BTN_W: f32 = 0.395;
const BTN_H: f32 = 0.0320;
const BTN_X: f32 = 0.5 - 0.0125 - BTN_W;
const BTN_X2: f32 = 0.5 + 0.0125;
const BTN_STEP_Y: f32 = 0.0362;
const WEAPONS_START_Y: f32 = 0.242;
const DRONES_START_Y: f32 = 0.417;
const SUPPORT_START_Y: f32 = 0.514;
const GOGGLES_START_Y: f32 = 0.650;
const CLOSE_BTN_Y: f32 = 0.777;

/// Action emitted by `ShopMenu::update` for the game loop to execute.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ShopAction {
    None,
    BuyOrEquipWeapon(WeaponKind),
    Hire(Role),
    BuyDrone(DroneKind),
    BuyXp,
    BuyMedkit,
    BuyGrenades,
    /// Place in `GOGGLES`.
    BuyGoggles(usize),
    /// A thing for the backpack, and what it costs.
    BuyItem(ItemKind, u32),
    SentryRounds(u32),
    /// The fleet fires at the closest nest or cannon.
    Barrage,
    Smoke,
    Close,
}

/// Tactical Armory & Squad Shop overlay rendered inside the 1-draw-call HUD pass.
#[derive(Clone, Debug)]
pub struct ShopMenu {
    pub open: bool,
    pub selected: usize,
    /// Showing the page of `GEAR`.
    pub gear: bool,
    /// Weapons and support of 1944.
    pub of_1944: bool,
    /// The player is infected: a medkit is of use with full health.
    pub ill: bool,
}

impl Default for ShopMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl ShopMenu {
    pub fn new() -> Self {
        Self {
            open: false,
            selected: 0,
            gear: false,
            of_1944: false,
            ill: false,
        }
    }

    /// Toggles the Armory & Squad Shop open or closed and resets cursor selection.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        (self.selected, self.gear) = (0, false);
    }

    #[inline]
    fn button_rect(index: usize) -> (f32, f32, f32, f32) {
        let row = |start: f32, k: usize| start + k as f32 * BTN_STEP_Y;
        let (x, y) = match index {
            0..WEAPONS => (BTN_X, row(WEAPONS_START_Y, index)),
            NIGHT_VISION..=VISOR => (BTN_X2, row(GOGGLES_START_Y, index - NIGHT_VISION)),
            XP..=GRENADES => (BTN_X2, row(SUPPORT_START_Y, index - XP)),
            SOLDIERS..DRONES => (BTN_X2, row(WEAPONS_START_Y, index - SOLDIERS)),
            DRONES..XP => (BTN_X2, row(DRONES_START_Y, index - DRONES)),
            TURN => (BTN_X, CLOSE_BTN_Y),
            _ => (BTN_X2, CLOSE_BTN_Y),
        };
        (x, y, BTN_W, BTN_H)
    }

    /// There were no goggles in 1944, nor sentry guns, nor Melta Guns.
    fn hidden(&self, index: usize) -> bool {
        self.of_1944 && (index == WEAPONS - 1 || (NIGHT_VISION..=TURN).contains(&index))
    }

    pub(super) fn preview(&self) -> Option<super::ids::MeshId> {
        use super::ids::MeshId;
        if self.gear {
            return (self.selected < GEAR.len()).then(|| gear_item(self.selected)).and_then(super::bag::model);
        }
        match self.selected {
            0..WEAPONS => Some(self.arsenal()[self.selected].mesh()),
            DRONES if !self.of_1944 => Some(MeshId::DroneGun),
            MISSILE_DRONE if !self.of_1944 => Some(MeshId::DroneMissile),
            MEDKIT => Some(MeshId::MedCase),
            GRENADES => Some(MeshId::HandGrenade),
            _ => None,
        }
    }

    fn arsenal(&self) -> [WeaponKind; WEAPONS] {
        WeaponKind::arsenal(if self.of_1944 { MapId::Normandy } else { MapId::EarthOutpost })
    }

    #[inline]
    fn activate(&mut self, index: usize) -> ShopAction {
        match index {
            0..WEAPONS => ShopAction::BuyOrEquipWeapon(self.arsenal()[index]),
            i if self.hidden(i) => ShopAction::None,
            DRONES if self.of_1944 => ShopAction::Barrage,
            MISSILE_DRONE if self.of_1944 => ShopAction::Smoke,
            XP => ShopAction::BuyXp,
            MEDKIT => ShopAction::BuyMedkit,
            GRENADES => ShopAction::BuyGrenades,
            NIGHT_VISION..=VISOR => ShopAction::BuyGoggles(index - NIGHT_VISION),
            SOLDIERS..DRONES => ShopAction::Hire(Role::ALL[index - SOLDIERS]),
            DRONES => ShopAction::BuyDrone(DroneKind::Gun),
            MISSILE_DRONE => ShopAction::BuyDrone(DroneKind::Missile),
            TURN => {
                (self.gear, self.selected) = (true, 0);
                ShopAction::None
            }
            CLOSE => {
                self.open = false;
                ShopAction::Close
            }
            _ => ShopAction::None,
        }
    }

    pub fn update(&mut self, input: &InputState, screen_w: f32, screen_h: f32) -> ShopAction {
        if !self.open {
            return ShopAction::None;
        }
        if self.gear {
            return self.update_gear(input, screen_w, screen_h);
        }

        // Keyboard navigation
        if input.is_key_just_pressed(KeyCode::ArrowUp) || input.is_key_just_pressed(KeyCode::KeyW) {
            self.selected = (self.selected + ITEM_COUNT - 1) % ITEM_COUNT;
        }
        if input.is_key_just_pressed(KeyCode::ArrowDown) || input.is_key_just_pressed(KeyCode::KeyS)
        {
            self.selected = (self.selected + 1) % ITEM_COUNT;
        }

        while self.hidden(self.selected) {
            let up = input.is_key_just_pressed(KeyCode::ArrowUp) || input.is_key_just_pressed(KeyCode::KeyW);
            self.selected = if up { self.selected - 1 } else { self.selected + 1 };
        }

        // Left and right change the column
        let across = [KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::KeyA, KeyCode::KeyD];
        if self.selected < CLOSE && across.iter().any(|&k| input.is_key_just_pressed(k)) {
            self.selected = if self.selected < SOLDIERS { (self.selected + SOLDIERS).min(CLOSE - 1) } else { (self.selected - SOLDIERS).min(WEAPONS - 1) };
            while self.hidden(self.selected) {
                self.selected -= 1;
            }
        }

        // Keyboard confirm
        if input.is_key_just_pressed(KeyCode::Enter) || input.is_key_just_pressed(KeyCode::Space) {
            return self.activate(self.selected);
        }

        // Mouse hover & click
        let mx = input.mouse_pos.x / screen_w.max(1.0);
        let my = input.mouse_pos.y / screen_h.max(1.0);
        let mouse_moved = input.mouse_delta.length_squared() > 0.0;

        for i in (0..ITEM_COUNT).filter(|&i| !self.hidden(i)) {
            let (bx, by, bw, bh) = Self::button_rect(i);
            if mx >= bx && mx <= bx + bw && my >= by && my <= by + bh {
                if mouse_moved || input.left_just_pressed {
                    self.selected = i;
                }
                if input.left_just_pressed {
                    return self.activate(i);
                }
                break;
            }
        }

        ShopAction::None
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        renderer: &mut Renderer,
        gold: u32,
        level: u32,
        xp: u32,
        xp_next: u32,
        allies: u32,
        inv: &Inventory,
        player_hp: f32,
        player_max_hp: f32,
        drones: [usize; 2],
        grenades: u32,
        goggles: [bool; GOGGLES.len()],
    ) {
        if !self.open {
            return;
        }

        let panel = [PANEL_X, PANEL_Y, PANEL_W, PANEL_H];
        renderer.submit_hud_round(panel, ui::R, ui::hex(0x579EAA,0.08), ui::hex(0x163942,0.13));
        renderer.submit_hud_round([PANEL_X,0.199,PANEL_W,0.716],ui::R,ui::hex(0x14232B,0.98),ui::hex(0x091014,0.99));
        ui::heading(renderer, if self.gear { "GEAR" } else { "ARMORY" }, BTN_X, 0.085, 0.207, 0.058, INK);
        let mut buf = StackBuf::<96>::new();
        let kg = inv.total_weight();
        let occupied: u8 = inv.pack.items().iter().map(|item| {
            let (w, h) = item.extent();
            w * h
        }).sum();
        let free = COLS * ROWS - occupied;
        let _ = write!(buf, "LOAD  {kg:.1} / {CARRY:.0} KG     {free} FREE CELLS");
        let load_color = if kg > CARRY || free == 0 { RED } else { CYAN };
        ui::text_in(renderer, buf.as_str(), BTN_X, 0.157, 0.262, 0.0150, load_color);
        ui::segments(renderer, [BTN_X, 0.181, 0.262, 0.005], 20, kg / CARRY, load_color);

        // What the player has, from right to left
        let mut x = BTN_X2 + BTN_W;
        for k in 0..4 {
            buf.clear();
            let (value, name, color) = match k {
                0 => (gold, "GOLD", AMBER),
                1 => (allies, "SQUAD", GREEN),
                2 => (level, "LEVEL", CYAN),
                _ => (player_hp.ceil() as u32, "HEALTH", if player_hp < player_max_hp * 0.4 { RED } else { INK }),
            };
            let _ = write!(&mut buf, "{value}");
            let w = ui::width(renderer, buf.as_str(), 0.026).max(ui::width(renderer, name, 0.0125)) + 0.024;
            x -= w;
            ui::well(renderer, [x, 0.106, w, 0.068]);
            ui::center(renderer, name, x + w * 0.5, 0.115, 0.0125, DIM);
            ui::center(renderer, buf.as_str(), x + w * 0.5, 0.138, 0.026, color);
            if k == 2 {
                ui::bar(renderer, [x + 0.006, 0.1685, w - 0.012, 0.0035], xp as f32 / xp_next.max(1) as f32, CYAN);
            }
            x -= 0.008;
        }
        ui::line(renderer, BTN_X, 0.196, PANEL_W - 0.06);
        if self.gear {
            return self.render_gear(renderer, gold, inv);
        }

        ui::section(renderer, "WEAPONS", BTN_X + 0.002, 0.219, BTN_W);
        for (i, kind) in self.arsenal().into_iter().enumerate() {
            if self.hidden(i) {
                continue;
            }
            let cost = kind.stats().cost;
            let owned = inv.is_owned(kind);
            let equipped = inv.active == kind;
            let room = owned || inv.pack.spot_for(ItemKind::Weapon(kind)).is_some();
            buf.clear();
            let color = if equipped {
                let _ = write!(&mut buf, "IN HAND - 3 MAGS {}G", mags_cost(kind));
                GREEN
            } else if owned {
                let _ = buf.write_str("OWNED");
                CYAN
            } else if !room {
                let _ = buf.write_str("NO ROOM");
                RED
            } else {
                let _ = write!(&mut buf, "{cost}G");
                if gold >= cost { AMBER } else { RED }
            };
            let mut key = StackBuf::<8>::new();
            let _ = write!(&mut key, "{}", kind.digit());
            let tone = if equipped { Tone::Active } else { Tone::Plain };
            goods(renderer, Self::button_rect(i), key.as_str(), kind.stats().name, buf.as_str(), color, tone, self.selected == i);
        }

        ui::section(renderer, "SQUAD", BTN_X2 + 0.002, 0.219, BTN_W);
        ui::section(renderer, if self.of_1944 { "FLEET" } else { "DRONES" }, BTN_X2 + 0.002, 0.3960, BTN_W);
        ui::section(renderer, "SUPPORT", BTN_X2 + 0.002, 0.4930, BTN_W);
        if !self.of_1944 {
            ui::section(renderer, "GOGGLES (N)", BTN_X2 + 0.002, 0.6290, BTN_W);
        }

        // XP, medkit, soldiers and drones
        let full_hp = player_hp >= player_max_hp - 0.5 && !self.ill;
        let hire = |label, k: usize| (label, Role::ALL[k].cost(), None);
        let drone = |label, kind: DroneKind| (label, drone_cost(kind), (drones[kind as usize] >= MAX_EACH).then_some("MAX"));
        let mut support_items: [(&str, u32, Option<&str>); 12] = [
            hire("RIFLEMAN", 0),
            hire("SMG SOLDIER", 1),
            hire("HEAVY MG", 2),
            hire("MEDIC + SMG", 3),
            drone("GUN DRONE", DroneKind::Gun),
            drone("MISSILE DRONE", DroneKind::Missile),
            ("+100 XP", XP_COST, None),
            ("MEDKIT +50 HP", MEDKIT_COST, full_hp.then_some("FULL HP")),
            ("3 HAND GRENADES", GRENADES_COST, (grenades >= Player::MAX_GRENADES).then_some("MAX")),
            (GOGGLES[0].1, GOGGLES[0].2, goggles[0].then_some("OWNED")),
            (GOGGLES[1].1, GOGGLES[1].2, goggles[1].then_some("OWNED")),
            (GOGGLES[2].1, GOGGLES[2].2, goggles[2].then_some("OWNED")),
        ];
        if self.of_1944 {
            support_items[2].0 = "BAR GUNNER";
            support_items[1].0 = "THOMPSON SOLDIER";
            support_items[3].0 = "MEDIC + CARBINE";
            support_items[DRONES - SOLDIERS] = ("NAVAL BARRAGE", BARRAGE_COST, None);
            support_items[MISSILE_DRONE - SOLDIERS] = ("SMOKE SCREEN", SMOKE_COST, None);
        }
        for (offset, &(label, cost, full)) in support_items.iter().enumerate() {
            let idx = SOLDIERS + offset;
            if self.hidden(idx) {
                continue;
            }
            buf.clear();
            let color = price(&mut buf, gold, cost, full);
            goods(renderer, Self::button_rect(idx), "", label, buf.as_str(), color, Tone::Plain, self.selected == idx);
        }

        if !self.of_1944 {
            Self::turn_button(renderer, "EXPLOSIVES + SENTRY GUNS + GEAR", self.selected == TURN);
        }
        ui::button(renderer, rect_of(Self::button_rect(CLOSE)), "CLOSE", 0.0180, Tone::Danger, self.selected == CLOSE);
        ui::keys_centered(renderer, &[("ENTER", "BUY"), ("WASD", "CHOOSE"), ("ESC", "CLOSE")], 0.5, 0.866, 0.0140);
    }
}

/// What it costs, or why it cannot be bought.
fn price(buf: &mut StackBuf<96>, gold: u32, cost: u32, full: Option<&str>) -> Color {
    if let Some(text) = full {
        let _ = buf.write_str(text);
        GREEN
    } else if gold >= cost {
        let _ = write!(buf, "{cost}G");
        AMBER
    } else {
        let _ = write!(buf, "NEED {}G", cost - gold);
        RED
    }
}

fn rect_of((x, y, w, h): (f32, f32, f32, f32)) -> [f32; 4] {
    [x, y, w, h]
}

/// Row with something to buy. `key` is the number that takes it in hand.
#[allow(clippy::too_many_arguments)]
fn goods(r: &mut Renderer, rect: (f32, f32, f32, f32), key: &str, name: &str, note: &str, color: Color, tone: Tone, selected: bool) {
    let [x, y, w, h] = rect_of(rect);
    let ink = ui::row(r, [x, y, w, h], tone, selected);
    let (size, small) = (0.0180, 0.0155);
    let mut at = x + 0.014;
    if !key.is_empty() {
        let cap = 0.0225;
        ui::well(r, [at, y + (h - cap) * 0.5, 0.019, cap]);
        ui::center(r, key, at + 0.0095, y + (h - 0.0140) * 0.5, 0.0140, if selected { AMBER } else { DIM });
        at += 0.027;
    }
    let end = x + w - 0.014;
    ui::text_in(r, name, at, y + (h - size) * 0.5, end - at - ui::width(r, note, small) - 0.010, size, ink);
    ui::right(r, note, end, y + (h - small) * 0.5, small, color);
}

impl ShopMenu {
    fn gear_rect(k: usize) -> (f32, f32, f32, f32) {
        match k {
            GEAR_TURN => Self::button_rect(TURN),
            GEAR_CLOSE => Self::button_rect(CLOSE),
            _ => (BTN_X, GEAR_START_Y + k as f32 * GEAR_STEP_Y, BTN_X2 + BTN_W - BTN_X, 0.044),
        }
    }

    fn update_gear(&mut self, input: &InputState, screen_w: f32, screen_h: f32) -> ShopAction {
        let pressed = |keys: &[KeyCode]| keys.iter().any(|&k| input.is_key_just_pressed(k));
        let n = GEAR.len() + 2;
        if pressed(&[KeyCode::ArrowUp, KeyCode::KeyW]) {
            self.selected = (self.selected + n - 1) % n;
        }
        if pressed(&[KeyCode::ArrowDown, KeyCode::KeyS]) {
            self.selected = (self.selected + 1) % n;
        }
        let mut chosen = pressed(&[KeyCode::Enter, KeyCode::Space]).then_some(self.selected);
        let at = (input.mouse_pos.x / screen_w.max(1.0), input.mouse_pos.y / screen_h.max(1.0));
        let under = (0..n).find(|&k| {
            let (x, y, w, h) = Self::gear_rect(k);
            (x..=x + w).contains(&at.0) && (y..=y + h).contains(&at.1)
        });
        if let Some(k) = under {
            if input.mouse_delta.length_squared() > 0.0 || input.left_just_pressed {
                self.selected = k;
            }
            chosen = chosen.or(input.left_just_pressed.then_some(k));
        }
        match chosen {
            None => ShopAction::None,
            Some(GEAR_TURN) => {
                (self.gear, self.selected) = (false, TURN);
                ShopAction::None
            }
            Some(GEAR_CLOSE) => {
                self.open = false;
                ShopAction::Close
            }
            Some(GEAR_ROUNDS) => ShopAction::SentryRounds(GEAR[GEAR_ROUNDS].1),
            Some(k) => ShopAction::BuyItem(gear_item(k), GEAR[k].1),
        }
    }

    fn turn_button(renderer: &mut Renderer, text: &str, selected: bool) {
        ui::button(renderer, rect_of(Self::button_rect(TURN)), text, 0.0180, Tone::Plain, selected);
    }

    fn render_gear(&self, renderer: &mut Renderer, gold: u32, inv: &Inventory) {
        ui::section(renderer, "EXPLOSIVES AND SUPPLIES", BTN_X + 0.002, 0.222, PANEL_W - 0.06);
        for (k, &(name, cost, what)) in GEAR.iter().enumerate() {
            let [x, y, w, h] = rect_of(Self::gear_rect(k));
            let kind = gear_item(k);
            let selected = self.selected == k;
            let have = inv.pack.count(kind);
            let mut buf = StackBuf::<96>::new();
            let color = if k == GEAR_ROUNDS && !inv.pack.items().iter().any(|i| i.kind == kind && i.count < kind.full()) {
                let _ = buf.write_str("NONE NEEDS THEM");
                DIM
            } else if k != GEAR_ROUNDS && inv.pack.spot_for(kind).is_none() {
                let _ = buf.write_str("NO ROOM");
                RED
            } else {
                if have > 0 && k != GEAR_ROUNDS && gold >= cost {
                    let _ = write!(&mut buf, "HAVE {have}   ");
                }
                price(&mut buf, gold, cost, None)
            };
            let ink = ui::row(renderer, [x, y, w, h], Tone::Plain, selected);
            let end = x + w - 0.016;
            ui::text(renderer, name, x + 0.016, y + (h - 0.0185) * 0.5, 0.0185, ink);
            ui::right(renderer, buf.as_str(), end, y + (h - 0.0165) * 0.5, 0.0165, color);
            let from = x + 0.235;
            ui::text_in(renderer, what, from, y + (h - 0.0145) * 0.5, end - ui::width(renderer, buf.as_str(), 0.0165) - 0.014 - from, 0.0145, DIM);
        }
        Self::turn_button(renderer, "BACK TO WEAPONS AND SQUAD", self.selected == GEAR_TURN);
        ui::button(renderer, rect_of(Self::gear_rect(GEAR_CLOSE)), "CLOSE", 0.0180, Tone::Danger, self.selected == GEAR_CLOSE);
        ui::keys_centered(renderer, &[("SHIFT + COMMA", "WHAT TO PLANT"), ("COMMA", "PLANT IT"), ("BACKSPACE", "SET OFF"), ("H", "PICK UP")], 0.5, 0.866, 0.0140);
    }
}

/// Tiny fixed-capacity stack string buffer for zero-allocation HUD formatting.
struct StackBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackBuf<N> {
    #[inline]
    const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    #[inline]
    fn clear(&mut self) {
        self.len = 0;
    }

    #[inline]
    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl<const N: usize> fmt::Write for StackBuf<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let avail = N.saturating_sub(self.len);
        let copy_len = bytes.len().min(avail);
        if copy_len > 0 {
            self.buf[self.len..self.len + copy_len].copy_from_slice(&bytes[..copy_len]);
            self.len += copy_len;
        }
        Ok(())
    }
}
