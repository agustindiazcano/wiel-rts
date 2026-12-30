//! Joins cover, senses and the squad with the game: stealth, noises, orders to cover, and what the
//! player sees of all that.

use crate::game::wits::Wits;
use std::fmt::Write as _;

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::font::{draw_text, draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use wiel_engine::lighting::View;
use wiel_engine::types::InstanceRaw;
use winit::keyboard::KeyCode;

use super::allies::Role;
use super::cover::{self, Search};
use super::ids::MeshId;
use super::models::terrain_height;
use super::player::Stance;
use super::senses::{self, Noise, Senses};
use super::squad::{self, Say, CALL_TIME};
use super::weapons::WeaponKind;
use super::zombie::Prey;
use super::Game;

/// Cones of view drawn at once, and how far from the player.
const CONES: usize = 14;
const CONE_RANGE: f32 = 55.0;
/// Most noises kept between two updates.
const NOISES: usize = 64;

#[derive(Debug, Default)]
pub struct Tactics {
    /// The player and the squad go unseen: nobody shoots, and the enemy has to find them.
    pub stealth: bool,
    /// Shows what the selected soldiers, or the player, see and hear.
    pub cones: bool,
    /// How dark the map is, from 0 to 1.
    dark: f32,
    /// Share of the player that is behind something, from the closest hostile.
    pub sheltered: f32,
    /// Seconds left of the note about a hit on somebody who suspected nothing.
    ambush: f32,
    /// How open the eye of the HUD is, from 0 to 1.
    eye: f32,
}

fn over(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y) + y, p.y)
}

impl Game {
    pub fn set_stealth(&mut self, on: bool) {
        if self.tactics.stealth == on {
            return;
        }
        self.tactics.stealth = on;
        self.allies.squad.stealth = on;
        if on {
            if let Some(a) = self.allies.allies.iter().find(|a| a.ready()) {
                self.allies.squad.say(a.role, Say::Quiet);
            }
            if self.player.alive && self.player.stance == Stance::Standing && self.vehicles.driving.is_none() {
                self.player.toggle_stance(Stance::Crouched);
            }
        } else if self.player.stance == Stance::Crouched {
            self.player.stance = Stance::Standing;
        }
    }

    /// U goes unseen and M shows the cones of view. In the labs those keys belong to the experiments.
    pub(super) fn update_tactics(&mut self) {
        if self.lab.active || self.model_lab.active || self.effects_lab.active || !self.player.alive {
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::KeyU) {
            self.set_stealth(!self.tactics.stealth);
            self.sound.click();
        }
        if self.input.is_key_just_pressed(KeyCode::KeyM) {
            self.tactics.cones = !self.tactics.cones;
            self.sound.click();
        }
        self.tactics.dark = super::lighting::look(self.menu.time_of_day, self.world.map_id, 0.0, 0.0, None, View::Eye, None).lighting.flashlight.clamp(0.0, 1.0);
    }

    /// Something that the hostiles can hear.
    pub(super) fn noise(&mut self, at: Vec3, reach: f32) {
        if (self.tactics.stealth || self.zombies.closed || self.zombies.hunter().is_some()) && self.zombies.noises.len() < NOISES {
            self.zombies.noises.push(Noise { at: Vec2::new(at.x, at.z), reach });
        }
    }

    pub(super) fn shot_noise(&mut self, weapon: WeaponKind, muzzle: Vec3) {
        self.noise(muzzle, senses::loudness(weapon));
    }

    /// What the enemy perceives of the player on foot.
    pub(super) fn player_prey(&self, radius: f32, exposure: f32, height: f32, on_foot: bool) -> Prey {
        let (crouch, prone) = if on_foot { self.player.pose() } else { (0.0, 0.0) };
        let speed = self.player.velocity.length();
        let lit = self.flashlight(self.tactics.dark) > 0.0 && self.tactics.dark > 0.0;
        Prey {
            pos: self.player.position,
            radius,
            exposure,
            height,
            tall: cover::body_height(crouch, prone) + self.player.tall,
            stealth: (self.tactics.stealth || self.zombies.closed) && on_foot,
            shows: senses::visibility(crouch, prone, speed, self.tactics.dark, lit, self.muzzle_light_timer > 0.0),
            steps: senses::footsteps(speed, crouch, prone),
            lean: if on_foot { self.player.lean_out() } else { Vec2::ZERO },
            gaze: if self.camera.is_fps() { { let f = self.camera.fps_forward(); Vec2::new(f.x, f.z).normalize_or(Vec2::Y) } } else { self.player.forward_xz() },
            down: self.player.down.is_some(),
            firm: self.player.grip.firm() || self.player.thrown.off(),
        }
    }

