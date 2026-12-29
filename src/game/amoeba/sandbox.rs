//! `amoeba ...` commands of the sandbox console.

use super::*;
use super::avatar::{deep, stand, BED_GAP, SURFACE};
use crate::game::Game;

const USAGE: &str = "amoeba info|skip|seek S|biomass N|nest [X Z]|abduct [I]|wallmode|spawn leaper|abductor|spitter|brute|possess [I]|mutate|alert N|stage 1-4|phase 0-4
  frame ANGLE HEIGHT DISTANCE|off | view first|third|rts | rts on|off | layer surface|nest | menu on|off | focus X Z [ZOOM YAW] | look YAW PITCH
  drive alpha|unit N|host N | goto X Z [Y] | dive Y | break [R] | corpse farmer|civilian|police|soldier|flamer|dog|cow|leaper|abductor|spitter|brute [X Z]
  select all|none|alpha|hosts|leaper|abductor|spitter|brute | order move X Z|attack [I]|capture [I]|eat|dig X Z|regroup|stop";

fn strain(name: Option<&str>) -> Option<UnitKind> {
    Some(match name? {
        "leaper" => UnitKind::Leaper,
        "abductor" => UnitKind::Abductor,
        "spitter" => UnitKind::Spitter,
        "brute" => UnitKind::Brute,
        _ => return None,
    })
}

fn dead(name: Option<&str>) -> Option<CorpseKind> {
    Some(match name? {
        "farmer" => CorpseKind::Human(HumanRole::Farmer, 1),
        "civilian" => CorpseKind::Human(HumanRole::Civilian, 1),
        "police" => CorpseKind::Human(HumanRole::Police, 2),
        "soldier" => CorpseKind::Human(HumanRole::Soldier, 1),
        "flamer" => CorpseKind::Human(HumanRole::Flamer, 1),
        "dog" => CorpseKind::Animal(WildlifeKind::Dog),
        "cow" => CorpseKind::Animal(WildlifeKind::Cow),
        other => CorpseKind::Unit(strain(Some(other))?),
    })
}

