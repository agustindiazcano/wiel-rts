//! What battle changes in the ground: craters and holes in the ice. `terrain_height` asks here, so feet, wheels, bullets
//! and falling bodies meet the same surface that is drawn. Without any of it this costs one read of memory.

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};

use glam::Vec2;

use super::{craters, ice};

/// Tiles of fine ground at once. They share one mesh, whose indices have 16 bits.
pub const SLOTS: usize = 224;
/// Quads and nodes per side of a tile.
pub const QUADS: usize = 16;
pub const NODES: usize = QUADS + 1;
/// Tiles per side of the largest ground.
pub const MOST_SIDE: usize = 40;

const DUG: u32 = 1;
const BROKEN: u32 = 2;
const NO_MAP: u8 = u8::MAX;

/// Copy that anybody reads without a lock.
pub struct Relief {
    on: AtomicU32,
    /// Index in `craters::MAPS` of the ground that can be dug.
    map: AtomicU8,
    side: AtomicU32,
    tile: AtomicU32,
    /// Slot of each tile, plus one.
    slots: [AtomicU8; MOST_SIDE * MOST_SIDE],
    /// Meters over the untouched ground.
    change: [AtomicU32; SLOTS * NODES * NODES],
    holes: [AtomicU32; ice::SIDE * ice::SIDE / 32 + 1],
}

#[cfg(not(test))]
static RELIEF: Relief = Relief {
    on: AtomicU32::new(0),
    map: AtomicU8::new(NO_MAP),
    side: AtomicU32::new(0),
    tile: AtomicU32::new(0),
    slots: [const { AtomicU8::new(0) }; MOST_SIDE * MOST_SIDE],
    change: [const { AtomicU32::new(0) }; SLOTS * NODES * NODES],
    holes: [const { AtomicU32::new(0) }; ice::SIDE * ice::SIDE / 32 + 1],
};

#[cfg(not(test))]
#[inline(always)]
fn relief() -> &'static Relief {
    &RELIEF
}

// Tests run in parallel: each thread has its own craters.
#[cfg(test)]
fn relief() -> &'static Relief {
    thread_local!(static OWN: &'static Relief = {
        // Zeroed on the heap: it does not fit in the stack of a test.
        let zeros: Box<Relief> = unsafe { Box::<Relief>::new_zeroed().assume_init() };
        zeros.map.store(NO_MAP, Relaxed);
        Box::leak(zeros)
    });
    OWN.with(|r| *r)
}

/// Height of the ground at a point where it was `natural`.
#[inline]
pub fn bend(natural: f32, x: f32, z: f32) -> f32 {
    let r = relief();
    match r.on.load(Relaxed) {
        0 => natural,
        on => r.bent(on, natural, x, z),
    }
}

/// Whether something was dug or broken on this map.
#[inline]
pub fn any() -> bool {
    relief().on.load(Relaxed) != 0
}

/// Meters that the ground changed at a point: negative inside a crater, positive on its rim.
pub fn change(x: f32, z: f32) -> f32 {
    let r = relief();
    if r.on.load(Relaxed) & DUG == 0 { 0.0 } else { r.change_at(x, z) }
}

/// Whether there is open water at a point of the frozen lake.
#[inline]
pub fn is_hole(x: f32, z: f32) -> bool {
    let r = relief();
    r.on.load(Relaxed) & BROKEN != 0 && r.hole(x, z)
}

/// Whether the ground changed at a point or `r` meters around it.
pub fn dug_near(x: f32, z: f32, r: f32) -> bool {
    relief().on.load(Relaxed) & DUG != 0 && [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)].iter().any(|d| change(x + d.0, z + d.1).abs() > 0.12)
}

/// Explosions dig at this point, instead of leaving a mark.
pub fn digs(x: f32, z: f32) -> bool {
    let map = relief().map.load(Relaxed);
    map != NO_MAP && (craters::looseness(map as usize, x, z) > 0.5 || on_ice(x, z))
}

/// On the ice of SNOW TOWN.
pub fn on_ice(x: f32, z: f32) -> bool {
    relief().map.load(Relaxed) == craters::SNOW_TOWN as u8 && super::snowtown::lake(x, z) < 1.0
}

impl Relief {
    #[cold]
    fn bent(&self, on: u32, natural: f32, x: f32, z: f32) -> f32 {
        if on & BROKEN != 0 && self.hole(x, z) {
            return ice::AFLOAT;
        }
        if on & DUG != 0 { natural + self.change_at(x, z) } else { natural }
    }

    /// On the very triangles of the mesh.
    fn change_at(&self, x: f32, z: f32) -> f32 {
        let (side, tile) = (self.side.load(Relaxed) as usize, f32::from_bits(self.tile.load(Relaxed)));
        let half = side as f32 * 0.5;
        let (u, v) = (x / tile + half, z / tile + half);
        if !(u >= 0.0 && v >= 0.0 && u < side as f32 && v < side as f32) {
            return 0.0;
        }
        let Some(slot) = self.slots[v as usize * side + u as usize].load(Relaxed).checked_sub(1) else { return 0.0 };
        let (u, v) = (u.fract() * QUADS as f32, v.fract() * QUADS as f32);
        let (i, j) = ((u as usize).min(QUADS - 1), (v as usize).min(QUADS - 1));
        let (fx, fz) = (u - i as f32, v - j as f32);
        let k = slot as usize * NODES * NODES + j * NODES + i;
        let at = |k: usize| f32::from_bits(self.change[k].load(Relaxed));
        let (h00, h11) = (at(k), at(k + NODES + 1));
        if fz > fx {
            let h01 = at(k + NODES);
            h00 + (h01 - h00) * fz + (h11 - h01) * fx
        } else {
            let h10 = at(k + 1);
            h00 + (h10 - h00) * fx + (h11 - h10) * fz
        }
    }

    fn hole(&self, x: f32, z: f32) -> bool {
        ice::cells_at(Vec2::new(x, z)).any(|k| self.holes[k / 32].load(Relaxed) & (1 << (k % 32)) != 0 && ice::holds(k, Vec2::new(x, z)))
    }
}

/// Another ground: nothing dug and nothing broken. `map` is its index in `craters::MAPS`, if it can be dug.
pub(super) fn open(map: Option<(usize, usize, f32)>) {
    let r = relief();
    r.on.store(0, Relaxed);
    r.map.store(map.map_or(NO_MAP, |m| m.0 as u8), Relaxed);
    r.slots.iter().for_each(|s| s.store(0, Relaxed));
    r.holes.iter().for_each(|h| h.store(0, Relaxed));
    if let Some((_, side, tile)) = map {
        r.side.store(side as u32, Relaxed);
        r.tile.store(tile.to_bits(), Relaxed);
    }
}

pub(super) fn set_dug(on: bool) {
    set(DUG, on);
}

fn set(bit: u32, on: bool) {
    let r = relief();
    let old = r.on.load(Relaxed);
    r.on.store(if on { old | bit } else { old & !bit }, Relaxed);
}

pub(super) fn set_slot(tile: usize, slot: Option<usize>) {
    relief().slots[tile].store(slot.map_or(0, |s| s as u8 + 1), Relaxed);
}

pub(super) fn set_change(slot: usize, node: usize, meters: f32) {
    relief().change[slot * NODES * NODES + node].store(meters.to_bits(), Relaxed);
}

/// Opens cell `k` of the ice.
pub(super) fn set_hole(k: usize) {
    relief().holes[k / 32].fetch_or(1 << (k % 32), Relaxed);
    set(BROKEN, true);
}
