//! Macro Tactical Director: pack morale, attrition reorganization (Probe -> Assault -> Stalled ->
//! Regroup -> Adapted Anvil+Hammer), and Dead Space-style Ambush Director fairness arbitration.
//!
//! Strictly zero heap allocations per frame (all state lives in small fixed arrays).

use glam::Vec2;

use crate::game::tactics_grid::TacticalGrid;

const DEATH_RING: usize = 32;
pub const PACKS: usize = 4;
const DIRECTOR_PERIOD: f32 = 0.25;
/// Maximum simultaneous burrowing/vent ambushers so attacks feel tense, never spammy.
const MAX_AMBUSHERS: u8 = 2;
/// Minimum seconds between two subsurface/vent ambush launches.
const AMBUSH_COOLDOWN: f32 = 7.0;

#[derive(Copy, Clone, Debug, Default)]
struct DeathRecord {
    pos: Vec2,
    time: f32,
    pack: u8,
}

/// High-level tactical posture of an enemy pack.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum PackPhase {
    #[default]
    Assault,
    /// Pack just took heavy losses in a killzone: brief shock/pullback.
    Stalled,
    /// Surviving units rally out of LOS at `rally` before counter-attacking.
    Regroup,
    /// Coordinated counter-attack: 30% Anvil (frontal pressure) + 70% Hammer (flank/ambush).
    Adapted,
}

impl PackPhase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Assault => "assault",
            Self::Stalled => "stalled",
            Self::Regroup => "regroup",
            Self::Adapted => "adapted",
        }
    }
}

/// Split-group role during `PackPhase::Adapted`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PackRole {
    /// Frontal pressure / distraction to lock player gaze forward (~30%).
    Anvil,
    /// Flanking / breaching / ambushing group striking from the side or rear (~70%).
    Hammer,
}

#[derive(Copy, Clone, Debug)]
pub struct PackState {
    pub phase: PackPhase,
    pub timer: f32,
    pub rally: Vec2,
    pub last_hit_time: f32,
    /// Preferred flank sign (+1 or -1) for this pack's Hammer group.
    pub flank_sign: f32,
    /// Recent deaths counted in the last 8 s window.
    pub recent_losses: u8,
}

impl Default for PackState {
    fn default() -> Self {
        Self {
            phase: PackPhase::Assault,
            timer: 0.0,
            rally: Vec2::ZERO,
            last_hit_time: 0.0,
            flank_sign: 1.0,
            recent_losses: 0,
        }
    }
}

/// Zero-allocation macro AI Director governing pack reorganization and subsurface ambushes.
pub struct TacticalDirector {
    deaths: [DeathRecord; DEATH_RING],
    death_head: usize,
    death_count: usize,
    pub packs: [PackState; PACKS],
    timer: f32,
    /// Ambush Director token budget.
    active_ambushers: u8,
    last_ambush_time: f32,
    /// Total reorganizations triggered (for diagnostics/tests).
    pub reorganizations: u32,
    /// Total subsurface/vent ambushes launched (for diagnostics/tests).
    pub ambushes_launched: u32,
}

impl Default for TacticalDirector {
    fn default() -> Self {
        let mut packs = [PackState::default(); PACKS];
        for (idx, p) in packs.iter_mut().enumerate() {
            p.flank_sign = if idx % 2 == 0 { 1.0 } else { -1.0 };
        }
        Self {
            deaths: [DeathRecord::default(); DEATH_RING],
            death_head: 0,
            death_count: 0,
            packs,
            timer: 0.0,
            active_ambushers: 0,
            last_ambush_time: -20.0,
            reorganizations: 0,
            ambushes_launched: 0,
        }
    }
}

impl TacticalDirector {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    #[inline]
    pub fn pack_of(index: usize) -> usize {
        index % PACKS
    }

    /// Assigns Anvil (30%) vs Hammer (70%) role for a hostile index during `PackPhase::Adapted`.
    #[inline]
    pub fn role_of(index: usize, is_heavy: bool) -> PackRole {
        if is_heavy || index % 10 < 3 {
            PackRole::Anvil
        } else {
            PackRole::Hammer
        }
    }

    /// Records a hostile death for attrition & killzone tracking.
    pub fn record_death(&mut self, pos: Vec2, clock: f32, unit_index: usize) {
        let pack = Self::pack_of(unit_index) as u8;
        self.deaths[self.death_head] = DeathRecord { pos, time: clock, pack };
        self.death_head = (self.death_head + 1) % DEATH_RING;
        self.death_count = (self.death_count + 1).min(DEATH_RING);
    }

