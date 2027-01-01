//! Entries that stand for many models: woods over a zone and fences along a line. They are split into one
//! `prop` each when they are placed, on the ground as it is then. The same entry gives the same models.
use glam::{Vec2, Vec3};
use wiel_engine::mesh::builder::{fbm3, hash2};

use super::ground::{bounds, depth, drawn};
use super::schema::{Entity, Op, Type};
use super::validate::unknown;
use crate::game::custom::{Ground, Made};
use crate::game::editor::palette;
use crate::game::models::custom::{height, standable};
use crate::game::world::Kit;

/// Most models of one entry.
pub const MOST_MODELS: usize = 600;

/// What is on the map already, for woods to go around it.
pub struct Site<'a> {
    pub made: Option<&'a Made>,
    /// Half side of what can be walked.
    pub half: f32,
    /// Places that are taken, with their radius.
    pub taken: Vec<(Vec2, f32)>,
}

/// Radius on the ground.
pub fn footprint(kit: &Kit, scale: f32) -> f32 {
    kit.solid.map_or(1.0, |s| s.x.max(s.z) * 0.5) * scale
}

fn paved(name: Option<&str>) -> bool {
    matches!(name.and_then(Ground::named), Some(Ground::Asphalt | Ground::Concrete | Ground::Lava | Ground::Ice))
}

impl Site<'_> {
    /// Texture of the closest node.
    fn ground(&self, p: Vec2) -> Option<Ground> {
        let land = &self.made?.land;
        let k = ((p + land.size.side() * 0.5) / land.size.step()).round().clamp(Vec2::ZERO, Vec2::splat((land.size.nodes() - 1) as f32));
        Some(land.paint[k.y as usize * land.size.nodes() + k.x as usize])
    }

    /// Whether something can grow at `p`: dry, not too steep and off the roads, also those of `ops`.
    fn grows(&self, p: Vec2, room: f32, ops: &[Entity]) -> bool {
        if p.abs().max_element() > self.half || self.taken.iter().any(|(q, r)| p.distance_squared(*q) < (r + room) * (r + room)) {
            return false;
        }
        if self.made.is_some_and(|made| {
            !standable(p, Some(&made.plan)) || made.plan.water_at(p, height(p.x, p.y) - 0.35).is_some()
        }) {
            return false;
        }
        if matches!(self.ground(p), Some(Ground::Asphalt | Ground::Concrete | Ground::Lava | Ground::Ice)) {
            return false;
        }
        !ops.iter().any(|e| (e.op == Some(Op::Lake) || paved(e.surface.as_deref())) && depth(e, p) > -(room + e.ragged.unwrap_or(0.0)))
    }
}

fn kits(e: &Entity, out: &mut Vec<String>) -> Vec<&'static Kit> {
    let names: Vec<&String> = e.prefab.iter().chain(e.prefabs.iter().flatten()).collect();
    if names.is_empty() || names.len() > 24 {
        out.push(format!("{}: it needs 'prefab', or 'prefabs' with 1 to 24 names", e.id));
    }
    names.iter().filter_map(|n| {
        let kit = palette::kit(n);
        if kit.is_none() {
            out.push(format!("{}: {}", e.id, unknown("prefab", n, palette::all().map(|k| k.name))));
        }
        kit
    }).collect()
}

fn model(e: &Entity, n: usize, kit: &Kit, at: Vec2, yaw: f32, scale: f32) -> Entity {
    let cents = |v: f32| (v * 100.0).round() / 100.0;
    let mut one = Entity::new(format!("{}.{}", e.id, n + 1), Type::Prop);
    (one.group, one.prefab, one.pos) = (Some(e.id.clone()), Some(kit.name.into()), Some([cents(at.x), 0.0, cents(at.y)]));
    (one.yaw_deg, one.note) = (Some(cents(yaw.to_degrees().rem_euclid(360.0))).filter(|y| *y != 0.0), e.note.clone());
    (one.source_proxy_id, one.built_from) = (e.source_proxy_id.clone(), e.built_from.clone());
    one.scale = Some(cents(scale)).filter(|s| *s != 1.0);
    one
}

