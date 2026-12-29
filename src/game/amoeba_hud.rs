//! Dedicated HUD & tactical overlay for CHIMERA OUTBREAK (`MapId::Amoeba`).
//!
//! Draws the meteorite intro letterbox, world-space markers and contextual prompts,
//! Beast DNA scent sense, underground nest cocoon tags, bottom-right tactical valley minimap,
//! top status/escalation plates, RTS drag-selection box, interactive Nest & Evolution menu,
//! victory/defeat banner, and bottom controls strip with zero heap allocations per frame.

use std::fmt::Write as _;

use glam::{Vec2, Vec3};

use wiel_engine::camera::TacticalCamera;
use wiel_engine::font::StackText;
use wiel_engine::hud::Color;
use wiel_engine::renderer::Renderer;

use crate::game::amoeba::{
    AmoebaGame, HumanRole, HumanState, Layer, Outcome, UnitKind, WallMode, COST_ABDUCTOR,
    COST_BRUTE, COST_FIREPROOF, COST_LEAPER, COST_NEST, COST_SPITTER, COST_TUNNEL, MAX_WALL_SLOTS,
};
use crate::game::models::amoeba::{
    cocoon_slot, height as amoeba_height, BARN, CROSS_Z, LAKE, LAKE_RADIUS, MAIN_X, NEST_POS,
};
use crate::game::ui::{self, Tone};
use crate::game::world::amoeba::ARENA;

/// Intro cinematic timestamps matching `amoeba.rs`.
const SPACE_END: f32 = 4.2;
const FALL_END: f32 = 7.8;
const INTRO_END: f32 = 10.6;

/// Nest wall incubation / infiltration cycle durations matching `amoeba.rs`.
const INCUBATE_SECS: f32 = 13.0;
const INFILTRATE_SECS: f32 = 4.5;

const BIO_GREEN: Color = ui::hex(0x4AF29B, 1.0);
const LIME: Color = ui::hex(0x88FF4D, 1.0);
const PURPLE: Color = ui::hex(0xD25EFF, 1.0);
const POLICE_BLUE: Color = ui::hex(0x4EA8FF, 1.0);
const WATER_BLUE: Color = ui::hex(0x165678, 0.85);
const BARN_BROWN: Color = ui::hex(0x9E5834, 0.95);
const ROAD_SLATE: Color = ui::hex(0x2F3944, 0.90);

/// Renders the complete Chimera Outbreak HUD and tactical overlay.
pub fn render(
    g: &AmoebaGame,
    renderer: &mut Renderer,
    camera: &TacticalCamera,
    mouse_pos: Vec2,
    screen_w: f32,
    screen_h: f32,
) {
    if !g.active {
        return;
    }

    // 1. Meteorite intro cinematic: reentry heat veil + crisp letterbox captions
    if let Some(t) = g.intro {
        render_intro(renderer, t);
        return;
    }

    // 2. World-space floating markers, contextual prompts & scent sense
    if g.outcome == Outcome::Playing {
        match g.layer {
            Layer::Surface => render_surface_markers(g, renderer, camera),
            Layer::Nest => render_nest_markers(g, renderer, camera),
        }
    }

    // 3. RTS drag-selection box
    if g.rts {
        if let Some(start) = g.drag_start {
            render_drag_box(renderer, start, mouse_pos, screen_w, screen_h);
        }
    }

    // 4. Top-left organism & DNA plate + top-right alert escalation plate
    render_status_plate(g, renderer);
    render_alert_plate(g, renderer);

    // Center-top ephemeral notice banner (fitted cleanly between top-left & top-right plates)
    if g.notice_timer > 0.0 && !g.notice.as_str().is_empty() {
        let alpha = (g.notice_timer / 0.6).clamp(0.0, 1.0);
        let msg = g.notice.as_str();
        let h = 0.0145;
        let max_w = 0.344;
        let plate_w = (ui::width(renderer, msg, h) + 0.024).min(max_w);
        let cx = 0.512;
        let y = 0.022;
        ui::plate(renderer, [cx - plate_w * 0.5, y, plate_w, h * 2.1], alpha * 0.92);
        let inner_w = plate_w - 0.020;
        let text_w = ui::width(renderer, msg, h).min(inner_w);
        ui::text_in(renderer, msg, cx - text_w * 0.5, y + h * 0.55, inner_w, h, ui::fade(BIO_GREEN, alpha));
    }

    // 5. Bottom-right tactical valley minimap
    render_minimap(g, renderer);

    // 6. Nest & Evolution modal menu (`B`)
    if g.menu_open && g.outcome == Outcome::Playing {
        render_evolution_menu(g, renderer);
    }

    // 7. Victory / Defeat banner
    if g.outcome != Outcome::Playing {
        render_outcome_banner(g, renderer);
    }

    // Bottom controls hint strip
    render_controls_strip(g, renderer);
}

fn render_intro(r: &mut Renderer, t: f32) {
    // Atmospheric reentry plasma flash peaking at SPACE_END
    let heat = (1.0 - (t - SPACE_END).abs() / 0.90).clamp(0.0, 1.0);
    if heat > 0.01 {
        let core = [1.0, 0.50 + 0.38 * heat, 0.16 + 0.50 * heat, heat * 0.72];
        let edge = [1.0, 0.28, 0.06, heat * 0.92];
        r.submit_hud_gradient([0.0, 0.0, 1.0, 1.0], [edge, edge, core, core]);
        r.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [1.0, 0.78, 0.42, heat * heat * 0.45]);
    }

    // Bioluminescent impact splash flash right after FALL_END
    if t >= FALL_END {
        let splash = (1.0 - (t - FALL_END) / 0.65).clamp(0.0, 1.0);
        if splash > 0.01 {
            r.submit_hud_rect(0.0, 0.0, 1.0, 1.0, ui::fade(ui::CYAN, splash * splash * 0.42));
        }
    }

    let k = (t / 0.45).min((INTRO_END - t) / 0.55).clamp(0.0, 1.0);
    let (caption, col) = if t < SPACE_END {
        ("ORBITAL ENTRY — METEORITE DETECTED", ui::CYAN)
    } else if t < FALL_END {
        ("VALLEY DESCENT — IMPACT TRAJECTORY: LAKE BASIN", ui::AMBER)
    } else {
        ("CHIMERA OUTBREAK — AQUATIC ORIGIN", BIO_GREEN)
    };
    ui::letterbox(r, k, caption, col);
}

