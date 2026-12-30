//! What a unit can carry: items with weight and size, and the backpack that holds them. A backpack is a
//! grid without any heap memory, so every soldier and every body has its own.

use crate::game::weapons::WeaponKind;

pub const COLS: u8 = 10;
pub const ROWS: u8 = 7;
/// Items that fit in a backpack, however small they are.
const MAX_ITEMS: usize = 48;
/// Kilograms that somebody carries without slowing down.
pub const CARRY: f32 = 40.0;
/// Speed of whoever carries more than that. They cannot run either.
pub const BURDENED: f32 = 0.55;
/// Liters of a full jerry can, and part of a tank that they fill.
pub const CAN_LITERS: u16 = 20;
pub const CAN_FILLS: f32 = 0.5;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ArmorKind {
    LightVest,
    TacticalPlate,
    ExoRig,
}

impl ArmorKind {
    pub fn max_durability(self) -> u16 {
        match self {
            Self::LightVest => 80,
            Self::TacticalPlate => 140,
            Self::ExoRig => 220,
        }
    }

    /// Fraction of incoming damage absorbed by this armor.
    pub fn mitigation(self) -> f32 {
        match self {
            Self::LightVest => 0.30,
            Self::TacticalPlate => 0.50,
            Self::ExoRig => 0.70,
        }
    }

