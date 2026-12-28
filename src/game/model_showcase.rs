//! Interactive controller and live `.glb` hot-reloader for `MODEL SHOWCASE` (`MapId::ModelShowcase`).
//!
//! Watches `assets/studio/<bay_id>.glb` (polling mtime every 0.5 s + manual `R` / `showcase reload`),
//! parses binary glTF 2.0 with node-transform baking and engine material mapping, and uploads updated
//! meshes into the 8 reserved dynamic slots via `Renderer::set_meshes(&self.workshop.meshes)`.

use std::fmt::Write;
use std::path::PathBuf;
use std::time::SystemTime;

use glam::{Mat4, Quat, Vec3, Vec4};
use winit::keyboard::KeyCode;

use wiel_engine::font::StackText;
use wiel_engine::input::InputState;
use wiel_engine::mesh::{optimize, MeshKind, MeshTraits, OptimizedMesh};
use wiel_engine::pbr_asset::PbrAssetData;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::{
    InstanceRaw, MeshData, Vertex, MAT_ANODIZED, MAT_GLAZED_CERAMIC, MAT_GLOW, MAT_GUNMETAL,
    MAT_MOLDED, MAT_PLAIN, MAT_TWILL,
};

use crate::game::anim::head_look_at;
use crate::game::ids::MeshId;
use crate::game::models::{studio_slot, STUDIO_SLOTS};
use crate::game::soldier::{submit_living, Outfit, SoldierPose};
use crate::game::ui;
use crate::game::weapons::WeaponKind;
use crate::game::world::model_showcase::{COMPARE_OFFICER_POS, HERO_POS};

const POLL_INTERVAL: f32 = 0.5;
const MAX_VERTS_U16: usize = u16::MAX as usize;

#[derive(Copy, Clone, Debug)]
pub struct BaySpec {
    pub id: &'static str,
    pub label: &'static str,
    pub pos: Vec3,
    pub bay_yaw: f32,
    pub display_scale: f32,
    pub is_firearm: bool,
}

pub const BAYS: [BaySpec; STUDIO_SLOTS] = [
    BaySpec { id: "lapd_officer_f", label: "LAPD OFFICER (F)", pos: Vec3::new(-6.0, 0.18, -9.5), bay_yaw: 0.0, display_scale: 1.0, is_firearm: false },
    BaySpec { id: "us_sheriff_m", label: "US SHERIFF (M)", pos: Vec3::new(0.0, 0.18, -9.5), bay_yaw: 0.0, display_scale: 1.0, is_firearm: false },
    BaySpec { id: "brown_horse", label: "BROWN HORSE", pos: Vec3::new(6.0, 0.18, -9.5), bay_yaw: 0.0, display_scale: 1.0, is_firearm: false },
    BaySpec { id: "lapd_cruiser", label: "LAPD CRUISER", pos: Vec3::new(15.0, 0.16, -5.0), bay_yaw: -std::f32::consts::FRAC_PI_2, display_scale: 1.0, is_firearm: false },
    BaySpec { id: "uh1_huey", label: "UH-1 HUEY", pos: Vec3::new(15.0, 0.16, 7.5), bay_yaw: -std::f32::consts::FRAC_PI_2, display_scale: 1.0, is_firearm: false },
    BaySpec { id: "revolver", label: "REVOLVER", pos: Vec3::new(-12.0, 1.06, -4.0), bay_yaw: std::f32::consts::FRAC_PI_2, display_scale: 2.5, is_firearm: true },
    BaySpec { id: "desert_eagle", label: "DESERT EAGLE", pos: Vec3::new(-12.0, 1.06, 0.0), bay_yaw: std::f32::consts::FRAC_PI_2, display_scale: 2.5, is_firearm: true },
    BaySpec { id: "shotgun", label: "SHOTGUN", pos: Vec3::new(-12.0, 1.06, 4.0), bay_yaw: std::f32::consts::FRAC_PI_2, display_scale: 2.0, is_firearm: true },
];

#[derive(Default)]
struct SlotState {
    loaded: bool,
    tris: usize,
    verts: usize,
    radius: f32,
    mtime: Option<SystemTime>,
    file_len: u64,
    last_error: Option<String>,
    pending: Option<OptimizedMesh>,
    pending_pbr: Option<PbrAssetData>,
    use_pbr: bool,
    has_textures: bool,
    has_glass: bool,
    anim_clips: usize,
}

pub struct ModelShowcase {
    pub active: bool,
    pub studio_dir: PathBuf,
    pub selected_bay: usize,
    pub auto_spin: bool,
    pub hero_yaw: f32,
    time: f32,
    poll_timer: f32,
    slots: [SlotState; STUDIO_SLOTS],
}

impl Default for ModelShowcase {
    fn default() -> Self {
        Self {
            active: false,
            studio_dir: default_studio_dir(),
            selected_bay: 0,
            auto_spin: true,
            hero_yaw: 0.0,
            time: 0.0,
            poll_timer: 0.0,
            slots: std::array::from_fn(|_| SlotState::default()),
        }
    }
}

pub fn default_studio_dir() -> PathBuf {
    let cwd = PathBuf::from("assets/studio");
    if cwd.exists() {
        return cwd;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside = dir.join("assets/studio");
            if beside.exists() {
                return beside;
            }
        }
    }
    cwd
}