fn project(camera: &TacticalCamera, world_pos: Vec3) -> Option<Vec2> {
    camera
        .world_to_screen01(world_pos)
        .filter(|p| (0.04..=0.96).contains(&p.x) && (0.06..=0.92).contains(&p.y))
}

fn floating_pill(r: &mut Renderer, center: Vec2, label: &str, h: f32, accent: Color, alpha: f32) {
    let tw = ui::width(r, label, h);
    let pad_x = 0.010;
    let w = tw + pad_x * 2.0;
    let bh = h * 1.85;
    let rect = [center.x - w * 0.5, center.y - bh * 0.5, w, bh];
    r.submit_hud_round(
        rect,
        ui::R_SMALL * 0.85,
        ui::hex(0x0B1218, 0.86 * alpha),
        ui::hex(0x060A0F, 0.92 * alpha),
    );
    r.submit_hud_ring(rect, ui::R_SMALL * 0.85, ui::fade(accent, 0.78 * alpha));
    ui::center(r, label, center.x, center.y - h * 0.5, h, ui::fade(accent, alpha));
}

fn surface_actor_pos(g: &AmoebaGame) -> Vec2 {
    g.possessed
        .and_then(|i| g.humans.get(i))
        .map(|h| h.pos)
        .unwrap_or(g.pos)
}

fn has_free_wall_slot(g: &AmoebaGame) -> bool {
    g.wall_victims() < MAX_WALL_SLOTS
}

