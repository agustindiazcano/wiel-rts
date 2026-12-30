//! Coarse 4 m tactical influence grid: tracks gunfire corridors (`fire`), recent hostile deaths
//! (`death` — "corpse memory"), and player/ally view cones (`sight`).
//!
//! Fits in ~21 KB for a 288×288 m window (72×72 cells) and performs zero per-frame heap allocations.

use glam::Vec2;

/// Coarse cell size in meters.
pub const CELL: f32 = 4.0;
const INV_CELL: f32 = 1.0 / CELL;
/// Seconds between decay + diffusion passes (4 Hz).
const STEP_PERIOD: f32 = 0.25;

/// A viewer (player, ally, or turret) that casts a sight cone onto the tactical grid.
#[derive(Copy, Clone, Debug)]
pub struct Viewer {
    pub pos: Vec2,
    pub forward: Vec2,
    pub range: f32,
    /// Cosine of the half-angle of the forward cone (e.g. `0.5` for 120° total).
    pub cos_half: f32,
}

/// Zero-allocation 4 m tactical influence grid centered on the active navigation window.
pub struct TacticalGrid {
    /// World coordinate of cell `(0, 0)` minimum corner.
    origin: Vec2,
    /// Cells per side (`<= 72` on BIG CITY / open maps).
    side: usize,
    /// Gunfire lane heat (0..=255), decays quickly (~2.5 s half-life).
    fire: Vec<u8>,
    /// Recent hostile death heat (0..=255), decays slowly (~15 s).
    death: Vec<u8>,
    /// Current player/ally/turret view-cone exposure (0..=255).
    sight: Vec<u8>,
    /// Scratch buffer for diffusion (pre-allocated in `rebuild`).
    scratch: Vec<u8>,
    /// Accumulator for 4 Hz decay/diffusion.
    timer: f32,
    /// Primary viewer (player) position & forward direction for dual-axis flank fields.
    primary_pos: Vec2,
    primary_fwd: Vec2,
}

impl Default for TacticalGrid {
    fn default() -> Self {
        Self {
            origin: Vec2::ZERO,
            side: 0,
            fire: Vec::new(),
            death: Vec::new(),
            sight: Vec::new(),
            scratch: Vec::new(),
            timer: 0.0,
            primary_pos: Vec2::ZERO,
            primary_fwd: Vec2::Y,
        }
    }
}

impl TacticalGrid {
    /// Pre-allocates the grid for a window of `span_m` meters.
    pub fn rebuild(&mut self, center: Vec2, span_m: f32) {
        let side = ((span_m * INV_CELL).ceil() as usize).clamp(8, 96);
        let n = side * side;
        self.side = side;
        self.origin = center - Vec2::splat(side as f32 * CELL * 0.5);
        self.fire.clear();
        self.fire.resize(n, 0);
        self.death.clear();
        self.death.resize(n, 0);
        self.sight.clear();
        self.sight.resize(n, 0);
        self.scratch.clear();
        self.scratch.resize(n, 0);
        self.timer = 0.0;
    }

    /// Re-centers the window when the player moves far on large maps (BIG CITY / open maps).
    /// Clears stale cells only when shifting by more than 24 m.
    pub fn recenter(&mut self, center: Vec2) {
        if self.side == 0 {
            return;
        }
        let cur_center = self.origin + Vec2::splat(self.side as f32 * CELL * 0.5);
        if cur_center.distance_squared(center) > 24.0 * 24.0 {
            self.origin = center - Vec2::splat(self.side as f32 * CELL * 0.5);
            self.fire.fill(0);
            self.death.fill(0);
            self.sight.fill(0);
        }
    }

    #[inline]
    fn coords(&self, p: Vec2) -> Option<(usize, usize)> {
        if self.side == 0 {
            return None;
        }
        let rel = (p - self.origin) * INV_CELL;
        if rel.x < 0.0 || rel.y < 0.0 {
            return None;
        }
        let (x, y) = (rel.x as usize, rel.y as usize);
        (x < self.side && y < self.side).then_some((x, y))
    }

    #[inline]
    fn idx(&self, p: Vec2) -> Option<usize> {
        self.coords(p).map(|(x, y)| y * self.side + x)
    }

    #[inline]
    fn cell_center(&self, x: usize, y: usize) -> Vec2 {
        self.origin + Vec2::new((x as f32 + 0.5) * CELL, (y as f32 + 0.5) * CELL)
    }

