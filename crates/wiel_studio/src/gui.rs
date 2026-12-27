//! Interactive `eframe`/`egui` + `wgpu` Studio window launched when `wiel_studio` is run
//! without a subcommand (or via `3D STUDIO` in `wiel_rts` with `--export-dir <path>`).
//!
//! Includes bay selector, wear/dirt/damage/wetness sliders, GPU-baked PNG texture embedding,
//! live hot-reload export to `MODEL SHOWCASE`, and inline 6-view GPU diagnostic preview.

use std::path::PathBuf;

use eframe::egui;

use crate::anim::generate_dsl_clip;
use crate::doctor::{run_doctor, DoctorReport};
use crate::glb::{export_ir_file, export_ir_full_file, sample_ir_for_bay, HERO_BAYS};
use crate::matgraph::bake_albedo_png_bytes;
use crate::render::{validate_and_render_mode, RenderMode};
use crate::rig::{apply_wear_preset, auto_rig_hard_surface, WearPreset};

pub fn run_gui(export_dir: PathBuf) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([920.0, 680.0])
            .with_title("Wiel 3D Studio"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "Wiel 3D Studio",
        options,
        Box::new(move |_cc| Ok(Box::new(StudioApp::new(export_dir)))),
    )
    .map_err(|e| format!("eframe error: {e}"))
}

struct StudioApp {
    export_dir: String,
    selected_bay: usize,
    selected_preset: usize,
    selected_mode: usize,
    wear: f32,
    dirt: f32,
    damage: f32,
    wetness: f32,
    embed_pbr_texture: bool,
    status: String,
    last_report: String,
    preview_tex: Option<egui::TextureHandle>,
    doctor: DoctorReport,
}

impl StudioApp {
    fn new(export_dir: PathBuf) -> Self {
        let doctor = run_doctor();
        Self {
            export_dir: export_dir.display().to_string(),
            selected_bay: 3, // lapd_cruiser default
            selected_preset: 0,
            selected_mode: 0,
            wear: 0.15,
            dirt: 0.10,
            damage: 0.0,
            wetness: 0.05,
            embed_pbr_texture: true,
            status: "Ready. Export a GLB to hot-reload live in MODEL SHOWCASE.".into(),
            last_report: String::new(),
            preview_tex: None,
            doctor,
        }
    }

    fn load_preview(&mut self, ctx: &egui::Context, png_path: &PathBuf) {
        if let Ok(img) = image::open(png_path) {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            self.preview_tex = Some(ctx.load_texture("qa_preview", color_img, egui::TextureOptions::LINEAR));
        }
    }

    fn default_clip_for_bay(bay: &str) -> &'static str {
        match bay {
            "lapd_cruiser" => "vehicle_patrol",
            "uh1_huey" => "huey_flight",
            "revolver" => "revolver_fire",
            "desert_eagle" => "deagle_fire",
            "shotgun" => "shotgun_pump",
            "brown_horse" => "quadruped_gallop",
            _ => "humanoid_idle",
        }
    }
}

