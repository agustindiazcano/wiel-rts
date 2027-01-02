//! Says everything that is wrong with what an agent sends, before anything changes on the map. Each
//! message says what to write instead, because whoever reads it is a program that will try again.
use glam::Vec2;
use serde_json::Value;

use super::schema::{Entity, Op, Type};
use crate::game::custom::{dials, kind_named, renamed_setting, Gear, Ground, Kind, What, KINDS, SETTINGS};
use crate::game::editor::palette;
use crate::game::models::custom::{DEEPEST, HIGHEST};
use crate::game::weapons::WeaponKind;
use crate::game::workshop::{has_gear, has_gun, has_health};

/// Most entries of a layer, and most points of a zone.
pub const MOST: usize = 2000;
const MOST_POINTS: usize = 64;
const MOST_SQUAD: u32 = 40;

/// What the map allows.
pub struct Limits {
    /// Half side of what can be walked.
    pub half: f32,
    /// A map made in the editor: the others only take objects.
    pub made: bool,
}

/// Name of a weapon in the files.
pub fn weapon_code(w: WeaponKind) -> String {
    let mut code = String::new();
    for c in w.stats().name.chars() {
        if c.is_ascii_alphanumeric() {
            code.push(c.to_ascii_lowercase());
        } else if !code.ends_with('_') {
            code.push('_');
        }
    }
    code.trim_end_matches('_').into()
}

/// Weapons that a unit can carry.
pub fn weapons() -> impl Iterator<Item = (u8, String)> {
    WeaponKind::ALL.iter().enumerate().filter(|(_, w)| w.fires_bullets()).map(|(k, w)| (k as u8 + 1, weapon_code(*w)))
}

/// Letters that have to change to go from one name to the other.
fn far(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.bytes().enumerate() {
            let cost = (corner + (x != y) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], cost);
        }
    }
    row[b.len()]
}

pub fn unknown<'a>(what: &str, name: &str, all: impl Iterator<Item = &'a str>) -> String {
    let mut near: Vec<(usize, &str)> = all.map(|n| (if n.contains(name) || name.contains(n) { 1 } else { far(name, n) }, n)).collect();
    near.sort();
    let near: Vec<&str> = near.iter().take(4).map(|n| n.1).collect();
    format!("there is no {what} '{name}'; the closest ones are {}", near.join(", "))
}

/// The label of a setting as it is written in the files.
pub fn code(label: &str) -> String {
    label.to_ascii_lowercase().replace(' ', "_")
}

