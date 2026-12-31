//! Models that the editor can place. Sizes and colliders are the ones that the maps use.
use glam::Vec3;

use crate::game::crafted;
use crate::game::ids::MeshId;
use crate::game::models::catalog;
use crate::game::world::Kit;

const WHITE: [f32; 4] = [1.0; 4];

const fn solid(name: &'static str, label: &'static str, mesh: MeshId, scale: Vec3, color: [f32; 4], size: Vec3, stops_bullets: bool) -> Kit {
    Kit { name, label, mesh, scale, color, solid: Some(size), stops_bullets, bounds: None }
}

const fn tall(kit: Kit, mid: f32, radius: f32) -> Kit {
    Kit { bounds: Some((mid, radius)), ..kit }
}

/// Hides and stops nobody.
const fn plant(name: &'static str, label: &'static str, mesh: MeshId, up: f32, radius: f32) -> Kit {
    Kit { name, label, mesh, scale: Vec3::ONE, color: WHITE, solid: None, stops_bullets: false, bounds: Some((up, radius)) }
}

/// Something to walk on: it stops nobody.
const fn over(name: &'static str, label: &'static str, mesh: MeshId, radius: f32) -> Kit {
    Kit { name, label, mesh, scale: Vec3::ONE, color: WHITE, solid: None, stops_bullets: false, bounds: Some((-1.0, radius)) }
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const CAR: Vec3 = v(1.22, 1.22, 1.22);
const CAR_SIZE: Vec3 = v(2.26, 1.83, 5.49);
/// Cars of WALL STREET.
const STREET: Vec3 = v(1.10, 1.10, 1.10);
const STREET_SIZE: Vec3 = v(2.145, 1.705, 5.83);

const PAGES: [(&str, &[Kit]); 15] = [
    ("COVER", &[
        solid("sandbag", "SANDBAGS", MeshId::Sandbag, Vec3::ONE, WHITE, v(2.3, 1.0, 0.82), false),
        solid("crate", "CRATE", MeshId::Crate, Vec3::ONE, [0.80, 0.84, 0.66, 1.0], v(1.4, 1.2, 1.4), true),
        solid("barrel", "BARREL", MeshId::Barrel, v(0.68, 1.0, 0.68), [0.24, 0.33, 0.19, 1.0], v(0.68, 1.0, 0.68), true),
        solid("barrel_red", "RED BARREL", MeshId::Barrel, v(0.68, 1.0, 0.68), [0.52, 0.16, 0.12, 1.0], v(0.68, 1.0, 0.68), true),
        solid("barrier", "BARRIER", MeshId::Barrier, v(1.15, 1.15, 1.15), WHITE, v(2.8, 1.2, 0.8), false),
        solid("hedgehog", "HEDGEHOG", MeshId::Hedgehog, Vec3::ONE, WHITE, v(1.5, 1.4, 1.5), false),
    ]),
    ("WALLS", &[
        solid("ruin_wall", "RUIN WALL", MeshId::RuinWall, Vec3::ONE, WHITE, v(4.0, 2.4, 0.72), true),
        solid("house_wall", "HOUSE WALL", MeshId::HouseWall, v(1.0, 1.15, 1.0), WHITE, v(4.0, 2.76, 0.72), true),
        solid("resin_wall", "RESIN WALL", MeshId::ResinWall, Vec3::ONE, [0.52, 0.62, 0.62, 1.0], v(4.0, 2.4, 0.72), true),
        solid("container", "CONTAINER", MeshId::Container, Vec3::ONE, [0.30, 0.46, 0.66, 1.0], v(6.4, 2.6, 2.6), true),
        Kit { name: "barbed_wire", label: "BARBED WIRE", mesh: MeshId::BarbedWire, scale: Vec3::ONE, color: WHITE, solid: None, stops_bullets: false, bounds: Some((0.5, 4.0)) },
        solid("street_lamp", "STREET LAMP", MeshId::StreetLamp, v(1.35, 1.35, 1.35), WHITE, v(0.5, 9.0, 0.5), false),
    ]),
    ("NATURE", &[
        solid("rock", "ROCK", MeshId::Rock, Vec3::ONE, [0.90, 0.90, 0.86, 1.0], v(1.6, 1.2, 1.6), true),
        solid("tree", "PINE", MeshId::Tree, v(1.0, 1.2, 1.0), WHITE, v(0.75, 6.6, 0.75), true),
        solid("dead_tree", "DEAD TREE", MeshId::DeadTree, v(1.0, 1.2, 1.0), WHITE, v(0.8, 6.6, 0.8), true),
        tall(solid("jungle_tree", "JUNGLE TREE", MeshId::JungleTree, Vec3::ONE, WHITE, v(0.95, 6.0, 0.95), true), 7.0, 8.2),
        tall(solid("palm", "PALM", MeshId::Palm, Vec3::ONE, WHITE, v(0.5, 5.0, 0.5), true), 4.0, 5.2),
        Kit { name: "fern", label: "FERN", mesh: MeshId::Fern, scale: Vec3::ONE, color: WHITE, solid: None, stops_bullets: false, bounds: None },
        tall(solid("serac", "ICE BLOCK", MeshId::Serac, Vec3::ONE, WHITE, v(3.0, 5.0, 2.6), true), 2.5, 5.4),
    ]),
    ("VEHICLES", &[
        solid("sedan", "SEDAN", MeshId::Sedan, CAR, [0.55, 0.06, 0.06, 1.0], CAR_SIZE, true),
        solid("taxi", "TAXI", MeshId::Taxi, CAR, [1.0, 0.70, 0.06, 1.0], CAR_SIZE, true),
        solid("police_car", "POLICE CAR", MeshId::PoliceCar, CAR, WHITE, CAR_SIZE, true),
        solid("bus", "BUS", MeshId::Bus, Vec3::ONE, [0.16, 0.34, 0.75, 1.0], v(3.0, 3.6, 12.5), true),
        solid("ambulance", "AMBULANCE", MeshId::Ambulance, Vec3::ONE, WHITE, v(2.2, 2.8, 6.2), true),
        solid("fire_truck", "FIRE ENGINE", MeshId::FireTruck, Vec3::ONE, WHITE, v(2.9, 3.3, 10.5), true),
        solid("truck", "BURNT TRUCK", MeshId::Truck, Vec3::ONE, WHITE, v(2.3, 2.8, 6.0), true),
        solid("tank_wreck", "TANK WRECK", MeshId::TankWreck, Vec3::ONE, [0.85, 0.85, 0.82, 1.0], v(3.6, 2.2, 7.0), true),
    ]),
    ("CARS", &[
        solid("hatchback", "HATCHBACK", MeshId::Hatchback, STREET, [0.52, 0.53, 0.52, 1.0], v(1.98, 1.60, 4.62), true),
        solid("suv", "SUV", MeshId::Suv, STREET, [0.07, 0.10, 0.26, 1.0], v(2.16, 1.94, 5.40), true),
        solid("van", "VAN", MeshId::PanelVan, STREET, WHITE, v(2.17, 2.27, 5.83), true),
    ]),
    ("STREET", &[
        solid("cruiser", "CRUISER", MeshId::PoliceCruiser, STREET, WHITE, STREET_SIZE, true),
        solid("cab", "CAB", MeshId::Cab, STREET, WHITE, STREET_SIZE, true),
        solid("saloon", "SALOON", MeshId::Saloon, STREET, [0.62, 0.08, 0.05, 1.0], STREET_SIZE, true),
        solid("pickup", "PICKUP", MeshId::Pickup, STREET, [0.13, 0.24, 0.22, 1.0], STREET_SIZE, true),
        solid("burnt_car", "BURNT CAR", MeshId::BurntCar, STREET, WHITE, STREET_SIZE, true),
        solid("hydrant", "HYDRANT", MeshId::Hydrant, Vec3::ONE, WHITE, v(0.5, 0.9, 0.5), false),
        solid("news_boxes", "NEWS BOXES", MeshId::NewsBoxes, Vec3::ONE, WHITE, v(1.9, 1.3, 0.5), false),
        solid("payphones", "PAYPHONES", MeshId::Payphones, Vec3::ONE, WHITE, v(4.2, 2.2, 0.6), false),
    ]),
    ("ARMY", &[
        solid("humvee", "HUMVEE", MeshId::Humvee, STREET, WHITE, v(2.48, 2.2, 5.28), true),
        solid("cargo_truck", "CARGO TRUCK", MeshId::CargoTruck, v(1.05, 1.05, 1.05), WHITE, v(2.62, 3.25, 8.3), true),
        solid("med_container", "MED UNIT", MeshId::MedContainer, Vec3::ONE, WHITE, v(6.1, 2.6, 2.44), true),
        solid("comm_shelter", "COMMS", MeshId::CommShelter, Vec3::ONE, WHITE, v(2.5, 3.0, 5.2), true),
        tall(solid("guard_tower", "GUARD TOWER", MeshId::GuardTower, Vec3::ONE, WHITE, v(3.6, 6.0, 3.6), true), 3.0, 5.0),
        solid("ammo_stack", "AMMO", MeshId::AmmoStack, Vec3::ONE, WHITE, v(2.4, 1.3, 1.5), false),
        solid("tripod_gun", "HEAVY GUN", MeshId::TripodGun, Vec3::ONE, WHITE, v(1.5, 1.2, 0.9), false),
    ]),
    ("ARMOR", &[
        solid("tank", "BATTLE TANK", MeshId::Tank, Vec3::ONE, WHITE, v(3.7, 2.4, 7.6), true),
        solid("medium_tank", "MEDIUM TANK", MeshId::MediumTank, Vec3::ONE, WHITE, v(2.7, 2.6, 5.9), true),
    ]),
    ("DEFENSE", &[
        solid("bag_wall", "BAG WALL", MeshId::BagWall, Vec3::ONE, WHITE, v(3.2, 1.35, 1.0), false),
        Kit { name: "loose_bags", label: "LOOSE BAGS", mesh: MeshId::LooseBags, scale: Vec3::ONE, color: WHITE, solid: None, stops_bullets: false, bounds: Some((0.2, 2.0)) },
        Kit { name: "razor_wire", label: "RAZOR WIRE", mesh: MeshId::RazorWire, scale: Vec3::ONE, color: WHITE, solid: None, stops_bullets: false, bounds: Some((0.5, 2.6)) },
        solid("jersey", "CONCRETE", MeshId::JerseyBarrier, Vec3::ONE, WHITE, v(3.0, 0.95, 0.62), false),
        solid("striped", "LANE BARRIER", MeshId::StripedBarrier, Vec3::ONE, WHITE, v(3.0, 0.95, 0.62), false),
        solid("gate_wall", "GATE WALL", MeshId::GateWall, Vec3::ONE, WHITE, v(6.5, 4.6, 1.1), true),
        solid("gate_mark", "CP 01 WALL", MeshId::GateWallMark, Vec3::ONE, WHITE, v(6.5, 4.6, 1.1), true),
    ]),
    ("XENO PRIME", &[
        solid("xeno_egg", "OVOMORPH", MeshId::XenoPrimeEgg, Vec3::ONE, WHITE, v(0.85, 1.05, 0.85), false),
        Kit { name: "facehugger", label: "FACEHUGGER", mesh: MeshId::XenoPrimeFacehugger, scale: Vec3::ONE, color: WHITE, solid: None, stops_bullets: false, bounds: Some((0.2, 0.9)) },
        tall(solid("hive_spire", "HIVE SPIRE", MeshId::AlienHiveSpire, Vec3::ONE, [0.46, 0.58, 0.60, 1.0], v(1.9, 7.0, 1.9), true), 3.5, 4.5),
        tall(solid("hive_tower", "HIVE TOWER", MeshId::HiveTower, Vec3::ONE, [0.44, 0.56, 0.58, 1.0], v(4.8, 14.0, 4.8), true), 7.0, 9.0),
        Kit { name: "rib_arch", label: "RIB ARCH", mesh: MeshId::RibArch, scale: Vec3::ONE, color: [0.52, 0.64, 0.64, 1.0], solid: None, stops_bullets: false, bounds: Some((4.0, 9.0)) },
        solid("hex_comb", "HEX COMB", MeshId::HexComb, Vec3::ONE, [0.46, 0.56, 0.56, 1.0], v(4.6, 2.2, 4.6), true),
        Kit { name: "hive_mouth", label: "HIVE MOUTH", mesh: MeshId::HiveMouth, scale: Vec3::ONE, color: [0.50, 0.60, 0.62, 1.0], solid: None, stops_bullets: false, bounds: Some((3.8, 8.5)) },
        tall(solid("dropship_prop", "DROPSHIP", MeshId::Dropship, Vec3::ONE, [0.76, 0.82, 0.84, 1.0], v(11.0, 4.6, 12.2), true), 2.5, 9.5),
    ]),
    ("TREES AND BUSHES", &[
        tall(solid("oak", "OAK", MeshId::Oak, Vec3::ONE, WHITE, v(0.75, 6.0, 0.75), true), 4.5, 6.2),
        tall(solid("birch", "BIRCH", MeshId::Birch, Vec3::ONE, WHITE, v(0.36, 6.0, 0.36), true), 5.0, 5.8),
        tall(solid("willow", "WILLOW", MeshId::Willow, Vec3::ONE, WHITE, v(0.8, 5.0, 0.8), true), 4.0, 5.8),
        plant("bush", "BUSH", MeshId::Bush, 0.7, 1.6),
        plant("flower_bush", "FLOWER BUSH", MeshId::FlowerBush, 0.7, 1.6),
        plant("reeds", "REEDS", MeshId::Reeds, 1.0, 1.8),
        solid("fallen_log", "FALLEN LOG", MeshId::FallenLog, Vec3::ONE, WHITE, v(3.9, 0.66, 0.66), true),
        solid("stump", "STUMP", MeshId::Stump, Vec3::ONE, WHITE, v(0.78, 0.58, 0.78), true),
    ]),
    ("ROCKS", &[
        tall(solid("boulder", "BOULDER", MeshId::MossRock, Vec3::ONE, WHITE, v(2.6, 1.9, 2.2), true), 0.8, 2.2),
        solid("rock_slab", "ROCK SLAB", MeshId::RockSlab, Vec3::ONE, WHITE, v(3.6, 0.95, 2.4), true),
        tall(solid("rock_spire", "ROCK SPIRE", MeshId::RockSpire, Vec3::ONE, WHITE, v(2.8, 4.4, 1.7), true), 2.0, 3.8),
        Kit { name: "rock_pile", label: "SMALL ROCKS", mesh: MeshId::RockPile, scale: Vec3::ONE, color: WHITE, solid: None, stops_bullets: false, bounds: Some((0.3, 1.5)) },
    ]),
    ("STREET THINGS", &[
        solid("bench", "BENCH", MeshId::ParkBench, Vec3::ONE, WHITE, v(1.7, 0.9, 0.6), false),
        solid("signpost", "SIGNPOST", MeshId::Signpost, Vec3::ONE, WHITE, v(0.2, 2.4, 0.2), false),
        solid("danger_sign", "MINES SIGN", MeshId::DangerSign, Vec3::ONE, WHITE, v(0.3, 1.5, 0.2), false),
        solid("lantern", "LANTERN", MeshId::Lantern, Vec3::ONE, WHITE, v(0.4, 3.6, 0.4), false),
        tall(solid("power_pole", "POWER POLE", MeshId::PowerPole, Vec3::ONE, WHITE, v(0.4, 8.2, 0.4), false), 4.0, 4.6),
        solid("trash_can", "RUBBISH", MeshId::TrashCan, Vec3::ONE, WHITE, v(1.1, 0.9, 0.9), false),
        solid("dumpster", "DUMPSTER", MeshId::SteelDumpster, Vec3::ONE, WHITE, v(1.95, 1.3, 1.2), true),
        solid("tires", "OLD TIRES", MeshId::TirePile, Vec3::ONE, WHITE, v(1.3, 0.8, 0.9), true),
    ]),
    ("BRIDGES", &[
        over("bridge_wood", "WOOD BRIDGE", MeshId::WoodBridge, 9.0),
        over("bridge_stone", "STONE BRIDGE", MeshId::StoneBridge, 11.0),
        over("pier", "PIER", MeshId::Pier, 8.0),
    ]),
    ("FENCES", &[
        solid("fence_wood", "WOOD FENCE", MeshId::WoodFence, Vec3::ONE, WHITE, v(3.0, 1.2, 0.35), false),
        solid("fence_picket", "PICKET FENCE", MeshId::PicketFence, Vec3::ONE, WHITE, v(3.0, 1.1, 0.30), false),
        solid("wall_stone", "STONE WALL", MeshId::StoneFence, Vec3::ONE, WHITE, v(3.0, 0.9, 0.55), true),
        tall(solid("fence_iron", "IRON FENCE", MeshId::IronFence, Vec3::ONE, WHITE, v(3.0, 1.95, 0.35), false), 1.0, 1.9),
        tall(solid("gate_farm", "FARM GATE", MeshId::FarmGate, Vec3::ONE, WHITE, v(4.1, 1.5, 0.35), false), 0.8, 2.3),
    ]),
];

/// The pages above and those of the catalog.
pub const PAGE_COUNT: usize = PAGES.len() + catalog::PAGE_COUNT;

pub fn page(k: usize) -> (&'static str, &'static [Kit]) {
    PAGES.get(k).copied().unwrap_or_else(|| catalog::page(k - PAGES.len()))
}

fn of_the_game() -> impl Iterator<Item = &'static Kit> {
    (0..PAGE_COUNT).flat_map(|k| page(k).1)
}

/// Those of the game, and those that were made for the map that is open.
pub fn all() -> impl Iterator<Item = &'static Kit> {
    of_the_game().chain(crafted::kits())
}

pub fn kit(name: &str) -> Option<&'static Kit> {
    of_the_game().find(|k| k.name == name).or_else(|| crafted::kit(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_labels_fit_their_button() {
        let all: Vec<&Kit> = all().collect();
        for (i, k) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|o| o.name != k.name), "{}", k.name);
            assert!(k.label.len() <= 12 && !k.name.contains(' '), "{}", k.name);
        }
        assert!((0..PAGE_COUNT).all(|k| page(k).1.len() <= 8));
    }
}