impl eframe::App for StudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Wiel 3D Studio — Agent-First 3D Asset Compiler");
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("GPU Backend:");
                let gpu_txt = self.doctor.gpu.adapter_name.as_deref().unwrap_or("Unavailable");
                let backend = self.doctor.gpu.backend.as_deref().unwrap_or("-");
                ui.strong(format!("{gpu_txt} ({backend})"));
                ui.separator();
                ui.label("Export Dir:");
                ui.text_edit_singleline(&mut self.export_dir);
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Bay:");
                egui::ComboBox::from_id_salt("bay_combo")
                    .selected_text(HERO_BAYS[self.selected_bay])
                    .show_ui(ui, |ui| {
                        for (i, &bay) in HERO_BAYS.iter().enumerate() {
                            ui.selectable_value(&mut self.selected_bay, i, format!("{i}: {bay}"));
                        }
                    });

                ui.label("Preset:");
                let prev_preset = self.selected_preset;
                egui::ComboBox::from_id_salt("preset_combo")
                    .selected_text(WearPreset::ALL[self.selected_preset].label())
                    .show_ui(ui, |ui| {
                        for (i, &p) in WearPreset::ALL.iter().enumerate() {
                            ui.selectable_value(&mut self.selected_preset, i, p.label());
                        }
                    });
                if self.selected_preset != prev_preset {
                    match WearPreset::ALL[self.selected_preset] {
                        WearPreset::FactoryNew => (self.wear, self.dirt, self.damage, self.wetness) = (0.04, 0.02, 0.0, 0.05),
                        WearPreset::PatrolWorn => (self.wear, self.dirt, self.damage, self.wetness) = (0.42, 0.45, 0.08, 0.12),
                        WearPreset::BattleDamaged => (self.wear, self.dirt, self.damage, self.wetness) = (0.85, 0.72, 0.80, 0.18),
                    }
                }

                ui.label("QA Mode:");
                egui::ComboBox::from_id_salt("mode_combo")
                    .selected_text(RenderMode::ALL[self.selected_mode].label())
                    .show_ui(ui, |ui| {
                        for (i, &m) in RenderMode::ALL.iter().enumerate() {
                            ui.selectable_value(&mut self.selected_mode, i, m.label());
                        }
                    });

                ui.checkbox(&mut self.embed_pbr_texture, "Embed GPU PBR Texture");
            });

            ui.horizontal(|ui| {
                ui.add(egui::Slider::new(&mut self.wear, 0.0..=1.0).text("Wear"));
                ui.add(egui::Slider::new(&mut self.dirt, 0.0..=1.0).text("Dirt"));
                ui.add(egui::Slider::new(&mut self.damage, 0.0..=1.0).text("Damage"));
                ui.add(egui::Slider::new(&mut self.wetness, 0.0..=1.0).text("Wetness"));
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Bake PBR & Export GLB to Showcase").clicked() {
                    let bay = HERO_BAYS[self.selected_bay];
                    let preset = WearPreset::ALL[self.selected_preset];
                    let mut ir = sample_ir_for_bay(bay);
                    apply_wear_preset(&mut ir, preset);
                    let rig = auto_rig_hard_surface(&mut ir);
                    let clip = generate_dsl_clip(&ir, Self::default_clip_for_bay(bay)).ok();
                    let clips: Vec<_> = clip.into_iter().collect();
                    let out = PathBuf::from(&self.export_dir).join(format!("{bay}.glb"));

                    let baked_png = if self.embed_pbr_texture && bay == "lapd_cruiser" {
                        bake_albedo_png_bytes(
                            [0.90, 0.91, 0.92, 1.0],
                            [0.06, 0.12, 0.26, 1.0],
                            [self.wear, self.dirt, self.damage, self.wetness],
                            true,
                            256,
                        )
                        .ok()
                    } else {
                        None
                    };
                    let tex_slice: Vec<(&str, &[u8])> = baked_png
                        .as_deref()
                        .map(|b| vec![("lapd_white_door_enamel", b)])
                        .unwrap_or_default();

                    match export_ir_full_file(&ir, &clips, &tex_slice, &out) {
                        Ok(bytes) => {
                            self.status = format!(
                                "Exported {} ({bytes} B, {} bones, {} embedded PNG). Hot-reloads in MODEL SHOWCASE <=0.5 s.",
                                out.display(),
                                rig.bones.len(),
                                tex_slice.len()
                            );
                        }
                        Err(e) => self.status = format!("Export failed: {e}"),
                    }
                }
                if ui.button("Export All 8 Bays").clicked() {
                    let preset = WearPreset::ALL[self.selected_preset];
                    let mut ok_count = 0usize;
                    let mut last_err = None;
                    for &bay in &HERO_BAYS {
                        let mut ir = sample_ir_for_bay(bay);
                        apply_wear_preset(&mut ir, preset);
                        auto_rig_hard_surface(&mut ir);
                        let out = PathBuf::from(&self.export_dir).join(format!("{bay}.glb"));
                        match export_ir_file(&ir, &out) {
                            Ok(_) => ok_count += 1,
                            Err(e) => last_err = Some(e),
                        }
                    }
                    self.status = match last_err {
                        Some(e) => format!("Exported {ok_count}/8 (error: {e})"),
                        None => format!("Exported all 8 GLBs (preset={}) to {}.", preset.label(), self.export_dir),
                    };
                }
                if ui.button("Validate & Render Live Preview").clicked() {
                    let bay = HERO_BAYS[self.selected_bay];
                    let mode = RenderMode::ALL[self.selected_mode];
                    let glb = PathBuf::from(&self.export_dir).join(format!("{bay}.glb"));
                    let png = PathBuf::from(&self.export_dir).join(format!("{bay}_{}.png", mode.label()));
                    if !glb.exists() {
                        let mut ir = sample_ir_for_bay(bay);
                        apply_wear_preset(&mut ir, WearPreset::ALL[self.selected_preset]);
                        auto_rig_hard_surface(&mut ir);
                        let _ = export_ir_file(&ir, &glb);
                    }
                    match validate_and_render_mode(&glb, &png, mode) {
                        Ok(report) => {
                            self.status = format!("Validated & rendered ({}): {}", mode.label(), png.display());
                            self.last_report = serde_json::to_string_pretty(&report).unwrap_or_default();
                            self.load_preview(ctx, &png);
                        }
                        Err(e) => self.status = format!("Validation failed: {e}"),
                    }
                }
            });

            ui.add_space(6.0);
            ui.colored_label(egui::Color32::from_rgb(240, 185, 75), &self.status);
            ui.separator();

            ui.columns(2, |cols| {
                cols[0].label("6-View Headless GPU Preview:");
                if let Some(tex) = &self.preview_tex {
                    let avail = cols[0].available_width().min(440.0);
                    cols[0].image((tex.id(), egui::vec2(avail, avail * (2.0 / 3.0))));
                } else {
                    cols[0].weak("Click 'Validate & Render Live Preview' to render the 6-view turnaround.");
                }

                cols[1].label("Deterministic QA Report:");
                egui::ScrollArea::vertical().max_height(320.0).show(&mut cols[1], |ui| {
                    ui.monospace(&self.last_report);
                });
            });
        });
    }
}
