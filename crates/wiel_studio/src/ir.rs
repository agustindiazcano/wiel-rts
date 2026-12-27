//! Declarative Asset Intermediate Representation (`asset_ir.schema.json`) generated via
//! `serde` + `schemars 1.0`.
//!
//! Models multi-part hard-surface and organic assets, PBR materials including transmissive glass
//! (`KHR_materials_transmission` / `ior` / `clearcoat` / `volume`), mechanical and skeletal rigs,
//! and opt-in C17 XPBD soft-tissue zones (disabled by default).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Top-level Asset IR document.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct AssetIr {
    pub schema_version: String,
    pub meta: AssetMeta,
    pub materials: Vec<MaterialSpec>,
    pub parts: Vec<PartNode>,
    #[serde(default)]
    pub rig: Option<RigSpec>,
    /// Opt-in secondary soft-tissue physics zones (OFF by default).
    #[serde(default)]
    pub soft_tissue: Vec<SoftTissueZone>,
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AssetCategory {
    Vehicle,
    Aircraft,
    Firearm,
    Human,
    Animal,
    Prop,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct AssetMeta {
    pub id: String,
    pub category: AssetCategory,
    /// Target real-world physical length or height in meters.
    pub target_scale_m: [f32; 3],
    /// Triangle budgets for [LOD0, LOD1, LOD2].
    pub lod_budgets: [u32; 3],
    /// Canonical up axis (always "+Y").
    pub up_axis: String,
    /// Canonical forward axis (always "+Z").
    pub forward_axis: String,
}

/// Independent hierarchical part node (e.g., `chassis`, `windshield`, `wheel_fl`, `slide`, `main_rotor`).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PartNode {
    pub name: String,
    #[serde(default)]
    pub translation: [f32; 3],
    /// Unit quaternion `[x, y, z, w]`.
    #[serde(default = "default_quat")]
    pub rotation: [f32; 4],
    #[serde(default = "default_scale")]
    pub scale: [f32; 3],
    /// Local mechanical pivot in meters.
    #[serde(default)]
    pub pivot: [f32; 3],
    #[serde(default)]
    pub joint: JointSpec,
    pub material_ref: String,
    pub mesh_source: MeshSource,
    #[serde(default)]
    pub symmetry_axis: Option<String>,
    #[serde(default)]
    pub children: Vec<PartNode>,
}

fn default_quat() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

