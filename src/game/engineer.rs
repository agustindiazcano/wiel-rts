//! Engineering tools (Welder, Repair Kit, Hammer + Planks), destructible door/window interaction,
//! hostile battering of barriers, and RTS engineering orders for the allied squad.

use std::fmt::Write as _;

use glam::{Vec2, Vec3};
use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use winit::keyboard::KeyCode;

use crate::game::barriers::{OpeningKind, OpeningState};
use crate::game::items::{ItemKind, Pack, ToolKind};
use crate::game::munitions::Round;
use crate::game::sound::bank::Sfx;
use crate::game::Game;

const WORK_REACH: f32 = 2.8;
const VEHICLE_REACH: f32 = 4.2;
const STRUCTURE_REACH: f32 = 4.0;
const MAX_WORK_ORDERS: usize = 64;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WorkOrder {
    RepairVehicle(usize),
    RepairWork(usize),
    WeldOpening { id: usize, unweld: bool },
    BarricadeOpening(usize),
}

pub struct EngineerState {
    /// Active RTS engineering order per ally index (preallocated, zero hot-loop allocs).
    pub orders: [Option<WorkOrder>; MAX_WORK_ORDERS],
    /// Short HUD feedback note and timer.
    pub note: StackText<96>,
    pub note_left: f32,
    spark_timer: f32,
}

impl Default for EngineerState {
    fn default() -> Self {
        Self {
            orders: [None; MAX_WORK_ORDERS],
            note: StackText::new(),
            note_left: 0.0,
            spark_timer: 0.0,
        }
    }
}