    /// Stamps gunfire heat along a bullet segment `[a, b]`.
    pub fn stamp_fire(&mut self, a: Vec2, b: Vec2, strength: u8) {
        if self.side == 0 || strength == 0 {
            return;
        }
        let d = b - a;
        let len = d.length().min(60.0);
        let steps = ((len * INV_CELL).ceil() as usize).clamp(1, 18);
        let inv = 1.0 / steps as f32;
        for s in 0..=steps {
            let p = a + d * (s as f32 * inv);
            if let Some(i) = self.idx(p) {
                self.fire[i] = self.fire[i].saturating_add(strength);
            }
        }
    }

    /// Stamps a hostile death ("corpse memory") at `pos` with 1-cell splash.
    pub fn stamp_death(&mut self, pos: Vec2, strength: u8) {
        let Some((cx, cy)) = self.coords(pos) else { return };
        let side = self.side;
        let i = cy * side + cx;
        self.death[i] = self.death[i].saturating_add(strength);
        let splash = strength / 2;
        if splash > 0 {
            if cx > 0 {
                self.death[i - 1] = self.death[i - 1].saturating_add(splash);
            }
            if cx + 1 < side {
                self.death[i + 1] = self.death[i + 1].saturating_add(splash);
            }
            if cy > 0 {
                self.death[i - side] = self.death[i - side].saturating_add(splash);
            }
            if cy + 1 < side {
                self.death[i + side] = self.death[i + side].saturating_add(splash);
            }
        }
    }

    /// Primary viewer `(pos, forward)` captured by the latest `refresh_sight` call.
    #[inline]
    pub fn primary_viewer(&self) -> (Vec2, Vec2) {
        (self.primary_pos, self.primary_fwd)
    }

    /// Stamps radial blast/flamer/melta heat onto the `fire` layer.
    pub fn stamp_blast(&mut self, center: Vec2, radius: f32, strength: u8) {
        if self.side == 0 || strength == 0 {
            return;
        }
        let r = radius.clamp(2.0, 24.0);
        let r2 = r * r;
        let side = self.side;
        let lo = ((center - Vec2::splat(r) - self.origin) * INV_CELL).floor();
        let hi = ((center + Vec2::splat(r) - self.origin) * INV_CELL).ceil();
        let x0 = (lo.x.max(0.0) as usize).min(side);
        let x1 = (hi.x.max(0.0) as usize).min(side);
        let y0 = (lo.y.max(0.0) as usize).min(side);
        let y1 = (hi.y.max(0.0) as usize).min(side);
        for y in y0..y1 {
            let wy = self.origin.y + (y as f32 + 0.5) * CELL;
            let row = y * side;
            for x in x0..x1 {
                let wx = self.origin.x + (x as f32 + 0.5) * CELL;
                let d2 = Vec2::new(wx - center.x, wy - center.y).length_squared();
                if d2 <= r2 {
                    let falloff = (1.0 - d2.sqrt() / r).clamp(0.25, 1.0);
                    let add = (strength as f32 * falloff) as u8;
                    let idx = row + x;
                    self.fire[idx] = self.fire[idx].saturating_add(add);
                }
            }
        }
    }

    /// Rebuilds `sight` from the current viewers (player, allies, turrets) without wall occlusion.
    #[cfg(test)]
    pub fn refresh_sight(&mut self, viewers: &[Viewer]) {
        self.refresh_sight_occluded(viewers, |_| false);
    }

    /// Rebuilds `sight` from the current viewers with 2D LOS occlusion against `is_blocked`.
    /// Zero-alloc: loops only over the bounding box of each viewer's range.
    pub fn refresh_sight_occluded<F: Fn(Vec2) -> bool>(&mut self, viewers: &[Viewer], is_blocked: F) {
        if self.side == 0 {
            return;
        }
        self.sight.fill(0);
        if let Some(first) = viewers.first() {
            self.primary_pos = first.pos;
            self.primary_fwd = first.forward.normalize_or(Vec2::Y);
        }
        let side = self.side;
        for v in viewers {
            let r = v.range.min(36.0);
            let r2 = r * r;
            let lo = ((v.pos - Vec2::splat(r) - self.origin) * INV_CELL).floor();
            let hi = ((v.pos + Vec2::splat(r) - self.origin) * INV_CELL).ceil();
            let x0 = (lo.x.max(0.0) as usize).min(side);
            let x1 = (hi.x.max(0.0) as usize).min(side);
            let y0 = (lo.y.max(0.0) as usize).min(side);
            let y1 = (hi.y.max(0.0) as usize).min(side);
            for y in y0..y1 {
                let wy = self.origin.y + (y as f32 + 0.5) * CELL;
                let row = y * side;
                for x in x0..x1 {
                    let wx = self.origin.x + (x as f32 + 0.5) * CELL;
                    let delta = Vec2::new(wx - v.pos.x, wy - v.pos.y);
                    let d2 = delta.length_squared();
                    if d2 > r2 || d2 < 1.0 {
                        continue;
                    }
                    let d = d2.sqrt();
                    let dot = delta.dot(v.forward) / d;
                    if dot >= v.cos_half {
                        // Cheap 2D LOS occlusion check so units safely behind walls are not marked exposed.
                        let steps = ((d / 2.0).ceil() as usize).clamp(1, 14);
                        let mut occluded = false;
                        for s in 1..steps {
                            let t = s as f32 / steps as f32;
                            if is_blocked(v.pos + delta * t) {
                                occluded = true;
                                break;
                            }
                        }
                        if occluded {
                            continue;
                        }
                        // Strong weight directly down the center of the view cone and closer.
                        let falloff = (1.0 - d / r).clamp(0.25, 1.0);
                        let center_bias = ((dot - v.cos_half) / (1.0 - v.cos_half).max(0.05)).clamp(0.35, 1.0);
                        let val = (130.0 * falloff * center_bias) as u8;
                        let idx = row + x;
                        self.sight[idx] = self.sight[idx].saturating_add(val).min(210);
                    }
                }
            }
        }
    }

