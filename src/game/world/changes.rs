//! What changed in the shape of the map: a wall that fell, a crater, a car that stopped. Whoever keeps something that
//! depends on it, like a place behind cover, reads what is new since the last time.

use glam::Vec2;

const KEPT: usize = 16;

/// The last places that changed, without allocations.
#[derive(Copy, Clone, Debug)]
pub struct Changes {
    areas: [(Vec2, Vec2); KEPT],
    /// How many there have been.
    count: u32,
}

impl Default for Changes {
    fn default() -> Self {
        Self { areas: [(Vec2::ZERO, Vec2::ZERO); KEPT], count: 0 }
    }
}

impl Changes {
    pub fn note(&mut self, lo: Vec2, hi: Vec2) {
        self.areas[self.count as usize % KEPT] = (lo, hi);
        self.count = self.count.wrapping_add(1);
    }

    /// Calls `f` with what changed after `seen`, which moves on. With more than what is kept, one area that is everywhere.
    pub fn since(&self, seen: &mut u32, mut f: impl FnMut(Vec2, Vec2)) {
        let from = std::mem::replace(seen, self.count);
        if from > self.count || self.count - from > KEPT as u32 {
            // Another map, or too much at once
            return f(Vec2::NEG_INFINITY, Vec2::INFINITY);
        }
        (from..self.count).for_each(|k| {
            let (lo, hi) = self.areas[k as usize % KEPT];
            f(lo, hi);
        });
    }
}

#[test]
fn everybody_reads_each_change_once() {
    let (mut c, mut seen, mut n) = (Changes::default(), 0, 0);
    c.note(Vec2::ZERO, Vec2::ONE);
    c.note(Vec2::ONE, Vec2::ONE * 2.0);
    c.since(&mut seen, |lo, hi| n += u32::from(hi - lo == Vec2::ONE));
    c.since(&mut seen, |_, _| n += 100);
    assert_eq!(n, 2);
    (0..40).for_each(|_| c.note(Vec2::ZERO, Vec2::ONE));
    let mut all = Vec::new();
    c.since(&mut seen, |lo, _| all.push(lo));
    assert_eq!(all, [Vec2::NEG_INFINITY]);
}