    pub(super) fn ally_prey(&self, i: usize) -> Prey {
        let a = &self.allies.allies[i];
        let speed = a.velocity().length();
        Prey {
            pos: a.pos,
            radius: 0.42,
            exposure: a.exposure(),
            height: a.lift,
            tall: cover::body_height(a.crouch, a.prone),
            stealth: self.tactics.stealth || self.zombies.closed,
            shows: senses::visibility(a.crouch, a.prone, speed, self.tactics.dark, a.light, a.muzzle_timer > 0.0),
            steps: senses::footsteps(speed, a.crouch, a.prone),
            lean: super::lean::right_of(a.yaw) * a.tilt * super::lean::OUT,
            gaze: a.forward_xz(),
            down: false,
            firm: a.grip.firm() || a.thrown.off(),
        }
    }

    /// Goals of the field of paths of the hostiles: those they know of, and the places where they look.
    pub(super) fn guide_hostiles(&mut self, dt: f32) {
        self.zombies.tuning = self.menu.threat.senses;
        self.zombies.dark = self.tactics.dark;
        // Pack reload bitmask (bit 0 = player, bits 1.. = allies) so smart predators punish reloads.
        let mut rmask = u32::from(self.player.is_reloading());
        for (idx, a) in self.allies.allies.iter().enumerate().take(31) {
            if a.hp > 0.0 && a.reload > 0.0 {
                rmask |= 1u32 << (idx + 1);
            }
        }
        self.zombies.prey_reloading = rmask;
        self.direct_stalker(dt);
        // Refresh player & squad view cones on the coarse 4 m tactical grid (zero heap allocs).
        if self.zombies.alive_count() > 0 {
            let mut viewers = [crate::game::tactics_grid::Viewer { pos: Vec2::ZERO, forward: Vec2::Y, range: 0.0, cos_half: 0.5 }; 24];
            let mut nv = 0usize;
            for p in self.prey.iter().take(24) {
                if p.gaze.length_squared() > 0.01 {
                    viewers[nv] = crate::game::tactics_grid::Viewer {
                        pos: p.pos,
                        forward: p.gaze.normalize_or(Vec2::Y),
                        range: 28.0,
                        cos_half: 0.55, // ~113° forward cone
                    };
                    nv += 1;
                }
            }
            self.nav.refresh_sight(&viewers[..nv]);
            // Stamp active fire/toxin/radiation hazards into TacticalGrid so smart hostiles route around them.
            for pool in self.hazards.pools.iter().take(16) {
                if matches!(pool.stuff, super::hazards::Stuff::Fire | super::hazards::Stuff::Toxin | super::hazards::Stuff::Radiation) {
                    let r = pool.reach();
                    if r > 0.5 {
                        self.nav.tactical.stamp_blast(Vec2::new(pool.at.x, pool.at.z), r + 1.5, 42);
                    }
                }
            }
        }
        let hunted = self.prey.len().min(self.zombies.hunted);
        let mut leads = [Vec2::ZERO; 8];
        let n = if self.tactics.stealth || self.zombies.closed { self.zombies.leads(&mut leads) } else { 0 };
        let known = self.prey[..hunted].iter().filter(|p| !p.stealth).map(|p| Vec3::new(p.pos.x, p.height, p.pos.y));
        if self.zombies.alive_count() > 0 && (n > 0 || known.clone().next().is_some()) {
            self.nav.update_prey(dt, known.chain(leads[..n].iter().map(|l| Vec3::new(l.x, 0.0, l.y))));
        }
    }

    /// After the hostiles: what passed close to the squad, and how covered the player is.
    pub(super) fn feel_fire(&mut self, dt: f32) {
        self.tactics.ambush = if std::mem::take(&mut self.zombies.ambush) { 1.4 } else { (self.tactics.ambush - dt).max(0.0) };
        let seen = if self.tactics.stealth { self.zombies.suspicion(self.player.position, 70.0) } else { 0.0 };
        self.tactics.eye += (seen - self.tactics.eye) * (1.0 - (-7.0 * dt).exp());
        for s in &self.zombies.shots {
            self.allies.squad.feel(&mut self.allies.allies, s.muzzle, s.end);
        }
        let (at, feet) = (self.player.position, self.player.world_pos());
        let (crouch, prone) = self.player.pose();
        let closest = self.zombies.find_nearest_alive(at, 45.0).filter(|_| self.player.alive && self.player.aboard.is_none());
        self.tactics.sheltered = closest.map_or(0.0, |i| cover::shelter(&self.world, self.zombies.feet(i) + Vec3::Y * 1.45, feet, cover::body_height(crouch, prone)));
    }

