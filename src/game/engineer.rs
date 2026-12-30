//! Engineering tools (Welder, Repair Kit, Hammer + Planks), destructible door/window interaction,
//! hostile battering of barriers, and RTS engineering orders for the allied squad.

use std::fmt::Write as _;

use glam::{Vec2, Vec3};
use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use winit::keyboard::KeyCode;

use crate::game::barriers::{OpeningKind, OpeningState};
use crate::game::items::{ItemKind, Pack, ToolKind};
use crate::game::loot::Side;
use crate::game::munitions::Round;
use crate::game::sound::bank::Sfx;
use crate::game::squad::arsenal::swap_to;
use crate::game::squad::Say;
use crate::game::Game;

const WORK_REACH: f32 = 2.8;
const VEHICLE_REACH: f32 = 4.2;
const STRUCTURE_REACH: f32 = 4.0;
/// Seconds to get through the lock of a door, and after which somebody who does not arrive gives up.
const HACK: f32 = 7.0;
const GIVE_UP: f32 = 90.0;
/// How far from their place somebody already works, and reaches for something on the ground.
const ARRIVED: f32 = 0.95;
const GRAB: f32 = 1.9;

/// What somebody is sent to take.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Take {
    /// Magazines for the weapons they have, and grenades.
    Ammo,
    /// The weapon and its magazines. They use it from then on.
    Weapon,
    Everything,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WorkOrder {
    RepairVehicle(usize),
    RightVehicle(usize),
    RepairWork(usize),
    WeldOpening { id: usize, unweld: bool },
    BarricadeOpening(usize),
    Door { id: usize, open: bool },
    /// Opens a locked door.
    Hack(usize),
    /// The panel of the mission, in one of its stages.
    Console(u8),
    /// Something from a bag on the ground.
    Take(u32, Take),
}

impl WorkOrder {
    pub fn label(self) -> &'static str {
        match self {
            Self::RepairVehicle(_) | Self::RepairWork(_) => "REPAIRING",
            Self::RightVehicle(_) => "RIGHTING",
            Self::WeldOpening { unweld: true, .. } => "CUTTING THE WELD",
            Self::WeldOpening { .. } => "WELDING",
            Self::BarricadeOpening(_) => "BARRICADING",
            Self::Door { open: true, .. } => "OPENING",
            Self::Door { .. } => "CLOSING",
            Self::Hack(_) => "HACKING",
            Self::Console(_) => "AT THE CONSOLE",
            Self::Take(..) => "RESUPPLYING",
        }
    }
}

pub struct EngineerState {
    /// Short HUD feedback note and timer.
    pub note: StackText<96>,
    pub note_left: f32,
    spark_timer: f32,
}

impl Default for EngineerState {
    fn default() -> Self {
        Self {
            note: StackText::new(),
            note_left: 0.0,
            spark_timer: 0.0,
        }
    }
}

impl EngineerState {
    pub fn reset(&mut self) {
        self.note = StackText::new();
        self.note_left = 0.0;
        self.spark_timer = 0.0;
    }

    pub fn say(&mut self, msg: &str) {
        self.note = StackText::new();
        let _ = self.note.write_str(msg);
        self.note_left = 2.6;
    }
}

fn consume_plank(pack: &mut Pack) -> bool {
    if let Some(k) = pack.find(ItemKind::Planks) {
        let it = pack.item_mut(k);
        if it.count > 1 {
            it.count -= 1;
        } else {
            pack.remove(k);
        }
        true
    } else {
        false
    }
}

pub fn has_tool(pack: &Pack, t: ToolKind) -> bool {
    pack.find(t.item_kind()).is_some()
}

pub fn has_planks(pack: &Pack) -> bool {
    pack.find(ItemKind::Planks).is_some()
}

