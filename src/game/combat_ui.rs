//! Battle instruments and the command strip. The same geometry drives clicks and drawing.
use super::{allies::Role, hud::Display, items::ItemKind, player::Player, squad::Goal, ui, Game};
use glam::{Vec2, Vec3};
use std::fmt::Write;
use wiel_engine::{font::StackText, hud::Icon, renderer::Renderer};
use winit::keyboard::KeyCode;

type Rect = [f32; 4];
const LIME: [f32; 4] = ui::AMBER;
const WHITE: [f32; 4] = ui::INK;
const MIST: [f32; 4] = ui::DIM;
const CORAL: [f32; 4] = ui::RED;

fn contains([x, y, w, h]: Rect, p: Vec2) -> bool {
    (x..x + w).contains(&p.x) && (y..y + h).contains(&p.y)
}

const ORDERS: [(KeyCode, &str, &str); 7] = [
    (KeyCode::F1, "F1", "ALL"),
    (KeyCode::F2, "F2", "CLEAR"),
    (KeyCode::F3, "F3", "REGROUP"),
    (KeyCode::F4, "F4", "FOLLOW"),
    (KeyCode::KeyH, "H", "HOLD"),
    (KeyCode::KeyT, "T", "AIM"),
    (KeyCode::KeyR, "R", "FIRE RULES"),
];

fn action(i: usize) -> Rect {
    [0.207 + i as f32 * 0.084, 0.936, 0.082, 0.054]
}

/// Selectable unit slot in the fast-access diegetic unit bar.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum UnitSlot {
    Leader,
    Ally(usize),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum UnitIcon {
    Leader,
    Rifle,
    Smg,
    Gunner,
    Medic,
}

fn soldier(i: usize, n: usize, command: bool) -> Rect {
    let columns = n.min(7);
    let row = i / columns;
    let count = (n - row * columns).min(columns);
    let step = (0.560 / columns as f32).min(0.086);
    let base_y = if command { 0.840 } else { 0.868 };
    let row_gap = 0.094;
    [
        0.5 + ((i % columns) as f32 - count as f32 * 0.5) * step + 0.0025,
        base_y - if n > 7 && row == 0 { row_gap } else { 0.0 },
        step - 0.005,
        0.088,
    ]
}