    /// Where the enemy of an order comes from: the closest one to `goal`, or else beyond it.
    fn threat_to(&self, goal: Vec2) -> Vec2 {
        // Nobody knows about an enemy that nobody has seen.
        if let Some(t) = self.allies.squad.threat.filter(|t| t.distance(goal) < 80.0) {
            return t;
        }
        let (mut sum, mut n) = self.allies.selected_center();
        if n == 0.0 {
            (sum, n) = (self.player.position, 1.0);
        }
        goal + (goal - sum / n).normalize_or(Vec2::NEG_Y) * 40.0
    }

    fn can_man_cover(&self) -> bool {
        // In TOWN the orders already lead to floors and windows.
        self.nav.floors.is_none()
    }

    /// The soldiers just sent to `goal` take the places behind cover around it.
    pub fn order_cover(&mut self, goal: Vec2) -> usize {
        if !self.can_man_cover() {
            return 0;
        }
        let threat = self.threat_to(goal);
        squad::man_cover(&mut self.allies.allies, &self.world, goal, threat)
    }

    /// Same as `order_cover`, but with an explicit threat/facing target chosen by RMB-drag.
    pub fn order_cover_facing(&mut self, goal: Vec2, threat: Vec2) -> usize {
        if !self.can_man_cover() {
            return 0;
        }
        squad::man_cover(&mut self.allies.allies, &self.world, goal, threat)
    }