fn render_surface_markers(g: &AmoebaGame, r: &mut Renderer, camera: &TacticalCamera) {
    let actor = surface_actor_pos(g);

    // 1. Tunnel mouth markers + [E] ENTER / [E] DEPOSIT ON WALL when close
    for t in &g.tunnels {
        let gy = amoeba_height(t.pos.x, t.pos.y).max(0.0);
        let Some(p) = project(camera, Vec3::new(t.pos.x, gy + 1.55, t.pos.y)) else {
            continue;
        };
        let dist = actor.distance(t.pos);
        let mut lbl = StackText::<40>::new();
        if dist > 6.0 {
            let _ = write!(lbl, "{}  {dist:.0}M", t.label);
        } else {
            let _ = write!(lbl, "{}", t.label);
        }
        ui::waypoint(r, p, lbl.as_str(), ui::CYAN);

        if !g.rts && g.possessed.is_none() {
            if g.dragging.is_some() {
                if dist < 4.8 {
                    floating_pill(r, Vec2::new(p.x, p.y + 0.028), "[E] DEPOSIT ON WALL", 0.0135, BIO_GREEN, 0.98);
                } else {
                    floating_pill(r, Vec2::new(p.x, p.y + 0.026), "DRAG CAPTIVE HERE", 0.012, ui::AMBER, 0.85);
                }
            } else if dist < 4.2 {
                floating_pill(r, Vec2::new(p.x, p.y + 0.028), "[E] ENTER", 0.0135, ui::CYAN, 0.96);
            }
        }
    }

    // 2. Beast DNA (Dog/Cow) scent sense: subtle amber markers over nearby alive humans even through walls
    if g.dna.beast {
        let pulse = 0.72 + 0.28 * (g.elapsed * 3.8).sin();
        let aspect = r.hud_aspect();
        for h in &g.humans {
            if h.state != HumanState::Alive {
                continue;
            }
            let dist = actor.distance(h.pos);
            if dist > 46.0 || dist < 1.5 {
                continue;
            }
            let gy = amoeba_height(h.pos.x, h.pos.y).max(0.0);
            let Some(p) = project(camera, Vec3::new(h.pos.x, gy + 1.55, h.pos.y)) else {
                continue;
            };
            let proximity = (1.0 - dist / 46.0).clamp(0.18, 1.0);
            let a = (0.28 + 0.42 * proximity) * pulse;
            let sz = 0.0085 + 0.004 * proximity;
            let box_rect = [p.x - sz / aspect, p.y - sz, sz * 2.0 / aspect, sz * 2.0];
            r.submit_hud_round(box_rect, sz, ui::fade(ui::AMBER, a * 0.25), ui::fade(ui::AMBER, a * 0.12));
            r.submit_hud_ring(box_rect, sz, ui::fade(ui::AMBER, a * 0.85));
            let core = 0.0028;
            r.submit_hud_round(
                [p.x - core / aspect, p.y - core, core * 2.0 / aspect, core * 2.0],
                core,
                ui::fade(ui::AMBER, a),
                ui::fade(ui::AMBER, a),
            );
            if dist < 24.0 {
                let mut sc = StackText::<24>::new();
                let _ = write!(sc, "{} {dist:.0}M", h.role.label());
                ui::center(r, sc.as_str(), p.x, p.y - sz - 0.014, 0.0105, ui::fade(ui::AMBER, a * 0.82));
            }
        }
    }

    // 3. Contextual floating action prompt in 3rd-person mode
    if g.rts {
        return;
    }

    // 3a. Possessing an infected human host
    if let Some(h_idx) = g.possessed {
        if let Some(host) = g.humans.get(h_idx) {
            let gy = amoeba_height(host.pos.x, host.pos.y).max(0.0);
            if let HumanState::Infected { covert: true, mutated: false, .. } = host.state {
                if let Some(p) = project(camera, Vec3::new(host.pos.x, gy + 2.35, host.pos.y)) {
                    floating_pill(r, p, "[F] MUTATE", 0.014, ui::AMBER, 0.96);
                }
            }
            // Nearest strikeable alive human
            let strike_target = g
                .humans
                .iter()
                .enumerate()
                .filter(|&(i, h)| i != h_idx && h.state == HumanState::Alive && h.pos.distance(host.pos) < 4.0)
                .min_by(|a, b| a.1.pos.distance(host.pos).total_cmp(&b.1.pos.distance(host.pos)));
            if let Some((_, target)) = strike_target {
                let ty = amoeba_height(target.pos.x, target.pos.y).max(0.0);
                if let Some(p) = project(camera, Vec3::new(target.pos.x, ty + 2.25, target.pos.y)) {
                    floating_pill(r, p, "[E] STRIKE / INFECT", 0.013, ui::RED, 0.95);
                }
            }
        }
        return;
    }

    // 3b. Alpha Amoeba dragging a captive (remind player if far from tunnels)
    if let Some(h_idx) = g.dragging {
        if let Some(h) = g.humans.get(h_idx) {
            let near_tunnel = g.tunnels.iter().any(|t| t.pos.distance(g.pos) < 4.8);
            if !near_tunnel {
                let gy = amoeba_height(h.pos.x, h.pos.y).max(0.0);
                if let Some(p) = project(camera, Vec3::new(h.pos.x, gy + 1.9, h.pos.y)) {
                    floating_pill(r, p, "DRAG TO TUNNEL MOUTH", 0.0125, ui::AMBER, 0.92);
                }
            }
        }
        return;
    }

    // 3c. Closest interactive target: wildlife vs alive human vs infected host
    let best_wildlife = g
        .wildlife
        .iter()
        .filter(|w| w.alive && w.pos.distance(g.pos) < 5.2)
        .min_by(|a, b| a.pos.distance(g.pos).total_cmp(&b.pos.distance(g.pos)))
        .map(|w| (w, w.pos.distance(g.pos)));

    let best_alive_human = g
        .humans
        .iter()
        .filter(|h| h.state == HumanState::Alive && h.pos.distance(g.pos) < 5.6)
        .min_by(|a, b| a.pos.distance(g.pos).total_cmp(&b.pos.distance(g.pos)))
        .map(|h| (h, h.pos.distance(g.pos)));

    let best_infected = g
        .humans
        .iter()
        .filter(|h| matches!(h.state, HumanState::Infected { .. }) && h.pos.distance(g.pos) < 8.0)
        .min_by(|a, b| a.pos.distance(g.pos).total_cmp(&b.pos.distance(g.pos)))
        .map(|h| (h, h.pos.distance(g.pos)));

    let pick_wildlife = match (best_wildlife, best_alive_human) {
        (Some((_, dw)), Some((_, dh))) => dw <= dh,
        (Some(_), None) => true,
        _ => false,
    };

    if pick_wildlife {
        if let Some((w, _)) = best_wildlife {
            let gy = amoeba_height(w.pos.x, w.pos.y).max(-0.2);
            if let Some(p) = project(camera, Vec3::new(w.pos.x, gy + 1.15, w.pos.y)) {
                let mut lbl = StackText::<32>::new();
                let _ = write!(lbl, "[E] DEVOUR {}", w.kind.label());
                floating_pill(r, p, lbl.as_str(), 0.0135, BIO_GREEN, 0.96);
            }
        }
    } else if let Some((h, dist)) = best_alive_human {
        let gy = amoeba_height(h.pos.x, h.pos.y).max(0.0);
        if let Some(p) = project(camera, Vec3::new(h.pos.x, gy + 2.35, h.pos.y)) {
            let primary = if g.nest_built && has_free_wall_slot(g) {
                "[E] ABDUCT (DRAG TO TUNNEL)"
            } else {
                "[E] DEVOUR HUMAN"
            };
            floating_pill(r, p, primary, 0.0135, ui::AMBER, 0.96);
            if dist < 4.8 {
                floating_pill(r, Vec2::new(p.x, p.y + 0.028), "[F] POSSESS HOST", 0.0125, ui::CYAN, 0.94);
            }
        }
    } else if let Some((h, _)) = best_infected {
        let gy = amoeba_height(h.pos.x, h.pos.y).max(0.0);
        if let Some(p) = project(camera, Vec3::new(h.pos.x, gy + 2.25, h.pos.y)) {
            floating_pill(r, p, "[F] POSSESS HOST", 0.0135, ui::CYAN, 0.95);
        }
    }
}

