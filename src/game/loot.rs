//! What lies on the ground and what the dead leave: where it is, how it is drawn, and the rules for
//! passing things between units, bodies and the floor. The screen is in `bag.rs`.

use crate::game::gait::Breath;
use crate::game::infection;
use glam::{Mat4, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use winit::keyboard::KeyCode;

use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::allies::rescue::RUSH;
use crate::game::allies::{Ally, Role, Vital};
use crate::game::ids::{MapId, MeshId};
use crate::game::items::{Food, Item, ItemKind, Pack, Spot, CAN_FILLS, CAN_LITERS, CARRY, Gadget};
use crate::game::models::terrain_height;
use crate::game::sound::bank::Sfx;
use crate::game::weapons::{Detail, Inventory, WeaponKind};
use crate::game::zombie::ZombieKind;
use crate::game::Game;

/// How far somebody reaches for what is on the ground, and for the backpack of somebody else.
const REACH: f32 = 2.6;
const HAND_OVER: f32 = 3.2;
/// Reach to a vehicle that needs fuel.
const TO_TANK: f32 = 3.0;
const SAME_FLOOR: f32 = 1.6;
/// Bags on the map. When there are more, the oldest body goes.
const MOST: usize = 128;
/// Farther than this from the view they are not drawn.
const SHOWN: f32 = 110.0;
/// Chance that one of the infected carries something.
const POCKETS: f64 = 0.35;

/// Things on the ground in one place, or the belongings of somebody dead.
#[derive(Copy, Clone, Debug)]
pub struct Stash {
    /// It does not change when others go away.
    pub id: u32,
    pub pos: Vec3,
    pub yaw: f32,
    pub name: &'static str,
    pub body: bool,
    pub pack: Pack,
}

/// Whose things.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Side {
    Player,
    Ally(usize),
    Stash(u32),
}

/// Why something cannot be done, for the screen.
pub type Refusal = &'static str;

#[derive(Debug)]
pub struct Loot {
    /// From the oldest to the newest.
    pub list: Vec<Stash>,
    max_bags: usize,
    next: u32,
    /// The things of the map are already in place.
    scattered: bool,
    note: String,
    note_left: f32,
    ai_scan: f32,
}

impl Default for Loot {
    fn default() -> Self {
        let max_bags = wiel_engine::memory::MemoryBudget::default().loot_cap().max(MOST);
        Self { list: Vec::with_capacity(max_bags), max_bags, next: 0, scattered: false, note: String::with_capacity(64), note_left: 0.0, ai_scan: 0.0 }
    }
}

impl Loot {
    pub fn reset(&mut self) {
        self.list.clear();
        (self.scattered, self.note_left) = (false, 0.0);
    }

    pub fn get(&self, id: u32) -> Option<&Stash> {
        self.list.iter().find(|s| s.id == id)
    }

    fn get_mut(&mut self, id: u32) -> Option<&mut Stash> {
        self.list.iter_mut().find(|s| s.id == id)
    }

    pub fn push(&mut self, pos: Vec3, name: &'static str, body: bool, pack: Pack) -> u32 {
        if self.list.len() >= self.max_bags {
            let old = self.list.iter().position(|s| s.body).unwrap_or(0);
            self.list.remove(old);
        }
        let id = self.next;
        self.next = self.next.wrapping_add(1);
        self.list.push(Stash { id, pos, yaw: id as f32 * 2.4, name, body, pack });
        id
    }

    /// Leaves an item on the ground, with what is already there if it fits.
    pub fn drop(&mut self, at: Vec3, item: Item) -> u32 {
        let near = self.list.iter_mut().find(|s| !s.body && s.pos.distance(at) < 1.3 && s.pack.spot_for(item.kind).is_some());
        if let Some(s) = near {
            s.pack.add(item);
            return s.id;
        }
        let mut pack = Pack::default();
        pack.add(item);
        self.push(at, "ON THE GROUND", false, pack)
    }

    fn within(&self, feet: Vec3) -> impl Iterator<Item = &Stash> {
        self.list.iter().filter(move |s| !s.pack.is_empty() && flat(s.pos).distance(flat(feet)) < REACH && (s.pos.y - feet.y).abs() < SAME_FLOOR)
    }

    pub fn nearest(&self, feet: Vec3) -> Option<&Stash> {
        self.within(feet).min_by(|a, b| a.pos.distance_squared(feet).total_cmp(&b.pos.distance_squared(feet)))
    }

