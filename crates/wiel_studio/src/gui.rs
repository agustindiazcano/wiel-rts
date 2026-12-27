//! Minimal interactive `eframe`/`egui` + `wgpu` Studio window launched when `wiel_studio` is run
//! without a subcommand (or via `3D STUDIO` in `wiel_rts` with `--export-dir <path>`).

use std::path::PathBuf;

use eframe::egui;

use crate::doctor::{run_doctor, DoctorReport};
use crate::glb::{export_sample_glb, HERO_BAYS};
use crate::render::validate_and_render;

pub fn run_gui(export_dir: PathBuf) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([720.0, 520.0])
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
    status: String,
    last_report: String,
    doctor: DoctorReport,
}

impl StudioApp {
    fn new(export_dir: PathBuf) -> Self {
        let doctor = run_doctor();
        Self {
            export_dir: export_dir.display().to_string(),
            selected_bay: 3, // lapd_cruiser default
            status: "Ready. Export a sample GLB to hot-reload live in MODEL SHOWCASE.".into(),
            last_report: String::new(),
            doctor,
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
                let gpu_txt = self
                    .doctor
                    .gpu
                    .adapter_name
                    .as_deref()
                    .unwrap_or("Unavailable");
                let backend = self.doctor.gpu.backend.as_deref().unwrap_or("-");
                ui.strong(format!("{gpu_txt} ({backend})"));
            });
            ui.horizontal(|ui| {
                ui.label("Export Directory:");
                ui.text_edit_singleline(&mut self.export_dir);
            });

            ui.add_space(8.0);
            ui.label("Target Showcase Bay:");
            egui::ComboBox::from_id_salt("bay_combo")
                .selected_text(HERO_BAYS[self.selected_bay])
                .show_ui(ui, |ui| {
                    for (i, &bay) in HERO_BAYS.iter().enumerate() {
                        ui.selectable_value(&mut self.selected_bay, i, format!("{i}: {bay}"));
                    }
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Export Sample GLB to Showcase").clicked() {
                    let bay = HERO_BAYS[self.selected_bay];
                    let out = PathBuf::from(&self.export_dir).join(format!("{bay}.glb"));
                    match export_sample_glb(bay, &out) {
                        Ok((bytes, _)) => {
                            self.status = format!(
                                "Exported {} ({} bytes). MODEL SHOWCASE will hot-reload within 0.5 s.",
                                out.display(),
                                bytes
                            );
                        }
                        Err(e) => self.status = format!("Export failed: {e}"),
                    }
                }
                if ui.button("Export All 8 Sample GLBs").clicked() {
                    let mut ok_count = 0usize;
                    let mut last_err = None;
                    for &bay in &HERO_BAYS {
                        let out = PathBuf::from(&self.export_dir).join(format!("{bay}.glb"));
                        match export_sample_glb(bay, &out) {
                            Ok(_) => ok_count += 1,
                            Err(e) => last_err = Some(e),
                        }
                    }
                    self.status = match last_err {
                        Some(e) => format!("Exported {ok_count}/8 (error: {e})"),
                        None => format!("Exported all 8 sample GLBs to {}.", self.export_dir),
                    };
                }
                if ui.button("Validate & Render 6-View PNG").clicked() {
                    let bay = HERO_BAYS[self.selected_bay];
                    let glb = PathBuf::from(&self.export_dir).join(format!("{bay}.glb"));
                    let png = PathBuf::from(&self.export_dir).join(format!("{bay}_turnaround.png"));
                    if !glb.exists() {
                        let _ = export_sample_glb(bay, &glb);
                    }
                    match validate_and_render(&glb, &png) {
                        Ok(report) => {
                            self.status = format!("Validated & rendered 6-view sheet: {}", png.display());
                            self.last_report = serde_json::to_string_pretty(&report).unwrap_or_default();
                        }
                        Err(e) => self.status = format!("Validation failed: {e}"),
                    }
                }
            });

            ui.add_space(8.0);
            ui.colored_label(egui::Color32::from_rgb(240, 185, 75), &self.status);

            if !self.last_report.is_empty() {
                ui.separator();
                ui.label("Deterministic QA Report:");
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    ui.monospace(&self.last_report);
                });
            }
        });
    }
}
