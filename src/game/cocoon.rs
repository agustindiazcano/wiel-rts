//! Wounded marine abduction, feeding, and alien cocooning with hatching eggs.
//!
//! - Organic zombies and beasts can drag downed marines away from the squad and feed on them to heal.
//! - Xenomorphs on hive maps abduct downed marines to a hive cocoon zone, encase them in resin with
//!   alien eggs beside them, and hatch a new Xenomorph if the squad does not rescue them in time.

use glam::{Mat4, Quat, Vec2, Vec3};

use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::allies::{AllyManager, Vital};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::terrain_height;
use crate::game::squad::Say;
use crate::game::world::World;
use crate::game::zombie::{bodies, ZombieKind, ZombieManager};

/// Seconds before an alien egg beside a cocooned marine hatches a new Xenomorph.
pub const HATCH_TIME: f32 = 22.0;
/// Distance from the player or a standing marine that breaks open a cocoon to free the victim.
const FREE_REACH: f32 = 2.8;
/// Distance from a downed marine at which a creature decides to drag them.
const XENO_GRAB_SCAN: f32 = 14.0;
const BEAST_GRAB_SCAN: f32 = 9.0;
const GRAB_REACH: f32 = 1.6;
/// Dragging speeds (m/s).
const XENO_DRAG_SPEED: f32 = 2.9;
const BEAST_DRAG_SPEED: f32 = 2.2;

#[derive(Copy, Clone, Debug)]
pub struct Cocoon {
    pub ally_pos: Vec2,
    pub hatch_left: f32,
}

#[derive(Default)]
pub struct CocoonManager {
    pub list: Vec<Cocoon>,
}

/// Returns the hive/cocoon destination on Xenomorph maps, if applicable.
pub fn hive_zone(world: &World) -> Option<Vec2> {
    if !matches!(world.map_id, MapId::AlienHive | MapId::XenomorphPrime | MapId::Refinery | MapId::Terraformation | MapId::HiveWorld) {
        return None;
    }
    // Prefer an existing AlienHiveSpire or AlienEgg prop away from the center, offset clear of its collider.
    let prop = world
        .props
        .iter()
        .filter(|p| matches!(p.mesh, MeshId::AlienHiveSpire | MeshId::AlienEgg))
        .map(|p| Vec2::new(p.center.x, p.center.z))
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
        .map(|p| world.resolve_circle(p - p.normalize_or(Vec2::Y) * 3.5, 1.2));
    Some(prop.unwrap_or_else(|| Vec2::new(0.0, world.arena_half_size * 0.55)))
}

impl CocoonManager {
    pub fn reset(&mut self) {
        self.list.clear();
    }