impl ModelShowcase {
    pub fn reset(&mut self, active: bool) {
        self.active = active;
        self.time = 0.0;
        self.poll_timer = POLL_INTERVAL; // trigger immediate poll on first frame
        if active {
            self.force_reload();
        }
    }

    pub fn select_bay_by_name(&mut self, query: &str) -> bool {
        if let Ok(idx) = query.parse::<usize>() {
            if idx < STUDIO_SLOTS {
                self.selected_bay = idx;
                return true;
            }
        }
        let q = query.to_ascii_lowercase();
        if let Some(idx) = BAYS.iter().position(|b| b.id == q || b.label.to_ascii_lowercase().contains(&q)) {
            self.selected_bay = idx;
            return true;
        }
        false
    }

    pub fn set_dir(&mut self, dir: PathBuf) {
        self.studio_dir = dir;
        self.force_reload();
    }

    pub fn force_reload(&mut self) {
        for slot in &mut self.slots {
            slot.mtime = None;
            slot.file_len = 0;
        }
        self.poll_files();
    }

    pub fn loaded_count(&self) -> usize {
        self.slots.iter().filter(|s| s.loaded).count()
    }

    pub fn slot_summary(&self, idx: usize) -> (bool, usize, usize) {
        let s = &self.slots[idx.min(STUDIO_SLOTS - 1)];
        (s.loaded, s.tris, s.verts)
    }

    /// Updates showcase controls and polls `.glb` files. Returns `true` if the user pressed `T`
    /// to cycle time of day.
    pub fn update(&mut self, dt: f32, input: &InputState) -> bool {
        if !self.active {
            return false;
        }
        self.time += dt;

        let keys = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
        ];
        for (i, &code) in keys.iter().enumerate() {
            if input.is_key_just_pressed(code) {
                self.selected_bay = i;
            }
        }
        if input.is_key_just_pressed(KeyCode::KeyH) {
            self.auto_spin = !self.auto_spin;
        }
        if input.is_key_down(KeyCode::KeyQ) {
            self.auto_spin = false;
            self.hero_yaw -= dt * 1.4;
        }
        if input.is_key_down(KeyCode::KeyE) {
            self.auto_spin = false;
            self.hero_yaw += dt * 1.4;
        }
        if input.is_key_just_pressed(KeyCode::KeyR) {
            self.force_reload();
        }
        let cycle_tod = input.is_key_just_pressed(KeyCode::KeyT);

        if self.auto_spin {
            self.hero_yaw = (self.hero_yaw + dt * 0.65) % std::f32::consts::TAU;
        }