/// Everything wrong with `e`, which is not a squad any more.
pub fn check(e: &Entity, limits: &Limits, out: &mut Vec<String>) {
    let mut bad = |text: String| out.push(format!("{}: {text}", if e.id.is_empty() { "(no id)" } else { &e.id }));
    if e.id.is_empty() || e.id.len() > 48 || !e.id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b)) {
        bad("'id' takes 1 to 48 letters, digits, '_', '-' and '.'".into());
    }
    if e.what != Type::Prop && !limits.made {
        return bad("the maps of the game only take entries of type 'prop'; units, ground and weather need a map made in the editor".into());
    }
    // A field in the wrong type of entry would be ignored: better to say so.
    let fields: [(&str, bool, &[Type]); 19] = [
        ("prefab", e.prefab.is_some(), &[Type::Prop]),
        ("unit", e.unit.is_some(), &[Type::Unit, Type::Squad]),
        ("count", e.count.is_some(), &[Type::Squad]),
        ("pos", e.pos.is_some(), &[Type::Prop, Type::Unit, Type::Squad, Type::TerrainOp]),
        ("yaw_deg", e.yaw_deg.is_some(), &[Type::Prop, Type::Unit, Type::Squad]),
        ("scale", e.scale.is_some(), &[Type::Prop]),
        ("hp", e.hp.is_some(), &[Type::Unit, Type::Squad]),
        ("weapon", e.weapon.is_some(), &[Type::Unit, Type::Squad]),
        ("mags, grenades and medkits", e.mags.or(e.grenades).or(e.medkits).is_some(), &[Type::Unit, Type::Squad]),
        ("op", e.op.is_some(), &[Type::TerrainOp]),
        ("surface", e.surface.is_some(), &[Type::TerrainOp]),
        ("polygon", e.polygon.is_some(), &[Type::TerrainOp]),
        ("path and width", e.path.is_some() || e.width.is_some(), &[Type::TerrainOp]),
        ("radius", e.radius.is_some(), &[Type::TerrainOp, Type::Squad]),
        ("height", e.height.is_some(), &[Type::TerrainOp]),
        ("feather", e.feather.is_some(), &[Type::TerrainOp]),
        ("curve, ragged and rough", e.curve || e.ragged.or(e.rough).is_some(), &[Type::TerrainOp]),
        ("prefabs, spacing, clumps, vary and seed", e.prefabs.is_some() || e.spacing.or(e.clumps).or(e.vary).is_some() || e.seed.is_some(), &[]),
        ("set", e.set.is_some(), &[Type::Environment]),
    ];
    for (name, there, _) in fields.iter().filter(|f| f.1 && !f.2.contains(&e.what)) {
        debug_assert!(there);
        bad(format!("'{name}' has no use in an entry of this type"));
    }
    let numbers = [e.yaw_deg, e.scale, e.width, e.radius, e.height, e.feather, e.ragged, e.rough];
    if numbers.iter().flatten().any(|v| !v.is_finite()) || e.yaw_deg.is_some_and(|y| y.abs() > 3600.0) {
        bad("a number is out of range".into());
    }
    let off = |x: f32, z: f32| !(x.abs() <= limits.half && z.abs() <= limits.half);
    let place = |out: &mut dyn FnMut(String)| match e.pos {
        None => out("it needs 'pos': [x, y, z], with y in meters over the ground, usually 0".into()),
        Some([x, y, z]) => {
            if off(x, z) {
                out(format!("'pos' is off the map: x and z go from -{0} to {0}", limits.half));
            }
            if !(-20.0..=60.0).contains(&y) {
                out("the height of 'pos' goes from -20 to 60".into());
            }
        }
    };
    match e.what {
        Type::Prop => {
            place(&mut bad);
            match e.prefab.as_deref() {
                None => bad("it needs 'prefab'".into()),
                Some(name) => match palette::kit(name) {
                    None => bad(unknown("prefab", name, palette::all().map(|k| k.name))),
                    Some(kit) => {
                        let scale = e.scale.unwrap_or(1.0);
                        if !(scale > 0.0 && kit.build(Vec2::ZERO).resize(scale)) {
                            bad(format!("'{name}' cannot be {scale} times its size"));
                        }
                    }
                },
            }
        }
        Type::Unit => {
            place(&mut bad);
            match e.unit.as_deref() {
                None => bad("it needs 'unit'".into()),
                Some(name) => match kind_named(name) {
                    None => bad(unknown("unit", name, KINDS.iter().map(|k| k.name))),
                    Some(kind) => equipment(e, kind, &mut bad),
                },
            }
            if e.pos.is_some_and(|p| p[1] != 0.0) {
                bad("units stand on the ground: the second number of 'pos' is 0".into());
            }
        }
        Type::Squad | Type::Scatter | Type::Line => bad("it has to be split into its units or models first".into()),
        Type::TerrainOp => zone(e, &off, &mut bad),
        Type::Environment => match &e.set {
            Some(set) if !set.is_empty() => set.iter().for_each(|(k, v)| {
                if let Err(why) = setting(k, v) {
                    bad(why);
                }
            }),
            _ => bad("it needs 'set': {\"rain\": 0.6, \"hour\": 21}".into()),
        },
    }
}

fn equipment(e: &Entity, kind: &Kind, bad: &mut impl FnMut(String)) {
    if e.owner.is_some_and(|owner| !owner.is_default()) && !kind.can_assign_player() {
        bad(format!("'{}' does not take an owner", kind.name));
    }
    if e.hp.is_some() && !has_health(kind) || e.weapon.is_some() && !has_gun(kind) || e.mags.or(e.grenades).or(e.medkits).is_some() && !has_gear(kind) {
        bad(format!("'{}' does not take one of 'hp', 'weapon', 'mags', 'grenades' or 'medkits'", kind.name));
    }
    if e.hp.is_some_and(|hp| !Gear::HEALTH.contains(&hp)) {
        bad(format!("'hp' is a percentage of the usual health, from {} to {}", Gear::HEALTH.start(), Gear::HEALTH.end()));
    }
    if [e.mags, e.grenades, e.medkits].iter().flatten().any(|&n| n > Gear::MOST) {
        bad(format!("'mags', 'grenades' and 'medkits' go up to {}", Gear::MOST));
    }
    if let Some(name) = &e.weapon {
        let all: Vec<String> = weapons().map(|w| w.1).collect();
        if !all.contains(name) {
            bad(unknown("weapon", name, all.iter().map(|w| w.as_str())));
        }
    }
}

