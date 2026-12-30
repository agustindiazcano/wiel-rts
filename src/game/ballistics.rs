//! Hit volumes of the hostiles: a head, a torso and legs that follow the posed models.

use glam::{Vec2, Vec3};

use crate::game::ids::MapId;
use crate::game::zombie::ZombieKind;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Zone {
    Head,
    Torso,
    Legs,
}

impl Zone {
    pub fn damage(self) -> f32 {
        match self {
            Self::Head => 2.5,
            Self::Torso => 1.0,
            Self::Legs => 0.55,
        }
    }
}

/// Volumes in model units: `y` up, `z` forward of the feet.
pub struct Body {
    /// Center (y, z) and radius.
    head: [f32; 3],
    /// Spine from (y, z) to (y, z), and radius.
    torso: [f32; 5],
    /// Height of the hips and radius.
    legs: [f32; 2],
    /// The legs trail behind it on the ground.
    trails: bool,
}

impl Body {
    /// The same body when its legs do not hold it: face down, or with the belly on the ground.
    pub fn lying(self, flat: bool) -> Self {
        let Self { head: [hy, hz, hr], torso: [y0, z0, y1, z1, tr], legs: [hip, lr], .. } = self;
        if flat {
            // What was up points forward from the hips.
            let turned = |y: f32| y - hip;
            return Self { head: [0.42, turned(hy), hr], torso: [0.24, turned(y0), 0.30, turned(y1), tr], legs: [hip, lr.min(0.2)], trails: true };
        }
        let drop = (y0.min(y1) - tr - 0.05).max(0.0);
        Self { head: [(hy - drop).max(hr), hz, hr], torso: [y0 - drop, z0, y1 - drop, z1, tr], legs: [hip, lr], trails: true }
    }
}

/// Measured on the meshes after the shader poses them (`mesh/*.rs`, `anim_*.wgsl`).
#[rustfmt::skip]
pub fn body(map: MapId, kind: ZombieKind) -> Body {
    use ZombieKind::*;
    let xeno = kind.is_xeno(map);
    let (head, torso, legs) = match kind {
        Runner if xeno => ([0.70, 0.85, 0.30], [0.62, -0.15, 0.66, 0.55, 0.30], [0.45, 0.28]),
        Shambler | Runner | Brute | Warrior | Spitter if xeno => ([1.44, 0.36, 0.28], [0.90, 0.00, 1.25, 0.18, 0.32], [0.76, 0.24]),
        Spitter => ([1.44, 0.36, 0.28], [0.90, 0.00, 1.25, 0.18, 0.32], [0.76, 0.24]),
        Shambler | Runner | Brute | Warrior => ([1.58, 0.16, 0.19], [1.02, 0.03, 1.28, 0.08, 0.28], [0.90, 0.22]),
        Raptor => ([1.40, 1.05, 0.24], [1.05, -0.50, 1.15, 0.70, 0.30], [0.75, 0.26]),
        Rex => ([1.38, 1.22, 0.28], [1.04, -0.55, 1.06, 0.60, 0.34], [0.72, 0.34]),
        Squid => ([2.05, -0.15, 0.55], [0.95, 0.00, 1.45, 0.00, 0.70], [0.60, 0.60]),
        Soldier => ([1.68, 0.04, 0.17], [1.02, 0.00, 1.42, 0.03, 0.27], [0.92, 0.20]),
        Android => ([1.72, 0.07, 0.18], [1.05, 0.00, 1.38, 0.04, 0.28], [0.92, 0.20]),
        Juggernaut => ([1.70, 0.07, 0.17], [1.05, 0.00, 1.35, 0.04, 0.44], [0.90, 0.24]),
        Sentinel => ([1.72, 0.85, 0.38], [1.70, -0.45, 1.70, 0.50, 0.46], [1.15, 0.30]),
        Scarab => ([0.70, 0.76, 0.24], [0.76, -0.80, 0.76, 0.30, 0.38], [0.45, 0.45]),
        Mantis => ([1.02, 0.85, 0.25], [0.76, -0.90, 0.80, 0.45, 0.28], [0.55, 0.45]),
        Worm => ([2.45, 0.95, 0.46], [0.60, 0.00, 1.95, 0.35, 0.46], [0.30, 0.50]),
        Tyrant => ([1.46, 1.10, 0.32], [1.10, -0.55, 1.18, 0.62, 0.42], [0.72, 0.34]),
        Queen => ([1.20, 0.98, 0.40], [0.90, -1.80, 0.86, 0.40, 0.46], [0.55, 0.50]),
        Amalgam => ([1.74, 0.12, 0.18], [1.05, 0.00, 1.48, 0.02, 0.36], [0.92, 0.22]),
        Sower => ([1.10, 0.66, 0.18], [0.90, 0.00, 1.72, -0.06, 0.56], [0.60, 0.50]),
        Harpy => ([1.20, 1.05, 0.24], [1.00, -0.50, 1.06, 0.45, 0.32], [0.62, 0.24]),
        Lurker => ([0.70, 1.20, 0.24], [0.60, -0.75, 0.60, 0.70, 0.28], [0.36, 0.40]),
        Sac => ([2.80, 0.05, 0.40], [1.05, 0.00, 1.55, 0.00, 1.05], [0.50, 1.10]),
        Heart => ([5.20, 0.00, 1.60], [2.30, 0.00, 3.60, 0.00, 2.60], [1.40, 2.60]),
        Walker => ([2.60, 1.95, 0.60], [2.62, -0.90, 2.62, 1.20, 0.85], [2.00, 1.40]),
    };
    Body { head, torso, legs, trails: false }
}

