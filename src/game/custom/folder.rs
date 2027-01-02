//! Folder of a map made in the editor, `maps/custom<N>/`: what the author made, and nothing else.
//!
//! | File | What it has |
//! |---|---|
//! | `human_layer.json` | How it was created, name, settings, and each model and unit with an id that never changes |
//! | `heights.r16` | Heights by rows, 16 bits each, the low byte first |
//! | `paint.r8` | Texture of each point, one byte, in the order of `Ground` |
//!
//! The layer of an agent is in files of its own in the same folder, see `mapfile`.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::*;
use crate::game::mapfile::validate;

pub const LAYER: &str = "human_layer.json";
pub const HEIGHTS: &str = "heights.r16";
pub const PAINT: &str = "paint.r8";
const VERSION: u32 = 1;

/// A model that the author placed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub id: String,
    pub model: String,
    /// Meters, with the height from the level of the water.
    pub pos: [f32; 3],
    /// Radians and size, compared with the model as the palette gives it.
    pub turn: f32,
    pub scale: f32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Unit {
    id: String,
    unit: String,
    pos: [f32; 2],
    /// Radians.
    yaw: f32,
    #[serde(default, skip_serializing_if = "UnitOwner::is_default")]
    owner: UnitOwner,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hp: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gun: Option<String>,
    #[serde(default, skip_serializing_if = "none")]
    mags: u8,
    #[serde(default, skip_serializing_if = "none")]
    grenades: u8,
    #[serde(default, skip_serializing_if = "none")]
    medkits: u8,
}

fn none(n: &u8) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize)]
struct Created {
    size: String,
    shape: String,
    ground: String,
    seed: u32,
}

#[derive(Serialize, Deserialize)]
struct Foe {
    weight: u8,
    from: u8,
    #[serde(default)]
    boss: bool,
}

/// `M` and `U` are read one by one: an entry that makes no sense does not take the others with it.
#[derive(Serialize, Deserialize)]
struct File<S, F, M, U> {
    version: u32,
    /// Number of the next id. The one of something that was deleted is not used again.
    next_id: u32,
    created: Created,
    #[serde(default)]
    name: String,
    #[serde(default)]
    brief: String,
    settings: BTreeMap<String, S>,
    numbers: BTreeMap<String, F>,
    foes: BTreeMap<String, Value>,
    models: Vec<M>,
    units: Vec<U>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    water: Vec<Value>,
}

type Loose = File<Value, Value, Value, Value>;

/// A folder that was read.
pub struct Read {
    pub made: Made,
    pub models: Vec<Model>,
    pub next_id: u32,
    /// Things that made no sense.
    pub bad: usize,
}

/// Id of something of the author.
pub fn id(number: u32) -> String {
    format!("h{number}")
}

pub fn number(id: &str) -> Option<u32> {
    id.strip_prefix('h')?.parse().ok().filter(|n| *n > 0)
}

/// The three files, with the layer at the end. Every mark has to have its number already.
pub fn write(made: &Made, models: Vec<Model>, next_id: u32) -> Vec<(&'static str, Vec<u8>)> {
    let code = |s: &'static str| Code(s).to_string();
    let (r, plan) = (&made.recipe, &made.plan);
    let units = plan.marks.iter().map(|m| Unit {
        id: id(m.own),
        unit: m.kind.name.into(),
        pos: m.pos.to_array(),
        yaw: m.yaw,
        owner: m.owner,
        hp: (m.gear.health != Gear::default().health).then_some(m.gear.health),
        gun: m.gear.weapon().map(validate::weapon_code),
        mags: m.gear.mags,
        grenades: m.gear.grenades,
        medkits: m.gear.medkits,
    });
    let file = File {
        version: VERSION,
        next_id,
        created: Created { size: code(r.size.label()), shape: code(r.shape.label()), ground: code(r.ground.label()), seed: r.seed },
        name: plan.name.clone(),
        brief: plan.brief.clone(),
        settings: SETTINGS.iter().zip(&plan.values).map(|(s, &v)| (code(s.label), code(s.values[v as usize]))).collect(),
        numbers: dials::GAUGES.iter().zip(&plan.dials).map(|(g, v)| (g.name.to_string(), *v)).collect(),
        foes: FOES.iter().zip(&plan.mix).map(|(f, p)| (f.name.to_string(), serde_json::json!(Foe { weight: p.weight, from: p.from, boss: p.boss }))).collect(),
        models,
        units: units.collect(),
        water: plan.water.iter().map(|body| serde_json::json!(body)).collect(),
    };
    let mut text = serde_json::to_vec_pretty(&file).expect("only numbers and words");
    text.push(b'\n');
    vec![
        (HEIGHTS, made.land.heights.iter().flat_map(|&h| pack(h).to_le_bytes()).collect()),
        (PAINT, made.land.paint.iter().map(|&g| g as u8).collect()),
        (LAYER, text),
    ]
}