        self.poll_timer += dt;
        if self.poll_timer >= POLL_INTERVAL {
            self.poll_timer = 0.0;
            self.poll_files();
        }
        cycle_tod
    }

    fn poll_files(&mut self) {
        for (k, bay) in BAYS.iter().enumerate() {
            let path = self.studio_dir.join(format!("{}.glb", bay.id));
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            let mtime = meta.modified().ok();
            let file_len = meta.len();
            let slot = &mut self.slots[k];
            if slot.mtime == mtime && slot.file_len == file_len && slot.loaded {
                continue;
            }
            slot.mtime = mtime;
            slot.file_len = file_len;
            let Ok(bytes) = std::fs::read(&path) else {
                slot.last_error = Some("read error".into());
                continue;
            };
            match PbrAssetData::from_glb(&bytes) {
                Ok(asset) => {
                    let tris = asset.total_triangles();
                    let verts = asset.total_vertices();
                    let has_textures = asset.has_textures();
                    let has_glass = asset.has_glass();
                    let anim_clips = asset.animations.len();
                    let radius = asset.radius.max(0.5);
                    slot.loaded = true;
                    slot.tris = tris;
                    slot.verts = verts;
                    slot.radius = radius;
                    slot.last_error = None;
                    slot.use_pbr = true;
                    slot.has_textures = has_textures;
                    slot.has_glass = has_glass;
                    slot.anim_clips = anim_clips;
                    slot.pending = None;
                    slot.pending_pbr = Some(asset);
                    println!(
                        "[showcase] hot-reloaded {} ({verts} verts, {tris} tris, tex={has_textures}, glass={has_glass}, anims={anim_clips})",
                        path.display()
                    );
                }
                Err(pbr_err) => match parse_glb_to_mesh(&bytes) {
                    Ok((mesh_data, radius)) => {
                        let tris = mesh_data.indices.len() / 3;
                        let verts = mesh_data.vertices.len();
                        let opt = optimize(
                            mesh_data,
                            MeshTraits {
                                kind: MeshKind::Static,
                                casts_shadow: true,
                                ..Default::default()
                            },
                        );
                        slot.loaded = true;
                        slot.tris = tris;
                        slot.verts = verts;
                        slot.radius = radius.max(0.5);
                        slot.last_error = None;
                        slot.use_pbr = false;
                        slot.has_textures = false;
                        slot.has_glass = false;
                        slot.anim_clips = 0;
                        slot.pending_pbr = None;
                        slot.pending = Some(opt);
                        println!("[showcase] hot-reloaded (fallback) {} ({verts} verts, {tris} tris)", path.display());
                    }
                    Err(err) => {
                        slot.last_error = Some(format!("{pbr_err} / {err}"));
                        println!("[showcase] failed to load {}: {pbr_err}", path.display());
                    }
                },
            }
        }
    }

    /// Whether a model that was read waits to be sent to the GPU.
    pub fn has_pending(&self) -> bool {
        self.active && self.slots.iter().any(|s| s.pending.is_some() || s.pending_pbr.is_some())
    }

    /// Uploads any newly hot-reloaded `.glb` meshes into `workshop.meshes` and/or the engine PBR slots.
    /// Must be called before `renderer.begin_frame`.
    pub fn flush_uploads(&mut self, meshes: &mut [OptimizedMesh], renderer: &mut Renderer) -> bool {
        let mut mesh_changed = false;
        let mut any_changed = false;
        for (k, slot) in self.slots.iter_mut().enumerate() {
            if let Some(asset) = slot.pending_pbr.take() {
                renderer.set_pbr_asset(k, Some(&asset));
                any_changed = true;
            }
            if let Some(opt) = slot.pending.take() {
                let idx = studio_slot(k).0;
                if idx < meshes.len() {
                    meshes[idx] = opt;
                    mesh_changed = true;
                    any_changed = true;
                }
            }
        }
        if mesh_changed && !meshes.is_empty() {
            renderer.set_meshes(meshes);
        }
        any_changed
    }

    pub fn render(&self, renderer: &mut Renderer, camera_eye: Vec3) {
        if !self.active {
            return;
        }

        // 1. Render all 8 dedicated bays
        for (k, bay) in BAYS.iter().enumerate() {
            let slot = &self.slots[k];
            if slot.loaded {
                let scale = bay.display_scale;
                let mat = Mat4::from_scale_rotation_translation(
                    Vec3::splat(scale),
                    Quat::from_rotation_y(bay.bay_yaw),
                    bay.pos,
                );
                let center = bay.pos + Vec3::Y * (slot.radius * scale * 0.5);
                let rad = slot.radius * scale + 0.5;
                if slot.use_pbr {
                    let anim_t = (slot.anim_clips > 0).then_some(self.time);
                    renderer.submit_pbr_asset(k, mat, [1.0; 4], anim_t, 0, center, rad);
                } else {
                    renderer.submit(studio_slot(k), InstanceRaw::new(mat, [1.0; 4]), center, rad);
                }
            } else {
                // Subtle unoccupied marker pedestal
                let marker_h = if bay.is_firearm { 0.16 } else { 0.45 };
                let marker_w = if bay.is_firearm { 0.28 } else { 0.70 };
                let center = bay.pos + Vec3::Y * (marker_h * 0.5);
                let tint = if k == self.selected_bay {
                    [0.85, 0.58, 0.18, 1.0]
                } else {
                    [0.24, 0.28, 0.34, 1.0]
                };
                let mat = Mat4::from_scale_rotation_translation(
                    Vec3::new(marker_w, marker_h, marker_w),
                    Quat::from_rotation_y(self.time * 0.4 + k as f32),
                    center,
                );
                renderer.submit(MeshId::Box, InstanceRaw::new(mat, tint), center, marker_w + 0.5);
            }
        }

        // 2. Center Hero Turntable: focused bay (0..7)
        let bay = BAYS[self.selected_bay];
        let slot = &self.slots[self.selected_bay];
        if slot.loaded {
            let scale = bay.display_scale;
            let lift = if bay.is_firearm { 0.95 } else { 0.0 };
            let hero_origin = HERO_POS + Vec3::Y * lift;
            let mat = Mat4::from_scale_rotation_translation(
                Vec3::splat(scale),
                Quat::from_rotation_y(self.hero_yaw),
                hero_origin,
            );
            let center = hero_origin + Vec3::Y * (slot.radius * scale * 0.5);
            let rad = slot.radius * scale + 0.8;
            let anim_t = (slot.anim_clips > 0).then_some(self.time);
            if slot.use_pbr {
                renderer.submit_pbr_asset(self.selected_bay, mat, [1.0; 4], anim_t, 0, center, rad);
            } else {
                renderer.submit(studio_slot(self.selected_bay), InstanceRaw::new(mat, [1.0; 4]), center, rad);
            }
            // For firearms, also show 1:1 true-scale reference beside the enlarged display
            if bay.is_firearm {
                let ref_pos = HERO_POS + Vec3::new(1.4, 0.75, 0.6);
                let ref_mat = Mat4::from_scale_rotation_translation(
                    Vec3::ONE,
                    Quat::from_rotation_y(self.hero_yaw),
                    ref_pos,
                );
                if slot.use_pbr {
                    renderer.submit_pbr_asset(self.selected_bay, ref_mat, [1.0; 4], anim_t, 0, ref_pos, slot.radius + 0.5);
                } else {
                    renderer.submit(
                        studio_slot(self.selected_bay),
                        InstanceRaw::new(ref_mat, [1.0; 4]),
                        ref_pos,
                        slot.radius + 0.5,
                    );
                }
            }
        } else {
            let center = HERO_POS + Vec3::Y * 0.55;
            let mat = Mat4::from_scale_rotation_translation(
                Vec3::new(0.85, 1.1, 0.85),
                Quat::from_rotation_y(self.hero_yaw),
                center,
            );
            renderer.submit(
                MeshId::Box,
                InstanceRaw::new(mat, [0.78, 0.52, 0.18, 1.0]),
                center,
                1.4,
            );
        }

        // 3. South Comparison Bay: live procedural Officer alongside procedural car/heli/firearms
        let officer_pose = SoldierPose {
            ground: COMPARE_OFFICER_POS,
            yaw: std::f32::consts::PI,
            stride: 0.0,
            phase: 0.0,
            move_angle: 0.0,
            lean: 0.0,
            recoil: 0.0,
            reload: 0.0,
            death: 0.0,
            weapon: WeaponKind::AssaultRifle,
            unarmed: None,
            seated: false,
            crouch: 0.0,
            prone: 0.0,
            sights: 0.2,
            tilt: 0.0,
            offhand: None,
            haul: None,
            outfit: Outfit::Officer,
            tint: [1.0; 4],
        };
        let look = head_look_at(COMPARE_OFFICER_POS + Vec3::Y * 1.55, std::f32::consts::PI, camera_eye, 14.0);
        submit_living(renderer, &officer_pose, self.time, look);
    }

    pub fn render_hud(&self, renderer: &mut Renderer) {
        if !self.active {
            return;
        }
        let rect = [0.12, 0.815, 0.76, 0.120];
        ui::panel(renderer, rect);

        let bay = BAYS[self.selected_bay];
        let slot = &self.slots[self.selected_bay];

        let mut top = StackText::<112>::new();
        let _ = write!(
            top,
            "MODEL SHOWCASE  |  BAY {}/8: {} ({}.glb)  |  LOADED: {}/8",
            self.selected_bay + 1,
            bay.label,
            bay.id,
            self.loaded_count()
        );
        ui::text_in(renderer, top.as_str(), rect[0] + 0.016, rect[1] + 0.014, rect[2] - 0.032, 0.0170, ui::AMBER);

        let mut mid = StackText::<128>::new();
        let spin = if self.auto_spin { "ON" } else { "OFF" };
        if slot.loaded {
            let mut tags = StackText::<36>::new();
            if slot.has_textures {
                let _ = write!(tags, " UV");
            }
            if slot.has_glass {
                let _ = write!(tags, " GLASS");
            }
            if slot.anim_clips > 0 {
                let _ = write!(tags, " ANIM({})", slot.anim_clips);
            }
            let _ = write!(
                mid,
                "LIVE GLB ({} TRIS / {} VERTS){}   SPIN: {spin}   YAW: {:.0} DEG",
                slot.tris,
                slot.verts,
                tags.as_str(),
                self.hero_yaw.to_degrees().rem_euclid(360.0)
            );
        } else if let Some(err) = &slot.last_error {
            let _ = write!(mid, "STATUS: LOAD ERROR ({err})");
        } else {
            let _ = write!(
                mid,
                "STATUS: WAITING FOR {}/{}.glb   SPIN: {spin}",
                self.studio_dir.display(),
                bay.id
            );
        }
        ui::text_in(renderer, mid.as_str(), rect[0] + 0.016, rect[1] + 0.048, rect[2] - 0.032, 0.0142, ui::INK);

        ui::text_in(
            renderer,
            "[1-8] FOCUS BAY   [H] SPIN   [Q/E] ROTATE   [R] RELOAD GLB   [T] DAY/SUNSET/NIGHT   [C] CAMERA",
            rect[0] + 0.016,
            rect[1] + 0.082,
            rect[2] - 0.032,
            0.0124,
            ui::DIM,
        );
    }
}

