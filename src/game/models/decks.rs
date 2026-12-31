//! What people and wheels go over on the maps made in the editor: bridges and piers. While the map is played,
//! `terrain_height` counts them, so feet, wheels, paths and bullets need nothing else; nobody goes under one.
//! While it is edited there are none, and what is placed stands on the ground itself.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use glam::Vec2;

/// A deck in the space of its model. It goes along z and is the same on both sides of the middle.
pub struct Deck {
    /// Half of the part between the rails.
    pub half: f32,
    /// Distance to the middle, and height there.
    pub line: &'static [(f32, f32)],
}

/// Shorter drops than this are steps.
const STEP: f32 = 0.6;
/// Width of the border where nobody stands, at both sides of the edge.
const RAIL: f32 = 0.35;
const MOST: usize = 96;
const POINTS: usize = 5;
const NUMBERS: usize = 6 + POINTS * 2;

/// Copy that anybody reads without a lock. Each deck: middle, sine and cosine, half width, how many points, and the points.
struct Decks {
    count: AtomicU32,
    top: AtomicU32,
    numbers: [[AtomicU32; NUMBERS]; MOST],
}

impl Decks {
    const fn new() -> Self {
        Self { count: AtomicU32::new(0), top: AtomicU32::new(0), numbers: [const { [const { AtomicU32::new(0) }; NUMBERS] }; MOST] }
    }
}

#[cfg(not(test))]
fn decks() -> &'static Decks {
    static ALL: Decks = Decks::new();
    &ALL
}

// Tests run in parallel: each thread has its own.
#[cfg(test)]
fn decks() -> &'static Decks {
    thread_local!(static OWN: &'static Decks = Box::leak(Box::new(Decks::new())));
    OWN.with(|d| *d)
}

pub fn clear() {
    decks().count.store(0, Relaxed);
}

/// Puts `deck` in the world, `scale` times its size. The ones over `MOST` are only drawn.
pub fn lay(deck: &Deck, at: Vec2, base: f32, yaw: f32, scale: f32) {
    let d = decks();
    let k = d.count.load(Relaxed) as usize;
    if k >= MOST {
        return;
    }
    let (sin, cos) = yaw.sin_cos();
    let line = &deck.line[..deck.line.len().min(POINTS)];
    let head = [at.x, at.y, sin, cos, deck.half * scale, line.len() as f32];
    let points = line.iter().flat_map(|&(far, h)| [far * scale, base + h * scale]);
    head.into_iter().chain(points).zip(&d.numbers[k]).for_each(|(v, n)| n.store(v.to_bits(), Relaxed));
    let top = line.iter().map(|p| base + p.1 * scale).fold(if k == 0 { f32::MIN } else { f32::from_bits(d.top.load(Relaxed)) }, f32::max);
    d.top.store(top.to_bits(), Relaxed);
    d.count.store(k as u32 + 1, Relaxed);
}

/// Highest point of them all.
pub fn top() -> Option<f32> {
    let d = decks();
    (d.count.load(Relaxed) > 0).then(|| f32::from_bits(d.top.load(Relaxed)) + 0.01)
}

/// For each deck at less than `margin`: its height there, and how far inside of its border the point is, negative outside.
fn around(x: f32, z: f32, margin: f32, mut f: impl FnMut(f32, f32)) {
    let d = decks();
    for n in &d.numbers[..d.count.load(Relaxed) as usize] {
        let get = |i: usize| f32::from_bits(n[i].load(Relaxed));
        let (dx, dz, sin, cos) = (x - get(0), z - get(1), get(2), get(3));
        let points = get(5) as usize;
        let end = get(6 + (points - 1) * 2);
        let (across, along) = ((dx * cos - dz * sin).abs(), (dx * sin + dz * cos).abs());
        let inside = (get(4) - across).min(end - along);
        if inside < -margin {
            continue;
        }
        let mut height = get(7 + (points - 1) * 2);
        for i in 1..points {
            let (a, b) = (get(4 + i * 2), get(6 + i * 2));
            if along <= b {
                let (ha, hb) = (get(5 + i * 2), get(7 + i * 2));
                height = ha + (hb - ha) * (along - a) / (b - a).max(1e-3);
                break;
            }
        }
        f(height, inside);
    }
}

/// Height at a point where the ground is at `ground`.
#[inline]
pub fn raise(ground: f32, x: f32, z: f32) -> f32 {
    if decks().count.load(Relaxed) == 0 {
        return ground;
    }
    let mut top = ground;
    around(x, z, 0.0, |h, inside| if inside >= 0.0 { top = top.max(h) });
    top
}

/// Whether a tuft of grass that is `wide` meters to each side would come out through the planks.
pub fn covers(p: Vec2, wide: f32) -> bool {
    let mut found = false;
    around(p.x, p.y, wide, |_, _| found = true);
    found
}

/// Same footprint check against a single deck prop (used while editing, when `decks` is cleared).
pub fn covers_prop(deck: &Deck, at: Vec2, yaw: f32, scale: f32, p: Vec2, wide: f32) -> bool {
    let Some(&(end, _)) = deck.line.last() else { return false };
    let (sin, cos) = yaw.sin_cos();
    let (dx, dz) = (p.x - at.x, p.y - at.y);
    let (across, along) = ((dx * cos - dz * sin).abs(), (dx * sin + dz * cos).abs());
    (deck.half * scale - across).min(end * scale - along) >= -wide
}