/// Draws a modeled vector tactical silhouette icon inside `rect` (helmet + role weapon/emblem).
fn draw_unit_icon(r: &mut Renderer, rect: Rect, kind: UnitIcon, ink: [f32; 4], accent: [f32; 4]) {
    let [x, y, w, h] = rect;
    let a = r.hud_aspect();
    let s = h.min(w * a);
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let sx = |v: f32| v * s / a;
    let sy = |v: f32| v * s;
    let box_at = |r: &mut Renderer, ox: f32, oy: f32, bw: f32, bh: f32, col: [f32; 4]| {
        r.submit_hud_rect(cx + sx(ox - bw * 0.5), cy + sy(oy - bh * 0.5), sx(bw), sy(bh), col);
    };
    let round_at = |r: &mut Renderer, ox: f32, oy: f32, bw: f32, bh: f32, rad: f32, col: [f32; 4]| {
        r.submit_hud_round([cx + sx(ox - bw * 0.5), cy + sy(oy - bh * 0.5), sx(bw), sy(bh)], sy(rad), col, col);
    };

    // Subtle holographic icon ring backing
    round_at(r, 0.0, -0.02, 0.92, 0.92, 0.22, ui::hex(0x0B151D, 0.72));

    // Tactical helmet dome + shoulders silhouette
    round_at(r, 0.0, -0.22, 0.44, 0.34, 0.16, ink);
    box_at(r, 0.0, -0.11, 0.48, 0.08, ink); // helmet brim
    round_at(r, 0.0, 0.22, 0.62, 0.30, 0.12, ui::fade(ink, 0.85)); // armored shoulders

    // Visor strip
    let visor = if kind == UnitIcon::Leader { accent } else { ui::fade(accent, 0.90) };
    box_at(r, 0.0, -0.18, 0.28, 0.08, visor);

    // Role-specific modeled emblem / weapon silhouette
    match kind {
        UnitIcon::Leader => {
            // Commander star/chevron crest above helmet + carbine silhouette
            box_at(r, 0.0, -0.44, 0.18, 0.06, accent);
            box_at(r, 0.0, -0.44, 0.06, 0.18, accent);
            box_at(r, 0.04, 0.22, 0.68, 0.09, accent);
            box_at(r, 0.02, 0.31, 0.10, 0.16, accent);
        }
        UnitIcon::Rifle => {
            // Assault rifle across chest: long barrel, receiver, optic, curved mag
            box_at(r, 0.05, 0.20, 0.74, 0.08, accent);
            box_at(r, -0.04, 0.13, 0.18, 0.06, ink);
            box_at(r, 0.04, 0.30, 0.09, 0.16, accent);
            box_at(r, -0.24, 0.24, 0.16, 0.11, ink);
        }
        UnitIcon::Smg => {
            // Compact SMG: stubby barrel, vertical stick mag, twin speed chevrons
            box_at(r, 0.02, 0.20, 0.50, 0.10, accent);
            box_at(r, 0.08, 0.32, 0.07, 0.19, accent);
            box_at(r, -0.18, 0.20, 0.12, 0.14, ink);
            box_at(r, 0.34, -0.26, 0.10, 0.05, accent);
            box_at(r, 0.34, -0.16, 0.10, 0.05, accent);
        }
        UnitIcon::Gunner => {
            // Heavy MG: thick barrel, cooling shroud, wide ammo box, bipod legs
            box_at(r, 0.06, 0.18, 0.78, 0.11, accent);
            box_at(r, -0.02, 0.31, 0.24, 0.18, accent);
            box_at(r, 0.30, 0.30, 0.05, 0.18, ink);
            box_at(r, 0.38, 0.30, 0.05, 0.18, ink);
        }
        UnitIcon::Medic => {
            // Bold high-contrast medical cross on chest + helmet emblem
            let cross = ui::GREEN;
            box_at(r, 0.0, 0.22, 0.34, 0.11, cross);
            box_at(r, 0.0, 0.22, 0.11, 0.34, cross);
            box_at(r, 0.0, -0.32, 0.14, 0.05, cross);
            box_at(r, 0.0, -0.32, 0.05, 0.14, cross);
        }
    }
}

/// 4-segment diegetic health bar for unit cards.
fn draw_card_hp_bar(r: &mut Renderer, rect: Rect, ratio: f32, col: [f32; 4]) {
    let [x, y, w, h] = rect;
    let gap = 0.0018 / r.hud_aspect();
    let seg_w = (w - gap * 3.0) * 0.25;
    let ratio = ratio.clamp(0.0, 1.0);
    for s in 0..4 {
        let sx = x + s as f32 * (seg_w + gap);
        r.submit_hud_rect(sx, y, seg_w, h, ui::fade(WHITE, 0.16));
        let fill = (ratio * 4.0 - s as f32).clamp(0.0, 1.0);
        if fill > 0.001 {
            r.submit_hud_rect(sx, y, seg_w * fill, h, col);
        }
    }
}

fn ramp(r: &mut Renderer, rect: Rect, top: f32, bottom: f32) {
    let a = ui::hex(0x05090E, top);
    let b = ui::hex(0x05090E, bottom);
    r.submit_hud_gradient(rect, [a, a, b, b]);
}

fn edge(r: &mut Renderer, rect: Rect, alpha: f32, reverse: bool) {
    let a = ui::hex(0x05090E, alpha);
    let b = ui::fade(a, 0.0);
    r.submit_hud_gradient(rect, if reverse { [b, a, b, a] } else { [a, b, a, b] });
}