impl Game {
    /// Updates player engineering tools, RTS squad engineering orders, and hostile battering of barriers.
    pub(super) fn update_engineering(&mut self, dt: f32) {
        self.engineer.note_left = (self.engineer.note_left - dt).max(0.0);
        self.engineer.spark_timer = (self.engineer.spark_timer - dt).max(0.0);

        // 1. Explosive blasts damage doors & barricades
        let mut nav_dirty = false;
        for i in 0..self.munitions.blasts.len() {
            let b = self.munitions.blasts[i];
            let (rad, dmg, _) = b.round.blast();
            let mult = if b.round == Round::Breach { 4.5 } else { 3.0 };
            if dmg > 0.0 && self.world.barriers.blast(b.pos, rad, dmg * mult) {
                nav_dirty = true;
            }
        }

        // 2. Hostiles near closed/welded/barricaded openings batter them down (scaled by material & breach power)
        if !self.world.barriers.list.is_empty() {
            let n_open = self.world.barriers.list.len();
            for oi in 0..n_open {
                let open = self.world.barriers.list[oi];
                if !open.blocks_enemies() {
                    continue;
                }
                let opos = open.flat();
                let mat_req: u8 = match (open.kind, open.state) {
                    (OpeningKind::SciFiDoor, OpeningState::Welded) => crate::game::nav::WALL_HEAVY,
                    (OpeningKind::SciFiDoor, _) | (OpeningKind::WoodDoor, OpeningState::Barricaded) => crate::game::nav::WALL_BRICK,
                    (OpeningKind::WoodDoor, _) | (OpeningKind::Window, OpeningState::Barricaded) => crate::game::nav::WALL_WOOD,
                    _ => crate::game::nav::WALL_LIGHT,
                };
                let mut dps = 0.0_f32;
                let mut hitters = 0u32;
                self.zombies.for_each_within(opos, 2.4, |zi, _| {
                    if hitters >= 4 {
                        return;
                    }
                    let kind = self.zombies.kind_of(zi);
                    let xeno = self.zombies.is_xeno_at(zi);
                    let bp = crate::game::wits::breach_power(kind, xeno);
                    let mult = crate::game::wits::breach_dps_mult(kind);
                    let eff = if bp >= mat_req { 1.0 } else { 0.25 };
                    dps += 22.0 * mult * eff;
                    hitters += 1;
                });
                if dps > 0.0 && self.world.barriers.list[oi].damage(dps * dt) {
                    nav_dirty = true;
                    self.engineer.say("BARRIER BREACHED!");
                }
            }
        }

        // 3. Player on-foot door toggle & active tool usage
        if self.player.alive
            && self.vehicles.driving.is_none()
            && !self.camera.is_command()
            && !self.menu.open
            && !self.shop.open
            && !self.bag.open
            && !self.quickslot.open
            && !self.npc_dialog_open()
        {
            let ppos = self.player.position;
            let tool = self.player.inventory.loadout.active_tool;

            // Plain E near an unwelded door (when no tool is active) toggles open/closed
            if tool.is_none() && self.input.is_key_just_pressed(KeyCode::KeyE) {
                if let Some(oi) = self.world.barriers.nearest(ppos, WORK_REACH) {
                    if self.world.barriers.list[oi].toggle_open() {
                        nav_dirty = true;
                        self.sound.click();
                    }
                }
            }

            // Using equipped tool with Left Click or E
            let working = tool.is_some() && (self.input.left_down || self.input.is_key_down(KeyCode::KeyE));
            if let Some(t) = tool.filter(|_| working) {
                let unweld = self.input.is_key_down(KeyCode::ShiftLeft) || self.input.is_key_down(KeyCode::ShiftRight);
                if self.apply_tool_action(t, ppos, dt, unweld, true) {
                    nav_dirty = true;
                }
            }
        }

        // 4. Squad jobs & righting overturned vehicles
        nav_dirty |= self.work_squad(dt);
        self.update_righting(dt);

        if nav_dirty {
            self.nav.rebuild(&self.world);
        }
    }

    /// Counts how many people (player + nearby/assigned squadmates) are pushing an overturned
    /// vehicle back onto its wheels.
    pub(super) fn righting_helpers(&self, vi: usize, player_pushing: bool) -> usize {
        let Some(v) = self.vehicles.list.get(vi) else { return 0 };
        let at = v.xz();
        let mut helpers = if player_pushing {
            if self.suit.on { 2 } else { 1 }
        } else {
            0
        };
        for a in &self.allies.allies {
            if !a.is_up() || a.seat.is_some() || a.boarding.is_some() {
                continue;
            }
            let assigned = a.work == Some(WorkOrder::RightVehicle(vi));
            let reach = if assigned { VEHICLE_REACH } else { 4.5 };
            if (assigned || player_pushing) && a.pos.distance(at) <= reach {
                helpers += 1;
            }
        }
        helpers
    }

