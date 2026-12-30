//! The layer of the agent on the map that is being edited: patches that are one step of the undo list,
//! its files, and what the author lets it change.
//!
//! The author always wins: whatever is moved, turned or changed by hand is `locked`, and what the
//! author deletes leaves the layer. Both are found by comparing the map with the layer, so undoing the
//! change of the author undoes that too.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use glam::Vec2;
use serde_json::json;

use super::file::{self, Source};
use super::{palette, Change, Editor, Pick, Step};
use crate::game::custom::{kind_named, Made, Mark, Plan, What, MOST_MARKS};
use crate::game::mapfile::brush::{self, Site};
use crate::game::mapfile::ground::Cells;
use crate::game::mapfile::schema::{Entity, File, Patch, Type, VERSION};
use crate::game::mapfile::validate::{self, Limits, MOST};
use crate::game::mapfile::{Hold, Item, Layer, Over};
use crate::game::world::{StaticProp, World};

/// What a patch did.
#[derive(Debug, Default, PartialEq, serde::Serialize)]
pub struct Report {
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
    /// It was applied, but somebody should look at it.
    pub warnings: Vec<String>,
}

/// State of a file the last time it was read or written here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stamp(SystemTime, u64);

fn stamp(path: &Path) -> Option<Stamp> {
    let data = std::fs::metadata(path).ok()?;
    Some(Stamp(data.modified().ok()?, data.len()))
}

/// Seconds between two looks at the file of the agent.
const LOOK: f32 = 0.5;

fn build_prop(e: &Entity) -> Option<(StaticProp, Source)> {
    let kit = palette::kit(e.prefab.as_deref()?)?;
    let [x, y, z] = e.pos?;
    let mut prop = kit.build(Vec2::new(x, z));
    prop.turn(e.yaw_deg.unwrap_or(0.0).to_radians());
    if !prop.resize(e.scale.unwrap_or(1.0)) {
        return None;
    }
    let at = prop.transform.position;
    prop.shift(at + glam::Vec3::Y * y);
    Some((prop, Source::Kit(kit)))
}

fn build_mark(e: &Entity, id: u32) -> Option<Mark> {
    let [x, _, z] = e.pos?;
    let mut m = Mark::new(kind_named(e.unit.as_deref()?)?, Vec2::new(x, z), e.yaw_deg.unwrap_or(0.0).to_radians());
    m.id = id;
    m.gear.health = e.hp.unwrap_or(100);
    m.gear.gun = e.weapon.as_ref().and_then(|w| validate::weapons().find(|(_, name)| name == w)).map_or(0, |w| w.0);
    (m.gear.mags, m.gear.grenades, m.gear.medkits) = (e.mags.unwrap_or(0), e.grenades.unwrap_or(0), e.medkits.unwrap_or(0));
    Some(m)
}

