//! Panel-level building fire simulation: ignition of wood and furniture, progressive charring,
//! wind-biased spread blocked by brick/concrete firebreaks, collapse when consumed, water/rain/
//! extinguisher quenching, and a hard cap of 48 active fires for UHD 620 budgets.

use glam::{Vec2, Vec3};

use super::breach::passes;
use super::{Town, FLOORS};
use crate::game::models::town::panels::{panels, Stuff};
use crate::game::models::town::Solid;

/// Hard cap on simultaneous burning panels across the map.
pub const MAX_FIRES: usize = 48;
/// Simulation cadence (5 Hz) to keep CPU cost negligible.
const FIRE_STEP: f32 = 0.20;
/// Minimum spacing between two active fires on the same storey (coalescing).
const COALESCE: f32 = 1.15;
/// Reach of radiant heat inside a building, and between neighboring buildings downwind.
const SPREAD_IN: f32 = 3.8;
const SPREAD_WIND: f32 = 9.0;

#[derive(Copy, Clone, Debug)]
pub struct Burn {
    pub building: u16,
    pub panel: u16,
    /// Remaining fuel fraction (1.0 -> 0.0).
    pub fuel: f32,
    /// Cached world-space center of the burning panel.
    pub at: Vec3,
    /// Outer wall or roof panel (exposed to rain and wind).
    pub outer: bool,
}

impl Town {
    /// Active panel fires across all buildings.
    pub fn fires(&self) -> &[Burn] {
        &self.ruins.fires
    }

    /// Number of active panel fires across all buildings.
    pub fn fire_count(&self) -> usize {
        self.ruins.fires.len()
    }

    /// Drains any wood-creaking positions emitted since the last frame.
    pub fn take_creaks(&mut self, out: &mut Vec<Vec3>) {
        out.append(&mut self.ruins.creaks);
    }

    /// Radiates `amount` of heat at `at` over `reach` meters. Ignites wood and furniture;
    /// brick, concrete and metal never ignite. Returns how many new panels caught fire.
    pub fn heat_fire(&mut self, at: Vec3, reach: f32, amount: f32) -> usize {
        if amount <= 0.0 || reach <= 0.0 || self.ruins.fires.len() >= MAX_FIRES {
            return 0;
        }
        let mut lit = 0usize;
        for i in 0..self.buildings.len() {
            if self.buildings[i].gap(at) >= reach {
                continue;
            }
            let p = panels(self.buildings[i].kind);
            let local = self.buildings[i].local(at);
            let mut candidates: Vec<(usize, f32)> = Vec::new();
            for (n, q) in p.list.iter().enumerate() {
                if !q.stuff.flammable() || q.hp.is_infinite() {
                    continue;
                }
                if self.buildings[i].wreck.as_ref().is_some_and(|w| w.hp[n] <= 0.0) {
                    continue;
                }
                let face = local.clamp(q.span.0, q.span.1);
                let d = face.distance(local);
                if d < reach {
                    let gain = amount * (1.0 - d / reach);
                    if gain > 0.01 {
                        candidates.push((n, gain));
                    }
                }
            }
            if candidates.is_empty() {
                continue;
            }
            self.ensure_wreck(i, p);
            let mut to_light: Vec<usize> = Vec::new();
            {
                let w = self.buildings[i].wreck.as_mut().expect("just made");
                for (n, gain) in candidates {
                    if w.hp[n] <= 0.0 {
                        continue;
                    }
                    let mult = if p.list[n].stuff == Stuff::Soft { 1.6 } else { 1.0 };
                    w.heat[n] = (w.heat[n] + gain * mult).min(1.5);
                    if w.heat[n] >= 1.0 {
                        to_light.push(n);
                    }
                }
            }
            for n in to_light {
                if self.ignite_panel(i, n) {
                    lit += 1;
                }
            }
        }
        lit
    }