    /// Updates marine abduction, zombie/beast feeding on dragged marines, cocoon rescue, and egg hatching.
    pub fn update(
        &mut self,
        dt: f32,
        player_pos: Vec2,
        allies: &mut AllyManager,
        zombies: &mut ZombieManager,
        world: &World,
    ) {
        let hive = hive_zone(world);
        let n_allies = allies.allies.len();
        let n_z = zombies.slot_count();

        // Clear transient abduction markers on allies; re-populated by active abductors below.
        for a in &mut allies.allies {
            a.abducted_by = None;
        }

        // 1. Step active abductors and let eligible creatures grab unguarded downed marines.
        for i in 0..n_z {
            if !zombies.can_abduct(i) {
                zombies.clear_abduct(i);
                continue;
            }
            let z_pos = zombies.position(i);
            let is_xeno = zombies.is_xeno_at(i) && hive.is_some();

            // Validate existing abduction target.
            if let Some(a_idx) = zombies.abduct_target(i) {
                let valid = a_idx < n_allies
                    && matches!(allies.allies[a_idx].vital, Vital::Down(_))
                    && allies.allies[a_idx].carried.is_none()
                    && !allies.allies[a_idx].cocooned
                    && allies.allies[a_idx].seat.is_none();
                if !valid {
                    zombies.clear_abduct(i);
                    continue;
                }
                let ally_pos = allies.allies[a_idx].pos;
                let d = z_pos.distance(ally_pos);
                if d > GRAB_REACH + 0.9 {
                    // Walking over to grab the downed marine.
                    zombies.steer_abductor(i, ally_pos, if is_xeno { 4.2 } else { 3.2 }, dt, world);
                    allies.allies[a_idx].abducted_by = Some(i);
                    continue;
                }

                allies.allies[a_idx].abducted_by = Some(i);
                if is_xeno {
                    let nest = hive.unwrap();
                    if z_pos.distance(nest) < 5.5 {
                        // Reached the hive zone: cocoon the marine and lay alien eggs beside them!
                        allies.allies[a_idx].cocooned = true;
                        allies.allies[a_idx].abducted_by = None;
                        self.list.push(Cocoon { ally_pos: allies.allies[a_idx].pos, hatch_left: HATCH_TIME });
                        let role = allies.allies[a_idx].role;
                        allies.squad.say(role, Say::Cocooned);
                        zombies.clear_abduct(i);
                    } else {
                        zombies.steer_abductor(i, nest, XENO_DRAG_SPEED, dt, world);
                        let new_z = zombies.position(i);
                        let dragged = bodies::trail(new_z, ally_pos, bodies::ARM + bodies::TO_VEST * 0.7);
                        allies.allies[a_idx].pos = world.settle(dragged, 0.35, allies.allies[a_idx].feet().y);
                    }
                } else {
                    // Zombie or beast drags the wounded marine away from standing soldiers, then eats them to heal!
                    let safe_from = allies
                        .allies
                        .iter()
                        .filter(|a| a.is_up())
                        .map(|a| a.pos)
                        .chain(std::iter::once(player_pos))
                        .min_by(|a, b| a.distance_squared(z_pos).total_cmp(&b.distance_squared(z_pos)))
                        .unwrap_or(player_pos);
                    let dist_from_squad = z_pos.distance(safe_from);
                    if dist_from_squad < 7.5 {
                        let away = (z_pos - safe_from).normalize_or(Vec2::Y);
                        zombies.steer_abductor(i, z_pos + away * 5.0, BEAST_DRAG_SPEED, dt, world);
                        let new_z = zombies.position(i);
                        let dragged = bodies::trail(new_z, ally_pos, bodies::ARM + bodies::TO_VEST * 0.7);
                        allies.allies[a_idx].pos = world.settle(dragged, 0.35, allies.allies[a_idx].feet().y);
                    } else {
                        // Feed on the downed marine to heal!
                        zombies.feed_on_abducted(i, dt, 14.0 * dt);
                        allies.hurt(a_idx, 12.0 * dt);
                    }
                }
                continue;
            }

            // Not currently abducting: look for an unguarded downed marine nearby.
            let scan = if is_xeno { XENO_GRAB_SCAN } else { BEAST_GRAB_SCAN };
            let candidate = (0..n_allies)
                .filter(|&a_idx| {
                    let a = &allies.allies[a_idx];
                    matches!(a.vital, Vital::Down(_))
                        && a.carried.is_none()
                        && !a.cocooned
                        && a.abducted_by.is_none()
                        && a.seat.is_none()
                        && z_pos.distance(a.pos) < scan
                })
                .min_by(|&a, &b| allies.allies[a].pos.distance_squared(z_pos).total_cmp(&allies.allies[b].pos.distance_squared(z_pos)));
            if let Some(a_idx) = candidate {
                zombies.start_abduct(i, a_idx);
                allies.allies[a_idx].abducted_by = Some(i);
                let role = allies.allies[a_idx].role;
                allies.squad.say(role, Say::Abducted);
            }
        }

        // 2. Update active cocoons: rescue by player/allies or hatch a new Xenomorph when timer expires.
        let mut idx = 0;
        while idx < self.list.len() {
            let c_pos = self.list[idx].ally_pos;
            // Check if player or any standing ally reached the cocoon to cut the marine free.
            let freed = player_pos.distance(c_pos) < FREE_REACH
                || allies.allies.iter().any(|a| a.is_up() && a.pos.distance(c_pos) < FREE_REACH);
            if freed {
                for a in &mut allies.allies {
                    if a.cocooned && a.pos.distance(c_pos) < 3.5 {
                        a.cocooned = false;
                    }
                }
                self.list.swap_remove(idx);
                continue;
            }
            self.list[idx].hatch_left -= dt;
            if self.list[idx].hatch_left <= 0.0 {
                // Egg hatches into a fresh Xenomorph Runner and kills the cocooned marine!
                zombies.hatch_cocoon_xeno(c_pos, player_pos, ZombieKind::Runner);
                for a in &mut allies.allies {
                    if a.cocooned && a.pos.distance(c_pos) < 3.5 {
                        a.cocooned = false;
                        a.succumb();
                    }
                }
                self.list.swap_remove(idx);
                continue;
            }
            idx += 1;
        }
    }