fn zone(e: &Entity, off: &impl Fn(f32, f32) -> bool, bad: &mut impl FnMut(String)) {
    let shapes = [e.polygon.is_some(), e.path.is_some(), e.radius.is_some()];
    if shapes.iter().filter(|s| **s).count() != 1 {
        return bad("it needs one zone: 'polygon', or 'path' with 'width', or 'pos' with 'radius'".into());
    }
    let sized = |v: Option<f32>| v.is_some_and(|v| (1.0..=400.0).contains(&v));
    if let Some(p) = e.polygon.as_ref().or(e.path.as_ref()) {
        let least = if e.polygon.is_some() { 3 } else { 2 };
        if !(least..=MOST_POINTS).contains(&p.len()) {
            bad(format!("the zone takes {least} to {MOST_POINTS} points"));
        }
        if p.iter().any(|p| off(p[0], p[1])) {
            bad("a point of the zone is off the map".into());
        }
        if e.pos.is_some() {
            bad("'pos' only goes with 'radius'".into());
        }
    }
    if e.path.is_some() != e.width.is_some() || e.path.is_some() && !sized(e.width) {
        bad("'path' and 'width' go together, with a width of 1 to 400 meters".into());
    }
    if e.radius.is_some() && (!sized(e.radius) || e.pos.is_none_or(|p| off(p[0], p[2]) || !p[1].is_finite())) {
        bad("'radius' goes from 1 to 400 meters, with 'pos' on the map".into());
    }
    if e.feather.is_some_and(|f| !(0.0..=200.0).contains(&f)) {
        bad("'feather' goes from 0 to 200 meters".into());
    }
    if e.ragged.is_some_and(|r| !(0.0..=30.0).contains(&r)) || e.rough.is_some_and(|r| !(0.0..=20.0).contains(&r)) {
        bad("'ragged' goes from 0 to 30 meters and 'rough' from 0 to 20".into());
    }
    if let Some(name) = e.surface.as_deref().filter(|n| Ground::named(n).is_none()) {
        let all: Vec<String> = Ground::LABELS.iter().map(|l| code(l)).collect();
        bad(unknown("surface", name, all.iter().map(|g| g.as_str())));
    }
    let range = match e.op {
        None => return bad("it needs 'op': surface, raise, lower, level or lake".into()),
        Some(Op::Surface) => {
            if e.surface.is_none() || e.height.is_some() {
                bad("'surface' takes a texture in 'surface', and no 'height'".into());
            }
            return;
        }
        Some(Op::Raise | Op::Lower) => 0.0..=HIGHEST,
        Some(Op::Level) => DEEPEST..=HIGHEST,
        Some(Op::Lake) => 0.2..=-DEEPEST,
    };
    if !e.height.is_some_and(|h| range.contains(&h)) {
        bad(format!("it needs 'height' in meters, from {} to {}", range.start(), range.end()));
    }
}

/// The value of a setting as `Plan::put_named` takes it.
pub fn setting(name: &str, value: &Value) -> Result<String, String> {
    if let Some(d) = dials::named(name) {
        let g = d.gauge();
        let v = value.as_f64().map(|v| v as f32).filter(|v| (g.min..=g.max).contains(v));
        return v.map(|v| v.to_string()).ok_or(format!("'{name}' is a number from {} to {}", g.min, g.max));
    }
    let name = renamed_setting(name);
    let Some(s) = SETTINGS.iter().find(|s| code(s.label) == name) else {
        let all: Vec<String> = SETTINGS.iter().map(|s| code(s.label)).chain(dials::GAUGES.iter().map(|g| g.name.into())).collect();
        return Err(unknown("setting", name, all.iter().map(|n| n.as_str())));
    };
    let values: Vec<String> = s.values.iter().map(|v| code(v)).collect();
    let given = match value {
        Value::String(v) => v.clone(),
        Value::Bool(v) => if *v { "on" } else { "off" }.into(),
        _ => String::new(),
    };
    if values.contains(&given) { Ok(given) } else { Err(format!("'{name}' is one of {}", values.join(", "))) }
}

/// Splits squads into their units, in rows that look to the same side.
pub fn split(entities: Vec<Entity>, out: &mut Vec<String>) -> Vec<Entity> {
    let mut all = Vec::with_capacity(entities.len());
    for e in entities {
        if e.what != Type::Squad {
            all.push(e);
            continue;
        }
        let Some(n) = e.count.filter(|n| (1..=MOST_SQUAD).contains(n)) else {
            out.push(format!("{}: a squad needs 'count', from 1 to {MOST_SQUAD}", e.id));
            continue;
        };
        let Some([x, y, z]) = e.pos else {
            out.push(format!("{}: it needs 'pos': [x, 0, z]", e.id));
            continue;
        };
        if e.unit.as_deref().and_then(kind_named).is_some_and(|k| k.what == What::Start) {
            out.push(format!("{}: there is only one place where the player starts", e.id));
            continue;
        }
        let wide = (n as f32).sqrt().ceil() as u32;
        let rows = n.div_ceil(wide);
        let room = e.radius.map_or(2.4, |r| (2.0 * r / wide as f32).clamp(1.2, 12.0));
        let (sin, cos) = e.yaw_deg.unwrap_or(0.0).to_radians().sin_cos();
        for k in 0..n {
            let side = ((k % wide) as f32 - (wide.min(n) - 1) as f32 * 0.5) * room;
            let ahead = ((rows - 1) as f32 * 0.5 - (k / wide) as f32) * room;
            let at = [x + side * cos + ahead * sin, y, z - side * sin + ahead * cos];
            all.push(Entity { id: format!("{}.{}", e.id, k + 1), what: Type::Unit, group: Some(e.id.clone()), pos: Some(at.map(|v| (v * 100.0).round() / 100.0)), count: None, radius: None, ..e.clone() });
        }
    }
    all
}