fn number(e: &Entity, name: &str, v: Option<f32>, usual: f32, range: std::ops::RangeInclusive<f32>, out: &mut Vec<String>) -> f32 {
    let v = v.unwrap_or(usual);
    if !range.contains(&v) {
        out.push(format!("{}: '{name}' goes from {} to {}", e.id, range.start(), range.end()));
        return usual;
    }
    v
}

/// Splits the woods and the lines of `entities`; the rest stays as it is.
pub fn split(entities: Vec<Entity>, site: &Site, out: &mut Vec<String>) -> Vec<Entity> {
    let ops: Vec<Entity> = entities.iter().filter(|e| e.what == Type::TerrainOp).map(drawn).collect();
    let mut site = Site { made: site.made, half: site.half, taken: site.taken.clone() };
    // What comes in the same patch takes its place too.
    for e in &entities {
        let (Some([x, _, z]), Type::Prop | Type::Unit) = (e.pos, e.what) else { continue };
        let r = e.prefab.as_deref().and_then(palette::kit).map_or(1.2, |k| footprint(k, e.scale.unwrap_or(1.0)));
        site.taken.push((Vec2::new(x, z), r));
    }
    let mut all = Vec::with_capacity(entities.len());
    // Lines first: woods go around them.
    let mut woods = Vec::new();
    for e in entities {
        match e.what {
            Type::Line => {
                let line = along(&e, &site, out);
                site.taken.extend(line.iter().filter_map(|m| Some((Vec2::new(m.pos?[0], m.pos?[2]), 1.2))));
                all.extend(line);
            }
            Type::Scatter => woods.push(e),
            _ => all.push(e),
        }
    }
    for e in woods {
        let wood = over(&e, &site, &ops, out);
        site.taken.extend(wood.iter().filter_map(|m| Some((Vec2::new(m.pos?[0], m.pos?[2]), 0.8))));
        all.extend(wood);
    }
    all
}

fn wrong_zone(e: &Entity, site: &Site, line: bool, out: &mut Vec<String>) -> bool {
    let n = out.len();
    let sized = |v: Option<f32>| v.is_some_and(|v| (1.0..=400.0).contains(&v));
    let points = |p: &Option<Vec<[f32; 2]>>, least: usize| p.as_ref().is_some_and(|p| (least..=64).contains(&p.len()) && p.iter().flatten().all(|v| v.abs() <= site.half));
    let good = if line {
        points(&e.path, 2) && e.polygon.is_none() && e.radius.is_none()
    } else {
        match (&e.polygon, &e.path, e.radius) {
            (Some(_), None, None) => points(&e.polygon, 3),
            (None, Some(_), None) => points(&e.path, 2) && sized(e.width),
            (None, None, Some(_)) => sized(e.radius) && e.pos.is_some_and(|p| p.iter().all(|v| v.abs() <= site.half)),
            _ => false,
        }
    };
    if !good {
        out.push(format!("{}: {}", e.id, if line { "a line needs 'path', with 2 to 64 points on the map" } else { "it needs one zone on the map: 'polygon', or 'path' with 'width', or 'pos' with 'radius'" }));
    }
    if e.op.is_some() || e.unit.is_some() || e.surface.is_some() || e.height.is_some() || e.count.is_some() || e.set.is_some() {
        out.push(format!("{}: 'op', 'unit', 'surface', 'height', 'count' and 'set' have no use in an entry of this type", e.id));
    }
    out.len() > n
}

