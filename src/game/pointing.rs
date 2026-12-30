//! Orders to the squad without leaving first or third person (`J`): a click on a marine selects them,
//! and a click on a door, a console, something on the ground or a place tells them what to do there.
//! The wheel goes through what can be done with what is under the crosshair. The game does not stop.
//! What takes a while (`WorkOrder`) is done in `engineer.rs`.

use std::fmt::Write as _;

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::font::{draw_text, draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use winit::keyboard::KeyCode;

use crate::game::allies::Ally;
use crate::game::barriers::{OpeningKind, OpeningState};
use crate::game::engineer::{has_planks, has_tool, Take, WorkOrder};
use crate::game::ids::MeshId;
use crate::game::items::{ItemKind, ToolKind};
use crate::game::loot::ally_name;
use crate::game::models::terrain_height;
use crate::game::player::Stance;
use crate::game::shoulder::sight_line;
use crate::game::squad::Say;
use crate::game::Game;

/// How far something can be pointed at.
const FAR: f32 = 60.0;
/// Distance to the ray at which something is under the crosshair, in first person and from above.
const NEAR: [f32; 2] = [0.45, 0.75];
/// Where somebody stands to work at a door, and at a console.
const AT_DOOR: [f32; 2] = [1.15, 1.7];
const AT_CONSOLE: f32 = 1.4;

/// What is under the crosshair.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Target {
    Marine(usize),
    Wounded(usize),
    Foe(usize),
    Console(Vec3),
    Stash(u32),
    Door(usize),
    Vehicle(usize),
    Ground(Vec3),
}

/// What can be asked for.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Select,
    LetGo,
    Stand,
    Crouch,
    Prone,
    Follow,
    Stay,
    Go,
    Run,
    GoCrouched,
    GoProne,
    Attack,
    Help,
    Use,
    TakeAmmo,
    TakeWeapon,
    TakeAll,
    Open,
    Close,
    Weld,
    Unweld,
    Hack,
    Barricade,
    Board,
    Repair,
    Right,
}

impl Act {
    pub fn label(self) -> &'static str {
        match self {
            Act::Select => "SELECT",
            Act::LetGo => "LET GO",
            Act::Stand => "STAND UP",
            Act::Crouch => "CROUCH",
            Act::Prone => "LIE DOWN",
            Act::Follow => "FOLLOW ME",
            Act::Stay => "STAY THERE",
            Act::Go => "GO THERE",
            Act::Run => "RUN THERE",
            Act::GoCrouched => "GO THERE CROUCHED",
            Act::GoProne => "GO THERE PRONE",
            Act::Attack => "ATTACK",
            Act::Help => "HELP THEM",
            Act::Use => "USE THE CONSOLE",
            Act::TakeAmmo => "TAKE AMMO",
            Act::TakeWeapon => "TAKE THE WEAPON",
            Act::TakeAll => "TAKE EVERYTHING",
            Act::Open => "OPEN",
            Act::Close => "CLOSE",
            Act::Weld => "WELD SHUT",
            Act::Unweld => "CUT THE WELD",
            Act::Hack => "HACK THE LOCK",
            Act::Barricade => "BARRICADE",
            Act::Board => "GET IN",
            Act::Repair => "REPAIR",
            Act::Right => "RIGHT VEHICLE",
        }
    }
}

const MOST: usize = 6;

/// Up to `MOST` actions, without heap.
#[derive(Copy, Clone, Debug, Default)]
struct Acts {
    list: [Option<Act>; MOST],
    n: usize,
}

impl Acts {
    fn add(&mut self, act: Act) {
        if self.n < MOST {
            self.list[self.n] = Some(act);
            self.n += 1;
        }
    }

    fn of(acts: &[Act]) -> Self {
        let mut all = Self::default();
        acts.iter().for_each(|&a| all.add(a));
        all
    }
}

#[derive(Debug, Default)]
pub struct Pointing {
    pub on: bool,
    pub target: Option<Target>,
    acts: Acts,
    /// Which of them the click asks for.
    pick: usize,
}