fn render_nest_markers(g: &AmoebaGame, r: &mut Renderer, camera: &TacticalCamera) {
    // 1. Floating status tags over each wall-glued victim
    let mut near_any_victim = false;
    for h in &g.humans {
        let HumanState::Cocooned { slot, mode, timer } = h.state else {
            continue;
        };
        let (slot_pos, _) = cocoon_slot(slot);
        let dist = Vec2::new(slot_pos.x, slot_pos.z).distance(g.nest_pos);
        let close = !g.rts && dist < 3.8;
        if close {
            near_any_victim = true;
        }
        let Some(p) = project(camera, slot_pos + Vec3::Y * 1.25) else {
            continue;
        };
        let mut lbl = StackText::<48>::new();
        let (accent, progress) = match mode {
            WallMode::Drain => {
                let _ = write!(lbl, "{} — DRAIN", h.role.label());
                (BIO_GREEN, None)
            }
            WallMode::Incubate => {
                let frac = (timer / INCUBATE_SECS).clamp(0.0, 1.0);
                let pct = (frac * 100.0) as u32;
                let _ = write!(lbl, "{} — INCUBATE {pct}%", h.role.label());
                (ui::AMBER, Some(frac))
            }
            WallMode::Infiltrate => {
                let frac = (timer / INFILTRATE_SECS).clamp(0.0, 1.0);
                let _ = write!(lbl, "{} — INFILTRATE", h.role.label());
                (ui::CYAN, Some(frac))
            }
        };
        floating_pill(r, p, lbl.as_str(), 0.013, accent, 0.95);
        if let Some(frac) = progress {
            ui::bar(r, [p.x - 0.048, p.y + 0.016, 0.096, 0.0065], frac, accent);
        }
        if close {
            let prompt_y = if progress.is_some() { p.y + 0.036 } else { p.y + 0.027 };
            floating_pill(r, Vec2::new(p.x, prompt_y), "[E] CHANGE FATE", 0.0125, ui::INK, 0.98);
        }
    }

    // 2. Floating CHIMERA HEART health label
    if let Some(p) = project(camera, NEST_POS + Vec3::Y * 3.15) {
        let frac = (g.heart_hp / g.heart_max_hp.max(1.0)).clamp(0.0, 1.0);
        let col = if frac < 0.35 { ui::RED } else { ui::hex(0xFF5D7A, 1.0) };
        let mut lbl = StackText::<40>::new();
        let _ = write!(lbl, "CHIMERA HEART  {:.0}/{:.0}", g.heart_hp, g.heart_max_hp);
        floating_pill(r, p, lbl.as_str(), 0.0135, col, 0.96);
        ui::bar(r, [p.x - 0.058, p.y + 0.017, 0.116, 0.0075], frac, col);
    }

    // 3. Floating [E] EXIT TO SURFACE tag
    if let Some(p) = project(camera, NEST_POS + Vec3::new(0.0, 1.15, 5.4)) {
        let alpha = if near_any_victim { 0.65 } else { 0.96 };
        let tag = if g.rts { "[TAB] EXIT TO SURFACE" } else { "[E] EXIT TO SURFACE" };
        floating_pill(r, p, tag, 0.013, ui::CYAN, alpha);
    }
}

fn render_status_plate(g: &AmoebaGame, r: &mut Renderer) {
    let rect = [0.018, 0.020, 0.312, 0.214];
    ui::plate(r, rect, 0.94);

    // Header: Stage + current control mode
    let mut stage_lbl = StackText::<24>::new();
    let _ = write!(stage_lbl, "STAGE {}", g.stage);
    ui::text(r, stage_lbl.as_str(), 0.030, 0.031, 0.016, ui::CYAN);

    let (mode_lbl, mode_col) = if g.rts {
        ("RTS SWARM", LIME)
    } else if let Some(h_idx) = g.possessed {
        match g.humans.get(h_idx).map(|h| h.state) {
            Some(HumanState::Infected { mutated: true, .. }) => ("MUTATED HOST", ui::RED),
            _ => ("COVERT HOST", ui::AMBER),
        }
    } else if g.layer == Layer::Nest {
        ("UNDERGROUND NEST", ui::hex(0xFF6B88, 1.0))
    } else {
        ("ALPHA ORGANISM", BIO_GREEN)
    };
    ui::right(r, mode_lbl, 0.318, 0.032, 0.0145, mode_col);
    ui::line(r, 0.030, 0.053, 0.288);

    // Biomass bar
    let mut bio_txt = StackText::<32>::new();
    let _ = write!(bio_txt, "BIOMASS  {:.0}", g.biomass);
    ui::text(r, bio_txt.as_str(), 0.030, 0.062, 0.0155, BIO_GREEN);
    ui::bar(r, [0.162, 0.066, 0.156, 0.011], (g.biomass / 100.0).clamp(0.0, 1.0), BIO_GREEN);

    // Health bar
    let hp_frac = (g.hp / g.max_hp.max(1.0)).clamp(0.0, 1.0);
    let hp_col = if hp_frac < 0.35 { ui::RED } else { ui::hex(0xF55264, 1.0) };
    let mut hp_txt = StackText::<32>::new();
    let _ = write!(hp_txt, "HP  {:.0}/{:.0}", g.hp, g.max_hp);
    ui::text(r, hp_txt.as_str(), 0.030, 0.088, 0.014, ui::INK);
    ui::bar(r, [0.162, 0.091, 0.156, 0.010], hp_frac, hp_col);

    // 6 DNA chips + Fireproof Mucus badge
    let chips: [(&str, bool, Color); 6] = [
        ("AQ", g.dna.aquatic, ui::CYAN),
        ("FR", g.dna.frog, ui::GREEN),
        ("IN", g.dna.insect, ui::AMBER),
        ("FL", g.dna.flora, LIME),
        ("BE", g.dna.beast, ui::hex(0xF29B4B, 1.0)),
        ("HU", g.dna.human, ui::hex(0xFF5D7A, 1.0)),
    ];
    let chip_y = 0.114;
    let chip_h = 0.025;
    let chip_w = 0.030;
    let gap = 0.0045;
    for (k, &(code, unlocked, col)) in chips.iter().enumerate() {
        let cx = 0.030 + k as f32 * (chip_w + gap);
        let box_r = [cx, chip_y, chip_w, chip_h];
        if unlocked {
            r.submit_hud_round(box_r, 0.0045, ui::fade(col, 0.28), ui::fade(col, 0.14));
            r.submit_hud_ring(box_r, 0.0045, ui::fade(col, 0.85));
            ui::center(r, code, cx + chip_w * 0.5, chip_y + 0.006, 0.0125, col);
        } else {
            r.submit_hud_round(box_r, 0.0045, ui::hex(0x10171E, 0.72), ui::hex(0x0B1015, 0.72));
            r.submit_hud_ring(box_r, 0.0045, ui::hex(0x3D4B57, 0.45));
            ui::center(r, code, cx + chip_w * 0.5, chip_y + 0.006, 0.0125, ui::FAINT);
        }
    }

    // Fireproof Mucus badge right of the 6 DNA chips
    let fp_x = 0.030 + 6.0 * (chip_w + gap) + 0.003;
    let fp_w = 0.318 - fp_x;
    let fp_rect = [fp_x, chip_y, fp_w, chip_h];
    if g.dna.fireproof {
        r.submit_hud_round(fp_rect, 0.0045, ui::fade(ui::CYAN, 0.30), ui::fade(BIO_GREEN, 0.16));
        r.submit_hud_ring(fp_rect, 0.0045, ui::fade(ui::CYAN, 0.90));
        ui::center(r, "FIREPROOF", fp_x + fp_w * 0.5, chip_y + 0.0065, 0.0115, ui::CYAN);
    } else {
        r.submit_hud_round(fp_rect, 0.0045, ui::hex(0x10171E, 0.55), ui::hex(0x0B1015, 0.55));
        r.submit_hud_ring(fp_rect, 0.0045, ui::hex(0x3D4B57, 0.35));
        ui::center(r, "NO MUCUS", fp_x + fp_w * 0.5, chip_y + 0.0065, 0.0105, ui::FAINT);
    }

    // Swarm & wall-cocoon telemetry
    let mut swarm_txt = StackText::<72>::new();
    let _ = write!(
        swarm_txt,
        "UNITS: {}   INFECTED: {}   WALL: {}/{}",
        g.alive_units(),
        g.infected_humans(),
        g.wall_victims(),
        MAX_WALL_SLOTS,
    );
    ui::text(r, swarm_txt.as_str(), 0.030, 0.151, 0.013, ui::DIM);

    // Underground nest / heart summary
    let mut nest_txt = StackText::<72>::new();
    if g.nest_built {
        let _ = write!(
            nest_txt,
            "HEART: {:.0}/{:.0}   TUNNELS: {}/5   [TAB] NEST",
            g.heart_hp,
            g.heart_max_hp,
            g.tunnels.len()
        );
        ui::text(r, nest_txt.as_str(), 0.030, 0.177, 0.0128, ui::CYAN);
        let hfrac = (g.heart_hp / g.heart_max_hp.max(1.0)).clamp(0.0, 1.0);
        ui::bar(r, [0.030, 0.200, 0.288, 0.007], hfrac, if hfrac < 0.35 { ui::RED } else { ui::hex(0xFF5D7A, 1.0) });
    } else {
        let _ = write!(nest_txt, "NO NEST — PRESS [N] AT SHORE ({:.0} BIO)", COST_NEST);
        ui::text(r, nest_txt.as_str(), 0.030, 0.180, 0.013, ui::AMBER);
    }
}