/// Distance along the ray (`dir` is a unit vector) where it enters a capsule, if it does.
pub(super) fn enter_capsule(origin: Vec3, dir: Vec3, a: Vec3, b: Vec3, radius: f32) -> Option<f32> {
    // Closest points between the ray and the axis of the capsule.
    let (axis, w) = (b - a, origin - a);
    let (e, f, g) = (axis.length_squared(), axis.dot(w), axis.dot(dir));
    // Whoever shoots from inside a body, because it is on top of them, does not miss it.
    let near = a + axis * if e > 1e-6 { (f / e).clamp(0.0, 1.0) } else { 0.0 };
    if origin.distance_squared(near) < radius * radius {
        return Some(0.0);
    }
    let denom = e - g * g;
    let mut s = if denom > 1e-6 { ((f - g * dir.dot(w)) / denom).clamp(0.0, 1.0) } else { 0.0 };
    let t = (dir.dot(a + axis * s - origin)).max(0.0);
    if e > 1e-6 {
        s = ((origin + dir * t - a).dot(axis) / e).clamp(0.0, 1.0);
    }
    let center = a + axis * s;
    let t = dir.dot(center - origin);
    if t < 0.0 {
        return None;
    }
    let miss = (origin + dir * t).distance_squared(center);
    (miss <= radius * radius).then(|| (t - (radius * radius - miss).sqrt()).max(0.0))
}

/// First zone of a hostile standing at `ground` that a ray reaches, and how far away it is.
pub fn hit(body: &Body, ground: Vec3, yaw: f32, scale: f32, origin: Vec3, dir: Vec3) -> Option<(Zone, f32)> {
    let forward = Vec2::from_angle(std::f32::consts::FRAC_PI_2 - yaw);
    let at = |y: f32, z: f32| ground + Vec3::new(forward.x * z, y, forward.y * z) * scale;
    let [hy, hz, hr] = body.head;
    let [y0, z0, y1, z1, tr] = body.torso;
    let [hip, lr] = body.legs;
    let head = enter_capsule(origin, dir, at(hy, hz), at(hy, hz), hr * scale).map(|t| (Zone::Head, t));
    let torso = enter_capsule(origin, dir, at(y0, z0), at(y1, z1), tr * scale).map(|t| (Zone::Torso, t));
    let (heel, thigh) = if body.trails { (at(lr, -hip), at(lr, -0.15)) } else { (at(lr.min(hip * 0.5), 0.0), at(hip - lr * 0.5, 0.0)) };
    let legs = enter_capsule(origin, dir, heel, thigh, lr * scale).map(|t| (Zone::Legs, t));
    let nearest = [torso, legs].into_iter().flatten().min_by(|a, b| a.1.total_cmp(&b.1));
    match (head, nearest) {
        // The volumes overlap at the neck: the head wins unless the body is clearly in front.
        (Some(h), Some(b)) if b.1 < h.1 - 0.45 * scale => Some(b),
        (Some(h), _) => Some(h),
        (None, b) => b,
    }
}

