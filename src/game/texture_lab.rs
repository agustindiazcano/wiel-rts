//! Interactive Texture Gallery & Library viewer for `TEXTURE LAB` (`MapId::TextureLab`).
//!
//! Displays:
//! - Row 1 (`z = -4`):  Nano Banana Pro regenerated PBR textures (`assets/textures/library/glb/*_banana_pro.glb`)
//! - Row 2 (`z = -12`): Image-based procedural Spectral FFT textures (`*_spectral.glb`)
//! - Row 3 (`z = -20`): Image-based procedural Organic multifractal textures (`*_organic.glb`)
//! - South strip (`z = +6`): All 26 Editor paintable `Ground` swatches (16 classic + 10 library)
//! - Far south (`z = +24`): All 18 built-in engine `MAT_*` material layers (live DEFAULT / HD PACK toggle)

use std::fmt::Write;
use std::path::PathBuf;

use glam::{Mat4, Quat, Vec2, Vec3};
use serde::Deserialize;
use winit::keyboard::KeyCode;

use wiel_engine::font::StackText;
use wiel_engine::input::InputState;
use wiel_engine::pbr_asset::PbrAssetData;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::{
    InstanceRaw, MAT_ANODIZED, MAT_BARK, MAT_CAMO, MAT_CHITIN, MAT_CLOTH, MAT_CONCRETE,
    MAT_FOLIAGE, MAT_GUNMETAL, MAT_MOLDED, MAT_PAINT, MAT_PLAIN, MAT_RESIN, MAT_ROCK, MAT_SKIN,
    MAT_STONE, MAT_TERRAIN, MAT_TWILL, MAT_WOOD,
};

use crate::game::custom::Ground;
use crate::game::ids::MeshId;
use crate::game::ui;

/// Maximum PBR swatch slots uploaded to the engine while `TEXTURE LAB` is open.
const MAX_SWATCHES: usize = 48;

pub(super) const ENGINE_MATS: [(&str, u8, [f32; 4]); 18] = [
    ("TERRAIN", MAT_TERRAIN, [0.46, 0.50, 0.34, 1.0]),
    ("STONE", MAT_STONE, [0.58, 0.55, 0.50, 1.0]),
    ("WOOD", MAT_WOOD, [0.54, 0.38, 0.24, 1.0]),
    ("CLOTH", MAT_CLOTH, [0.58, 0.54, 0.44, 1.0]),
    ("PLAIN", MAT_PLAIN, [0.76, 0.78, 0.80, 1.0]),
    ("PAINT", MAT_PAINT, [0.28, 0.46, 0.62, 1.0]),
    ("CONCRETE", MAT_CONCRETE, [0.54, 0.54, 0.52, 1.0]),
    ("FOLIAGE", MAT_FOLIAGE, [0.28, 0.48, 0.22, 1.0]),
    ("RESIN", MAT_RESIN, [0.24, 0.30, 0.28, 1.0]),
    ("SKIN", MAT_SKIN, [0.68, 0.56, 0.48, 1.0]),
    ("GUNMETAL", MAT_GUNMETAL, [0.34, 0.36, 0.38, 1.0]),
    ("BARK", MAT_BARK, [0.38, 0.28, 0.20, 1.0]),
    ("ROCK", MAT_ROCK, [0.44, 0.42, 0.40, 1.0]),
    ("CAMO", MAT_CAMO, [0.34, 0.42, 0.28, 1.0]),
    ("CHITIN", MAT_CHITIN, [0.18, 0.22, 0.24, 1.0]),
    ("TWILL", MAT_TWILL, [0.24, 0.30, 0.42, 1.0]),
    ("MOLDED", MAT_MOLDED, [0.22, 0.22, 0.24, 1.0]),
    ("ANODIZED", MAT_ANODIZED, [0.40, 0.44, 0.48, 1.0]),
];

#[derive(Deserialize)]
struct Manifest {
    entries: Vec<ManifestEntry>,
}

#[derive(Deserialize)]
struct ManifestEntry {
    name: String,
    kind: String,
    #[serde(default)]
    glb: Option<String>,
    #[serde(default)]
    tones: [[f32; 3]; 2],
}