    /// Decays and lightly diffuses `fire` and `death` at 4 Hz.
    pub fn step(&mut self, dt: f32) {
        if self.side == 0 {
            return;
        }
        self.timer += dt;
        if self.timer < STEP_PERIOD {
            return;
        }
        self.timer -= STEP_PERIOD;
        let side = self.side;
        // Fire decays at ~0.844 per 0.25s (~1.1s half-life) so firing lanes stay hot between bursts.
        diffuse_decay(&mut self.fire, &mut self.scratch, side, 216, 2);
        // Death decays slowly (~0.955 per 0.25s => ~15s memory) with minimal blur.
        diffuse_decay(&mut self.death, &mut self.scratch, side, 244, 0);
    }

    #[inline]
    pub fn fire_at(&self, p: Vec2) -> u8 {
        self.idx(p).map_or(0, |i| self.fire[i])
    }

    #[inline]
    pub fn death_at(&self, p: Vec2) -> u8 {
        self.idx(p).map_or(0, |i| self.death[i])
    }

    #[inline]
    pub fn sight_at(&self, p: Vec2) -> u8 {
        self.idx(p).map_or(0, |i| self.sight[i])
    }

    /// Lethal danger (gunfire + recent deaths) at `p`, 0..=255.
    #[inline]
    pub fn lethal_at(&self, p: Vec2) -> u8 {
        self.idx(p).map_or(0, |i| self.fire[i].saturating_add(self.death[i]))
    }

    /// Combined tactical cost (gunfire + death memory + sight exposure) at `p`, 0..=255.
    #[inline]
    pub fn threat_at(&self, p: Vec2) -> u8 {
        self.idx(p).map_or(0, |i| {
            self.fire[i]
                .saturating_add(self.death[i])
                .saturating_add(((self.sight[i] as u16 * 3) >> 2) as u8)
        })
    }

    /// Returns the peak tactical threat along the straight line from `a` to `b`.
    /// Used to prevent `Beast`/`Tactical` units from taking `Nav::clear()` shortcuts straight through killzones.
    pub fn line_threat(&self, a: Vec2, b: Vec2) -> u8 {
        if self.side == 0 {
            return 0;
        }
        let d = b - a;
        let len = d.length();
        if len < 2.0 {
            return self.threat_at(a);
        }
        let steps = ((len / 3.0).ceil() as usize).clamp(2, 16);
        let inv = 1.0 / steps as f32;
        let mut peak = 0u8;
        // Skip the very end cell (the target itself) so close-range attacks still engage.
        for s in 0..steps {
            let t = s as f32 * inv;
            let val = self.threat_at(a + d * t);
            if val > peak {
                peak = val;
            }
        }
        peak
    }

    /// Negative gradient of tactical threat at `p`: points away from gunfire, corpses, and view cones.
    pub fn retreat_dir(&self, p: Vec2) -> Vec2 {
        let Some((x, y)) = self.coords(p) else { return Vec2::ZERO };
        let side = self.side;
        let sample = |cx: usize, cy: usize| -> f32 {
            let i = cy * side + cx;
            self.fire[i] as f32 + self.death[i] as f32 + self.sight[i] as f32 * 0.75
        };
        let gx = if x + 1 < side { sample(x + 1, y) } else { sample(x, y) }
            - if x > 0 { sample(x - 1, y) } else { sample(x, y) };
        let gy = if y + 1 < side { sample(x, y + 1) } else { sample(x, y) }
            - if y > 0 { sample(x, y - 1) } else { sample(x, y) };
        Vec2::new(-gx, -gy).normalize_or_zero()
    }