/// Lightweight glTF 2.0 binary (`.glb`) loader with node-transform baking and Wiel Engine material
/// mapping (`MAT_PLAIN`, `MAT_GUNMETAL`, `MAT_ANODIZED`, `MAT_MOLDED`, `MAT_TWILL`, `MAT_GLOW`,
/// `MAT_GLAZED_CERAMIC`).
pub fn parse_glb_to_mesh(bytes: &[u8]) -> Result<(MeshData, f32), String> {
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        return Err("not a binary GLB file".into());
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    if version != 2 {
        return Err(format!("unsupported glTF version {version}"));
    }
    let total_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let end = total_len.min(bytes.len());

    let mut json_slice: Option<&[u8]> = None;
    let mut bin_slice: &[u8] = &[];
    let mut offset = 12usize;
    while offset + 8 <= end {
        let chunk_len = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        let chunk_type = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap());
        offset += 8;
        if offset + chunk_len > end {
            return Err("truncated GLB chunk".into());
        }
        match chunk_type {
            0x4E4F_534A => json_slice = Some(&bytes[offset..offset + chunk_len]),
            0x004E_4942 => bin_slice = &bytes[offset..offset + chunk_len],
            _ => {}
        }
        offset += chunk_len;
    }

    let json_bytes = json_slice.ok_or_else(|| "missing JSON chunk".to_string())?;
    let json_str = std::str::from_utf8(json_bytes).map_err(|e| format!("utf8 json: {e}"))?;
    let root = Json::parse(json_str)?;

    let nodes = root.get("nodes").and_then(Json::as_arr);
    let meshes = root.get("meshes").and_then(Json::as_arr).ok_or("no meshes in GLB")?;
    let accessors = root.get("accessors").and_then(Json::as_arr).ok_or("no accessors in GLB")?;
    let views = root.get("bufferViews").and_then(Json::as_arr).ok_or("no bufferViews in GLB")?;
    let materials = root.get("materials").and_then(Json::as_arr);

    let mut out_verts: Vec<Vertex> = Vec::new();
    let mut out_indices: Vec<u16> = Vec::new();

    // Collect (mesh_idx, world_transform) pairs by walking the active scene graph
    let mut draw_list: Vec<(usize, Mat4)> = Vec::new();
    if let Some(nodes_arr) = nodes {
        let scene_idx = root.get("scene").and_then(Json::as_usize).unwrap_or(0);
        let root_nodes: Vec<usize> = root
            .get("scenes")
            .and_then(Json::as_arr)
            .and_then(|s| s.get(scene_idx))
            .and_then(|s| s.get("nodes"))
            .and_then(Json::as_arr)
            .map(|arr| arr.iter().filter_map(Json::as_usize).collect())
            .unwrap_or_else(|| (0..nodes_arr.len()).collect());
        for root_idx in root_nodes {
            walk_node(nodes_arr, root_idx, Mat4::IDENTITY, &mut draw_list);
        }
    } else {
        for i in 0..meshes.len() {
            draw_list.push((i, Mat4::IDENTITY));
        }
    }

    for (mesh_idx, world) in draw_list {
        let Some(mesh) = meshes.get(mesh_idx) else { continue };
        let Some(prims) = mesh.get("primitives").and_then(Json::as_arr) else { continue };
        let normal_mat = world.inverse().transpose();

        for prim in prims {
            let mode = prim.get("mode").and_then(Json::as_usize).unwrap_or(4);
            if mode != 4 {
                continue;
            }
            let Some(attrs) = prim.get("attributes") else { continue };
            let Some(pos_acc) = attrs.get("POSITION").and_then(Json::as_usize) else { continue };
            let positions = read_vec3_f32(accessors, views, bin_slice, pos_acc)?;
            if positions.is_empty() {
                continue;
            }
            if out_verts.len() + positions.len() > MAX_VERTS_U16 {
                break;
            }

            let normals = attrs
                .get("NORMAL")
                .and_then(Json::as_usize)
                .and_then(|i| read_vec3_f32(accessors, views, bin_slice, i).ok());
            let colors = attrs
                .get("COLOR_0")
                .and_then(Json::as_usize)
                .and_then(|i| read_color_rgb(accessors, views, bin_slice, i).ok());

            let (base_rgb, mat_id) = prim
                .get("material")
                .and_then(Json::as_usize)
                .and_then(|mi| materials.and_then(|m| m.get(mi)))
                .map(map_material)
                .unwrap_or(([0.75, 0.75, 0.75], MAT_PLAIN));

            let prim_indices: Vec<u32> = if let Some(idx_acc) = prim.get("indices").and_then(Json::as_usize) {
                read_indices(accessors, views, bin_slice, idx_acc)?
            } else {
                (0..positions.len() as u32).collect()
            };

            let base_vert = out_verts.len() as u16;
            let mut world_pos: Vec<Vec3> = Vec::with_capacity(positions.len());
            let mut world_nrm: Vec<Vec3> = Vec::with_capacity(positions.len());

            for (i, &p) in positions.iter().enumerate() {
                world_pos.push(world.transform_point3(p));
                let n = normals
                    .as_ref()
                    .and_then(|ns| ns.get(i).copied())
                    .map(|n| (normal_mat * Vec4::new(n.x, n.y, n.z, 0.0)).truncate().normalize_or(Vec3::Y))
                    .unwrap_or(Vec3::ZERO);
                world_nrm.push(n);
            }

            // Compute smooth fallback normals if NORMAL attribute was missing
            if normals.is_none() {
                for tri in prim_indices.chunks_exact(3) {
                    let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    if a < world_pos.len() && b < world_pos.len() && c < world_pos.len() {
                        let fnrm = (world_pos[b] - world_pos[a]).cross(world_pos[c] - world_pos[a]);
                        world_nrm[a] += fnrm;
                        world_nrm[b] += fnrm;
                        world_nrm[c] += fnrm;
                    }
                }
                for n in &mut world_nrm {
                    *n = n.normalize_or(Vec3::Y);
                }
            }

            for i in 0..world_pos.len() {
                let vc = colors.as_ref().and_then(|cs| cs.get(i).copied()).unwrap_or([1.0, 1.0, 1.0]);
                let r = linear_to_srgb_u8(base_rgb[0] * vc[0]);
                let g = linear_to_srgb_u8(base_rgb[1] * vc[1]);
                let b = linear_to_srgb_u8(base_rgb[2] * vc[2]);
                let n = world_nrm[i];
                out_verts.push(Vertex {
                    position: world_pos[i].to_array(),
                    normal: [
                        (n.x * 127.0).round().clamp(-127.0, 127.0) as i8,
                        (n.y * 127.0).round().clamp(-127.0, 127.0) as i8,
                        (n.z * 127.0).round().clamp(-127.0, 127.0) as i8,
                        0,
                    ],
                    color: [r, g, b, mat_id],
                });
            }

            for tri in prim_indices.chunks_exact(3) {
                let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                if a < world_pos.len() && b < world_pos.len() && c < world_pos.len() {
                    out_indices.push(base_vert + a as u16);
                    out_indices.push(base_vert + b as u16);
                    out_indices.push(base_vert + c as u16);
                }
            }
        }
    }

    if out_verts.is_empty() || out_indices.is_empty() {
        return Err("GLB contains no triangle geometry".into());
    }

    let mut max_r2 = 0.25_f32;
    for v in &out_verts {
        let p = Vec3::from_array(v.position);
        max_r2 = max_r2.max(p.length_squared());
    }
    Ok((MeshData { vertices: out_verts, indices: out_indices }, max_r2.sqrt()))
}