pub(super) fn instruments(
    r: &mut Renderer,
    p: &Player,
    count: u32,
    brief: bool,
    display: Display,
    chest: Option<Vec2>,
    command: bool,
    first: bool,
    hp_ghost: f32,
    hit_flash: f32,
) {
    let a = r.hud_aspect();
    let aiming = first && p.sights > 0.45;
    let wrist = display == Display::Wrist && !brief;
    let x = 0.024;
    let w = (0.32 / a).clamp(0.153, 0.225);
    let hp = (p.hp / p.max_hp.max(1.0)).clamp(0.0, 1.0);
    let color = if hp <= 0.25 {
        CORAL
    } else if hp <= 0.55 {
        ui::hex(0xFFCA66, 1.0)
    } else {
        LIME
    };
    let mut t = StackText::<80>::new();
    ramp(r, [0.0, 0.0, 1.0, 0.157], 0.83, 0.0);
    let bottom = if command { 0.74 } else { 0.805 };
    if !brief {
        ramp(r, [0.0, bottom, 1.0, 1.0 - bottom], 0.0, 0.91);
    }
    // Floating health readout. The thin lower tracks show stamina and dash.
    let _ = write!(t, "{:.0}", p.hp.max(0.0).ceil());
    let h = 0.033;
    let flash = hit_flash.clamp(0.0, 1.0);
    let heart_col = if flash > 0.15 { CORAL } else { color };
    let num_col = if flash > 0.20 {
        [1.0, 1.0 - 0.65 * flash, 1.0 - 0.65 * flash, 1.0]
    } else {
        WHITE
    };
    let heart_scale = 1.0 + 0.18 * flash;
    let hs = 0.022 * heart_scale;
    r.submit_hud_icon(Icon::Heart, [x - (hs - 0.022) * 0.5 / a, 0.037 - (hs - 0.022) * 0.5, hs / a, hs], heart_col);
    ui::text(r, t.as_str(), x + 0.032 / a, 0.029, h, num_col);
    let from = x + 0.116 / a;
    let width = x + w - from;
    let ghost = hp_ghost.clamp(hp, 1.0);
    for i in 0..5 {
        let step = width / 5.0;
        let full = step - 0.003 / a;
        let pos = from + i as f32 * step;
        r.submit_hud_rect(pos, 0.036, full, 0.011, ui::fade(WHITE, 0.24));
        let ghost_fill = (ghost * 5.0 - i as f32).clamp(0.0, 1.0);
        if ghost_fill > 0.001 {
            r.submit_hud_rect(pos, 0.036, full * ghost_fill, 0.011, [1.0, 0.88, 0.64, 0.88]);
        }
        r.submit_hud_rect(
            pos,
            0.036,
            full * (hp * 5.0 - i as f32).clamp(0.0, 1.0),
            0.011,
            color,
        );
    }
    let stamina = (p.breath.left / p.max_stamina.max(0.01)).clamp(0.0, 1.0);
    let dash = 1.0 - (p.dash_cooldown / Player::DASH_COOLDOWN).clamp(0.0, 1.0);
    ui::bar(
        r,
        [from, 0.054, width * 0.76, 0.004],
        stamina,
        if p.breath.spent { CORAL } else { WHITE },
    );
    ui::bar(
        r,
        [from + width * 0.79, 0.054, width * 0.21, 0.004],
        dash,
        ui::CYAN,
    );
    let mut y = 0.079;
    if let Some((_, points)) = p.inventory.loadout.armor {
        r.submit_hud_icon(Icon::Shield, [x, y, 0.016 / a, 0.016], ui::CYAN);
        t.clear();
        let _ = write!(t, "{points:.0}");
        ui::text(r, t.as_str(), x + 0.027 / a, y, 0.016, ui::CYAN);
        ui::bar(
            r,
            [from, y + 0.005, width, 0.006],
            p.inventory.loadout.armor_ratio(),
            ui::CYAN,
        );
        y += 0.025;
    }
    if brief {
        return;
    }
    if !aiming {
        t.clear();
        let _ = write!(t, "SQUAD  {count}     {} G     LV  {}", p.gold, p.level);
        edge(r, [0.0, y - 0.01, w + 0.1, 0.042], 0.60, false);
        ui::text_in(r, t.as_str(), x, y, w, 0.016, WHITE);
        ui::bar(
            r,
            [x + w * 0.79, y + 0.022, w * 0.21, 0.0025],
            p.xp as f32 / p.xp_to_next.max(1) as f32,
            ui::CYAN,
        );
    }
    let projection = display.projection(chest, w);
    let top = if wrist { y + 0.047 } else { 0.864 };
    let origin = projection.unwrap_or(Vec2::new(x, top));
    let (left, top) = (origin.x, origin.y);
    if projection.is_some() {
        edge(r, [left - 0.01, top - 0.01, w + 0.065, 0.136], 0.93, false);
        r.submit_hud_rect(left - 0.021, top + 0.033, 0.016, 0.002, ui::CYAN);
    } else {
        edge(
            r,
            [0.0, top - 0.012, w + 0.10, 0.148],
            if wrist { 0.92 } else { 0.63 },
            false,
        );
    }
    let few = p.ammo <= (p.max_ammo / 5).max(3).min(p.max_ammo);
    let ammo = if few { CORAL } else { WHITE };
    let stat = p.inventory.active_stats();
    ui::text_in(r, stat.name, left, top, w, 0.019, LIME);
    t.clear();
    let _ = write!(t, "{:02}", p.ammo);
    ui::text_in(r, t.as_str(), left, top + 0.029, w * 0.42, 0.049, ammo);
    let used = ui::width(r, t.as_str(), 0.049).min(w * 0.42);
    t.clear();
    let _ = write!(t, "/ {}", p.max_ammo);
    ui::text_in(
        r,
        t.as_str(),
        left + used + 0.005,
        top + 0.055,
        w * 0.29,
        0.021,
        MIST,
    );
    t.clear();
    let _ = write!(t, "{} MAG", p.inventory.mags());
    ui::right(r, t.as_str(), left + w, top + 0.057, 0.015, WHITE);
    ui::right(
        r,
        p.fire_mode.label(),
        left + w,
        top + 0.031,
        0.015,
        ui::CYAN,
    );
    let (fill, ink) = if p.is_reloading() {
        (p.reload_progress(), LIME)
    } else {
        (
            p.ammo as f32 / p.max_ammo.max(1) as f32,
            if few { CORAL } else { LIME },
        )
    };
    ui::bar(r, [left, top + 0.087, w, 0.005], fill, ink);
    t.clear();
    let kind = match p.ready {
        ItemKind::Smoke => "SMOKE",
        ItemKind::Stun => "STUN",
        _ => "FRAG",
    };
    let _ = write!(t, "G   {kind}  {}", p.inventory.pack.count(p.ready));
    ui::text_in(r, t.as_str(), left, top + 0.103, w * 0.54, 0.015, WHITE);
    let state = if p.is_reloading() {
        "RELOADING"
    } else if p.ammo == 0 && p.inventory.mags() == 0 {
        "EMPTY"
    } else if few {
        "R  RELOAD"
    } else if p.holding_breath {
        "STEADY"
    } else {
        ""
    };
    ui::right(
        r,
        state,
        left + w,
        top + 0.103,
        0.015,
        if p.is_reloading() { LIME } else { ammo },
    );
    if let Some(tool) = p.inventory.loadout.active_tool {
        t.clear();
        let _ = write!(t, "LMB / E   {}", tool.short());
        ui::notice(r, t.as_str(), 0.726, 0.018, ui::CYAN);
    }
}