fn default_scale() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JointSpec {
    #[default]
    Fixed,
    Revolute {
        axis: [f32; 3],
        min_deg: f32,
        max_deg: f32,
    },
    Prismatic {
        axis: [f32; 3],
        min_m: f32,
        max_m: f32,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct LoftSection {
    pub z: f32,
    pub width: f32,
    pub height: f32,
    pub y_bottom: f32,
    #[serde(default = "default_bevel")]
    pub bevel_top: f32,
    #[serde(default = "default_bevel")]
    pub bevel_bottom: f32,
}

fn default_bevel() -> f32 {
    0.18
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MeshSource {
    ParametricBox { size: [f32; 3] },
    /// Tapered closed frustum/hull (`bottom_size` at y=0, `top_size` at y=height, optional top XZ shift for sloped windshields/hoods).
    ParametricFrustum {
        bottom_size: [f32; 2],
        top_size: [f32; 2],
        height: f32,
        #[serde(default)]
        top_offset_xz: [f32; 2],
    },
    ParametricCylinder { radius: f32, height: f32, segments: u32 },
    /// Closed manifold surface of revolution around +Y from `(radius, y)` profile points.
    ParametricLathe { profile: Vec<[f32; 2]>, segments: u32 },
    /// Closed manifold multi-section beveled loft along Z (car bodies, aircraft fuselages, animal torsos).
    ParametricLoft { sections: Vec<LoftSection> },
    /// Closed manifold rounded capsule along +Y grounded at `y = 0..total_height`.
    ParametricCapsule { radius: f32, total_height: f32, segments: u32 },
    /// Smooth Loop subdivision applied to any child `MeshSource` (`levels`: 1..=3).
    Subdivided {
        base: Box<MeshSource>,
        levels: u32,
    },
    /// Exact BSP-tree CSG boolean (`union`, `difference`, `intersection`) between two primitives.
    CsgOp {
        op: crate::mesh_ops::CsgKind,
        a: Box<MeshSource>,
        b: Box<MeshSource>,
        #[serde(default)]
        b_offset: [f32; 3],
    },
    NeuralRaw { uri: String },
    Kitbash { asset_id: String },
}

/// Layered PBR material specification supporting glTF 2.0 glass extensions.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct MaterialSpec {
    pub name: String,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    #[serde(default)]
    pub emissive: [f32; 3],
    /// Optional `KHR_materials_transmission` + `ior` + `volume` + `clearcoat` glass block.
    #[serde(default)]
    pub glass: Option<GlassPbr>,
    /// Optional `KHR_materials_clearcoat` for automotive paint.
    #[serde(default)]
    pub clearcoat: Option<ClearcoatPbr>,
    /// High-level wear/dirt/damage/wetness dials (`0.0..1.0`).
    #[serde(default)]
    pub wear: f32,
    #[serde(default)]
    pub dirt: f32,
    #[serde(default)]
    pub damage: f32,
    #[serde(default)]
    pub wetness: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct GlassPbr {
    /// `KHR_materials_transmission.transmissionFactor` (`0.90..0.98` for glass).
    pub transmission_factor: f32,
    /// `KHR_materials_ior.ior` (`1.52` automotive glass, `1.58` helicopter polycarbonate).
    pub ior: f32,
    /// `KHR_materials_volume.thicknessFactor` in meters (e.g. `0.006`).
    pub thickness_factor: f32,
    /// `KHR_materials_volume.attenuationColor` linear RGB.
    pub attenuation_color: [f32; 3],
    /// `KHR_materials_volume.attenuationDistance` in meters.
    pub attenuation_distance: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ClearcoatPbr {
    pub clearcoat_factor: f32,
    pub clearcoat_roughness: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct RigSpec {
    pub kind: RigKind,
    pub root_bone: String,
    pub bones: Vec<BoneSpec>,
    #[serde(default)]
    pub export_chr_retarget: bool,
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RigKind {
    HardSurface,
    Humanoid,
    Quadruped,
    Custom,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct BoneSpec {
    pub name: String,
    pub parent: Option<String>,
    pub head: [f32; 3],
    pub tail: [f32; 3],
}

/// Opt-in C17 XPBD soft-tissue zone (`extras.wiel_physics`). Disabled by default (`enabled: false`).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SoftTissueZone {
    pub name: String,
    #[serde(default)]
    pub enabled: bool,
    pub mode: SoftTissueMode,
    pub target_part: String,
    pub stiffness: f32,
    pub damping: f32,
    pub mass_kg: f32,
    pub max_stretch: f32,
    pub gravity_scale: f32,
    pub inertia_transfer: f32,
    pub wind_scale: f32,
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SoftTissueMode {
    Rigid,
    Chain,
    JiggleBone,
    SoftVolume,
}

impl Default for SoftTissueZone {
    fn default() -> Self {
        Self {
            name: String::new(),
            enabled: false,
            mode: SoftTissueMode::Rigid,
            target_part: String::new(),
            stiffness: 0.75,
            damping: 0.25,
            mass_kg: 1.0,
            max_stretch: 0.15,
            gravity_scale: 1.0,
            inertia_transfer: 0.5,
            wind_scale: 0.2,
        }
    }
}

/// Generates the JSON Schema (`asset_ir.schema.json`) using `schemars 1.0`.
pub fn generate_schema_json() -> Result<String, serde_json::Error> {
    let schema = schemars::schema_for!(AssetIr);
    serde_json::to_string_pretty(&schema)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_contains_glass_rig_and_soft_tissue_definitions() {
        let json = generate_schema_json().expect("schema generation");
        assert!(json.contains("GlassPbr"));
        assert!(json.contains("transmission_factor"));
        assert!(json.contains("SoftTissueZone"));
        assert!(json.contains("RigSpec"));
    }

    #[test]
    fn soft_tissue_defaults_to_disabled_rigid() {
        let z = SoftTissueZone::default();
        assert!(!z.enabled);
        assert_eq!(z.mode, SoftTissueMode::Rigid);
    }
}