fn walk_node(nodes: &[Json], idx: usize, parent: Mat4, out: &mut Vec<(usize, Mat4)>) {
    let Some(node) = nodes.get(idx) else { return };
    let local = node_transform(node);
    let world = parent * local;
    if let Some(mesh_idx) = node.get("mesh").and_then(Json::as_usize) {
        out.push((mesh_idx, world));
    }
    if let Some(children) = node.get("children").and_then(Json::as_arr) {
        for child in children {
            if let Some(ci) = child.as_usize() {
                walk_node(nodes, ci, world, out);
            }
        }
    }
}

fn node_transform(node: &Json) -> Mat4 {
    if let Some(arr) = node.get("matrix").and_then(Json::as_arr) {
        if arr.len() == 16 {
            let mut cols = [0.0_f32; 16];
            for (i, v) in arr.iter().enumerate() {
                cols[i] = v.as_f32().unwrap_or(0.0);
            }
            return Mat4::from_cols_array(&cols);
        }
    }
    let t = node
        .get("translation")
        .and_then(Json::as_arr)
        .filter(|a| a.len() == 3)
        .map(|a| Vec3::new(a[0].as_f32().unwrap_or(0.0), a[1].as_f32().unwrap_or(0.0), a[2].as_f32().unwrap_or(0.0)))
        .unwrap_or(Vec3::ZERO);
    let r = node
        .get("rotation")
        .and_then(Json::as_arr)
        .filter(|a| a.len() == 4)
        .map(|a| Quat::from_xyzw(a[0].as_f32().unwrap_or(0.0), a[1].as_f32().unwrap_or(0.0), a[2].as_f32().unwrap_or(0.0), a[3].as_f32().unwrap_or(1.0)).normalize())
        .unwrap_or(Quat::IDENTITY);
    let s = node
        .get("scale")
        .and_then(Json::as_arr)
        .filter(|a| a.len() == 3)
        .map(|a| Vec3::new(a[0].as_f32().unwrap_or(1.0), a[1].as_f32().unwrap_or(1.0), a[2].as_f32().unwrap_or(1.0)))
        .unwrap_or(Vec3::ONE);
    Mat4::from_scale_rotation_translation(s, r, t)
}