    pub fn weight(self) -> f32 {
        match self {
            Self::LightVest => 3.5,
            Self::TacticalPlate => 7.0,
            Self::ExoRig => 11.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::LightVest => "KEVLAR VEST",
            Self::TacticalPlate => "TACTICAL PLATE",
            Self::ExoRig => "EXO ARMOR RIG",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GrenadeKind {
    Frag,
    Flash,
    Breach,
}

impl GrenadeKind {
    pub fn item_kind(self) -> ItemKind {
        match self {
            Self::Frag => ItemKind::Grenade,
            Self::Flash => ItemKind::Flashbang,
            Self::Breach => ItemKind::BreachCharge,
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Frag => "FRAG",
            Self::Flash => "FLASH",
            Self::Breach => "BREACH",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Welder,
    RepairKit,
    Hammer,
    Extinguisher,
}

impl ToolKind {
    pub const ALL: [Self; 4] = [Self::Welder, Self::RepairKit, Self::Hammer, Self::Extinguisher];

    pub fn item_kind(self) -> ItemKind {
        match self {
            Self::Welder => ItemKind::Welder,
            Self::RepairKit => ItemKind::RepairKit,
            Self::Hammer => ItemKind::Hammer,
            Self::Extinguisher => ItemKind::Extinguisher,
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Welder => "WELDER",
            Self::RepairKit => "REPAIR",
            Self::Hammer => "HAMMER",
            Self::Extinguisher => "EXTING.",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Weapon(WeaponKind),
    /// Magazine, belt or shells of a weapon.
    Mag(WeaponKind),
    Grenade,
    /// Hides whoever is behind its cloud.
    Smoke,
    /// Leaves those who are close without sight for a while.
    Stun,
    Flashbang,
    BreachCharge,
    Armor(ArmorKind),
    Welder,
    RepairKit,
    Hammer,
    /// Puts out vehicles, fires on the ground and people.
    Extinguisher,
    /// Wooden planks for barricading windows and wooden doors.
    Planks,
    Bandage,
    Medkit,
    /// Starts a heart again. It is not used up.
    Defibrillator,
    /// Raises a wounded, or gives a while of speed.
    Adrenaline,
    Ration,
    Food(Food),
    JerryCan,
    Gadget(Gadget),
}

/// What a unit plants (`gadgets.rs`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Gadget {
    C4,
    /// Remote charges too: one of burning fuel, one of poison gas.
    Fire,
    Gas,
    Claymore,
    Sentry,
}

impl Gadget {
    pub const ALL: [Self; 5] = [Self::C4, Self::Fire, Self::Gas, Self::Claymore, Self::Sentry];

    /// Waits for the radio.
    pub fn is_remote(self) -> bool {
        matches!(self, Self::C4 | Self::Fire | Self::Gas)
    }

    pub const fn price(self) -> u32 {
        match self {
            Self::C4 => 90,
            Self::Fire => 80,
            Self::Gas => 85,
            Self::Claymore => 70,
            Self::Sentry => 380,
        }
    }
}

/// Rounds of a sentry gun with its box full.
pub const SENTRY_ROUNDS: u16 = 250;

/// Things to eat and drink.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Food {
    Can,
    Water,
    Bread,
    Apple,
    Bananas,
}

impl Food {
    pub const ALL: [Self; 5] = [Self::Can, Self::Water, Self::Bread, Self::Apple, Self::Bananas];
}

/// `count` is rounds in a weapon, a magazine or a sentry gun, and liters in a jerry can.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub kind: ItemKind,
    pub count: u16,
    pub x: u8,
    pub y: u8,
    /// Lying on its side: width and height trade places.
    pub turned: bool,
}

/// A place in the grid: column, row and whether the item is turned.
pub type Spot = (u8, u8, bool);

impl ItemKind {
    /// What a hand throws, in the order in which it is chosen.
    pub const THROWN: [Self; 3] = [Self::Grenade, Self::Smoke, Self::Stun];

    /// Magazine that `w` takes. The rifle with a scope uses the same one as without it.
    pub fn mag_of(w: WeaponKind) -> Self {
        Self::Mag(if w == WeaponKind::Kar98Scope { WeaponKind::Kar98 } else { w })
    }

    /// `count` of a new one.
    pub fn full(self) -> u16 {
        match self {
            Self::Weapon(w) | Self::Mag(w) => w.stats().mag as u16,
            Self::Armor(a) => a.max_durability(),
            Self::Welder | Self::RepairKit | Self::Extinguisher => 100,
            Self::Planks => 4,
            Self::JerryCan => CAN_LITERS,
            Self::Gadget(Gadget::Sentry) => SENTRY_ROUNDS,
            _ => 1,
        }
    }

    /// Columns and rows it takes up.
    pub fn size(self) -> (u8, u8) {
        use WeaponKind::*;
        match self {
            Self::Weapon(w) => match w {
                Pistol | Revolver | Colt | Luger => (2, 1),
                Smg | Mp40 => (3, 2),
                Thompson | GrenadeLauncher | CarbineM1 => (4, 2),
                Shotgun | TrenchGun => (5, 1),
                AssaultRifle | Garand | Kar98 | Kar98Scope | Plasma | MeltaGun => (5, 2),
                Flamethrower | M249 | Sniper | Bar | Springfield | SmartGun | Mg42 => (6, 2),
                MissileLauncher | Bazooka => (6, 2),
                Gatling => (6, 3),
            },
            Self::Mag(w) => match w {
                M249 | Flamethrower | SmartGun | Mg42 | Gatling | MeltaGun => (2, 2),
                MissileLauncher | Bazooka => (3, 1),
                GrenadeLauncher => (2, 1),
                _ => (1, 1),
            },
            Self::Armor(ArmorKind::ExoRig) => (2, 3),
            Self::Armor(_) | Self::RepairKit => (2, 2),
            Self::Welder | Self::Hammer | Self::BreachCharge => (2, 1),
            Self::Planks => (3, 1),
            Self::Medkit | Self::Defibrillator => (2, 2),
            Self::Food(Food::Water) => (1, 2),
            Self::Extinguisher => (1, 3),
            Self::Food(Food::Bread) => (2, 1),
            Self::JerryCan => (2, 3),
            Self::Gadget(Gadget::Sentry) => (4, 3),
            Self::Gadget(_) => (2, 1),
            Self::Grenade | Self::Smoke | Self::Stun | Self::Flashbang | Self::Bandage | Self::Ration | Self::Adrenaline | Self::Food(_) => (1, 1),
        }
    }

    /// Kilograms: empty, and what its contents add when it is full.
    fn mass(self) -> (f32, f32) {
        use WeaponKind::*;
        let rounds = |w: WeaponKind| match w {
            Pistol | Luger | Colt | Revolver => 0.2,
            Smg | Mp40 | Thompson | CarbineM1 => 0.5,
            M249 | Mg42 | SmartGun => 3.0,
            Flamethrower => 6.0,
            MeltaGun => 2.5,
            GrenadeLauncher => 1.4,
            MissileLauncher | Bazooka => 3.5,
            Gatling => 8.0,
            _ => 0.4,
        };
        match self {
            Self::Weapon(w) => (
                match w {
                    Pistol | Luger => 0.9,
                    Colt | Revolver => 1.1,
                    Smg | CarbineM1 => 2.5,
                    AssaultRifle | Shotgun | TrenchGun => 3.4,
                    Mp40 | Kar98 | Garand | Springfield | Kar98Scope => 4.1,
                    Thompson | Plasma | GrenadeLauncher => 5.0,
                    Bazooka | Sniper | MeltaGun => 6.5,
                    M249 | Bar | SmartGun => 8.0,
                    MissileLauncher | Flamethrower => 9.0,
                    Mg42 => 11.5,
                    Gatling => 18.0,
                },
                rounds(w),
            ),
            Self::Mag(w) => (0.1, rounds(w)),
            Self::Grenade => (0.4, 0.0),
            Self::Smoke => (0.55, 0.0),
            Self::Stun => (0.25, 0.0),
            Self::Flashbang => (0.35, 0.0),
            Self::BreachCharge => (1.2, 0.0),
            Self::Armor(a) => (a.weight(), 0.0),
            Self::Welder => (1.5, 0.5),
            Self::RepairKit => (2.0, 1.5),
            Self::Hammer => (1.2, 0.0),
            Self::Extinguisher => (3.0, 6.0),
            Self::Planks => (0.0, 4.0),
            Self::Bandage => (0.1, 0.0),
            Self::Medkit => (1.5, 0.0),
            Self::Defibrillator => (3.0, 0.0),
            Self::Adrenaline => (0.1, 0.0),
            Self::Ration => (0.5, 0.0),
            Self::Food(f) => (
                match f {
                    Food::Can => 0.45,
                    Food::Water | Food::Bread => 0.5,
                    Food::Apple => 0.2,
                    Food::Bananas => 0.35,
                },
                0.0,
            ),
            Self::JerryCan => (4.0, 16.0),
            Self::Gadget(g) => match g {
                Gadget::C4 => (1.2, 0.0),
                Gadget::Fire | Gadget::Gas | Gadget::Claymore => (1.6, 0.0),
                Gadget::Sentry => (11.0, 4.0),
            },
        }
    }

    pub fn name(self) -> &'static str {
        use WeaponKind::*;
        match self {
            Self::Weapon(w) => w.stats().name,
            Self::Mag(w) => match w {
                Pistol => "PISTOL MAGAZINE",
                Smg => "SMG MAGAZINE",
                AssaultRifle => "RIFLE MAGAZINE",
                Flamethrower => "FLAMETHROWER TANK",
                M249 => "M249 BELT",
                Shotgun | TrenchGun => "SHOTGUN SHELLS",
                GrenadeLauncher => "40 MM GRENADES",
                MissileLauncher => "MISSILE",
                Revolver => "REVOLVER ROUNDS",
                Sniper => "SNIPER MAGAZINE",
                Gatling => "GATLING BELT",
                Plasma => "PLASMA CELL",
                SmartGun => "SMART GUN BELT",
                Colt => "M1911 MAGAZINE",
                Thompson => "THOMPSON MAGAZINE",
                Garand => "GARAND CLIP",
                CarbineM1 => "CARBINE MAGAZINE",
                Bar => "BAR MAGAZINE",
                Bazooka => "BAZOOKA ROCKET",
                Mg42 => "MG 42 BELT",
                Springfield => "SPRINGFIELD CLIP",
                Kar98 | Kar98Scope => "KAR98K CLIP",
                Mp40 => "MP 40 MAGAZINE",
                Luger => "LUGER MAGAZINE",
                MeltaGun => "MELTA CANISTER",
            },
            Self::Grenade => "HAND GRENADE",
            Self::Smoke => "SMOKE GRENADE",
            Self::Stun => "STUN GRENADE",
            Self::Flashbang => "FLASHBANG",
            Self::BreachCharge => "BREACH CHARGE",
            Self::Armor(a) => a.name(),
            Self::Welder => "WELDING TORCH",
            Self::RepairKit => "REPAIR KIT",
            Self::Hammer => "HAMMER",
            Self::Extinguisher => "FIRE EXTINGUISHER",
            Self::Planks => "WOOD PLANKS",
            Self::Bandage => "BANDAGE",
            Self::Defibrillator => "DEFIBRILLATOR",
            Self::Adrenaline => "ADRENALINE",
            Self::Medkit => "MEDKIT",
            Self::Ration => "RATION",
            Self::Food(f) => match f {
                Food::Can => "CANNED FOOD",
                Food::Water => "BOTTLE OF WATER",
                Food::Bread => "LOAF OF BREAD",
                Food::Apple => "APPLE",
                Food::Bananas => "BANANAS",
            },
            Self::JerryCan => "JERRY CAN",
            Self::Gadget(g) => match g {
                Gadget::C4 => "C4 CHARGE",
                Gadget::Fire => "INCENDIARY CHARGE",
                Gadget::Gas => "GAS CHARGE",
                Gadget::Claymore => "CLAYMORE",
                Gadget::Sentry => "SENTRY GUN",
            },
        }
    }

    /// Health that it gives back, and part of the stamina. `None` for what is not used on oneself.
    pub fn relief(self) -> Option<(f32, f32)> {
        Some(match self {
            Self::Bandage => (25.0, 0.0),
            Self::Medkit => (70.0, 0.0),
            Self::Ration => (10.0, 1.0),
            Self::Adrenaline => (15.0, 1.0),
            Self::Food(f) => match f {
                Food::Can => (8.0, 0.6),
                Food::Water => (2.0, 1.0),
                Food::Bread => (6.0, 0.5),
                Food::Apple => (3.0, 0.25),
                Food::Bananas => (4.0, 0.4),
            },
            _ => return None,
        })
    }

    pub fn is_weapon(self) -> bool {
        matches!(self, Self::Weapon(_))
    }

    pub fn grenade_kind(self) -> Option<GrenadeKind> {
        match self {
            Self::Grenade => Some(GrenadeKind::Frag),
            Self::Flashbang => Some(GrenadeKind::Flash),
            Self::BreachCharge => Some(GrenadeKind::Breach),
            _ => None,
        }
    }

    pub fn tool_kind(self) -> Option<ToolKind> {
        match self {
            Self::Welder => Some(ToolKind::Welder),
            Self::RepairKit => Some(ToolKind::RepairKit),
            Self::Hammer => Some(ToolKind::Hammer),
            Self::Extinguisher => Some(ToolKind::Extinguisher),
            _ => None,
        }
    }
}

/// Quick-select slots and equipped armor configured from the inventory screen (`I`) and accessed with `Q`.
#[derive(Copy, Clone, Debug)]
pub struct Loadout {
    pub weapons: [Option<WeaponKind>; 4],
    pub grenades: [Option<GrenadeKind>; 2],
    pub active_grenade: u8,
    pub tools: [Option<ToolKind>; 3],
    pub active_tool: Option<ToolKind>,
    pub armor: Option<(ArmorKind, f32)>,
    pub last_weapon: Option<WeaponKind>,
}

impl Default for Loadout {
    fn default() -> Self {
        Self {
            weapons: [None; 4],
            grenades: [Some(GrenadeKind::Frag), Some(GrenadeKind::Flash)],
            active_grenade: 0,
            tools: [Some(ToolKind::Welder), Some(ToolKind::RepairKit), Some(ToolKind::Hammer)],
            active_tool: None,
            armor: None,
            last_weapon: None,
        }
    }
}

impl Loadout {
    /// Absorbs a share of incoming damage using equipped armor. Returns remaining damage to health.
    pub fn absorb_damage(&mut self, amount: f32) -> f32 {
        let Some((kind, dur)) = &mut self.armor else {
            return amount;
        };
        if *dur <= 0.0 || amount <= 0.0 {
            self.armor = None;
            return amount;
        }
        let absorbed = (amount * kind.mitigation()).min(*dur);
        *dur -= absorbed;
        if *dur <= 0.01 {
            self.armor = None;
        }
        (amount - absorbed).max(0.0)
    }

    pub fn armor_hp(&self) -> (f32, f32) {
        self.armor.map_or((0.0, 0.0), |(k, d)| (d, k.max_durability() as f32))
    }

    pub fn armor_ratio(&self) -> f32 {
        let (d, m) = self.armor_hp();
        if m > 0.0 { (d / m).clamp(0.0, 1.0) } else { 0.0 }
    }

    pub fn armor_weight(&self) -> f32 {
        self.armor.map_or(0.0, |(k, _)| k.weight())
    }

    pub fn active_grenade_kind(&self) -> GrenadeKind {
        let idx = (self.active_grenade as usize).min(self.grenades.len() - 1);
        self.grenades[idx].unwrap_or(GrenadeKind::Frag)
    }

    pub fn assign_weapon(&mut self, slot: usize, w: WeaponKind) {
        if slot >= self.weapons.len() {
            return;
        }
        for s in &mut self.weapons {
            if *s == Some(w) {
                *s = None;
            }
        }
        self.weapons[slot] = Some(w);
    }

    pub fn auto_slot_weapon(&mut self, w: WeaponKind) {
        if self.weapons.contains(&Some(w)) {
            return;
        }
        if let Some(empty) = self.weapons.iter_mut().find(|s| s.is_none()) {
            *empty = Some(w);
        }
    }

    pub fn assign_grenade(&mut self, slot: usize, g: GrenadeKind) {
        if slot < self.grenades.len() {
            self.grenades[slot] = Some(g);
        }
    }

    pub fn assign_tool(&mut self, slot: usize, t: ToolKind) {
        if slot >= self.tools.len() {
            return;
        }
        for s in &mut self.tools {
            if *s == Some(t) {
                *s = None;
            }
        }
        self.tools[slot] = Some(t);
    }

    /// Removes references to weapons or tools that are no longer in `pack`.
    pub fn clean(&mut self, pack: &Pack) {
        for s in &mut self.weapons {
            if let Some(w) = *s {
                if pack.find(ItemKind::Weapon(w)).is_none() {
                    *s = None;
                }
            }
        }
        if let Some(w) = self.last_weapon {
            if pack.find(ItemKind::Weapon(w)).is_none() {
                self.last_weapon = None;
            }
        }
        if let Some(t) = self.active_tool {
            if pack.find(t.item_kind()).is_none() {
                self.active_tool = None;
            }
        }
    }
}

impl Item {
    pub fn new(kind: ItemKind) -> Self {
        Self::with(kind, kind.full())
    }

    pub fn with(kind: ItemKind, count: u16) -> Self {
        Self { kind, count, x: 0, y: 0, turned: false }
    }

    /// Columns and rows as it lies.
    pub fn extent(&self) -> (u8, u8) {
        extent(self.kind, self.turned)
    }

    pub fn weight(&self) -> f32 {
        let (empty, inside) = self.kind.mass();
        empty + inside * self.count as f32 / self.kind.full().max(1) as f32
    }
}

fn extent(kind: ItemKind, turned: bool) -> (u8, u8) {
    let (w, h) = kind.size();
    if turned { (h, w) } else { (w, h) }
}

/// Grid of `COLS` by `ROWS` cells.
#[derive(Copy, Clone, Debug)]
pub struct Pack {
    items: [Item; MAX_ITEMS],
    len: u8,
}

impl Default for Pack {
    fn default() -> Self {
        Self { items: [Item::with(ItemKind::Bandage, 0); MAX_ITEMS], len: 0 }
    }
}

impl Pack {
    pub fn items(&self) -> &[Item] {
        &self.items[..self.len as usize]
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn weight(&self) -> f32 {
        self.items().iter().map(Item::weight).sum()
    }

    /// Item over a cell.
    pub fn at(&self, x: u8, y: u8) -> Option<usize> {
        self.items().iter().position(|i| {
            let (w, h) = i.extent();
            (i.x..i.x + w).contains(&x) && (i.y..i.y + h).contains(&y)
        })
    }

    pub fn find(&self, kind: ItemKind) -> Option<usize> {
        self.items().iter().position(|i| i.kind == kind)
    }

    pub fn count(&self, kind: ItemKind) -> u32 {
        self.items().iter().filter(|i| i.kind == kind).count() as u32
    }

    /// One bit per cell, without counting item `skip`.
    fn taken(&self, skip: Option<usize>) -> [u16; ROWS as usize] {
        let mut rows = [0u16; ROWS as usize];
        for (_, i) in self.items().iter().enumerate().filter(|(k, _)| Some(*k) != skip) {
            let (w, h) = i.extent();
            for row in &mut rows[i.y as usize..(i.y + h) as usize] {
                *row |= ((1 << w) - 1) << i.x;
            }
        }
        rows
    }

    fn free(rows: &[u16; ROWS as usize], kind: ItemKind, (x, y, turned): Spot) -> bool {
        let (w, h) = extent(kind, turned);
        let mask = ((1u16 << w) - 1).checked_shl(x as u32).unwrap_or(0);
        x + w <= COLS && y + h <= ROWS && rows[y as usize..(y + h) as usize].iter().all(|r| r & mask == 0)
    }

    /// Whether `kind` can lie there. `skip` is an item about to leave its place.
    pub fn fits(&self, kind: ItemKind, spot: Spot, skip: Option<usize>) -> bool {
        (skip.is_some() || (self.len as usize) < MAX_ITEMS) && Self::free(&self.taken(skip), kind, spot)
    }

    /// First free place, turning the item if it only fits that way.
    pub fn spot_for(&self, kind: ItemKind) -> Option<Spot> {
        if self.len as usize >= MAX_ITEMS {
            return None;
        }
        let rows = self.taken(None);
        [false, true].into_iter().find_map(|turned| (0..ROWS).flat_map(|y| (0..COLS).map(move |x| (x, y, turned))).find(|&s| Self::free(&rows, kind, s)))
    }

    /// Puts an item in a place that `fits` accepted.
    pub fn put(&mut self, item: Item, (x, y, turned): Spot) {
        self.items[self.len as usize] = Item { x, y, turned, ..item };
        self.len += 1;
    }

    /// Puts an item wherever it fits. Returns whether there was room.
    pub fn add(&mut self, item: Item) -> bool {
        let spot = self.spot_for(item.kind);
        if let Some(spot) = spot {
            self.put(item, spot);
        }
        spot.is_some()
    }

    /// Takes an item out. The rest keep their order.
    pub fn remove(&mut self, k: usize) -> Item {
        let item = self.items[k];
        self.items.copy_within(k + 1..self.len as usize, k);
        self.len -= 1;
        item
    }

    pub fn item_mut(&mut self, k: usize) -> &mut Item {
        &mut self.items[..self.len as usize][k]
    }

    /// Magazine for `w` with the most rounds.
    pub fn best_mag(&self, w: WeaponKind) -> Option<usize> {
        let kind = ItemKind::mag_of(w);
        (0..self.len as usize).filter(|&k| self.items[k].kind == kind).max_by_key(|&k| self.items[k].count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_never_overlap_and_a_full_backpack_says_no() {
        let mut pack = Pack::default();
        let kinds = [ItemKind::Weapon(WeaponKind::M249), ItemKind::JerryCan, ItemKind::Medkit, ItemKind::Mag(WeaponKind::Bazooka), ItemKind::Weapon(WeaponKind::Pistol), ItemKind::Grenade];
        let mut refused = 0;
        for k in 0..60 {
            refused += !pack.add(Item::new(kinds[k % kinds.len()])) as u32;
        }
        assert!(refused > 0);
        let mut cells = [[0; COLS as usize]; ROWS as usize];
        for i in pack.items() {
            let (w, h) = i.extent();
            for y in i.y..i.y + h {
                for x in i.x..i.x + w {
                    cells[y as usize][x as usize] += 1;
                }
            }
        }
        assert!(cells.iter().flatten().all(|&n| n <= 1));
        let spot = pack.spot_for(ItemKind::Medkit);
        assert!(spot.is_none_or(|s| pack.fits(ItemKind::Medkit, s, None)));
    }

    #[test]
    fn an_item_moves_over_its_own_place_and_not_over_others_or_the_edge() {
        let mut pack = Pack::default();
        let rifle = ItemKind::Weapon(WeaponKind::AssaultRifle);
        assert!(pack.add(Item::new(rifle)) && pack.add(Item::new(ItemKind::Medkit)));
        assert!(pack.fits(rifle, (0, 1, false), Some(0)) && !pack.fits(rifle, (0, 1, false), None));
        assert!(!pack.fits(rifle, (2, 0, false), Some(0)), "on top of the medkit");
        assert!(!pack.fits(rifle, (6, 3, false), Some(0)) && !pack.fits(rifle, (0, 3, true), Some(0)));
        assert!(pack.fits(rifle, (8, 2, true), Some(0)));
    }

    #[test]
    fn every_item_fits_in_an_empty_backpack_and_an_empty_one_weighs_less() {
        for w in WeaponKind::ALL {
            for kind in [ItemKind::Weapon(w), ItemKind::mag_of(w)] {
                assert!(Pack::default().spot_for(kind).is_some());
                assert!(Item::with(kind, 0).weight() < Item::new(kind).weight() && Item::new(kind).weight() < CARRY, "{kind:?}");
            }
        }
    }
}
