//! What the menu tells about each map: a line of text and a small drawn landscape.
use wiel_engine::hud::Color;
use wiel_engine::renderer::Renderer;

use crate::game::ids::MapId;
use crate::game::ui::{self, hex};

/// Outline of what is on the horizon.
#[derive(Copy, Clone, PartialEq)]
enum Shape {
    Towers,
    Hills,
    Peaks,
    Trees,
    Spires,
    Plant,
    Ship,
    Houses,
    Flat,
}

pub struct Card {
    pub kind: &'static str,
    pub about: &'static str,
    /// Top of the sky, horizon, sun or moon, and ground.
    colors: [u32; 4],
    /// Place of the sun in the picture.
    sun: [f32; 2],
    shape: Shape,
}

pub fn card(map: MapId) -> Card {
    use Shape::*;
    let new = |kind, about, colors, sun, shape| Card { kind, about, colors, sun, shape };
    match map {
        MapId::EarthOutpost => new("SURVIVAL", "Hold a ruined outpost behind sandbags and crates while the waves of infected grow.", [0x4C7FA8, 0xE8D9A8, 0xFFF2C4, 0x5C5230], [0.72, 0.34], Hills),
        MapId::AlienHive => new("SURVIVAL", "A dropship leaves the marines on LV-426, among eggs, spires and what hatched there.", [0x0B1B22, 0x3E7168, 0x9BE8C8, 0x14211F], [0.30, 0.30], Spires),
        MapId::XenomorphPrime => new("MISSION", "Orbital combat drop onto Xenomorph Prime. Hold the LZ against Drones, Warriors and the Queen.", [0x050E14, 0x184844, 0x62F5C8, 0x0B1618], [0.34, 0.28], Spires),
        MapId::NeonCity => new("SURVIVAL", "Night fight at a crossing between neon signs. Helicopters bring the squad to the avenue.", [0x180A33, 0xB33C9E, 0xFF9AE6, 0x140B22], [0.66, 0.40], Towers),
        MapId::Blackstorm => new("OPERATION", "Bombers clear the way under a black sky. Then the machines arrive, and they adapt.", [0x0A0C12, 0x6A2A20, 0xFF6A3C, 0x16110F], [0.50, 0.62], Towers),
        MapId::Refinery => new("MISSION", "A colony and its refinery on LV-2. Inspect the warehouse, and evacuate it when it goes wrong.", [0x23303F, 0xD98B4A, 0xFFD59A, 0x2A2420], [0.24, 0.50], Plant),
        MapId::Hollow => new("MISSION", "A station under LV-2 that has been silent for 39 hours. Bring its power back and get out.", [0x05090D, 0x1F4A52, 0x9BE0E4, 0x0C1316], [0.50, 0.44], Plant),
        MapId::Vault => new("MISSION", "Four marines and an exosuit go down to a vault of the company, and meet the queen that lives there.", [0x0C0806, 0x7A3A1C, 0xFFB46A, 0x140E0B], [0.36, 0.52], Spires),
        MapId::Carrier => new("FREE ROAM", "An aircraft carrier among islands. Fly the helicopters, the tilt-rotor and take the boat.", [0x3C7FB8, 0xCFE6F2, 0xFFFDEB, 0x14506E], [0.78, 0.26], Ship),
        MapId::Jungle => new("SURVIVAL", "Fog, a river and a temple in a lost valley. The dinosaurs are at home.", [0x7FA79A, 0xDDE8D0, 0xFFFFF0, 0x24401F], [0.60, 0.30], Trees),
        MapId::Antarctica => new("SURVIVAL", "A research station on the ice that stopped answering the radio.", [0x5C8BB5, 0xEAF4FA, 0xFFFFFF, 0xB9CEDC], [0.40, 0.42], Peaks),
        MapId::Fortress => new("ASSAULT", "Night landing on a fortified island: gunship, paratroopers and anti-aircraft fire.", [0x050B18, 0x2B3F5C, 0xDDE8FF, 0x0B141C], [0.74, 0.24], Peaks),
        MapId::Normandy => new("ASSAULT", "June 1944. Cross the sand under the guns, silence the nests and hold the beach.", [0x5F6F78, 0xC6C9BE, 0xF4F0DA, 0x8A7B5A], [0.36, 0.34], Hills),
        MapId::WallStreet => new("SURVIVAL", "Barricades, tanks and helicopters between the towers of the financial district.", [0x45586E, 0xE9B27A, 0xFFE3B0, 0x24262B], [0.46, 0.56], Towers),
        MapId::BigCity => new("FREE ROAM", "Two by two kilometers with traffic, people, bars and buildings to go into.", [0x3E6C9C, 0xF0C79A, 0xFFF0CF, 0x2B2E33], [0.62, 0.48], Towers),
        MapId::EmptyCity => new("FREE ROAM", "The same city with nobody left in it.", [0x5A6670, 0xB9BDB8, 0xE8E8E0, 0x2D3032], [0.62, 0.36], Towers),
        MapId::Town => new("TACTICAL", "A small town where every building can be entered, floor by floor. Garrison its windows.", [0x4F8CC0, 0xF2E2B8, 0xFFF6D6, 0x4A5A34], [0.30, 0.32], Houses),
        MapId::Siege => new("RESCUE", "Gunmen hold a hospital. Line up at the doors, breach and clear it room by room.", [0x0B1424, 0x3D5A86, 0xCFE0FF, 0x15191F], [0.70, 0.24], Houses),
        MapId::StationTest => new("TRAINING", "Doors to weld, windows to board up, things to repair and people to talk to.", [0x1B2B36, 0x5D8794, 0xCFF3FF, 0x20272C], [0.50, 0.34], Plant),
        MapId::Desert => new("CONSTRUCTION", "Build a base on the red desert, with workers, turrets and mines, before each wave.", [0x7A4A34, 0xF0A868, 0xFFE2B0, 0x8A4426], [0.68, 0.46], Peaks),
        MapId::Terraformation => new("CONSTRUCTION", "Land the big ship, raise a colony on another world and go down into its hive.", [0x1C2E4A, 0x7FB0A0, 0xE4FFF0, 0x2F3F36], [0.32, 0.28], Spires),
        MapId::HiveWorld => new("EXPEDITION", "From the hangar of a starship to the surface of a planet that is different each time.", [0x07091A, 0x5A3C86, 0xF2C8FF, 0x241B30], [0.58, 0.30], Spires),
        MapId::Chimera => new("OUTBREAK", "A colony next to an organism that turns people into part of itself. Reach its heart.", [0x141A0C, 0x7E8F34, 0xE8FF8A, 0x1D2212], [0.44, 0.36], Spires),
        MapId::Devonian => new("EXPLORATION", "Swim as a Dunkleosteus through a sunlit reef, a crinoid garden and a deep channel.", [0x061C2D, 0x23666E, 0x9CE2D2, 0x1A3A41], [0.52, 0.49], Flat),
        MapId::AirfieldRange => new("COMBINED ARMS", "2.6 km airfield with 900 m runway, helipads, off-road course, target range, naval harbor and launch pad.", [0x4B7FA8, 0xD8E2DC, 0xFFF5D8, 0x3D4C3A], [0.58, 0.34], Flat),
        MapId::Amoeba => new("ORGANISM", "Fall into a lake as an alien creature, devour wildlife, dig a nest, abduct humans and take the town.", [0x061018, 0x163A42, 0x62F5C8, 0x0C1A1C], [0.28, 0.28], Trees),
        MapId::Leo => new("EXPERIMENTAL", "Watch the convoy from a desert ridge. Hold RMB to aim and use the wheel to zoom.", [0xA2BFD5, 0xD5B189, 0xF9DFB9, 0x775641], [0.65, 0.38], Peaks),
        MapId::ProvingGround => new("TRAINING", "A fort to try fire, poison, explosives and sentry guns.", [0x5E88A6, 0xE6DCC0, 0xFFF8E0, 0x6A5F45], [0.56, 0.32], Flat),
        MapId::SnowTown => new("TACTICAL", "A village under the snow with a frozen lake. Every house can be entered, and the woods are not empty.", [0x7FA3C2, 0xE6EDF4, 0xFFF6E4, 0xC4D3E0], [0.36, 0.34], Peaks),
        MapId::EffectsLab => new("LAB", "The newest effects in one place: explosions of fuel, charges, earth, sand and snow, a fire, snow and ice.", [0x6F9CC4, 0xE8D8C0, 0xFFF2D8, 0xC8D6E4], [0.62, 0.32], Peaks),
        MapId::GraphicsLab => new("LAB", "Visual showcase for GI, volumetric clouds, reflections, water, neon, fire and micro-detail.", [0x1C3A5C, 0xE89C64, 0xFFF4D2, 0x1E2A26], [0.68, 0.30], Towers),
        MapId::ModelLab => new("LAB", "Models made in Blender by scripts: a marine against his replica, a golem, a police car, a rifle and a statue.", [0x2A2118, 0xB0946C, 0xFFE4B5, 0x3A2C1E], [0.50, 0.34], Flat),
        MapId::AnimLab => new("LAB", "Studio stage for VANGUARD, all 11 outfits, procedural animations, spring cloth and GPU creatures.", [0x162230, 0x3D6A8A, 0xFFE4B5, 0x20262E], [0.50, 0.34], Flat),
        MapId::ModelShowcase => new("LAB", "Studio showroom for hero GLB assets with live hot-reload from 3D Studio.", [0x141C26, 0x3A5872, 0xFFE6B8, 0x1A2028], [0.50, 0.32], Flat),
        MapId::TextureLab => new("LAB", "Compare Banana Pro and procedural surfaces, editor terrain colors and engine materials.", [0x142622, 0x3A7464, 0xB8FFE8, 0x182420], [0.50, 0.34], Flat),
        MapId::PhysicsLab => new("LAB", "Balls, crates, blasts and gravity to play with.", [0x16202B, 0x4C6A88, 0xBFE2FF, 0x222B34], [0.50, 0.40], Flat),
        MapId::WaterLab => new("LAB", "Waves, currents and a whirlpool, with three formulas for the water.", [0x123049, 0x5FA8C8, 0xE2FAFF, 0x0F4A66], [0.50, 0.40], Flat),
        MapId::Custom => new("YOUR MAP", "Made in the editor.", [0x38648C, 0xE8CFA0, 0xFFF0CC, 0x3E4A2E], [0.64, 0.36], Hills),
    }
}