    fn update_righting(&mut self, dt: f32) {
        let can_push = self.player.alive
            && self.vehicles.driving.is_none()
            && !self.camera.is_command()
            && !self.menu.open
            && !self.shop.open
            && !self.bag.open
            && !self.quickslot.open
            && !self.npc_dialog_open()
            && self.player.inventory.loadout.active_tool.is_none()
            && self.input.is_key_down(KeyCode::KeyE)
            && !(self.camera.is_fps() && self.player.leans(&self.input));
        let player_near = can_push.then(|| self.vehicles.overturned_near(self.player.world_pos())).flatten();

        for vi in 0..self.vehicles.list.len() {
            if !self.vehicles.list[vi].on_side_or_roof() {
                continue;
            }
            let helpers = self.righting_helpers(vi, player_near == Some(vi));
            let righted = self.vehicles.list[vi].heave(helpers, dt);
            let done = self.vehicles.list[vi].tip.righting;
            for a in &mut self.allies.allies {
                if a.work == Some(WorkOrder::RightVehicle(vi)) {
                    a.work_done = done;
                    if righted {
                        a.end_work();
                    }
                }
            }
            if righted {
                let at = self.vehicles.list[vi].pos;
                self.sound.play(Sfx::Dash, at + Vec3::Y * 0.8);
                self.engineer.say("VEHICLE RIGHTED");
            }
        }
    }