/// Runs `parts`, whose first word is `amoeba`.
pub fn run(game: &mut Game, parts: &[&str]) {
    let num = |i: usize| parts.get(i).and_then(|v| v.parse::<f32>().ok());
    let on = |i: usize| parts.get(i).map_or(true, |v| *v != "off");
    let word = |i: usize| parts.get(i).copied();
    let spot = |i: usize| Some(Vec2::new(num(i)?, num(i + 1)?));
    let g = &mut game.amoeba;
    let here = g.surface_actor_pos();
    match word(1) {
        Some("info") => {
            let at = g.controlled_world_pos();
            println!(
                "[console] amoeba active={} intro={:?} stage={} phase={:?} hp={:.0} biomass={:.1} alert={:.1} nest={} tunnels={} wall={} units={} infected={} alive_humans={} corpses={} layer={:?} view={} body={:?} at=({:.1} {:.1} {:.1}) swimming={} selected={} act={:?} outcome={:?}",
                g.active, g.intro, g.stage, g.phase, g.hp, g.biomass, g.alert, g.nest_built, g.tunnels.len(), g.wall_victims(), g.alive_units(), g.infected_humans(),
                g.alive_humans(), g.corpses.len(), g.layer, if g.rts { "Command" } else if g.view == View::First { "First" } else { "Third" }, g.body(), at.x, at.y, at.z,
                g.swimming(), g.selected_count(), g.act(), g.outcome,
            );
        }
        Some("skip") => {
            g.skip_intro();
            game.ordnance.clear();
        }
        Some("seek") => if let Some(s) = num(2) {
            (g.intro, g.impact_done) = (Some(s.max(0.0)), false);
        },
        Some("biomass") => if let Some(n) = num(2) {
            g.biomass = n;
            g.total_biomass = g.total_biomass.max(n);
            g.dna = Dna { aquatic: true, frog: true, insect: true, flora: true, beast: true, ..g.dna };
        },
        Some("nest") => {
            let at = spot(2).unwrap_or(g.pos);
            g.dig_tunnel(at, &mut game.sound);
        }
        Some("abduct") => {
            g.cocoon_on_wall(num(2).unwrap_or(0.0) as usize, &mut game.sound);
        }
        Some("wallmode") => g.cycle_wall_mode(),
        Some("spawn") => {
            g.spawn_unit(strain(word(2)).unwrap_or(UnitKind::Leaper), &mut game.sound);
        }
        Some("possess") => {
            let i = num(2).unwrap_or(0.0) as usize;
            if i < g.humans.len() {
                g.humans[i].state = HumanState::Infected { covert: true, mutated: false, selected: true, order: None };
                g.humans[i].hp = g.humans[i].host_max();
                g.dna.human = true;
                g.take(Body::Host(i));
            }
        }
        Some("mutate") => if let Body::Host(i) = g.body() {
            g.humans[i].state = HumanState::Infected { covert: false, mutated: true, selected: true, order: None };
            g.humans[i].hp = g.humans[i].host_max();
        },
        Some("alert") => if let Some(v) = num(2) {
            g.alert = v.clamp(0.0, 100.0);
        },
        Some("stage") => if let Some(v) = num(2) {
            g.stage = v.clamp(1.0, 4.0) as u8;
            g.max_hp = [90.0, 145.0, 230.0, 340.0][g.stage as usize - 1];
            g.hp = g.max_hp;
        },
        Some("phase") => if let Some(v) = num(2) {
            g.set_phase([Phase::Origin, Phase::Nest, Phase::Contagion, Phase::Lockdown, Phase::War][(v.max(0.0) as usize).min(4)]);
        },
        Some("rts") => g.set_command(on(2)),
        Some("frame") => g.framed = match (num(2), num(3), num(4)) {
            (Some(a), Some(h), Some(d)) => Some([a.to_radians(), h, d]),
            _ => None,
        },
        Some("menu") => g.menu_open = on(2),
        Some("view") => match word(2) {
            Some("rts") => g.set_command(true),
            v => {
                g.view = if v == Some("first") { View::First } else { View::Third };
                g.set_command(false);
            }
        },
        Some("layer") => g.go_to(if word(2) == Some("nest") { Layer::Nest } else { Layer::Surface }),
        Some("focus") => if let Some(p) = spot(2) {
            g.set_command(true);
            g.rts_focus = p;
            g.rts_zoom = num(4).unwrap_or(g.rts_zoom);
            g.rts_yaw = num(5).unwrap_or(g.rts_yaw);
        },
        Some("look") => {
            game.camera.fps_yaw = num(2).unwrap_or(0.0);
            game.camera.fps_pitch = num(3).unwrap_or(-0.28);
            (g.yaw, g.fresh_look) = (game.camera.fps_yaw, false);
        }
        Some("drive") => {
            let i = num(3).unwrap_or(0.0) as usize;
            let body = match word(2) {
                Some("unit") if g.units.get(i).is_some_and(|u| u.alive) => Body::Unit(i),
                Some("host") if g.humans.get(i).is_some_and(|h| matches!(h.state, HumanState::Infected { .. })) => Body::Host(i),
                Some("alpha") => Body::Alpha,
                _ => return println!("[console] nobody of ours there"),
            };
            g.rts = false;
            g.take(body);
        }
        Some("goto") => if let Some(p) = spot(2) {
            let y = stand(&game.world, p, num(4).unwrap_or(0.0), 10.0);
            let y = if deep(p) { SURFACE } else { y };
            match g.body() {
                Body::Alpha => (g.pos, g.feet, g.swim_y) = (p, y, y),
                Body::Unit(i) => (g.units[i].pos, g.units[i].y) = (p, y),
                Body::Host(i) => (g.humans[i].pos, g.humans[i].y) = (p, y),
            }
            g.vel = Vec2::ZERO;
            g.fresh_view = true;
        },
        Some("dive") => if deep(here) {
            let bed = amoeba_height(here.x, here.y) + BED_GAP;
            let y = num(2).unwrap_or(-3.0).clamp(bed.min(SURFACE), SURFACE);
            match g.body() {
                Body::Alpha => (g.feet, g.swim_y) = (y, y),
                Body::Unit(i) => g.units[i].y = y,
                Body::Host(_) => {}
            }
            g.fresh_view = true;
        } else {
            println!("[console] not over deep water");
        },
        Some("break") => {
            let at = g.controlled_world_pos() + Vec3::Y;
            g.knock(Knock::Blow { at, radius: num(2).unwrap_or(4.0) });
        }
        Some("corpse") => match dead(word(2)) {
            Some(kind) => {
                let p = spot(3).unwrap_or(here + Vec2::new(1.5, 0.0));
                g.leave_corpse(kind, Vec3::new(p.x, stand(&game.world, p, 0.0, 10.0), p.y), 0.6);
            }
            None => println!("[console] usage: {USAGE}"),
        },
        Some("select") => match word(2) {
            Some("none") => g.select_all(false),
            Some("alpha") => g.select(Body::Alpha, true),
            Some("hosts") => g.select_like(Body::Host(0)),
            w => match strain(w) {
                Some(kind) => for u in &mut g.units {
                    u.selected |= u.alive && u.kind == kind;
                },
                None => g.select_all(true),
            },
        },
        Some("order") => {
            let from = if g.rts { g.rts_focus } else { here };
            let closest = (0..g.humans.len()).filter(|&i| g.humans[i].state == HumanState::Alive)
                .min_by(|&a, &b| g.humans[a].pos.distance(from).total_cmp(&g.humans[b].pos.distance(from)));
            let person = num(3).map(|v| v as usize).filter(|&i| i < g.humans.len()).or(closest);
            let order = match word(2) {
                Some("move") => spot(3).map(Order::Move),
                Some("dig") => spot(3).map(Order::Dig),
                Some("attack") => person.map(Order::Attack),
                Some("capture") => person.map(Order::Capture),
                Some("eat") => g.corpses.iter().min_by(|a, b| Vec2::new(a.pos.x, a.pos.z).distance(from).total_cmp(&Vec2::new(b.pos.x, b.pos.z).distance(from))).map(|c| Order::Eat(c.id)),
                Some("regroup") => Some(Order::Move(g.pos)),
                Some("stop") => None,
                _ => return println!("[console] usage: {USAGE}"),
            };
            let n = g.command_selected(order);
            println!("[console] order {order:?} to {n}");
        }
        _ => println!("[console] usage: {USAGE}"),
    }
}
