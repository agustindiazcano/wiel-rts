//! The wounded and the rest of the game: medical vehicles that take them in, the infirmary, first aid
//! from the player (H) and what is heard of it.

use std::fmt::Write;

use glam::{Vec2, Vec3};
use winit::keyboard::KeyCode;

use wiel_engine::font::{draw_text_centered, measure_width, StackText};
use wiel_engine::renderer::Renderer;

use crate::game::allies::rescue::{next_step, Bed, Cue, Step, LOAD};
use crate::game::allies::{Role, Vital};
use crate::game::sound::bank::Sfx;
use crate::game::squad::Say;
use crate::game::vehicles::wheels::parked;
use crate::game::world::built::RoomKind;
use crate::game::Game;

/// How close the player has to be to treat somebody.
const REACH: f32 = 1.9;
/// How far medical vehicles are looked for, and how often.
const AROUND: f32 = 75.0;
const LOOK: f32 = 0.5;
/// Beds of an infirmary reach this far from its middle.
const WARD: f32 = 5.0;

#[derive(Default)]
pub struct Medevac {
    look: f32,
    /// Seconds until the player can use the defibrillator again.
    recharge: f32,
    /// What the player is doing to somebody, and how far along.
    working: Option<(Step, f32)>,
}

impl Game {
    /// The wounded soldier that the player could treat.
    pub(super) fn patient_at_hand(&self) -> Option<usize> {
        if !self.player.alive || self.player.aboard.is_some() || self.camera.is_command() || self.cabin.is_some() || self.lab.active || self.player.haul.is_some() {
            return None;
        }
        let feet = self.player.world_pos();
        self.allies.fallen_near(feet, REACH).map(|f| f.0).filter(|&i| self.allies.allies[i].treatable())
    }

    /// H held next to a wounded. Returns whether the hands are busy with it.
    pub(super) fn update_first_aid(&mut self, dt: f32) -> bool {
        self.medevac.recharge = (self.medevac.recharge - dt).max(0.0);
        self.medevac.working = None;
        if !self.input.is_key_down(KeyCode::KeyH) || self.bag.open {
            return false;
        }
        let Some(i) = self.patient_at_hand() else { return false };
        let trained = self.player.role == Some(Role::Medic);
        let (pack, a) = (&mut self.player.inventory.pack, &mut self.allies.allies[i]);
        let step = next_step(a, pack, trained, self.medevac.recharge <= 0.0);
        let cue = a.tend(dt, pack, trained, &mut self.medevac.recharge);
        self.medevac.working = Some((step, a.care()));
        if let Some(cue) = cue {
            let at = a.feet();
            self.hear(at, cue);
        }
        true
    }

    fn hear(&mut self, at: Vec3, cue: Cue) {
        match cue {
            Cue::Shock => self.sound.play(Sfx::Plasma, at),
            Cue::Jab => self.sound.play(Sfx::Blip, at),
            Cue::Raised => {}
        }
    }

    /// After the squad moved: beds, whoever was loaded, and those who are looked after.
    pub(super) fn update_medevac(&mut self, dt: f32) {
        for k in 0..self.allies.cues.len() {
            let (at, cue) = self.allies.cues[k];
            self.hear(at, cue);
        }
        self.allies.cues.clear();
        while let Some((i, bed)) = self.allies.loads.pop() {
            self.load_wounded(i, bed);
        }
        self.medevac.look -= dt;
        if self.medevac.look <= 0.0 {
            self.medevac.look = LOOK;
            self.list_beds();
        }
        let ward = self.world.built.visiting().filter(|r| r.kind == RoomKind::Infirmary).map(|r| r.at);
        for i in 0..self.allies.allies.len() {
            let a = &mut self.allies.allies[i];
            let Some((v, _)) = a.seat else {
                a.stretcher = false;
                if a.treatable() && ward.is_some_and(|w| w.distance(a.pos) < WARD) {
                    a.nurse(dt);
                }
                continue;
            };
            let v = v as usize;
            if !self.vehicles.list[v].medical() || !(a.stretcher || a.wounded()) {
                continue;
            }
            let car = &self.vehicles.list[v];
            if a.nurse(dt) && a.stretcher && self.vehicles.driving != Some(v) && !car.ordered() && car.docked(&self.world) {
                self.vehicles.discharge(i, &mut self.allies, &self.world);
            }
        }
    }

    /// Medical vehicles with room, while somebody needs one.
    fn list_beds(&mut self) {
        let beds = &mut self.allies.beds;
        beds.clear();
        if !self.allies.allies.iter().any(|a| a.wounded()) {
            return;
        }
        for v in 0..self.vehicles.list.len() {
            let car = &self.vehicles.list[v];
            if car.medical() && car.docked(&self.world) && car.xz().distance(self.player.position) < AROUND && self.vehicles.free_seat(v, &self.allies).is_some() {
                self.allies.beds.extend(car.doors(&self.world).map(|door| Bed { door, y: car.pos.y, vehicle: Some(v as u8) }));
            }
        }
        let (world, beds) = (&self.world, &mut self.allies.beds);
        world.for_each_parked(self.player.position, AROUND, |p| {
            if let Some(car) = crate::game::vehicles::Vehicle::from_parked(&p).filter(|c| c.medical() && beds.len() + 2 <= beds.capacity()) {
                beds.extend(car.doors(world).map(|door| Bed { door, y: p.pos.y, vehicle: None }));
            }
        });
    }