fn open(text: &str) -> Result<(Loose, Recipe), String> {
    let file: Loose = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{LAYER}: {e}"))?;
    if file.version != VERSION {
        return Err(format!("{LAYER}: this game reads version {VERSION}, not {}", file.version));
    }
    let c = &file.created;
    let recipe = Size::named(&c.size).zip(Shape::named(&c.shape)).zip(Ground::named(&c.ground)).map(|((size, shape), ground)| Recipe { size, shape, ground, seed: c.seed });
    let recipe = recipe.ok_or(format!("{LAYER}: 'created' has a size, shape or ground that does not exist"))?;
    Ok((file, recipe))
}

/// How the map was created and its name: enough for the list of maps.
pub fn summary(text: &str) -> Option<(Recipe, String)> {
    open(text).ok().map(|(file, recipe)| (recipe, plain(&file.name, NAME)))
}

pub fn read(slot: usize, text: &str, heights: &[u8], paint: &[u8]) -> Result<Read, String> {
    let (file, recipe) = open(text)?;
    let mut bad = 0;
    let mut check = |fine: bool| bad += !fine as usize;
    let mut plan = Plan { name: plain(&file.name, NAME), brief: plain(&file.brief, BRIEF), ..Plan::default() };
    for (name, v) in &file.settings {
        check(v.as_str().is_some_and(|v| plan.put_named(name, v)));
    }
    for (name, v) in &file.numbers {
        let number = v.as_f64().map(|v| v as f32).filter(|v| v.is_finite());
        check(dials::named(name).zip(number).map(|(d, v)| plan.set_dial(d, v)).is_some());
    }
    for (name, v) in file.foes {
        let foe = serde_json::from_value::<Foe>(v).ok().filter(|f| f.weight <= rules::MOST_WEIGHT && f.from <= rules::LAST_FROM);
        check(rules::foe_named(&name).zip(foe).map(|(k, f)| plan.mix[k] = rules::Part { weight: f.weight, from: f.from.max(1), boss: f.boss }).is_some());
    }
    for v in file.units {
        let mark = serde_json::from_value::<Unit>(v).ok().and_then(|u| mark_of(&u));
        check(mark.map(|m| plan.marks.push(m)).is_some());
    }
    for v in file.water {
        let body = serde_json::from_value::<water::Body>(v).ok()
            .filter(|b| plan.water.len() < water::MAX_BODIES && b.valid(recipe.size.side() * 0.5));
        check(body.map(|b| plan.water.push(b)).is_some());
    }
    let mut models = Vec::with_capacity(file.models.len());
    for v in file.models {
        check(serde_json::from_value::<Model>(v).ok().map(|m| models.push(m)).is_some());
    }
    let mut land = Land::blank(recipe.size, recipe.ground);
    let grounds: Option<Vec<Ground>> = paint.iter().map(|&g| Ground::ALL.get(g as usize).copied()).collect();
    match grounds.filter(|g| g.len() == land.paint.len() && heights.len() == land.heights.len() * 2) {
        Some(paint) => {
            land.heights.iter_mut().zip(heights.chunks_exact(2)).for_each(|(h, b)| *h = unpack(u16::from_le_bytes([b[0], b[1]])));
            land.paint = paint;
        }
        None => {
            check(false);
            land = Land::new(recipe.size, recipe.shape, recipe.ground, recipe.seed);
        }
    }
    Ok(Read { made: Made {
        slot, recipe, plan, land,
        #[cfg(feature = "local-water-optics")]
        shores: Default::default(),
    }, models, next_id: file.next_id, bad })
}