/// Point of a zone to aim at.
pub fn aim_point(body: &Body, ground: Vec3, yaw: f32, scale: f32, zone: Zone) -> Vec3 {
    let (y, z) = match zone {
        Zone::Head => (body.head[0], body.head[1]),
        Zone::Torso => ((body.torso[0] + body.torso[2]) * 0.5, (body.torso[1] + body.torso[3]) * 0.5),
        Zone::Legs if body.trails => (body.legs[1], -body.legs[0] * 0.6),
        Zone::Legs => (body.legs[0] * 0.5, 0.0),
    };
    ground + Vec3::new(yaw.sin() * z, y, yaw.cos() * z) * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_that_is_on_top_of_the_shooter_is_hit() {
        let (a, b) = (Vec3::ZERO, Vec3::Y * 2.0);
        for way in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z] {
            assert_eq!(enter_capsule(Vec3::new(0.5, 1.6, 0.0), way, a, b, 1.0), Some(0.0));
        }
        assert_eq!(enter_capsule(Vec3::new(1.5, 1.6, 0.0), Vec3::X, a, b, 1.0), None);
        assert!(enter_capsule(Vec3::new(1.5, 1.6, 0.0), Vec3::NEG_X, a, b, 1.0).is_some_and(|t| (t - 0.5).abs() < 1e-4));
    }

    const KINDS: [ZombieKind; 20] = [
        ZombieKind::Shambler, ZombieKind::Runner, ZombieKind::Brute, ZombieKind::Warrior, ZombieKind::Raptor, ZombieKind::Rex,
        ZombieKind::Squid, ZombieKind::Android, ZombieKind::Juggernaut, ZombieKind::Sentinel, ZombieKind::Walker,
        ZombieKind::Scarab, ZombieKind::Mantis, ZombieKind::Worm, ZombieKind::Tyrant, ZombieKind::Queen,
        ZombieKind::Amalgam, ZombieKind::Sower, ZombieKind::Harpy, ZombieKind::Lurker,
    ];

    #[test]
    fn aiming_at_a_zone_hits_that_zone_from_the_front() {
        for map in [MapId::EarthOutpost, MapId::AlienHive] {
            for kind in KINDS {
                let b = body(map, kind);
                for yaw in [0.0_f32, 1.1, -2.6] {
                    let ground = Vec3::new(3.0, 0.4, -7.0);
                    let origin = ground + Vec3::new(yaw.sin(), 0.0, yaw.cos()) * 12.0 + Vec3::Y * 1.5;
                    for zone in [Zone::Head, Zone::Torso, Zone::Legs] {
                        let dir = (aim_point(&b, ground, yaw, 1.0, zone) - origin).normalize();
                        let (got, t) = hit(&b, ground, yaw, 1.0, origin, dir).unwrap_or_else(|| panic!("{kind:?} {zone:?} missed"));
                        // The head of a crouched beast covers its chest from the front.
                        let covered = zone == Zone::Torso && got == Zone::Head;
                        assert!(got == zone || covered, "{map:?} {kind:?} {zone:?} -> {got:?}");
                        assert!((8.0..13.0).contains(&t));
                    }
                }
            }
        }
    }

    #[test]
    fn shots_over_the_head_and_beside_the_body_miss() {
        let b = body(MapId::EarthOutpost, ZombieKind::Shambler);
        let shoot = |x: f32, y: f32| hit(&b, Vec3::ZERO, 0.0, 1.0, Vec3::new(x, y, 10.0), Vec3::NEG_Z);
        assert_eq!(shoot(0.0, 1.95), None);
        assert_eq!(shoot(0.6, 1.2), None);
        assert_eq!(shoot(0.0, 1.6).unwrap().0, Zone::Head);
        assert_eq!(shoot(0.0, 0.3).unwrap().0, Zone::Legs);
        // Behind the shooter.
        assert_eq!(hit(&b, Vec3::ZERO, 0.0, 1.0, Vec3::new(0.0, 1.2, 10.0), Vec3::Z), None);
    }

    #[test]
    fn head_hurts_more_and_legs_less() {
        assert!(Zone::Head.damage() > Zone::Torso.damage() && Zone::Legs.damage() < Zone::Torso.damage());
    }
}
