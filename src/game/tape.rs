//! Records the bones of one soldier or civilian, frame by frame and as they are drawn, for the meter
//! of `tools/motion/check.py`. Console: `motion record FILE SECONDS [X Z]`.
//!
//! It costs one atomic read per person while nobody records.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use glam::{Mat4, Vec3};
use wiel_engine::characters::BONES;

static ON: AtomicBool = AtomicBool::new(false);
static TAPE: Mutex<Option<Tape>> = Mutex::new(None);

/// One frame of somebody.
pub struct Shot {
    pub ground: Vec3,
    pub yaw: f32,
    /// In `characters::Bone` order.
    pub bones: [Mat4; BONES],
    /// Where the palms should be on the weapon, right and left. `None`: the hands are free.
    pub grips: Option<[Vec3; 2]>,
}

struct Tape {
    out: BufWriter<File>,
    /// Whom it follows: the closest one to here.
    near: Vec3,
    best: Option<(f32, Vec3, Shot)>,
    time: f32,
    left: f32,
    frames: u32,
}

pub fn start(path: &str, seconds: f32, near: Vec3) -> std::io::Result<()> {
    let mut out = BufWriter::new(File::create(path)?);
    writeln!(out, "motion 1")?;
    *TAPE.lock().unwrap() = Some(Tape { out, near, best: None, time: 0.0, left: seconds, frames: 0 });
    ON.store(true, Ordering::Relaxed);
    Ok(())
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Somebody was drawn at `ground`. `shot` is only called for the one that is followed.
pub fn offer(ground: Vec3, shot: impl FnOnce() -> Shot) {
    let mut tape = TAPE.lock().unwrap();
    let Some(t) = tape.as_mut() else { return };
    let d = ground.distance_squared(t.near);
    if d < t.best.as_ref().map_or(4.0, |b| b.0) {
        t.best = Some((d, ground, shot()));
    }
}

/// Writes the frame that was drawn. The next one comes `dt` later.
pub fn tick(dt: f32) {
    if !on() || dt <= 0.0 {
        return;
    }
    let mut tape = TAPE.lock().unwrap();
    let Some(t) = tape.as_mut() else { return };
    if let Some((_, at, s)) = t.best.take() {
        t.near = at;
        t.frames += 1;
        let _ = write!(t.out, "{:.6} {:.6} {:.6} {:.6} {:.6}", t.time, s.ground.x, s.ground.y, s.ground.z, s.yaw);
        for m in &s.bones {
            for axis in [m.x_axis, m.y_axis, m.z_axis, m.w_axis] {
                let _ = write!(t.out, " {:.6} {:.6} {:.6}", axis.x, axis.y, axis.z);
            }
        }
        if let Some(grips) = s.grips {
            for g in grips {
                let _ = write!(t.out, " {:.6} {:.6} {:.6}", g.x, g.y, g.z);
            }
        }
        let _ = writeln!(t.out);
        t.left -= dt;
    }
    t.time += dt;
    if t.left <= 0.0 {
        let _ = t.out.flush();
        println!("[console] motion: {} frames", t.frames);
        *tape = None;
        ON.store(false, Ordering::Relaxed);
    }
}