fn render_alert_plate(g: &AmoebaGame, r: &mut Renderer) {
    ui::plate(r, [0.695, 0.020, 0.285, 0.122], 0.94);

    let (tier, col) = if g.alert >= 80.0 {
        ("MILITARY QUARANTINE", ui::RED)
    } else if g.alert >= 55.0 {
        ("OUTBREAK CONFIRMED", ui::AMBER)
    } else if g.alert >= 25.0 {
        ("MISSING PERSONS", ui::AMBER)
    } else {
        ("VALLEY CALM", ui::CYAN)
    };

    let mut head = StackText::<64>::new();
    let _ = write!(head, "ALERT {:.0}%", g.alert);
    ui::text(r, head.as_str(), 0.708, 0.031, 0.0155, col);
    ui::right(r, tier, 0.968, 0.032, 0.0135, col);

    // Escalation bar with 25% / 55% / 80% threshold ticks
    let bar_rect = [0.708, 0.060, 0.260, 0.012];
    ui::bar(r, bar_rect, (g.alert / 100.0).clamp(0.0, 1.0), col);
    for mark in [0.25f32, 0.55, 0.80] {
        r.submit_hud_rect(bar_rect[0] + bar_rect[2] * mark, bar_rect[1] - 0.002, 0.0014, bar_rect[3] + 0.004, ui::fade(ui::INK, 0.45));
    }

    let mut rem = StackText::<64>::new();
    let _ = write!(rem, "HUMANS UNINFECTED: {} / {}", g.alive_humans(), g.humans.len());
    ui::text(r, rem.as_str(), 0.708, 0.084, 0.0135, ui::DIM);

    let (status_lbl, status_col) = if g.military_arrived {
        ("MILITARY CONVOY & FLAMERS IN VALLEY", ui::RED)
    } else if g.alert >= 55.0 {
        ("TOWN SIRENS — ARMED POLICE MOBILIZED", ui::AMBER)
    } else if g.police_dispatched {
        ("POLICE PATROL INVESTIGATING BARN", ui::AMBER)
    } else {
        ("UNDETECTED — STAY IN LAKE OR AMBUSH", BIO_GREEN)
    };
    ui::text_in(r, status_lbl, 0.708, 0.110, 0.260, 0.012, status_col);

    // Compact RTS order mode chip underneath when RTS command view is active
    if g.rts {
        let chip = [0.745, 0.150, 0.235, 0.030];
        let (lbl, accent) = if g.capture_order {
            ("[G] ORDER: CAPTURE ALIVE", ui::AMBER)
        } else {
            ("[G] ORDER: ATTACK & INFECT", LIME)
        };
        ui::plate(r, chip, 0.90);
        ui::center(r, lbl, chip[0] + chip[2] * 0.5, chip[1] + 0.0085, 0.0125, accent);
    }
}

