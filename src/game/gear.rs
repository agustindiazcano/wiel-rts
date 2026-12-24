//! What every unit carries besides its weapon: flashlight, body camera and the goggles of the player.

use std::fmt::Write;

use glam::{Quat, Vec2, Vec3};
use winit::keyboard::KeyCode;

use super::Game;
use crate::game::allies::Role;
use crate::game::models::terrain_height;
use wiel_engine::font::{draw_text, draw_text_centered, StackText};
use wiel_engine::lighting::View;
use wiel_engine::renderer::Renderer;

/// What the player looks through.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Goggles {
    #[default]
    None,
    Night,
    Thermal,
    /// Lifts the dark without changing the colors of things, and marks every hostile, also those
    /// behind a wall.
    Combat,
}

impl Goggles {
    pub fn view(self) -> View {
        match self {
            Self::Night => View::NightVision,
            Self::Thermal => View::Thermal,
            Self::None | Self::Combat => View::Eye,
        }
    }
}

/// Goggles in the order of `Gear::owned`.
pub const GOGGLES: [(Goggles, &str, u32); 3] = [(Goggles::Night, "NIGHT VISION", 180), (Goggles::Thermal, "THERMAL", 320), (Goggles::Combat, "COMBAT VISOR", 450)];

/// Who carries the camera we are looking through.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Unit {
    Ally(usize),
    Vehicle(usize),
    Drone(usize),
}

#[derive(Default)]
pub struct Gear {
    pub owned: [bool; GOGGLES.len()],
    pub on: Goggles,
    pub camera: Option<Unit>,
}

impl Gear {
    /// The next goggles that the player has, and after the last ones the naked eye.
    fn cycle(&mut self) {
        let next = GOGGLES.iter().position(|g| g.0 == self.on).map_or(0, |k| k + 1);
        self.on = (next..GOGGLES.len()).find(|&k| self.owned[k]).map_or(Goggles::None, |k| GOGGLES[k].0);
    }
}

impl Game {
    /// Strength of the light of the player: on by itself where the map is dark, until L says otherwise.
    pub(super) fn flashlight(&self, preset: f32) -> f32 {
        match self.player.light {
            None => preset,
            Some(on) => on as u32 as f32,
        }
    }

    /// L lights and N goggles. In the laboratories those keys belong to the experiments.
    pub(super) fn update_gear(&mut self) {
        if self.lab.active || !self.player.alive {
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::KeyL) {
            self.toggle_lights();
            self.sound.click();
        }
        if self.input.is_key_just_pressed(KeyCode::KeyN) {
            self.gear.cycle();
            self.sound.click();
            if self.gear.owned == [false; GOGGLES.len()] {
                self.editor.say("NO GOGGLES YET: BUY THEM IN THE SHOP (B)");
            }
        }
        if self.input.is_key_just_pressed(KeyCode::KeyP) {
            self.next_camera();
        }
    }

    /// Lights of the selected soldiers and of the player, who in the command view has to be selected.
    pub fn toggle_lights(&mut self) {
        let mine = !self.camera.is_command() || self.player_selected;
        let dark = crate::game::lighting::look(self.menu.time_of_day, self.world.map_id, 0.0, 0.0, None, View::Eye, None).lighting.flashlight;
        let lit = self.flashlight(dark) > 0.0;
        // One that is off turns all of them on.
        let on = mine && !lit || self.allies.allies.iter().any(|a| a.selected && !a.light);
        if mine {
            self.player.light = Some(on);
        }
        self.allies.allies.iter_mut().filter(|a| a.selected).for_each(|a| a.light = on);
    }