    /// Whoever has a job goes to its place and does it. Returns whether some way opened or closed.
    fn work_squad(&mut self, dt: f32) -> bool {
        let mut nav_dirty = false;
        for ai in 0..self.allies.allies.len() {
            let a = &mut self.allies.allies[ai];
            let Some(work) = a.work else { continue };
            if !a.is_up() || a.seat.is_some() || a.boarding.is_some() {
                a.work = None;
                continue;
            }
            a.work_time += dt;
            if a.work_time > GIVE_UP {
                self.finish_work(ai, "THEY COULD NOT DO IT");
                continue;
            }
            let near = a.pos.distance(a.work_at);
            let level = (a.lift - a.order_y).abs() < 1.2;
            let there = near < ARRIVED && level;
            match work {
                WorkOrder::RepairVehicle(vi) => {
                    let Some(v) = self.vehicles.list.get_mut(vi).filter(|v| v.needs_repair()) else {
                        self.finish_work(ai, "VEHICLE REPAIRED");
                        continue;
                    };
                    let at = Vec2::new(v.pos.x, v.pos.z);
                    if a.pos.distance(at) <= VEHICLE_REACH {
                        a.stop_at_work(at);
                        let spark_pos = v.pos + Vec3::Y * 0.9;
                        v.repair(42.0 * dt);
                        self.emit_work_spark(spark_pos);
                    } else {
                        a.order_pos = Some(at);
                    }
                }
                WorkOrder::RightVehicle(vi) => {
                    let Some(v) = self.vehicles.list.get(vi).filter(|v| v.on_side_or_roof() && !v.on_fire()) else {
                        self.allies.allies[ai].end_work();
                        continue;
                    };
                    let at = v.xz();
                    if a.pos.distance(at) <= VEHICLE_REACH {
                        a.stop_at_work(at);
                        a.work_time = 0.0;
                    } else {
                        a.order_pos = Some(at);
                    }
                }
                WorkOrder::RepairWork(wi) => {
                    let Some(w) = self.works.list.get_mut(wi).filter(|w| w.hp < w.role.plan().hp - 0.5) else {
                        self.finish_work(ai, "STRUCTURE REPAIRED");
                        continue;
                    };
                    let at = w.at;
                    if a.pos.distance(at) <= STRUCTURE_REACH {
                        a.stop_at_work(at);
                        w.hp = (w.hp + 55.0 * dt).min(w.role.plan().hp);
                        self.emit_work_spark(Vec3::new(at.x, 1.0, at.y));
                    } else {
                        a.order_pos = Some(at);
                    }
                }
                WorkOrder::WeldOpening { id, unweld } => {
                    let Some(o) = self.world.barriers.list.get(id).copied().filter(|o| o.is_weldable()) else {
                        self.finish_work(ai, "THAT DOOR CANNOT BE WELDED");
                        continue;
                    };
                    if if unweld { o.state != OpeningState::Welded && o.weld <= 0.0 } else { o.state == OpeningState::Welded } {
                        self.finish_work(ai, if unweld { "DOOR UNWELDED" } else { "DOOR WELDED SHUT" });
                        continue;
                    }
                    // Nobody is crushed: it waits until the way is clear.
                    if there && (unweld || !o.passable() || self.doorway_clear(id)) {
                        let o = &mut self.world.barriers.list[id];
                        nav_dirty |= o.apply_weld(dt, unweld);
                        let done = if unweld { 1.0 - o.weld } else { o.weld };
                        let (at, spark) = (o.flat(), o.pos + Vec3::Y * 1.1);
                        self.at_work(ai, at, done);
                        self.emit_work_spark(spark);
                    }
                }
                WorkOrder::BarricadeOpening(id) => {
                    let able = has_planks(&a.kit.inventory.pack);
                    let Some(o) = self.world.barriers.list.get(id).copied().filter(|o| able && o.is_barricadable()) else {
                        self.finish_work(ai, "BARRICADE COMPLETE");
                        continue;
                    };
                    if there && (!o.passable() || self.doorway_clear(id)) {
                        let (used_plank, changed) = self.world.barriers.list[id].apply_barricade(dt);
                        nav_dirty |= changed;
                        if used_plank {
                            consume_plank(&mut self.allies.allies[ai].kit.inventory.pack);
                            self.sound.play(Sfx::HitWall, o.pos + Vec3::Y * 1.2);
                        }
                        self.at_work(ai, o.flat(), o.planks as f32 / o.max_planks.max(1) as f32);
                    }
                }
                WorkOrder::Door { id, open } => {
                    let state = self.world.barriers.list.get(id).map(|o| o.state);
                    if state != Some(if open { OpeningState::Closed } else { OpeningState::Open }) {
                        self.finish_work(ai, "");
                        continue;
                    }
                    if there && (open || self.doorway_clear(id)) {
                        nav_dirty |= self.world.barriers.list[id].toggle_open();
                        let (at, pos) = (self.world.barriers.list[id].flat(), self.world.barriers.list[id].pos + Vec3::Y);
                        self.at_work(ai, at, 1.0);
                        self.sound.play(Sfx::HitMetal, pos);
                        self.finish_work(ai, "");
                    }
                }
                WorkOrder::Hack(id) => {
                    let locked = self.world.barriers.list.get(id).is_some_and(|o| o.state == OpeningState::Locked);
                    if !locked || self.door_lock(id).is_err() {
                        self.finish_work(ai, "");
                        continue;
                    }
                    if there {
                        let (at, pos) = (self.world.barriers.list[id].flat(), self.world.barriers.list[id].pos + Vec3::Y * 1.2);
                        let done = self.allies.allies[ai].work_done + dt / HACK;
                        self.at_work(ai, at, done);
                        if self.engineer.spark_timer <= 0.0 {
                            self.engineer.spark_timer = 0.55;
                            self.sound.play(Sfx::Click, pos);
                        }
                        if done >= 1.0 {
                            self.world.barriers.list[id].state = OpeningState::Open;
                            self.lock_hacked(id);
                            self.sound.play(Sfx::HitMetal, pos);
                            nav_dirty = true;
                            self.finish_work(ai, "LOCK HACKED - THE DOOR IS OPEN");
                        }
                    }
                }
                WorkOrder::Console(stage) => {
                    let Some(at) = self.hollow.console().filter(|_| self.hollow.stage as u8 == stage) else {
                        self.finish_work(ai, "");
                        continue;
                    };
                    if there {
                        self.hollow.helped = true;
                        self.at_work(ai, Vec2::new(at.x, at.z), 0.0);
                    }
                }
                WorkOrder::Take(id, what) => {
                    let Some(at) = self.loot.get(id).map(|s| Vec2::new(s.pos.x, s.pos.z)) else {
                        self.finish_work(ai, "THERE IS NOTHING LEFT");
                        continue;
                    };
                    if level && (near < 0.6 || a.pos.distance(at) < GRAB) {
                        let taken = self.gather(ai, id, what);
                        self.at_work(ai, at, 1.0);
                        self.allies.allies[ai].scavenge_anim = 0.48;
                        self.finish_work(ai, match (taken, what) {
                            (0, Take::Ammo) => "NOTHING FOR THEIR WEAPONS, OR NO ROOM",
                            (0, _) => "NO ROOM IN THEIR BACKPACK",
                            _ => "",
                        });
                        if taken > 0 {
                            let role = self.allies.allies[ai].role;
                            self.allies.squad.say(role, Say::Resupplied);
                        }
                    }
                }
            }
        }
        nav_dirty
    }