/// Height of the outline at `x`, from 0 to 1.
fn outline(shape: Shape, x: f32, seed: f32) -> f32 {
    let noise = |k: f32| ((k + seed * 7.1).sin() * 43758.547).fract().abs();
    let blocks = |n: f32| noise((x * n).floor() * 12.9898);
    let wave = |f: f32, p: f32| ((x * f + p + seed).sin() * 0.5 + 0.5) * 0.6 + ((x * f * 2.3 + p * 2.0).sin() * 0.5 + 0.5) * 0.4;
    match shape {
        Shape::Towers => 0.22 + 0.78 * blocks(17.0).powf(1.4),
        Shape::Hills => 0.10 + 0.32 * wave(7.0, 1.0),
        Shape::Peaks => {
            let saw = |f: f32, p: f32| 1.0 - ((x * f + p + seed).fract() * 2.0 - 1.0).abs();
            (0.12 + 0.62 * saw(2.2, 0.15)).max(0.08 + 0.42 * saw(3.7, 0.60))
        }
        Shape::Trees => 0.24 + 0.34 * wave(23.0, 0.4) + 0.16 * wave(61.0, 1.7),
        Shape::Spires => {
            let k = (x * 7.0 + seed).fract();
            0.10 + (0.25 + 0.65 * noise((x * 7.0 + seed).floor() * 3.7)) * (1.0 - (k * 2.0 - 1.0).abs()).powi(3)
        }
        Shape::Plant => if noise((x * 26.0).floor()) > 0.80 { 0.80 } else { 0.18 + 0.26 * blocks(11.0) },
        Shape::Ship => match x {
            x if !(0.22..0.86).contains(&x) => 0.0,
            x if (0.60..0.66).contains(&x) => 0.62,
            x if (0.55..0.70).contains(&x) => 0.40,
            _ => 0.20,
        },
        Shape::Houses => {
            let k = (x * 9.0).fract();
            let (tall, roof) = (0.16 + 0.24 * blocks(9.0), 0.12 * (1.0 - (k * 2.0 - 1.0).abs()));
            if k < 0.10 { 0.06 } else { tall + roof }
        }
        Shape::Flat => 0.05,
    }
}

