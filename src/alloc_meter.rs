//! Counts the heap allocations of each frame, to keep the hot loop free of them. The counter only exists in
//! tests and with the feature `alloc-meter`:
//! `cargo run --profile iter --features alloc-meter -- --headless --script sandbox/allocs.txt --maps EMPTY_FOLDER`.

#[cfg(any(test, feature = "alloc-meter"))]
mod counting;
#[cfg(any(test, feature = "alloc-meter"))]
pub use counting::*;

/// Part of the frame that is running.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Phase {
    /// Console, window and anything else around the game.
    Outside,
    Update,
    /// `Game::render` until everything is submitted.
    Submit,
    /// `Renderer::render`: the engine and `wgpu`.
    Engine,
}

/// Says which part of the frame runs from here on. It does nothing in the published game.
#[inline(always)]
pub fn enter(_phase: Phase) {
    #[cfg(any(test, feature = "alloc-meter"))]
    counting::set(_phase as usize);
}