    fn finish_work(&mut self, ai: usize, note: &str) {
        self.allies.allies[ai].end_work();
        if !note.is_empty() {
            self.engineer.say(note);
        }
    }

    /// Soldier `ai` looks at `at` with a hand on it.
    fn at_work(&mut self, ai: usize, at: Vec2, done: f32) {
        let a = &mut self.allies.allies[ai];
        a.watch = Some((at - a.pos).normalize_or(Vec2::Y));
        a.handoff = a.handoff.max(0.21);
        a.work_done = done;
        a.work_time = 0.0;
    }

    /// Nobody of ours stands between the leaves of a door.
    fn doorway_clear(&self, id: usize) -> bool {
        let o = &self.world.barriers.list[id];
        let out = |p: Vec2| {
            let to = p - o.flat();
            to.dot(o.normal()).abs() > 0.62 || to.dot(o.right()).abs() > o.half_w + 0.3
        };
        out(self.player.position) && self.allies.allies.iter().filter(|a| a.seat.is_none() && !a.vital.is_dead()).all(|a| out(a.pos))
    }

    /// Soldier `ai` takes things from a bag. Returns how many.
    fn gather(&mut self, ai: usize, id: u32, what: Take) -> usize {
        let (from, to) = (Side::Stash(id), Side::Ally(ai));
        self.allies.allies[ai].stow();
        if what == Take::Everything {
            return self.take_all(from, to);
        }
        let mut taken = 0;
        let mut arm = None;
        if what == Take::Weapon {
            let found = self.loot.get(id).and_then(|s| s.pack.items().iter().enumerate().find_map(|(k, i)| match i.kind {
                ItemKind::Weapon(w) => Some((k, w)),
                _ => None,
            }));
            let Some((k, w)) = found else { return 0 };
            if self.move_item(from, k, to, None).is_err() {
                return 0;
            }
            (arm, taken) = (Some(w), 1);
        }
        let mut k = 0;
        while let Some(kind) = self.loot.get(id).and_then(|s| s.pack.items().get(k)).map(|i| i.kind) {
            let useful = match (kind, arm) {
                (ItemKind::Mag(m), Some(w)) => m == w,
                (ItemKind::Mag(m), None) => self.allies.allies[ai].kit.inventory.is_owned(m),
                (_, None) => kind.grenade_kind().is_some(),
                _ => false,
            };
            if useful && self.move_item(from, k, to, None).is_ok() {
                taken += 1;
            } else {
                k += 1;
            }
        }
        if let Some(w) = arm.filter(|w| w.fires_bullets()) {
            swap_to(&mut self.allies.allies[ai], w);
        }
        taken
    }

    fn emit_work_spark(&mut self, pos: Vec3) {
        if self.engineer.spark_timer <= 0.0 {
            self.engineer.spark_timer = 0.14;
            self.effects.spawn_hit(pos, Vec2::Y, false, true);
            self.sound.play(Sfx::HitMetal, pos);
        }
    }

    /// Executes an active player tool action at `ppos`. Returns true if navigation passability changed.
    fn apply_tool_action(&mut self, tool: ToolKind, ppos: Vec2, dt: f32, shift_unweld: bool, is_player: bool) -> bool {
        match tool {
            ToolKind::Welder => {
                // 1. Check nearby sci-fi door to weld or unweld
                if let Some(oi) = self.world.barriers.nearest(ppos, WORK_REACH) {
                    let o = &mut self.world.barriers.list[oi];
                    if o.is_weldable() {
                        let unweld = shift_unweld || o.state == OpeningState::Welded;
                        let pos3 = o.pos + Vec3::Y * 1.1;
                        let changed = o.apply_weld(dt, unweld);
                        self.emit_work_spark(pos3);
                        return changed;
                    }
                }
                // 2. Otherwise repair nearby damaged vehicle or construction
                if self.repair_nearest(ppos, 35.0 * dt) {
                    return false;
                }
                false
            }
            ToolKind::RepairKit => {
                self.repair_nearest(ppos, 55.0 * dt);
                false
            }
            ToolKind::Extinguisher => {
                self.spray_extinguisher(dt);
                false
            }
            ToolKind::Hammer => {
                if let Some(oi) = self.world.barriers.nearest(ppos, WORK_REACH) {
                    if self.world.barriers.list[oi].is_barricadable() {
                        let ok = if is_player {
                            has_planks(&self.player.inventory.pack)
                        } else {
                            true
                        };
                        if !ok {
                            self.engineer.say("NEED WOOD PLANKS IN BACKPACK");
                            return false;
                        }
                        let pos3 = self.world.barriers.list[oi].pos + Vec3::Y * 1.2;
                        let (used_plank, changed) = self.world.barriers.list[oi].apply_barricade(dt);
                        if used_plank {
                            if is_player {
                                consume_plank(&mut self.player.inventory.pack);
                            }
                            self.sound.play(Sfx::HitWall, pos3);
                            self.engineer.say("PLANK NAILED");
                        }
                        return changed;
                    }
                }
                false
            }
        }
    }