impl Pointing {
    pub fn act(&self) -> Option<Act> {
        self.acts.list.get(self.pick).copied().flatten()
    }
}

/// Two targets are the same thing, although the ground moves with the crosshair.
fn same(a: Option<Target>, b: Option<Target>) -> bool {
    matches!((a, b), (Some(Target::Ground(_)), Some(Target::Ground(_)))) || a == b
}

impl Game {
    fn can_point(&self) -> bool {
        self.player.alive
            && !self.camera.is_command()
            && self.vehicles.driving.is_none()
            && self.cabin.is_none()
            && self.gear.camera.is_none()
            && !self.works.active
            && !self.editor.active
            && !self.lab.active
            && !self.cinematic_active()
            && !self.allies.allies.is_empty()
    }

    /// J starts and ends the orders; so does the right button in the views with a crosshair.
    /// Returns whether the left button belongs to them.
    pub(super) fn update_pointing(&mut self) -> bool {
        let shift = self.input.is_key_down(KeyCode::ShiftLeft) || self.input.is_key_down(KeyCode::ShiftRight);
        let key = self.input.is_key_just_pressed(KeyCode::KeyJ) && !(shift && self.jets.any());
        if key && !self.pointing.on && self.can_point() {
            self.pointing = Pointing { on: true, ..Pointing::default() };
            self.player_selected = false;
            self.sound.click();
        } else if self.pointing.on && (key || !self.can_point() || self.camera.is_fps() && self.input.right_down) {
            self.stop_pointing();
        }
        if !self.pointing.on {
            return false;
        }
        self.look_for_target();
        if self.input.scroll_delta.abs() > 1e-4 {
            let n = self.pointing.acts.n.max(1);
            self.pointing.pick = if self.input.scroll_delta < 0.0 { (self.pointing.pick + 1) % n } else { (self.pointing.pick + n - 1) % n };
            self.input.scroll_delta = 0.0;
        }
        let ctrl = self.input.is_key_down(KeyCode::ControlLeft) || self.input.is_key_down(KeyCode::ControlRight);
        if self.input.left_just_pressed && !ctrl && !self.quickslot.open {
            self.point_order();
        }
        !ctrl
    }

    /// The keys go back to the player, and nobody stays selected.
    pub fn stop_pointing(&mut self) {
        self.pointing = Pointing::default();
        self.allies.deselect_all();
    }

    pub(super) fn look_for_target(&mut self) {
        let target = self.target_at_crosshair();
        if !same(target, self.pointing.target) {
            self.pointing.pick = 0;
        }
        self.pointing.target = target;
        self.pointing.acts = target.map_or(Acts::default(), |t| self.acts_for(t));
        self.pointing.pick = self.pointing.pick.min(self.pointing.acts.n.saturating_sub(1));
    }