impl EngineerState {
    pub fn reset(&mut self) {
        self.orders = [None; MAX_WORK_ORDERS];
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

fn has_tool(pack: &Pack, t: ToolKind) -> bool {
    pack.find(t.item_kind()).is_some()
}

fn has_planks(pack: &Pack) -> bool {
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

        // 2. Hostiles near closed/welded/barricaded openings batter them down
        if !self.world.barriers.list.is_empty() {
            let n_open = self.world.barriers.list.len();
            for oi in 0..n_open {
                if !self.world.barriers.list[oi].blocks_enemies() {
                    continue;
                }
                let opos = self.world.barriers.list[oi].flat();
                if let Some(zi) = self.zombies.find_nearest_alive(opos, 2.1) {
                    let zpos = self.zombies.position(zi);
                    if zpos.distance(opos) < 2.1 {
                        if self.world.barriers.list[oi].damage(26.0 * dt) {
                            nav_dirty = true;
                            self.engineer.say("BARRIER BREACHED!");
                        }
                    }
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

        // 4. Squad RTS engineering orders
        let ally_count = self.allies.allies.len().min(MAX_WORK_ORDERS);
        for ai in 0..ally_count {
            let Some(order) = self.engineer.orders[ai] else { continue };
            if !self.allies.allies[ai].is_up() {
                self.engineer.orders[ai] = None;
                continue;
            }
            let apos = self.allies.allies[ai].pos;
            match order {
                WorkOrder::RepairVehicle(vi) => {
                    let Some(v) = self.vehicles.list.get_mut(vi) else {
                        self.engineer.orders[ai] = None;
                        continue;
                    };
                    if !v.needs_repair() {
                        self.engineer.orders[ai] = None;
                        self.engineer.say("VEHICLE REPAIRED");
                        continue;
                    }
                    let vpos = Vec2::new(v.pos.x, v.pos.z);
                    if apos.distance(vpos) <= VEHICLE_REACH {
                        self.allies.allies[ai].order_pos = None;
                        let spark_pos = v.pos + Vec3::Y * 0.9;
                        v.repair(42.0 * dt);
                        self.emit_work_spark(spark_pos);
                    } else {
                        self.allies.allies[ai].order_pos = Some(vpos);
                    }
                }
                WorkOrder::RepairWork(wi) => {
                    let Some(w) = self.works.list.get_mut(wi) else {
                        self.engineer.orders[ai] = None;
                        continue;
                    };
                    let max_hp = w.role.plan().hp;
                    if w.hp >= max_hp - 0.5 {
                        self.engineer.orders[ai] = None;
                        self.engineer.say("STRUCTURE REPAIRED");
                        continue;
                    }
                    let wpos = w.at;
                    if apos.distance(wpos) <= STRUCTURE_REACH {
                        self.allies.allies[ai].order_pos = None;
                        w.hp = (w.hp + 55.0 * dt).min(max_hp);
                        self.emit_work_spark(Vec3::new(wpos.x, 1.0, wpos.y));
                    } else {
                        self.allies.allies[ai].order_pos = Some(wpos);
                    }
                }
                WorkOrder::WeldOpening { id, unweld } => {
                    let Some(o) = self.world.barriers.list.get_mut(id) else {
                        self.engineer.orders[ai] = None;
                        continue;
                    };
                    let done = if unweld { o.state == OpeningState::Open } else { o.state == OpeningState::Welded };
                    if done || !o.is_weldable() {
                        self.engineer.orders[ai] = None;
                        self.engineer.say(if unweld { "DOOR UNWELDED" } else { "DOOR WELDED SHUT" });
                        continue;
                    }
                    let opos = o.flat();
                    if apos.distance(opos) <= WORK_REACH {
                        self.allies.allies[ai].order_pos = None;
                        let pos3 = o.pos + Vec3::Y * 1.1;
                        if o.apply_weld(dt, unweld) {
                            nav_dirty = true;
                        }
                        self.emit_work_spark(pos3);
                    } else {
                        self.allies.allies[ai].order_pos = Some(opos);
                    }
                }
                WorkOrder::BarricadeOpening(id) => {
                    let Some(o) = self.world.barriers.list.get_mut(id) else {
                        self.engineer.orders[ai] = None;
                        continue;
                    };
                    if !o.is_barricadable() || !has_planks(&self.allies.allies[ai].kit.inventory.pack) {
                        self.engineer.orders[ai] = None;
                        self.engineer.say("BARRICADE COMPLETE");
                        continue;
                    }
                    let opos = o.flat();
                    if apos.distance(opos) <= WORK_REACH {
                        self.allies.allies[ai].order_pos = None;
                        let pos3 = o.pos + Vec3::Y * 1.2;
                        let (used_plank, changed) = o.apply_barricade(dt);
                        if used_plank {
                            consume_plank(&mut self.allies.allies[ai].kit.inventory.pack);
                            self.sound.play(Sfx::HitWall, pos3);
                        }
                        if changed {
                            nav_dirty = true;
                        }
                    } else {
                        self.allies.allies[ai].order_pos = Some(opos);
                    }
                }
            }
        }

        if nav_dirty {
            self.nav.rebuild(&self.world);
        }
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
            .filter(|(i, a)| *i < MAX_WORK_ORDERS && a.selected && a.is_up())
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
                self.engineer.orders[ai] = Some(WorkOrder::RepairVehicle(vi));
                let vpos = self.vehicles.list[vi].pos;
                self.allies.allies[ai].order_pos = Some(Vec2::new(vpos.x, vpos.z));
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
                self.engineer.orders[ai] = Some(WorkOrder::RepairWork(wi));
                self.allies.allies[ai].order_pos = Some(self.works.list[wi].at);
                self.engineer.say("ENGINEER MOVING TO REPAIR STRUCTURE");
                return true;
            }
        }

        // 3. Door or window at target
        if let Some(oi) = self.world.barriers.nearest(target, 2.6) {
            let o = self.world.barriers.list[oi];
            match o.kind {
                OpeningKind::SciFiDoor if o.is_weldable() => {
                    if let Some(&ai) = selected.iter().find(|&&i| has_tool(&self.allies.allies[i].kit.inventory.pack, ToolKind::Welder)) {
                        let unweld = o.state == OpeningState::Welded;
                        self.engineer.orders[ai] = Some(WorkOrder::WeldOpening { id: oi, unweld });
                        self.allies.allies[ai].order_pos = Some(o.flat());
                        self.engineer.say(if unweld { "SQUAD MOVING TO UNWELD DOOR" } else { "SQUAD MOVING TO WELD DOOR" });
                        return true;
                    }
                    self.engineer.say("NEED A WELDER IN SELECTED SQUAD");
                    return true;
                }
                OpeningKind::WoodDoor | OpeningKind::Window if o.is_barricadable() => {
                    if let Some(&ai) = selected.iter().find(|&&i| {
                        let p = &self.allies.allies[i].kit.inventory.pack;
                        has_tool(p, ToolKind::Hammer) && has_planks(p)
                    }) {
                        self.engineer.orders[ai] = Some(WorkOrder::BarricadeOpening(oi));
                        self.allies.allies[ai].order_pos = Some(o.flat());
                        self.engineer.say("SQUAD MOVING TO BARRICADE OPENING");
                        return true;
                    }
                    self.engineer.say("NEED HAMMER + WOOD PLANKS IN SELECTED SQUAD");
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
        if !self.player.alive || self.camera.is_command() || self.vehicles.driving.is_some() || self.bag.open || self.menu.open || self.quickslot.open || self.npc_dialog_open() {
            return;
        }
        let ppos = self.player.position;
        if let Some(oi) = self.world.barriers.nearest(ppos, WORK_REACH) {
            let o = self.world.barriers.list[oi];
            let mut msg = StackText::<96>::new();
            match o.kind {
                OpeningKind::SciFiDoor => {
                    let st = match o.state {
                        OpeningState::Open => "OPEN",
                        OpeningState::Closed => "CLOSED",
                        OpeningState::Locked => "LOCKED",
                        OpeningState::Welded => "WELDED",
                        OpeningState::Broken => "BROKEN",
                        OpeningState::Barricaded => "BARRICADED",
                    };
                    let hint = if o.state == OpeningState::Locked {
                        "NO WAY TO OPEN IT FROM HERE"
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
            let _ = write!(msg, "{} [{:.0}/{:.0} HP]  EQUIP REPAIR KIT OR WELDER (Q) TO REPAIR", v.spec().name, v.hp, v.max_hp);
            draw_text_centered(renderer, msg.as_str(), 0.5, 0.78, 0.0056, 0.015, [0.55, 0.88, 1.0, 0.95]);
        }
    }
}