    /// Finds a walkable, low-threat, out-of-sight rally point near `anchor`.
    pub fn safe_rally_walkable<F: Fn(Vec2) -> bool>(
        &self,
        anchor: Vec2,
        threat_pos: Vec2,
        min_dist: f32,
        max_dist: f32,
        walkable: F,
    ) -> Option<Vec2> {
        let (ax, ay) = self.coords(anchor)?;
        let side = self.side;
        let r_cells = 6usize;
        let x0 = ax.saturating_sub(r_cells);
        let x1 = (ax + r_cells + 1).min(side);
        let y0 = ay.saturating_sub(r_cells);
        let y1 = (ay + r_cells + 1).min(side);
        let mut best: Option<(f32, Vec2)> = None;
        for y in y0..y1 {
            for x in x0..x1 {
                let c = self.cell_center(x, y);
                let dt = c.distance(threat_pos);
                if dt < min_dist || dt > max_dist || !walkable(c) {
                    continue;
                }
                let i = y * side + x;
                let cost = self.fire[i] as f32 * 2.0
                    + self.death[i] as f32 * 1.5
                    + self.sight[i] as f32 * 3.0
                    + c.distance(anchor) * 0.6;
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, c));
                }
            }
        }
        best.map(|(_, p)| p)
    }

    /// Diagnostic summary for `director info`: `(hot_fire_cells, hot_death_cells, sight_cells)`.
    pub fn stats(&self) -> (usize, usize, usize) {
        let fire = self.fire.iter().filter(|&&v| v >= 20).count();
        let death = self.death.iter().filter(|&&v| v >= 20).count();
        let sight = self.sight.iter().filter(|&&v| v >= 20).count();
        (fire, death, sight)
    }
}

/// Fast in-place decay (`keep_256 / 256`) + optional 4-neighbor diffusion (`blur_shift == 0` disables blur).
fn diffuse_decay(buf: &mut [u8], scratch: &mut [u8], side: usize, keep_256: u32, blur_shift: u32) {
    if blur_shift == 0 {
        for v in buf.iter_mut() {
            *v = ((*v as u32 * keep_256) >> 8) as u8;
        }
        return;
    }
    scratch.copy_from_slice(buf);
    for y in 0..side {
        let row = y * side;
        for x in 0..side {
            let i = row + x;
            let c = scratch[i] as u32;
            let l = if x > 0 { scratch[i - 1] as u32 } else { c };
            let r = if x + 1 < side { scratch[i + 1] as u32 } else { c };
            let u = if y > 0 { scratch[i - side] as u32 } else { c };
            let d = if y + 1 < side { scratch[i + side] as u32 } else { c };
            // Weighted blend: mostly center + small neighbor average, then decay.
            let avg = (l + r + u + d) >> 2;
            let mixed = c + ((avg.saturating_sub(c)) >> blur_shift);
            buf[i] = ((mixed * keep_256) >> 8) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fire_and_death_heat_decay_and_guide_retreat() {
        let mut g = TacticalGrid::default();
        g.rebuild(Vec2::ZERO, 120.0);
        g.stamp_fire(Vec2::new(0.0, 0.0), Vec2::new(0.0, 20.0), 120);
        g.stamp_death(Vec2::new(0.0, 12.0), 80);
        assert!(g.fire_at(Vec2::new(0.0, 10.0)) >= 120);
        assert!(g.death_at(Vec2::new(0.0, 12.0)) >= 80);
        assert!(g.line_threat(Vec2::new(-8.0, 10.0), Vec2::new(8.0, 10.0)) >= 120);
        // Retreat from the edge of the killzone points away from x = 0.
        let away = g.retreat_dir(Vec2::new(4.0, 12.0));
        assert!(away.x > 0.5, "expected retreat +X, got {away:?}");
        // Fire decays faster than death memory.
        for _ in 0..12 {
            g.step(0.25);
        }
        assert!(g.fire_at(Vec2::new(0.0, 10.0)) < g.death_at(Vec2::new(0.0, 12.0)));
    }

    #[test]
    fn sight_cone_stamps_front_and_leaves_flanks_clear() {
        let mut g = TacticalGrid::default();
        g.rebuild(Vec2::ZERO, 120.0);
        let v = Viewer { pos: Vec2::ZERO, forward: Vec2::Y, range: 24.0, cos_half: 0.5 };
        g.refresh_sight(&[v]);
        assert!(g.sight_at(Vec2::new(0.0, 10.0)) > 20);
        assert_eq!(g.sight_at(Vec2::new(0.0, -10.0)), 0);
        assert_eq!(g.sight_at(Vec2::new(14.0, 0.0)), 0);
    }
}