    /// Records that a hostile landed melee/bullet damage on prey (resets stall pressure).
    pub fn record_hit(&mut self, unit_index: usize, clock: f32) {
        let p = Self::pack_of(unit_index);
        self.packs[p].last_hit_time = clock;
    }

    /// True if any ally died within `radius` of `pos` in the last `window_s` seconds.
    pub fn ally_died_near(&self, pos: Vec2, clock: f32, radius: f32, window_s: f32) -> bool {
        let r2 = radius * radius;
        for d in &self.deaths[..self.death_count] {
            if clock - d.time <= window_s && d.pos.distance_squared(pos) <= r2 {
                return true;
            }
        }
        false
    }

    /// Steps the macro director at 4 Hz.
    pub fn update(&mut self, dt: f32, clock: f32, prey_pos: Vec2, tactical: &TacticalGrid) {
        self.timer += dt;
        if self.timer < DIRECTOR_PERIOD {
            return;
        }
        let step = self.timer;
        self.timer = 0.0;

        // Count recent deaths (last 8 s) per pack and cluster centroid.
        let mut losses = [0u8; PACKS];
        let mut loss_pos = [Vec2::ZERO; PACKS];
        let mut total_recent = 0u8;
        let mut total_pos = Vec2::ZERO;
        for d in &self.deaths[..self.death_count] {
            if clock - d.time <= 8.0 {
                let p = (d.pack as usize).min(PACKS - 1);
                losses[p] = losses[p].saturating_add(1);
                loss_pos[p] += d.pos;
                total_recent = total_recent.saturating_add(1);
                total_pos += d.pos;
            }
        }

        for idx in 0..PACKS {
            let pack = &mut self.packs[idx];
            pack.recent_losses = losses[idx];
            pack.timer += step;

            // Trigger reorganization if this pack lost >= 3 in 8 s OR the wave lost >= 5 in 8 s without landing hits.
            let heavy_loss = losses[idx] >= 3 || (total_recent >= 5 && clock - pack.last_hit_time > 5.0);

            match pack.phase {
                PackPhase::Assault => {
                    if heavy_loss && pack.timer > 4.0 {
                        pack.phase = PackPhase::Stalled;
                        pack.timer = 0.0;
                        // Flip flank side so the next push hits a fresh angle.
                        pack.flank_sign = -pack.flank_sign;
                        let anchor = if losses[idx] > 0 {
                            loss_pos[idx] / losses[idx] as f32
                        } else if total_recent > 0 {
                            total_pos / total_recent as f32
                        } else {
                            prey_pos + Vec2::new(pack.flank_sign * 20.0, 0.0)
                        };
                        pack.rally = tactical
                            .safe_rally(anchor, prey_pos, 16.0, 32.0)
                            .unwrap_or_else(|| {
                                let away = (anchor - prey_pos).normalize_or(Vec2::X);
                                prey_pos + (away * 22.0 + away.perp() * (pack.flank_sign * 8.0))
                            });
                        self.reorganizations += 1;
                    }
                }
                PackPhase::Stalled => {
                    if pack.timer >= 1.1 {
                        pack.phase = PackPhase::Regroup;
                        pack.timer = 0.0;
                    }
                }
                PackPhase::Regroup => {
                    if pack.timer >= 2.8 {
                        pack.phase = PackPhase::Adapted;
                        pack.timer = 0.0;
                    }
                }
                PackPhase::Adapted => {
                    if pack.timer >= 10.0 {
                        pack.phase = PackPhase::Assault;
                        pack.timer = 0.0;
                    }
                }
            }
        }
    }

