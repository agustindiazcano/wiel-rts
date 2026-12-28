//! Way along the roadways of BIG CITY, for vehicles under orders. The paths of the soldiers cut
//! across the sidewalks, between parked cars, where nothing with wheels fits.

use glam::Vec2;

use crate::game::models::bigcity::{block_at, sides, BLOCK, BLOCKS, HALF, HIGHWAY};

/// Crossings along each axis.
const N: usize = BLOCKS as usize + 1;
/// Half size of a crossing.
const CROSSING: f32 = 11.0;
/// How far ahead it aims.
const AHEAD: f32 = 14.0;
/// Meters it would rather drive than turn around in the street, for each meter of its length: a bus
/// goes around the block.
const TURN_AROUND: f32 = 12.0;
/// From here on there is only the last stretch, which may leave the road.
const ARRIVAL: f32 = 16.0;

pub type Node = (usize, usize);

/// The last stretch of the highway to the beach is only its ramp: nobody goes along the ground.
pub const RAMP: (Node, Node) = ((HIGHWAY.0 as usize, 29), (HIGHWAY.0 as usize, 30));

fn is_ramp(a: Node, b: Node) -> bool {
    (a, b) == RAMP || (b, a) == RAMP
}

pub fn point(n: Node) -> Vec2 {
    Vec2::new(n.0 as f32, n.1 as f32) * BLOCK - HALF
}

/// The stretch of road between two crossings that is closest to `p`.
fn stretch(p: Vec2) -> Option<(Node, Node)> {
    let (ix, iz) = block_at(p.x, p.y);
    let (ix, iz) = (ix.clamp(0, BLOCKS - 1), iz.clamp(0, BLOCKS - 1));
    let (x, z) = (ix as usize, iz as usize);
    let (low, high) = (point((x, z)), point((x + 1, z + 1)));
    let ways = [
        (p.x - low.x, (x, z), (x, z + 1)),
        (high.x - p.x, (x + 1, z), (x + 1, z + 1)),
        (p.y - low.y, (x, z), (x + 1, z)),
        (high.y - p.y, (x, z + 1), (x + 1, z + 1)),
    ];
    let roads = sides(ix, iz);
    let edge = [ix == 0, ix == BLOCKS - 1, iz == 0, iz == BLOCKS - 1];
    (0..4).filter(|&k| roads[k].road() > 0.0 && !edge[k] && !is_ramp(ways[k].1, ways[k].2)).min_by(|&a, &b| ways[a].0.total_cmp(&ways[b].0)).map(|k| (ways[k].1, ways[k].2))
}

/// Roads of a crossing: -X, +X, -Z and +Z, with their half width; 0 where there is none.
type Arms = [f32; 4];

/// The plan never changes and the traffic asks for it all the time.
static PLAN: std::sync::OnceLock<Vec<[Arms; N]>> = std::sync::OnceLock::new();

fn arms(n: Node) -> &'static Arms {
    let plan = PLAN.get_or_init(|| {
        let mut plan = vec![[[0.0; 4]; N]; N];
        for (x, column) in plan.iter_mut().enumerate() {
            for (z, arms) in column.iter_mut().enumerate() {
                for m in survey((x, z)) {
                    arms[arm((x, z), m)] = measure((x, z), m);
                }
            }
        }
        plan
    });
    &plan[n.0][n.1]
}

/// Which arm of `n` goes to its neighbour `m`.
fn arm(n: Node, m: Node) -> usize {
    if m.0 != n.0 { (m.0 > n.0) as usize } else { 2 + (m.1 > n.1) as usize }
}

/// Neighbours of a crossing along the roads.
pub fn neighbours(n: Node) -> impl Iterator<Item = Node> {
    let a = arms(n);
    let to = [(n.0.wrapping_sub(1), n.1), (n.0 + 1, n.1), (n.0, n.1.wrapping_sub(1)), (n.0, n.1 + 1)];
    (0..4).filter(|&k| a[k] > 0.0).map(move |k| to[k])
}

/// Half width of the road between two neighbours.
pub fn width(a: Node, b: Node) -> f32 {
    arms(a)[arm(a, b)]
}

fn survey(n: Node) -> impl Iterator<Item = Node> {
    let (x, z) = (n.0 as i32, n.1 as i32);
    // Each road belongs to a block: the one on its far side, or the last one at the edge of the city.
    let road = |a: (i32, i32), along_x: bool| {
        // Barriers close the streets around the city.
        if if along_x { a.1 == 0 || a.1 == BLOCKS } else { a.0 == 0 || a.0 == BLOCKS } {
            return false;
        }
        let (ix, iz) = (a.0.min(BLOCKS - 1), a.1.min(BLOCKS - 1));
        let s = sides(ix, iz);
        let side = if along_x { if a.1 > iz { s[3] } else { s[2] } } else if a.0 > ix { s[1] } else { s[0] };
        side.road() > 0.0
    };
    [
        (x > 0 && road((x - 1, z), true)).then(|| (n.0 - 1, n.1)),
        (x < BLOCKS && road((x, z), true)).then(|| (n.0 + 1, n.1)),
        (z > 0 && road((x, z - 1), false)).then(|| (n.0, n.1 - 1)),
        (z < BLOCKS && road((x, z), false)).then(|| (n.0, n.1 + 1)),
    ]
    .into_iter()
    .flatten()
    .filter(move |&m| !is_ramp(n, m))
}

