//! Paint in layers: each one has a color and a formula that says where it goes.

use std::sync::Arc;

use glam::Vec3;
use serde::Deserialize;

use super::expr::{Program, Scope, Slots, DISTANCE};
use super::field::{Field, Library};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LookIr {
    /// Names that the layers share: `u = x - 0.1; v = y;`
    #[serde(default)]
    pub lets: String,
    pub base: String,
    /// A field whose distance is `d` in the formulas: negative inside
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default = "matte")]
    pub rough: f32,
    #[serde(default)]
    pub layers: Vec<LayerIr>,
}

fn matte() -> f32 {
    0.85
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayerIr {
    pub color: Option<String>,
    /// From 0 to 1
    pub mask: Option<String>,
    /// Multiplies what is under it
    pub tone: Option<String>,
    /// Multiplies each channel, where the mask is
    pub tint: Option<[f32; 3]>,
    pub rough: Option<f32>,
}

struct Layer {
    color: Option<Vec3>,
    mask: Option<Program>,
    tone: Option<Program>,
    tint: Option<Vec3>,
    rough: Option<f32>,
}

pub struct Look {
    field: Option<Arc<Field>>,
    lets: Program,
    base: Vec3,
    rough: f32,
    layers: Vec<Layer>,
}

pub fn linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn display(c: f32) -> f32 {
    if c <= 0.003_130_8 { c.max(0.0) * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// `#RRGGBB` as linear light.
pub fn color(hex: &str) -> Result<Vec3, String> {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).map_err(|_| format!("`{hex}` is not a color"))?;
    Ok(Vec3::new((n >> 16) as f32, ((n >> 8) & 255) as f32, (n & 255) as f32).map_channels(|c| linear(c / 255.0)))
}

trait Channels {
    fn map_channels(self, f: impl Fn(f32) -> f32) -> Self;
}

impl Channels for Vec3 {
    fn map_channels(self, f: impl Fn(f32) -> f32) -> Self {
        Vec3::new(f(self.x), f(self.y), f(self.z))
    }
}

impl Look {
    pub fn new(ir: &LookIr, lib: &Library) -> Result<Self, String> {
        let curves = &lib.curves;
        let field = ir.field.as_ref().map(|n| lib.fields.get(n).cloned().ok_or(format!("there is no field `{n}`"))).transpose()?;
        let mut scope = Scope::default();
        let lets = Program::parse(&ir.lets, curves, &mut scope)?;
        let mut layers = Vec::new();
        for l in &ir.layers {
            let mut formula = |t: &Option<String>| t.as_ref().map(|t| Program::parse(t, curves, &mut scope)).transpose();
            let (mask, tone) = (formula(&l.mask)?, formula(&l.tone)?);
            layers.push(Layer { color: l.color.as_deref().map(color).transpose()?, mask, tone, tint: l.tint.map(Vec3::from), rough: l.rough });
        }
        Ok(Self { field, lets, base: color(&ir.base)?, rough: ir.rough, layers })
    }

    /// Linear color and roughness.
    pub fn at(&self, s: &mut Slots) -> (Vec3, f32) {
        if let Some(f) = &self.field {
            s[DISTANCE] = f.at(Vec3::new(s[0], s[1], s[2]));
        }
        self.lets.run(s);
        let (mut c, mut r) = (self.base, self.rough);
        for l in &self.layers {
            let k = l.mask.as_ref().map_or(1.0, |m| m.run(s).clamp(0.0, 1.0));
            if k <= 0.0 {
                continue;
            }
            if let Some(new) = l.color {
                c = c.lerp(new, k);
            }
            if let Some(t) = l.tint {
                c *= Vec3::ONE.lerp(t, k);
            }
            if let Some(t) = &l.tone {
                c *= 1.0 + (t.run(s) - 1.0) * k;
            }
            if let Some(new) = l.rough {
                r += (new - r) * k;
            }
        }
        (c.max(Vec3::ZERO), r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sculpt::expr::slots;

    #[test]
    fn layers_go_over_each_other() {
        let ir: LookIr = serde_json::from_str(r##"{"lets":"k = x > 0;","base":"#FFFFFF","rough":1,"layers":[{"color":"#000000","mask":"k","rough":0.5},{"tone":"0.5"},{"tint":[1,0,0],"mask":"!k"}]}"##).unwrap();
        let look = Look::new(&ir, &Library::default()).unwrap();
        let at = |x: f32| look.at(&mut slots(Vec3::X * x, Vec3::Y, Vec3::ZERO));
        assert_eq!(at(1.0), (Vec3::ZERO, 0.5));
        assert_eq!(at(-1.0), (Vec3::X * 0.5, 1.0));
    }
}