    /// Message over the game.
    pub(super) fn say(&mut self, text: std::fmt::Arguments) {
        self.note.clear();
        let _ = std::fmt::Write::write_fmt(&mut self.note, text);
        self.note_left = 2.6;
    }
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// What a hostile had on it, if anything. `hint` is the weapon of the player: they tend to find its rounds.
fn belongings(kind: ZombieKind, xeno: bool, arm: WeaponKind, ammo: u32, hint: WeaponKind, rng: &mut impl Rng) -> Option<(&'static str, Pack)> {
    let mut pack = Pack::default();
    if kind == ZombieKind::Soldier {
        pack.add(Item::with(ItemKind::Weapon(arm), ammo.min(arm.stats().mag) as u16));
        for _ in 0..rng.gen_range(1..=3) {
            pack.add(Item::new(ItemKind::mag_of(arm)));
        }
        for (chance, extra) in [(0.35, ItemKind::Grenade), (0.15, if arm.is_1944() { ItemKind::Smoke } else { ItemKind::Stun }), (0.45, ItemKind::Bandage), (0.30, ItemKind::Ration)] {
            if rng.gen_bool(chance) {
                pack.add(Item::new(extra));
            }
        }
        return Some(("ENEMY SOLDIER", pack));
    }
    let person = !xeno && matches!(kind, ZombieKind::Shambler | ZombieKind::Runner | ZombieKind::Brute);
    if !person || kind != ZombieKind::Brute && !rng.gen_bool(POCKETS) {
        return None;
    }
    for _ in 0..if kind == ZombieKind::Brute { 3 } else { 1 } {
        pack.add(Item::new(match rng.gen_range(0..100) {
            0..=44 => ItemKind::mag_of(hint),
            45..=64 => ItemKind::Bandage,
            65..=73 => ItemKind::Ration,
            74..=84 => ItemKind::Food(Food::ALL[rng.gen_range(0..Food::ALL.len())]),
            85..=90 => ItemKind::Grenade,
            91..=92 => ItemKind::Smoke,
            _ => ItemKind::Medkit,
        }));
    }
    Some(("INFECTED", pack))
}

/// What waits for the player around the start of a map, bag by bag.
fn supplies(k: usize, of_1944: bool) -> [Option<ItemKind>; 4] {
    use ItemKind::*;
    use super::items::Food as F;
    use WeaponKind as W;
    let arms = if of_1944 { [W::Thompson, W::TrenchGun, W::Kar98] } else { [W::Smg, W::Shotgun, W::Revolver] };
    let armed = |w: W| [Some(Weapon(w)), Some(ItemKind::mag_of(w)), Some(ItemKind::mag_of(w)), None];
    match k % 9 {
        0 => [Some(JerryCan), None, None, None],
        1 => armed(arms[0]),
        2 => [Some(Medkit), Some(Bandage), Some(Food(F::Water)), None],
        3 => [Some(Grenade), Some(Grenade), Some(Smoke), Some(if of_1944 { Smoke } else { Stun })],
        4 => armed(arms[1]),
        5 => [Some(JerryCan), Some(Ration), Some(Food(F::Apple)), None],
        6 => [Some(Ration), Some(Bandage), Some(Adrenaline), Some(Food(F::Can))],
        7 => armed(arms[2]),
        _ => [Some(Medkit), Some(ItemKind::mag_of(if of_1944 { W::Garand } else { W::AssaultRifle })), None, None],
    }
}

pub fn ally_name(a: &Ally) -> &'static str {
    match a.kit.role {
        None => "OFFICER",
        Some(Role::Rifleman) => "RIFLEMAN",
        Some(Role::Smg) => "SMG SOLDIER",
        Some(Role::Gunner) => "GUNNER",
        Some(Role::Medic) => "MEDIC",
    }
}

impl Game {
    pub(super) fn update_loot(&mut self, dt: f32) {
        let mut rng = crate::game::dice::dice();
        self.loot.note_left -= dt;
        self.loot.ai_scan -= dt;
        if self.loot.ai_scan <= 0.0 {
            self.loot.ai_scan = 0.55;
            crate::game::squad::arsenal::update_logistics(&mut self.allies.allies, &mut self.allies.squad, &mut self.loot, |a, b| self.world.in_sight(a, b));
        }
        self.loot.list.retain(|s| !s.pack.is_empty());
        if !std::mem::replace(&mut self.loot.scattered, true) {
            self.scatter();
            self.set_tables();
        }
        let hint = self.player.inventory.active;
        for i in 0..self.zombies.fallen.len() {
            let f = self.zombies.fallen[i];
            if let Some((name, pack)) = belongings(f.kind, f.xeno, f.arm, f.ammo, hint, &mut rng) {
                self.loot.push(f.pos, name, true, pack);
            }
        }
        for a in &mut self.allies.allies {
            if matches!(a.vital, Vital::Dead(_)) && !a.kit.inventory.pack.is_empty() {
                a.stow();
                let pack = std::mem::take(&mut a.kit.inventory.pack);
                self.loot.push(a.feet(), ally_name(a), true, pack);
            }
        }
        if self.input.is_key_just_pressed(KeyCode::KeyH) && self.can_pick_up() && self.patient_at_hand().is_none() {
            self.pick_up();
        }
        if self.player.dry {
            self.sound.click();
            self.loot.say(format_args!("NO ROUNDS LEFT FOR THE {}", self.player.inventory.active_stats().name));
        }
    }

    fn can_pick_up(&self) -> bool {
        self.player.alive && self.vehicles.driving.is_none() && !self.camera.is_command() && !self.lab.active && self.gear.camera.is_none()
    }