    fn target_at_crosshair(&self) -> Option<Target> {
        let mut ray = self.cursor_ray();
        let fps = self.camera.is_fps();
        if self.player.behind {
            ray.origin = sight_line(ray.origin, ray.dir, self.player.eye_world_pos());
        }
        // From above there may be a roof that is not drawn: only the ground counts.
        let end = if fps { self.world.trace(ray.origin, ray.dir, FAR).map(|h| h.0) } else { super::raycast_ground(&ray, 300.0).map(|p| p.distance(ray.origin)) };
        let most = end.unwrap_or(FAR);
        let near = NEAR[!fps as usize];
        // Distance along the ray, when it passes close enough to `p`.
        let hit = |p: Vec3, radius: f32| {
            let to = p - ray.origin;
            let t = to.dot(ray.dir);
            (t > 0.2 && t < most + 0.7 && (to - ray.dir * t).length() < radius).then_some(t)
        };
        let closest = |list: &mut dyn Iterator<Item = (usize, f32)>| list.min_by(|a, b| a.1.total_cmp(&b.1)).map(|c| c.0);
        if let Some((i, _, _)) = self.zombies.trace(ray.origin, ray.dir, most).filter(|h| self.zombies.known(h.0)) {
            return Some(Target::Foe(i));
        }
        let body = |a: &Ally| {
            let tall = if a.is_up() { 1.0 - 0.3 * a.crouch - 0.75 * a.prone } else { 0.25 };
            [0.35, 0.95, 1.55].into_iter().filter_map(|y| hit(a.feet() + Vec3::Y * (y * tall), near)).min_by(f32::total_cmp)
        };
        let people = self.allies.allies.iter().enumerate().filter(|(_, a)| !a.vital.is_dead() && a.seat.is_none() && !a.hidden() && !self.world.veiled(a.feet()));
        if let Some(i) = closest(&mut people.filter_map(|(i, a)| body(a).map(|t| (i, t)))) {
            return Some(if self.allies.allies[i].is_up() { Target::Marine(i) } else { Target::Wounded(i) });
        }
        if let Some(at) = self.hollow.console().filter(|&at| hit(at, 0.9).is_some()) {
            return Some(Target::Console(at));
        }
        let bags = self.loot.list.iter().enumerate().filter(|(_, s)| !s.pack.is_empty() && !self.world.veiled(s.pos));
        if let Some(k) = closest(&mut bags.filter_map(|(k, s)| hit(s.pos + Vec3::Y * 0.15, near + 0.1).map(|t| (k, t)))) {
            return Some(Target::Stash(self.loot.list[k].id));
        }
        let ground = end.map(|t| ray.origin + ray.dir * t);
        let doors = self.world.barriers.list.iter().enumerate().filter(|(_, o)| o.state != OpeningState::Broken).filter_map(|(k, o)| {
            // An open door is pointed at by its frame or its threshold: through it goes the view.
            let threshold = ground.filter(|p| o.flat().distance(Vec2::new(p.x, p.z)) < 0.9).map(|p| p.distance(ray.origin));
            let n = o.normal();
            let across = ray.dir.x * n.x + ray.dir.z * n.y;
            let t = (o.pos - ray.origin).dot(Vec3::new(n.x, 0.0, n.y)) / if across.abs() < 1e-4 { return threshold.map(|t| (k, t)) } else { across };
            let p = ray.origin + ray.dir * t;
            let (side, up) = ((Vec2::new(p.x, p.z) - o.flat()).dot(o.right()).abs(), p.y - o.pos.y);
            let on = t > 0.0 && t < most + 0.5 && t < 25.0 && side < o.half_w + 0.3 && up > -0.1 && up < o.sill_y + o.height + 0.35;
            let frame = side > o.half_w - 0.3 || up > o.sill_y + o.height - 0.35;
            (on && (!o.passable() || frame)).then_some(t).or(threshold).map(|t| (k, t))
        });
        if let Some(k) = closest(&mut { doors }) {
            return Some(Target::Door(k));
        }
        if let Some(v) = self.vehicles.pick(&ray).filter(|&v| self.vehicles.list[v].pos.distance(ray.origin) < most + 4.0) {
            return Some(Target::Vehicle(v));
        }
        let mut p = ground?;
        if p.y > self.player.world_pos().y.max(terrain_height(p.x, p.z)) + 0.4 && fps && self.world.town.is_none() {
            // On a wall: at its foot, on this side.
            let back = Vec2::new(ray.dir.x, ray.dir.z).normalize_or_zero() * 0.7;
            p = Vec3::new(p.x - back.x, 0.0, p.z - back.y);
            p.y = terrain_height(p.x, p.z);
        }
        Some(Target::Ground(p))
    }

