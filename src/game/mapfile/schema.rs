//! Shape of `agent_layer.json` and of the patches that an agent sends. Meters, `[x, y, z]` with `y` over
//! the ground, and degrees: 0 looks to +Z and 180 to the north of the map, -Z.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const VERSION: u32 = 1;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Type {
    /// A model of the palette.
    Prop,
    /// Anything of `custom::KINDS`: units, vehicles, lights, fires, structures and things to pick up.
    Unit,
    /// Several units at once. It is kept as one `unit` per head, with `group`.
    Squad,
    /// Models thrown over a zone as nature would: woods, rocks, ferns. It is kept as one `prop` each, with `group`.
    Scatter,
    /// Models one after the other along `path`: fences, walls, barriers. Kept as `prop`s too.
    Line,
    TerrainOp,
    /// Settings of the sky, the weather, the water and the rules.
    Environment,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    /// Only changes the texture.
    Surface,
    Raise,
    Lower,
    /// Brings the ground to `height`.
    Level,
    /// Digs down to `height` meters under the water, which is at 0.
    Lake,
}

/// One entry of the layer. A single struct with every field, so that an unknown one is an error.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entity {
    pub id: String,
    #[serde(rename = "type")]
    pub what: Type,
    /// Sketch of the author that it comes from, and how that sketch was then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_proxy_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built_from: Option<String>,
    /// Squad that it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefab: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yaw_deg: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    /// Percentage of the usual health.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<crate::game::custom::UnitOwner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mags: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grenades: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medkits: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub op: Option<Op>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polygon: Option<Vec<[f32; 2]>>,
    /// Line with `width`, for roads and rivers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<Vec<[f32; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    /// Circle around `pos`, or how far a squad spreads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
    /// Meters from the edge until the ground changes in full.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feather: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<BTreeMap<String, Value>>,
    /// `path` and `polygon` bend softly through their points.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub curve: bool,
    /// Meters that the edge of the zone wanders, so that it does not look drawn with a ruler.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ragged: Option<f32>,
    /// Meters of bumps on what goes up or down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rough: Option<f32>,
    /// Several models to choose from. One that comes twice is used twice as much.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefabs: Option<Vec<String>>,
    /// Meters between two models.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f32>,
    /// From 0, all over the zone, to 1, in thick patches with clearings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clumps: Option<f32>,
    /// How much the sizes differ, from 0 to 0.5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vary: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u32>,
    /// The author changed it by hand: agents leave it alone until the author allows it again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

impl Entity {
    pub fn new(id: String, what: Type) -> Self {
        Self {
            id,
            what,
            source_proxy_id: None,
            built_from: None,
            group: None,
            note: None,
            prefab: None,
            unit: None,
            count: None,
            pos: None,
            yaw_deg: None,
            scale: None,
            hp: None,
            weapon: None,
            mags: None,
            grenades: None,
            medkits: None,
            owner: None,
            op: None,
            surface: None,
            polygon: None,
            path: None,
            width: None,
            radius: None,
            height: None,
            feather: None,
            set: None,
            curve: false,
            ragged: None,
            rough: None,
            prefabs: None,
            spacing: None,
            clumps: None,
            vary: None,
            seed: None,
            locked: false,
        }
    }

    /// Whether `id` names it, by itself or through its squad.
    pub fn named(&self, id: &str) -> bool {
        self.id == id || self.group.as_deref() == Some(id)
    }
}

/// `agent_layer.json`, whole.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub version: u32,
    pub entities: Vec<Entity>,
}

/// Changes to the layer. All of it is applied, or nothing.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    /// New ones, and new versions of those with the same `id`.
    #[serde(default)]
    pub upsert: Vec<Entity>,
    #[serde(default)]
    pub remove: Vec<String>,
}
