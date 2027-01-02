//! Gameplay contacts with the water surface. Rendering owns the resulting wave shapes.

use glam::{Vec2, Vec3};

use super::{effects::Effects, ids::MapId, models::terrain_height, ordnance::Ordnance, world::World};

impl World {
    pub(super) fn has_water_contacts(&self) -> bool {
        self.made.as_ref().is_some_and(|made| made.plan.global_water() || !made.plan.water.is_empty())
            || matches!(self.map_id, MapId::Carrier | MapId::Fortress | MapId::Normandy | MapId::Devonian | MapId::WaterLab | MapId::AirfieldRange)
    }
}

pub(super) fn level(world: &World, at: Vec3) -> Option<f32> {
    if !world.has_water_contacts() {
        return None;
    }
    let bed = terrain_height(at.x, at.z);
    if let Some(made) = &world.made {
        return made.plan.water_at(Vec2::new(at.x, at.z), bed).map(|surface| surface.level);
    }
    (bed <= 0.0).then_some(0.0)
}

pub(super) fn entry(world: &World, from: Vec3, to: Vec3) -> Option<Vec3> {
    if to.y >= from.y {
        return None;
    }
    if !world.has_water_contacts() {
        return None;
    }
    let plan = world.made.as_ref().map(|made| &made.plan);
    let ocean = plan.is_none_or(|p| p.global_water()).then_some(0.0);
    let local = plan.into_iter().flat_map(|p| &p.water).map(|body| body.level);
    ocean.into_iter().chain(local)
        .filter_map(|surface| crossing(from, to, surface))
        .filter(|hit| level(world, *hit) == Some(hit.y))
        .max_by(|a, b| a.y.total_cmp(&b.y))
}

fn crossing(from: Vec3, to: Vec3, surface: f32) -> Option<Vec3> {
    if from.y <= surface || to.y > surface {
        return None;
    }
    let fraction = (from.y - surface) / (from.y - to.y);
    Some(from.lerp(to, fraction).with_y(surface))
}

pub(super) fn stroke(world: &World, ordnance: &mut Ordnance, feet: Vec3) {
    if let Some(surface) = level(world, feet) {
        let depth = surface - feet.y;
        if (0.03..=1.75).contains(&depth) {
            ordnance.water_ring(feet.with_y(surface), 0.38);
        }
    }
}

pub(super) fn impact(ordnance: &mut Ordnance, effects: &mut Effects, at: Vec3, size: f32) {
    ordnance.water_ring(at, size);
    if size < 0.30 {
        return;
    }
    let scale = size.sqrt();
    for i in 0..8 {
        let direction = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
        let out = Vec3::new(direction.x, 0.0, direction.y);
        let up = if i % 2 == 0 { 2.5 } else { 3.7 };
        effects.spawn_spray(at + (out * 0.09 + Vec3::Y * 0.06) * scale, (out * 2.3 + Vec3::Y * up) * scale, 0.14 * scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_falling_contact_uses_the_height_of_the_crossed_surface() {
        let from = Vec3::new(-2.0, 10.0, 3.0);
        let to = Vec3::new(2.0, 8.0, 5.0);
        assert_eq!(crossing(from, to, 9.0), Some(Vec3::new(0.0, 9.0, 4.0)));
        assert_eq!(crossing(from, to, 0.0), None);
        assert_eq!(crossing(to, from, 9.0), None);
        assert_eq!(crossing(to, to - Vec3::Y, 9.0), None);
    }
}
