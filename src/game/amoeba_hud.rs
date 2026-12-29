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
    Act, AmoebaGame, Body, HumanRole, HumanState, Layer, Outcome, Phase, UnitKind, WallMode, ABILITY_REST, COST_ABDUCTOR, COST_BRUTE, COST_CHITIN,
    COST_FIREPROOF, COST_HEART, COST_LEAPER, COST_NEST, COST_SPITTER, COST_TUNNEL, INCUBATE, INFILTRATE, MAX_TUNNELS, MAX_WALL_SLOTS, RESCUE, TUNNEL_HP, WAVES,
};
use crate::game::models::amoeba::{cocoon_slot, height as amoeba_height, lake_dist, BARN, LAKE, LAKE_RADIUS, NEST_POS, ROADS};
use crate::game::ui::{self, Tone};
use crate::game::world::amoeba::ARENA;

/// Intro cinematic timestamps matching `amoeba.rs`.
const SPACE_END: f32 = 4.2;
const FALL_END: f32 = 7.8;
const INTRO_END: f32 = 10.6;

const BIO_GREEN: Color = ui::hex(0x4AF29B, 1.0);
const LIME: Color = ui::hex(0x88FF4D, 1.0);
const PURPLE: Color = ui::hex(0xD25EFF, 1.0);
const POLICE_BLUE: Color = ui::hex(0x4EA8FF, 1.0);
const WATER_BLUE: Color = ui::hex(0x165678, 0.85);
const BARN_BROWN: Color = ui::hex(0x9E5834, 0.95);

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
    render_objectives(g, renderer);
    render_group(g, renderer);

    // Center-top ephemeral notice banner (fitted cleanly between top-left & top-right plates)
    if g.notice_timer > 0.0 && !g.notice.as_str().is_empty() {
        let alpha = (g.notice_timer / 0.6).clamp(0.0, 1.0);
        let msg = g.notice.as_str();
        let h = 0.0145;
        let max_w = 0.344;
        let plate_w = (ui::width(renderer, msg, h) + 0.024).min(max_w);
        let cx = 0.512;
        let y = 0.022;
        plate(renderer, [cx - plate_w * 0.5, y, plate_w, h * 2.1], alpha * 0.92);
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

/// Panel of this map: almost solid, so that it can be read over a white wall.
fn plate(r: &mut Renderer, rect: [f32; 4], a: f32) {
    r.submit_hud_round(rect, ui::R_SMALL, ui::hex(0x0A1016, 0.94 * a), ui::hex(0x060A0E, 0.96 * a));
    r.submit_hud_ring(rect, ui::R_SMALL, ui::hex(0x3B4E5E, 0.75 * a));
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
        ui::hex(0x0B1218, 0.94 * alpha),
        ui::hex(0x060A0F, 0.96 * alpha),
    );
    r.submit_hud_ring(rect, ui::R_SMALL * 0.85, ui::fade(accent, 0.78 * alpha));
    ui::center(r, label, center.x, center.y - h * 0.5, h, ui::fade(accent, alpha));
}

fn surface_actor_pos(g: &AmoebaGame) -> Vec2 {
    g.body_feet(g.body()).map_or(g.pos, |p| Vec2::new(p.x, p.z))
}

/// Mark over the head of somebody: how much they have noticed.
fn render_awareness(g: &AmoebaGame, r: &mut Renderer, camera: &TacticalCamera, actor: Vec2) {
    let aspect = r.hud_aspect();
    for h in &g.humans {
        if h.state != HumanState::Alive || h.aware < 0.12 || h.pos.distance(actor) > 45.0 {
            continue;
        }
        let Some(p) = project(camera, Vec3::new(h.pos.x, h.y + 2.15, h.pos.y)) else { continue };
        let sure = h.foe.is_some();
        let col = if sure { ui::RED } else { ui::AMBER };
        if sure {
            ui::center(r, "!", p.x, p.y - 0.026, 0.024, col);
        } else {
            let w = 0.030 / aspect * 1.4;
            ui::bar(r, [p.x - w * 0.5, p.y - 0.010, w, 0.006], h.aware, col);
        }
    }
}