fn map_material(mat: &Json) -> ([f32; 3], u8) {
    let pbr = mat.get("pbrMetallicRoughness");
    let base = pbr
        .and_then(|p| p.get("baseColorFactor"))
        .and_then(Json::as_arr)
        .filter(|a| a.len() >= 3)
        .map(|a| [a[0].as_f32().unwrap_or(1.0), a[1].as_f32().unwrap_or(1.0), a[2].as_f32().unwrap_or(1.0)])
        .unwrap_or([0.8, 0.8, 0.8]);
    let metallic = pbr.and_then(|p| p.get("metallicFactor")).and_then(Json::as_f32).unwrap_or(0.0);
    let roughness = pbr.and_then(|p| p.get("roughnessFactor")).and_then(Json::as_f32).unwrap_or(0.6);
    let emissive_lum = mat
        .get("emissiveFactor")
        .and_then(Json::as_arr)
        .filter(|a| a.len() >= 3)
        .map(|a| a[0].as_f32().unwrap_or(0.0).max(a[1].as_f32().unwrap_or(0.0)).max(a[2].as_f32().unwrap_or(0.0)))
        .unwrap_or(0.0);
    let name = mat.get("name").and_then(Json::as_str).unwrap_or("").to_ascii_lowercase();

    let mat_id = if emissive_lum > 0.15
        || name.contains("glow")
        || name.contains("emissive")
        || name.contains("lightbar")
        || name.contains("siren")
        || name.contains("neon")
    {
        MAT_GLOW
    } else if name.contains("ceramic")
        || name.contains("glass")
        || name.contains("windshield")
        || name.contains("canopy")
        || name.contains("window")
        || name.contains("clearcoat")
        || name.contains("enamel")
    {
        MAT_GLAZED_CERAMIC
    } else if name.contains("gunmetal")
        || name.contains("steel")
        || name.contains("barrel")
        || name.contains("slide")
        || name.contains("cylinder")
        || name.contains("chrome")
    {
        MAT_GUNMETAL
    } else if name.contains("anodized")
        || name.contains("aluminum")
        || name.contains("alloy")
        || name.contains("rotor")
        || name.contains("fuselage")
    {
        MAT_ANODIZED
    } else if name.contains("molded")
        || name.contains("polymer")
        || name.contains("rubber")
        || name.contains("tire")
        || name.contains("grip")
        || name.contains("plastic")
    {
        MAT_MOLDED
    } else if name.contains("twill")
        || name.contains("cloth")
        || name.contains("fabric")
        || name.contains("uniform")
        || name.contains("leather")
        || name.contains("coat")
        || name.contains("hair")
    {
        MAT_TWILL
    } else if metallic > 0.65 {
        MAT_GUNMETAL
    } else if metallic > 0.35 {
        MAT_ANODIZED
    } else if roughness < 0.22 {
        MAT_GLAZED_CERAMIC
    } else if roughness > 0.82 {
        MAT_TWILL
    } else {
        MAT_PLAIN
    };

    (base, mat_id)
}