    fn repair_nearest(&mut self, ppos: Vec2, amount: f32) -> bool {
        if let Some(vi) = self
            .vehicles
            .list
            .iter()
            .enumerate()
            .filter(|(_, v)| v.needs_repair() && Vec2::new(v.pos.x, v.pos.z).distance(ppos) <= VEHICLE_REACH)
            .min_by(|(_, a), (_, b)| {
                Vec2::new(a.pos.x, a.pos.z)
                    .distance_squared(ppos)
                    .total_cmp(&Vec2::new(b.pos.x, b.pos.z).distance_squared(ppos))
            })
            .map(|(i, _)| i)
        {
            let pos = self.vehicles.list[vi].pos + Vec3::Y * 0.9;
            self.vehicles.list[vi].repair(amount);
            self.emit_work_spark(pos);
            return true;
        }
        if let Some(wi) = self
            .works
            .list
            .iter()
            .enumerate()
            .filter(|(_, w)| w.hp < w.role.plan().hp - 0.5 && w.at.distance(ppos) <= STRUCTURE_REACH)
            .min_by(|(_, a), (_, b)| a.at.distance_squared(ppos).total_cmp(&b.at.distance_squared(ppos)))
            .map(|(i, _)| i)
        {
            let wpos = self.works.list[wi].at;
            let max_hp = self.works.list[wi].role.plan().hp;
            self.works.list[wi].hp = (self.works.list[wi].hp + amount).min(max_hp);
            self.emit_work_spark(Vec3::new(wpos.x, 1.0, wpos.y));
            return true;
        }
        false
    }