    /// Renders resin cocoons and alien eggs around cocooned marines.
    pub fn render(&self, renderer: &mut Renderer) {
        for (k, c) in self.list.iter().enumerate() {
            let y = terrain_height(c.ally_pos.x, c.ally_pos.y);
            let base = Vec3::new(c.ally_pos.x, y, c.ally_pos.y);
            let pulse = 1.0 + (c.hatch_left * 3.0).sin() * 0.05;
            // Dark organic resin cocoon encasing the marine.
            let shell = Mat4::from_scale_rotation_translation(
                Vec3::new(1.15, 0.72, 1.55),
                Quat::from_rotation_y(k as f32 * 1.1),
                base + Vec3::Y * 0.18,
            );
            renderer.submit(MeshId::AlienEgg, InstanceRaw::new(shell, [0.16, 0.22, 0.18, 1.0]), base, 2.2);
            // Two pulsing alien eggs laid beside the cocoon.
            for (side, off) in [(-1.0, Vec2::new(0.95, 0.45)), (1.0, Vec2::new(-0.85, 0.65))] {
                let ep = c.ally_pos + off;
                let ey = terrain_height(ep.x, ep.y);
                let epos = Vec3::new(ep.x, ey, ep.y);
                let emat = Mat4::from_scale_rotation_translation(
                    Vec3::splat(0.75 * pulse),
                    Quat::from_rotation_y(side * 0.6),
                    epos,
                );
                renderer.submit(MeshId::AlienEgg, InstanceRaw::new(emat, [0.42, 0.56, 0.34, 1.0]), epos, 1.4);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::allies::Role;

    #[test]
    fn xenomorph_drags_downed_marine_to_hive_and_cocoons_them() {
        let world = World::generate(MapId::AlienHive);
        let mut zombies = ZombieManager::new();
        zombies.set_map(&world);
        zombies.to_spawn = 0;
        zombies.hold = true;
        let mut allies = AllyManager::new();
        allies.spawn_near(Role::Rifleman, Vec2::ZERO, &world);
        let hive = hive_zone(&world).unwrap();
        let start = world.resolve_circle(hive - hive.normalize_or(Vec2::X) * 7.0, 1.0);
        allies.allies[0].pos = start;
        allies.hurt(0, 500.0);
        assert!(matches!(allies.allies[0].vital, Vital::Down(_)));
        zombies.add(start + Vec2::new(1.0, 0.0), start, ZombieKind::Warrior);
        let mut cocoons = CocoonManager::default();
        for _ in 0..250 {
            cocoons.update(0.05, Vec2::new(-40.0, -40.0), &mut allies, &mut zombies, &world);
            if !cocoons.list.is_empty() {
                break;
            }
        }
        assert!(!cocoons.list.is_empty(), "xenomorph did not cocoon the downed marine");
        assert!(allies.allies[0].cocooned);
        // Player walking close rescues them and breaks the cocoon.
        let at = cocoons.list[0].ally_pos;
        cocoons.update(0.05, at, &mut allies, &mut zombies, &world);
        assert!(cocoons.list.is_empty() && !allies.allies[0].cocooned);
    }
}