    fn acts_for(&self, target: Target) -> Acts {
        let some = self.allies.selected_count() > 0;
        match target {
            Target::Marine(i) => {
                let a = &self.allies.allies[i];
                if !a.selected {
                    return Acts::of(&[Act::Select]);
                }
                let mut acts = Acts::of(&[Act::LetGo]);
                for (stance, act) in [(Stance::Standing, Act::Stand), (Stance::Crouched, Act::Crouch), (Stance::Prone, Act::Prone)] {
                    if a.stance != stance {
                        acts.add(act);
                    }
                }
                acts.add(Act::Stay);
                acts.add(Act::Follow);
                acts
            }
            Target::Wounded(_) => Acts::of(&[Act::Help]),
            Target::Foe(_) => Acts::of(&[Act::Attack]),
            Target::Console(_) => Acts::of(&[Act::Use]),
            Target::Stash(id) => {
                let mut acts = Acts::default();
                let Some(s) = self.loot.get(id) else { return acts };
                let has = |f: fn(ItemKind) -> bool| s.pack.items().iter().any(|i| f(i.kind));
                if has(|k| matches!(k, ItemKind::Mag(_)) || k.grenade_kind().is_some()) {
                    acts.add(Act::TakeAmmo);
                }
                if has(ItemKind::is_weapon) {
                    acts.add(Act::TakeWeapon);
                }
                acts.add(Act::TakeAll);
                acts
            }
            Target::Door(k) => {
                let o = &self.world.barriers.list[k];
                match (o.kind, o.state) {
                    (_, OpeningState::Locked) => Acts::of(&[Act::Hack]),
                    (_, OpeningState::Welded) => Acts::of(&[Act::Unweld]),
                    (OpeningKind::SciFiDoor, OpeningState::Closed) => Acts::of(&[Act::Open, Act::Weld]),
                    (OpeningKind::SciFiDoor, _) => Acts::of(&[Act::Close, Act::Weld]),
                    (OpeningKind::WoodDoor, OpeningState::Open) => Acts::of(&[Act::Close, Act::Barricade]),
                    (OpeningKind::WoodDoor, OpeningState::Closed) => Acts::of(&[Act::Open, Act::Barricade]),
                    _ if o.is_barricadable() => Acts::of(&[Act::Barricade]),
                    _ => Acts::default(),
                }
            }
            Target::Vehicle(v) => {
                let car = &self.vehicles.list[v];
                if car.on_side_or_roof() {
                    if !car.on_fire() && car.right_need().is_some() {
                        Acts::of(&[Act::Right])
                    } else {
                        Acts::default()
                    }
                } else if car.needs_repair() {
                    Acts::of(&[Act::Board, Act::Repair])
                } else {
                    Acts::of(&[Act::Board])
                }
            }
            Target::Ground(_) if some => Acts::of(&[Act::Go, Act::Run, Act::GoCrouched, Act::GoProne, Act::Follow]),
            Target::Ground(_) => Acts::default(),
        }
    }

    /// Does what the crosshair says, with whoever is selected. With nobody selected, whoever can do it
    /// and is closest goes.
    pub fn point_order(&mut self) {
        let (Some(target), act) = (self.pointing.target, self.pointing.act()) else { return };
        let Some(act) = act else {
            if matches!(target, Target::Ground(_)) {
                self.engineer.say("CLICK ON A MARINE FIRST");
            }
            return;
        };
        self.sound.click();
        let done = match target {
            Target::Marine(i) => {
                match act {
                    Act::Select => self.allies.allies[i].selected = true,
                    Act::LetGo => self.allies.allies[i].selected = false,
                    // The rest is for all the selected ones.
                    Act::Stand => self.allies.command_stance_selected(Stance::Standing),
                    Act::Crouch => self.allies.command_stance_selected(Stance::Crouched),
                    Act::Prone => self.allies.command_stance_selected(Stance::Prone),
                    Act::Stay => self.allies.command_hold_selected(),
                    _ => self.allies.command_follow_selected(),
                }
                Ok(())
            }
            Target::Wounded(i) => {
                let p = self.allies.allies[i].pos - self.allies.allies[i].forward_xz() * 0.8;
                if self.order_rescue_at(p) { Ok(()) } else { Err("NOBODY CAN GET TO THEM") }
            }
            Target::Foe(i) => {
                let none = self.allies.selected_count() == 0;
                if none {
                    self.allies.select_all();
                }
                self.allies.command_focus_selected(i, self.zombies.position(i));
                if none {
                    self.allies.deselect_all();
                }
                Ok(())
            }
            Target::Ground(p) => {
                self.send_to(p, act);
                Ok(())
            }
            Target::Vehicle(v) if act == Act::Board => if self.vehicles.list[v].docked(&self.world) && !self.vehicles.list[v].overturned() && self.vehicles.call(v, &mut self.allies) > 0 { Ok(()) } else { Err("NO ROOM IN IT") },
            Target::Vehicle(v) if act == Act::Right => self.send_righting_team(v),
            Target::Vehicle(v) => self.send_worker(WorkOrder::RepairVehicle(v)),
            Target::Console(_) => self.send_worker(WorkOrder::Console(self.hollow.stage as u8)),
            Target::Stash(id) => self.send_worker(WorkOrder::Take(id, match act {
                Act::TakeAmmo => Take::Ammo,
                Act::TakeWeapon => Take::Weapon,
                _ => Take::Everything,
            })),
            Target::Door(id) => match act {
                Act::Hack => self.door_lock(id).and_then(|_| self.send_worker(WorkOrder::Hack(id))),
                Act::Open | Act::Close => self.send_worker(WorkOrder::Door { id, open: act == Act::Open }),
                Act::Barricade => self.send_worker(WorkOrder::BarricadeOpening(id)),
                _ => self.send_worker(WorkOrder::WeldOpening { id, unweld: act == Act::Unweld }),
            },
        };
        if let Err(why) = done {
            self.engineer.say(why);
        }
        self.look_for_target();
    }