struct SwatchSlot {
    name: String,
    kind: String,
    pos: Vec3,
    tint: [f32; 4],
    loaded: bool,
    pending: Option<PbrAssetData>,
}

pub struct TextureLab {
    pub active: bool,
    pub library_dir: PathBuf,
    slots: Vec<SwatchSlot>,
    need_load: bool,
    time: f32,
}

impl Default for TextureLab {
    fn default() -> Self {
        Self {
            active: false,
            library_dir: default_library_dir(),
            slots: Vec::new(),
            need_load: false,
            time: 0.0,
        }
    }
}

pub fn default_library_dir() -> PathBuf {
    let cwd = PathBuf::from("assets/textures/library");
    if cwd.exists() {
        return cwd;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside = dir.join("assets/textures/library");
            if beside.exists() {
                return beside;
            }
            // When running from target/iter/wiel_rts.exe, check repo root two levels up
            if let Some(repo) = dir.parent().and_then(|p| p.parent()) {
                let in_repo = repo.join("assets/textures/library");
                if in_repo.exists() {
                    return in_repo;
                }
            }
        }
    }
    cwd
}

impl TextureLab {
    pub fn reset(&mut self, active: bool) {
        self.active = active;
        self.time = 0.0;
        if active {
            self.library_dir = default_library_dir();
            self.need_load = true;
        }
    }

    pub fn reload(&mut self) {
        self.library_dir = default_library_dir();
        self.need_load = true;
    }

    /// Returns `true` if the user pressed `T` to cycle time of day.
    pub fn update(&mut self, dt: f32, input: &InputState) -> bool {
        if !self.active {
            return false;
        }
        self.time += dt;
        if input.is_key_just_pressed(KeyCode::KeyR) {
            self.reload();
        }
        if self.need_load {
            self.need_load = false;
            self.load_manifest();
        }
        input.is_key_just_pressed(KeyCode::KeyT)
    }

    fn load_manifest(&mut self) {
        self.slots.clear();
        let manifest_path = self.library_dir.join("library.json");
        let Ok(text) = std::fs::read_to_string(&manifest_path) else {
            println!("[texlab] library manifest not found at {}", manifest_path.display());
            return;
        };
        let Ok(manifest) = serde_json::from_str::<Manifest>(&text) else {
            println!("[texlab] failed to parse {}", manifest_path.display());
            return;
        };

        // Group entries into 3 rows by kind: banana_pro (z=-4), proc_spectral (z=-12), proc_organic (z=-20)
        let mut row_counts = [0usize; 3];
        for entry in manifest.entries.into_iter().take(MAX_SWATCHES) {
            let row = match entry.kind.as_str() {
                "banana_pro" => 0,
                "proc_spectral" => 1,
                _ => 2,
            };
            let col = row_counts[row];
            row_counts[row] += 1;
            let x = -22.5 + col as f32 * 5.0;
            let z = -4.0 - row as f32 * 8.0;
            let tint = [entry.tones[0][0].max(0.15), entry.tones[0][1].max(0.15), entry.tones[0][2].max(0.15), 1.0];
            let mut pending = None;
            let mut loaded = false;
            if let Some(rel) = entry.glb {
                let glb_path = self.library_dir.join(rel);
                if let Ok(bytes) = std::fs::read(&glb_path) {
                    if let Ok(asset) = PbrAssetData::from_glb(&bytes) {
                        pending = Some(asset);
                        loaded = true;
                    }
                }
            }
            self.slots.push(SwatchSlot {
                name: entry.name,
                kind: entry.kind,
                pos: Vec3::new(x, 0.0, z),
                tint,
                loaded,
                pending,
            });
        }
        println!(
            "[texlab] loaded {}/{} PBR library textures from {}",
            self.slots.iter().filter(|s| s.loaded).count(),
            self.slots.len(),
            self.library_dir.display()
        );
    }

    pub fn has_pending(&self) -> bool {
        self.active && self.slots.iter().any(|s| s.pending.is_some())
    }