    /// RTS right-click helper: if `target` points at a damaged vehicle, construction, door or window,
    /// assigns a capable selected soldier to perform the engineering task. Returns true if handled.
    pub fn try_order_engineering(&mut self, target: Vec2) -> bool {
        let selected: Vec<usize> = self
            .allies
            .allies
            .iter()
            .enumerate()
            .filter(|(_, a)| a.selected && a.is_up())
            .map(|(i, _)| i)
            .collect();
        if selected.is_empty() {
            return false;
        }

        // 1. Damaged vehicle at target
        if let Some(vi) = self
            .vehicles
            .list
            .iter()
            .enumerate()
            .find(|(_, v)| v.needs_repair() && Vec2::new(v.pos.x, v.pos.z).distance(target) <= 3.6)
            .map(|(i, _)| i)
        {
            if let Some(&ai) = selected.iter().find(|&&i| {
                let p = &self.allies.allies[i].kit.inventory.pack;
                has_tool(p, ToolKind::RepairKit) || has_tool(p, ToolKind::Welder)
            }) {
                let vpos = self.vehicles.list[vi].pos;
                self.allies.allies[ai].put_to_work(WorkOrder::RepairVehicle(vi), Vec3::new(vpos.x, 0.0, vpos.z));
                self.engineer.say("ENGINEER MOVING TO REPAIR VEHICLE");
                return true;
            }
            self.engineer.say("NO REPAIR KIT OR WELDER IN SELECTED SQUAD");
            return true;
        }

        // 2. Damaged construction at target
        if let Some(wi) = self
            .works
            .list
            .iter()
            .enumerate()
            .find(|(_, w)| w.hp < w.role.plan().hp - 0.5 && w.at.distance(target) <= 3.5)
            .map(|(i, _)| i)
        {
            if let Some(&ai) = selected.iter().find(|&&i| {
                let p = &self.allies.allies[i].kit.inventory.pack;
                has_tool(p, ToolKind::RepairKit) || has_tool(p, ToolKind::Welder)
            }) {
                let at = self.works.list[wi].at;
                self.allies.allies[ai].put_to_work(WorkOrder::RepairWork(wi), Vec3::new(at.x, 0.0, at.y));
                self.engineer.say("ENGINEER MOVING TO REPAIR STRUCTURE");
                return true;
            }
        }

        // 3. Door or window at target
        if let Some(oi) = self.world.barriers.nearest(target, 2.6) {
            let o = self.world.barriers.list[oi];
            match o.kind {
                OpeningKind::SciFiDoor if o.is_weldable() => {
                    let unweld = o.state == OpeningState::Welded;
                    let sent = self.send_worker(WorkOrder::WeldOpening { id: oi, unweld });
                    self.engineer.say(sent.err().unwrap_or(if unweld { "SQUAD MOVING TO UNWELD DOOR" } else { "SQUAD MOVING TO WELD DOOR" }));
                    return true;
                }
                OpeningKind::WoodDoor | OpeningKind::Window if o.is_barricadable() => {
                    let sent = self.send_worker(WorkOrder::BarricadeOpening(oi));
                    self.engineer.say(sent.err().unwrap_or("SQUAD MOVING TO BARRICADE OPENING"));
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    pub(super) fn render_engineering_hud(&self, renderer: &mut Renderer) {
        if self.engineer.note_left > 0.0 && !self.engineer.note.as_str().is_empty() {
            draw_text_centered(renderer, self.engineer.note.as_str(), 0.5, 0.24, 0.0068, 0.018, [0.98, 0.80, 0.26, 0.96]);
        }
        if !self.player.alive || self.pointing.on || self.camera.is_command() || self.vehicles.driving.is_some() || self.bag.open || self.menu.open || self.quickslot.open || self.npc_dialog_open() {
            return;
        }
        let ppos = self.player.position;
        if let Some(oi) = self.world.barriers.nearest(ppos, WORK_REACH) {
            let o = self.world.barriers.list[oi];
            let mut msg = StackText::<96>::new();
            match o.kind {
                OpeningKind::SciFiDoor => {
                    let st = o.state.label();
                    let hint = if o.state == OpeningState::Locked {
                        self.door_lock(oi).err().unwrap_or("J: SEND A MARINE TO HACK IT")
                    } else if o.state == OpeningState::Welded {
                        "WELDER: UNWELD"
                    } else if o.state == OpeningState::Broken {
                        "DESTROYED"
                    } else {
                        "E: OPEN/CLOSE   WELDER: WELD SHUT"
                    };
                    let _ = write!(msg, "SCIFI DOOR [{} {:.0}/{:.0} HP]  {}", st, o.hp, o.max_hp, hint);
                }
                OpeningKind::WoodDoor => {
                    let _ = write!(msg, "WOOD DOOR [{}/{} PLANKS {:.0} HP]  HAMMER+PLANKS: BARRICADE", o.planks, o.max_planks, o.hp);
                }
                OpeningKind::Window => {
                    let _ = write!(msg, "WINDOW [{}/{} PLANKS {:.0} HP]  HAMMER+PLANKS: BARRICADE", o.planks, o.max_planks, o.hp);
                }
            }
            draw_text_centered(renderer, msg.as_str(), 0.5, 0.78, 0.0056, 0.015, [0.90, 0.95, 0.84, 0.95]);
        } else if let Some(v) = self
            .vehicles
            .list
            .iter()
            .find(|v| v.needs_repair() && Vec2::new(v.pos.x, v.pos.z).distance(ppos) <= VEHICLE_REACH)
        {
            let mut msg = StackText::<96>::new();
            let _ = write!(msg, "{} {:.0} HP  FLATS {}  ENGINE {:.0}%  KIT (Q) {:.1} S", v.name(), v.hp, v.faults.flats.count_ones(), 100.0 - v.faults.engine / 1.1, v.work_left()/55.0);
            draw_text_centered(renderer, msg.as_str(), 0.5, 0.78, 0.0056, 0.015, [0.55, 0.88, 1.0, 0.95]);
        }
    }
}