fn render_surface_markers(g: &AmoebaGame, r: &mut Renderer, camera: &TacticalCamera) {
    let actor = surface_actor_pos(g);
    render_awareness(g, r, camera, actor);

    // 1. Tunnel mouths, with what the fire left of them once they are known
    let mut nearest = f32::INFINITY;
    for t in &g.tunnels {
        let gy = amoeba_height(t.pos.x, t.pos.y).max(0.0);
        let dist = actor.distance(t.pos);
        nearest = nearest.min(dist);
        let Some(p) = project(camera, Vec3::new(t.pos.x, gy + 1.55, t.pos.y)) else { continue };
        let mut lbl = StackText::<48>::new();
        let _ = write!(lbl, "{}", t.label);
        if dist > 6.0 {
            let _ = write!(lbl, "  {dist:.0}M");
        }
        ui::waypoint(r, p, lbl.as_str(), if t.found { ui::RED } else { ui::CYAN });
        if t.found {
            ui::bar(r, [p.x + 0.012, p.y + 0.012, 0.070, 0.006], t.hp / TUNNEL_HP, ui::RED);
        }
    }

    // 2. With the DNA of the beasts, people are smelled through the walls
    if g.dna.beast && !g.rts {
        let pulse = 0.72 + 0.28 * (g.elapsed * 3.8).sin();
        let aspect = r.hud_aspect();
        for h in &g.humans {
            let dist = actor.distance(h.pos);
            if h.state != HumanState::Alive || !(4.0..46.0).contains(&dist) {
                continue;
            }
            let Some(p) = project(camera, Vec3::new(h.pos.x, h.y + 1.2, h.pos.y)) else { continue };
            let near = (1.0 - dist / 46.0).clamp(0.18, 1.0);
            let (a, sz) = ((0.28 + 0.42 * near) * pulse, 0.0085 + 0.004 * near);
            r.submit_hud_ring([p.x - sz / aspect, p.y - sz, sz * 2.0 / aspect, sz * 2.0], sz, ui::fade(ui::AMBER, a * 0.85));
        }
    }

    if g.rts {
        return;
    }

    // 3. What the keys do right now, over what they do it to
    // Clear of the panels of the corners.
    let on = |at: Vec3| {
        let p = project(camera, at).unwrap_or(Vec2::new(0.5, 0.66));
        let x = p.x.clamp(0.14, 0.86);
        let top = if (0.46..0.57).contains(&x) { 0.10 } else { 0.32 };
        let low = if x > 0.70 { 0.58 } else { 0.85 };
        Vec2::new(x, p.y.clamp(top, low))
    };
    let acting = g.act();
    if let Some(act) = acting {
        let mut lbl = StackText::<64>::new();
        let (at, col) = match act {
            Act::Release => {
                let tunnel = nearest < 6.0;
                let _ = write!(lbl, "{}", if tunnel { "INTO THE TUNNEL: ONE MORE FOR THE WALL" } else { "DRAG TO A TUNNEL MOUTH    [E] RELEASE" });
                (Vec2::new(0.5, 0.70), if tunnel { BIO_GREEN } else { ui::AMBER })
            }
            Act::Devour(i) => {
                let w = &g.wildlife[i];
                let _ = write!(lbl, "[E] DEVOUR {}", w.kind.label());
                let wet = lake_dist(w.pos.x, w.pos.y) < 1.0;
                (on(Vec3::new(w.pos.x, if wet { g.swim_y } else { amoeba_height(w.pos.x, w.pos.y) } + 0.9, w.pos.y)), BIO_GREEN)
            }
            Act::Eat(id) => match g.corpse_at(id).map(|k| g.corpses[k]) {
                Some(c) => {
                    let (heal, mass, _) = c.kind.food();
                    let _ = write!(lbl, "HOLD [E] EAT {}  +{:.0} HP  +{:.0} BIO", c.kind.label(), heal * c.meat, mass * c.meat);
                    let p = on(c.pos + Vec3::Y * 0.9);
                    ui::bar(r, [p.x - 0.055, p.y + 0.017, 0.110, 0.007], c.meat, ui::hex(0xFF5D7A, 1.0));
                    (p, BIO_GREEN)
                }
                None => (Vec2::new(0.5, 0.66), BIO_GREEN),
            },
            Act::Grab(i) => {
                let h = &g.humans[i];
                let _ = write!(lbl, "[E] {} {}", act.label(), h.role.label());
                (on(Vec3::new(h.pos.x, h.y + 2.35, h.pos.y)), ui::AMBER)
            }
            _ => {
                let _ = write!(lbl, "[E] {}", act.label());
                (Vec2::new(0.5, 0.66), ui::CYAN)
            }
        };
        floating_pill(r, at, lbl.as_str(), 0.0155, col, 0.96);
    }

    // 4. F: into a host, or out of the disguise
    let host = |h: &&crate::game::amoeba::Human, far: f32| h.pos.distance(actor) < far;
    match g.body() {
        Body::Host(i) => {
            let h = &g.humans[i];
            if matches!(h.state, HumanState::Infected { mutated: false, .. }) {
                floating_pill(r, Vec2::new(0.5, 0.755), if h.blown > 0.0 { "DISGUISE BLOWN    [F] MUTATE" } else { "IN DISGUISE    [F] MUTATE" }, 0.0145, if h.blown > 0.0 { ui::RED } else { ui::CYAN }, 0.94);
            }
        }
        Body::Alpha => {
            let prey = g.humans.iter().filter(|h| h.state == HumanState::Alive).find(|h| host(h, 3.8));
            if let Some(h) = prey.filter(|_| g.dragging.is_none()) {
                let p = on(Vec3::new(h.pos.x, h.y + 2.35, h.pos.y));
                floating_pill(r, Vec2::new(p.x, p.y + 0.034), "[F] INFECT AND POSSESS", 0.0145, ui::CYAN, 0.94);
            }
        }
        Body::Unit(_) => {}
    }
    if let Some(name) = g.ability() {
        let ready = 1.0 - (g.ability_cd / ABILITY_REST).clamp(0.0, 1.0);
        let mut lbl = StackText::<40>::new();
        let _ = write!(lbl, "[Q] {name}");
        let col = if ready >= 1.0 { LIME } else { ui::DIM };
        floating_pill(r, Vec2::new(0.5, 0.905), lbl.as_str(), 0.0145, col, 0.92);
        if ready < 1.0 {
            ui::bar(r, [0.455, 0.922, 0.090, 0.006], ready, LIME);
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
                let frac = (timer / INCUBATE).clamp(0.0, 1.0);
                let pct = (frac * 100.0) as u32;
                let _ = write!(lbl, "{} — INCUBATE {pct}%", h.role.label());
                (ui::AMBER, Some(frac))
            }
            WallMode::Infiltrate => {
                let frac = (timer / INFILTRATE).clamp(0.0, 1.0);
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
    plate(r, [0.018, 0.020, 0.312, 0.262], 1.0);
    let (x, end) = (0.030, 0.318);

    let mut stage = StackText::<24>::new();
    let _ = write!(stage, "STAGE {}/4", g.stage);
    ui::text(r, stage.as_str(), x, 0.031, 0.016, ui::CYAN);
    let body = g.body();
    let (mode, mode_col) = match body {
        _ if g.rts => ("SWARM COMMAND", LIME),
        Body::Unit(i) => (g.units[i].kind.label(), PURPLE),
        Body::Host(i) if matches!(g.humans[i].state, HumanState::Infected { mutated: true, .. }) => ("MUTATED HOST", ui::RED),
        Body::Host(_) => ("HOST IN DISGUISE", ui::AMBER),
        Body::Alpha if g.layer == Layer::Nest => ("INSIDE THE NEST", ui::hex(0xFF6B88, 1.0)),
        Body::Alpha => ("ALPHA ORGANISM", BIO_GREEN),
    };
    ui::right(r, mode, end, 0.032, 0.0145, mode_col);
    ui::line(r, x, 0.053, 0.288);

    let mut bio = StackText::<32>::new();
    let _ = write!(bio, "BIOMASS {:.0}", g.biomass);
    ui::text(r, bio.as_str(), x, 0.062, 0.0155, BIO_GREEN);
    ui::bar(r, [0.162, 0.066, 0.156, 0.011], (g.biomass / 100.0).clamp(0.0, 1.0), BIO_GREEN);

    // Health of the body under control
    let (hp, max) = g.body_health(body);
    let share = (hp / max.max(1.0)).clamp(0.0, 1.0);
    let mut txt = StackText::<32>::new();
    let _ = write!(txt, "HEALTH {hp:.0}/{max:.0}");
    ui::text(r, txt.as_str(), x, 0.088, 0.0145, ui::INK);
    ui::bar(r, [0.162, 0.091, 0.156, 0.011], share, if share < 0.35 { ui::RED } else { ui::hex(0xF55264, 1.0) });

    // Whose DNA it has, and under it the mutations of the menu
    let chips: [(&str, bool, Color); 9] = [
        ("FISH", g.dna.aquatic, ui::CYAN),
        ("FROG", g.dna.frog, ui::GREEN),
        ("INSECT", g.dna.insect, ui::AMBER),
        ("PLANT", g.dna.flora, LIME),
        ("BEAST", g.dna.beast, ui::hex(0xF29B4B, 1.0)),
        ("HUMAN", g.dna.human, ui::hex(0xFF5D7A, 1.0)),
        ("FIREPROOF", g.dna.fireproof, ui::CYAN),
        ("ARMORED", g.dna.chitin, ui::AMBER),
        ("BIG HEART", g.dna.heart, ui::hex(0xFF5D7A, 1.0)),
    ];
    for (k, &(name, on, col)) in chips.iter().enumerate() {
        let (at, cols, cy) = if k < 6 { (k, 6.0, 0.115) } else { (k - 6, 3.0, 0.147) };
        let step = 0.291 / cols;
        let cell = [x + at as f32 * step, cy, step - 0.003, 0.027];
        let col = if on { col } else { ui::hex(0x7C8A97, 1.0) };
        r.submit_hud_round(cell, 0.0045, ui::fade(col, if on { 0.30 } else { 0.06 }), ui::fade(col, if on { 0.16 } else { 0.03 }));
        r.submit_hud_ring(cell, 0.0045, ui::fade(col, if on { 0.90 } else { 0.35 }));
        ui::center(r, name, cell[0] + cell[2] * 0.5, cy + 0.0072, 0.0128, col);
    }

    let mut swarm = StackText::<72>::new();
    let _ = write!(swarm, "UNITS {}/{}   HOSTS {}   WALL {}/{}", g.alive_units(), g.swarm_cap(), g.infected_humans(), g.wall_victims(), MAX_WALL_SLOTS);
    ui::text_in(r, swarm.as_str(), x, 0.190, 0.288, 0.0140, ui::DIM);

    let mut nest = StackText::<72>::new();
    if g.nest_built {
        let _ = write!(nest, "HEART {:.0}/{:.0}   TUNNELS {}/{}", g.heart_hp, g.heart_max_hp, g.tunnels.len(), MAX_TUNNELS);
        ui::text_in(r, nest.as_str(), x, 0.216, 0.288, 0.0140, ui::CYAN);
        let share = (g.heart_hp / g.heart_max_hp.max(1.0)).clamp(0.0, 1.0);
        ui::bar(r, [x, 0.246, 0.288, 0.008], share, if share < 0.35 { ui::RED } else { ui::hex(0xFF5D7A, 1.0) });
    } else {
        let _ = write!(nest, "NO NEST: [N] ON DRY LAND ({COST_NEST:.0} BIOMASS)");
        ui::text_in(r, nest.as_str(), x, 0.222, 0.288, 0.0140, ui::AMBER);
    }
}

fn render_alert_plate(g: &AmoebaGame, r: &mut Renderer) {
    plate(r, [0.695, 0.020, 0.285, 0.098], 1.0);
    let (tier, col) = match g.alert {
        a if a >= 80.0 => ("MILITARY PURGE", ui::RED),
        a if a >= 55.0 => ("LOCKDOWN", ui::AMBER),
        a if a >= 25.0 => ("MISSING PERSONS", ui::AMBER),
        _ => ("VALLEY CALM", ui::CYAN),
    };
    let mut head = StackText::<32>::new();
    let _ = write!(head, "ALERT {:.0}%", g.alert);
    ui::text(r, head.as_str(), 0.708, 0.031, 0.0155, col);
    ui::right(r, tier, 0.968, 0.032, 0.0145, col);
    let bar = [0.708, 0.060, 0.260, 0.011];
    ui::bar(r, bar, (g.alert / 100.0).clamp(0.0, 1.0), col);
    for mark in [0.25f32, 0.55, 0.80] {
        r.submit_hud_rect(bar[0] + bar[2] * mark, bar[1] - 0.002, 0.0014, bar[3] + 0.004, ui::fade(ui::INK, 0.45));
    }
    // Who is after us right now
    let seen = g.humans.iter().filter(|h| h.state == HumanState::Alive && h.foe.is_some()).count();
    let mut now = StackText::<64>::new();
    let col = if g.rescue > 0.5 {
        let _ = write!(now, "POLICE IN A TUNNEL: PRISONER LOST IN {:.0} S", (RESCUE - g.rescue).max(0.0));
        ui::RED
    } else if seen > 0 {
        let _ = write!(now, "SEEN BY {seen}");
        ui::AMBER
    } else {
        let _ = write!(now, "NOBODY SEES YOU");
        BIO_GREEN
    };
    ui::text_in(r, now.as_str(), 0.708, 0.086, 0.260, 0.0140, col);
}

/// The phase of the mission and what there is to do in it.
fn render_objectives(g: &AmoebaGame, r: &mut Renderer) {
    let rect = [0.695, 0.126, 0.285, 0.128];
    plate(r, rect, 1.0);
    ui::text(r, g.phase.title(), 0.708, 0.136, 0.0155, if g.phase >= Phase::Lockdown { ui::RED } else { LIME });
    if g.phase == Phase::War {
        let mut wave = StackText::<24>::new();
        let _ = write!(wave, "CONVOY {}/{WAVES}", g.wave);
        ui::right(r, wave.as_str(), 0.968, 0.137, 0.0140, ui::DIM);
    }
    ui::line(r, 0.708, 0.158, 0.260);
    for (k, o) in g.objectives().iter().enumerate() {
        let y = 0.168 + k as f32 * 0.027;
        let col = if o.done() { BIO_GREEN } else { ui::INK };
        let mut much = StackText::<16>::new();
        let _ = write!(much, "{}/{}", o.have, o.need);
        ui::text_in(r, o.label, 0.708, y, 0.205, 0.0145, col);
        ui::right(r, much.as_str(), 0.968, y, 0.0145, col);
    }
}

/// Health of the selected swarm, by kinds, in the command view.
fn render_group(g: &AmoebaGame, r: &mut Renderer) {
    if !g.rts {
        return;
    }
    let chip = [0.695, 0.262, 0.285, 0.032];
    let (lbl, col) = if g.capture_order { ("[G] RIGHT CLICK: CAPTURE ALIVE", ui::AMBER) } else { ("[G] RIGHT CLICK: ATTACK", LIME) };
    plate(r, chip, 1.0);
    ui::center(r, lbl, chip[0] + chip[2] * 0.5, chip[1] + 0.0092, 0.0145, col);

    // Four strains and the hosts: how many, their health and the most that they could have
    let mut rows = [("LEAPERS", 0u32, 0.0f32, 0.0f32), ("ABDUCTORS", 0, 0.0, 0.0), ("SPITTERS", 0, 0.0, 0.0), ("BRUTES", 0, 0.0, 0.0), ("HOSTS", 0, 0.0, 0.0), ("ALPHA", 0, 0.0, 0.0)];
    let mut add = |k: usize, (hp, max): (f32, f32)| {
        let row = &mut rows[k];
        (row.1, row.2, row.3) = (row.1 + 1, row.2 + hp, row.3 + max);
    };
    for (i, u) in g.units.iter().enumerate().filter(|(_, u)| u.alive && u.selected) {
        let k = match u.kind {
            UnitKind::Leaper => 0,
            UnitKind::Abductor => 1,
            UnitKind::Spitter => 2,
            UnitKind::Brute => 3,
        };
        add(k, g.body_health(Body::Unit(i)));
    }
    for (i, _) in g.humans.iter().enumerate().filter(|(_, h)| matches!(h.state, HumanState::Infected { selected: true, .. })) {
        add(4, g.body_health(Body::Host(i)));
    }
    if g.is_selected(Body::Alpha) {
        add(5, g.body_health(Body::Alpha));
    }
    let used = rows.iter().filter(|row| row.1 > 0).count();
    let h = 0.036 + used.max(1) as f32 * 0.027;
    let top = 0.915 - h;
    plate(r, [0.018, top, 0.262, h], 1.0);
    let mut head = StackText::<32>::new();
    let _ = write!(head, "SELECTED {}", g.selected_count());
    ui::text(r, head.as_str(), 0.030, top + 0.010, 0.0145, LIME);
    if used == 0 {
        ui::text(r, "DRAG A BOX OR PRESS F1", 0.030, top + 0.036, 0.0140, ui::DIM);
    }
    for (k, row) in rows.iter().filter(|row| row.1 > 0).enumerate() {
        let y = top + 0.036 + k as f32 * 0.027;
        let mut name = StackText::<24>::new();
        let _ = write!(name, "{} {}", row.1, row.0);
        ui::text_in(r, name.as_str(), 0.030, y, 0.108, 0.0140, ui::INK);
        let share = row.2 / row.3.max(1.0);
        ui::bar(r, [0.146, y + 0.002, 0.122, 0.010], share, if share < 0.4 { ui::RED } else { BIO_GREEN });
    }
}

fn render_minimap(g: &AmoebaGame, r: &mut Renderer) {
    // Square on the screen, whatever its shape
    let aspect = r.hud_aspect();
    let mh = 0.262;
    let mw = mh / aspect;
    let outer = [0.980 - mw - 0.012, 0.930 - mh - 0.034, mw + 0.012, mh + 0.034];
    plate(r, outer, 1.0);
    ui::text(r, if g.layer == Layer::Nest { "VALLEY (IN NEST)" } else { "VALLEY" }, outer[0] + 0.008, outer[1] + 0.008, 0.0130, ui::CYAN);
    ui::right(r, "N", outer[0] + outer[2] - 0.008, outer[1] + 0.008, 0.0130, ui::AMBER);

    // The whole valley: +Z up, +X to the right
    let mx = outer[0] + 0.006;
    let my = outer[1] + 0.028;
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

    let dot = |r: &mut Renderer, p: Vec2, rad_y: f32, col: Color| {
        let rx = rad_y / aspect;
        r.submit_hud_round([p.x - rx, p.y - rad_y, rx * 2.0, rad_y * 2.0], rad_y, col, col);
    };

    // 1. Roads, dot by dot: they turn
    for road in &ROADS {
        let size = (road.half / (ARENA * 2.0) * mh).max(0.0011);
        let col = if road.paved { ui::hex(0x6B7886, 0.90) } else { ui::hex(0x7C6448, 0.80) };
        for w in road.path.windows(2) {
            let (a, b) = (map_pt(w[0]), map_pt(w[1]));
            let long = Vec2::new((b.x - a.x) * aspect, b.y - a.y).length();
            let n = (long / (size * 1.8)).ceil().clamp(1.0, 60.0) as usize;
            for k in 0..=n {
                dot(r, a.lerp(b, k as f32 / n as f32), size, col);
            }
        }
    }

    // 2. Blue lake circle (LAKE)
    let lake_c = map_pt(LAKE);
    let lake_rw = (LAKE_RADIUS / (ARENA * 2.0)) * mw;
    let lake_rh = (LAKE_RADIUS / (ARENA * 2.0)) * mh;
    let lake_rect = [lake_c.x - lake_rw, lake_c.y - lake_rh, lake_rw * 2.0, lake_rh * 2.0];
    r.submit_hud_round(lake_rect, lake_rh, WATER_BLUE, ui::hex(0x0D3652, 0.92));
    r.submit_hud_ring(lake_rect, lake_rh, ui::fade(ui::CYAN, 0.45));
    ui::center(r, "LAKE", lake_c.x, lake_c.y - 0.006, 0.0125, ui::fade(ui::CYAN, 0.90));

    // 3. Brown barn square (BARN)
    let barn_c = map_pt(BARN);
    let barn_hy = 0.0072;
    let barn_hx = barn_hy / aspect;
    let barn_rect = [barn_c.x - barn_hx, barn_c.y - barn_hy, barn_hx * 2.0, barn_hy * 2.0];
    r.submit_hud_round(barn_rect, 0.002, BARN_BROWN, ui::hex(0x6E381E, 0.96));
    r.submit_hud_ring(barn_rect, 0.002, ui::fade(ui::AMBER, 0.55));
    ui::center(r, "BARN", barn_c.x, barn_c.y + barn_hy + 0.004, 0.0125, ui::fade(ui::AMBER, 0.90));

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
        dot(r, tp, 0.0040, if t.found { ui::RED } else { ui::CYAN });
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

    // Vehicles of the police and the army
    for v in &g.convoy {
        if !v.on_road() {
            continue;
        }
        dot(r, map_pt(v.pos), 0.0046, if v.army { ui::RED } else { POLICE_BLUE });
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
    let rect = [0.265, 0.292, 0.420, 0.560];
    ui::panel(r, rect);

    ui::text(r, "NEST & EVOLUTION", rect[0] + 0.020, rect[1] + 0.022, 0.019, ui::CYAN);
    let mut bio = StackText::<40>::new();
    let _ = write!(bio, "BIOMASS: {:.0}   [B] CLOSE", g.biomass);
    ui::right(r, bio.as_str(), rect[0] + rect[2] - 0.020, rect[1] + 0.025, 0.0135, BIO_GREEN);
    ui::section(r, "STRAINS & MUTATIONS (PRESS 1-9)", rect[0] + 0.020, rect[1] + 0.056, rect[2] - 0.040);

    let pop_cap = g.swarm_cap();
    let cap_full = g.alive_units() >= pop_cap;
    let victims = g.wall_victims();

    // Row descriptors: (key, label, ready, already_done, cost_or_note)
    let mut status_bufs: [StackText<28>; 9] = [
        StackText::new(),
        StackText::new(),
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
    } else if g.tunnels.len() >= MAX_TUNNELS {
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

    let r2_ready = unit_row(&mut status_bufs[1], COST_LEAPER, g.dna.frog || g.dna.aquatic, "FISH OR FROG");
    let r3_ready = unit_row(&mut status_bufs[2], COST_ABDUCTOR, g.dna.insect || g.dna.beast || g.dna.human, "INSECT OR BEAST");
    let r4_ready = unit_row(&mut status_bufs[3], COST_SPITTER, g.dna.flora, "PLANT");
    let r5_ready = unit_row(&mut status_bufs[4], COST_BRUTE, g.dna.beast, "DOG OR COW");

    // Row 6: Cycle wall prisoners
    let r6_ready = victims > 0;
    if victims > 0 {
        let _ = write!(status_bufs[5], "{victims} ON WALL");
    } else {
        let _ = write!(status_bufs[5], "NO CAPTIVES");
    }

    // Rows 7 to 9: mutations of the whole swarm
    let mut mutation = |k: usize, has: bool, dna: bool, need: &str, cost: f32| -> (bool, bool) {
        let buf = &mut status_bufs[k];
        let _ = match (has, dna) {
            (true, _) => write!(buf, "EVOLVED"),
            (_, false) => write!(buf, "NEED {need}"),
            _ => write!(buf, "{cost:.0} BIO"),
        };
        (!has && dna && g.biomass >= cost, has)
    };
    let (r7_ready, r7_done) = mutation(6, g.dna.fireproof, g.dna.aquatic, "FISH", COST_FIREPROOF);
    let (r8_ready, r8_done) = mutation(7, g.dna.chitin, g.dna.insect, "INSECT", COST_CHITIN);
    let (r9_ready, r9_done) = mutation(8, g.dna.heart, g.dna.human && g.nest_built, "HUMAN", COST_HEART);

    let rows: [(&str, &str, bool, bool); 9] = [
        ("1", r1_name, r1_ready, r1_done),
        ("2", "INCUBATE AMPHIBIOUS LEAPER", r2_ready, false),
        ("3", "INCUBATE ABDUCTOR STALKER", r3_ready, false),
        ("4", "INCUBATE SPORE SPITTER", r4_ready, false),
        ("5", "INCUBATE CHIMERA BRUTE", r5_ready, false),
        ("6", "CHANGE THE FATE OF THE PRISONERS", r6_ready, false),
        ("7", "FIREPROOF MUCUS (-60% FIRE DAMAGE)", r7_ready, r7_done),
        ("8", "CHITIN PLATES (-45% BULLET DAMAGE)", r8_ready, r8_done),
        ("9", "GROW THE HEART (+300 HEALTH)", r9_ready, r9_done),
    ];

    let rx = rect[0] + 0.020;
    let rw = rect[2] - 0.040;
    let rh = 0.043;
    let step = 0.0475;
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
        let cap = [rx + 0.010, ry + 0.008, 0.022, 0.027];
        r.submit_hud_round(cap, 0.004, ui::hex(0x222E38, 0.95), ui::hex(0x161F27, 0.95));
        r.submit_hud_ring(cap, 0.004, ui::fade(badge_col, 0.72));
        ui::center(r, key, cap[0] + cap[2] * 0.5, ry + 0.0145, 0.014, badge_col);

        // Action label + right-aligned live status
        let status_str = status_bufs[k].as_str();
        let status_w = ui::width(r, status_str, 0.013) + 0.018;
        ui::text_in(r, title, rx + 0.042, ry + 0.0145, (rw - 0.052 - status_w).max(0.05), 0.0138, title_col);
        ui::right(r, status_str, rx + rw - 0.012, ry + 0.015, 0.013, status_col);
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
        &[("LMB", "SELECT"), ("RMB", "ORDER"), ("F1", "ALL"), ("H", "REGROUP"), ("N", "DIG"), ("X", "STOP"), ("T", "TAKE CONTROL"), ("B", "EVOLVE"), ("TAB", "NEST"), ("V", "BACK")]
    } else if g.layer == Layer::Nest {
        &[("WASD", "MOVE"), ("E", "FATE / EXIT"), ("TAB", "SURFACE"), ("B", "EVOLVE"), ("C", "VIEW"), ("V", "COMMAND")]
    } else if g.body() != Body::Alpha {
        &[("LMB", "STRIKE"), ("RMB", "SPECIAL"), ("E", "EAT / GRAB"), ("R", "BACK TO ALPHA"), ("T", "NEXT BODY"), ("C", "VIEW"), ("B", "EVOLVE"), ("V", "COMMAND")]
    } else if g.swimming() {
        &[("WASD", "SWIM"), ("SPACE / CTRL", "UP / DOWN"), ("E", "DEVOUR"), ("LMB", "STRIKE"), ("C", "VIEW"), ("B", "EVOLVE"), ("V", "COMMAND")]
    } else {
        &[("LMB", "STRIKE"), ("RMB", "LUNGE"), ("SPACE", "LEAP"), ("E", "EAT / GRAB"), ("F", "POSSESS"), ("N", "DIG"), ("T", "NEXT BODY"), ("C", "VIEW"), ("B", "EVOLVE"), ("V", "COMMAND")]
    };
    let (h, x, y) = (0.0140, 0.026, 0.956);
    let long: f32 = hints.iter().map(|&(k, s)| ui::width(r, k, h) + ui::width(r, s, h) + 0.033).sum::<f32>() - 0.016;
    plate(r, [x - 0.008, y - h * 0.78, long + 0.016, h * 2.56], 1.0);
    ui::keys(r, hints, x, y, h);
}
