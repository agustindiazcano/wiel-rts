//! Zero-allocation 8-direction Context Steering (Andrew Fray, *Game AI Pro 2*).
//!
//! Replaces brittle vector blending for agile predators and tactical hostiles: evaluates an
//! 8-direction Interest map (assigned flow-field/flank direction + lateral arc) minus a Danger
//! map (walls, active gunfire lanes, player sight cones, corpse killzones, and crowded packmates)
//! entirely on the stack.

use glam::Vec2;

use crate::game::tactics_grid::TacticalGrid;

const DIRS: [Vec2; 8] = [
    Vec2::new(1.0, 0.0),
    Vec2::new(0.707_106_77, 0.707_106_77),
    Vec2::new(0.0, 1.0),
    Vec2::new(-0.707_106_77, 0.707_106_77),
    Vec2::new(-1.0, 0.0),
    Vec2::new(-0.707_106_77, -0.707_106_77),
    Vec2::new(0.0, -1.0),
    Vec2::new(0.707_106_77, -0.707_106_77),
];

/// Evaluates an 8-direction Interest vs. Danger ring and returns a smooth unit steering vector.
///
/// - `goal_dir`: desired direction from weighted flow field (`prey_flank_l/r`).
/// - `to_target`: unit vector toward current prey target.
/// - `dist`: distance to prey in meters.
/// - `flank_side`: `-1` (left pincer), `+1` (right pincer), or `0` (frontal).
/// - `crowd_push`: soft dispersion vector away from nearby packmates (`Vec2::ZERO` if isolated).
/// - `is_blocked`: wall/obstacle test on `Nav`.
#[allow(clippy::too_many_arguments)]
pub fn context_steer<F: Fn(Vec2) -> bool>(
    pos: Vec2,
    goal_dir: Vec2,
    to_target: Vec2,
    dist: f32,
    flank_side: i8,
    crowd_push: Vec2,
    tactical: &TacticalGrid,
    is_blocked: F,
) -> Vec2 {
    let want = goal_dir.normalize_or(to_target);
    let perp = to_target.perp() * (flank_side as f32);
    // Keep wide flanking arc between 7 m and 28 m, tightening smoothly into the strike.
    let arc_weight = if flank_side != 0 && dist > 6.5 {
        (((dist - 6.5) / 10.0).clamp(0.15, 1.0)) * 0.48
    } else {
        0.0
    };
    let probe_dist = dist.min(3.2).max(1.8);
    // Sample threat just past one 4 m TacticalGrid cell so left/right flank probes see adjacent lanes.
    let threat_probe = dist.min(4.5).max(2.5);

    let mut scores = [0.0f32; 8];
    let mut best = f32::NEG_INFINITY;
    for (k, &dir) in DIRS.iter().enumerate() {
        let probe = pos + dir * probe_dist;
        if is_blocked(probe) || is_blocked(pos + dir * 1.1) {
            scores[k] = -10.0;
            continue;
        }
        // Interest: alignment with weighted flow field + assigned pincer side arc.
        let mut interest = dir.dot(want).max(-0.2) * 1.0 + dir.dot(perp).max(0.0) * arc_weight;
        if crowd_push.length_squared() > 0.01 {
            interest += dir.dot(crowd_push.normalize_or_zero()).max(0.0) * 0.42;
        }
        // Danger: active gunfire lanes, player sight cone, and recent corpse clusters.
        let t_pos = pos + dir * threat_probe;
        let fire = tactical.fire_at(t_pos) as f32 / 255.0;
        let sight = tactical.sight_at(t_pos) as f32 / 255.0;
        let death = tactical.death_at(t_pos) as f32 / 255.0;
        // Scale down sight avoidance at very close melee range so the alien finishes the kill.
        let close_fade = ((dist - 4.5) / 6.0).clamp(0.15, 1.0);
        let danger = (fire * 1.45 + sight * 0.85 + death * 0.65) * close_fade;
        let s = interest - danger;
        scores[k] = s;
        if s > best {
            best = s;
        }
    }

    // Blend directions within 0.35 of the peak for smooth, jitter-free curves.
    let mut sum = Vec2::ZERO;
    let floor = best - 0.35;
    for (k, &s) in scores.iter().enumerate() {
        if s > floor && s > -5.0 {
            let w = (s - floor) + 0.05;
            sum += DIRS[k] * w;
        }
    }
    sum.normalize_or(want)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tactics_grid::Viewer;

    #[test]
    fn context_steer_curves_around_fire_and_sight_cone() {
        let mut grid = TacticalGrid::default();
        grid.rebuild(Vec2::ZERO, 120.0);
        // Align along the center of a 4 m cell (x = 2.0) so left and right adjacent cells are symmetric.
        grid.stamp_fire(Vec2::new(2.0, 0.0), Vec2::new(2.0, 20.0), 200);
        grid.refresh_sight(&[Viewer { pos: Vec2::new(2.0, 0.0), forward: Vec2::Y, range: 28.0, cos_half: 0.55 }]);
        let pos = Vec2::new(2.0, 14.0);
        let to_target = Vec2::new(0.0, -1.0);
        let out_l = context_steer(pos, to_target, to_target, 14.0, -1, Vec2::ZERO, &grid, |_| false);
        let out_r = context_steer(pos, to_target, to_target, 14.0, 1, Vec2::ZERO, &grid, |_| false);
        assert!(out_l.x.abs() > 0.35, "left flanker should steer off fire lane, got {out_l:?}");
        assert!(out_r.x.abs() > 0.35, "right flanker should steer off fire lane, got {out_r:?}");
        assert!(out_l.x * out_r.x < 0.0, "left & right flankers should split opposite sides: L={out_l:?} R={out_r:?}");
    }
}
