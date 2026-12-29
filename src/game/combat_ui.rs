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

const ORDERS: [(KeyCode, &str, &str); 6] = [
    (KeyCode::F1, "F1", "ALL"),
    (KeyCode::F2, "F2", "CLEAR"),
    (KeyCode::F3, "F3", "REGROUP"),
    (KeyCode::KeyH, "H", "HOLD"),
    (KeyCode::KeyT, "T", "AIM"),
    (KeyCode::KeyR, "R", "FIRE RULES"),
];

fn action(i: usize) -> Rect {
    [0.207 + i as f32 * 0.098, 0.936, 0.096, 0.054]
}

fn soldier(i: usize, n: usize) -> Rect {
    let columns = n.min(6);
    let row = i / columns;
    let count = (n - row * columns).min(columns);
    let step = (0.584 / columns as f32).min(0.131);
    [
        0.5 + ((i % columns) as f32 - count as f32 * 0.5) * step + 0.002,
        0.852 - if n > 6 && row == 0 { 0.081 } else { 0.0 },
        step - 0.004,
        0.074,
    ]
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
    r.submit_hud_icon(Icon::Heart, [x, 0.037, 0.022 / a, 0.022], color);
    ui::text(r, t.as_str(), x + 0.032 / a, 0.029, h, WHITE);
    let from = x + 0.116 / a;
    let width = x + w - from;
    for i in 0..5 {
        let step = width / 5.0;
        let full = step - 0.003 / a;
        let pos = from + i as f32 * step;
        r.submit_hud_rect(pos, 0.036, full, 0.011, ui::fade(WHITE, 0.24));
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
    let weapon_w = if command && !wrist { w.min(0.172) } else { w };
    let projection = display.projection(chest, weapon_w);
    let top = if wrist { y + 0.047 } else { 0.864 };
    let origin = projection.unwrap_or(Vec2::new(x, top));
    let (left, top) = (origin.x, origin.y);
    if projection.is_some() {
        edge(r, [left - 0.01, top - 0.01, weapon_w + 0.065, 0.136], 0.93, false);
        r.submit_hud_rect(left - 0.021, top + 0.033, 0.016, 0.002, ui::CYAN);
    } else {
        edge(
            r,
            [0.0, top - 0.012, weapon_w + if command { 0.035 } else { 0.10 }, 0.148],
            if wrist { 0.92 } else { 0.63 },
            false,
        );
    }
    let few = p.ammo <= (p.max_ammo / 5).max(3).min(p.max_ammo);
    let ammo = if few { CORAL } else { WHITE };
    let stat = p.inventory.active_stats();
    ui::text_in(r, stat.name, left, top, weapon_w, 0.019, LIME);
    t.clear();
    let _ = write!(t, "{:02}", p.ammo);
    ui::text_in(r, t.as_str(), left, top + 0.029, weapon_w * 0.42, 0.049, ammo);
    let used = ui::width(r, t.as_str(), 0.049).min(weapon_w * 0.42);
    t.clear();
    let _ = write!(t, "/ {}", p.max_ammo);
    ui::text_in(
        r,
        t.as_str(),
        left + used + 0.005,
        top + 0.055,
        weapon_w * 0.29,
        0.021,
        MIST,
    );
    t.clear();
    let _ = write!(t, "{} MAG", p.inventory.mags());
    ui::right(r, t.as_str(), left + weapon_w, top + 0.057, 0.015, WHITE);
    ui::right(
        r,
        p.fire_mode.label(),
        left + weapon_w,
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
    ui::bar(r, [left, top + 0.087, weapon_w, 0.005], fill, ink);
    t.clear();
    let kind = match p.ready {
        ItemKind::Smoke => "SMOKE",
        ItemKind::Stun => "STUN",
        _ => "FRAG",
    };
    let _ = write!(t, "G   {kind}  {}", p.inventory.pack.count(p.ready));
    ui::text_in(r, t.as_str(), left, top + 0.103, weapon_w * 0.54, 0.015, WHITE);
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
        left + weapon_w,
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

    pub(super) fn clicked_unit(&self) -> Option<usize> {
        let n = self.allies.allies.len().min(12);
        (0..n).find(|&i| contains(soldier(i, n), self.ops_pointer()))
    }

    pub(super) fn operations(&self, r: &mut Renderer) {
        let command = self.camera.is_command();
        let help = self.input.is_key_down(KeyCode::F6);
        let aiming = self.camera.is_fps() && self.player.sights > 0.45;
        if command {
            self.draw_command_strip(r, help);
        } else if !aiming
            && !self.suit.on
            && self.vehicles.driving.is_none()
            && self.cabin.is_none()
            && !self.works.active
        {
            let list: &[(&str, &str)] = if self.allies.count() > 0 {
                &[
                    ("J", "ORDERS"),
                    ("V", "COMMAND"),
                    ("I", "PACK"),
                    ("F6", "HOLD FOR KEYS"),
                ]
            } else {
                &[
                    ("C", "VIEW"),
                    ("B", "ARMORY"),
                    ("I", "PACK"),
                    ("F6", "HOLD FOR KEYS"),
                ]
            };
            ui::keys_centered(r, list, 0.5, 0.954, 0.016);
        }
        if help {
            let rows: &[(&str, &str)] = if command {
                &[
                    ("LMB / SHIFT", "SELECT / ADD"),
                    ("RMB / TWICE", "MOVE / RUN"),
                    ("SHIFT + RMB", "QUEUE MOVE"),
                    ("ALT + RMB", "ADVANCE"),
                    ("CTRL + 1-5", "SAVE GROUP"),
                    ("ENTER", "TAKE CONTROL"),
                    ("F", "TRACK"),
                    ("M", "VIEW CONES"),
                    ("X / Z", "STANCE"),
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
                    ("G / F", "GRENADE / MELEE"),
                    ("X / Z", "STANCE"),
                    ("U", "STEALTH"),
                    ("F8", "CYCLE HUD"),
                ]
            };
            ui::panel(r, [0.282, 0.183, 0.436, 0.525]);
            ui::text(r, "CONTROLS", 0.308, 0.215, 0.027, LIME);
            ui::right(r, "RELEASE F6", 0.692, 0.222, 0.016, MIST);
            for (i, &(key, label)) in rows.iter().enumerate() {
                let y = 0.274 + i as f32 * 0.041;
                ui::text_in(r, key, 0.308, y, 0.146, 0.017, ui::CYAN);
                ui::text_in(r, label, 0.47, y, 0.22, 0.018, WHITE);
            }
        }
    }

    fn draw_command_strip(&self, r: &mut Renderer, help: bool) {
        let n = self.allies.allies.len().min(12);
        let mouse = self.ops_pointer();
        let mut label = StackText::<64>::new();
        let mode = if self.tracking { "TRACKING" } else { "COMMAND" };
        let _ = write!(
            label,
            "{mode}     /     {} SELECTED",
            self.allies.selected_count() + self.player_selected as u32
        );
        ui::center(r, label.as_str(), 0.5, 0.087, 0.017, LIME);
        let y = match n {
            0 => 0.89,
            1..=6 => 0.81,
            _ => 0.73,
        };
        ui::keys_centered(
            r,
            &[("RMB", "MOVE"), ("V", "EXIT"), ("F6", "HOLD FOR KEYS")],
            0.5,
            y,
            0.015,
        );
        for (i, a) in self.allies.allies.iter().take(n).enumerate() {
            let rect @ [x, y, w, h] = soldier(i, n);
            let hover = contains(rect, mouse);
            let up = a.is_up();
            let accent = if !up {
                CORAL
            } else if a.selected {
                LIME
            } else {
                ui::CYAN
            };
            let role = match a.role {
                Role::Rifleman => "RIFLE",
                Role::Smg => "SMG",
                Role::Gunner => "GUNNER",
                Role::Medic => "MEDIC",
            };
            let state = if !up {
                "DOWN"
            } else if a.reload > 0.0 {
                "RELOAD"
            } else if a.brain.supporting {
                "SUPPORT"
            } else if a.brain.hold {
                "HOLD"
            } else if a.brain.goal == Goal::Advance {
                "ADVANCE"
            } else if a.sights > 0.5 {
                "AIM"
            } else if a.brain.goal == Goal::Cover {
                "COVER"
            } else {
                "HIP"
            };
            let shade = if hover {
                0x374858
            } else if a.selected {
                0x26382F
            } else {
                0x121C25
            };
            r.submit_hud_rect(x, y, w, h, ui::hex(shade, 0.94));
            if a.selected || hover {
                r.submit_hud_rect(x, y, w, 0.004, accent);
            }
            label.clear();
            let _ = write!(label, "{:02}  {role}", i + 1);
            ui::text_in(
                r,
                label.as_str(),
                x + 0.006,
                y + 0.012,
                w - 0.022,
                0.016,
                accent,
            );
            if a.selected {
                r.submit_hud_icon(
                    Icon::Check,
                    [x + w - 0.017, y + 0.011, 0.015 / r.hud_aspect(), 0.015],
                    accent,
                );
            }
            label.clear();
            let _ = write!(label, "{state}   {}", a.roe.label());
            ui::text_in(
                r,
                label.as_str(),
                x + 0.006,
                y + 0.039,
                w - 0.012,
                0.014,
                WHITE,
            );
            ui::bar(
                r,
                [x + 0.006, y + h - 0.012, w - 0.012, 0.004],
                a.hp / a.max_hp.max(1.0),
                if a.hp <= 0.3 * a.max_hp {
                    CORAL
                } else {
                    accent
                },
            );
            if hover && !help {
                label.clear();
                let _ = write!(
                    label,
                    "{role}    /    {} HP    /    {}    /    {}",
                    a.hp.max(0.0).ceil(),
                    a.fire_posture.label(),
                    a.roe.label()
                );
                ui::notice(r, label.as_str(), 0.671, 0.017, WHITE);
            }
            if up && (a.selected || hover) {
                if let Some(pos) = self.camera.world_to_screen01(a.feet() + Vec3::Y * 2.13) {
                    if (0.14..0.73).contains(&pos.y) && (0.02..0.98).contains(&pos.x) {
                        let d = 0.031;
                        r.submit_hud_round(
                            [
                                pos.x - 0.5 * d / r.hud_aspect(),
                                pos.y - d,
                                d / r.hud_aspect(),
                                d,
                            ],
                            d * 0.5,
                            if hover { LIME } else { ui::DARK },
                            if hover { LIME } else { ui::DARK },
                        );
                        label.clear();
                        let _ = write!(label, "{}", i + 1);
                        ui::center(
                            r,
                            label.as_str(),
                            pos.x,
                            pos.y - 0.023,
                            0.015,
                            if hover { ui::DARK } else { accent },
                        );
                    }
                }
            }
        }
        for (i, &(_, key, name)) in ORDERS.iter().enumerate() {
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
}

#[test]
fn roster_targets_match_the_visible_slots() {
    let weapon_right = 0.024 + 0.172;
    assert!(weapon_right < action(0)[0]);
    for n in 1..=12 {
        for i in 0..n {
            let [x, y, w, h] = soldier(i, n);
            assert!(x > weapon_right && x > 0.20 && x + w < 0.80 && y + h < action(0)[1]);
            for p in [
                Vec2::new(x + w * 0.5, y + h * 0.5),
                Vec2::new(x + w + 0.001, y + h * 0.5),
            ] {
                let hit = (0..n).find(|&j| contains(soldier(j, n), p));
                assert_eq!(hit, if p.x < x + w { Some(i) } else { None });
            }
        }
    }
}