    pub fn flush_uploads(&mut self, renderer: &mut Renderer) -> bool {
        let mut changed = false;
        for (k, slot) in self.slots.iter_mut().enumerate() {
            if let Some(asset) = slot.pending.take() {
                renderer.set_pbr_asset(k, Some(&asset));
                changed = true;
            }
        }
        changed
    }

    pub fn render(&self, renderer: &mut Renderer) {
        if !self.active {
            return;
        }
        // 1. Render all library PBR swatch monoliths + spheres (Banana Pro, Spectral, Organic)
        for (k, slot) in self.slots.iter().enumerate() {
            if slot.loaded {
                let mat = Mat4::from_translation(slot.pos);
                let center = slot.pos + Vec3::new(0.0, 1.2, 0.5);
                renderer.submit_pbr_asset(k, mat, [1.0; 4], None, 0, center, 3.0);
            } else {
                let center = slot.pos + Vec3::new(0.0, 1.1, 0.0);
                let mat = Mat4::from_scale_rotation_translation(Vec3::new(2.0, 2.2, 0.25), Quat::IDENTITY, center);
                renderer.submit(MeshId::Box, InstanceRaw::new(mat, slot.tint), center, 2.0);
            }
        }

        // 2. South strip (z = +6.0): all 26 Editor paintable Ground swatches as walkable pads
        for (i, g) in Ground::ALL.iter().enumerate() {
            let x = -25.0 + i as f32 * 2.0;
            let [a, b] = g.tones();
            let pos = Vec3::new(x, 0.06, 6.0);
            let mat = Mat4::from_scale_rotation_translation(Vec3::new(1.75, 0.12, 2.4), Quat::IDENTITY, pos);
            renderer.submit(MeshId::Box, InstanceRaw::new(mat, [a[0], a[1], a[2], 1.0]), pos, 2.0);
            // Small accent block showing the secondary tone
            let accent = Vec3::new(x, 0.22, 4.95);
            let amat = Mat4::from_scale_rotation_translation(Vec3::new(1.5, 0.24, 0.35), Quat::IDENTITY, accent);
            renderer.submit(MeshId::Box, InstanceRaw::new(amat, [b[0], b[1], b[2], 1.0]), accent, 1.2);
        }

        // 3. Far south gallery (z = +24.0): all 18 built-in engine MAT_* material cubes
        for (i, &(_, _, tint)) in ENGINE_MATS.iter().enumerate() {
            let x = -34.0 + i as f32 * 4.0;
            let pos = Vec3::new(x, 1.0, 24.0);
            let mat = Mat4::from_scale_rotation_translation(Vec3::splat(1.8), Quat::from_rotation_y(self.time * 0.25 + i as f32 * 0.3), pos);
            renderer.submit(super::models::gallery_cube(i), InstanceRaw::new(mat, tint), pos, 2.0);
        }
    }