impl Game {
    fn ops_pointer(&self) -> Vec2 {
        self.input.mouse_pos / self.screen_size().max(Vec2::ONE)
    }

    pub(super) fn clicked_order(&self) -> Option<KeyCode> {
        if !self.camera.is_command()
            || !self.input.left_down
            || self.prev_left_down
            || self.select_drag_start.is_some()
        {
            return None;
        }
        ORDERS
            .iter()
            .enumerate()
            .find(|(i, _)| contains(action(*i), self.ops_pointer()))
            .map(|(_, o)| o.0)
    }

    /// True when the fast-access diegetic unit bar is shown and clickable.
    pub(super) fn unit_bar_visible(&self) -> bool {
        let command = self.camera.is_command();
        if command {
            return true;
        }
        let aiming = self.camera.is_fps() && self.player.sights > 0.45;
        !aiming
            && !self.suit.on
            && self.vehicles.driving.is_none()
            && self.cabin.is_none()
            && !self.works.active
            && self.allies.count() > 0
    }

    pub(super) fn clicked_unit_card(&self) -> Option<UnitSlot> {
        if !self.unit_bar_visible() {
            return None;
        }
        let command = self.camera.is_command();
        let allies_n = self.allies.allies.len().min(11);
        let total = 1 + allies_n;
        let p = self.ops_pointer();
        for slot in 0..total {
            if contains(soldier(slot, total, command), p) {
                return Some(if slot == 0 { UnitSlot::Leader } else { UnitSlot::Ally(slot - 1) });
            }
        }
        None
    }