    /// Places behind cover that an order at the cursor would fill, on the ground.
    /// When dragging RMB in Command View, previews oriented cover + firing line + facing arrow.
    pub(super) fn render_cover(&self, renderer: &mut Renderer) {
        let n = self.allies.selected_count() as usize;
        if !self.camera.is_command() || n == 0 || self.menu.open || !self.can_man_cover() {
            return;
        }
        let drag = self.command_drag.filter(|&(a, b)| (b - a).length_squared() >= 0.64);
        if self.input.right_down && drag.is_none() {
            return;
        }
        let (goal, threat, drag_dir) = if let Some((anchor, end)) = drag {
            let dir = (end - anchor).normalize_or(Vec2::NEG_Y);
            (anchor, anchor + dir * 35.0, Some((dir, (end - anchor).length().clamp(1.4, 7.5))))
        } else {
            let Some(g) = self.pick_ground() else { return };
            (g, self.threat_to(g), None)
        };

        let mut taken = [Vec2::INFINITY; 8];
        let mut found = 0usize;
        for k in 0..n.min(taken.len()) {
            let s = Search { from: goal, threat, anchor: goal, leash: squad::order_reach(n), gap: 6.0, low_only: false, advance: 0.0, foe: false };
            let Some(spot) = cover::find(&self.world, &s, &taken[..k], |_| 0.0) else { break };
            taken[k] = spot.at;
            found += 1;
            // Blue behind a wall, green behind something to shoot over; the bar is on the side of the enemy.
            let color = if spot.is_low() { [0.25, 1.35, 0.45, 1.9] } else { [0.25, 0.75, 1.5, 1.9] };
            let at = over(spot.at, 0.05);
            let to = threat - spot.at;
            let turn = Quat::from_rotation_y(to.x.atan2(to.y));
            for (off, size) in [(Vec3::ZERO, Vec3::new(0.55, 0.03, 0.55)), (Vec3::Z * 0.42, Vec3::new(0.95, 0.05, 0.10))] {
                let mesh = if off == Vec3::ZERO { MeshId::Cylinder } else { MeshId::Box };
                let p = at + turn * off;
                renderer.submit(mesh, InstanceRaw::new(Mat4::from_scale_rotation_translation(size, turn, p), color), p, 1.0);
            }
        }

        // During an RMB facing drag, show open-ground firing-line ghosts for remaining troops + facing arrow.
        if let Some((dir, len)) = drag_dir {
            let right = Vec2::new(-dir.y, dir.x);
            let turn = Quat::from_rotation_y(dir.x.atan2(dir.y));
            let remaining = n.saturating_sub(found).min(12);
            if remaining > 0 {
                let per_row = remaining.min(6);
                let spacing = 1.85_f32;
                let ghost = [0.35, 1.25, 0.55, 1.55];
                for k in 0..remaining {
                    let row = k / per_row;
                    let col = k % per_row;
                    let row_len = (remaining - row * per_row).min(per_row);
                    let along = (col as f32 - (row_len.saturating_sub(1) as f32) * 0.5) * spacing;
                    let back = -(row as f32) * 1.75;
                    let pos = self.world.resolve_circle(goal + right * along + dir * back, 0.45);
                    let at = over(pos, 0.05);
                    renderer.submit(
                        MeshId::Cylinder,
                        InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::new(0.46, 0.03, 0.46), turn, at), ghost),
                        at,
                        0.8,
                    );
                    let tick = at + turn * (Vec3::Z * 0.36);
                    renderer.submit(
                        MeshId::Box,
                        InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::new(0.20, 0.04, 0.28), turn, tick), ghost),
                        tick,
                        0.6,
                    );
                }
            }
            // Directional facing arrow from anchor toward drag direction.
            let arrow_col = [0.45, 1.55, 0.55, 1.9];
            let mid = over(goal + dir * (len * 0.5), 0.07);
            renderer.submit(
                MeshId::Box,
                InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::new(0.16, 0.04, len), turn, mid), arrow_col),
                mid,
                len * 0.5 + 0.5,
            );
            let tip = goal + dir * len;
            for side in [-1.0_f32, 1.0] {
                let wing_turn = Quat::from_rotation_y(dir.x.atan2(dir.y) + side * 0.65);
                let wing_pos = over(tip - dir * 0.38 + right * (side * 0.28), 0.07);
                renderer.submit(
                    MeshId::Box,
                    InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::new(0.14, 0.04, 0.85), wing_turn, wing_pos), arrow_col),
                    wing_pos,
                    0.9,
                );
            }
        }
    }

    /// What hostiles see while the player goes unseen, and what one's own see with M.
    pub(super) fn render_cones(&self, renderer: &mut Renderer) {
        if self.menu.open || self.cinematic_active() || self.hide_hud {
            return;
        }
        let mut left = CONES;
        if self.tactics.stealth {
            let center = if self.camera.is_command() { Vec2::new(self.camera.target.x, self.camera.target.z) } else { self.player.position };
            self.zombies.for_each_within(center, CONE_RANGE, |i, _| {
                if left == 0 || self.world.veiled(self.zombies.feet(i)) {
                    return;
                }
                left -= 1;
                let (aware, ahead, s) = self.zombies.watch(i);
                let color = if aware >= 1.0 { [1.5, 0.15, 0.10, 1.9] } else if aware >= senses::SUSPECT { [1.4, 0.75, 0.10, 1.9] } else { [0.55, 0.85, 0.75, 1.5] };
                // As far as it would see the player as they are now.
                let (crouch, prone) = self.player.pose();
                let shows = senses::visibility(crouch, prone, self.player.velocity.length(), self.tactics.dark, false, false);
                cone(renderer, self.zombies.position(i), ahead, &s, s.sight * shows, color);
                // Out of the corner of the eye
                let yaw = ahead.x.atan2(ahead.y);
                let wide = senses::CORNER.min(std::f32::consts::PI - s.half) * 0.5;
                if wide > 0.02 {
                    for side in [-1.0, 1.0] {
                        arc(renderer, self.zombies.position(i), yaw + side * (s.half + wide), wide, s.sight * shows * senses::CORNER_SIGHT, 4, color);
                    }
                }
            });
        }
        if self.tactics.cones {
            let mine = [0.25, 0.80, 1.4, 1.7];
            for a in self.allies.allies.iter().filter(|a| a.selected && a.ready()).take(6) {
                let s = senses::soldier(a.weapon);
                cone(renderer, a.pos, a.forward_xz(), &s, s.sight, mine);
            }
            if self.player.alive && self.player.aboard.is_none() && !self.camera.is_fps() {
                let s = senses::soldier(self.player.inventory.active);
                cone(renderer, self.player.position, self.player.forward_xz(), &s, s.sight, mine);
                // How far its steps are heard
                let (crouch, prone) = self.player.pose();
                let reach = senses::footsteps(self.player.velocity.length(), crouch, prone);
                if reach > 0.5 {
                    arc(renderer, self.player.position, 0.0, std::f32::consts::PI, reach, 28, [1.3, 1.1, 0.35, 1.7]);
                }
            }
        }
    }

    pub(super) fn render_tactics_hud(&self, renderer: &mut Renderer) {
        let aspect = (self.screen_w / self.screen_h).max(0.5);
        let (h, w) = (0.0155, 0.0155 * 0.72 / aspect);
        let line = h;
        // Radio: the newest at the bottom
        let calls = self.allies.squad.calls.iter().flatten();
        for (k, c) in calls.enumerate() {
            let a = ((CALL_TIME - c.age) / 0.8).clamp(0.0, 1.0) * (1.0 - 0.2 * k as f32);
            let mut text = StackText::<80>::new();
            let who = match c.who { Role::Rifleman => "RIFLEMAN", Role::Smg => "SMG", Role::Gunner => "GUNNER", Role::Medic => "MEDIC" };
            let _ = write!(text, "{who}: {}", c.say.text());
            draw_text(renderer, text.as_str(), 0.020, 0.700 - k as f32 * 0.024, w, h, [0.72, 0.95, 0.78, a]);
        }
        if self.tactics.stealth {
            let most = self.zombies.suspicion(self.player.position, 70.0);
            let (text, color) = if self.zombies.alarmed {
                ("SPOTTED", [1.0, 0.25, 0.18, 0.98])
            } else if most >= senses::SUSPECT {
                ("THEY SUSPECT", [1.0, 0.74, 0.22, 0.95])
            } else {
                ("HIDDEN", [0.55, 0.95, 0.75, 0.92])
            };
            draw_text_centered(renderer, "STEALTH", 0.5, LABEL.0, w * LABEL.1 / h, LABEL.1, [0.80, 0.86, 0.82, 0.8]);
            draw_text_centered(renderer, text, 0.5, STATE.0, w * STATE.1 / h, STATE.1, color);
            let bar = 0.12;
            crate::game::ui::bar(renderer, [0.5 - bar * 0.5, GAUGE.0, bar, GAUGE.1], most, color);
            eye(renderer, 0.5, EYE.0, EYE.1, aspect, self.tactics.eye, color);
        }
        if let Some(h) = self.player.wall.filter(|_| !self.camera.is_command()) {
            let text = if h.is_low() { "IN COVER   AIM TO RISE   CTRL TO LEAVE" } else { "IN COVER   AIM AT A CORNER TO LEAN OUT   CTRL TO LEAVE" };
            draw_text_centered(renderer, text, 0.5, 0.912, w * 0.85, line * 0.85, [0.62, 0.92, 1.0, 0.85]);
        }
        self.render_stalker_hud(renderer);
        if self.tactics.ambush > 0.0 {
            draw_text_centered(renderer, "SNEAK ATTACK", 0.5, 0.560, w * 1.3, h * 1.3, [1.0, 0.86, 0.45, self.tactics.ambush.min(1.0)]);
        }
        if self.tactics.sheltered > 0.2 {
            let mut text = StackText::<24>::new();
            let _ = write!(text, "COVER {:.0}%", self.tactics.sheltered * 100.0);
            draw_text_centered(renderer, text.as_str(), 0.5, COVERED.0, w, COVERED.1, [0.62, 0.92, 1.0, 0.9]);
        }
    }

    /// State of everybody, for the sandbox.
    pub fn report_tactics(&self) {
        let q = &self.allies.squad;
        println!("[console] tactics stealth={} alarmed={} sheltered={:.2} calm={:.1} threat={:?} armed={} chased={:?}", self.tactics.stealth, self.zombies.alarmed, self.tactics.sheltered, q.calm, q.threat, q.armed, q.chased);
        for (i, a) in self.allies.allies.iter().enumerate() {
            let b = &a.brain;
            println!(
                "[console]   ally {i} {:?} at {:.1} {:.1} goal={} stance={:?} cover={} target={:?} pressure={:.2} hp={:.0}",
                a.role, a.pos.x, a.pos.y, b.goal.name(), a.stance, b.spot.map_or("no", |s| if s.is_low() { "low" } else { "high" }), b.target, b.pressure, a.hp
            );
        }
        let (mut n, mut aware, mut nooks, mut wits) = (0, 0, 0, [0; 4]);
        self.zombies.for_each_within(self.player.position, 200.0, |i, _| {
            n += 1;
            wits[self.zombies.wits(i) as usize] += 1;
            aware += (self.zombies.watch(i).0 >= 1.0) as u32;
            nooks += self.zombies.in_nook(i) as u32;
        });
        println!("[console]   hostiles {n} aware={aware} in_cover={nooks}");
        for (level, n) in Wits::ALL.iter().zip(wits).filter(|(_, n)| *n > 0) {
            println!("[console]   {} {n}", level.name());
        }
        for c in q.calls.iter().flatten() {
            println!("[console]   radio {:.1}s {:?}: {}", c.age, c.who, c.say.text());
        }
    }

    /// Every battle starts in the open; the cones stay as the player left them.
    pub(super) fn reset_tactics(&mut self) {
        self.tactics = Tactics { cones: self.tactics.cones, ..Tactics::default() };
        self.stalker = Default::default();
    }
}