/// One model per cell of a grid, moved inside its cell, where the noise says that there is a patch.
fn over(e: &Entity, site: &Site, ops: &[Entity], out: &mut Vec<String>) -> Vec<Entity> {
    let n = out.len();
    let kits = kits(e, out);
    let spacing = number(e, "spacing", e.spacing, 5.0, 0.6..=60.0, out);
    let clumps = number(e, "clumps", e.clumps, 0.5, 0.0..=1.0, out);
    let vary = number(e, "vary", e.vary, 0.2, 0.0..=0.5, out);
    let ragged = number(e, "ragged", e.ragged, spacing * 0.6, 0.0..=30.0, out);
    let scale = number(e, "scale", e.scale, 1.0, 0.1..=10.0, out);
    if wrong_zone(e, site, false, out) || out.len() > n {
        return Vec::new();
    }
    let e = &drawn(e);
    let seed = e.seed.unwrap_or(1) as i32;
    let (lo, hi) = bounds(e);
    let (a, b) = ((lo / spacing).floor().as_ivec2(), (hi / spacing).ceil().as_ivec2());
    let mut all = Vec::new();
    for z in a.y..=b.y {
        for x in a.x..=b.x {
            let dice = |k: i32| hash2(x.wrapping_mul(31) + k * 7919 + seed * 131, z.wrapping_mul(17) - k * 104_729 + seed * 977);
            let p = (Vec2::new(x as f32, z as f32) + 0.12 + Vec2::new(dice(1), dice(2)) * 0.76) * spacing;
            let noise = |scale: f32, k: f32| fbm3(Vec3::new(p.x * scale, k + seed as f32 * 3.3, p.y * scale), 3) * 2.0 - 1.0;
            if depth(e, p) + noise(0.11, 2.0) * 1.8 * ragged < 0.0 {
                continue;
            }
            // Patches of some five models across
            let thick = 0.5 + noise(0.45 / spacing.max(2.0), 9.0) * 1.3;
            if dice(3) > (1.0 - clumps) + clumps * ((thick - 0.25) * 2.2).clamp(0.04, 1.0) {
                continue;
            }
            let kit = kits[(dice(4) * kits.len() as f32) as usize % kits.len()];
            // The middle of a patch has the tallest ones.
            let size = scale * (1.0 + vary * (dice(5) * 1.4 - 0.7 + (thick - 0.5).clamp(-0.5, 0.5) * 0.6));
            if !site.grows(p, footprint(kit, size) + 0.5, ops) {
                continue;
            }
            all.push(model(e, all.len(), kit, p, dice(6) * std::f32::consts::TAU, size));
        }
    }
    if all.len() > MOST_MODELS {
        out.push(format!("{}: it would be {} models and {MOST_MODELS} is the most; use more 'spacing' or a smaller zone", e.id, all.len()));
    } else if all.is_empty() {
        out.push(format!("{}: nothing fits there: the zone is water, road, too steep or taken", e.id));
    }
    all
}

/// Models that touch end to end, each one along its stretch of the path.
fn along(e: &Entity, site: &Site, out: &mut Vec<String>) -> Vec<Entity> {
    let n = out.len();
    let kits = kits(e, out);
    let scale = number(e, "scale", e.scale, 1.0, 0.1..=10.0, out);
    let vary = number(e, "vary", e.vary, 0.0, 0.0..=0.5, out);
    if wrong_zone(e, site, true, out) || out.len() > n {
        return Vec::new();
    }
    let long = |k: &Kit| k.solid.map_or(k.bounds.map_or(2.0, |b| b.1 * 1.5), |s| s.x.max(s.z)) * scale;
    let usual = kits.iter().map(|k| long(k)).fold(0.0, f32::max);
    let spacing = number(e, "spacing", e.spacing, usual, 0.3..=100.0, out);
    let e = &drawn(e);
    let path: Vec<Vec2> = e.path.iter().flatten().map(|&p| p.into()).collect();
    let whole: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let count = (whole / spacing).round().max(1.0) as usize;
    if count > MOST_MODELS {
        out.push(format!("{}: it would be {count} models and {MOST_MODELS} is the most; use more 'spacing'", e.id));
        return Vec::new();
    }
    let at = |far: f32| {
        let mut left = far.clamp(0.0, whole);
        for w in path.windows(2) {
            let d = w[0].distance(w[1]);
            if left <= d {
                return w[0].lerp(w[1], left / d.max(1e-6));
            }
            left -= d;
        }
        path[path.len() - 1]
    };
    let step = whole / count as f32;
    let seed = e.seed.unwrap_or(1) as i32;
    (0..count).map(|k| {
        let kit = kits[(hash2(k as i32, seed * 53) * kits.len() as f32) as usize % kits.len()];
        let (a, b) = (at(k as f32 * step), at((k + 1) as f32 * step));
        let d = (b - a).normalize_or(Vec2::X);
        let turn = if kit.solid.is_none_or(|s| s.x >= s.z) { (-d.y).atan2(d.x) } else { d.x.atan2(d.y) };
        let size = scale * (1.0 + vary * (hash2(k as i32, seed * 71 + 9) * 2.0 - 1.0));
        model(e, k, kit, (a + b) * 0.5, turn + e.yaw_deg.unwrap_or(0.0).to_radians(), size)
    }).collect()
}