    pub fn render_hud(&self, renderer: &mut Renderer, player_pos: Vec3, hd_textures: bool) {
        if !self.active {
            return;
        }
        let rect = [0.18, 0.845, 0.64, 0.10];
        ui::panel(renderer, rect);

        let p2 = Vec2::new(player_pos.x, player_pos.z);
        let mut title = StackText::<96>::new();
        let mut sub = StackText::<120>::new();

        // Find nearest library swatch, editor ground pad, or engine material cube
        let mut best_dist = 4.5f32;
        let mut found = false;
        for slot in &self.slots {
            let d = p2.distance(Vec2::new(slot.pos.x, slot.pos.z));
            if d < best_dist {
                best_dist = d;
                found = true;
                title.clear();
                sub.clear();
                let kind_label = match slot.kind.as_str() {
                    "banana_pro" => "NANO BANANA PRO",
                    "proc_spectral" => "PROCEDURAL (SPECTRAL FFT)",
                    "proc_organic" => "PROCEDURAL (ORGANIC)",
                    other => other,
                };
                let _ = write!(title, "TEXTURE: {}  [{}]", slot.name, kind_label);
                let _ = write!(sub, "PBR ALBEDO + NORMAL + HEIGHT + ORM   ROW: {}   LOADED: {}", if slot.pos.z > -8.0 { "1 BANANA PRO" } else if slot.pos.z > -16.0 { "2 SPECTRAL" } else { "3 ORGANIC" }, if slot.loaded { "YES" } else { "FALLBACK" });
            }
        }
        if !found {
            for (i, g) in Ground::ALL.iter().enumerate() {
                let d = p2.distance(Vec2::new(-25.0 + i as f32 * 2.0, 6.0));
                if d < best_dist {
                    best_dist = d;
                    found = true;
                    title.clear();
                    sub.clear();
                    let group = if i >= crate::game::custom::LIBRARY_GROUND_START { "TEXTURE LIBRARY" } else { "CLASSIC TERRAIN" };
                    let _ = write!(title, "EDITOR PAINT: {}  [{}]", g.label(), group);
                    let _ = write!(sub, "AVAILABLE IN MAP EDITOR -> TERRAIN -> {}   SLOT #{}", group, i + 1);
                }
            }
        }
        if !found {
            for (i, &(name, mat_id, _)) in ENGINE_MATS.iter().enumerate() {
                let d = p2.distance(Vec2::new(-34.0 + i as f32 * 4.0, 24.0));
                if d < best_dist {
                    best_dist = d;
                    found = true;
                    title.clear();
                    sub.clear();
                    let _ = write!(title, "ENGINE MATERIAL: MAT_{} (LAYER {})", name, mat_id);
                    let _ = write!(sub, "ACTIVE PACK: {}   SWITCH IN ESC -> SETTINGS", if hd_textures { "HD PACK" } else { "DEFAULT PROCEDURAL" });
                }
            }
        }
        if !found {
            let loaded = self.slots.iter().filter(|s| s.loaded).count();
            let _ = write!(title, "TEXTURE LAB   ({loaded} PBR LIBRARY SWATCHES + {} EDITOR GROUNDS + 18 ENGINE MATS)", Ground::ALL.len());
            let _ = write!(sub, "NORTH: BANANA PRO / SPECTRAL / ORGANIC   CENTER: EDITOR PAINT PADS   SOUTH: ENGINE MATERIALS");
        }

        ui::text_in(renderer, title.as_str(), rect[0] + 0.016, rect[1] + 0.012, rect[2] - 0.032, 0.016, ui::AMBER);
        ui::text_in(renderer, sub.as_str(), rect[0] + 0.016, rect[1] + 0.042, rect[2] - 0.032, 0.0125, [0.88, 0.90, 0.94, 1.0]);
        ui::text_in(renderer, "R: RELOAD LIBRARY   T: TIME OF DAY   ESC -> SETTINGS: HD PACK   C: CAMERA", rect[0] + 0.016, rect[1] + 0.070, rect[2] - 0.032, 0.0115, ui::DIM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::Game;

    #[test]
    fn texture_lab_library_has_three_complete_rows_with_packed_height() {
        let mut lab = TextureLab::default();
        lab.load_manifest();
        assert_eq!(lab.slots.len(), 30);
        for kind in ["banana_pro", "proc_spectral", "proc_organic"] {
            assert_eq!(lab.slots.iter().filter(|s| s.kind == kind).count(), 10);
        }
        for slot in lab.slots {
            let asset = slot.pending.expect(&slot.name);
            let normal = asset.primitives[0].material.normal_tex.as_ref().expect(&slot.name);
            assert_eq!((normal.width, normal.height), (512, 512));
            assert!(normal.rgba.chunks_exact(4).any(|px| px[3] != normal.rgba[3]), "{}", slot.name);
        }
    }

    #[test]
    fn texture_lab_opens_cleanly_and_is_peaceful() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::TextureLab);
        assert!(game.texture_lab.active);
        assert!(MapId::ALL.contains(&MapId::TextureLab));
        assert!(game.zombies.hold);
        assert!(game.player.alive);
        for _ in 0..10 {
            game.step(1.0 / 60.0, 1280.0, 720.0);
        }
        assert!(game.player.alive);
    }
}
