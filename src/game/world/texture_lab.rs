//! TEXTURE LAB (`MapId::TextureLab`): peaceful gallery courtyard displaying all Nano Banana Pro
//! regenerated textures, image-based procedural textures, editor paintable grounds, and engine materials.

use glam::{Vec2, Vec3};

use super::refinery::Set;
use super::{push_prop, World};
use crate::game::ids::{MapId, MeshId};

pub const ARENA: f32 = 72.0;
pub const START: Vec2 = Vec2::new(0.0, 13.0);

pub(super) fn generate() -> World {
    let mut s = Set::with_capacity(96);
    let curb = [0.46, 0.48, 0.52, 1.0];
    let strip = [0.22, 0.24, 0.28, 1.0];

    // Subtle gallery aisle borders for the 3 PBR rows (Banana Pro, Spectral, Organic)
    for z in [-4.0f32, -12.0, -20.0] {
        push_prop(&mut s.props, MeshId::Box, Vec2::new(0.0, z + 2.6), 0.0, Vec3::new(52.0, 0.06, 0.24), curb, None, false);
        if let Some(p) = s.props.last_mut() {
            p.radius = 54.0;
        }
    }

    // Center walkway carpet from spawn north through the gallery
    push_prop(&mut s.props, MeshId::Box, Vec2::new(0.0, -4.0), 0.0, Vec3::new(2.2, 0.03, 36.0), strip, None, false);
    if let Some(p) = s.props.last_mut() {
        p.radius = 38.0;
    }

    // Studio floodlight pillars framing the courtyard
    for &(x, z) in &[(-28.0, 2.0), (28.0, 2.0), (-28.0, -16.0), (28.0, -16.0), (-36.0, 22.0), (36.0, 22.0)] {
        push_prop(&mut s.props, MeshId::StreetLamp, Vec2::new(x, z), 0.0, Vec3::ONE, [0.75, 0.78, 0.82, 1.0], Some(Vec3::new(0.4, 5.0, 0.4)), true);
    }

    World::finalize(s.props, ARENA, MapId::TextureLab, [1.0; 4])
}