fn measure(a: Node, b: Node) -> f32 {
    let (x, z) = (a.0.min(b.0) as i32, a.1.min(b.1) as i32);
    let (ix, iz) = (x.min(BLOCKS - 1), z.min(BLOCKS - 1));
    let s = sides(ix, iz);
    if a.1 == b.1 { s[if z > iz { 3 } else { 2 }] } else { s[if x > ix { 1 } else { 0 }] }.road()
}

/// Half size of the crossing `n` along the road between `a` and `b`: what the other street takes.
pub fn road_half(n: Node, a: Node, b: Node) -> f32 {
    let arms = arms(n);
    if a.1 == b.1 { arms[2].max(arms[3]).max(7.0) } else { arms[0].max(arms[1]).max(7.0) }
}

/// `p` moved to the middle of its stretch.
fn on_road(p: Vec2, s: (Node, Node)) -> Vec2 {
    let (a, b) = (point(s.0), point(s.1));
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    a.lerp(b, t)
}

/// From the middle of a road to the lane of who goes along `way`.
fn keep_right(way: Vec2, half: f32) -> Vec2 {
    let d = way.normalize_or_zero();
    Vec2::new(-d.y, d.x) * crate::game::traffic::lane(half)
}

/// Where a vehicle at `from`, `length` meters long, that looks to `nose` has to aim to reach `goal` by the streets. None
/// when it is close enough to go straight there.
pub fn aim(from: Vec2, nose: Vec2, length: f32, goal: Vec2) -> Option<Vec2> {
    if from.distance(goal) < ARRIVAL {
        return None;
    }
    let (here, there) = (stretch(from)?, stretch(goal)?);
    let stop = on_road(goal, there);
    if from.distance(stop) < ARRIVAL * 0.6 {
        return None;
    }
    let toward = |to: Vec2| {
        let at = on_road(from, here);
        at + (to - at).clamp_length_max(AHEAD) + keep_right(to - at, width(here.0, here.1))
    };
    if here == there {
        // Next to it: the rest is off the road.
        return (on_road(from, here).distance(stop) > ARRIVAL * 0.5).then(|| toward(stop));
    }

    // Distance to the goal from every crossing
    let mut cost = [[f32::MAX; N]; N];
    let mut queue = [(0usize, 0usize); N * N * 4];
    let (mut head, mut tail) = (0, 0);
    for n in [there.0, there.1] {
        cost[n.0][n.1] = point(n).distance(stop);
        queue[tail] = n;
        tail += 1;
    }
    while head < tail {
        let n = queue[head];
        head += 1;
        let next = cost[n.0][n.1] + BLOCK;
        for m in neighbours(n) {
            if next < cost[m.0][m.1] && tail < queue.len() {
                cost[m.0][m.1] = next;
                queue[tail] = m;
                tail += 1;
            }
        }
    }

    // In a crossing: into the street that follows
    let near = if point(here.0).distance_squared(from) < point(here.1).distance_squared(from) { here.0 } else { here.1 };
    let gap = (from - point(near)).abs();
    let back = |to: Vec2| if nose.dot((to - from).normalize_or_zero()) < -0.5 { TURN_AROUND * length } else { 0.0 };
    if gap.max_element() < CROSSING {
        let at = point(near);
        let last = (near == there.0 || near == there.1).then_some(stop);
        let ways = neighbours(near).filter(|m| cost[m.0][m.1] < f32::MAX).map(|m| (BLOCK + cost[m.0][m.1], point(m)));
        let best = ways.chain(last.map(|s| (at.distance(s), s))).min_by(|a, b| (a.0 + back(a.1)).total_cmp(&(b.0 + back(b.1))))?;
        return Some(at + (best.1 - at).clamp_length_max(AHEAD) + keep_right(best.1 - at, 7.0));
    }
    let to = |n: Node| cost[n.0][n.1] + from.distance(point(n)) + back(point(n));
    let next = if to(here.0) < to(here.1) { here.0 } else { here.1 };
    (cost[next.0][next.1] < f32::MAX).then(|| toward(point(next)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_crossing_leads_to_every_other() {
        for (k, goal) in [(0, Vec2::new(300.0, 250.0)), (1, Vec2::new(-390.0, -660.0)), (2, Vec2::new(200.0, -30.0))] {
            // The ones inside the park have no road
            for x in (1..N - 1).step_by(3) {
                for z in (1..N - 1).step_by(3) {
                    if neighbours((x, z)).next().is_none() {
                        continue;
                    }
                    let mut at = point((x, z)) * 0.97;
                    let mut nose = Vec2::Y;
                    for _ in 0..2400 {
                        let Some(to) = aim(at, nose, 4.5, goal) else { break };
                        nose = (to - at).normalize_or(nose);
                        at += nose * 2.0;
                    }
                    assert!(aim(at, nose, 4.5, goal).is_none(), "goal {k}: from {:?} it ended at {at}", (x, z));
                    assert!(at.distance(goal) < 56.0, "goal {k}: from {:?} it stopped at {at}", (x, z));
                }
            }
        }
    }
}