/// What stealth shows, from top to bottom: the eye (middle and half of its width) and, with their
/// top and height, the label, what the hostiles know, its gauge and the cover. As shares of the screen.
const EYE: (f32, f32) = (0.794, 0.034);
const LABEL: (f32, f32) = (0.824, 0.0132);
const STATE: (f32, f32) = (0.8455, 0.0178);
const GAUGE: (f32, f32) = (0.8715, 0.005);
const COVERED: (f32, f32) = (0.890, 0.0155);
/// Height of the open eye against its width, and thickness of its lids.
const EYE_OPEN: f32 = 0.55;
const EYE_LINE: f32 = 0.0032;

/// The eye of whoever goes unseen: shut while nobody suspects, wide open once they are found.
fn eye(renderer: &mut Renderer, x: f32, y: f32, half: f32, aspect: f32, open: f32, color: [f32; 4]) {
    const COLUMNS: usize = 17;
    let (step, line) = (2.0 * half / COLUMNS as f32 / aspect, EYE_LINE);
    let lid = |u: f32| (1.0 - u * u).max(0.0) * half * EYE_OPEN * open.clamp(0.0, 1.0);
    for k in 0..COLUMNS {
        let u = (k as f32 + 0.5) / COLUMNS as f32 * 2.0 - 1.0;
        let left = x + u * half / aspect - step * 0.5;
        for side in [-1.0, 1.0] {
            renderer.submit_hud_rect(left, y + side * lid(u) - line * 0.5, step * 1.05, line, color);
        }
        // What the lids leave of the iris
        let iris = ((0.30f32).powi(2) - u * u).max(0.0).sqrt() * half;
        let tall = iris.min(lid(u));
        if tall > 0.001 {
            renderer.submit_hud_rect(left, y - tall, step * 1.05, tall * 2.0, color);
        }
    }
}