    /// Weapons, supplies and fuel around the start of the map, always in the same places.
    fn scatter(&mut self) {
        let map = self.world.map_id;
        if self.lab.active || matches!(map, MapId::Carrier | MapId::Hollow | MapId::Vault | MapId::ModelLab) {
            return;
        }
        let mut rng = StdRng::seed_from_u64(0x1007 + map as u64);
        let (start, limit) = (self.player.position, self.world.arena_half_size - 3.0);
        for k in 0..18 {
            // Closer to the start there is more.
            let reach = 7.0 + k as f32 * 4.2;
            let place = (0..12).map(|_| start + Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU)) * reach).find(|&p| {
                p.abs().max_element() < limit && self.world.walkable(p) && self.world.resolve_circle(p, 0.6).distance_squared(p) < 1e-4 && !self.nav.is_blocked(p)
            });
            let Some(p) = place else { continue };
            let mut pack = Pack::default();
            for kind in supplies(k, map == MapId::Normandy).into_iter().flatten() {
                pack.add(Item::new(kind));
            }
            self.loot.push(Vec3::new(p.x, terrain_height(p.x, p.y), p.y), "ON THE GROUND", false, pack);
        }
    }

    /// Food on the tables of the buildings of TOWN, always the same.
    pub(super) fn set_tables(&mut self) {
        let Some(town) = &self.world.town else { return };
        let mut rng = StdRng::seed_from_u64(0xF00D);
        for at in town.tables() {
            let mut pack = Pack::default();
            for _ in 0..rng.gen_range(0..4) {
                pack.add(Item::new(ItemKind::Food(Food::ALL[rng.gen_range(0..Food::ALL.len())])));
            }
            if !pack.is_empty() {
                self.loot.push(at, "ON THE TABLE", false, pack);
            }
        }
    }

    /// H: takes what is on the ground, or searches a body.
    fn pick_up(&mut self) {
        let Some(s) = self.loot.nearest(self.player.world_pos()) else { return };
        let (id, body, before) = (s.id, s.body, s.pack.items().len());
        if body {
            self.open_bag(Side::Player, Some(Side::Stash(id)));
            return;
        }
        let first = s.pack.items()[0].kind.name();
        let taken = self.take_all(Side::Stash(id), Side::Player);
        match (taken, before - taken) {
            (0, _) => self.loot.say(format_args!("NO ROOM IN THE BACKPACK")),
            (1, 0) => self.loot.say(format_args!("TAKEN: {first}")),
            (n, 0) => self.loot.say(format_args!("TAKEN: {first} AND {} MORE", n - 1)),
            (n, left) => self.loot.say(format_args!("TAKEN: {n}   NO ROOM FOR {left} MORE")),
        }
    }

    pub fn pack_of(&self, side: Side) -> Option<&Pack> {
        match side {
            Side::Player => Some(&self.player.inventory.pack),
            Side::Ally(i) => self.allies.allies.get(i).map(|a| &a.kit.inventory.pack),
            Side::Stash(id) => self.loot.get(id).map(|s| &s.pack),
        }
    }

    pub(super) fn pack_mut(&mut self, side: Side) -> Option<&mut Pack> {
        match side {
            Side::Player => Some(&mut self.player.inventory.pack),
            Side::Ally(i) => self.allies.allies.get_mut(i).map(|a| &mut a.kit.inventory.pack),
            Side::Stash(id) => self.loot.get_mut(id).map(|s| &mut s.pack),
        }
    }

    pub(super) fn feet_of(&self, side: Side) -> Option<Vec3> {
        match side {
            Side::Player => Some(self.player.world_pos()),
            Side::Ally(i) => self.allies.allies.get(i).map(|a| a.feet()),
            Side::Stash(id) => self.loot.get(id).map(|s| s.pos),
        }
    }

    /// Whether `who` can put a hand in the things of `other`.
    pub(super) fn reaches(&self, who: Side, other: Side) -> bool {
        if who == other {
            return true;
        }
        let (Some(a), Some(b)) = (self.feet_of(who), self.feet_of(other)) else { return false };
        let most = if matches!(other, Side::Stash(_)) { REACH } else { HAND_OVER };
        let gone = |s| matches!(s, Side::Ally(i) if matches!(self.allies.allies[i].vital, Vital::Dead(_)));
        !gone(who) && !gone(other) && flat(a).distance(flat(b)) < most && (a.y - b.y).abs() < SAME_FLOOR
    }

    /// The hands and the weight of a unit after its backpack changed.
    pub(super) fn settle(&mut self, side: Side) {
        match side {
            Side::Player => {
                let p = &mut self.player;
                p.inventory.loadout.clean(&p.inventory.pack);
                if !p.inventory.is_owned(p.inventory.active) {
                    let any = |inv: &Inventory| WeaponKind::ALL.into_iter().find(|&w| inv.is_owned(w));
                    if let Some(w) = p.inventory.loaded_weapon().or_else(|| any(&p.inventory)) {
                        p.equip_weapon(w);
                    }
                }
                p.ammo = p.inventory.active_ammo();
                p.burdened = p.inventory.total_weight() > CARRY;
            }
            Side::Ally(i) => {
                let a = &mut self.allies.allies[i];
                a.kit.inventory.loadout.clean(&a.kit.inventory.pack);
                a.repack();
            }
            Side::Stash(_) => {}
        }
    }

    /// Nobody alive is left without a weapon they can use.
    fn may_leave(&self, side: Side, k: usize) -> Result<Item, Refusal> {
        let item = *self.pack_of(side).and_then(|p| p.items().get(k)).ok_or("NOTHING THERE")?;
        if item.kind.is_weapon() {
            let mut rest = match side {
                Side::Player => self.player.inventory,
                Side::Ally(i) => self.allies.allies[i].kit.inventory,
                Side::Stash(_) => return Ok(item),
            };
            rest.pack.remove(k);
            let armed = match side {
                Side::Player => rest.pack.items().iter().any(|i| i.kind.is_weapon()),
                _ => rest.best_for_squad().is_some(),
            };
            if !armed {
                return Err("THEY MUST KEEP ONE WEAPON");
            }
        }
        Ok(item)
    }

    /// Moves an item to a place of a backpack, or to the first one where it fits.
    pub fn move_item(&mut self, from: Side, k: usize, to: Side, spot: Option<Spot>) -> Result<(), Refusal> {
        const FULL: Refusal = "NO ROOM THERE";
        if from == to {
            let pack = self.pack_mut(from).ok_or("NOTHING THERE")?;
            let item = *pack.items().get(k).ok_or("NOTHING THERE")?;
            let (x, y, turned) = spot.filter(|&s| pack.fits(item.kind, s, Some(k))).ok_or(FULL)?;
            *pack.item_mut(k) = Item { x, y, turned, ..item };
            return Ok(());
        }
        let item = self.may_leave(from, k)?;
        let dest = self.pack_mut(to).ok_or("NOTHING THERE")?;
        let spot = match spot {
            Some(s) => Some(s).filter(|&s| dest.fits(item.kind, s, None)),
            None => dest.spot_for(item.kind),
        };
        dest.put(item, spot.ok_or(FULL)?);
        if let Some(pack) = self.pack_mut(from) {
            pack.remove(k);
        }
        self.settle(from);
        self.settle(to);
        self.sound.click();
        Ok(())
    }

    /// Everything that fits goes from one to the other. Returns how many items did.
    pub fn take_all(&mut self, from: Side, to: Side) -> usize {
        let (mut k, mut taken) = (0, 0);
        while k < self.pack_of(from).map_or(0, |p| p.items().len()) {
            if self.move_item(from, k, to, None).is_ok() {
                taken += 1;
            } else {
                k += 1;
            }
        }
        taken
    }

    /// Leaves an item at the feet of whoever has it. Returns the bag where it is now.
    pub fn drop_item(&mut self, from: Side, k: usize) -> Result<u32, Refusal> {
        if matches!(from, Side::Stash(_)) {
            return Err("IT IS ALREADY ON THE GROUND");
        }
        let item = self.may_leave(from, k)?;
        let feet = self.feet_of(from).ok_or("NOTHING THERE")?;
        if let Some(pack) = self.pack_mut(from) {
            pack.remove(k);
        }
        self.settle(from);
        self.sound.play(Sfx::StepDirt, feet);
        Ok(self.loot.drop(feet, item))
    }

    /// `who` takes a weapon in their hands, or uses something on themselves or on a vehicle.
    pub fn use_item(&mut self, who: Side, k: usize) -> Result<(), Refusal> {
        let item = *self.pack_of(who).and_then(|p| p.items().get(k)).ok_or("NOTHING THERE")?;
        match item.kind {
            ItemKind::Weapon(w) => {
                match who {
                    Side::Player => {
                        self.player.equip_weapon(w);
                    }
                    Side::Ally(_) if !w.fires_bullets() => return Err("ONLY THE ONE YOU CONTROL CAN FIRE THAT"),
                    Side::Ally(i) => {
                        self.allies.allies[i].kit.inventory.active = w;
                        self.settle(who);
                    }
                    Side::Stash(_) => return Err("PICK IT UP FIRST"),
                }
                self.sound.play(Sfx::Reload, self.feet_of(who).unwrap_or_default());
                return Ok(());
            }
            ItemKind::Armor(_) => {
                let ok = match who {
                    Side::Player => self.player.inventory.equip_armor_from_pack(k),
                    Side::Ally(i) => self.allies.allies[i].kit.inventory.equip_armor_from_pack(k),
                    Side::Stash(_) => return Err("PICK IT UP FIRST"),
                };
                if !ok {
                    return Err("CANNOT EQUIP ARMOR");
                }
                self.settle(who);
                self.sound.click();
                return Ok(());
            }
            ItemKind::Welder | ItemKind::RepairKit | ItemKind::Hammer | ItemKind::Extinguisher => {
                let tool = item.kind.tool_kind().unwrap();
                match who {
                    Side::Player => {
                        self.player.inventory.equip_tool(tool);
                    }
                    Side::Ally(i) => {
                        self.allies.allies[i].kit.inventory.equip_tool(tool);
                    }
                    Side::Stash(_) => return Err("PICK IT UP FIRST"),
                }
                self.sound.click();
                return Ok(());
            }
            ItemKind::Planks => return Err("USE WITH HAMMER AT A WINDOW OR WOOD DOOR"),
            ItemKind::JerryCan => return self.refuel(who, k),
            ItemKind::Gadget(g) => return self.plant_from(who, k, g),
            ItemKind::Mag(_) => return Err("RELOAD TO USE IT"),
            ItemKind::Grenade | ItemKind::Smoke | ItemKind::Stun | ItemKind::Flashbang | ItemKind::BreachCharge if who == Side::Player => {
                self.player.ready = item.kind;
                self.sound.play(Sfx::Click, self.feet_of(who).unwrap_or_default());
                return Ok(());
            }
            ItemKind::Grenade | ItemKind::Smoke | ItemKind::Stun | ItemKind::Flashbang | ItemKind::BreachCharge => return Err("ONLY THE ONE YOU CONTROL CAN THROW THAT"),
            ItemKind::Defibrillator => return Err("HOLD H BY SOMEBODY WITHOUT PULSE"),
            _ => {}
        }
        let (heal, rest) = item.kind.relief().ok_or("NOT NEEDED NOW")?;
        let clears = match item.kind {
            ItemKind::Medkit => infection::MEDKIT,
            ItemKind::Bandage => infection::BANDAGE,
            _ => 1.0,
        };
        let useful = match who {
            Side::Player if !self.player.alive => false,
            Side::Player if item.kind == ItemKind::Adrenaline => {
                let p = &mut self.player;
                (p.breath, p.hp, p.rush) = (Breath { left: p.max_stamina, spent: false }, (p.hp + heal).min(p.max_hp), RUSH);
                true
            }
            Side::Ally(i) if item.kind == ItemKind::Adrenaline => self.allies.allies[i].jab(),
            Side::Player => {
                let p = &mut self.player;
                let tired = rest > 0.0 && p.breath.left < p.max_stamina - 1.0;
                let hurt = p.hp < p.max_hp - 0.5;
                let ill = p.load > 0.0 && clears < 1.0;
                let sore = p.harm.needs_care() && clears < 1.0;
                if clears < 1.0 {
                    p.treat(0.0, heal / 70.0);
                }
                p.load *= clears;
                if tired {
                    p.breath.left = (p.breath.left + p.max_stamina * rest).min(p.max_stamina);
                }
                if hurt {
                    p.hp = (p.hp + heal).min(p.max_hp);
                }
                tired || hurt || ill || sore
            }
            Side::Ally(i) => {
                let a = &mut self.allies.allies[i];
                let ill = a.load > 0.0 && clears < 1.0 && !matches!(a.vital, Vital::Dead(_));
                if ill {
                    a.load *= clears;
                }
                a.heal(heal) || ill
            }
            Side::Stash(_) => return Err("PICK IT UP FIRST"),
        };
        if !useful {
            return Err("NOT NEEDED NOW");
        }
        if let Some(pack) = self.pack_mut(who) {
            pack.remove(k);
        }
        self.settle(who);
        self.sound.click();
        Ok(())
    }

    /// Pours a jerry can in the closest vehicle that is not full, or else some of it on the ground.
    fn refuel(&mut self, who: Side, k: usize) -> Result<(), Refusal> {
        let liters = self.pack_of(who).map_or(0, |p| p.items()[k].count);
        if liters == 0 {
            return Err("IT IS EMPTY");
        }
        let at = flat(self.feet_of(who).ok_or("NOTHING THERE")?);
        let list = &mut self.vehicles.list;
        let near = (0..list.len()).filter(|&v| list[v].gap(at) < TO_TANK && list[v].fuel < 0.99).min_by(|&a, &b| list[a].gap(at).total_cmp(&list[b].gap(at)));
        let Some(v) = near else {
            self.pour_fuel(who, k);
            return Ok(());
        };
        let per_liter = CAN_FILLS / CAN_LITERS as f32;
        let poured = (((1.0 - list[v].fuel) / per_liter).ceil() as u16).min(liters);
        list[v].fuel = (list[v].fuel + poured as f32 * per_liter).min(1.0);
        if let Some(pack) = self.pack_mut(who) {
            pack.item_mut(k).count = liters - poured;
        }
        self.settle(who);
        self.sound.click();
        Ok(())
    }

    pub(super) fn render_loot(&self, renderer: &mut Renderer) {
        let eye = if self.camera.is_command() { self.camera.target } else { self.player.world_pos() };
        for s in &self.loot.list {
            if s.pack.is_empty() || s.pos.distance_squared(eye) > SHOWN * SHOWN || self.world.veiled(s.pos) {
                continue;
            }
            let base = Mat4::from_translation(s.pos) * Mat4::from_rotation_y(s.yaw);
            let detail = Detail::of(renderer);
            let mut submit = |mesh: MeshId, local: Mat4, tint: [f32; 4]| renderer.submit(mesh, InstanceRaw::new(base * local, tint), s.pos, 1.2);
            let (mut small, mut cans) = (0, 0);
            if s.body {
                submit(MeshId::Backpack, Mat4::from_translation(Vec3::new(0.55, 0.0, 0.1)), [1.0; 4]);
            }
            let mut guns = 0;
            for item in s.pack.items() {
                match item.kind {
                    ItemKind::Weapon(w) if guns < 3 => {
                        // On its side
                        let at = Vec3::new(guns as f32 * 0.24 - 0.12, 0.035, 0.45 - guns as f32 * 0.2);
                        guns += 1;
                        submit(detail.pick(w.mesh()), Mat4::from_translation(at) * Mat4::from_rotation_y(guns as f32 * 0.5) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2), [1.0; 4]);
                    }
                    ItemKind::Weapon(_) => {}
                    // The rest of a body stays in the backpack.
                    _ if s.body || small >= 6 || cans >= 3 => {}
                    kind => {
                        // The cans, taller, behind the rest
                        let (n, z) = if matches!(kind, ItemKind::JerryCan | ItemKind::Gadget(Gadget::Sentry)) { (&mut cans, -0.62) } else { let row = small / 3; (&mut small, -0.02 - row as f32 * 0.28) };
                        let at = Mat4::from_translation(Vec3::new(-0.36 + (*n % 3) as f32 * 0.36, 0.0, z)) * Mat4::from_rotation_y(*n as f32 * 0.5);
                        *n += 1;
                        let boxed = |size: Vec3| at * Mat4::from_translation(Vec3::Y * size.y * 0.5) * Mat4::from_scale(size);
                        match kind {
                            ItemKind::JerryCan => submit(MeshId::JerryCan, at, [1.0; 4]),
                            ItemKind::Gadget(g) => submit(super::gadgets::mesh_of(g), at, [1.0; 4]),
                            ItemKind::Medkit => submit(MeshId::MedCase, at, [1.0; 4]),
                            ItemKind::Defibrillator => submit(MeshId::Box, boxed(Vec3::new(0.30, 0.14, 0.24)), [0.80, 0.36, 0.08, 1.0]),
                            ItemKind::Adrenaline => submit(MeshId::Box, boxed(Vec3::new(0.05, 0.04, 0.15)), [0.88, 0.74, 0.16, 1.0]),
                            ItemKind::Bandage => submit(MeshId::BandageRoll, at, [1.0; 4]),
                            ItemKind::Ration => submit(MeshId::FieldRation, at, [1.0; 4]),
                            ItemKind::Food(f) => match f {
                                Food::Can => submit(MeshId::TinCan, at, [1.0; 4]),
                                Food::Water => submit(MeshId::WaterBottle, at, [1.0; 4]),
                                Food::Bread => submit(MeshId::Bread, at, [1.0; 4]),
                                Food::Apple => submit(MeshId::Apple, at, [1.0; 4]),
                                Food::Bananas => submit(MeshId::Bananas, at, [1.0; 4]),
                            },
                            ItemKind::Grenade => submit(MeshId::HandGrenade, at * Mat4::from_translation(Vec3::Y * 0.05), [1.0; 4]),
                            // Standing
                            ItemKind::Smoke | ItemKind::Stun | ItemKind::Flashbang => submit(if kind == ItemKind::Smoke { MeshId::SmokeGrenade } else { MeshId::StunGrenade }, at * Mat4::from_translation(Vec3::Y * 0.075) * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2), [1.0; 4]),
                            ItemKind::BreachCharge => submit(MeshId::Box, boxed(Vec3::new(0.24, 0.08, 0.14)), [0.75, 0.22, 0.16, 1.0]),
                            ItemKind::Armor(_) => submit(MeshId::Box, boxed(Vec3::new(0.36, 0.14, 0.40)), [0.24, 0.34, 0.46, 1.0]),
                            ItemKind::Welder => submit(MeshId::Box, boxed(Vec3::new(0.30, 0.12, 0.14)), [0.85, 0.45, 0.12, 1.0]),
                            ItemKind::RepairKit => submit(MeshId::Box, boxed(Vec3::new(0.34, 0.18, 0.22)), [0.68, 0.18, 0.14, 1.0]),
                            ItemKind::Hammer => submit(MeshId::Box, boxed(Vec3::new(0.28, 0.06, 0.10)), [0.55, 0.38, 0.22, 1.0]),
                            ItemKind::Extinguisher => submit(MeshId::Cylinder, boxed(Vec3::new(0.16, 0.50, 0.16)), [0.78, 0.05, 0.04, 1.0]),
                            ItemKind::Planks => submit(MeshId::Box, boxed(Vec3::new(0.65, 0.08, 0.22)), [0.62, 0.44, 0.24, 1.0]),
                            ItemKind::Mag(w) => {
                                let mesh = w.mag_mesh();
                                // The missile is modelled around its axis.
                                let up = if mesh == MeshId::GuidedMissile { 0.07 } else { 0.0 };
                                submit(mesh, at * Mat4::from_translation(Vec3::Y * up), [1.0; 4]);
                            }
                            ItemKind::Weapon(_) => {}
                        }
                    }
                }
            }
        }
    }

    /// What H would do, and the last message.
    pub(super) fn render_loot_hud(&self, renderer: &mut Renderer) {
        let mut line = |text: &str, y: f32, color: [f32; 4]| {
            crate::game::ui::notice(renderer, text, y, 0.0175, color);
        };
        if self.loot.note_left > 0.0 {
            line(&self.loot.note, 0.735, [0.98, 0.84, 0.36, 0.96]);
        }
        if !self.can_pick_up() {
            return;
        }
        if let Some(s) = self.loot.nearest(self.player.world_pos()) {
            use std::fmt::Write;
            let mut text = wiel_engine::font::StackText::<64>::new();
            let first = s.pack.items()[0].kind.name();
            let _ = match s.pack.items().len() {
                _ if s.body => write!(text, "H: SEARCH {}", s.name),
                1 => write!(text, "H: TAKE {first}"),
                n => write!(text, "H: TAKE {first} +{}   I: LOOK", n - 1),
            };
            line(text.as_str(), 0.775, [0.62, 1.0, 0.70, 0.96]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::allies::Role;

    fn quiet() -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.zombies.reset();
        (game.zombies.to_spawn, game.zombies.hold) = (0, true);
        game.allies.reset();
        game
    }

    fn press(game: &mut Game, key: KeyCode) {
        game.input.handle_key(key, true);
        game.step(0.016, 1280.0, 720.0);
        game.input.handle_key(key, false);
    }

    fn everything(game: &Game) -> usize {
        game.loot.list.iter().map(|s| s.pack.items().len()).sum::<usize>() + game.player.inventory.pack.items().len()
    }

    #[test]
    fn things_on_the_ground_are_taken_and_dropped_without_losing_any() {
        let mut game = quiet();
        game.step(0.016, 1280.0, 720.0);
        assert!(game.loot.list.len() >= 8, "only {} bags on the map", game.loot.list.len());
        game.loot.list.clear();
        game.loot.drop(game.player.world_pos(), Item::new(ItemKind::Weapon(WeaponKind::Shotgun)));
        game.loot.drop(game.player.world_pos(), Item::new(ItemKind::JerryCan));
        assert_eq!(game.loot.list.len(), 1);
        let total = everything(&game);
        press(&mut game, KeyCode::KeyH);
        assert!(game.player.inventory.is_owned(WeaponKind::Shotgun) && game.player.inventory.active == WeaponKind::Pistol);
        assert_eq!(everything(&game), total);
        // Without the pistol the shotgun goes to the hands, and it cannot leave.
        let pistol = game.player.inventory.pack.find(ItemKind::Weapon(WeaponKind::Pistol)).unwrap();
        game.drop_item(Side::Player, pistol).unwrap();
        assert!(game.player.inventory.active == WeaponKind::Shotgun && game.player.ammo == 8);
        let gun = game.player.inventory.pack.find(ItemKind::Weapon(WeaponKind::Shotgun)).unwrap();
        assert!(game.drop_item(Side::Player, gun).is_err());
        assert_eq!(everything(&game), total);
    }

    #[test]
    fn a_dead_soldier_leaves_everything_it_carried() {
        let mut game = quiet();
        game.allies.spawn_near(Role::Gunner, game.player.position, &game.world);
        game.step(0.016, 1280.0, 720.0);
        let had = game.allies.allies[0].kit.inventory.pack.items().len();
        game.allies.allies[0].ammo = 42;
        game.allies.allies[0].vital = Vital::Dead(5.0);
        game.step(0.016, 1280.0, 720.0);
        let body = *game.loot.list.iter().find(|s| s.body).expect("no body");
        assert_eq!((body.name, body.pack.items().len()), ("GUNNER", had));
        let gun = body.pack.find(ItemKind::Weapon(WeaponKind::M249)).unwrap();
        assert_eq!(body.pack.items()[gun].count, 42);
        game.step(0.016, 1280.0, 720.0);
        assert_eq!(game.loot.list.iter().filter(|s| s.body).count(), 1, "it left its things twice");
    }

    #[test]
    fn creatures_placed_on_another_map_carry_nothing() {
        for xeno in [false, true] {
            let mut game = quiet();
            game.step(0.016, 1280.0, 720.0);
            let (at, before) = (game.player.position + Vec2::new(0.0, 6.0), game.loot.list.len());
            if xeno {
                game.zombies.settle_xeno(at, ZombieKind::Brute, 0);
            } else {
                game.zombies.settle(at, ZombieKind::Brute, 0);
            }
            let feet = game.zombies.feet(0);
            game.zombies.blast(feet, 4.0, 1e6, &game.world, &mut Vec::new());
            game.step(0.016, 1280.0, 720.0);
            assert_eq!(game.loot.list.len() - before, !xeno as usize, "xeno {xeno}");
        }
    }

    #[test]
    fn enemy_soldiers_leave_their_rifle() {
        let mut game = quiet();
        game.step(0.016, 1280.0, 720.0);
        let at = game.player.position + Vec2::new(0.0, 6.0);
        game.zombies.station(at, 0.0, WeaponKind::AssaultRifle, crate::game::zombie::Post::Trench);
        game.step(0.016, 1280.0, 720.0);
        let from = game.zombies.feet(0) + Vec3::new(0.0, 1.1, -2.0);
        assert!(game.zombies.shoot(from, Vec3::Z, 10.0, 9999.0).is_some_and(|h| h.killed));
        for _ in 0..3 {
            game.step(0.016, 1280.0, 720.0);
        }
        let bodies = || game.loot.list.iter().filter(|s| s.name == "ENEMY SOLDIER");
        assert_eq!(bodies().count(), 1);
        assert!(bodies().next().unwrap().pack.find(ItemKind::Weapon(WeaponKind::AssaultRifle)).is_some());
    }

    #[test]
    fn soldiers_fight_with_the_weapon_they_are_given_and_never_end_up_unarmed() {
        let mut game = quiet();
        game.allies.spawn_near(Role::Smg, game.player.position, &game.world);
        game.player.inventory.unlock_and_equip(WeaponKind::Shotgun);
        game.player.equip_weapon(WeaponKind::Pistol);
        let gun = game.player.inventory.pack.find(ItemKind::Weapon(WeaponKind::Shotgun)).unwrap();
        game.move_item(Side::Player, gun, Side::Ally(0), None).unwrap();
        assert_eq!(game.allies.allies[0].weapon, WeaponKind::Smg);
        let k = game.allies.allies[0].kit.inventory.pack.find(ItemKind::Weapon(WeaponKind::Shotgun)).unwrap();
        game.use_item(Side::Ally(0), k).unwrap();
        assert_eq!((game.allies.allies[0].weapon, game.allies.allies[0].ammo), (WeaponKind::Shotgun, 8));
        game.take_all(Side::Ally(0), Side::Player);
        assert!(game.allies.allies[0].kit.inventory.pack.items().iter().filter(|i| i.kind.is_weapon()).count() >= 1);
        assert!(game.allies.allies[0].kit.inventory.is_owned(game.allies.allies[0].weapon));
    }

    #[test]
    fn a_medkit_raises_the_wounded_and_a_jerry_can_fills_a_tank() {
        let mut game = quiet();
        game.allies.spawn_near(Role::Medic, game.player.position, &game.world);
        assert!(game.allies.hurt(0, 500.0));
        let kit = game.allies.allies[0].kit.inventory.pack.find(ItemKind::Medkit).unwrap();
        game.use_item(Side::Ally(0), kit).unwrap();
        assert!(game.allies.allies[0].is_up());

        game.switch_map(MapId::WallStreet);
        game.skip_cinematic();
        game.step(0.016, 1280.0, 720.0);
        assert!(game.take_wheels(400.0));
        let v = game.vehicles.driving.unwrap();
        game.leave_vehicle();
        game.vehicles.list[v].fuel = 0.1;
        game.player.position = game.vehicles.exit(v, 0, &game.world);
        game.player.inventory.pack.add(Item::new(ItemKind::JerryCan));
        let can = game.player.inventory.pack.find(ItemKind::JerryCan).unwrap();
        game.use_item(Side::Player, can).unwrap();
        assert!((game.vehicles.list[v].fuel - 0.6).abs() < 0.01);
        assert_eq!(game.use_item(Side::Player, can), Err("IT IS EMPTY"));
    }

    #[test]
    fn food_gives_back_some_stamina_and_health_and_is_gone() {
        for f in Food::ALL {
            let mut game = quiet();
            game.step(0.016, 1280.0, 720.0);
            let kind = ItemKind::Food(f);
            let (heal, rest) = kind.relief().unwrap();
            let ration = ItemKind::Ration.relief().unwrap();
            assert!(heal > 0.0 && heal < ration.0 && rest > 0.0 && rest <= ration.1, "{f:?}");
            game.player.inventory.pack.add(Item::new(kind));
            let k = game.player.inventory.pack.find(kind).unwrap();
            assert_eq!(game.use_item(Side::Player, k), Err("NOT NEEDED NOW"));
            (game.player.hp, game.player.breath.left) = (50.0, 0.0);
            game.use_item(Side::Player, k).unwrap();
            assert!((game.player.hp - 50.0 - heal).abs() < 1e-3 && (game.player.breath.left - game.player.max_stamina * rest).abs() < 1e-3, "{f:?}");
            assert!(game.player.inventory.pack.find(kind).is_none());
        }
    }

    /// Every table of TOWN is within reach of somebody who stands on its floor.
    #[test]
    fn there_is_food_on_the_tables_of_the_town() {
        let mut game = quiet();
        game.switch_map(MapId::Town);
        game.skip_cinematic();
        game.step(0.016, 1280.0, 720.0);
        let set: Vec<Stash> = game.loot.list.iter().filter(|s| s.name == "ON THE TABLE").copied().collect();
        assert!(set.len() >= 20 && game.loot.list.len() < MOST - 16, "{} of {}", set.len(), game.loot.list.len());
        for s in &set {
            assert!(s.pack.items().iter().all(|i| matches!(i.kind, ItemKind::Food(_))));
            let floor = (s.pos.y / 3.2).floor() * 3.2;
            let stands = (0..16).map(|k| flat(s.pos) + Vec2::from_angle(k as f32 * 0.4) * 1.3).find(|&p| game.world.settle(p, 0.4, floor).distance(p) < 0.01);
            let p = stands.unwrap_or_else(|| panic!("nobody fits next to {:?}", s.pos));
            assert_eq!(game.loot.nearest(Vec3::new(p.x, floor, p.y)).map(|n| n.id), Some(s.id));
        }
    }

    #[test]
    fn too_much_weight_stops_the_running() {
        let mut game = quiet();
        game.step(0.016, 1280.0, 720.0);
        assert!(!game.player.burdened);
        for _ in 0..2 {
            assert!(game.player.inventory.pack.add(Item::new(ItemKind::JerryCan)));
        }
        game.player.inventory.unlock_and_equip(WeaponKind::Gatling);
        game.input.handle_key(KeyCode::KeyW, true);
        game.input.handle_key(KeyCode::ShiftLeft, true);
        for _ in 0..30 {
            game.step(0.016, 1280.0, 720.0);
        }
        assert!(game.player.burdened && !game.player.is_sprinting);
    }
}