    pub(super) fn operations(&self, r: &mut Renderer) {
        let command = self.camera.is_command();
        let help = self.input.is_key_down(KeyCode::F6);
        let aiming = self.camera.is_fps() && self.player.sights > 0.45;
        if command {
            self.draw_command_strip(r);
        } else if self.unit_bar_visible() {
            self.draw_unit_bar(r, false);
            ui::keys_centered(
                r,
                &[("J", "ORDERS"), ("F4", self.allies.squad.follow.name()), ("V", "COMMAND"), ("I", "PACK"), ("F6", "KEYS")],
                0.5,
                0.962,
                0.014,
            );
        } else if !aiming
            && !self.suit.on
            && self.vehicles.driving.is_none()
            && self.cabin.is_none()
            && !self.works.active
        {
            ui::keys_centered(
                r,
                &[
                    ("C", "VIEW"),
                    ("B", "ARMORY"),
                    ("I", "PACK"),
                    ("F6", "HOLD FOR KEYS"),
                ],
                0.5,
                0.954,
                0.016,
            );
        }
        if help {
            let rows: &[(&str, &str)] = if command {
                &[
                    ("LMB / SHIFT", "SELECT / ADD"),
                    ("RMB / TWICE", "MOVE / RUN"),
                    ("RMB + DRAG", "PLACE AND FACE"),
                    ("SHIFT / ALT + RMB", "QUEUE / ADVANCE"),
                    ("CTRL + 1-5", "SAVE GROUP"),
                    ("ENTER", "TAKE CONTROL"),
                    ("F", "TRACK"),
                    ("F4 / SHIFT + F4", "FOLLOWING / HOW FAR"),
                    ("M", "VIEW CONES"),
                    ("X / Z", "STANCE"),
                    ("H / SHIFT + H", "HOLD / MAY MOVE UP"),
                    ("V", "EXIT COMMAND"),
                ]
            } else {
                &[
                    ("C / V", "VIEW / COMMAND"),
                    ("B / I", "ARMORY / PACK"),
                    ("Q", "LOADOUT"),
                    ("J", "SQUAD ORDERS"),
                    ("CTRL + DRAG", "SELECT"),
                    ("F1 / F2 / F3", "ALL / CLEAR / REGROUP"),
                    ("F4 / SHIFT + F4", "FOLLOWING / HOW FAR"),
                    ("G / F", "GRENADE / MELEE"),
                    ("X / Z", "STANCE"),
                    ("U", "STEALTH"),
                    ("F8", "CYCLE HUD"),
                ]
            };
            ui::panel(r, [0.282, 0.183, 0.436, 0.607]);
            ui::text(r, "CONTROLS", 0.308, 0.215, 0.027, LIME);
            ui::right(r, "RELEASE F6", 0.692, 0.222, 0.016, MIST);
            for (i, &(key, label)) in rows.iter().enumerate() {
                let y = 0.274 + i as f32 * 0.041;
                ui::text_in(r, key, 0.308, y, 0.146, 0.017, ui::CYAN);
                ui::text_in(r, label, 0.47, y, 0.22, 0.018, WHITE);
            }
        }
    }

