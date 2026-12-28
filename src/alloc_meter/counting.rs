//! The allocator that counts, and the report of `allocs`.
//!
//! The counters belong to each thread, so those that make meshes or play sounds are not mixed with the frame.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
#[cfg(feature = "alloc-meter")]
use std::cell::RefCell;

use super::Phase;

pub const PHASES: usize = 4;

/// Allocations and bytes asked for. A buffer that grows counts as one more.
#[derive(Copy, Clone, Default, Debug)]
pub struct Tally {
    pub count: u64,
    pub bytes: u64,
}

#[cfg(feature = "alloc-meter")]
struct Trace {
    /// One of every `every` allocations is kept.
    every: u64,
    seen: u64,
    kept: Vec<(usize, std::backtrace::Backtrace)>,
}

thread_local! {
    static PHASE: Cell<usize> = const { Cell::new(0) };
    static TALLY: [Cell<Tally>; PHASES] = const { [const { Cell::new(Tally { count: 0, bytes: 0 }) }; PHASES] };
    #[cfg(feature = "alloc-meter")]
    static TRACE: RefCell<Option<Trace>> = const { RefCell::new(None) };
}

struct Meter;

#[global_allocator]
static METER: Meter = Meter;

fn note(size: usize) {
    // Fails only while the thread ends.
    let _ = PHASE.try_with(|p| {
        let phase = p.get();
        let _ = TALLY.try_with(|t| {
            let mut one = t[phase].get();
            one.count += 1;
            one.bytes += size as u64;
            t[phase].set(one);
        });
        // Those of the engine are only counted: there are hundreds per frame and nearly all are of `wgpu`.
        if phase == Phase::Engine as usize {
            return;
        }
        // What the trace itself allocates finds it borrowed and is left out.
        #[cfg(feature = "alloc-meter")]
        let _ = TRACE.try_with(|t| {
            if let Ok(mut t) = t.try_borrow_mut() {
                if let Some(t) = t.as_mut() {
                    t.seen += 1;
                    if t.seen % t.every == 0 && t.kept.len() < 4000 {
                        let from = std::backtrace::Backtrace::force_capture();
                        t.kept.push((phase, from));
                    }
                }
            }
        });
    });
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        System.alloc_zeroed(layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        note(size);
        System.realloc(ptr, layout, size)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

pub(super) fn set(phase: usize) {
    PHASE.with(|p| p.set(phase));
}

/// What this thread has allocated so far in each phase.
pub fn tally() -> [Tally; PHASES] {
    TALLY.with(|t| std::array::from_fn(|k| t[k].get()))
}

/// Frames that `allocs` is measuring.
#[cfg(feature = "alloc-meter")]
#[derive(Default)]
pub struct Measure {
    left: u32,
    frames: u32,
    from: [Tally; PHASES],
    /// Allocations of `Update` and `Submit`, frame by frame.
    each: Vec<u64>,
    last: u64,
}

#[cfg(feature = "alloc-meter")]
impl Measure {
    pub fn start(&mut self, frames: u32, every: Option<u64>) {
        self.each.clear();
        self.each.reserve(frames as usize);
        (self.left, self.frames) = (frames, frames);
        if let Some(every) = every {
            TRACE.with(|t| *t.borrow_mut() = Some(Trace { every: every.max(1), seen: 0, kept: Vec::with_capacity(4000) }));
        }
        self.from = tally();
        self.last = Self::of_the_game(&self.from);
    }

    fn of_the_game(t: &[Tally; PHASES]) -> u64 {
        t[Phase::Update as usize].count + t[Phase::Submit as usize].count
    }

    pub fn running(&self) -> bool {
        self.left > 0
    }

    /// Call it once per frame, at its end.
    pub fn frame(&mut self) {
        if self.left == 0 {
            return;
        }
        let now = tally();
        let total = Self::of_the_game(&now);
        self.each.push(total - self.last);
        self.last = total;
        self.left -= 1;
        if self.left == 0 {
            self.report(&now);
        }
    }

    fn report(&mut self, now: &[Tally; PHASES]) {
        let n = self.frames as f64;
        self.each.sort_unstable();
        print!("[console] allocs frames={}", self.frames);
        for (name, k) in [("update", Phase::Update), ("submit", Phase::Submit), ("engine", Phase::Engine), ("outside", Phase::Outside)] {
            let (a, b) = (self.from[k as usize], now[k as usize]);
            print!(" {name}={:.2} ({:.0} B)", (b.count - a.count) as f64 / n, (b.bytes - a.bytes) as f64 / n);
        }
        let clean = self.each.iter().filter(|&&c| c == 0).count();
        println!(" game_p50={} game_max={} clean_frames={clean}", self.each[self.each.len() / 2], self.each.last().unwrap_or(&0));
        let trace = TRACE.with(|t| t.borrow_mut().take());
        if let Some(trace) = trace {
            Self::sites(trace);
        }
    }

    /// Who asked, most frequent first: the three closest functions of the game or the engine.
    fn sites(trace: Trace) {
        let mut found: std::collections::HashMap<String, u64> = Default::default();
        for (phase, from) in &trace.kept {
            let text = from.to_string();
            let mut name = "";
            let mut who = Vec::new();
            for line in text.lines().map(str::trim) {
                match line.strip_prefix("at ") {
                    Some(at) if name.contains("wiel_") && !name.contains("alloc_meter") => {
                        let file = at.rsplit(['/', '\\']).next().unwrap_or(at);
                        who.push(format!("{} ({file})", name.split_once(": ").map_or(name, |p| p.1)));
                    }
                    Some(_) => {}
                    None => name = line,
                }
                if who.len() == 3 {
                    break;
                }
            }
            if who.is_empty() {
                who.push("(no symbols: run the executable that cargo built, with debug information)".into());
            }
            *found.entry(format!("phase={phase} {}", who.join(" < "))).or_default() += trace.every;
        }
        let mut list: Vec<_> = found.into_iter().collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (who, count) in list.iter().take(40) {
            println!("[console] allocs site ~{count} {who}");
        }
    }
}