    /// The medical vehicle next to the player.
    pub(super) fn bed_at_hand(&self) -> Option<Bed> {
        let (p, y) = (self.player.position, self.player.world_pos().y);
        self.allies.beds.iter().filter(|b| b.door.distance(p) < LOAD && (b.y - y).abs() < 2.0).min_by(|a, b| a.door.distance_squared(p).total_cmp(&b.door.distance_squared(p))).copied()
    }

    /// Puts wounded `i` in a medical vehicle, if it is still there.
    pub(super) fn load_wounded(&mut self, i: usize, bed: Bed) -> bool {
        let v = match bed.vehicle {
            Some(v) => Some(v as usize),
            // One of the street: from now on it is one of ours.
            None => parked(&self.world, bed.door, LOAD).and_then(|car| {
                let v = self.vehicles.take(&car, &mut self.world, &self.allies)?;
                self.world_changed = true;
                Some(v)
            }),
        };
        let there = |v: &usize| self.vehicles.list.get(*v).is_some_and(|c| c.medical() && c.docked(&self.world) && c.gap(bed.door) < 4.0);
        let Some(v) = v.filter(there) else { return false };
        let done = self.vehicles.admit(v, i, &mut self.allies);
        if done {
            self.sound.play(Sfx::HitMetal, Vec3::new(bed.door.x, bed.y, bed.door.y));
        }
        // The parked one is in the list now.
        self.list_beds();
        done
    }

    /// Right click on a wounded: one of the selected soldiers takes them away.
    pub(super) fn order_rescue_at(&mut self, at: Vec2) -> bool {
        let near = |a: &crate::game::allies::Ally| (a.pos - a.forward_xz() * 0.8).distance(at);
        let list = self.allies.allies.iter().enumerate().filter(|(_, a)| a.treatable() && !self.world.veiled(a.feet()));
        let Some((i, _)) = list.map(|(i, a)| (i, near(a))).filter(|c| c.1 < 1.4).min_by(|a, b| a.1.total_cmp(&b.1)) else { return false };
        self.list_beds();
        self.allies.order_rescue(i)
    }

    pub(super) fn render_medevac_hud(&self, renderer: &mut Renderer) {
        let Some(i) = self.patient_at_hand() else { return };
        let a = &self.allies.allies[i];
        let trained = self.player.role == Some(Role::Medic);
        let mut text = StackText::<80>::new();
        let state = if matches!(a.vital, Vital::Arrest(_)) { "NO PULSE" } else { "WOUNDED" };
        let (step, done) = self.medevac.working.unwrap_or((next_step(a, &self.player.inventory.pack, trained, self.medevac.recharge <= 0.0), 0.0));
        let _ = if self.medevac.working.is_some() { write!(text, "{}", step.text()) } else { write!(text, "{state}   HOLD H: {}", step.text()) };
        let w = measure_width(text.as_str(), 0.0072) + 0.03;
        renderer.submit_hud_rect(0.5 - w * 0.5, 0.615, w, 0.034, [0.03, 0.05, 0.05, 0.62]);
        if done > 0.0 {
            renderer.submit_hud_rect(0.5 - w * 0.5, 0.646, w * done.min(1.0), 0.004, [0.98, 0.30, 0.24, 0.95]);
        }
        draw_text_centered(renderer, text.as_str(), 0.5, 0.6235, 0.0072, 0.018, [1.0, 0.80, 0.74, 0.96]);
    }

    /// Console: the player stands `gap` meters from `p`, looking at it.
    pub fn face_closely(&mut self, p: Vec2, gap: f32) {
        let away = (self.player.position - p).normalize_or(Vec2::NEG_Y);
        self.player.position = p + away * gap;
        self.player.yaw = (-away.x).atan2(-away.y);
        self.camera.fps_yaw = self.player.yaw;
    }

    /// Console: what the player holds, and how the wounded are.
    pub fn report_haul(&self) {
        let thing = self.haul.thing.as_ref().map_or("nothing", |t| t.name());
        println!("[console] haul: holds {thing}, {:?}, load {:.2}, {} loose, {} beds", self.player.haul, self.player.haul_pace, self.world.loose.len(), self.allies.beds.len());
        for (i, a) in self.allies.allies.iter().enumerate().filter(|(_, a)| !a.is_up() || a.errand.is_some() || a.stretcher) {
            println!("[console]   {i} {:?} at {:.1} {:.1}: {:?}, safe {}, seat {:?}, carried by {:?}, errand for {:?}", a.role, a.pos.x, a.pos.y, a.vital, a.safe, a.seat, a.carried.map(|c| c.by), a.errand.map(|e| e.patient));
        }
    }

    /// The player loaded somebody: the squad hears it.
    pub(super) fn cheer_load(&mut self) {
        self.allies.squad.say(self.player.role.unwrap_or(Role::Rifleman), Say::Aboard);
    }
}

#[cfg(test)]
mod tests;