/// Draws the landscape of a map in `rect`.
pub fn picture(r: &mut Renderer, [x, y, w, h]: [f32; 4], map: MapId, time: f32) {
    const COLUMNS: usize = 120;
    let c = card(map);
    let [top, low, sun, ground] = c.colors.map(|v| hex(v, 1.0));
    let far = |k: f32| -> Color { std::array::from_fn(|i| if i == 3 { 1.0 } else { low[i] + (ground[i] * 0.45 - low[i]) * k }) };
    let level = y + h * 0.80;
    r.submit_hud_gradient([x, y, w, h * 0.80], [top, top, low, low]);
    let (sx, sy, size) = (x + w * c.sun[0], y + h * c.sun[1], h * 0.13);
    let wide = size / r.hud_aspect();
    let disc = [sx - wide * 0.5, sy - size * 0.5, wide, size];
    // The glow stays inside of the picture
    r.submit_hud_glow(disc, (h * 0.22).min((sy - y - size * 0.5).max(0.0) * 1.8), ui::fade(sun, 0.55));
    r.submit_hud_round(disc, size * 0.5, sun, sun);
    let step = w / COLUMNS as f32;
    for (layer, dim, tall) in [(0.0, 0.45, 0.62), (1.0, 0.92, 0.50)] {
        let (color, foot) = (far(dim), far((dim - 0.18f32).max(0.0)));
        for k in 0..COLUMNS {
            let u = k as f32 / COLUMNS as f32;
            let up = outline(c.shape, u, layer) * h * tall * if c.shape == Shape::Ship && layer == 0.0 { 0.0 } else { 1.0 };
            r.submit_hud_gradient([x + k as f32 * step, level - up, step * 1.02, up], [color, color, foot, foot]);
        }
    }
    // Lights in the windows, which go on and off
    if matches!(c.shape, Shape::Towers | Shape::Houses | Shape::Plant) {
        for k in 0..70 {
            let u = ((k * 37 % 120) as f32 + 0.35) / 120.0;
            let up = outline(c.shape, u, 1.0) * 0.50;
            let v = ((k * 53 % 97) as f32 / 97.0) * up;
            if v > 0.02 && v < up - 0.03 && ((time * 0.15 + k as f32 * 0.37).fract() > 0.12) {
                r.submit_hud_rect(x + u * w, level - v * h, step * 0.42, h * 0.011, ui::fade(sun, 0.80));
            }
        }
    }
    let (near, deep) = (ground, hex(0x05080B, 1.0));
    r.submit_hud_gradient([x, level, w, y + h - level], [near, near, deep, deep]);
    let (clear, dark) = (hex(0x05080B, 0.0), hex(0x05080B, 0.88));
    r.submit_hud_gradient([x, y + h * 0.52, w, h * 0.48], [clear, clear, dark, dark]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_map_has_something_to_say_and_to_draw() {
        for map in MapId::ALL.into_iter().chain([MapId::Custom]) {
            let c = card(map);
            assert!(!c.kind.is_empty() && c.about.ends_with('.') && c.about.len() < 110, "{}", map.label());
            for k in 0..200 {
                for layer in [0.0, 1.0] {
                    let up = outline(c.shape, k as f32 / 200.0, layer);
                    assert!((0.0..=1.05).contains(&up), "{} {up}", map.label());
                }
            }
        }
    }
}