    /// The selected soldiers go to a point exactly, in a posture.
    fn send_to(&mut self, p: Vec3, act: Act) {
        if act == Act::Follow {
            return self.allies.command_follow_selected();
        }
        let stance = match act {
            Act::GoCrouched => Stance::Crouched,
            Act::GoProne => Stance::Prone,
            _ => Stance::Standing,
        };
        if let Some(t) = self.pick_inside() {
            self.order_inside(t, false);
        } else if let Some(t) = self.pick_roof() {
            self.order_roof(t, false);
        } else {
            let g = self.world.resolve_circle(Vec2::new(p.x, p.z), 0.5);
            self.allies.command_move_selected(g);
            // Nobody is sent to the other side of a wall because of their place in the group.
            for a in self.allies.allies.iter_mut().filter(|a| a.selected) {
                if let Some(at) = a.order_pos {
                    let share = [1.0, 0.6, 0.3].into_iter().find(|&k| self.nav.clear(g, g + (at - g) * k)).unwrap_or(0.0);
                    a.order_pos = Some(self.world.resolve_circle(g + (at - g) * share, 0.42));
                }
            }
            self.order_marker = Vec3::new(g.x, terrain_height(g.x, g.y), g.y);
        }
        self.order_marker_timer = 1.0;
        self.order_marker_hostile = false;
        self.allies.command_stance_selected(stance);
        if act == Act::Run {
            self.allies.command_run_selected();
        }
        if let Some(a) = self.allies.allies.iter().find(|a| a.selected) {
            let role = a.role;
            self.allies.squad.say(role, Say::OnMyWay);
        }
    }

    /// Those of `places` that somebody at `from` can walk to.
    fn within_walk(&mut self, from: Vec2, places: &mut Vec<Vec2>) {
        // Over floors and streets nothing is shut.
        if self.world.town.is_none() && self.world.city.is_none() {
            self.nav.keep_reachable(places, from);
        }
    }