/// Angle as it is written: two decimals, from -180 to 180.
fn degrees(yaw: f32) -> Option<f32> {
    let d = (yaw.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
    Some((d * 100.0).round() / 100.0).filter(|d| *d != 0.0)
}

fn copy_mark(e: &mut Entity, m: &Mark) {
    (e.unit, e.pos, e.yaw_deg) = (Some(m.kind.name.into()), Some([m.pos.x, 0.0, m.pos.y]), degrees(m.yaw));
    let some = |n: u8| (n > 0).then_some(n);
    (e.mags, e.grenades, e.medkits) = (some(m.gear.mags), some(m.gear.grenades), some(m.gear.medkits));
    e.hp = (m.gear.health != 100).then_some(m.gear.health);
    e.weapon = m.gear.weapon().map(validate::weapon_code);
}

fn copy_prop(e: &mut Entity, p: &StaticProp, kit: &crate::game::world::Kit) {
    let (at, size) = (p.xz(), p.transform.scale.max_element() / kit.scale.max_element());
    let flat = kit.build(at);
    // A model with its pivot in the middle rises with its size: that is not its height over the ground.
    let mut sized = flat;
    sized.resize(size);
    let y = p.transform.position.y - sized.transform.position.y;
    e.prefab = Some(kit.name.into());
    e.pos = Some([at.x, if y.abs() < 1e-3 { 0.0 } else { y }, at.y]);
    e.yaw_deg = degrees(p.yaw());
    e.scale = ((size - 1.0).abs() > 1e-4).then_some(size);
}

fn same_turn(a: f32, b: f32) -> bool {
    (a - b).sin().abs() < 1e-3 && (a - b).cos() > 0.0
}

/// The entry as the map has it now: `locked` if the author changed it, `None` if the author deleted it.
fn now(item: &Item, world: &World) -> Option<Entity> {
    let mut e = item.entity.clone();
    match &item.hold {
        Hold::Prop(i) => {
            let p = world.props.get(*i).filter(|p| !p.is_removed())?;
            let (was, _) = build_prop(&e)?;
            let (a, b) = (p.transform.scale.max_element(), was.transform.scale.max_element());
            if p.xz().distance(was.xz()) > 1e-3 || (a - b).abs() > 1e-3 * b || !same_turn(p.yaw(), was.yaw()) {
                copy_prop(&mut e, p, palette::kit(item.entity.prefab.as_deref()?)?);
                e.locked = true;
            }
        }
        Hold::Mark(id) => {
            let m = world.made.as_ref()?.plan.marks.iter().find(|m| m.id == *id)?;
            let was = build_mark(&e, *id)?;
            if m.pos.distance(was.pos) > 1e-3 || !same_turn(m.yaw, was.yaw) || m.gear != was.gear {
                copy_mark(&mut e, m);
                e.locked = true;
            }
        }
        Hold::Ground(_) | Hold::Sky(_) => {}
    }
    Some(e)
}

/// Takes the settings of the layer back, from the last one to the first. A setting that the author changed later stays, and leaves the layer.
fn unwind_sky(plan: &mut Plan, items: &mut [Item]) {
    for item in items.iter_mut().rev() {
        let Hold::Sky(set) = &mut item.hold else { continue };
        set.retain(|o| plan.setting(&o.name).as_ref() == Some(&o.over));
        for o in set.iter().rev() {
            plan.put_named(&o.name, &o.under);
        }
    }
}

fn wind_sky(plan: &mut Plan, items: &mut [Item]) {
    for item in items {
        let Hold::Sky(set) = &mut item.hold else { continue };
        for o in set.iter_mut() {
            o.under = plan.setting(&o.name).unwrap_or_default();
            plan.put_named(&o.name, &o.over);
            // Dials move by steps: this is the value that it really has.
            o.over = plan.setting(&o.name).unwrap_or_default();
        }
    }
}

fn unwind_ground(land: &mut crate::game::models::custom::Land, items: &mut [Item]) {
    for item in items.iter_mut().rev() {
        if let Hold::Ground(cells) = &mut item.hold {
            Arc::make_mut(cells).unwind(land);
        }
    }
}

/// The map of the author, without anything of the layer.
pub(super) fn without_agent(made: &Made, layer: &Layer) -> Made {
    let mut made = made.clone();
    let mut items = layer.items.clone();
    unwind_sky(&mut made.plan, &mut items);
    made.plan.marks.retain(|m| !layer.owns_mark(m.id));
    // The heights that the game reads are those of the whole map: they are published again.
    unwind_ground(&mut made.land, &mut items);
    let boxes: Vec<_> = made.plan.marks.iter().filter_map(Mark::plot).map(|p| (p.lo, p.hi)).collect();
    made.land.set_pads(boxes.into_iter());
    made
}

pub fn layer_path(dir: &Path, world: &World) -> PathBuf {
    file::place(dir, world).with_extension("").join("agent_layer.json")
}

fn cells_path(layer: &Path) -> PathBuf {
    layer.with_file_name("agent_ground.txt")
}

/// Answer to whoever changed the file by hand.
fn report_path(layer: &Path) -> PathBuf {
    layer.with_file_name("agent_report.json")
}

impl Editor {
    /// The layer as the map has it now.
    pub fn agent_entities(&self, world: &World) -> Vec<Entity> {
        self.layer.items.iter().filter_map(|t| now(t, world)).collect()
    }

    fn limits(world: &World) -> Limits {
        Limits { half: world.arena_half_size, made: world.made.is_some() }
    }

    /// Whether the author is in the middle of something that a patch would cut short.
    pub fn is_busy(&self) -> bool {
        self.grab.is_some() || self.stroke.is_some() || self.boxed.is_some() || self.sliding.is_some() || self.typing.is_some()
    }

    /// Everything that is wrong with `patch`, and the entries that it would leave.
    fn plan_patch(&self, world: &World, patch: Patch) -> Result<(Vec<Entity>, Vec<String>), Vec<String>> {
        let mut wrong = Vec::new();
        let there = self.agent_entities(world);
        let mut gone = Vec::new();
        for id in &patch.remove {
            let named: Vec<&Entity> = there.iter().filter(|e| e.named(id)).collect();
            if named.is_empty() {
                wrong.push(format!("{id}: there is nothing of yours with that id. What the author placed cannot be removed"));
            }
            gone.extend(named);
        }
        // A new version of a squad, a wood or a line takes the place of all of the old one.
        let squads: Vec<&str> = patch.upsert.iter().filter(|e| matches!(e.what, Type::Squad | Type::Scatter | Type::Line)).map(|e| e.id.as_str()).collect();
        gone.extend(there.iter().filter(|e| e.group.as_deref().is_some_and(|g| squads.contains(&g))));
        let ids: Vec<String> = patch.upsert.iter().map(|e| e.id.clone()).collect();
        for (k, id) in ids.iter().enumerate().filter(|(k, id)| ids[..*k].contains(id)) {
            wrong.push(format!("{id}: it comes twice (entry {})", k + 1));
        }
        let upsert = validate::split(patch.upsert, &mut wrong);
        let upsert = {
            // What goes away with this patch leaves its place free.
            let leaves = |i: usize| self.layer.items.iter().any(|t| matches!(t.hold, Hold::Prop(k) if k == i) && (gone.iter().any(|g| g.id == t.entity.id) || ids.contains(&t.entity.id)));
            let mut taken = Vec::new();
            if upsert.iter().any(|e| e.what == Type::Scatter) {
                let going: Vec<bool> = (0..world.props.len()).map(leaves).collect();
                taken.extend(world.props.iter().zip(going).filter(|(p, going)| !p.is_removed() && !going).map(|(p, _)| (p.xz(), p.collider.map_or(0.6, |c| (c.max - c.min).x.max((c.max - c.min).z) * 0.5))));
                taken.extend(world.made.iter().flat_map(|m| &m.plan.marks).map(|m| (m.pos, m.kind.reach())));
            }
            let site = Site { land: world.made.as_ref().map(|m| &m.land), half: world.arena_half_size, taken };
            brush::split(upsert, &site, &mut wrong)
        };
        let limits = Self::limits(world);
        upsert.iter().for_each(|e| validate::check(e, &limits, &mut wrong));
        for e in there.iter().filter(|e| e.locked && (gone.iter().any(|g| g.id == e.id) || upsert.iter().any(|u| u.id == e.id))) {
            wrong.push(format!("{}: the author changed it by hand, so it is theirs. They can press AI MAY CHANGE IT in the editor", e.id));
        }
        let gone: Vec<String> = gone.iter().map(|e| e.id.clone()).filter(|id| !upsert.iter().any(|u| u.id == *id)).collect();
        let starts = |e: &Entity| e.unit.as_deref() == Some("start");
        let others = world.made.iter().flat_map(|m| &m.plan.marks).filter(|m| !self.layer.owns_mark(m.id));
        if upsert.iter().any(starts) {
            let mine = there.iter().filter(|e| starts(e) && !gone.contains(&e.id) && !upsert.iter().any(|u| u.id == e.id)).count();
            if others.clone().any(|m| m.kind.what == What::Start) || mine + upsert.iter().filter(|e| starts(e)).count() > 1 {
                wrong.push("start: there is already a place where the player starts, and only one can exist".into());
            }
        }
        let left = |f: fn(&Entity) -> bool| there.iter().filter(|e| f(e) && !gone.contains(&e.id) && !upsert.iter().any(|u| u.id == e.id)).count() + upsert.iter().filter(|e| f(e)).count();
        if left(|_| true) > MOST {
            wrong.push(format!("the layer takes {MOST} entries"));
        }
        if others.count() + left(|e| e.what == Type::Unit) > MOST_MARKS {
            wrong.push(format!("the map takes {MOST_MARKS} units, lights and effects, with those of the author"));
        }
        if wrong.is_empty() { Ok((upsert, gone)) } else { Err(wrong) }
    }

    /// Says what is wrong with `patch` without applying it.
    pub fn check_patch(&self, world: &World, patch: Patch) -> Result<(), Vec<String>> {
        self.plan_patch(world, patch).map(|_| ())
    }

    /// Applies `patch` as one step of the undo list. If anything is wrong, nothing changes.
    pub fn patch(&mut self, world: &mut World, patch: Patch) -> Result<Report, Vec<String>> {
        self.commit(world);
        let (upsert, gone) = self.plan_patch(world, patch)?;
        let report = self.put(world, upsert, &gone, "");
        if report.added + report.changed + report.removed > 0 {
            self.say(format!("AI: {} NEW, {} CHANGED, {} REMOVED   CTRL+Z", report.added, report.changed, report.removed));
        }
        Ok(report)
    }

    /// Puts entries that were already checked. `baked`: what `Cells::write` left the last time.
    fn put(&mut self, world: &mut World, upsert: Vec<Entity>, gone: &[String], baked: &str) -> Report {
        let before = self.layer.clone();
        let mut report = Report::default();
        let mut step = Step::default();
        // What the author deleted is no longer of the layer. What the author changed is as it is now.
        let mut items: Vec<Item> = before.items.iter().filter_map(|t| Some(Item { entity: now(t, world)?, hold: t.hold.clone() })).collect();
        let upsert: Vec<Entity> = upsert.into_iter().filter(|e| !items.iter().any(|t| t.entity == *e)).collect();
        let leaves = |e: &Entity| gone.contains(&e.id);
        let renewed = |e: &Entity| upsert.iter().any(|u| u.id == e.id);
        report.removed = items.iter().filter(|t| leaves(&t.entity)).count();
        report.changed = items.iter().filter(|t| renewed(&t.entity)).count();
        report.added = upsert.len() - report.changed;
        if report == Report::default() {
            return report;
        }

        // As they are now, before the ground moves them.
        let old_props: Vec<(usize, StaticProp)> = items.iter().filter(|t| leaves(&t.entity) || renewed(&t.entity))
            .filter_map(|t| if let Hold::Prop(i) = t.hold { Some((i, world.props[i].clone())) } else { None }).collect();
        let old_plan = world.made.as_ref().map(|m| m.plan.clone());
        let mut plan = old_plan.clone().unwrap_or_default();
        unwind_sky(&mut plan, &mut items);
        let digs = |e: &Entity| e.what == Type::TerrainOp;
        let old_land = world.made.as_ref().filter(|_| upsert.iter().any(digs) || items.iter().any(|t| digs(&t.entity) && leaves(&t.entity))).map(|m| m.land.cut(m.land.whole()));
        if old_land.is_some() {
            world.reshape(&mut self.lifts, None, |land| unwind_ground(land, &mut items));
        }

        // Objects and units that go away. Their place among the props stays, empty.
        let mut free: Vec<(String, usize)> = Vec::new();
        for t in items.iter().filter(|t| leaves(&t.entity) || renewed(&t.entity)) {
            match t.hold {
                Hold::Prop(i) => {
                    let was = old_props.iter().find(|p| p.0 == i).map(|p| p.1.clone());
                    world.props[i].remove();
                    step.props.push(Change { index: i, before: was, after: world.props[i].clone(), source: None });
                    if renewed(&t.entity) {
                        free.push((t.entity.id.clone(), i));
                    }
                }
                Hold::Mark(id) => plan.marks.retain(|m| m.id != id),
                _ => {}
            }
        }
        items.retain(|t| !leaves(&t.entity));

        // Each entry takes the place of its old version, because zones are applied in order.
        let holds: Vec<Hold> = upsert.iter().map(|e| match e.what {
            Type::Prop => Hold::Prop(usize::MAX),
            Type::TerrainOp => Hold::Ground(Arc::new(Cells::EMPTY)),
            Type::Environment => Hold::Sky(e.set.iter().flatten().filter_map(|(k, v)| Some(Over { name: k.clone(), under: String::new(), over: validate::setting(k, v).ok()? })).collect()),
            _ => Hold::Mark(0),
        }).collect();
        let mut fresh = Vec::with_capacity(upsert.len());
        for (entity, hold) in upsert.into_iter().zip(holds) {
            let k = items.iter().position(|t| t.entity.id == entity.id).unwrap_or(items.len());
            let item = Item { entity, hold };
            if k == items.len() { items.push(item) } else { items[k] = item }
            fresh.push(k);
        }

        if old_land.is_some() {
            world.reshape(&mut self.lifts, None, |land| {
                for (k, t) in items.iter_mut().enumerate() {
                    let Hold::Ground(cells) = &mut t.hold else { continue };
                    if fresh.contains(&k) {
                        let made = Cells::read(&t.entity, baked, land).or_else(|| Cells::bake(&t.entity, land));
                        match made {
                            Some(c) => *cells = Arc::new(c),
                            None => continue,
                        }
                    }
                    Arc::make_mut(cells).wind(land);
                }
            });
            if let Some((was, made)) = old_land.zip(world.made.as_ref()) {
                step.land = Some((was, made.land.cut(made.land.whole())));
            }
            self.replant = true;
        }

        // On the ground as it is now.
        let mut added = Vec::new();
        for &k in &fresh {
            let e = &items[k].entity;
            match e.what {
                Type::Prop => {
                    let Some((prop, source)) = build_prop(e) else { continue };
                    // The same model stays in its place; another one goes to the end.
                    let old = free.iter().find(|(id, _)| *id == e.id).map(|f| f.1);
                    let old = old.filter(|&i| i.checked_sub(world.generated).and_then(|s| self.sources.get(s)).is_some_and(|s| matches!((s, &source), (Source::Kit(a), Source::Kit(b)) if a.name == b.name)));
                    if let Some(i) = old {
                        world.props[i] = prop.clone();
                        if let Some(c) = step.props.iter_mut().find(|c| c.index == i) {
                            c.after = prop;
                        }
                        items[k].hold = Hold::Prop(i);
                    } else {
                        let index = world.props.len();
                        world.props.push(prop.clone());
                        self.sources.push(source);
                        added.push(Change { index, before: None, after: prop, source: Some(source) });
                        items[k].hold = Hold::Prop(index);
                    }
                }
                Type::Unit => {
                    self.last_id += 1;
                    let Some(mark) = build_mark(e, self.last_id) else { continue };
                    if world.made.is_some() && !crate::game::models::custom::standable(mark.pos) && !matches!(mark.kind.name, "boat" | "whirlpool" | "squid") {
                        report.warnings.push(format!("{}: it stands in deep water or on a cliff; the game will put it on the closest ground", e.id));
                    }
                    if let Some(p) = mark.plot() {
                        if let Some(o) = plan.marks.iter().find(|m| m.plot().is_some_and(|o| o.overlaps(&p))) {
                            report.warnings.push(format!("{}: it stands over another building, the {} at {:.0}, {:.0}", e.id, o.kind.name, o.pos.x, o.pos.y));
                        }
                        if p.lo.min(-p.hi).min_element() < -world.arena_half_size {
                            report.warnings.push(format!("{}: part of it is past the edge of the map", e.id));
                        }
                    }
                    plan.marks.push(mark);
                    items[k].hold = Hold::Mark(self.last_id);
                }
                _ => {}
            }
        }
        step.props.extend(added);
        wind_sky(&mut plan, &mut items);
        if let Some(old) = old_plan.filter(|p| *p != plan) {
            self.replant |= old.marks != plan.marks;
            self.set_plan(world, plan.clone());
            Self::level_with(&mut step, world);
            step.plan = Some(Box::new((old, plan)));
        }
        let after = Arc::new(Layer { items });
        self.layer = after.clone();
        step.agent = Some((before, after));
        // Units changed their places in the list.
        self.picks.clear();
        self.push(step);
        report
    }

    /// Undoes the last step if it was a patch. `false`: the author did something after it.
    pub fn undo_patch(&mut self, world: &mut World) -> bool {
        self.commit(world);
        let last = self.done.last().is_some_and(|s| s.agent.is_some());
        if last {
            self.undo(world);
        }
        last
    }

    /// Whether what is selected can be left to the agent, and whether it all is already.
    pub(super) fn agent_may(&self, world: &World) -> (bool, bool) {
        let kit = |i: usize| i.checked_sub(world.generated).and_then(|k| self.sources.get(k)).is_some_and(|s| matches!(s, Source::Kit(_)));
        let can = self.picks.iter().all(|p| match p {
            Pick::Prop(i) => kit(*i),
            Pick::Mark(_) => true,
        });
        let free = |p: &Pick| self.item_of(world, *p).and_then(|t| now(t, world)).is_some_and(|e| !e.locked);
        (can, can && self.picks.iter().all(free))
    }

    fn item_of(&self, world: &World, pick: Pick) -> Option<&Item> {
        let id = if let Pick::Mark(k) = pick { world.made.as_ref()?.plan.marks.get(k)?.id } else { 0 };
        self.layer.items.iter().find(|t| match (&t.hold, pick) {
            (Hold::Prop(i), Pick::Prop(k)) => *i == k,
            (Hold::Mark(i), Pick::Mark(_)) => *i == id && id != 0,
            _ => false,
        })
    }

    /// Lets the agent change what is selected, or takes it back.
    pub fn allow_agent(&mut self, world: &mut World, allow: bool) {
        self.commit(world);
        if !self.agent_may(world).0 || self.picks.is_empty() {
            return;
        }
        let (before, picks) = (self.layer.clone(), self.picks.clone());
        let old = world.made.as_ref().map(|m| m.plan.clone());
        let mut layer = Layer::clone(&before);
        for pick in picks {
            if let Some(item) = self.item_of(world, pick) {
                let (Some(mut entity), hold) = (now(item, world), item.hold.clone()) else { continue };
                entity.locked = !allow;
                if let Some(t) = layer.items.iter_mut().find(|t| t.entity.id == entity.id) {
                    *t = Item { entity, hold };
                }
                continue;
            }
            if !allow {
                continue;
            }
            let id = |name: &str| (1..).map(|n| format!("my_{name}_{n}")).find(|id| !layer.items.iter().any(|t| t.entity.named(id))).unwrap_or_default();
            let (entity, hold) = match pick {
                Pick::Prop(i) => {
                    let Source::Kit(kit) = self.sources[i - world.generated] else { continue };
                    let mut e = Entity::new(id(kit.name), Type::Prop);
                    copy_prop(&mut e, &world.props[i], kit);
                    (e, Hold::Prop(i))
                }
                Pick::Mark(k) => {
                    let Some(m) = world.made.as_mut().and_then(|m| m.plan.marks.get_mut(k)) else { continue };
                    self.last_id += 1;
                    m.id = self.last_id;
                    let mut e = Entity::new(id(m.kind.name), Type::Unit);
                    copy_mark(&mut e, m);
                    (e, Hold::Mark(self.last_id))
                }
            };
            layer.items.push(Item { entity, hold });
        }
        let after = Arc::new(layer);
        self.layer = after.clone();
        let plan = old.zip(world.made.as_ref()).filter(|(old, m)| *old != m.plan).map(|(old, m)| Box::new((old, m.plan.clone())));
        self.push(Step { agent: Some((before, after)), plan, ..Step::default() });
    }

    /// What is selected, for an agent that is told "this".
    pub fn describe_selection(&self, world: &World) -> Vec<serde_json::Value> {
        let one = |p: &Pick| {
            let item = self.item_of(world, *p);
            let mut e = item.and_then(|t| now(t, world));
            let allowed = e.as_ref().is_some_and(|e| !e.locked);
            if e.is_none() {
                let mut new = Entity::new(self.own_id(world, *p).unwrap_or_default(), if matches!(p, Pick::Prop(_)) { Type::Prop } else { Type::Unit });
                match *p {
                    Pick::Prop(i) => match i.checked_sub(world.generated).and_then(|k| self.sources.get(k)) {
                        Some(Source::Kit(kit)) => copy_prop(&mut new, &world.props[i], kit),
                        _ => {
                            let at = world.props[i].transform.position;
                            new.pos = Some(at.to_array());
                            new.note = Some(format!("{:?}, of the original map", world.props[i].mesh));
                        }
                    },
                    Pick::Mark(k) => copy_mark(&mut new, world.made.as_ref()?.plan.marks.get(k)?),
                }
                e = Some(new);
            }
            Some(json!({ "entity": e, "you_may_change_it": allowed }))
        };
        self.picks.iter().filter_map(one).collect()
    }

    /// Reads the layer of a map that was just opened.
    pub(super) fn open_layer(&mut self, world: &mut World) {
        self.layer = Arc::default();
        (self.agent_stamp, self.agent_bad, self.look_time) = (None, false, 0.0);
        let Some(path) = self.dir.as_ref().map(|d| layer_path(d, world)) else { return };
        self.agent_stamp = stamp(&path);
        let Ok(text) = std::fs::read_to_string(&path) else { return };
        let read = parse(&text);
        let mut wrong = Vec::new();
        match read {
            Err(why) => wrong.push(why),
            Ok(file) => {
                let mut entities = validate::split(file.entities, &mut wrong);
                let limits = Self::limits(world);
                let mut seen: Vec<String> = Vec::new();
                // One bad entry does not take the others with it.
                entities.retain(|e| {
                    let n = wrong.len();
                    validate::check(e, &limits, &mut wrong);
                    if seen.contains(&e.id) {
                        wrong.push(format!("{}: it comes twice", e.id));
                    }
                    seen.push(e.id.clone());
                    wrong.len() == n
                });
                entities.truncate(MOST);
                let room = MOST_MARKS - world.made.as_ref().map_or(0, |m| m.plan.marks.len()).min(MOST_MARKS);
                let mut units = 0;
                entities.retain(|e| {
                    units += (e.what == Type::Unit) as usize;
                    e.what != Type::Unit || units <= room
                });
                let baked = std::fs::read_to_string(cells_path(&path)).unwrap_or_default();
                let report = self.put(world, entities, &[], &baked);
                world.index_colliders();
                println!("layer of the agent from {}: {} entries", path.display(), report.added);
            }
        }
        // It is how the map begins, not something to undo.
        self.done.clear();
        (self.dirty, self.warned) = (false, false);
        if !wrong.is_empty() {
            self.agent_bad = true;
            self.say(format!("LAYER OF THE AI: {} THINGS COULD NOT BE READ", wrong.len()));
            wrong.iter().for_each(|w| println!("layer of the agent: {w}"));
        }
    }

    /// Writes the layer next to the map. Without one, and without a file to replace, nothing is written.
    pub(super) fn save_layer(&mut self, world: &World) -> std::io::Result<()> {
        let Some(path) = self.dir.as_ref().map(|d| layer_path(d, world)) else { return Ok(()) };
        let entities = self.agent_entities(world);
        if entities.is_empty() && !path.exists() {
            return Ok(());
        }
        let mut ground = String::new();
        for t in &self.layer.items {
            if let Hold::Ground(c) = &t.hold {
                c.write(&t.entity, &mut ground);
            }
        }
        file::store(&cells_path(&path), &ground, false)?;
        let mut text = serde_json::to_string_pretty(&File { version: VERSION, entities })?;
        text.push('\n');
        file::store(&path, &text, self.agent_bad)?;
        (self.agent_stamp, self.agent_bad) = (stamp(&path), false);
        Ok(())
    }

    /// Looks now and then at whether somebody changed the file of the layer, and puts what is new on the map.
    pub(super) fn watch_layer(&mut self, world: &mut World, dt: f32) {
        self.look_time -= dt;
        if self.look_time <= 0.0 && !self.is_busy() {
            self.look_time = LOOK;
            self.reload_layer(world);
        }
    }

    /// Returns whether there was something new to read.
    pub(super) fn reload_layer(&mut self, world: &mut World) -> bool {
        let Some(path) = self.dir.as_ref().map(|d| layer_path(d, world)) else { return false };
        let new = stamp(&path);
        if new.is_none() || new == self.agent_stamp {
            return false;
        }
        // Somebody may be writing it: it is tried again at the next look.
        let Ok(text) = std::fs::read_to_string(&path) else { return false };
        self.agent_stamp = new;
        let result = parse(&text).map_err(|e| vec![e]).and_then(|f| self.replace_layer(world, f.entities));
        let answer = match &result {
            Ok(r) => json!({ "ok": true, "result": r }),
            Err(wrong) => {
                self.say(format!("AI: THE FILE HAS {} ERRORS AND NOTHING CHANGED", wrong.len()));
                wrong.iter().for_each(|w| println!("layer of the agent: {w}"));
                json!({ "ok": false, "errors": wrong })
            }
        };
        self.agent_bad = result.is_err();
        let _ = file::store(&report_path(&path), &format!("{answer:#}\n"), false);
        true
    }

    /// Makes the layer equal to `entities`, except for what the author changed by hand.
    fn replace_layer(&mut self, world: &mut World, entities: Vec<Entity>) -> Result<Report, Vec<String>> {
        let there = self.agent_entities(world);
        let kept: Vec<&Entity> = there.iter().filter(|e| e.locked).collect();
        let mut wrong = Vec::new();
        // The models of a wood that is on the map already stay as they are.
        let made: Vec<String> = there.iter().filter_map(|e| e.group.clone()).collect();
        let mut upsert = validate::split(entities, &mut wrong);
        upsert.retain(|e| !(matches!(e.what, Type::Scatter | Type::Line) && made.contains(&e.id)));
        let woods: Vec<String> = upsert.iter().filter(|e| matches!(e.what, Type::Scatter | Type::Line)).map(|e| e.id.clone()).collect();
        if !wrong.is_empty() {
            return Err(wrong);
        }
        let theirs = upsert.iter().filter(|e| kept.iter().any(|k| k.id == e.id && **k != **e)).count();
        let remove = there.iter().filter(|e| !e.locked && !upsert.iter().any(|u| u.id == e.id) && !e.group.as_ref().is_some_and(|g| woods.contains(g))).map(|e| e.id.clone()).collect();
        upsert.retain(|e| !kept.iter().any(|k| k.id == e.id));
        let mut report = self.patch(world, Patch { upsert, remove })?;
        if theirs > 0 {
            report.warnings.push(format!("{theirs} entries stay as the author left them by hand"));
        }
        Ok(report)
    }
}

fn parse(text: &str) -> Result<File, String> {
    let file: File = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("agent_layer.json: {e}"))?;
    if file.version != VERSION {
        return Err(format!("agent_layer.json: 'version' has to be {VERSION}"));
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::custom::folder::{HEIGHTS, LAYER, PAINT};
    use crate::game::custom::{Ground, Recipe, Shape, Size};
    use crate::game::editor::tools::Tool;
    use crate::game::models::terrain_height;
    use crate::game::Game;

    fn game(name: &str) -> (Game, PathBuf) {
        let dir = std::env::temp_dir().join(format!("wiel_agent_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut game = Game::new(1280.0, 720.0);
        game.editor.dir = Some(dir.clone());
        game.create_made(0, Recipe { size: Size::Small, shape: Shape::Flat, ground: Ground::Grass, seed: 1 });
        (game, dir)
    }

    fn patch(text: &str) -> Patch {
        serde_json::from_str(text).unwrap()
    }

    /// What the author keeps on the map: the text of the file.
    fn author(g: &Game) -> String {
        file::write_author(&g.world, &g.editor.sources, &g.editor.layer)
    }

    const CAMP: &str = r#"{"upsert": [
        {"id": "hill", "type": "terrain_op", "op": "raise", "pos": [20, 0, 20], "radius": 12, "height": 5},
        {"id": "ice", "type": "terrain_op", "op": "surface", "surface": "ice", "polygon": [[-30, 10], [-12, 8], [-10, 30], [-28, 32]]},
        {"id": "road", "type": "terrain_op", "op": "level", "surface": "asphalt", "path": [[-40, -20], [0, -22], [40, -15]], "width": 6, "height": 2, "feather": 2},
        {"id": "wall", "type": "prop", "prefab": "bag_wall", "pos": [20, 0, 20], "yaw_deg": 30, "scale": 1.2},
        {"id": "drum", "type": "prop", "prefab": "barrel", "pos": [4, 0, 9], "scale": 1.5},
        {"id": "patrol", "type": "squad", "unit": "soldier", "count": 6, "pos": [5, 0, 38], "yaw_deg": 180, "hp": 150},
        {"id": "gunner", "type": "unit", "unit": "gunner", "pos": [0, 0, 5], "grenades": 2},
        {"id": "night", "type": "environment", "set": {"hour": 21, "rain": 0.6, "sky": "storm"}}
    ]}"#;

    #[test]
    fn a_patch_is_one_step_and_leaves_the_author_alone() {
        let (mut g, dir) = game("step");
        let (ed, w) = (&mut g.editor, &mut g.world);
        ed.add(w, palette::kit("crate").unwrap(), Vec2::new(18.0, 18.0), 0.0, 1.0);
        ed.place(w, kind_named("medic").unwrap(), Vec2::new(-4.0, 3.0), 0.0);
        ed.save(w);
        let mine = author(&g);
        let whole = |g: &Game| file::write(&g.world, &g.editor.sources);
        let before = whole(&g);
        let steps = g.editor.done.len();

        let r = g.editor.patch(&mut g.world, patch(CAMP)).unwrap();
        assert_eq!((r.added, r.changed, r.removed), (13, 0, 0));
        assert_eq!(g.editor.done.len(), steps + 1);
        assert!(terrain_height(20.0, 20.0) > 5.5 && terrain_height(0.0, -22.0) > 1.9);
        assert!((g.world.props[0].transform.position.y - terrain_height(18.0, 18.0)).abs() < 0.2, "the crate of the author goes up with the hill");
        let plan = &g.world.made.as_ref().unwrap().plan;
        assert_eq!((plan.marks.len(), plan.setting("rain").unwrap()), (8, "0.6".into()));
        let after = whole(&g);
        assert!(after != before);

        g.editor.undo(&mut g.world);
        assert!(whole(&g) == before && g.editor.agent_entities(&g.world).is_empty());
        g.editor.redo(&mut g.world);
        assert!(whole(&g) == after && g.editor.agent_entities(&g.world).len() == 13);

        // The ground and what stands on it change together, and both come back.
        let lower = r#"{"upsert": [{"id": "hill", "type": "terrain_op", "op": "raise", "pos": [20, 0, 20], "radius": 12, "height": 2}, {"id": "wall", "type": "prop", "prefab": "bag_wall", "pos": [21, 0, 20]}], "remove": ["drum"]}"#;
        let r = g.editor.patch(&mut g.world, patch(lower)).unwrap();
        assert_eq!((r.added, r.changed, r.removed), (0, 2, 1));
        let lowered = whole(&g);
        g.editor.undo(&mut g.world);
        assert!(whole(&g) == after);
        g.editor.redo(&mut g.world);
        assert!(whole(&g) == lowered);
        g.editor.undo(&mut g.world);

        // The same again changes nothing, and taking it all away gives back the map of the author.
        assert_eq!(g.editor.patch(&mut g.world, patch(CAMP)).unwrap().changed, 0);
        let all = r#"{"remove": ["hill", "ice", "road", "wall", "drum", "patrol", "gunner", "night"]}"#;
        assert_eq!(g.editor.patch(&mut g.world, patch(all)).unwrap().removed, 13);
        assert!(author(&g) == mine);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn both_layers_are_saved_apart_and_come_back() {
        let (mut g, dir) = game("files");
        g.editor.add(&mut g.world, palette::kit("rock").unwrap(), Vec2::new(-20.0, 20.0), 0.0, 1.0);
        g.editor.save(&mut g.world);
        let read = |name: &str| std::fs::read(file::folder_path(&dir, 0).join(name)).unwrap();
        let mine = [LAYER, HEIGHTS, PAINT].map(read);
        // Saving what an agent did leaves the files of the author as they were, byte by byte.
        g.editor.patch(&mut g.world, patch(CAMP)).unwrap();
        assert!(g.editor.save(&mut g.world));
        for (name, was) in [LAYER, HEIGHTS, PAINT].iter().zip(&mine) {
            assert!(read(name) == *was, "{name}");
        }
        // Work of the author on top of what the agent did
        for _ in 0..30 {
            g.editor.sculpt(&mut g.world, Tool::Raise, Vec2::new(20.0, 20.0), 1.0 / 60.0);
        }
        g.editor.end_stroke(&g.world);
        assert!(g.editor.save(&mut g.world));
        let sculpted = [LAYER, HEIGHTS, PAINT].map(read);
        assert!(sculpted[0] == mine[0] && sculpted[1] != mine[1] && sculpted[2] == mine[2]);
        assert!(!file::slot_path(&dir, 0).exists());

        let (peak, entities) = (terrain_height(20.0, 20.0), g.editor.agent_entities(&g.world));
        g.open_made(0);
        assert!((terrain_height(20.0, 20.0) - peak).abs() < 0.01 && !g.editor.dirty);
        assert_eq!(g.editor.agent_entities(&g.world), entities);
        assert_eq!(g.zombies.slot_count(), 6);
        // Saving again and again does not wear anything down.
        for _ in 0..3 {
            g.enter_editor();
            assert!(g.editor.save(&mut g.world));
            g.open_made(0);
        }
        assert!([LAYER, HEIGHTS, PAINT].map(read) == sculpted);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_the_author_changes_or_deletes_is_theirs() {
        let (mut g, dir) = game("theirs");
        g.editor.patch(&mut g.world, patch(CAMP)).unwrap();
        let (ed, w) = (&mut g.editor, &mut g.world);
        let wall = w.props.iter().position(|p| p.mesh == crate::game::ids::MeshId::BagWall).unwrap();
        ed.select(w, wall);
        ed.change(w, |_, p| p.slide(Vec2::new(-5.0, -5.0)));
        ed.commit(w);
        let k = w.made.as_ref().unwrap().plan.marks.iter().position(|m| m.kind.name == "gunner").unwrap();
        ed.picks = vec![Pick::Mark(k)];
        ed.delete(w);
        // Paint of the author over the ice
        ed.radius = 3.0;
        ed.sculpt(w, Tool::Paint(Ground::Lava), Vec2::new(-20.0, 20.0), 0.1);
        ed.end_stroke(w);

        let list = ed.agent_entities(w);
        assert!(list.iter().any(|e| e.id == "wall" && e.locked && e.pos.unwrap()[0] == -5.0) && !list.iter().any(|e| e.id == "gunner"));
        let steps = ed.done.len();
        for bad in [r#"{"remove": ["wall"]}"#, r#"{"upsert": [{"id": "wall", "type": "prop", "prefab": "crate", "pos": [0, 0, 0]}]}"#] {
            let why = ed.patch(w, patch(bad)).unwrap_err();
            assert!(why[0].contains("by hand"), "{why:?}");
        }
        assert_eq!((ed.done.len(), w.props[wall].xz()), (steps, Vec2::new(-5.0, -5.0)));
        ed.patch(w, patch(r#"{"remove": ["ice"]}"#)).unwrap();
        let land = &w.made.as_ref().unwrap().land;
        let count = |g: Ground| land.paint.iter().filter(|p| **p == g).count();
        assert!(count(Ground::Lava) > 10 && count(Ground::Ice) == 0);

        // The button gives it to the agent again.
        ed.select(w, wall);
        assert_eq!(ed.agent_may(w), (true, false));
        ed.allow_agent(w, true);
        ed.select(w, wall);
        assert_eq!(ed.agent_may(w), (true, true));
        ed.patch(w, patch(r#"{"upsert": [{"id": "wall", "type": "prop", "prefab": "crate", "pos": [1, 0, 1]}]}"#)).unwrap();
        assert!(w.props[wall].is_removed());
        // And something of the author, only with permission
        ed.place(w, kind_named("medic").unwrap(), Vec2::new(9.0, 9.0), 1.0);
        ed.allow_agent(w, true);
        ed.patch(w, patch(r#"{"remove": ["my_medic_1"]}"#)).unwrap();
        assert!(!w.made.as_ref().unwrap().plan.marks.iter().any(|m| m.kind.name == "medic"));
        ed.undo(w);
        assert!(w.made.as_ref().unwrap().plan.marks.iter().any(|m| m.kind.name == "medic"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A house on the side of a hill: undone, redone, saved and opened again, the land and what the author has next to it
    /// are where they were.
    #[test]
    fn a_building_levels_the_ground_and_nothing_else_moves() {
        let (mut g, dir) = game("house");
        let (ed, w) = (&mut g.editor, &mut g.world);
        ed.add(w, palette::kit("crate").unwrap(), Vec2::new(27.0, 20.0), 0.0, 1.0);
        ed.save(w);
        let state = |g: &Game| {
            let y: Vec<f32> = g.world.props.iter().filter(|p| !p.is_removed()).map(|p| p.transform.position.y).collect();
            let town = g.world.town.iter().flat_map(|t| &t.buildings).map(|b| (b.at, b.turn, b.base)).collect::<Vec<_>>();
            (y, town, terrain_height(24.0, 22.0), g.world.made.as_ref().unwrap().land.heights.clone())
        };
        let same = |a: &(Vec<f32>, Vec<(Vec2, u8, f32)>, f32, Vec<f32>), b: &(Vec<f32>, Vec<(Vec2, u8, f32)>, f32, Vec<f32>)| {
            let near = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 5e-3);
            near(&a.0, &b.0) && a.1.len() == b.1.len() && a.1.iter().zip(&b.1).all(|(a, b)| a.0 == b.0 && a.1 == b.1 && (a.2 - b.2).abs() < 5e-3) && (a.2 - b.2).abs() < 5e-3 && near(&a.3, &b.3)
        };
        let before = state(&g);
        let r = g.editor.patch(&mut g.world, patch(r#"{"upsert": [
            {"id": "hill", "type": "terrain_op", "op": "raise", "pos": [40, 0, 20], "radius": 34, "height": 8, "feather": 26},
            {"id": "home", "type": "unit", "unit": "house_blue", "pos": [18.2, 0, 20], "yaw_deg": 90},
            {"id": "shed", "type": "unit", "unit": "cabin_1", "pos": [20, 0, 22]},
            {"id": "drum", "type": "prop", "prefab": "barrel", "pos": [26, 0, 22]}
        ]}"#)).unwrap();
        assert!(r.warnings.iter().any(|w| w.contains("shed") && w.contains("house_blue")), "{:?}", r.warnings);
        g.editor.patch(&mut g.world, patch(r#"{"remove": ["shed"]}"#)).unwrap();
        let after = state(&g);
        assert!(after.1.len() == 1 && after.1[0].0 == Vec2::new(18.0, 20.0) && after.1[0].1 == 1 && after.1[0].2 > 2.0, "{:?}", after.1);
        assert!(after.0[0] > before.0[0] + 0.5);
        for _ in 0..2 {
            g.editor.undo(&mut g.world);
        }
        assert!(same(&state(&g), &before));
        for _ in 0..2 {
            g.editor.redo(&mut g.world);
        }
        assert!(same(&state(&g), &after), "{:?} {:?}", state(&g).0, after.0);
        // Twice, since what is wrong by a little would add up
        for _ in 0..2 {
            assert!(g.editor.save(&mut g.world));
            g.open_made(0);
            assert!(same(&state(&g), &after), "{:?} {:?}", (state(&g).0, state(&g).1), (&after.0, &after.1));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn broken_patches_change_nothing_and_say_why() {
        let (mut g, dir) = game("broken");
        g.editor.patch(&mut g.world, patch(CAMP)).unwrap();
        let (whole, steps) = (file::write(&g.world, &g.editor.sources), g.editor.done.len());
        let good = r#"{"id": "ok", "type": "prop", "prefab": "crate", "pos": [1, 0, 1]}"#;
        for (bad, why) in [
            (r#"{"id": "a", "type": "prop", "prefab": "crat", "pos": [1, 0, 1]}"#, "crate"),
            (r#"{"id": "a", "type": "prop", "pos": [1, 0, 1]}"#, "prefab"),
            (r#"{"id": "a", "type": "prop", "prefab": "crate"}"#, "pos"),
            (r#"{"id": "a", "type": "prop", "prefab": "crate", "pos": [900, 0, 1]}"#, "off the map"),
            (r#"{"id": "a", "type": "prop", "prefab": "crate", "pos": [1, 500, 1]}"#, "height"),
            (r#"{"id": "a", "type": "prop", "prefab": "crate", "pos": [1, 0, 1], "scale": -1}"#, "times"),
            (r#"{"id": "a", "type": "prop", "prefab": "crate", "pos": [1, 0, 1], "scale": 4000}"#, "times"),
            (r#"{"id": "a b", "type": "prop", "prefab": "crate", "pos": [1, 0, 1]}"#, "letters"),
            (r#"{"id": "ok", "type": "prop", "prefab": "rock", "pos": [1, 0, 1]}"#, "twice"),
            (r#"{"id": "a", "type": "prop", "prefab": "crate", "pos": [1, 0, 1], "hp": 50}"#, "no use"),
            (r#"{"id": "a", "type": "unit", "unit": "soldier", "pos": [1, 0, 1], "weapon": "spoon"}"#, "weapon"),
            (r#"{"id": "a", "type": "unit", "unit": "soldier", "pos": [1, 0, 1], "hp": 9000}"#, "percentage"),
            (r#"{"id": "a", "type": "unit", "unit": "dragon", "pos": [1, 0, 1]}"#, "unit 'dragon'"),
            (r#"{"id": "a", "type": "squad", "unit": "soldier", "pos": [1, 0, 1]}"#, "count"),
            (r#"{"id": "a", "type": "squad", "unit": "soldier", "pos": [1, 0, 1], "count": 5000}"#, "count"),
            (r#"{"id": "a", "type": "terrain_op", "op": "raise", "height": 5}"#, "zone"),
            (r#"{"id": "a", "type": "terrain_op", "op": "raise", "height": 500, "pos": [0, 0, 0], "radius": 5}"#, "height"),
            (r#"{"id": "a", "type": "terrain_op", "op": "surface", "surface": "cheese", "pos": [0, 0, 0], "radius": 5}"#, "cheese"),
            (r#"{"id": "a", "type": "terrain_op", "op": "surface", "surface": "ice", "polygon": [[0, 0], [1, 1]]}"#, "points"),
            (r#"{"id": "a", "type": "environment", "set": {"rain": 7}}"#, "rain"),
            (r#"{"id": "a", "type": "environment", "set": {"sky": "green"}}"#, "sky"),
            (r#"{"id": "a", "type": "environment", "set": {"gravity": 1}}"#, "gravity"),
        ] {
            let p = patch(&format!(r#"{{"upsert": [{good}, {bad}]}}"#));
            assert!(g.editor.check_patch(&g.world, p.clone()).is_err());
            let wrong = g.editor.patch(&mut g.world, p).unwrap_err();
            assert!(wrong.iter().any(|w| w.contains(why)), "{why}: {wrong:?}");
        }
        assert!(g.editor.patch(&mut g.world, patch(r#"{"remove": ["crate"]}"#)).is_err());
        assert!(serde_json::from_str::<Patch>(r#"{"upsert": [{"id": "a", "type": "prop", "grip": 0.1}]}"#).is_err());
        assert_eq!(g.editor.done.len(), steps);
        assert!(file::write(&g.world, &g.editor.sources) == whole);
        // The maps of the game take objects and nothing else.
        g.switch_map(crate::game::ids::MapId::EarthOutpost);
        assert!(g.enter_editor());
        assert!(g.editor.patch(&mut g.world, patch(CAMP)).is_err());
        g.editor.patch(&mut g.world, patch(&format!(r#"{{"upsert": [{good}]}}"#))).unwrap();
        assert!(g.editor.save(&mut g.world) && dir.join("earth/agent_layer.json").exists());
        g.switch_map(crate::game::ids::MapId::EarthOutpost);
        assert_eq!(g.editor.agent_entities(&g.world).len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Woods stay out of the water and the roads of their own patch, are always the same, and come and go as one.
    #[test]
    fn woods_and_fences_are_one_entry_each() {
        let (mut g, dir) = game("woods");
        const LAND: &str = r#"{"upsert": [
            {"id": "road", "type": "terrain_op", "op": "surface", "surface": "asphalt", "path": [[-50, 0], [0, 6], [50, 0]], "width": 7, "curve": true, "ragged": 0.5},
            {"id": "lake", "type": "terrain_op", "op": "lake", "surface": "sand", "height": 3, "pos": [-25, 0, 28], "radius": 14, "ragged": 3},
            {"id": "hill", "type": "terrain_op", "op": "raise", "height": 6, "rough": 2, "pos": [30, 0, -30], "radius": 16, "feather": 12},
            {"id": "wood", "type": "scatter", "prefabs": ["tree", "tree", "dead_tree", "rock"], "polygon": [[-50, -50], [50, -50], [50, 50], [-50, 50]], "spacing": 5, "vary": 0.3},
            {"id": "fence", "type": "line", "prefab": "jersey", "path": [[-10, 20], [0, 26], [12, 24]], "curve": true}
        ]}"#;
        g.editor.patch(&mut g.world, patch(LAND)).unwrap();
        let list = g.editor.agent_entities(&g.world);
        let of = |list: &[Entity], id: &str| list.iter().filter(|e| e.group.as_deref() == Some(id)).cloned().collect::<Vec<_>>();
        let (wood, fence) = (of(&list, "wood"), of(&list, "fence"));
        assert!(wood.len() > 80 && (6..=10).contains(&fence.len()), "{} {}", wood.len(), fence.len());
        let land = &g.world.made.as_ref().unwrap().land;
        for e in &wood {
            let p = Vec2::new(e.pos.unwrap()[0], e.pos.unwrap()[2]);
            assert!(terrain_height(p.x, p.y) > 0.0, "{p} is in the water");
            let i = (0..land.paint.len()).min_by(|a, b| land.spot(*a).distance(p).total_cmp(&land.spot(*b).distance(p))).unwrap();
            assert!(land.paint[i] != Ground::Asphalt, "{p} is on the road");
            assert!(fence.iter().all(|f| Vec2::new(f.pos.unwrap()[0], f.pos.unwrap()[2]).distance(p) > 1.2));
        }
        g.editor.undo(&mut g.world);
        g.editor.patch(&mut g.world, patch(LAND)).unwrap();
        assert!(of(&g.editor.agent_entities(&g.world), "wood") == wood, "the same entry gives the same wood");
        let r = g.editor.patch(&mut g.world, patch(r#"{"remove": ["wood", "fence"]}"#)).unwrap();
        assert_eq!(r.removed, wood.len() + fence.len());
        for (bad, why) in [
            (r#"{"id": "a", "type": "scatter", "prefab": "tre", "pos": [0, 0, 0], "radius": 9}"#, "tree"),
            (r#"{"id": "a", "type": "scatter", "prefab": "tree"}"#, "zone"),
            (r#"{"id": "a", "type": "scatter", "prefab": "tree", "pos": [-25, 0, 28], "radius": 5}"#, "nothing fits"),
            (r#"{"id": "a", "type": "scatter", "prefab": "fern", "pos": [0, 0, 0], "radius": 50, "spacing": 0.6, "clumps": 0}"#, "the most"),
            (r#"{"id": "a", "type": "line", "prefab": "jersey", "path": [[0, 0]]}"#, "path"),
            (r#"{"id": "a", "type": "prop", "prefab": "tree", "pos": [0, 0, 0], "spacing": 3}"#, "no use"),
        ] {
            let wrong = g.editor.patch(&mut g.world, patch(&format!(r#"{{"upsert": [{bad}]}}"#))).unwrap_err();
            assert!(wrong.iter().any(|w| w.contains(why)), "{why}: {wrong:?}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The other way in: somebody writes the file while the map is open.
    #[test]
    fn a_file_that_changes_is_seen_without_opening_the_map_again() {
        let (mut g, dir) = game("watch");
        let path = dir.join("custom1/agent_layer.json");
        let report = || std::fs::read_to_string(dir.join("custom1/agent_report.json")).unwrap();
        let steps = |g: &mut Game| (0..60).for_each(|_| g.step(0.016, 1280.0, 720.0));
        steps(&mut g);
        let file = |entities: &str| file::store(&path, &format!(r#"{{"version": 1, "entities": [{entities}]}}"#), false).unwrap();
        let one = r#"{"id": "a", "type": "prop", "prefab": "crate", "pos": [6, 0, 6]}"#;
        file(one);
        steps(&mut g);
        assert_eq!((g.world.props.len(), g.editor.agent_entities(&g.world).len()), (1, 1));
        assert!(report().contains("\"ok\": true"));
        file(&format!(r#"{one}, {{"id": "b", "type": "prop", "prefab": "nothing", "pos": [6, 0, 6]}}"#));
        steps(&mut g);
        assert!(g.editor.agent_entities(&g.world).len() == 1 && report().contains("nothing"));
        file::store(&path, "{ half a fi", false).unwrap();
        steps(&mut g);
        assert_eq!(g.editor.agent_entities(&g.world).len(), 1);
        file(r#"{"id": "c", "type": "unit", "unit": "rex", "pos": [6, 0, 16]}"#);
        steps(&mut g);
        assert!(g.world.props[0].is_removed() && g.zombies.slot_count() == 1);
        g.editor.undo(&mut g.world);
        assert!(!g.world.props[0].is_removed());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// An order goes through the port while the game runs, and only with the key.
    #[test]
    fn the_link_answers_who_has_the_key() {
        use std::io::{BufRead, BufReader, Write};
        let (mut g, dir) = game("link");
        g.link.open(&dir).unwrap();
        let notice: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("agent_link.json")).unwrap()).unwrap();
        let (port, key) = (notice["port"].as_u64().unwrap() as u16, notice["key"].as_str().unwrap().to_string());
        let mut ask = |line: String| {
            let client = std::thread::spawn(move || {
                let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
                writeln!(s, "{line}").unwrap();
                let mut answer = String::new();
                let _ = BufReader::new(s).read_line(&mut answer);
                answer
            });
            while !client.is_finished() {
                g.update(0.016, 1280.0, 720.0);
            }
            client.join().unwrap()
        };
        assert!(ask("GET / HTTP/1.1".into()).is_empty());
        assert!(ask(r#"{"key": "0", "do": "map"}"#.into()).is_empty());
        let one = r#"{"upsert": [{"id": "a", "type": "prop", "prefab": "crate", "pos": [6, 0, 6]}]}"#;
        let order = |verb: &str, with: &str| format!(r#"{{"key": "{key}", "do": "{verb}", "with": {with}}}"#);
        assert!(ask(order("apply", one)).contains("\"added\":1"));
        assert!(ask(order("map", "null")).contains("\"id\":\"a\""));
        assert!(ask(order("play", r#"{"action": "start"}"#)).contains("true"));
        assert!(ask(order("apply", one)).contains("FINISH"));
        assert!(ask(order("play", r#"{"action": "finish"}"#)).contains("\"ok\":true"));
        assert!(ask(order("undo", "null")).contains("undone"));
        assert!(ask(order("undo", "null")).contains("not yours"));
        drop(g);
        assert!(!dir.join("agent_link.json").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
