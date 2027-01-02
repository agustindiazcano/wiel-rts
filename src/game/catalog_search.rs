//! Unified semantic keyword search index for placeable editor assets (`custom::KINDS` and
//! `editor::palette::all()`). Used by the editor UI search bar, `agent_link`, and sandbox console.

use crate::game::allies::Role;
use crate::game::build::Role as Works;
use crate::game::crafted;
use crate::game::custom::{Blaze, CivilianModel, CivilianMotion, Kind, What, KINDS};
use crate::game::editor::palette;
use crate::game::items::ItemKind;
use crate::game::models::town::Kind as House;
use crate::game::vehicles::VehicleKind;
use crate::game::weapons::WeaponKind;
use crate::game::world::Kit;
use crate::game::zombie::ZombieKind;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub kind: &'static str,
    pub tab: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub keywords: Vec<&'static str>,
    pub tags: Vec<&'static str>,
}

fn push_unique(dst: &mut Vec<&'static str>, items: &[&'static str]) {
    for &item in items {
        if !dst.iter().any(|existing| existing.eq_ignore_ascii_case(item)) {
            dst.push(item);
        }
    }
}

/// Builds the full semantic catalog across all `custom::KINDS` and all `editor::palette` kits.
pub fn build_catalog() -> Vec<CatalogEntry> {
    let mut entries = Vec::with_capacity(KINDS.len() + 128);

    for k in &KINDS {
        entries.push(entry_from_kind(k));
    }

    for page_idx in 0..palette::PAGE_COUNT {
        let (group, kits) = palette::page(page_idx);
        for kit in kits {
            entries.push(entry_from_kit(group, kit));
        }
    }

    for kit in crafted::kits() {
        entries.push(entry_from_kit("MADE FOR THIS MAP", kit));
    }

    entries
}

/// Pretty-printed JSON of the entire placeable catalog.
pub fn catalog_json() -> String {
    serde_json::to_string_pretty(&build_catalog()).unwrap_or_else(|_| "[]".to_string())
}

/// Case-insensitive multi-token semantic search with optional tag filter and relevance ranking.
///
/// Ranking priority: exact id/label > prefix match > label/id contains > keyword/tag/group match.
pub fn search(query: &str, tag_filter: Option<&str>, limit: usize) -> Vec<CatalogEntry> {
    let catalog = build_catalog();
    let tag_filter = tag_filter.map(str::trim).filter(|t| !t.is_empty());
    let q_clean = query.trim().to_ascii_lowercase();
    let tokens: Vec<String> = q_clean
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect();

    let mut scored: Vec<(u32, CatalogEntry)> = catalog
        .into_iter()
        .filter(|entry| match tag_filter {
            None => true,
            Some(tag) => {
                entry.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
                    || entry.tab.eq_ignore_ascii_case(tag)
                    || entry.kind.eq_ignore_ascii_case(tag)
            }
        })
        .filter_map(|entry| {
            if tokens.is_empty() {
                return Some((1, entry));
            }
            let score = score_entry(&entry, &q_clean, &tokens)?;
            Some((score, entry))
        })
        .collect();

    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.label.cmp(b.1.label))
            .then_with(|| a.1.id.cmp(b.1.id))
    });

    scored.truncate(limit);
    scored.into_iter().map(|(_, entry)| entry).collect()
}

fn score_entry(entry: &CatalogEntry, full_query: &str, tokens: &[String]) -> Option<u32> {
    let id_lo = entry.id.to_ascii_lowercase();
    let id_spaced = id_lo.replace('_', " ");
    let label_lo = entry.label.to_ascii_lowercase();
    let group_lo = entry.group.to_ascii_lowercase();
    let tab_lo = entry.tab.to_ascii_lowercase();
    let kind_lo = entry.kind.to_ascii_lowercase();

    let mut total: u32 = 0;

    // Full-query exact / prefix / contains bonuses.
    if id_lo == full_query || id_spaced == full_query || label_lo == full_query {
        total += 1000;
    } else if id_lo.starts_with(full_query)
        || id_spaced.starts_with(full_query)
        || label_lo.starts_with(full_query)
    {
        total += 500;
    } else if label_lo.contains(full_query)
        || id_lo.contains(full_query)
        || id_spaced.contains(full_query)
    {
        total += 300;
    } else if entry
        .keywords
        .iter()
        .any(|kw| kw.eq_ignore_ascii_case(full_query))
    {
        total += 260;
    } else if entry.tags.iter().any(|t| t.eq_ignore_ascii_case(full_query)) {
        total += 220;
    }

    // Multi-token AND matching: every token must match at least one field.
    for tok in tokens {
        let tok_score = score_token(
            tok,
            &id_lo,
            &id_spaced,
            &label_lo,
            &group_lo,
            &tab_lo,
            &kind_lo,
            &entry.keywords,
            &entry.tags,
        )?;
        total += tok_score;
    }

    Some(total)
}