    fn draw_command_strip(&self, r: &mut Renderer) {
        let total = 1 + self.allies.allies.len().min(11);
        let mouse = self.ops_pointer();
        let mut label = StackText::<64>::new();
        let mode = if self.tracking { "TRACKING" } else { "COMMAND" };
        let _ = write!(
            label,
            "{mode}     /     {} SELECTED",
            self.allies.selected_count() + self.player_selected as u32
        );
        ui::center(r, label.as_str(), 0.5, 0.087, 0.017, LIME);
        let y = if total > 7 { 0.715 } else { 0.808 };
        ui::keys_centered(
            r,
            &[("RMB", "MOVE"), ("RMB + DRAG", "FACE"), ("V", "EXIT"), ("F6", "HOLD FOR KEYS")],
            0.5,
            y,
            0.015,
        );
        self.draw_unit_bar(r, true);
        for (i, &(code, key, name)) in ORDERS.iter().enumerate() {
            // This one says what it is now.
            let name = if code == KeyCode::F4 { self.allies.squad.follow.name() } else { name };
            let rect @ [x, y, w, h] = action(i);
            let over = contains(rect, mouse);
            let bg = if over { LIME } else { ui::hex(0x19242E, 0.97) };
            r.submit_hud_rect(x, y, w, h, bg);
            ui::text(
                r,
                key,
                x + 0.006,
                y + 0.020,
                0.014,
                if over { ui::DARK } else { LIME },
            );
            ui::text_in(
                r,
                name,
                x + 0.027,
                y + 0.019,
                w - 0.031,
                0.016,
                if over { ui::DARK } else { WHITE },
            );
        }
    }

