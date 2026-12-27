//! Pick a nearby voice without building a temporary list or advancing gameplay RNG.

use glam::{Vec2, Vec3};
use crate::game::{Game, models::terrain_height};

pub(super) fn speaker(game: &Game, listener: Vec3, seed: u32) -> Option<(Vec3, bool, bool, bool)> {
    let mut choice = None;
    let mut best = 0;
    let mut random = seed;
    let candidates = game.civilians.list.iter().filter_map(|c| c.voice())
        .chain(game.crowd.list.iter().filter_map(|p| p.voice()))
        .chain(game.beach.voices())
        .chain(game.crew.list.iter().filter_map(|h| h.voice()));
    let ear = Vec2::new(listener.x, listener.z);
    for (p, female, afraid, scientist) in candidates {
        if ear.distance_squared(p) > 26.0 * 26.0 { continue; }
        let at = Vec3::new(p.x, terrain_height(p.x, p.y) + 1.55, p.y);
        if listener.distance_squared(at) > 26.0 * 26.0 { continue; }
        random = random.wrapping_mul(1664525).wrapping_add(1013904223);
        let rank = (random >> 1) | ((afraid as u32) << 31);
        if rank >= best {
            choice = Some((at, female, afraid, scientist));
            best = rank;
        }
    }
    choice
}