fn render_minimap(g: &AmoebaGame, r: &mut Renderer) {
    let outer = [0.815, 0.720, 0.165, 0.210];
    ui::plate(r, outer, 0.94);

    // Header inside minimap plate
    let title = if g.layer == Layer::Nest { "VALLEY MAP (IN NEST)" } else { "VALLEY TACTICAL" };
    ui::text(r, title, outer[0] + 0.008, outer[1] + 0.007, 0.0105, ui::CYAN);
    ui::right(r, "N", outer[0] + outer[2] - 0.008, outer[1] + 0.007, 0.0105, ui::AMBER);

    // Inner map canvas covering -90..+90 m on X and Z (North = +Z = top, East = +X = right)
    let mx = outer[0] + 0.007;
    let my = outer[1] + 0.024;
    let mw = outer[2] - 0.014;
    let mh = outer[3] - 0.031;
    let canvas = [mx, my, mw, mh];
    r.submit_hud_round(canvas, 0.005, ui::hex(0x070D12, 0.95), ui::hex(0x0A131A, 0.96));
    r.submit_hud_ring(canvas, 0.005, ui::hex(0x3B4E5E, 0.55));

    let map_pt = |world: Vec2| -> Vec2 {
        let u = ((world.x + ARENA) / (ARENA * 2.0)).clamp(0.02, 0.98);
        let v = ((ARENA - world.y) / (ARENA * 2.0)).clamp(0.02, 0.98);
        Vec2::new(mx + u * mw, my + v * mh)
    };

    // Subtle tactical grid crosshairs
    let grid_col = ui::hex(0x2D3E4D, 0.28);
    r.submit_hud_rect(mx + mw * 0.5, my + 0.003, 0.001, mh - 0.006, grid_col);
    r.submit_hud_rect(mx + 0.003, my + mh * 0.5, mw - 0.006, 0.001, grid_col);

    // 1. Town street cross (MAIN_X vertical, CROSS_Z horizontal)
    let main_x = map_pt(Vec2::new(MAIN_X, 0.0)).x;
    let cross_y = map_pt(Vec2::new(0.0, CROSS_Z)).y;
    let cross_x0 = map_pt(Vec2::new(-28.0, CROSS_Z)).x;
    let cross_x1 = map_pt(Vec2::new(72.0, CROSS_Z)).x;
    r.submit_hud_rect(main_x - 0.0035, my + 0.003, 0.007, mh - 0.006, ROAD_SLATE);
    r.submit_hud_rect(cross_x0, cross_y - 0.0035, (cross_x1 - cross_x0).max(0.004), 0.007, ROAD_SLATE);

    // 2. Blue lake circle (LAKE)
    let lake_c = map_pt(LAKE);
    let lake_rw = (LAKE_RADIUS / (ARENA * 2.0)) * mw;
    let lake_rh = (LAKE_RADIUS / (ARENA * 2.0)) * mh;
    let lake_rect = [lake_c.x - lake_rw, lake_c.y - lake_rh, lake_rw * 2.0, lake_rh * 2.0];
    r.submit_hud_round(lake_rect, lake_rh, WATER_BLUE, ui::hex(0x0D3652, 0.92));
    r.submit_hud_ring(lake_rect, lake_rh, ui::fade(ui::CYAN, 0.45));
    ui::center(r, "LAKE", lake_c.x, lake_c.y - 0.0045, 0.0085, ui::fade(ui::CYAN, 0.80));

    // 3. Brown barn square (BARN)
    let aspect = r.hud_aspect();
    let barn_c = map_pt(BARN);
    let barn_hy = 0.0072;
    let barn_hx = barn_hy / aspect;
    let barn_rect = [barn_c.x - barn_hx, barn_c.y - barn_hy, barn_hx * 2.0, barn_hy * 2.0];
    r.submit_hud_round(barn_rect, 0.002, BARN_BROWN, ui::hex(0x6E381E, 0.96));
    r.submit_hud_ring(barn_rect, 0.002, ui::fade(ui::AMBER, 0.55));
    ui::center(r, "BARN", barn_c.x, barn_c.y + barn_hy + 0.003, 0.008, ui::fade(ui::AMBER, 0.80));

    let dot = |r: &mut Renderer, p: Vec2, rad_y: f32, col: Color| {
        let rx = rad_y / aspect;
        r.submit_hud_round([p.x - rx, p.y - rad_y, rx * 2.0, rad_y * 2.0], rad_y, col, col);
    };

    // 4. Creep patches (subtle crimson underlay)
    for c in &g.creep {
        let cp = map_pt(c.pos);
        let cr = ((c.radius / (ARENA * 2.0)) * mh).max(0.004);
        dot(r, cp, cr, ui::hex(0x7A1B32, 0.38));
    }

    // 5. Green wildlife blips (when nearby, or always in lake during stage 1)
    let actor = surface_actor_pos(g);
    for w in &g.wildlife {
        if !w.alive {
            continue;
        }
        if g.stage > 1 && w.pos.distance(actor) > 36.0 {
            continue;
        }
        dot(r, map_pt(w.pos), 0.0024, ui::fade(ui::GREEN, 0.78));
    }

    // 6. Pulsing cyan tunnel dots
    let pulse = 0.5 + 0.5 * (g.elapsed * 4.5).sin();
    for t in &g.tunnels {
        let tp = map_pt(t.pos);
        let halo_r = 0.0042 + 0.0024 * pulse;
        let rx = halo_r / aspect;
        r.submit_hud_ring([tp.x - rx, tp.y - halo_r, rx * 2.0, halo_r * 2.0], halo_r, ui::fade(ui::CYAN, 0.55 + 0.4 * pulse));
        dot(r, tp, 0.0034, ui::CYAN);
    }

    // 7. Human dots: white civilians/farmers, blue police, red military, lime infected
    for h in &g.humans {
        match h.state {
            HumanState::Alive | HumanState::Grabbed(_) => {
                let (col, sz) = match h.role {
                    HumanRole::Farmer | HumanRole::Civilian => (ui::fade(ui::INK, 0.90), 0.0026),
                    HumanRole::Police => (POLICE_BLUE, 0.0030),
                    HumanRole::Soldier => (ui::RED, 0.0032),
                    HumanRole::Flamer => (ui::RED, 0.0038),
                };
                dot(r, map_pt(h.pos), sz, col);
            }
            HumanState::Infected { .. } => {
                dot(r, map_pt(h.pos), 0.0031, BIO_GREEN);
            }
            HumanState::Cocooned { .. } | HumanState::Dead => {}
        }
    }

    // 8. Bright lime / purple chimera unit dots
    for u in &g.units {
        if !u.alive {
            continue;
        }
        let col = match u.kind {
            UnitKind::Leaper | UnitKind::Spitter => LIME,
            UnitKind::Abductor | UnitKind::Brute => PURPLE,
        };
        dot(r, map_pt(u.pos), 0.0034, col);
    }

    // 9. Player's cyan marker (pulsing halo + crisp bright core)
    let pp = map_pt(actor);
    let pr = 0.0052 + 0.0020 * pulse;
    let prx = pr / aspect;
    r.submit_hud_round([pp.x - prx, pp.y - pr, prx * 2.0, pr * 2.0], pr, ui::fade(ui::CYAN, 0.30), ui::fade(ui::CYAN, 0.14));
    r.submit_hud_ring([pp.x - prx, pp.y - pr, prx * 2.0, pr * 2.0], pr, ui::CYAN);
    dot(r, pp, 0.0035, ui::INK);
}