/// An arc on the ground around `p`, `half` radians to each side of `middle`.
fn arc(renderer: &mut Renderer, p: Vec2, middle: f32, half: f32, radius: f32, parts: usize, color: [f32; 4]) {
    let step = 2.0 * half / parts as f32;
    for k in 0..parts {
        let a = middle - half + (k as f32 + 0.5) * step;
        let at = over(p + Vec2::new(a.sin(), a.cos()) * radius, 0.07);
        let m = Mat4::from_scale_rotation_translation(Vec3::new(radius * step * 0.62, 0.02, 0.09), Quat::from_rotation_y(a), at);
        renderer.submit(MeshId::Box, InstanceRaw::new(m, color), at, 1.0 + radius * step);
    }
}

/// Sector that somebody sees: two sides and the arc between them.
fn cone(renderer: &mut Renderer, p: Vec2, ahead: Vec2, s: &Senses, range: f32, color: [f32; 4]) {
    let yaw = ahead.x.atan2(ahead.y);
    arc(renderer, p, yaw, s.half, range, 14, color);
    for side in [-s.half, s.half] {
        let a = yaw + side;
        let dir = Vec2::new(a.sin(), a.cos());
        // In pieces, so that they follow the ground
        let parts = (range / 4.0).ceil().max(1.0);
        for k in 0..parts as usize {
            let at = over(p + dir * range * (k as f32 + 0.5) / parts, 0.07);
            let m = Mat4::from_scale_rotation_translation(Vec3::new(0.07, 0.02, range / parts * 0.72), Quat::from_rotation_y(a), at);
            renderer.submit(MeshId::Box, InstanceRaw::new(m, color), at, 3.0);
        }
    }
}

#[cfg(test)]
#[path = "tactics/tests.rs"]
mod tests;