    /// Directly ignites the first flammable ground-floor panel of building `i` (for console/tests).
    pub fn ignite_building(&mut self, i: usize) -> bool {
        let Some(b) = self.buildings.get(i) else { return false };
        let p = panels(b.kind);
        let first = p
            .list
            .iter()
            .enumerate()
            .find(|(n, q)| {
                q.stuff.flammable()
                    && !q.hp.is_infinite()
                    && q.storey == 0
                    && b.wreck.as_ref().is_none_or(|w| w.hp[*n] > 0.0)
            })
            .or_else(|| {
                p.list.iter().enumerate().find(|(n, q)| {
                    q.stuff.flammable()
                        && !q.hp.is_infinite()
                        && b.wreck.as_ref().is_none_or(|w| w.hp[*n] > 0.0)
                })
            })
            .map(|(n, _)| n);
        let Some(n) = first else { return false };
        self.ensure_wreck(i, p);
        self.ignite_panel(i, n)
    }

    /// Attempts to start an active fire on `(i, n)`. Respects `MAX_FIRES` and spatial coalescing.
    fn ignite_panel(&mut self, i: usize, n: usize) -> bool {
        if self.ruins.fires.len() >= MAX_FIRES {
            return false;
        }
        let p = panels(self.buildings[i].kind);
        let q = &p.list[n];
        if !q.stuff.flammable() || q.hp.is_infinite() {
            return false;
        }
        if self.buildings[i].wreck.as_ref().is_none_or(|w| w.hp[n] <= 0.0) {
            return false;
        }
        let at = self.buildings[i].place(q.middle());
        // Avoid duplicating or packing fires closer than COALESCE on the same storey.
        if self.ruins.fires.iter().any(|f| {
            (f.building as usize == i && f.panel as usize == n)
                || (f.building as usize == i && (f.at.y - at.y).abs() < 1.0 && f.at.distance_squared(at) < COALESCE * COALESCE)
        }) {
            return false;
        }
        let storey = q.storey as usize;
        let open_bit = 1u8 << storey;
        let needs_open = self.buildings[i].wreck.as_ref().is_some_and(|w| w.open & open_bit == 0);
        if needs_open {
            let mut wreck = self.buildings[i].wreck.take().expect("checked");
            self.open_floor(i, p, &mut wreck, storey);
            wreck.open |= open_bit;
            self.buildings[i].wreck = Some(wreck);
        }
        if let Some(w) = self.buildings[i].wreck.as_mut() {
            w.heat[n] = 1.0;
            w.char[n] = w.char[n].max(0.15);
            w.char_band[n] = (w.char[n] * 4.0) as u8;
        }
        self.ruins.fires.push(Burn {
            building: i as u16,
            panel: n as u16,
            fuel: 1.0,
            at,
            outer: q.outer,
        });
        self.redraw(i);
        true
    }

    /// Water or fire extinguisher cools and extinguishes burning panels within `reach` of `at`.
    pub fn quench_fire(&mut self, at: Vec3, reach: f32, strength: f32) -> bool {
        if self.ruins.fires.is_empty() || reach <= 0.0 || strength <= 0.0 {
            return false;
        }
        let mut worked = false;
        let mut k = 0;
        while k < self.ruins.fires.len() {
            let f = self.ruins.fires[k];
            if f.at.distance(at) <= reach {
                worked = true;
                if let Some(w) = self.buildings[f.building as usize].wreck.as_mut() {
                    w.heat[f.panel as usize] = (w.heat[f.panel as usize] - strength).max(0.0);
                    if w.heat[f.panel as usize] < 0.25 {
                        self.ruins.fires.swap_remove(k);
                        continue;
                    }
                }
            }
            k += 1;
        }
        worked
    }