fn render_drag_box(r: &mut Renderer, start: Vec2, mouse_pos: Vec2, screen_w: f32, screen_h: f32) {
    let inv = Vec2::new(1.0 / screen_w.max(1.0), 1.0 / screen_h.max(1.0));
    let a = start * inv;
    let b = mouse_pos * inv;
    let lo = a.min(b);
    let hi = a.max(b);
    let size = hi - lo;
    if size.x < 0.004 && size.y < 0.004 {
        return;
    }

    let aspect = r.hud_aspect();
    let ty = 0.0022;
    let tx = ty / aspect;
    r.submit_hud_rect(lo.x, lo.y, size.x, size.y, ui::fade(ui::GREEN, 0.15));
    let edge = ui::fade(ui::GREEN, 0.92);
    r.submit_hud_rect(lo.x, lo.y, size.x, ty, edge);
    r.submit_hud_rect(lo.x, hi.y - ty, size.x, ty, edge);
    r.submit_hud_rect(lo.x, lo.y, tx, size.y, edge);
    r.submit_hud_rect(hi.x - tx, lo.y, tx, size.y, edge);
}

fn render_evolution_menu(g: &AmoebaGame, r: &mut Renderer) {
    let rect = [0.265, 0.205, 0.470, 0.515];
    ui::panel(r, rect);

    ui::text(r, "NEST & EVOLUTION", rect[0] + 0.020, rect[1] + 0.022, 0.019, ui::CYAN);
    let mut bio = StackText::<40>::new();
    let _ = write!(bio, "BIOMASS: {:.0}   [B] CLOSE", g.biomass);
    ui::right(r, bio.as_str(), rect[0] + rect[2] - 0.020, rect[1] + 0.025, 0.0135, BIO_GREEN);
    ui::section(r, "STRAINS & MUTATIONS (PRESS 1-7)", rect[0] + 0.020, rect[1] + 0.056, rect[2] - 0.040);

    let pop_cap = 10 + if g.dna.human { 10 } else { 0 } + g.wall_victims() * 2;
    let cap_full = g.alive_units() >= pop_cap;
    let victims = g.wall_victims();

    // Row descriptors: (key, label, ready, already_done, cost_or_note)
    let mut status_bufs: [StackText<28>; 7] = [
        StackText::new(),
        StackText::new(),
        StackText::new(),
        StackText::new(),
        StackText::new(),
        StackText::new(),
        StackText::new(),
    ];

    // Row 1: Nest / Tunnel
    let (r1_name, r1_ready, r1_done) = if !g.nest_built {
        let ok = g.biomass >= COST_NEST;
        let _ = write!(status_bufs[0], "{COST_NEST:.0} BIO");
        ("DIG UNDERGROUND NEST", ok, false)
    } else if g.tunnels.len() >= 5 {
        let _ = write!(status_bufs[0], "MAX 5/5");
        ("DIG NEW TUNNEL MOUTH", false, true)
    } else {
        let ok = g.biomass >= COST_TUNNEL;
        let _ = write!(status_bufs[0], "{COST_TUNNEL:.0} BIO ({}/5)", g.tunnels.len());
        ("DIG NEW TUNNEL MOUTH", ok, false)
    };

    // Helper closure for unit rows 2..5
    let unit_row = |buf: &mut StackText<28>, cost: f32, dna_ok: bool, dna_need: &str| -> bool {
        if !g.nest_built {
            let _ = write!(buf, "NEED NEST");
            false
        } else if !dna_ok {
            let _ = write!(buf, "NEED {dna_need}");
            false
        } else if cap_full {
            let _ = write!(buf, "CAP {}/{pop_cap}", g.alive_units());
            false
        } else {
            let _ = write!(buf, "{cost:.0} BIO");
            g.biomass >= cost
        }
    };

    let r2_ready = unit_row(&mut status_bufs[1], COST_LEAPER, g.dna.frog || g.dna.aquatic, "AQ/FR DNA");
    let r3_ready = unit_row(&mut status_bufs[2], COST_ABDUCTOR, g.dna.insect || g.dna.beast || g.dna.human, "IN/BE DNA");
    let r4_ready = unit_row(&mut status_bufs[3], COST_SPITTER, g.dna.flora, "FLORA DNA");
    let r5_ready = unit_row(&mut status_bufs[4], COST_BRUTE, g.dna.beast, "BEAST DNA");

    // Row 6: Cycle wall prisoners
    let r6_ready = victims > 0;
    if victims > 0 {
        let _ = write!(status_bufs[5], "{victims} ON WALL");
    } else {
        let _ = write!(status_bufs[5], "NO CAPTIVES");
    }

    // Row 7: Fireproof mucus
    let (r7_ready, r7_done) = if g.dna.fireproof {
        let _ = write!(status_bufs[6], "EVOLVED");
        (false, true)
    } else if !g.dna.aquatic {
        let _ = write!(status_bufs[6], "NEED AQ DNA");
        (false, false)
    } else {
        let _ = write!(status_bufs[6], "{COST_FIREPROOF:.0} BIO");
        (g.biomass >= COST_FIREPROOF, false)
    };

    let rows: [(&str, &str, bool, bool); 7] = [
        ("1", r1_name, r1_ready, r1_done),
        ("2", "INCUBATE AMPHIBIOUS LEAPER", r2_ready, false),
        ("3", "INCUBATE ABDUCTOR STALKER", r3_ready, false),
        ("4", "INCUBATE SPORE SPITTER", r4_ready, false),
        ("5", "INCUBATE CHIMERA BRUTE", r5_ready, false),
        ("6", "CYCLE WALL PRISONERS (DRAIN / INCUBATE / INFILTRATE)", r6_ready, false),
        ("7", "EVOLVE FIREPROOF MUCUS (-60% FLAME DMG)", r7_ready, r7_done),
    ];

    let rx = rect[0] + 0.020;
    let rw = rect[2] - 0.040;
    let rh = 0.049;
    let step = 0.056;
    let y0 = rect[1] + 0.084;

    for (k, &(key, title, ready, done)) in rows.iter().enumerate() {
        let ry = y0 + k as f32 * step;
        let row_rect = [rx, ry, rw, rh];
        let (title_col, status_col, badge_col) = if ready {
            let tc = ui::row(r, row_rect, Tone::Active, false);
            (tc, ui::GREEN, ui::GREEN)
        } else if done {
            r.submit_hud_round(row_rect, ui::R_SMALL, ui::hex(0x162630, 0.82), ui::hex(0x101C24, 0.82));
            r.submit_hud_ring(row_rect, ui::R_SMALL, ui::fade(ui::CYAN, 0.55));
            (ui::CYAN, ui::CYAN, ui::CYAN)
        } else {
            r.submit_hud_round(row_rect, ui::R_SMALL, ui::hex(0x141B22, 0.78), ui::hex(0x0E141A, 0.78));
            r.submit_hud_ring(row_rect, ui::R_SMALL, ui::hex(0x374450, 0.45));
            (ui::FAINT, ui::fade(ui::AMBER, 0.65), ui::FAINT)
        };

        // Number keycap badge
        let cap = [rx + 0.010, ry + 0.011, 0.022, 0.027];
        r.submit_hud_round(cap, 0.004, ui::hex(0x222E38, 0.95), ui::hex(0x161F27, 0.95));
        r.submit_hud_ring(cap, 0.004, ui::fade(badge_col, 0.72));
        ui::center(r, key, cap[0] + cap[2] * 0.5, ry + 0.0175, 0.014, badge_col);

        // Action label + right-aligned live status
        let status_str = status_bufs[k].as_str();
        let status_w = ui::width(r, status_str, 0.013) + 0.018;
        ui::text_in(r, title, rx + 0.042, ry + 0.0175, (rw - 0.052 - status_w).max(0.05), 0.0138, title_col);
        ui::right(r, status_str, rx + rw - 0.012, ry + 0.018, 0.013, status_col);
    }

    // Footer swarm cap hint
    let mut foot = StackText::<64>::new();
    let _ = write!(foot, "SWARM CAP: {}/{pop_cap}   DNA UNLOCKED: {}/6", g.alive_units(), g.dna.count());
    ui::center(r, foot.as_str(), rect[0] + rect[2] * 0.5, rect[1] + rect[3] - 0.026, 0.012, ui::DIM);
}

