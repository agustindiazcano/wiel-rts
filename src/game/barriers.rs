//! Destructible doors (sci-fi bulkheads and wooden doors) and barricadable windows.
//! Sci-fi doors can be welded shut and unwelded with a Welding Torch; wooden doors and windows can
//! be boarded up with wooden planks using a Hammer. Hostiles batter closed/welded/barricaded
//! openings, and gunfire or explosives can break them down.

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::ids::MeshId;
use crate::game::models::terrain_height;

/// Maximum interactive openings on a map (zero heap growth after startup).
pub const MAX_OPENINGS: usize = 64;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum OpeningKind {
    /// Metal sci-fi station bulkhead: can be opened, closed, welded shut, and unwelded.
    SciFiDoor,
    /// Human wooden door: can be opened, closed, and barricaded with planks.
    WoodDoor,
    /// Building window: can be barricaded with wooden planks using a hammer.
    Window,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum OpeningState {
    Open,
    Closed,
    Welded,
    Barricaded,
    Broken,
}

#[derive(Copy, Clone, Debug)]
pub struct Opening {
    pub pos: Vec3,
    /// Facing normal angle around Y (0 = normal points along +Z).
    pub yaw: f32,
    pub half_w: f32,
    pub height: f32,
    pub sill_y: f32,
    pub kind: OpeningKind,
    pub state: OpeningState,
    pub hp: f32,
    pub max_hp: f32,
    /// 0.0..=1.0 weld seal progress (SciFiDoor).
    pub weld: f32,
    /// 0..=4 wooden planks nailed across (WoodDoor / Window).
    pub planks: u8,
    pub max_planks: u8,
    /// Partial progress toward nailing the next plank (0.0..=1.0).
    pub plank_work: f32,
}

impl Opening {
    pub fn scifi_door(pos: Vec3, yaw: f32) -> Self {
        Self {
            pos,
            yaw,
            half_w: 1.25,
            height: 2.5,
            sill_y: 0.0,
            kind: OpeningKind::SciFiDoor,
            state: OpeningState::Closed,
            hp: 400.0,
            max_hp: 400.0,
            weld: 0.0,
            planks: 0,
            max_planks: 0,
            plank_work: 0.0,
        }
    }

    pub fn wood_door(pos: Vec3, yaw: f32) -> Self {
        Self {
            pos,
            yaw,
            half_w: 1.0,
            height: 2.2,
            sill_y: 0.0,
            kind: OpeningKind::WoodDoor,
            state: OpeningState::Closed,
            hp: 150.0,
            max_hp: 150.0,
            weld: 0.0,
            planks: 0,
            max_planks: 4,
            plank_work: 0.0,
        }
    }

    pub fn window(pos: Vec3, yaw: f32) -> Self {
        Self {
            pos,
            yaw,
            half_w: 0.95,
            height: 1.3,
            sill_y: 0.95,
            kind: OpeningKind::Window,
            state: OpeningState::Open,
            hp: 0.0,
            max_hp: 300.0,
            weld: 0.0,
            planks: 0,
            max_planks: 4,
            plank_work: 0.0,
        }
    }

    /// True if units (or enemies) can walk through this opening right now.
    pub fn passable(&self) -> bool {
        match self.kind {
            OpeningKind::Window => false, // Windows block walking; barricades block climbing/shots/zombies
            OpeningKind::SciFiDoor | OpeningKind::WoodDoor => {
                matches!(self.state, OpeningState::Open | OpeningState::Broken)
            }
        }
    }

    /// True if this opening blocks enemy passage or bullets right now.
    pub fn blocks_enemies(&self) -> bool {
        matches!(self.state, OpeningState::Closed | OpeningState::Welded | OpeningState::Barricaded)
    }

    /// True if this opening can be welded or unwelded.
    pub fn is_weldable(&self) -> bool {
        self.kind == OpeningKind::SciFiDoor && self.state != OpeningState::Broken
    }

    /// True if wooden planks can be nailed onto this opening.
    pub fn is_barricadable(&self) -> bool {
        matches!(self.kind, OpeningKind::WoodDoor | OpeningKind::Window) && self.planks < self.max_planks
    }

    pub fn flat(&self) -> Vec2 {
        Vec2::new(self.pos.x, self.pos.z)
    }

    pub fn normal(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }

    pub fn right(&self) -> Vec2 {
        Vec2::new(self.yaw.cos(), -self.yaw.sin())
    }

    /// World-space AABB for pathfinding when this opening blocks passage.
    pub fn blocking_aabb(&self) -> Option<wiel_engine::math::Aabb> {
        if self.passable() {
            return None;
        }
        let r = self.right().abs() * self.half_w + self.normal().abs() * 0.25;
        let c = self.flat();
        Some(wiel_engine::math::Aabb {
            min: Vec3::new(c.x - r.x, self.pos.y + self.sill_y, c.y - r.y),
            max: Vec3::new(c.x + r.x, self.pos.y + self.sill_y + self.height, c.y + r.y),
        })
    }

    /// Advances welding (unweld = false) or cutting/unwelding (unweld = true).
    /// Returns true if the passability state changed (caller should touch Nav).
    pub fn apply_weld(&mut self, dt: f32, unweld: bool) -> bool {
        if !self.is_weldable() {
            return false;
        }
        let was_passable = self.passable();
        if unweld {
            self.weld = (self.weld - dt / 2.2).max(0.0);
            if self.weld <= 0.0 {
                self.state = OpeningState::Open;
                self.max_hp = 400.0;
                self.hp = self.hp.min(self.max_hp);
            }
        } else {
            if self.state == OpeningState::Open {
                self.state = OpeningState::Closed;
            }
            self.weld = (self.weld + dt / 2.6).min(1.0);
            self.max_hp = 400.0 + 600.0 * self.weld;
            self.hp = (self.hp + 240.0 * dt).min(self.max_hp);
            if self.weld >= 1.0 {
                self.state = OpeningState::Welded;
            }
        }
        self.passable() != was_passable
    }

    /// Advances nailing a wooden plank onto a window or wooden door.
    /// Returns `(consumed_plank, nav_changed)`.
    pub fn apply_barricade(&mut self, dt: f32) -> (bool, bool) {
        if !self.is_barricadable() {
            return (false, false);
        }
        let was_passable = self.passable();
        self.plank_work += dt / 0.9;
        if self.plank_work >= 1.0 {
            self.plank_work = 0.0;
            self.planks = (self.planks + 1).min(self.max_planks);
            self.state = OpeningState::Barricaded;
            let base = if self.kind == OpeningKind::WoodDoor { 150.0 } else { 0.0 };
            self.max_hp = base + self.planks as f32 * 75.0;
            self.hp = (self.hp + 75.0).min(self.max_hp);
            return (true, self.passable() != was_passable);
        }
        (false, false)
    }

    /// Toggles open/closed for an unwelded, unbarricaded intact door.
    pub fn toggle_open(&mut self) -> bool {
        if !matches!(self.kind, OpeningKind::SciFiDoor | OpeningKind::WoodDoor) {
            return false;
        }
        match self.state {
            OpeningState::Open => {
                self.state = OpeningState::Closed;
                true
            }
            OpeningState::Closed => {
                self.state = OpeningState::Open;
                true
            }
            _ => false,
        }
    }

    /// Deals damage to this opening (bullets, melee battering, or explosives).
    /// Returns true if the opening broke or lost a barrier layer (caller should touch Nav).
    pub fn damage(&mut self, amount: f32) -> bool {
        if !self.blocks_enemies() || amount <= 0.0 {
            return false;
        }
        let was_passable = self.passable();
        self.hp = (self.hp - amount).max(0.0);
        if self.planks > 0 {
            let needed_planks = ((self.hp / 75.0).ceil() as u8).min(self.planks);
            self.planks = needed_planks;
            if self.planks == 0 && self.kind == OpeningKind::Window {
                self.state = OpeningState::Open;
                self.hp = 0.0;
                return self.passable() != was_passable;
            }
        }
        if self.hp <= 0.0 {
            self.weld = 0.0;
            self.planks = 0;
            self.state = OpeningState::Broken;
        }
        self.passable() != was_passable
    }

    /// Local-space collision pushout for a circle of `radius` at `p`.
    pub fn resolve_circle(&self, p: Vec2, radius: f32) -> Vec2 {
        if self.passable() || self.kind == OpeningKind::Window {
            return p;
        }
        let rel = p - self.flat();
        let right = self.right();
        let normal = self.normal();
        let lx = rel.dot(right);
        let lz = rel.dot(normal);
        let hw = self.half_w;
        let hd = 0.22;
        let cx = lx.clamp(-hw, hw);
        let cz = lz.clamp(-hd, hd);
        let dx = lx - cx;
        let dz = lz - cz;
        let d2 = dx * dx + dz * dz;
        if d2 >= radius * radius {
            return p;
        }
        let (nx, nz) = if d2 > 1e-6 {
            let d = d2.sqrt();
            let push = radius - d;
            (dx / d * push, dz / d * push)
        } else {
            let push = hd + radius - lz.abs();
            (0.0, if lz >= 0.0 { push } else { -push })
        };
        p + right * nx + normal * nz
    }

    /// Ray test against a solid closed/welded/barricaded opening.
    pub fn trace(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Option<f32> {
        if !self.blocks_enemies() {
            return None;
        }
        let n = self.normal();
        let n3 = Vec3::new(n.x, 0.0, n.y);
        let denom = dir.dot(n3);
        if denom.abs() < 1e-4 {
            return None;
        }
        let t = (self.pos - origin).dot(n3) / denom;
        if t < 0.0 || t > max_t {
            return None;
        }
        let hit = origin + dir * t;
        let y_lo = self.pos.y + self.sill_y;
        let y_hi = y_lo + self.height;
        if hit.y < y_lo || hit.y > y_hi {
            return None;
        }
        let rel = Vec2::new(hit.x - self.pos.x, hit.z - self.pos.z);
        if rel.dot(self.right()).abs() <= self.half_w {
            Some(t)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug)]
pub struct Barriers {
    pub list: Vec<Opening>,
}

impl Default for Barriers {
    fn default() -> Self {
        Self { list: Vec::with_capacity(MAX_OPENINGS) }
    }
}

impl Barriers {
    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn push(&mut self, opening: Opening) -> usize {
        let idx = self.list.len();
        if idx < MAX_OPENINGS {
            self.list.push(opening);
        }
        idx
    }

    pub fn resolve_circle(&self, mut p: Vec2, radius: f32) -> Vec2 {
        for o in &self.list {
            p = o.resolve_circle(p, radius);
        }
        p
    }

    pub fn trace(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Option<(f32, usize)> {
        let mut best = None;
        let mut limit = max_t;
        for (i, o) in self.list.iter().enumerate() {
            if let Some(t) = o.trace(origin, dir, limit) {
                limit = t;
                best = Some((t, i));
            }
        }
        best
    }

    pub fn nearest(&self, p: Vec2, max_dist: f32) -> Option<usize> {
        self.list
            .iter()
            .enumerate()
            .filter(|(_, o)| o.flat().distance(p) <= max_dist)
            .min_by(|(_, a), (_, b)| a.flat().distance_squared(p).total_cmp(&b.flat().distance_squared(p)))
            .map(|(i, _)| i)
    }

    /// Applies explosion damage to all openings within `radius`. Returns true if any changed passability.
    pub fn blast(&mut self, center: Vec3, radius: f32, damage: f32) -> bool {
        let mut changed = false;
        let reach = radius + 1.4;
        for o in &mut self.list {
            let d = Vec2::new(center.x, center.z).distance(o.flat());
            if d <= reach {
                let falloff = (1.0 - d / reach).clamp(0.25, 1.0);
                changed |= o.damage(damage * falloff);
            }
        }
        changed
    }

    pub fn render(&self, renderer: &mut Renderer) {
        for o in &self.list {
            let base_y = o.pos.y.max(terrain_height(o.pos.x, o.pos.z));
            let rot = Quat::from_rotation_y(o.yaw);
            let center = Vec3::new(o.pos.x, base_y, o.pos.z);

            match o.kind {
                OpeningKind::SciFiDoor => {
                    // Frame pillars + header
                    let frame_col = [0.34, 0.38, 0.44, 1.0];
                    for side in [-1.0_f32, 1.0] {
                        let p = center + rot * Vec3::new(side * (o.half_w + 0.14), o.height * 0.5, 0.0);
                        let m = Mat4::from_scale_rotation_translation(Vec3::new(0.26, o.height, 0.36), rot, p);
                        renderer.submit(MeshId::Box, InstanceRaw::new(m, frame_col), p, 2.0);
                    }
                    let top = center + Vec3::Y * (o.height + 0.16);
                    let m = Mat4::from_scale_rotation_translation(Vec3::new(o.half_w * 2.0 + 0.56, 0.32, 0.40), rot, top);
                    renderer.submit(MeshId::Box, InstanceRaw::new(m, frame_col), top, 2.5);

                    // Door leaf
                    match o.state {
                        OpeningState::Closed | OpeningState::Welded => {
                            let dmg = (o.hp / o.max_hp.max(1.0)).clamp(0.2, 1.0);
                            let leaf_col = [0.46 * dmg, 0.52 * dmg, 0.58 * dmg, 1.0];
                            let p = center + Vec3::Y * (o.height * 0.5);
                            let m = Mat4::from_scale_rotation_translation(Vec3::new(o.half_w * 1.96, o.height - 0.06, 0.16), rot, p);
                            renderer.submit(MeshId::Box, InstanceRaw::new(m, leaf_col), p, 2.2);
                            // Glowing weld seam bars
                            if o.weld > 0.05 {
                                let weld_col = if o.state == OpeningState::Welded {
                                    [1.0, 0.58, 0.16, 1.0]
                                } else {
                                    [1.0, 0.80, 0.30, 1.0]
                                };
                                for h_frac in [0.28_f32, 0.55, 0.80] {
                                    let wp = center + rot * Vec3::new(0.0, o.height * h_frac, 0.11);
                                    let wm = Mat4::from_scale_rotation_translation(
                                        Vec3::new(o.half_w * 1.8 * o.weld, 0.09, 0.06),
                                        rot,
                                        wp,
                                    );
                                    renderer.submit(MeshId::Box, InstanceRaw::new(wm, weld_col), wp, 1.5);
                                }
                            }
                        }
                        OpeningState::Open => {
                            // Retracted edge visible inside frame
                            let p = center + rot * Vec3::new(o.half_w - 0.12, o.height * 0.5, 0.0);
                            let m = Mat4::from_scale_rotation_translation(Vec3::new(0.20, o.height - 0.06, 0.16), rot, p);
                            renderer.submit(MeshId::Box, InstanceRaw::new(m, [0.36, 0.44, 0.50, 1.0]), p, 1.5);
                        }
                        OpeningState::Broken | OpeningState::Barricaded => {}
                    }
                }
                OpeningKind::WoodDoor => {
                    let frame_col = [0.42, 0.28, 0.16, 1.0];
                    for side in [-1.0_f32, 1.0] {
                        let p = center + rot * Vec3::new(side * (o.half_w + 0.09), o.height * 0.5, 0.0);
                        let m = Mat4::from_scale_rotation_translation(Vec3::new(0.16, o.height, 0.24), rot, p);
                        renderer.submit(MeshId::Box, InstanceRaw::new(m, frame_col), p, 1.8);
                    }
                    if matches!(o.state, OpeningState::Closed | OpeningState::Barricaded) {
                        let p = center + Vec3::Y * (o.height * 0.5);
                        let m = Mat4::from_scale_rotation_translation(Vec3::new(o.half_w * 1.92, o.height - 0.06, 0.10), rot, p);
                        renderer.submit(MeshId::Box, InstanceRaw::new(m, [0.54, 0.36, 0.20, 1.0]), p, 2.0);
                    }
                    Self::draw_planks(renderer, center, rot, o.half_w, o.sill_y + 0.35, o.height - 0.5, o.planks);
                }
                OpeningKind::Window => {
                    let sill = center + Vec3::Y * o.sill_y;
                    let m = Mat4::from_scale_rotation_translation(Vec3::new(o.half_w * 2.0 + 0.22, 0.12, 0.28), rot, sill);
                    renderer.submit(MeshId::Box, InstanceRaw::new(m, [0.44, 0.30, 0.18, 1.0]), sill, 1.6);
                    Self::draw_planks(renderer, center, rot, o.half_w, o.sill_y + 0.22, o.height - 0.3, o.planks);
                }
            }
        }
    }

    fn draw_planks(renderer: &mut Renderer, center: Vec3, rot: Quat, half_w: f32, y0: f32, span: f32, planks: u8) {
        let wood = [0.68, 0.48, 0.24, 1.0];
        for k in 0..planks {
            let frac = (k as f32 + 0.5) / 4.0;
            let tilt = if k % 2 == 0 { 0.05 } else { -0.05 };
            let p = center + rot * Vec3::new(0.0, y0 + span * frac, 0.12);
            let pr = rot * Quat::from_rotation_z(tilt);
            let m = Mat4::from_scale_rotation_translation(Vec3::new(half_w * 2.15, 0.16, 0.05), pr, p);
            renderer.submit(MeshId::Box, InstanceRaw::new(m, wood), p, 1.5);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scifi_door_welds_unwelds_and_breaks_from_explosives() {
        let mut b = Barriers::default();
        let i = b.push(Opening::scifi_door(Vec3::new(0.0, 0.0, 5.0), 0.0));
        assert!(!b.list[i].passable());
        // Weld to 100%
        for _ in 0..30 {
            b.list[i].apply_weld(0.1, false);
        }
        assert_eq!(b.list[i].state, OpeningState::Welded);
        assert!(b.list[i].max_hp >= 999.0);
        // Unweld back to Open
        let mut changed = false;
        for _ in 0..30 {
            changed |= b.list[i].apply_weld(0.1, true);
        }
        assert!(changed && b.list[i].state == OpeningState::Open && b.list[i].passable());
        // Weld again and blow up with explosive blast
        for _ in 0..30 {
            b.list[i].apply_weld(0.1, false);
        }
        assert!(b.blast(Vec3::new(0.0, 0.5, 5.2), 5.0, 1200.0));
        assert_eq!(b.list[i].state, OpeningState::Broken);
        assert!(b.list[i].passable());
    }

    #[test]
    fn window_barricade_adds_planks_and_breaks() {
        let mut o = Opening::window(Vec3::ZERO, 0.0);
        assert_eq!(o.planks, 0);
        let mut consumed = 0;
        for _ in 0..40 {
            if o.apply_barricade(0.1).0 {
                consumed += 1;
            }
        }
        assert_eq!(consumed, 4);
        assert_eq!(o.planks, 4);
        assert_eq!(o.state, OpeningState::Barricaded);
        o.damage(400.0);
        assert_eq!(o.planks, 0);
        assert_eq!(o.state, OpeningState::Open);
    }
}