fn mark_of(u: &Unit) -> Option<Mark> {
    if [u.pos[0], u.pos[1], u.yaw].iter().any(|v| !v.is_finite() || v.abs() >= 5000.0) {
        return None;
    }
    let mut m = Mark::new(kind_named(&u.unit)?, Vec2::from(u.pos), u.yaw);
    if !u.owner.is_default() && !m.kind.can_assign_player() {
        return None;
    }
    m.owner = u.owner;
    m.own = number(&u.id)?;
    m.gear = Gear {
        health: u.hp.unwrap_or(Gear::default().health).clamp(*Gear::HEALTH.start(), *Gear::HEALTH.end()),
        gun: match &u.gun {
            Some(name) => WeaponKind::ALL.iter().position(|w| validate::weapon_code(*w) == *name)? as u8 + 1,
            None => 0,
        },
        mags: u.mags.min(Gear::MOST),
        grenades: u.grenades.min(Gear::MOST),
        medkits: u.medkits.min(Gear::MOST),
    };
    Some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some_map() -> Made {
        let mut made = Made::new(3, Recipe { size: Size::Small, shape: Shape::Hills, ground: Ground::Snow, seed: 5 });
        made.plan.name = "COLD PASS".into();
        assert!(made.plan.put_named("weather", "snow"));
        assert!(made.plan.put_named("global_water", "off"));
        made.plan.water.push(water::Body::new([12.0, -7.0], 8.0, 15.25, water::Palette::Glacial));
        for (k, name) in ["start", "gunner", "fire"].iter().enumerate() {
            let mut m = Mark::new(kind_named(name).unwrap(), Vec2::new(0.1 + k as f32, -7.3), 0.7);
            m.own = k as u32 + 1;
            made.plan.marks.push(m);
        }
        made.plan.marks[1].gear = Gear { health: 150, gun: WeaponKind::Sniper.index() as u8 + 1, mags: 3, ..Gear::default() };
        made
    }

    fn part<'a>(files: &'a [(&str, Vec<u8>)], name: &str) -> &'a [u8] {
        &files.iter().find(|f| f.0 == name).unwrap().1
    }

    #[test]
    fn large_unit_folder_keeps_every_mark() {
        let mut made = some_map();
        made.plan.marks = (1..=2500).map(|own| {
            let mut mark = Mark::new(kind_named("rex").unwrap(), glam::Vec2::ZERO, 0.0);
            mark.own = own;
            mark
        }).collect();
        let files = write(&made, vec![], 2501);
        let back = read(3, std::str::from_utf8(part(&files, LAYER)).unwrap(), part(&files, HEIGHTS), part(&files, PAINT)).unwrap();
        assert_eq!((back.bad, back.made.plan.marks.len()), (0, 2500));
    }

    #[test]
    fn a_folder_reads_back_the_same_byte_by_byte() {
        let (made, crate_) = (some_map(), Model { id: "h9".into(), model: "crate".into(), pos: [1.1, 0.3, -4.7], turn: 0.3, scale: 1.2 });
        let files = write(&made, vec![crate_.clone()], 10);
        let back = read(3, std::str::from_utf8(part(&files, LAYER)).unwrap(), part(&files, HEIGHTS), part(&files, PAINT)).unwrap();
        assert!(back.bad == 0 && back.next_id == 10 && back.models == [crate_] && back.made.plan == made.plan);
        assert_eq!(back.made.plan.marks.iter().map(|m| m.own).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(write(&back.made, back.models, back.next_id) == files);
        assert_eq!(summary(std::str::from_utf8(part(&files, LAYER)).unwrap()), Some((made.recipe, "COLD PASS".into())));
    }

    #[test]
    fn every_weapon_has_a_name_of_its_own() {
        let names: std::collections::HashSet<String> = WeaponKind::ALL.iter().map(|w| validate::weapon_code(*w)).collect();
        assert_eq!(names.len(), WeaponKind::ALL.len());
    }

    #[test]
    fn one_bad_entry_does_not_take_the_map_with_it() {
        let files = write(&some_map(), Vec::new(), 4);
        let text = std::str::from_utf8(part(&files, LAYER)).unwrap().replace("\"gunner\"", "\"nobody\"");
        let back = read(3, &text, part(&files, HEIGHTS), &[]).unwrap();
        assert!(back.bad == 2 && back.made.plan.marks.len() == 2, "{} {}", back.bad, back.made.plan.marks.len());
        assert!(read(3, "{ half a file", &[], &[]).is_err());
        assert!(read(3, &text.replace("\"version\": 1", "\"version\": 2"), &[], &[]).is_err());
    }
}