    /// Diegetic fast-access unit bar (Total War / Dawn of War / Men of War style) with modeled
    /// unit silhouettes, segmented HP bars, live status readouts, and world-space hover tethers.
    fn draw_unit_bar(&self, r: &mut Renderer, command: bool) {
        let allies_n = self.allies.allies.len().min(11);
        let total = 1 + allies_n;
        let mouse = self.ops_pointer();
        let mut label = StackText::<64>::new();
        let aspect = r.hud_aspect();
        let pulse = (self.elapsed * 7.5).sin() * 0.5 + 0.5;

        for slot in 0..total {
            let rect @ [x, y, w, h] = soldier(slot, total, command);
            let hover = !self.camera.is_fps() && contains(rect, mouse);

            // alert: 0 = nominal, 1 = pinned/warning (amber), 2 = burning/down/critical HP (pulsing red-orange)
            let (selected, up, hp_ratio, alert, icon, callsign, role_txt, state_txt, world_head, detail_hp, detail_posture, detail_roe) =
                if slot == 0 {
                    let hp = (self.player.hp / self.player.max_hp.max(1.0)).clamp(0.0, 1.0);
                    let burning = self.player.harm.status.burning();
                    let st = if !self.player.alive {
                        "KIA"
                    } else if burning {
                        "BURN"
                    } else if self.player.is_reloading() {
                        "RELOAD"
                    } else if self.player.sights > 0.5 {
                        "AIM"
                    } else if self.player.is_sprinting {
                        "SPRINT"
                    } else {
                        "LEAD"
                    };
                    let al = if !self.player.alive || burning || hp <= 0.30 { 2u8 } else { 0u8 };
                    (
                        self.player_selected || !command,
                        self.player.alive,
                        hp,
                        al,
                        UnitIcon::Leader,
                        "HQ",
                        "CDR",
                        st,
                        self.player.world_pos() + Vec3::Y * 2.15,
                        self.player.hp.max(0.0).ceil(),
                        "COMMANDER",
                        self.player.fire_mode.label(),
                    )
                } else {
                    let i = slot - 1;
                    let a = &self.allies.allies[i];
                    let up = a.is_up();
                    let hp = (a.hp / a.max_hp.max(1.0)).clamp(0.0, 1.0);
                    let burning = a.harm.status.burning();
                    let pinned = a.brain.pressure > 0.55;
                    let (icon, role_txt) = match a.role {
                        Role::Rifleman => (UnitIcon::Rifle, "RFL"),
                        Role::Smg => (UnitIcon::Smg, "SMG"),
                        Role::Gunner => (UnitIcon::Gunner, "HMG"),
                        Role::Medic => (UnitIcon::Medic, "MED"),
                    };
                    let st = if !up {
                        "DOWN"
                    } else if burning {
                        "BURN"
                    } else if pinned {
                        "PIN!"
                    } else if a.reload > 0.0 {
                        "RLD"
                    } else if a.brain.supporting {
                        "SUP"
                    } else if a.brain.hold {
                        "HLD"
                    } else if a.brain.goal == Goal::Advance {
                        "ADV"
                    } else if a.sights > 0.5 {
                        "AIM"
                    } else if a.brain.goal == Goal::Cover {
                        "COV"
                    } else if a.brain.free {
                        "FRE"
                    } else {
                        "RDY"
                    };
                    let al = if !up || burning || hp <= 0.30 {
                        2u8
                    } else if pinned {
                        1u8
                    } else {
                        0u8
                    };
                    (
                        a.selected,
                        up,
                        hp,
                        al,
                        icon,
                        "",
                        role_txt,
                        st,
                        a.feet() + Vec3::Y * 2.15,
                        a.hp.max(0.0).ceil(),
                        a.fire_posture.label(),
                        a.roe.label(),
                    )
                };

            let alert_amber = ui::hex(0xFFBE3B, 1.0);
            let alert_fire = ui::hex(0xFF5A2A, 1.0);
            let accent = if !up || state_txt == "BURN" {
                if state_txt == "BURN" { alert_fire } else { CORAL }
            } else if alert == 2 {
                CORAL
            } else if alert == 1 {
                alert_amber
            } else if selected {
                LIME
            } else if hover {
                WHITE
            } else {
                ui::CYAN
            };

            // Recessed diegetic holographic card plate + selection/hover/alert pulse glow
            if alert > 0 {
                let glow_col = if alert == 2 { accent } else { alert_amber };
                r.submit_hud_glow(rect, 0.016, ui::fade(glow_col, 0.14 + 0.34 * pulse));
            } else if selected || hover {
                r.submit_hud_glow(rect, 0.014, ui::fade(accent, if hover { 0.34 } else { 0.22 }));
            }
            let (top_bg, bot_bg) = if alert == 2 {
                (ui::hex(0x3A171B, 0.94), ui::hex(0x1C0A0E, 0.96))
            } else if alert == 1 {
                (ui::hex(0x322714, 0.92), ui::hex(0x17110A, 0.95))
            } else if hover {
                (ui::hex(0x283A47, 0.94), ui::hex(0x131E27, 0.96))
            } else if selected {
                (ui::hex(0x1E312B, 0.94), ui::hex(0x0E1918, 0.96))
            } else {
                (ui::hex(0x111B24, 0.88), ui::hex(0x080E14, 0.92))
            };
            r.submit_hud_round(rect, 0.005, top_bg, bot_bg);

            // Diegetic visor corner brackets & top selection/alert bar
            let bw = 0.006 / aspect;
            let bt = 0.0016;
            r.submit_hud_rect(x, y, bw, bt, accent);
            r.submit_hud_rect(x + w - bw, y, bw, bt, accent);
            r.submit_hud_rect(x, y + h - bt, bw, bt, ui::fade(accent, 0.65));
            r.submit_hud_rect(x + w - bw, y + h - bt, bw, bt, ui::fade(accent, 0.65));
            if alert > 0 {
                r.submit_hud_rect(x + 0.003, y, w - 0.006, 0.0034, ui::fade(accent, 0.45 + 0.55 * pulse));
            } else if selected || hover {
                r.submit_hud_rect(x + 0.003, y, w - 0.006, 0.0032, accent);
            }

            // Callsign badge top-left, live state pill top-right
            label.clear();
            if slot == 0 {
                let _ = write!(label, "{callsign}");
            } else {
                let _ = write!(label, "{:02}", slot);
            }
            ui::text(r, label.as_str(), x + 0.005, y + 0.007, 0.0125, accent);
            let state_col = if !up || state_txt == "BURN" {
                ui::fade(accent, 0.65 + 0.35 * pulse)
            } else if alert == 1 {
                alert_amber
            } else if state_txt == "RLD" {
                ui::hex(0x88D4FF, 0.95)
            } else {
                MIST
            };
            ui::right(r, state_txt, x + w - 0.005, y + 0.007, 0.0115, state_col);

            // Modeled procedural unit silhouette icon
            let icon_rect = [x + 0.004, y + 0.021, w - 0.008, h - 0.044];
            let icon_ink = if !up { ui::fade(CORAL, 0.85) } else { WHITE };
            draw_unit_icon(r, icon_rect, icon, icon_ink, accent);

            // Role tag just above segmented HP bar
            ui::center(r, role_txt, x + w * 0.5, y + h - 0.024, 0.0115, if selected { WHITE } else { MIST });

            // 4-segment diegetic health bar along card bottom
            let hp_col = if !up || hp_ratio <= 0.30 {
                CORAL
            } else if hp_ratio <= 0.60 {
                ui::hex(0xFFCA66, 1.0)
            } else if selected {
                LIME
            } else {
                ui::GREEN
            };
            draw_card_hp_bar(r, [x + 0.005, y + h - 0.0095, w - 0.010, 0.0048], hp_ratio, hp_col);

            // Hover telemetry bar + diegetic world-space callsign tether over the 3D soldier
            if hover {
                label.clear();
                let _ = write!(
                    label,
                    "{}  /  {detail_hp:.0} HP  /  {detail_posture}  /  {detail_roe}",
                    if slot == 0 { "COMMANDER" } else { role_txt }
                );
                ui::notice(r, label.as_str(), if total > 7 { 0.655 } else { 0.745 }, 0.016, WHITE);
            }
            if up && (hover || (command && selected)) {
                if let Some(pos) = self.camera.world_to_screen01(world_head) {
                    if (0.10..0.82).contains(&pos.y) && (0.02..0.98).contains(&pos.x) {
                        let d = 0.028;
                        let badge = [pos.x - 0.5 * d / aspect, pos.y - d - 0.006, d / aspect, d];
                        r.submit_hud_glow(badge, 0.012, ui::fade(accent, 0.38));
                        r.submit_hud_round(
                            badge,
                            d * 0.5,
                            if hover { LIME } else { ui::hex(0x0A131A, 0.92) },
                            if hover { LIME } else { ui::hex(0x060B10, 0.96) },
                        );
                        label.clear();
                        if slot == 0 {
                            let _ = write!(label, "HQ");
                        } else {
                            let _ = write!(label, "{slot}");
                        }
                        ui::center(
                            r,
                            label.as_str(),
                            pos.x,
                            pos.y - d + 0.001,
                            0.0135,
                            if hover { ui::DARK } else { accent },
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn roster_targets_match_the_visible_slots() {
    for command in [false, true] {
        for n in 1..=12 {
            for i in 0..n {
                let [x, y, w, h] = soldier(i, n, command);
                assert!(x > 0.18 && x + w < 0.82, "slot {i}/{n} out of horizontal bounds: {x}..{}", x + w);
                if command {
                    assert!(y + h < action(0)[1], "slot {i}/{n} overlaps command orders");
                }
                for p in [
                    Vec2::new(x + w * 0.5, y + h * 0.5),
                    Vec2::new(x + w + 0.001, y + h * 0.5),
                ] {
                    let hit = (0..n).find(|&j| contains(soldier(j, n, command), p));
                    assert_eq!(hit, if p.x < x + w { Some(i) } else { None });
                }
            }
        }
    }
}