fn render_outcome_banner(g: &AmoebaGame, r: &mut Renderer) {
    let (title, sub, col) = match g.outcome {
        Outcome::Victory => (
            "CHIMERA OUTBREAK — VALLEY CONSUMED",
            "THE HIVE HAS OVERRUN THE LAKE VALLEY",
            BIO_GREEN,
        ),
        Outcome::Defeat => (
            "ORGANISM ERADICATED — DEFEAT",
            "HUMAN FORCES PURGED THE BIOLOGICAL THREAT",
            ui::RED,
        ),
        Outcome::Playing => return,
    };

    ui::alert(r, title, sub, col);

    let mut summary = StackText::<96>::new();
    let _ = write!(
        summary,
        "TOTAL BIOMASS: {:.0}   |   DNA: {}/6   |   INFECTED: {}   |   PRESS ESC FOR MENU",
        g.total_biomass,
        g.dna.count(),
        g.infected_humans()
    );
    ui::notice(r, summary.as_str(), 0.320, 0.0155, ui::INK);
}

fn render_controls_strip(g: &AmoebaGame, r: &mut Renderer) {
    let hints: &[(&str, &str)] = if g.rts {
        &[
            ("V", "3RD PERSON"),
            ("TAB", "SURFACE/NEST"),
            ("B", "EVOLVE"),
            ("G", "CAPTURE MODE"),
            ("F1", "SELECT ALL"),
            ("LMB", "BOX SELECT"),
            ("RMB", "ORDER"),
        ]
    } else if g.layer == Layer::Nest {
        &[
            ("WASD", "MOVE"),
            ("E", "FATE/EXIT"),
            ("TAB", "SURFACE"),
            ("B", "EVOLVE/SPAWN"),
            ("V", "RTS VIEW"),
        ]
    } else if g.possessed.is_some() {
        &[
            ("WASD", "MOVE"),
            ("E", "STRIKE"),
            ("F", "MUTATE"),
            ("R", "RETURN TO AMOEBA"),
            ("B", "EVOLVE"),
            ("V", "RTS VIEW"),
        ]
    } else {
        &[
            ("WASD", "MOVE"),
            ("SPACE", "LEAP"),
            ("E", "EAT/ABDUCT"),
            ("F", "POSSESS"),
            ("N", "DIG NEST"),
            ("TAB", "NEST"),
            ("V", "RTS"),
            ("B", "EVOLVE"),
        ]
    };

    let h = 0.0128;
    let x = 0.018;
    let y = 0.956;
    let long: f32 = hints
        .iter()
        .map(|&(k, s)| ui::width(r, k, h) + ui::width(r, s, h) + 0.033)
        .sum::<f32>()
        - 0.016;
    ui::plate(r, [x - 0.008, y - h * 0.78, long + 0.016, h * 2.56], 0.84);
    ui::keys(r, hints, x, y, h);
}