    /// Dead Space Ambush Director: attempts to claim a subsurface/vent ambush slot and returns a
    /// fair blind-spot emergence point `7..15 m` from `prey_pos`, outside `prey_gaze`'s 100° cone
    /// and outside active gunfire.
    pub fn try_claim_ambush<F>(
        &mut self,
        clock: f32,
        prey_pos: Vec2,
        prey_gaze: Vec2,
        tactical: &TacticalGrid,
        mut is_valid_spot: F,
    ) -> Option<Vec2>
    where
        F: FnMut(Vec2) -> bool,
    {
        if self.active_ambushers >= MAX_AMBUSHERS || clock - self.last_ambush_time < AMBUSH_COOLDOWN {
            return None;
        }
        let gaze = prey_gaze.normalize_or(Vec2::Y);
        // Sample 8 candidate angles in the rear/flank hemisphere (105°..255° off forward gaze).
        let base_angle = gaze.y.atan2(gaze.x);
        let offsets = [2.4, -2.4, 2.85, -2.85, 2.0, -2.0, std::f32::consts::PI, 1.75];
        for (k, &off) in offsets.iter().enumerate() {
            let a = base_angle + off;
            let dist = if k % 2 == 0 { 10.5 } else { 13.5 };
            let cand = prey_pos + Vec2::new(a.cos(), a.sin()) * dist;
            if tactical.fire_at(cand) < 40 && is_valid_spot(cand) {
                self.active_ambushers += 1;
                self.last_ambush_time = clock;
                self.ambushes_launched += 1;
                return Some(cand);
            }
        }
        None
    }

    pub fn release_ambush(&mut self) {
        self.active_ambushers = self.active_ambushers.saturating_sub(1);
    }

    #[cfg(test)]
    pub fn active_ambushers(&self) -> u8 {
        self.active_ambushers
    }

    /// Console diagnostic (`director info`).
    pub fn report(&self, tactical: &TacticalGrid) {
        let (fire, death, sight) = tactical.stats();
        println!(
            "[console] director reorgs={} ambushes={} active_ambush={} heat(fire={},death={},sight={})",
            self.reorganizations, self.ambushes_launched, self.active_ambushers, fire, death, sight
        );
        for (i, p) in self.packs.iter().enumerate() {
            println!(
                "[console]   pack {i}: phase={} timer={:.1}s losses={} rally=({:.1},{:.1}) flank={:+.0}",
                p.phase.name(),
                p.timer,
                p.recent_losses,
                p.rally.x,
                p.rally.y,
                p.flank_sign
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_losses_trigger_reorganization_and_rally() {
        let mut dir = TacticalDirector::default();
        let mut grid = TacticalGrid::default();
        grid.rebuild(Vec2::ZERO, 120.0);
        grid.stamp_fire(Vec2::ZERO, Vec2::new(0.0, 20.0), 180);
        let prey = Vec2::ZERO;
        // Advance past initial 4 s grace period.
        for s in 0..20 {
            dir.update(0.25, s as f32 * 0.25, prey, &grid);
        }
        assert_eq!(dir.packs[0].phase, PackPhase::Assault);
        // Kill 4 members of pack 0 in a killzone.
        for k in 0..4 {
            dir.record_death(Vec2::new(0.0, 12.0 + k as f32), 5.2, k * PACKS);
        }
        dir.update(0.25, 5.5, prey, &grid);
        assert_eq!(dir.packs[0].phase, PackPhase::Stalled);
        assert_eq!(dir.reorganizations, 1);
        // Step through Stalled -> Regroup -> Adapted.
        for s in 0..8 {
            dir.update(0.25, 5.75 + s as f32 * 0.25, prey, &grid);
        }
        assert_eq!(dir.packs[0].phase, PackPhase::Regroup);
        for s in 0..14 {
            dir.update(0.25, 7.75 + s as f32 * 0.25, prey, &grid);
        }
        assert_eq!(dir.packs[0].phase, PackPhase::Adapted);
    }

    #[test]
    fn ambush_director_picks_blind_spot_and_caps_active_count() {
        let mut dir = TacticalDirector::default();
        let mut grid = TacticalGrid::default();
        grid.rebuild(Vec2::ZERO, 120.0);
        let prey = Vec2::ZERO;
        let gaze = Vec2::Y; // Looking +Y
        let spot = dir.try_claim_ambush(10.0, prey, gaze, &grid, |_| true).expect("should claim ambush");
        let to_spot = (spot - prey).normalize();
        assert!(to_spot.dot(gaze) < 0.0, "ambush should be behind forward gaze, got {spot:?}");
        // Cooldown blocks immediate second claim.
        assert!(dir.try_claim_ambush(11.0, prey, gaze, &grid, |_| true).is_none());
        // After cooldown, second claim succeeds; third is blocked by MAX_AMBUSHERS = 2.
        assert!(dir.try_claim_ambush(18.0, prey, gaze, &grid, |_| true).is_some());
        assert!(dir.try_claim_ambush(26.0, prey, gaze, &grid, |_| true).is_none());
    }
}