fn linear_to_srgb_u8(v: f32) -> u8 {
    // wiel_engine Vertex::color stores linear albedo in 0..255; glTF baseColorFactor is already linear.
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn accessor_slice<'a>(
    accessors: &[Json],
    views: &[Json],
    bin: &'a [u8],
    acc_idx: usize,
) -> Result<(&'a [u8], usize, usize, usize, usize), String> {
    let acc = accessors.get(acc_idx).ok_or("accessor index out of range")?;
    let view_idx = acc.get("bufferView").and_then(Json::as_usize).ok_or("accessor missing bufferView")?;
    let view = views.get(view_idx).ok_or("bufferView index out of range")?;
    let count = acc.get("count").and_then(Json::as_usize).ok_or("accessor missing count")?;
    let comp_type = acc.get("componentType").and_then(Json::as_usize).ok_or("accessor missing componentType")?;
    let acc_off = acc.get("byteOffset").and_then(Json::as_usize).unwrap_or(0);
    let view_off = view.get("byteOffset").and_then(Json::as_usize).unwrap_or(0);
    let view_len = view.get("byteLength").and_then(Json::as_usize).ok_or("bufferView missing byteLength")?;
    let stride = view.get("byteStride").and_then(Json::as_usize).unwrap_or(0);
    let start = view_off + acc_off;
    let end = (view_off + view_len).min(bin.len());
    if start > end {
        return Err("accessor slice out of bounds".into());
    }
    let elem_type = acc.get("type").and_then(Json::as_str).unwrap_or("SCALAR");
    let comps = match elem_type {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        _ => 1,
    };
    Ok((&bin[start..end], count, comp_type, comps, stride))
}

fn read_vec3_f32(accessors: &[Json], views: &[Json], bin: &[u8], acc_idx: usize) -> Result<Vec<Vec3>, String> {
    let (data, count, comp_type, comps, stride) = accessor_slice(accessors, views, bin, acc_idx)?;
    if comp_type != 5126 || comps < 3 {
        return Err("expected VEC3 f32 accessor".into());
    }
    let step = if stride > 0 { stride } else { comps * 4 };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let off = i * step;
        if off + 12 > data.len() {
            return Err("truncated VEC3 data".into());
        }
        let x = f32::from_le_bytes(data[off..off + 4].try_into().unwrap());
        let y = f32::from_le_bytes(data[off + 4..off + 8].try_into().unwrap());
        let z = f32::from_le_bytes(data[off + 8..off + 12].try_into().unwrap());
        out.push(Vec3::new(x, y, z));
    }
    Ok(out)
}

fn read_color_rgb(accessors: &[Json], views: &[Json], bin: &[u8], acc_idx: usize) -> Result<Vec<[f32; 3]>, String> {
    let (data, count, comp_type, comps, stride) = accessor_slice(accessors, views, bin, acc_idx)?;
    if comps < 3 {
        return Err("COLOR_0 must have at least 3 components".into());
    }
    let comp_size = match comp_type {
        5121 => 1,
        5123 => 2,
        5126 => 4,
        _ => return Err("unsupported COLOR_0 componentType".into()),
    };
    let step = if stride > 0 { stride } else { comps * comp_size };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let off = i * step;
        if off + 3 * comp_size > data.len() {
            return Err("truncated COLOR_0 data".into());
        }
        let rgb = match comp_type {
            5121 => [data[off] as f32 / 255.0, data[off + 1] as f32 / 255.0, data[off + 2] as f32 / 255.0],
            5123 => [
                u16::from_le_bytes(data[off..off + 2].try_into().unwrap()) as f32 / 65535.0,
                u16::from_le_bytes(data[off + 2..off + 4].try_into().unwrap()) as f32 / 65535.0,
                u16::from_le_bytes(data[off + 4..off + 6].try_into().unwrap()) as f32 / 65535.0,
            ],
            5126 => [
                f32::from_le_bytes(data[off..off + 4].try_into().unwrap()),
                f32::from_le_bytes(data[off + 4..off + 8].try_into().unwrap()),
                f32::from_le_bytes(data[off + 8..off + 12].try_into().unwrap()),
            ],
            _ => unreachable!(),
        };
        out.push(rgb);
    }
    Ok(out)
}

fn read_indices(accessors: &[Json], views: &[Json], bin: &[u8], acc_idx: usize) -> Result<Vec<u32>, String> {
    let (data, count, comp_type, _, stride) = accessor_slice(accessors, views, bin, acc_idx)?;
    let comp_size = match comp_type {
        5121 => 1,
        5123 => 2,
        5125 => 4,
        _ => return Err("unsupported index componentType".into()),
    };
    let step = if stride > 0 { stride } else { comp_size };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let off = i * step;
        if off + comp_size > data.len() {
            return Err("truncated index buffer".into());
        }
        let idx = match comp_type {
            5121 => data[off] as u32,
            5123 => u16::from_le_bytes(data[off..off + 2].try_into().unwrap()) as u32,
            5125 => u32::from_le_bytes(data[off..off + 4].try_into().unwrap()),
            _ => unreachable!(),
        };
        out.push(idx);
    }
    Ok(out)
}

/// Minimal zero-dependency JSON parser for binary glTF headers.
#[derive(Debug, Clone)]
enum Json {
    Null,
    Bool(#[allow(dead_code)] bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn parse(src: &str) -> Result<Self, String> {
        let mut p = JsonParser { bytes: src.as_bytes(), pos: 0 };
        p.skip_ws();
        p.value()
    }

    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(v) => Some(v),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    fn as_f32(&self) -> Option<f32> {
        match self {
            Json::Num(n) => Some(*n as f32),
            _ => None,
        }
    }

