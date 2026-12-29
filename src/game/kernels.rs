//! Door to the C17 kernels of `csrc/`, which are only built with the feature `c-kernels`, on by default. The structs
//! mirror `csrc/wiel_kernels.h`: change both, and `WK_ABI` with them.

use std::ptr::NonNull;

use glam::{Quat, Vec3};
use crate::game::ragdoll::{Batch, Motion};
use wiel_engine::sea::{MAX_WAVES, MAX_WHIRLPOOLS};

const ABI: u32 = 4;

/// Instruction sets of the kernels, from the slowest. A processor without the one that is asked
/// for gets the best that it has.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Isa {
    #[cfg_attr(not(test), allow(dead_code))]
    Scalar = 0,
    #[cfg_attr(not(test), allow(dead_code))]
    Sse2 = 1,
    Avx2 = 2,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Box3 {
    pub lo: Vec3,
    pub hi: Vec3,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Whirl {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub depth: f32,
    pub turn: f32,
    pub saturation: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct WaterShape {
    pub number_x: [f32; MAX_WAVES],
    pub number_z: [f32; MAX_WAVES],
    pub phase: [f32; MAX_WAVES],
    pub height: [f32; MAX_WAVES],
    pub pressure: [f32; MAX_WAVES],
    pub speed: [f32; MAX_WAVES],
    pub whirlpools: [Whirl; MAX_WHIRLPOOLS],
    pub hooke: f32,
    pub silk: f32,
    pub current: [f32; 2],
    pub density: f32,
    pub gravity: f32,
    pub standard: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct WellAt {
    pub at: Vec3,
    pub strength: f32,
    pub reach: f32,
}

#[repr(C)]
struct RawStep {
    dt: f32,
    substeps: u32,
    gravity: f32,
    friction: f32,
    rolling: f32,
    air_drag: f32,
    rest_speed: f32,
    sleep_speed: f32,
    sleep: u32,
    half: f32,
    walker: u32,
    feet: Vec3,
    walker_radius: f32,
    wells: *const WellAt,
    well_count: u32,
    water: *const WaterShape,
}

#[repr(C)]
struct RawBodies {
    count: u32,
    any_fresh: u32,
    pos: *mut Vec3,
    vel: *mut Vec3,
    omega: *mut Vec3,
    rot: *mut [f32; 4],
    anchor: *mut Vec3,
    arm: *const Vec3,
    radius: *const f32,
    volume: *const f32,
    inv_mass: *const f32,
    bounciness: *const f32,
    owner: *const u32,
    slow_for: *mut f32,
    sunk: *mut f32,
    asleep: *mut bool,
    fresh: *mut bool,
}

/// What a step needs besides the bodies.
pub struct Step<'a> {
    pub dt: f32,
    pub substeps: u32,
    pub gravity: f32,
    pub friction: f32,
    pub rolling: f32,
    pub air_drag: f32,
    pub rest_speed: f32,
    pub sleep_speed: f32,
    pub sleep: bool,
    pub half: f32,
    /// Feet and radius.
    pub walker: Option<(Vec3, f32)>,
    pub wells: &'a [WellAt],
    pub water: Option<&'a WaterShape>,
}

/// One entry per sphere in every slice.
pub struct Bodies<'a> {
    pub pos: &'a mut [Vec3],
    pub vel: &'a mut [Vec3],
    pub omega: &'a mut [Vec3],
    pub rot: &'a mut [Quat],
    pub anchor: &'a mut [Vec3],
    /// Half sides of a box without the radius of its spheres. Zero for a ball.
    pub arm: &'a [Vec3],
    pub radius: &'a [f32],
    pub volume: &'a [f32],
    pub inv_mass: &'a [f32],
    pub bounciness: &'a [f32],
    /// First sphere of the body.
    pub owner: &'a [u32],
    pub slow_for: &'a mut [f32],
    pub sunk: &'a mut [f32],
    pub asleep: &'a mut [bool],
    pub fresh: &'a mut [bool],
    pub any_fresh: &'a mut bool,
}

#[repr(C)]
struct RawPhys {
    _private: [u8; 0],
}

#[repr(C)]
struct RawStruts {
    count: u32,
    first: *const u32,
    to: *const u16,
    cost: *const u8,
    limit: *const u8,
}

extern "C" {
    fn wk_struct_hold(struts: *const RawStruts, feet: *const u8, depth: *mut u8, queue: *mut u16) -> u32;
    fn wk_abi() -> u32;
    fn wk_best_isa() -> u32;
    fn wk_phys_create(capacity: u32, boxes: u32, isa: u32) -> *mut RawPhys;
    fn wk_phys_destroy(p: *mut RawPhys);
    fn wk_phys_reset(p: *mut RawPhys);
    fn wk_phys_scene(p: *mut RawPhys, heights: *const f32, side: u32, extent: f32, boxes: *const Box3, count: u32) -> u32;
    fn wk_phys_step(p: *mut RawPhys, step: *const RawStep, bodies: *mut RawBodies);
    fn wk_ragdoll_step(isa: u32, step: *const Motion, ragdolls: *mut Batch, count: u32);
    fn wk_blast(count: u32, pos: *const Vec3, share: *const f32, at: *const Vec3, reach: f32, power: f32, lift: f32, max_speed: f32, kick: *mut Vec3);
    #[cfg(test)]
    fn wk_water_sample(water: *const WaterShape, isa: u32, count: u32, pos: *const Vec3, out: *mut f32);
}

/// The instruction set that the kernels use here.
pub fn best_isa() -> Isa {
    // SAFETY: it only asks the processor.
    match unsafe { wk_best_isa() } {
        2 => Isa::Avx2,
        1 => Isa::Sse2,
        _ => Isa::Scalar,
    }
}

/// Solver in C with its own memory, reserved once.
pub struct Phys {
    raw: NonNull<RawPhys>,
    capacity: usize,
}

// SAFETY: the C side has no globals nor ties to a thread, and only `&mut self` reaches it.
unsafe impl Send for Phys {}

impl Phys {
    pub fn new(capacity: usize, boxes: usize, isa: Isa) -> Self {
        // SAFETY: plain numbers. The pointer is checked.
        let raw = unsafe {
            assert_eq!(wk_abi(), ABI, "csrc/wiel_kernels.h and kernels.rs do not match");
            wk_phys_create(capacity as u32, boxes as u32, isa as u32)
        };
        Self { raw: NonNull::new(raw).expect("no memory for the physics"), capacity }
    }

    /// The bodies are others: their contacts are forgotten.
    pub fn reset(&mut self) {
        // SAFETY: `raw` is alive until `drop`.
        unsafe { wk_phys_reset(self.raw.as_ptr()) }
    }

    /// Ground as `side` x `side` heights from -`extent` to `extent`, by rows along x, and solid
    /// boxes. False if something does not fit.
    #[must_use]
    pub fn scene(&mut self, heights: &[f32], side: usize, extent: f32, boxes: &[Box3]) -> bool {
        assert_eq!(heights.len(), side * side);
        // SAFETY: both lengths are those of the slices, which C copies.
        unsafe { wk_phys_scene(self.raw.as_ptr(), heights.as_ptr(), side as u32, extent, boxes.as_ptr(), boxes.len() as u32) != 0 }
    }

    pub fn step(&mut self, step: &Step, b: Bodies) {
        let n = b.pos.len();
        assert!(n <= self.capacity);
        let sizes = [b.vel.len(), b.omega.len(), b.rot.len(), b.anchor.len(), b.arm.len(), b.radius.len(), b.volume.len()];
        let more = [b.inv_mass.len(), b.bounciness.len(), b.owner.len(), b.slow_for.len(), b.sunk.len(), b.asleep.len(), b.fresh.len()];
        assert!(sizes.iter().chain(&more).all(|&len| len == n), "every array has one entry per sphere");
        // C takes the eight spheres of a box together.
        assert!(b.arm.iter().rposition(|a| a.x > 0.0).is_none_or(|k| b.owner[k] as usize + 8 <= n));
        let (feet, walker_radius) = step.walker.unwrap_or_default();
        let raw_step = RawStep {
            dt: step.dt,
            substeps: step.substeps,
            gravity: step.gravity,
            friction: step.friction,
            rolling: step.rolling,
            air_drag: step.air_drag,
            rest_speed: step.rest_speed,
            sleep_speed: step.sleep_speed,
            sleep: step.sleep as u32,
            half: step.half,
            walker: step.walker.is_some() as u32,
            feet,
            walker_radius,
            wells: step.wells.as_ptr(),
            well_count: step.wells.len() as u32,
            water: step.water.map_or(std::ptr::null(), |w| w),
        };
        let mut raw = RawBodies {
            count: n as u32,
            any_fresh: *b.any_fresh as u32,
            pos: b.pos.as_mut_ptr(),
            vel: b.vel.as_mut_ptr(),
            omega: b.omega.as_mut_ptr(),
            rot: b.rot.as_mut_ptr().cast(),
            anchor: b.anchor.as_mut_ptr(),
            arm: b.arm.as_ptr(),
            radius: b.radius.as_ptr(),
            volume: b.volume.as_ptr(),
            inv_mass: b.inv_mass.as_ptr(),
            bounciness: b.bounciness.as_ptr(),
            owner: b.owner.as_ptr(),
            slow_for: b.slow_for.as_mut_ptr(),
            sunk: b.sunk.as_mut_ptr(),
            asleep: b.asleep.as_mut_ptr(),
            fresh: b.fresh.as_mut_ptr(),
        };
        // SAFETY: every array has `count` entries, checked above, and is borrowed for the call. C
        // keeps no pointer and only writes 0 or 1 in the flags.
        unsafe { wk_phys_step(self.raw.as_ptr(), &raw_step, &mut raw) };
        *b.any_fresh = raw.any_fresh != 0;
    }
}

/// Ragdolls, each one over the ground and the boxes that its batch carries.
pub fn ragdolls(isa: Isa, step: &Motion, batches: &mut [Batch]) {
    assert!(batches.iter().all(|b| b.fits()));
    // SAFETY: `count` batches, borrowed for the call. Every index is inside one: those of the bones are a table, those
    // of the ground are clamped, and `fits` checked the number of boxes.
    unsafe { wk_ragdoll_step(isa as u32, step, batches.as_mut_ptr(), batches.len() as u32) }
}

impl Drop for Phys {
    fn drop(&mut self) {
        // SAFETY: it was created by `wk_phys_create` and nobody else has it.
        unsafe { wk_phys_destroy(self.raw.as_ptr()) }
    }
}

/// Power, lift and top speed of a blast.
#[derive(Copy, Clone, Debug)]
pub struct Blast {
    pub at: Vec3,
    pub reach: f32,
    pub power: f32,
    pub lift: f32,
    pub max_speed: f32,
}

/// Speed that a blast gives to each sphere. `share`: its part of the impulse, per kilogram.
pub fn blast(pos: &[Vec3], share: &[f32], b: Blast, kick: &mut [Vec3]) {
    assert!(share.len() == pos.len() && kick.len() == pos.len());
    // SAFETY: the three arrays have `pos.len()` entries.
    unsafe { wk_blast(pos.len() as u32, pos.as_ptr(), share.as_ptr(), &b.at, b.reach, b.power, b.lift, b.max_speed, kick.as_mut_ptr()) }
}

/// `Struts::hold` in C17.
pub fn hold(first: &[u32], to: &[u16], cost: &[u8], limit: &[u8], feet: &[u8], depth: &mut [u8]) -> usize {
    let n = feet.len();
    assert!(first.len() == n + 1 && limit.len() == n && depth.len() == n && to.len() == cost.len());
    assert!(first[n] as usize == to.len() && first.windows(2).all(|w| w[0] <= w[1]) && to.iter().all(|t| (*t as usize) < n));
    let mut queue = vec![0u16; 4 * n.max(1)];
    let raw = RawStruts { count: n as u32, first: first.as_ptr(), to: to.as_ptr(), cost: cost.as_ptr(), limit: limit.as_ptr() };
    // SAFETY: the edges stay within the arrays and every index is below `n`, as checked. A part enters each list at most
    // once from the level before and once from its own, so half the queue is enough for one.
    unsafe {
        assert_eq!(wk_abi(), ABI, "csrc/wiel_kernels.h and kernels.rs do not match");
        wk_struct_hold(&raw, feet.as_ptr(), depth.as_mut_ptr(), queue.as_mut_ptr()) as usize
    }
}

/// Surface, normal and flow at each point.
#[cfg(test)]
pub fn sample_water(water: &WaterShape, isa: Isa, pos: &[Vec3]) -> Vec<(f32, Vec3, Vec3)> {
    let mut out = vec![0.0f32; pos.len() * 7];
    // SAFETY: seven floats per point.
    unsafe { wk_water_sample(water, isa as u32, pos.len() as u32, pos.as_ptr(), out.as_mut_ptr()) };
    out.chunks_exact(7).map(|w| (w[0], Vec3::new(w[1], w[2], w[3]), Vec3::new(w[4], w[5], w[6]))).collect()
}