    fn units(&self) -> impl Iterator<Item = Unit> + '_ {
        let up = (0..self.allies.allies.len()).filter(|&i| self.allies.allies[i].is_up() && self.allies.allies[i].seat.is_none());
        let drones = (0..self.drones.positions().count()).map(Unit::Drone);
        up.map(Unit::Ally).chain((0..self.vehicles.list.len()).map(Unit::Vehicle)).chain(drones)
    }

    /// P: the camera of the selected unit, or of the first one; then the next, and at last back.
    pub fn next_camera(&mut self) {
        self.gear.camera = match self.gear.camera {
            Some(now) => self.units().skip_while(|&u| u != now).nth(1),
            None => {
                let chosen = self.units().find(|&u| match u {
                    Unit::Ally(i) => self.allies.allies[i].selected,
                    Unit::Vehicle(i) => self.vehicles.list[i].selected,
                    Unit::Drone(_) => false,
                });
                chosen.or_else(|| self.units().next())
            }
        };
        if self.gear.camera.is_none() {
            self.camera.cinematic = None;
        }
    }

    /// While a body camera is on nobody is driven by hand. V, C or Enter leave it.
    pub(super) fn watch_camera(&mut self) {
        if self.gear.camera.is_none() {
            return;
        }
        let leave = [KeyCode::KeyV, KeyCode::KeyC, KeyCode::Enter].iter().any(|&k| self.input.is_key_just_pressed(k));
        let next = self.input.is_key_just_pressed(KeyCode::KeyP);
        self.input.end_frame();
        if leave || !self.player.alive {
            (self.gear.camera, self.camera.cinematic) = (None, None);
        } else if next {
            self.next_camera();
        }
    }

    /// Puts the view on the unit, after everybody moved.
    pub(super) fn place_body_camera(&mut self) {
        let Some(unit) = self.gear.camera else { return };
        // Whoever fell is off the list.
        if !self.units().any(|u| u == unit) {
            self.gear.camera = None;
            self.camera.cinematic = None;
            return;
        }
        let (eye, yaw, down) = match unit {
            Unit::Ally(i) => {
                let a = &self.allies.allies[i];
                let bob = (a.walk_phase * 2.0).sin() * 0.012;
                let height = 1.42 - 0.42 * a.crouch - 1.05 * a.prone + bob;
                // Lying down the chest is well ahead of the feet.
                (a.feet() + Quat::from_rotation_y(a.yaw) * Vec3::new(0.06, height, 0.24 + 0.55 * a.prone), a.yaw, 0.06 * (1.0 - a.prone))
            }
            Unit::Vehicle(i) => (self.vehicles.list[i].eye(), self.vehicles.list[i].yaw, 0.10),
            Unit::Drone(i) => {
                let Some((pos, yaw)) = self.drones.eye(i) else { return };
                (pos, yaw, 0.45)
            }
        };
        let look = Vec3::new(yaw.sin(), -down, yaw.cos());
        self.camera.cinematic = Some((eye, eye + look * 10.0));
    }

    /// Lamps of the squad and of the car at the wheel: the pool of light that each one throws ahead.
    pub(super) fn render_lights(&self, renderer: &mut Renderer, mine: bool) {
        if let Some(v) = self.vehicles.driving.map(|v| &self.vehicles.list[v]).filter(|v| mine && v.kind.rolls()) {
            let (nose, dir) = v.headlight();
            // The beam runs flush with the road and barely shows on it
            for (far, radius, power) in [(5.0, 8.0, 2.6), (13.0, 13.0, 2.4)] {
                renderer.push_point_light(nose + dir * far + Vec3::Y * 1.2, radius, [1.0, 0.95, 0.84], power);
            }
        }
        for a in self.allies.allies.iter().filter(|a| a.light && a.is_up() && a.seat.is_none()) {
            let low = 1.0 - 0.3 * a.crouch - 0.65 * a.prone;
            let ahead = a.pos + a.forward_xz() * 3.4;
            let at = Vec3::new(ahead.x, terrain_height(ahead.x, ahead.y) + a.lift + 1.2 * low, ahead.y);
            renderer.push_point_light(at, 8.5, [1.0, 0.95, 0.82], 2.3);
        }
    }

    pub(super) fn render_gear_hud(&self, renderer: &mut Renderer) {
        const GREEN: [f32; 4] = [0.62, 1.0, 0.70, 0.95];
        if let Some(g) = GOGGLES.iter().find(|g| g.0 == self.gear.on) {
            draw_text_centered(renderer, g.1, 0.5, 0.150, 0.0068, 0.018, GREEN);
        }
        let Some(unit) = self.gear.camera else { return };
        let mut text = StackText::<96>::new();
        let place = self.units().position(|u| u == unit).unwrap_or(0) + 1;
        let _ = write!(text, "BODYCAM {place}/{}   ", self.units().count());
        let _ = match unit {
            Unit::Ally(i) => {
                let a = &self.allies.allies[i];
                let role = match a.role {
                    Role::Rifleman => "RIFLEMAN",
                    Role::Smg => "SMG SOLDIER",
                    Role::Gunner => "HEAVY MG",
                    Role::Medic => "MEDIC",
                };
                write!(text, "{role}   HP {:.0}   {}/{}", a.hp, a.ammo, a.weapon.stats().mag)
            }
            Unit::Vehicle(i) => write!(text, "{}   {:.0} KM/H", self.vehicles.list[i].name(), self.vehicles.list[i].speed() * 3.6),
            Unit::Drone(_) => write!(text, "DRONE"),
        };
        let (white, red) = ([0.95, 0.95, 0.95, 0.9], [1.0, 0.15, 0.10, 0.5 + 0.5 * (self.elapsed * 4.0).sin().signum()]);
        for corner in [Vec2::new(0.04, 0.17), Vec2::new(0.96, 0.17), Vec2::new(0.04, 0.88), Vec2::new(0.96, 0.88)] {
            let (x, y) = (if corner.x < 0.5 { corner.x } else { corner.x - 0.03 }, if corner.y < 0.5 { corner.y } else { corner.y - 0.05 });
            renderer.submit_hud_rect(x, corner.y, 0.03, 0.003, white);
            renderer.submit_hud_rect(corner.x, y, 0.002, 0.05, white);
        }
        renderer.submit_hud_rect(0.055, 0.197, 0.009, 0.016, red);
        draw_text(renderer, text.as_str(), 0.070, 0.196, 0.0075, 0.019, white);
        renderer.submit_hud_rect(0.30, 0.922, 0.40, 0.028, [0.03, 0.05, 0.07, 0.55]);
        draw_text_centered(renderer, "P NEXT CAMERA   V BACK", 0.5, 0.928, 0.0062, 0.016, white);
    }
}