    /// Where soldier `i` has to stand for a job.
    fn place_for(&mut self, i: usize, work: WorkOrder) -> Option<Vec3> {
        let from = self.allies.allies[i].pos;
        let mut y = 0.0;
        let mut spots: Vec<Vec2> = Vec::with_capacity(8);
        match work {
            WorkOrder::RepairVehicle(v) | WorkOrder::RightVehicle(v) => return self.vehicles.list.get(v).map(|v| Vec3::new(v.pos.x, 0.0, v.pos.z)),
            WorkOrder::RepairWork(w) => return self.works.list.get(w).map(|w| Vec3::new(w.at.x, 0.0, w.at.y)),
            WorkOrder::Take(id, _) => {
                let s = self.loot.get(id)?;
                let p = Vec2::new(s.pos.x, s.pos.z);
                y = s.pos.y - terrain_height(p.x, p.y);
                spots.push(p);
                // On a table, or against a wall: as close as they get.
                spots.extend((0..8).map(|k| p + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * 1.45));
            }
            WorkOrder::Console(_) => {
                let at = self.hollow.console()?;
                spots.extend([Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].map(|d| Vec2::new(at.x, at.z) + d * AT_CONSOLE));
            }
            WorkOrder::Door { id, .. } | WorkOrder::Hack(id) | WorkOrder::WeldOpening { id, .. } | WorkOrder::BarricadeOpening(id) => {
                let o = self.world.barriers.list.get(id)?;
                // Through an open one they come to the side of the player, not to be left out.
                let by = if o.passable() { self.player.position } else { from };
                let side = if (by - o.flat()).dot(o.normal()) >= 0.0 { o.normal() } else { -o.normal() };
                spots.extend([side, -side].into_iter().flat_map(|s| AT_DOOR.map(|d| o.flat() + s * d)));
                self.within_walk(from, &mut spots);
                return spots.first().map(|p| Vec3::new(p.x, 0.0, p.y));
            }
        }
        self.within_walk(from, &mut spots);
        // A thing is taken from where it lies; at a console, from the closest side.
        let best = if matches!(work, WorkOrder::Take(..)) { spots.first().copied() } else { spots.into_iter().min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from))) };
        best.map(|p| Vec3::new(p.x, y, p.y))
    }

    /// Gives a job to one of the selected soldiers, or of all of them: the closest that can do it.
    pub fn send_worker(&mut self, work: WorkOrder) -> Result<(), &'static str> {
        let any = self.allies.selected_count() == 0;
        let at = match work {
            WorkOrder::Door { id, .. } | WorkOrder::Hack(id) | WorkOrder::WeldOpening { id, .. } | WorkOrder::BarricadeOpening(id) => self.world.barriers.list.get(id).map(|o| o.flat()),
            WorkOrder::Take(id, _) => self.loot.get(id).map(|s| Vec2::new(s.pos.x, s.pos.z)),
            WorkOrder::Console(_) => self.hollow.console().map(|p| Vec2::new(p.x, p.z)),
            WorkOrder::RepairVehicle(v) | WorkOrder::RightVehicle(v) => self.vehicles.list.get(v).map(|v| Vec2::new(v.pos.x, v.pos.z)),
            WorkOrder::RepairWork(w) => self.works.list.get(w).map(|w| w.at),
        }
        .ok_or("NOTHING THERE")?;
        let able = |a: &Ally| {
            let p = &a.kit.inventory.pack;
            match work {
                WorkOrder::WeldOpening { .. } => has_tool(p, ToolKind::Welder),
                WorkOrder::BarricadeOpening(_) => has_tool(p, ToolKind::Hammer) && has_planks(p),
                WorkOrder::RepairVehicle(_) | WorkOrder::RepairWork(_) => has_tool(p, ToolKind::RepairKit) || has_tool(p, ToolKind::Welder),
                _ => true,
            }
        };
        let mut who: Vec<usize> = (0..self.allies.allies.len())
            .filter(|&i| {
                let a = &self.allies.allies[i];
                // Somebody busy is only taken off their job when they were chosen.
                a.ready() && (a.selected || any && a.work.is_none()) && able(a)
            })
            .collect();
        if who.is_empty() {
            return Err(match work {
                WorkOrder::WeldOpening { .. } => "THEY HAVE NO WELDER",
                WorkOrder::BarricadeOpening(_) => "THEY NEED A HAMMER AND PLANKS",
                WorkOrder::RepairVehicle(_) | WorkOrder::RepairWork(_) => "THEY HAVE NO REPAIR KIT OR WELDER",
                _ => "NOBODY IS FREE TO DO IT",
            });
        }
        who.sort_by(|&a, &b| self.allies.allies[a].pos.distance_squared(at).total_cmp(&self.allies.allies[b].pos.distance_squared(at)));
        for i in who {
            if let Some(spot) = self.place_for(i, work) {
                let a = &mut self.allies.allies[i];
                a.put_to_work(work, spot);
                let role = a.role;
                self.allies.squad.say(role, Say::OnMyWay);
                return Ok(());
            }
        }
        Err("THERE IS NO WAY THERE")
    }

    /// Sends enough free or selected soldiers to heave an overturned vehicle back onto its wheels.
    pub fn send_righting_team(&mut self, v: usize) -> Result<(), &'static str> {
        let Some(car) = self.vehicles.list.get(v).filter(|c| c.on_side_or_roof() && !c.on_fire()) else {
            return Err("NOTHING TO RIGHT");
        };
        let Some(need) = car.right_need() else {
            return Err("TOO HEAVY — USE ANOTHER VEHICLE");
        };
        let at = car.xz();
        let any = self.allies.selected_count() == 0;
        let mut who: Vec<usize> = (0..self.allies.allies.len())
            .filter(|&i| {
                let a = &self.allies.allies[i];
                a.ready() && (a.selected || any && a.work.is_none())
            })
            .collect();
        if who.is_empty() {
            return Err("NOBODY IS FREE TO DO IT");
        }
        who.sort_by(|&a, &b| self.allies.allies[a].pos.distance_squared(at).total_cmp(&self.allies.allies[b].pos.distance_squared(at)));
        let mut sent = 0;
        for i in who.into_iter().take(need) {
            let a = &mut self.allies.allies[i];
            a.put_to_work(WorkOrder::RightVehicle(v), Vec3::new(at.x, 0.0, at.y));
            if sent == 0 {
                let role = a.role;
                self.allies.squad.say(role, Say::OnMyWay);
            }
            sent += 1;
        }
        if sent > 0 { Ok(()) } else { Err("NOBODY IS FREE TO DO IT") }
    }

    /// Ring on the ground where the click would send them.
    pub(super) fn render_pointing(&self, r: &mut Renderer) {
        let (true, Some(Target::Ground(p)), true) = (self.pointing.on, self.pointing.target, self.pointing.acts.n > 0) else { return };
        let k = 0.42 + 0.05 * (self.elapsed * 5.0).sin();
        r.submit(MeshId::Cylinder, InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::new(k, 0.02, k), Quat::IDENTITY, p + Vec3::Y * 0.04), [0.25, 1.2, 0.45, 1.6]), p, 1.0);
    }

    pub(super) fn render_pointing_hud(&self, r: &mut Renderer) {
        if self.menu.open || self.shop.open || self.bag.open || self.cinematic_active() || self.camera.is_command() && !self.pointing.on {
            return;
        }
        // What each one is doing, over their head
        for a in self.allies.allies.iter().filter(|a| a.is_up()) {
            let Some(work) = a.work else { continue };
            let Some(p) = self.camera.world_to_screen01(a.feet() + Vec3::Y * (2.15 - 0.5 * a.crouch)).filter(|p| p.cmpge(Vec2::ZERO).all() && p.cmple(Vec2::ONE).all()) else { continue };
            draw_text_centered(r, work.label(), p.x, p.y - 0.020, 0.0052, 0.0135, [0.70, 1.0, 0.78, 0.92]);
            let done = match work {
                WorkOrder::Console(_) => self.hollow.progress(),
                _ => a.work_done,
            };
            if done > 0.0 {
                crate::game::ui::bar(r, [p.x - 0.03, p.y - 0.002, 0.06, 0.006], done, crate::game::ui::AMBER);
            }
        }
        if !self.pointing.on {
            return;
        }
        let green = [0.45, 1.0, 0.58, 0.96];
        let mut text = StackText::<96>::new();
        let n = self.allies.selected_count();
        let _ = write!(text, "SQUAD ORDERS - {n} SELECTED");
        crate::game::ui::plate(r, [0.36, 0.116, 0.28, 0.054], 1.0);
        draw_text_centered(r, text.as_str(), 0.5, 0.124, 0.0074, 0.019, green);
        draw_text_centered(r, "CLICK: ORDER   WHEEL: CHOOSE   F1: ALL   J: LEAVE", 0.5, 0.149, 0.0050, 0.013, [0.74, 0.86, 0.76, 0.9]);
        // Marks over the selected ones
        let aspect = (self.screen_w / self.screen_h).max(0.5);
        for a in self.allies.allies.iter().filter(|a| a.selected) {
            if let Some(p) = self.camera.world_to_screen01(a.feet() + Vec3::Y * (2.02 - 0.5 * a.crouch - 1.4 * a.prone)) {
                r.submit_hud_rect(p.x - 0.004, p.y - 0.004 * aspect, 0.008, 0.008 * aspect, green);
            }
        }
        let Some(target) = self.pointing.target else { return };
        let mut name = StackText::<96>::new();
        let _ = match target {
            Target::Marine(i) | Target::Wounded(i) => match self.allies.allies.get(i) {
                Some(a) => write!(name, "{}", ally_name(a)),
                None => return,
            },
            Target::Foe(_) => write!(name, "HOSTILE"),
            Target::Console(_) => write!(name, "CONSOLE"),
            Target::Stash(id) => match self.loot.get(id).map(|s| (s.name, s.pack.items())) {
                Some((name_of, [first, rest @ ..])) if !rest.is_empty() => write!(name, "{name_of}: {} AND {} MORE", first.kind.name(), rest.len()),
                Some((name_of, [first, ..])) => write!(name, "{name_of}: {}", first.kind.name()),
                _ => return,
            },
            Target::Door(k) => match self.world.barriers.list.get(k) {
                Some(o) => write!(name, "{} - {}", if o.kind == OpeningKind::Window { "WINDOW" } else { "DOOR" }, o.state.label()),
                None => return,
            },
            Target::Vehicle(v) => match self.vehicles.list.get(v) {
                Some(v) => write!(name, "{}", v.spec().name),
                None => return,
            },
            Target::Ground(_) if n == 0 => write!(name, "CLICK ON A MARINE TO SELECT THEM"),
            Target::Ground(_) => Ok(()),
        };
        let at = if self.camera.is_fps() { Vec2::splat(0.5) } else { self.input.mouse_pos / Vec2::new(self.screen_w, self.screen_h) };
        let (x, mut y) = ((at.x + 0.030).min(0.76), (at.y + 0.022).min(0.78));
        let rows = self.pointing.acts.n + !name.as_str().is_empty() as usize;
        if rows > 0 {
            crate::game::ui::plate(r, [x - 0.008, y - 0.008, 0.235, rows as f32 * 0.026 + 0.012], 1.0);
        }
        if !name.as_str().is_empty() {
            draw_text(r, name.as_str(), x, y, 0.0060, 0.0160, [0.92, 0.94, 0.84, 0.96]);
            y += 0.026;
        }
        for (k, act) in self.pointing.acts.list.iter().flatten().enumerate() {
            let on = k == self.pointing.pick;
            if on {
                r.submit_hud_rect(x - 0.005, y - 0.004, 0.003, 0.024, green);
            }
            draw_text(r, act.label(), x + 0.004, y, 0.0068, 0.0175, if on { green } else { [0.72, 0.80, 0.74, 0.88] });
            y += 0.026;
        }
    }

    /// Console: `point on|off|next|click|info`.
    pub fn point_command(&mut self, what: &str) {
        match what {
            "on" if self.can_point() => self.pointing = Pointing { on: true, ..Pointing::default() },
            "off" => self.stop_pointing(),
            "next" => {
                self.look_for_target();
                self.pointing.pick = (self.pointing.pick + 1) % self.pointing.acts.n.max(1);
            }
            "click" => {
                self.look_for_target();
                self.point_order();
            }
            _ => self.look_for_target(),
        }
        println!("[console] me={:?}", self.player.position);
        println!("[console] point on={} target={:?} act={:?} selected={} note={}", self.pointing.on, self.pointing.target, self.pointing.act().map(Act::label), self.allies.selected_count(), self.engineer.note.as_str());
        for (i, a) in self.allies.allies.iter().enumerate() {
            println!("[console]   {i} {} at=({:.1} {:.1}) {:?} work={:?} to={:?} {:?} {:?} go={:?} done={:.2} weapon={:?}", ally_name(a), a.pos.x, a.pos.y, a.stance, a.work, a.work_at, a.order_pos, a.brain.goal, a.brain.go, a.work_done, a.weapon);
        }
    }
}

#[cfg(test)]
mod tests;