/// Whether somebody can stand there because of a deck, or cannot because of its border. `None`: the ground decides.
pub fn footing(ground: f32, p: Vec2) -> Option<bool> {
    let mut found = None;
    around(p.x, p.y, RAIL, |h, inside| {
        // The land covers it, or meets it: that is how one gets on
        if h - ground < STEP {
            if inside >= 0.0 && ground < h {
                found = Some(true);
            }
        } else if inside >= RAIL {
            found = Some(true);
        } else if found != Some(true) {
            found = Some(false);
        }
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Deck = Deck { half: 2.0, line: &[(0.0, 2.0), (4.0, 2.0), (6.0, 1.0)] };

    #[test]
    fn a_deck_turns_grows_and_has_borders() {
        lay(&PLAIN, Vec2::new(10.0, 0.0), 0.0, std::f32::consts::FRAC_PI_2, 2.0);
        // Along x now, twice as long and as high
        assert!((raise(-3.0, 10.0, 0.0) - 4.0).abs() < 1e-3);
        assert!((raise(-3.0, 0.0, 3.0) - 3.0).abs() < 1e-3);
        assert_eq!((raise(-3.0, 10.0, 4.5), raise(9.0, 10.0, 0.0), raise(-3.0, 23.0, 0.0)), (-3.0, 9.0, -3.0));
        assert_eq!(footing(-3.0, Vec2::new(10.0, 0.0)), Some(true));
        assert_eq!((footing(-3.0, Vec2::new(10.0, 3.9)), footing(-3.0, Vec2::new(10.0, 4.2)), footing(-3.0, Vec2::new(10.0, 6.0))), (Some(false), Some(false), None));
        assert!(covers(Vec2::new(10.0, 4.5), 0.8) && !covers(Vec2::new(10.0, 6.0), 0.8));
        assert!((top().unwrap() - 4.01).abs() < 1e-3);
        clear();
        assert_eq!((raise(-3.0, 10.0, 0.0), top()), (-3.0, None));
    }

    #[test]
    fn there_is_a_most() {
        (0..MOST + 5).for_each(|k| lay(&PLAIN, Vec2::new(k as f32 * 20.0, 0.0), 0.0, 0.0, 1.0));
        assert_eq!(raise(-1.0, MOST as f32 * 20.0, 0.0), -1.0);
        assert_eq!(raise(-1.0, (MOST - 1) as f32 * 20.0, 0.0), 2.0);
    }

    /// A river splits a map in two. With a bridge there is a way, also after the map is edited again.
    #[test]
    fn a_bridge_is_the_way_over_a_river() {
        use crate::game::custom::{Ground, Recipe, Shape, Size};
        use crate::game::{editor::palette::kit, models::terrain_height, Game};
        let mut game = Game::new(1280.0, 720.0);
        let dir = std::env::temp_dir().join(format!("wiel_decks_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        game.use_map_folder(dir.clone());
        game.create_made(0, Recipe { size: Size::Small, shape: Shape::Flat, ground: Ground::Grass, seed: 1 });
        game.world.reshape(&mut Vec::new(), None, |land| {
            let river = land.whole();
            land.alter(river, |p, h, g| (if p.x.abs() < 4.0 { -4.0 } else { h }, g));
        });
        let (west, east) = (Vec2::new(-20.0, 0.0), Vec2::new(20.0, 0.0));
        game.leave_editor();
        assert_eq!(game.nav.cut_off([west].into_iter(), east), 1);
        for (name, height) in [("bridge_wood", 1.95), ("bridge_stone", 2.6)] {
            assert!(game.enter_editor());
            let (editor, world) = (&mut game.editor, &mut game.world);
            editor.add(world, kit(name).unwrap(), Vec2::ZERO, std::f32::consts::FRAC_PI_2, 1.0);
            assert!((terrain_height(0.0, 0.0) + 4.0).abs() < 0.1, "there are no decks while the map is edited");
            game.leave_editor();
            assert!((terrain_height(0.0, 0.0) - height).abs() < 0.01, "{name}");
            assert_eq!(game.nav.cut_off([west].into_iter(), east), 0, "{name}");
            // On foot from end to end, without steps nor falls
            let mut feet = terrain_height(-12.0, 0.0);
            for k in 0..240 {
                let x = -12.0 + k as f32 * 0.1;
                assert!(game.world.resolve_circle(Vec2::new(x, 0.0), 0.4).distance(Vec2::new(x, 0.0)) < 0.05, "{name} at {x}");
                let now = terrain_height(x, 0.0);
                assert!((now - feet).abs() < 0.35, "{name} at {x}: from {feet} to {now}");
                feet = now;
            }
            let fallen = game.world.resolve_circle(Vec2::new(0.0, 2.9), 0.4);
            assert!(fallen.y < 2.2, "the rail holds: {fallen}");
            assert!(game.enter_editor());
            game.editor.undo(&mut game.world);
            game.leave_editor();
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