#[allow(clippy::too_many_arguments)]
fn score_token(
    tok: &str,
    id_lo: &str,
    id_spaced: &str,
    label_lo: &str,
    group_lo: &str,
    tab_lo: &str,
    kind_lo: &str,
    keywords: &[&'static str],
    tags: &[&'static str],
) -> Option<u32> {
    let mut best: u32 = 0;

    // Exact id/label or exact word inside id/label.
    if id_lo == tok || label_lo == tok {
        best = best.max(240);
    } else if id_spaced.split_whitespace().any(|w| w == tok)
        || label_lo.split_whitespace().any(|w| w == tok)
    {
        best = best.max(210);
    } else if id_lo.starts_with(tok)
        || label_lo.starts_with(tok)
        || id_spaced.split_whitespace().any(|w| w.starts_with(tok))
        || label_lo.split_whitespace().any(|w| w.starts_with(tok))
    {
        best = best.max(160);
    } else if label_lo.contains(tok) || id_lo.contains(tok) {
        best = best.max(120);
    }

    // Keywords.
    for &kw in keywords {
        let kw_lo = kw.to_ascii_lowercase();
        if kw_lo == tok {
            best = best.max(100);
        } else if kw_lo.starts_with(tok) {
            best = best.max(75);
        } else if kw_lo.contains(tok) {
            best = best.max(55);
        }
    }

    // Tags.
    for &tag in tags {
        let tag_lo = tag.to_ascii_lowercase();
        if tag_lo == tok {
            best = best.max(90);
        } else if tag_lo.starts_with(tok) {
            best = best.max(65);
        } else if tag_lo.contains(tok) {
            best = best.max(45);
        }
    }

    // Group / tab / kind.
    if group_lo.contains(tok) {
        best = best.max(40);
    }
    if tab_lo == tok || kind_lo == tok {
        best = best.max(30);
    }

    (best > 0).then_some(best)
}

fn entry_from_kind(k: &Kind) -> CatalogEntry {
    let mut kw: Vec<&'static str> = Vec::new();
    let mut tags: Vec<&'static str> = Vec::new();

    let (tab, group): (&'static str, &'static str) = match k.what {
        What::Squad(role) => {
            push_unique(&mut tags, &["unit", "ally", "squad", "human", "soldier"]);
            push_unique(
                &mut kw,
                &[
                    "soldier", "ally", "squad", "marine", "troop", "friendly", "unit", "human",
                    "soldado", "aliado", "escuadron", "unidad",
                ],
            );
            match role {
                Role::Rifleman => push_unique(&mut kw, &["rifle", "assault", "infantry", "fusilero"]),
                Role::Smg => push_unique(&mut kw, &["smg", "submachine", "scout", "flanker", "subfusil"]),
                Role::Gunner => push_unique(&mut kw, &["gunner", "mg", "machinegun", "heavy", "support", "ametralladora"]),
                Role::Medic => {
                    push_unique(&mut tags, &["medical"]);
                    push_unique(&mut kw, &["medic", "doctor", "healer", "heal", "nurse", "medico", "curar"]);
                }
            }
            ("units", "YOUR SQUAD")
        }
        What::Civilian(model, motion) => {
            push_unique(&mut tags, &["unit", "civilian", "human", "neutral"]);
            push_unique(
                &mut kw,
                &[
                    "civilian", "person", "pedestrian", "npc", "human", "citizen", "people",
                    "civil", "persona", "peaton", "ciudadano",
                ],
            );
            match model {
                CivilianModel::Man => push_unique(&mut kw, &["man", "male", "guy", "hombre"]),
                CivilianModel::Woman => push_unique(&mut kw, &["woman", "female", "lady", "mujer"]),
            }
            match motion {
                CivilianMotion::Idle => push_unique(&mut kw, &["idle", "standing", "still", "quieto"]),
                CivilianMotion::Walk => push_unique(&mut kw, &["walk", "walking", "stroll", "caminando"]),
                CivilianMotion::Run => push_unique(&mut kw, &["run", "running", "flee", "sprint", "corriendo"]),
            }
            ("units", "CIVILIANS")
        }
        What::Ride(v) => {
            push_unique(&mut tags, &["unit", "vehicle", "drivable"]);
            push_unique(&mut kw, &["vehicle", "ride", "drive", "transport", "vehiculo", "transporte"]);
            match v {
                VehicleKind::BlackHawk => {
                    push_unique(&mut tags, &["aircraft", "air"]);
                    push_unique(&mut kw, &["heli", "helicopter", "chopper", "aircraft", "air", "flying", "blackhawk", "helicoptero", "aereo"]);
                }
                VehicleKind::LittleBird => {
                    push_unique(&mut tags, &["aircraft", "air"]);
                    push_unique(&mut kw, &["heli", "helicopter", "chopper", "aircraft", "air", "flying", "bird", "scout", "helicoptero", "aereo"]);
                }
                VehicleKind::Boat => {
                    push_unique(&mut tags, &["water", "naval"]);
                    push_unique(&mut kw, &["boat", "ship", "water", "naval", "sea", "craft", "barco", "lancha", "bote"]);
                }
                VehicleKind::JetSki => {
                    push_unique(&mut tags, &["water", "naval"]);
                    push_unique(&mut kw, &["jetski", "jet ski", "watercraft", "moto de agua", "boat", "sea", "water", "wave", "lancha"]);
                }
                VehicleKind::Humvee => {
                    push_unique(&mut tags, &["car", "military"]);
                    push_unique(&mut kw, &["car", "truck", "jeep", "hummer", "4x4", "military", "coche", "auto", "camioneta"]);
                }
                VehicleKind::Motorcycle => {
                    push_unique(&mut tags, &["bike"]);
                    push_unique(&mut kw, &["moto", "motorcycle", "bike", "motorbike", "motocicleta"]);
                }
                VehicleKind::Rover => {
                    push_unique(&mut tags, &["car"]);
                    push_unique(&mut kw, &["rover", "buggy", "car", "scout", "jeep", "coche", "auto"]);
                }
                VehicleKind::Apc => {
                    push_unique(&mut tags, &["armor", "military"]);
                    push_unique(&mut kw, &["apc", "armored", "ifv", "truck", "tank", "military", "blindado", "camion"]);
                }
                VehicleKind::Tank | VehicleKind::MediumTank => {
                    push_unique(&mut tags, &["armor", "military"]);
                    push_unique(&mut kw, &["tank", "armor", "armored", "sherman", "heavy", "military", "tanque", "blindado"]);
                }
                VehicleKind::Osprey | VehicleKind::Dropship => {
                    push_unique(&mut tags, &["aircraft", "air"]);
                    push_unique(&mut kw, &["aircraft", "dropship", "heli", "air", "flying", "nave", "aereo"]);
                }
                _ => {
                    push_unique(&mut tags, &["car"]);
                    push_unique(&mut kw, &["car", "truck", "auto", "coche", "camion"]);
                }
            }
            ("units", "VEHICLES")
        }
        What::Guard => {
            push_unique(&mut tags, &["unit", "enemy", "human", "soldier"]);
            push_unique(&mut kw, &["guard", "sentry", "soldier", "enemy", "hostile", "human", "guardia", "soldado", "enemigo"]);
            ("units", "ENEMIES")
        }
        What::Foe(z) => {
            let group = enrich_zombie(z, false, &mut kw, &mut tags);
            ("units", group)
        }
        What::Xeno(z) => {
            let group = enrich_zombie(z, true, &mut kw, &mut tags);
            ("units", group)
        }
        What::Nest(z) => {
            push_unique(&mut tags, &["unit", "enemy", "spawner", "nest"]);
            push_unique(&mut kw, &["nest", "spawner", "spawn", "hive", "nido", "generador"]);
            let _ = enrich_zombie(z, false, &mut kw, &mut tags);
            ("units", "NESTS")
        }
        What::Entry | What::Goal => {
            push_unique(&mut tags, &["unit", "mission", "marker"]);
            if matches!(k.what, What::Entry) {
                push_unique(&mut kw, &["wave", "entry", "spawn", "spawner", "enemy", "oleada", "entrada"]);
            } else {
                push_unique(&mut kw, &["goal", "objective", "target", "mission", "waypoint", "extract", "objetivo", "meta"]);
            }
            ("units", "WAVES AND MISSION")
        }
        What::Blaze(b) => {
            push_unique(&mut tags, &["effect", "hazard", "light"]);
            push_unique(&mut kw, &["effect", "hazard", "efecto"]);
            match b {
                Blaze::Fire | Blaze::Big => {
                    push_unique(&mut tags, &["fire"]);
                    push_unique(&mut kw, &["fire", "flame", "burn", "blaze", "bonfire", "light", "fuego", "llama", "incendio"]);
                }
                Blaze::Smoke => {
                    push_unique(&mut tags, &["smoke"]);
                    push_unique(&mut kw, &["smoke", "plume", "cloud", "fog", "humo"]);
                }
                Blaze::Steam => {
                    push_unique(&mut tags, &["steam"]);
                    push_unique(&mut kw, &["steam", "vapor", "mist", "vent", "vapor"]);
                }
            }
            ("objects", "FIRE AND SMOKE")
        }
        What::Lamp(_) => {
            push_unique(&mut tags, &["light", "lamp"]);
            push_unique(&mut kw, &["light", "lamp", "neon", "glow", "bulb", "lantern", "beacon", "luz", "lampara", "foco"]);
            ("objects", "LIGHTS")
        }
        What::Structure(w) => {
            push_unique(&mut tags, &["structure", "building", "defense"]);
            push_unique(&mut kw, &["structure", "build", "base", "defense", "fort", "estructura", "defensa"]);
            match w {
                Works::Wall | Works::Fence | Works::Wire | Works::Gate => {
                    push_unique(&mut kw, &["wall", "fence", "barrier", "gate", "perimeter", "muro", "valla", "puerta"]);
                }
                Works::Tower | Works::Bunker => {
                    push_unique(&mut kw, &["tower", "bunker", "fort", "pillbox", "watchtower", "torre", "bunker"]);
                }
                Works::Gun | Works::Cannon | Works::Flame | Works::Missile => {
                    push_unique(&mut tags, &["turret", "weapon"]);
                    push_unique(&mut kw, &["turret", "gun", "cannon", "sentry", "defense", "torreta", "canon"]);
                }
                Works::Lamp => {
                    push_unique(&mut tags, &["light"]);
                    push_unique(&mut kw, &["light", "lamp", "floodlight", "spotlight", "luz", "foco"]);
                }
                Works::Mine => {
                    push_unique(&mut tags, &["explosive"]);
                    push_unique(&mut kw, &["mine", "explosive", "trap", "mina", "trampa"]);
                }
                Works::Barracks | Works::Armory | Works::Infirmary | Works::Power => {
                    push_unique(&mut kw, &["building", "camp", "outpost", "facility", "edificio", "base"]);
                    if matches!(w, Works::Infirmary) {
                        push_unique(&mut tags, &["medical"]);
                        push_unique(&mut kw, &["hospital", "clinic", "medic", "heal", "enfermeria", "medico"]);
                    }
                    if matches!(w, Works::Power) {
                        push_unique(&mut kw, &["power", "generator", "electric", "energy", "generador", "energia"]);
                    }
                }
            }
            ("objects", "STRUCTURES")
        }
        What::Loose(item) => {
            push_unique(&mut tags, &["item", "pickup", "loot"]);
            push_unique(&mut kw, &["item", "pickup", "loot", "supply", "gear", "objeto", "suministro"]);
            match item {
                ItemKind::Medkit | ItemKind::Bandage | ItemKind::Adrenaline | ItemKind::Defibrillator => {
                    push_unique(&mut tags, &["medical"]);
                    push_unique(&mut kw, &["medical", "heal", "health", "medkit", "firstaid", "medico", "botiquin", "curar"]);
                }
                ItemKind::Ration => {
                    push_unique(&mut tags, &["food"]);
                    push_unique(&mut kw, &["food", "ration", "eat", "meal", "comida", "racion"]);
                }
                ItemKind::Grenade | ItemKind::Smoke | ItemKind::Stun => {
                    push_unique(&mut tags, &["weapon", "explosive"]);
                    push_unique(&mut kw, &["grenade", "explosive", "throwable", "tactical", "granada"]);
                }
                ItemKind::JerryCan => {
                    push_unique(&mut tags, &["hazard"]);
                    push_unique(&mut kw, &["fuel", "gas", "petrol", "can", "combustible", "gasolina"]);
                }
                ItemKind::Extinguisher => {
                    push_unique(&mut kw, &["fire", "extinguisher", "safety", "extintor"]);
                }
                ItemKind::Mag(_) => {
                    push_unique(&mut tags, &["ammo"]);
                    push_unique(&mut kw, &["ammo", "magazine", "bullets", "clip", "municion", "cargador"]);
                }
                ItemKind::Weapon(wk) => {
                    push_unique(&mut tags, &["weapon"]);
                    push_unique(&mut kw, &["weapon", "gun", "firearm", "arma", "pistola", "fusil"]);
                    match wk {
                        WeaponKind::AssaultRifle => push_unique(&mut kw, &["rifle", "assault", "carbine", "fusil"]),
                        WeaponKind::Shotgun => push_unique(&mut kw, &["shotgun", "escopeta"]),
                        WeaponKind::Sniper => push_unique(&mut kw, &["sniper", "longrange", "francotirador"]),
                        WeaponKind::M249 => push_unique(&mut kw, &["lmg", "machinegun", "heavy", "ametralladora"]),
                        WeaponKind::GrenadeLauncher => push_unique(&mut kw, &["launcher", "grenade", "explosive", "lanzagranadas"]),
                        WeaponKind::MissileLauncher => push_unique(&mut kw, &["rocket", "missile", "rpg", "at", "lanzamisiles", "cohete"]),
                        _ => {}
                    }
                }
                _ => {}
            }
            ("objects", "LOOSE ITEMS")
        }
        What::Building(house, _) => {
            push_unique(&mut tags, &["building", "enterable", "interior"]);
            push_unique(&mut kw, &["building", "house", "structure", "interior", "rooms", "edificio", "casa"]);
            let group = match house {
                House::Cabin0
                | House::Cabin1
                | House::Cabin2
                | House::Cabin3
                | House::Cabin4
                | House::Cabin5 => {
                    push_unique(&mut kw, &["cabin", "wood", "cottage", "forest", "country", "cabana", "madera"]);
                    "COUNTRY HOUSES"
                }
                House::Lodge0
                | House::Lodge1
                | House::Lodge2
                | House::Lodge3
                | House::Lodge4
                | House::Lodge5
                | House::Lodge6
                | House::Lodge7
                | House::Lodge8
                | House::Lodge9 => {
                    push_unique(&mut kw, &["lodge", "snow", "winter", "chalet", "house", "nieve", "cabana"]);
                    "COUNTRY HOUSES"
                }
                House::HouseA | House::HouseB => {
                    push_unique(&mut kw, &["house", "home", "residential", "suburb", "casa", "hogar"]);
                    "BUILDINGS WITH INSIDES"
                }
                House::Flats => {
                    push_unique(&mut kw, &["apartment", "flats", "tower", "residential", "apartamento", "piso"]);
                    "BUILDINGS WITH INSIDES"
                }
                House::Market => {
                    push_unique(&mut kw, &["shop", "store", "market", "supermarket", "groceries", "tienda", "mercado"]);
                    "BUILDINGS WITH INSIDES"
                }
                House::Police => {
                    push_unique(&mut kw, &["police", "station", "precinct", "law", "policia", "comisaria"]);
                    "BUILDINGS WITH INSIDES"
                }
                House::Hospital | House::Mercy => {
                    push_unique(&mut tags, &["medical"]);
                    push_unique(&mut kw, &["hospital", "clinic", "medical", "emergency", "mercy", "clinica", "medico"]);
                    "BUILDINGS WITH INSIDES"
                }
                House::Burger => {
                    push_unique(&mut kw, &["restaurant", "diner", "burger", "food", "cafe", "restaurante", "hamburguesa"]);
                    "BUILDINGS WITH INSIDES"
                }
                House::Station | House::Canopy => {
                    push_unique(&mut kw, &["gas", "fuel", "petrol", "station", "pump", "gasolinera", "combustible"]);
                    "BUILDINGS WITH INSIDES"
                }
                House::Shed | House::Barn => {
                    push_unique(&mut kw, &["farm", "barn", "shed", "rural", "storage", "granja", "granero", "cobertizo"]);
                    "BUILDINGS WITH INSIDES"
                }
                House::Church => {
                    push_unique(&mut kw, &["church", "chapel", "cathedral", "bell", "iglesia", "capilla"]);
                    "BUILDINGS WITH INSIDES"
                }
                House::Factory => {
                    push_unique(&mut kw, &["factory", "warehouse", "industrial", "plant", "fabrica", "almacen", "industrial"]);
                    "BUILDINGS WITH INSIDES"
                }
            };
            ("objects", group)
        }
        // Covers Start, Whirlpool, and any future variants (e.g. Animal) without breaking exhaustiveness.
        _ => {
            if k.name == "start" {
                push_unique(&mut tags, &["unit", "spawn", "player"]);
                push_unique(&mut kw, &["start", "spawn", "player", "inicio", "jugador"]);
                ("units", "YOUR SQUAD")
            } else if k.name == "whirlpool" {
                push_unique(&mut tags, &["water", "hazard", "terrain"]);
                push_unique(&mut kw, &["whirlpool", "vortex", "water", "sea", "remolino", "agua"]);
                ("terrain", "WHIRLPOOLS")
            } else {
                // Future animal / custom unit kinds.
                enrich_extra_kind(k.name, &mut kw, &mut tags);
                ("units", "ANIMALS")
            }
        }
    };

    CatalogEntry {
        id: k.name,
        kind: "unit",
        tab,
        group,
        label: k.label,
        keywords: kw,
        tags,
    }
}

fn enrich_zombie(
    z: ZombieKind,
    is_xeno: bool,
    kw: &mut Vec<&'static str>,
    tags: &mut Vec<&'static str>,
) -> &'static str {
    push_unique(tags, &["unit", "enemy", "hostile"]);
    push_unique(kw, &["enemy", "hostile", "foe", "enemigo", "hostil"]);
    if is_xeno {
        push_unique(tags, &["creature", "alien", "xeno"]);
        push_unique(kw, &["alien", "xeno", "xenomorph", "creature", "monster", "hive", "alienigena", "criatura"]);
        return "CREATURES";
    }
    match z {
        ZombieKind::Shambler | ZombieKind::Runner | ZombieKind::Brute => {
            push_unique(tags, &["zombie", "infected"]);
            push_unique(kw, &["zombie", "infected", "undead", "mutant", "zombi", "infectado"]);
            "ENEMIES"
        }
        ZombieKind::Soldier => {
            push_unique(tags, &["human", "soldier"]);
            push_unique(kw, &["soldier", "trooper", "rifleman", "mercenary", "human", "soldado", "enemigo"]);
            "ENEMIES"
        }
        ZombieKind::Raptor | ZombieKind::Rex => {
            push_unique(tags, &["creature", "dinosaur", "animal"]);
            push_unique(kw, &["dino", "dinosaur", "raptor", "trex", "prehistoric", "reptile", "beast", "creature", "dinosaurio", "criatura"]);
            "CREATURES"
        }
        ZombieKind::Squid => {
            push_unique(tags, &["creature", "alien"]);
            push_unique(kw, &["squid", "alien", "tentacle", "creature", "monster", "calamar", "alienigena"]);
            "CREATURES"
        }
        ZombieKind::Scarab | ZombieKind::Mantis | ZombieKind::Worm | ZombieKind::Tyrant | ZombieKind::Queen => {
            push_unique(tags, &["creature", "alien", "insect"]);
            push_unique(kw, &["alien", "bug", "insect", "creature", "monster", "hive", "boss", "insecto", "alienigena", "criatura"]);
            "CREATURES"
        }
        ZombieKind::Android | ZombieKind::Juggernaut | ZombieKind::Sentinel | ZombieKind::Walker => {
            push_unique(tags, &["machine", "robot"]);
            push_unique(kw, &["robot", "machine", "mech", "android", "cyborg", "drone", "maquina", "robot"]);
            "MACHINES"
        }
        _ => {
            push_unique(tags, &["creature"]);
            push_unique(kw, &["creature", "monster", "criatura"]);
            "CREATURES"
        }
    }
}

fn enrich_extra_kind(name: &str, kw: &mut Vec<&'static str>, tags: &mut Vec<&'static str>) {
    push_unique(tags, &["unit", "animal", "wildlife"]);
    push_unique(kw, &["animal", "wildlife", "creature", "nature", "fauna", "naturaleza"]);
    match name {
        "dog" => push_unique(kw, &["dog", "hound", "pet", "canine", "perro"]),
        "cow" => push_unique(kw, &["cow", "cattle", "farm", "livestock", "vaca"]),
        "horse" => push_unique(kw, &["horse", "steed", "farm", "caballo"]),
        "sheep" => push_unique(kw, &["sheep", "lamb", "farm", "oveja"]),
        "chicken" => push_unique(kw, &["chicken", "hen", "bird", "farm", "pollo", "gallina", "ave"]),
        "deer" => push_unique(kw, &["deer", "stag", "forest", "ciervo", "venado"]),
        "wolf" => push_unique(kw, &["wolf", "predator", "forest", "lobo"]),
        "bear" => push_unique(kw, &["bear", "predator", "forest", "oso"]),
        "squirrel" => push_unique(kw, &["squirrel", "rodent", "critter", "forest", "ardilla"]),
        "rat" => push_unique(kw, &["rat", "mouse", "rodent", "critter", "urban", "rata"]),
        "frog" => push_unique(kw, &["frog", "amphibian", "pond", "water", "rana"]),
        "crow" | "seagull" | "hawk" => {
            push_unique(tags, &["bird", "flying"]);
            push_unique(kw, &["bird", "flying", "flock", "wing", "ave", "pajaro"]);
        }
        "fish" | "fish_school" | "shark" => {
            push_unique(tags, &["water", "aquatic"]);
            push_unique(kw, &["fish", "aquatic", "water", "sea", "pez", "tiburon"]);
        }
        "drifter" | "skimmer" | "crawler" => {
            push_unique(tags, &["alien"]);
            push_unique(kw, &["alien", "fauna", "hive", "alienigena"]);
        }
        _ => {}
    }
}

fn entry_from_kit(group: &'static str, kit: &Kit) -> CatalogEntry {
    let mut kw: Vec<&'static str> = Vec::new();
    let mut tags: Vec<&'static str> = Vec::new();

    push_unique(&mut tags, &["prop", "object"]);

    match group {
        "COVER" => {
            push_unique(&mut tags, &["cover", "military"]);
            push_unique(&mut kw, &["cover", "prop", "tactical", "military", "cobertura"]);
        }
        "WALLS" => {
            push_unique(&mut tags, &["wall", "building"]);
            push_unique(&mut kw, &["wall", "barrier", "structure", "muro", "pared"]);
        }
        "NATURE" => {
            push_unique(&mut tags, &["nature", "foliage"]);
            push_unique(&mut kw, &["nature", "outdoor", "environment", "naturaleza"]);
        }
        "TREES AND BUSHES" => {
            push_unique(&mut tags, &["nature", "foliage", "tree"]);
            push_unique(&mut kw, &["nature", "tree", "forest", "woods", "plant", "bush", "foliage", "arbol", "bosque", "arbusto", "planta", "naturaleza"]);
        }
        "ROCKS" => {
            push_unique(&mut tags, &["nature", "rock"]);
            push_unique(&mut kw, &["nature", "rock", "stone", "boulder", "cliff", "roca", "piedra", "naturaleza"]);
        }
        "VEHICLES" | "CARS" => {
            push_unique(&mut tags, &["vehicle", "car", "urban"]);
            push_unique(&mut kw, &["vehicle", "car", "traffic", "auto", "coche", "vehiculo"]);
        }
        "STREET" | "STREET THINGS" => {
            push_unique(&mut tags, &["urban", "street"]);
            push_unique(&mut kw, &["street", "city", "urban", "road", "calle", "ciudad", "urbano"]);
        }
        "ARMY" => {
            push_unique(&mut tags, &["military"]);
            push_unique(&mut kw, &["army", "military", "base", "camp", "ejercito", "militar"]);
        }
        "ARMOR" => {
            push_unique(&mut tags, &["vehicle", "military", "armor"]);
            push_unique(&mut kw, &["tank", "armor", "military", "vehicle", "tanque", "blindado", "militar"]);
        }
        "DEFENSE" => {
            push_unique(&mut tags, &["defense", "military", "cover"]);
            push_unique(&mut kw, &["defense", "fortification", "checkpoint", "barrier", "wall", "defensa", "barrera"]);
        }
        "XENO PRIME" => {
            push_unique(&mut tags, &["alien", "xeno", "scifi"]);
            push_unique(&mut kw, &["alien", "xeno", "hive", "scifi", "egg", "alienigena", "colmena"]);
        }
        "BRIDGES" => {
            push_unique(&mut tags, &["bridge", "building", "water"]);
            push_unique(&mut kw, &["bridge", "crossing", "pier", "dock", "water", "puente", "muelle"]);
        }
        "FENCES" => {
            push_unique(&mut tags, &["fence", "wall"]);
            push_unique(&mut kw, &["fence", "wall", "gate", "perimeter", "valla", "cerca", "muro"]);
        }
        "LIVING ROOM" | "BEDROOM" | "KITCHEN AND BATH" | "WORK" => {
            push_unique(&mut tags, &["furniture", "interior"]);
            push_unique(&mut kw, &["furniture", "interior", "indoor", "room", "house", "mueble", "interior"]);
        }
        "SHOP" | "GOODS" => {
            push_unique(&mut tags, &["shop", "interior"]);
            push_unique(&mut kw, &["shop", "store", "market", "goods", "retail", "tienda", "mercado"]);
        }
        "FOOD" => {
            push_unique(&mut tags, &["food", "item"]);
            push_unique(&mut kw, &["food", "drink", "supply", "kitchen", "comida", "bebida"]);
        }
        "MADE FOR THIS MAP" => {
            push_unique(&mut tags, &["custom", "crafted"]);
            push_unique(&mut kw, &["custom", "crafted", "model", "personalizado"]);
        }
        _ => {}
    }

    // Specific per-kit semantic keywords and tags.
    match kit.name {
        "tree" | "dead_tree" | "jungle_tree" | "oak" | "birch" | "willow" => {
            push_unique(&mut tags, &["tree", "nature"]);
            push_unique(&mut kw, &["tree", "pine", "forest", "woods", "wood", "arbol", "pino", "bosque"]);
        }
        "palm" => {
            push_unique(&mut tags, &["tree", "nature"]);
            push_unique(&mut kw, &["palm", "tree", "beach", "tropical", "palmera", "arbol", "playa"]);
        }
        "fern" | "bush" | "flower_bush" | "reeds" => {
            push_unique(&mut tags, &["plant", "nature"]);
            push_unique(&mut kw, &["bush", "plant", "foliage", "grass", "shrub", "arbusto", "planta"]);
        }
        "rock" | "boulder" | "rock_slab" | "rock_spire" | "rock_pile" => {
            push_unique(&mut tags, &["rock", "nature"]);
            push_unique(&mut kw, &["rock", "stone", "boulder", "roca", "piedra"]);
        }
        "serac" => {
            push_unique(&mut tags, &["ice", "nature"]);
            push_unique(&mut kw, &["ice", "glacier", "snow", "frozen", "hielo", "nieve"]);
        }
        "street_lamp" | "lantern" => {
            push_unique(&mut tags, &["light", "lamp"]);
            push_unique(&mut kw, &["lamp", "light", "street", "lantern", "neon", "lampara", "luz", "farola"]);
        }
        "sedan" | "taxi" | "police_car" | "hatchback" | "suv" | "van" | "cruiser" | "cab" | "saloon" | "pickup" | "burnt_car" => {
            push_unique(&mut tags, &["vehicle", "car"]);
            push_unique(&mut kw, &["car", "auto", "vehicle", "coche", "vehiculo"]);
        }
        "bus" => {
            push_unique(&mut tags, &["vehicle"]);
            push_unique(&mut kw, &["bus", "transit", "coach", "vehicle", "autobus"]);
        }
        "ambulance" => {
            push_unique(&mut tags, &["vehicle", "medical"]);
            push_unique(&mut kw, &["ambulance", "medical", "hospital", "emergency", "ambulancia", "medico"]);
        }
        "fire_truck" => {
            push_unique(&mut tags, &["vehicle"]);
            push_unique(&mut kw, &["fire", "truck", "engine", "emergency", "bomberos", "camion"]);
        }
        "truck" | "cargo_truck" => {
            push_unique(&mut tags, &["vehicle", "truck"]);
            push_unique(&mut kw, &["truck", "cargo", "lorry", "vehicle", "camion"]);
        }
        "humvee" => {
            push_unique(&mut tags, &["vehicle", "car", "military"]);
            push_unique(&mut kw, &["humvee", "jeep", "car", "truck", "military", "coche", "militar"]);
        }
        "tank" | "medium_tank" | "tank_wreck" => {
            push_unique(&mut tags, &["vehicle", "armor"]);
            push_unique(&mut kw, &["tank", "armor", "wreck", "tanque", "blindado"]);
        }
        "dropship_prop" => {
            push_unique(&mut tags, &["aircraft", "scifi", "vehicle"]);
            push_unique(&mut kw, &["dropship", "ship", "spaceship", "aircraft", "heli", "nave", "aereo"]);
        }
        "hospital_bed" | "drip" | "med_container" => {
            push_unique(&mut tags, &["medical"]);
            push_unique(&mut kw, &["hospital", "medical", "clinic", "medic", "medico", "clinica"]);
        }
        "bridge_wood" | "bridge_stone" | "pier" => {
            push_unique(&mut tags, &["bridge", "building"]);
            push_unique(&mut kw, &["bridge", "pier", "dock", "crossing", "puente", "muelle"]);
        }
        "barrel" | "barrel_red" => {
            push_unique(&mut kw, &["barrel", "drum", "explosive", "fuel", "barril", "bidon"]);
        }
        "sandbag" | "bag_wall" | "loose_bags" => {
            push_unique(&mut kw, &["sandbag", "cover", "bunker", "defense", "sacos", "trinchera"]);
        }
        "crate" | "ammo_stack" => {
            push_unique(&mut kw, &["crate", "box", "cargo", "supply", "caja"]);
        }
        "container" => {
            push_unique(&mut kw, &["container", "shipping", "cargo", "box", "contenedor"]);
        }
        "potted_plant" | "broadleaf_plant" => {
            push_unique(&mut tags, &["nature", "plant"]);
            push_unique(&mut kw, &["plant", "pot", "leaf", "indoor", "planta"]);
        }
        _ => {}
    }

    CatalogEntry {
        id: kit.name,
        kind: "prefab",
        tab: "objects",
        group,
        label: kit.label,
        keywords: kw,
        tags,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_indexes_all_kinds_and_palette() {
        let catalog = build_catalog();
        for k in &KINDS {
            assert!(
                catalog.iter().any(|e| e.kind == "unit" && e.id == k.name),
                "missing kind {}",
                k.name
            );
        }
        for kit in palette::all() {
            assert!(
                catalog.iter().any(|e| e.kind == "prefab" && e.id == kit.name),
                "missing kit {}",
                kit.name
            );
        }
    }

    #[test]
    fn keyword_search_finds_semantic_matches() {
        let hosp = search("hospital", None, 20);
        assert!(!hosp.is_empty());
        assert_eq!(hosp[0].id, "hospital");
        assert!(hosp.iter().any(|e| e.id == "large_hospital"));

        let heli = search("heli", None, 20);
        assert!(heli.iter().any(|e| e.id == "black_hawk"));
        assert!(heli.iter().any(|e| e.id == "little_bird"));

        let trees = search("tree", None, 30);
        assert!(trees.iter().any(|e| e.id == "tree"));
        assert!(trees.iter().any(|e| e.id == "oak"));
        assert!(trees.iter().any(|e| e.id == "palm"));

        let zombies = search("zombie", None, 20);
        assert!(zombies.iter().any(|e| e.id == "shambler"));
        assert!(zombies.iter().any(|e| e.id == "runner"));

        // Spanish synonyms also match.
        let arbol = search("arbol", None, 20);
        assert!(arbol.iter().any(|e| e.id == "oak"));
        let tanque = search("tanque", None, 20);
        assert!(tanque.iter().any(|e| e.id == "tank"));
    }

    #[test]
    fn multi_token_and_tag_filtering() {
        let red_light = search("red light", None, 10);
        assert!(!red_light.is_empty());
        assert_eq!(red_light[0].id, "lamp_red");

        let vehicles = search("heli", Some("vehicle"), 10);
        assert!(vehicles.iter().any(|e| e.id == "black_hawk"));
        assert!(vehicles.iter().all(|e| e.tags.contains(&"vehicle")));

        let none = search("heli", Some("nature"), 10);
        assert!(none.is_empty());
    }

    #[test]
    fn catalog_json_is_valid_array() {
        let raw = catalog_json();
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");
        let arr = parsed.as_array().expect("JSON array");
        assert!(arr.len() >= KINDS.len());
        let first = &arr[0];
        assert!(first.get("id").is_some());
        assert!(first.get("kind").is_some());
        assert!(first.get("tab").is_some());
        assert!(first.get("group").is_some());
        assert!(first.get("label").is_some());
        assert!(first.get("keywords").is_some());
        assert!(first.get("tags").is_some());
    }
}