    /// Advances active building fires at 5 Hz. Zero work and zero allocations when no fires exist.
    pub fn update_fires(&mut self, dt: f32, wind: Vec3, rain: f32) {
        if self.ruins.fires.is_empty() {
            self.ruins.fire_tick = 0.0;
            return;
        }
        self.ruins.fire_tick += dt;
        if self.ruins.fire_tick < FIRE_STEP {
            return;
        }
        let step = self.ruins.fire_tick.min(0.4);
        self.ruins.fire_tick = 0.0;

        let wind_xz = Vec2::new(wind.x, wind.z);
        let wind_speed = wind_xz.length();
        let wind_dir = if wind_speed > 0.1 { wind_xz / wind_speed } else { Vec2::ZERO };

        let mut dirty_buildings: [bool; 64] = [false; 64];
        let mut burn_hits: Vec<(usize, usize, f32)> = Vec::new();
        let mut to_ignite: Vec<(usize, usize)> = Vec::new();

        // 1. Consume fuel, darken char, check rain extinction, and collect panel damage.
        let mut k = 0;
        while k < self.ruins.fires.len() {
            let f = &mut self.ruins.fires[k];
            let (bi, pn) = (f.building as usize, f.panel as usize);
            let p = panels(self.buildings[bi].kind);
            let q = &p.list[pn];
            let Some(w) = self.buildings[bi].wreck.as_mut() else {
                self.ruins.fires.swap_remove(k);
                continue;
            };
            if w.hp[pn] <= 0.0 {
                self.ruins.fires.swap_remove(k);
                continue;
            }
            if rain > 0.05 && f.outer {
                w.heat[pn] = (w.heat[pn] - rain * 0.45 * step).max(0.0);
                if w.heat[pn] < 0.25 {
                    self.ruins.fires.swap_remove(k);
                    continue;
                }
            }
            let burn_s = q.stuff.burn_seconds().max(10.0);
            f.fuel -= step / burn_s;
            let new_char = (1.0 - f.fuel.clamp(0.0, 1.0)).max(w.char[pn]);
            w.char[pn] = new_char;
            let band = (new_char * 4.0) as u8;
            if band != w.char_band[pn] {
                w.char_band[pn] = band;
                if bi < dirty_buildings.len() {
                    dirty_buildings[bi] = true;
                }
            }
            let dmg = if f.fuel <= 0.0 { w.hp[pn] + 1.0 } else { q.hp * (step / burn_s) };
            burn_hits.push((bi, pn, dmg));
            if f.fuel <= 0.0 {
                self.ruins.fires.swap_remove(k);
            } else {
                k += 1;
            }
        }

        // 2. Radiate heat to neighboring panels (and downwind houses) while below MAX_FIRES.
        if self.ruins.fires.len() < MAX_FIRES {
            let fire_count = self.ruins.fires.len();
            let mut blockers: Vec<wiel_engine::math::Aabb> = Vec::with_capacity(32);
            let mut heated: Vec<(usize, f32)> = Vec::with_capacity(32);
            for fi in 0..fire_count {
                let f = self.ruins.fires[fi];
                let (bi, pn) = (f.building as usize, f.panel as usize);
                let p = panels(self.buildings[bi].kind);

                // Pre-filter nearby non-combustible firebreak boxes ONCE per fire (avoids O(P^2)).
                let b = &self.buildings[bi];
                let src_local = p.list[pn].middle();
                let src_storey = p.list[pn].storey;
                blockers.clear();
                if let Some(w) = b.wreck.as_ref() {
                    for (k, r) in p.list.iter().enumerate() {
                        if k != pn
                            && !r.stuff.flammable()
                            && r.solid == Solid::Body
                            && w.hp[k] > 0.0
                            && r.storey.abs_diff(src_storey) <= 1
                            && src_local.clamp(r.lo, r.hi).distance_squared(src_local) <= SPREAD_IN * SPREAD_IN
                        {
                            blockers.push(wiel_engine::math::Aabb { min: r.lo, max: r.hi });
                        }
                    }
                }

                // Radiate inside the same building.
                heated.clear();
                let spread_sq = SPREAD_IN * SPREAD_IN;
                for (m, r) in p.list.iter().enumerate() {
                    if m == pn || !r.stuff.flammable() || r.hp.is_infinite() {
                        continue;
                    }
                    if b.wreck.as_ref().is_some_and(|w| w.hp[m] <= 0.0) {
                        continue;
                    }
                    let rm = r.middle();
                    let diff = rm - src_local;
                    let d2 = diff.length_squared();
                    if d2 > spread_sq {
                        continue;
                    }
                    let d = d2.sqrt();
                    if d >= 0.25 && !blockers.is_empty() {
                        let ray_dir = diff / d;
                        if blockers.iter().any(|box_r| passes(box_r, src_local, ray_dir, d)) {
                            continue;
                        }
                    }
                    // Heat rises strongly to upper floors/ceilings; wind biases horizontally.
                    let rise = if diff.y > 0.4 { 1.45 } else if diff.y < -0.4 { 0.72 } else { 1.0 };
                    let world_diff = b.place(rm) - f.at;
                    let w_bias = if wind_speed > 0.1 {
                        let aligned = Vec2::new(world_diff.x, world_diff.z).normalize_or_zero().dot(wind_dir);
                        (1.0 + 0.35 * aligned * (wind_speed / 8.0).min(1.5)).max(0.55)
                    } else {
                        1.0
                    };
                    let soft_mult = if r.stuff == Stuff::Soft { 1.8 } else { 1.0 };
                    let gain = 0.18 * (1.0 - d / SPREAD_IN).max(0.15) * rise * w_bias * soft_mult * step;
                    heated.push((m, gain));
                }
                if let Some(w) = self.buildings[bi].wreck.as_mut() {
                    for &(m, gain) in &heated {
                        w.heat[m] = (w.heat[m] + gain).min(1.5);
                        if w.heat[m] >= 1.0 {
                            to_ignite.push((bi, m));
                        }
                    }
                }

                // Downwind spread to neighboring buildings (wind carries embers across narrow gaps).
                if f.outer && wind_speed > 0.5 {
                    let reach = (SPREAD_WIND * (wind_speed / 6.0).clamp(0.6, 1.4)).min(12.0);
                    for bj in 0..self.buildings.len() {
                        if bj == bi {
                            continue;
                        }
                        if self.buildings[bj].gap(f.at) > reach {
                            continue;
                        }
                        let to_other = (self.buildings[bj].at - self.buildings[bi].at).normalize_or_zero();
                        if to_other.dot(wind_dir) < 0.25 {
                            continue;
                        }
                        let pb = panels(self.buildings[bj].kind);
                        let local_f = self.buildings[bj].local(f.at);
                        let best = pb
                            .list
                            .iter()
                            .enumerate()
                            .filter(|(m, r)| {
                                r.outer
                                    && r.stuff.flammable()
                                    && !r.hp.is_infinite()
                                    && self.buildings[bj].wreck.as_ref().is_none_or(|w| w.hp[*m] > 0.0)
                            })
                            .map(|(m, r)| (m, r.middle().distance(local_f)))
                            .filter(|&(_, d)| d <= reach)
                            .min_by(|a, b| a.1.total_cmp(&b.1));
                        if let Some((m, d)) = best {
                            self.ensure_wreck(bj, pb);
                            let w = self.buildings[bj].wreck.as_mut().expect("just made");
                            w.heat[m] = (w.heat[m] + 0.12 * (1.0 - d / reach).max(0.2) * step).min(1.5);
                            if w.heat[m] >= 1.0 {
                                to_ignite.push((bj, m));
                            }
                        }
                    }
                }
            }
        }

        // 3. Apply panel burn damage (and collapse consumed panels via `self.damage`).
        let mut by_b: Vec<usize> = burn_hits.iter().map(|h| h.0).collect();
        by_b.sort_unstable();
        by_b.dedup();
        for bi in by_b {
            let hits: Vec<(usize, f32)> = burn_hits.iter().filter(|h| h.0 == bi).map(|h| (h.1, h.2)).collect();
            self.damage(bi, &hits, None);
            if bi < dirty_buildings.len() {
                dirty_buildings[bi] = false; // `damage` already redrew if touched
            }
        }

        // 4. Ignite newly heated panels (respecting MAX_FIRES).
        for (bi, pn) in to_ignite {
            if self.ruins.fires.len() >= MAX_FIRES {
                break;
            }
            if self.ignite_panel(bi, pn) && bi < dirty_buildings.len() {
                dirty_buildings[bi] = false;
            }
        }

        // 5. Redraw buildings whose char band crossed a threshold without breaking yet.
        for (bi, dirty) in dirty_buildings.into_iter().enumerate() {
            if dirty && bi < self.buildings.len() && self.buildings[bi].wreck.is_some() {
                let p = panels(self.buildings[bi].kind);
                let mut open_any = false;
                for k in 0..FLOORS {
                    if self.buildings[bi].wreck.as_ref().is_some_and(|w| w.open >> k & 1 == 1) {
                        open_any = true;
                        break;
                    }
                }
                if open_any {
                    let _ = p;
                    self.redraw(bi);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::town::Kind;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::world::World;

    const DT: f32 = 0.2;

    fn snow_village() -> World {
        set_ground_profile(GroundProfile::SnowTown);
        World::generate(MapId::SnowTown)
    }

    #[test]
    fn wooden_house_burns_down_in_two_to_three_minutes_within_fire_cap() {
        let mut world = snow_village();
        let town = world.town.as_mut().unwrap();
        // Pick a wooden house in SNOW TOWN (most structural panels are wood).
        let idx = town
            .buildings
            .iter()
            .position(|b| {
                let p = panels(b.kind);
                let beams = p.list.iter().filter(|q| q.beam).count();
                let wood = p.list.iter().filter(|q| q.beam && q.stuff == Stuff::Wood).count();
                beams > 20 && wood * 2 >= beams
            })
            .expect("SNOW TOWN has wooden houses");
        assert!(town.ignite_building(idx));
        let mut max_seen = 0usize;
        for _ in 0..(170.0 / DT) as usize {
            town.update_fires(DT, Vec3::new(2.0, 0.0, 0.0), 0.0);
            town.update_ruins(DT);
            max_seen = max_seen.max(town.fire_count());
            assert!(town.fire_count() <= MAX_FIRES, "exceeded 48-fire cap: {}", town.fire_count());
        }
        let r = town.report(idx);
        assert!(max_seen >= 6, "fire should spread across panels, peak={max_seen}");
        assert!(r.gone as f32 >= r.panels as f32 * 0.65, "wooden house should largely burn/collapse in 2-3 min: {r:?}");
    }

    #[test]
    fn brick_and_concrete_do_not_ignite_and_extinguisher_quenches_fire() {
        set_ground_profile(GroundProfile::Town);
        let mut world = World::generate(MapId::Town);
        let town = world.town.as_mut().unwrap();
        // Find a brick/concrete building's outer stone/brick wall.
        let idx = town
            .buildings
            .iter()
            .position(|b| b.kind == Kind::HouseA)
            .expect("TOWN has HouseA");
        let brick_panel = panels(Kind::HouseA)
            .list
            .iter()
            .find(|q| q.outer && q.stuff == Stuff::Brick)
            .expect("HouseA has brick walls");
        let at = town.buildings[idx].place(brick_panel.middle());
        // Heating only a small radius on the brick face should not ignite the brick panel itself.
        let _ = town.heat_fire(at, 0.4, 5.0);
        assert!(
            town.fires().iter().all(|f| panels(town.buildings[f.building as usize].kind).list[f.panel as usize].stuff.flammable()),
            "brick/concrete must never ignite"
        );

        // Now ignite a wooden house in SNOW TOWN and extinguish it.
        let mut snow = snow_village();
        let stown = snow.town.as_mut().unwrap();
        let widx = stown
            .buildings
            .iter()
            .position(|b| panels(b.kind).list.iter().any(|q| q.outer && q.stuff == Stuff::Wood))
            .unwrap();
        assert!(stown.ignite_building(widx));
        let fire_pos = stown.fires()[0].at;
        assert!(stown.quench_fire(fire_pos, 3.0, 2.0));
        assert_eq!(stown.fire_count(), 0, "extinguisher/water must put out panel fire");
    }

    #[test]
    fn fire_cap_never_exceeds_48_across_whole_town() {
        let mut world = snow_village();
        let town = world.town.as_mut().unwrap();
        for i in 0..town.buildings.len() {
            town.ignite_building(i);
        }
        assert!(town.fire_count() <= MAX_FIRES);
        for _ in 0..100 {
            town.update_fires(DT, Vec3::new(5.0, 0.0, 1.0), 0.0);
            assert!(town.fire_count() <= MAX_FIRES, "cap broken: {}", town.fire_count());
        }
    }
}