    fn as_usize(&self) -> Option<usize> {
        match self {
            Json::Num(n) if *n >= 0.0 => Some(*n as usize),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        match self.peek().ok_or("unexpected EOF in JSON")? {
            b'{' => self.object(),
            b'[' => self.array(),
            b'"' => self.string().map(Json::Str),
            b't' => self.lit(b"true", Json::Bool(true)),
            b'f' => self.lit(b"false", Json::Bool(false)),
            b'n' => self.lit(b"null", Json::Null),
            b'-' | b'0'..=b'9' => self.number(),
            c => Err(format!("unexpected JSON byte 0x{c:02x}")),
        }
    }

    fn lit(&mut self, expected: &[u8], val: Json) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(expected) {
            self.pos += expected.len();
            Ok(val)
        } else {
            Err("invalid JSON literal".into())
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
        {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|e| e.to_string())?;
        s.parse::<f64>().map(Json::Num).map_err(|e| format!("bad JSON number '{s}': {e}"))
    }

    fn string(&mut self) -> Result<String, String> {
        self.pos += 1; // skip '"'
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    if self.pos >= self.bytes.len() {
                        return Err("unterminated escape".into());
                    }
                    let esc = self.bytes[self.pos];
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' if self.pos + 4 <= self.bytes.len() => {
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).unwrap_or("003f");
                            self.pos += 4;
                            if let Ok(cp) = u32::from_str_radix(hex, 16) {
                                if let Some(ch) = char::from_u32(cp) {
                                    out.push(ch);
                                }
                            }
                        }
                        other => out.push(other as char),
                    }
                }
                _ => out.push(b as char),
            }
        }
        Err("unterminated JSON string".into())
    }

    fn array(&mut self) -> Result<Json, String> {
        self.pos += 1; // skip '['
        let mut arr = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Arr(arr));
        }
        loop {
            arr.push(self.value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Arr(arr));
                }
                _ => return Err("expected ',' or ']' in JSON array".into()),
            }
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.pos += 1; // skip '{'
        let mut pairs = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Obj(pairs));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err("expected object key string".into());
            }
            let key = self.string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err("expected ':' after object key".into());
            }
            self.pos += 1;
            let val = self.value()?;
            pairs.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Obj(pairs));
                }
                _ => return Err("expected ',' or '}' in JSON object".into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_glb(mat_name: &str, translation: [f32; 3]) -> Vec<u8> {
        let positions: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let indices: [u16; 3] = [0, 1, 2];
        let mut bin = Vec::new();
        for p in positions {
            for f in p {
                bin.extend_from_slice(&f.to_le_bytes());
            }
        }
        let idx_off = bin.len();
        for i in indices {
            bin.extend_from_slice(&i.to_le_bytes());
        }
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0,"translation":[{},{},{}]}}],"materials":[{{"name":"{}","pbrMetallicRoughness":{{"baseColorFactor":[0.2,0.5,0.9,1.0],"metallicFactor":0.8,"roughnessFactor":0.3}}}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"material":0}}]}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}},{{"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":36}},{{"buffer":0,"byteOffset":{idx_off},"byteLength":6}}],"buffers":[{{"byteLength":{}}}]}}"#,
            translation[0],
            translation[1],
            translation[2],
            mat_name,
            bin.len()
        );
        let mut json_bytes = json.into_bytes();
        while json_bytes.len() % 4 != 0 {
            json_bytes.push(b' ');
        }
        let total = 12 + 8 + json_bytes.len() + 8 + bin.len();
        let mut glb = Vec::with_capacity(total);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&(total as u32).to_le_bytes());
        glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
        glb.extend_from_slice(&json_bytes);
        glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x004E_4942u32.to_le_bytes());
        glb.extend_from_slice(&bin);
        glb
    }

    #[test]
    fn glb_loader_bakes_node_transforms_and_maps_engine_materials() {
        let glb = make_test_glb("gunmetal_receiver", [2.0, 1.5, -3.0]);
        let (mesh, radius) = parse_glb_to_mesh(&glb).expect("valid GLB");
        assert_eq!(mesh.vertices.len(), 3);
        assert_eq!(mesh.indices, vec![0, 1, 2]);
        assert!((mesh.vertices[0].position[0] - 2.0).abs() < 1e-5);
        assert!((mesh.vertices[0].position[1] - 1.5).abs() < 1e-5);
        assert!((mesh.vertices[0].position[2] + 3.0).abs() < 1e-5);
        assert_eq!(mesh.vertices[0].color[3], MAT_GUNMETAL);
        assert!(radius > 3.0);

        let glass = parse_glb_to_mesh(&make_test_glb("windshield_glass", [0.0; 3])).unwrap().0;
        assert_eq!(glass.vertices[0].color[3], MAT_GLAZED_CERAMIC);

        let siren = parse_glb_to_mesh(&make_test_glb("lightbar_emissive", [0.0; 3])).unwrap().0;
        assert_eq!(siren.vertices[0].color[3], MAT_GLOW);
    }

    #[test]
    fn showcase_bay_lookup_matches_indices_and_names() {
        let mut sc = ModelShowcase::default();
        assert!(sc.select_bay_by_name("lapd_cruiser"));
        assert_eq!(sc.selected_bay, 3);
        assert!(sc.select_bay_by_name("7"));
        assert_eq!(sc.selected_bay, 7);
        assert!(!sc.select_bay_by_name("nonexistent_bay"));
    }
}
