//! Meshes of the game by family. Embedded glTF models (`assets`) take precedence; everything else is generated
//! at startup by the procedural builders.

mod assets;
mod beasts;
pub mod bigcity;
pub mod city_meshes;
pub mod chinook;
pub mod civic;
pub mod crew;
pub mod planes;
pub mod spacecraft;
pub mod tractor;
pub mod warships;
mod carbine;
mod firearms;
pub mod arsenal;
pub(super) mod blender;
pub mod decks;
pub mod plants;
pub mod studio_props;
mod creatures;
pub mod kits;
pub mod catalog;
pub mod chassis;
pub mod fleet;
pub mod sherman;
pub mod tank;
pub mod family;
mod food;
mod furniture;
mod arms;
pub mod checkpoint;
pub mod downtown;
pub mod lettering;
mod loot;
pub mod machines;
pub mod hive_world;
mod hollow;
mod vault;
pub mod exosuit;
pub mod planet;
pub mod starship;
pub mod works;
pub mod traffic;
pub mod carrier;
pub mod chimera;
pub mod city;
pub mod antarctica;
pub mod flak;
pub mod fortress;
pub mod jets;
pub mod jungle;
pub mod lab;
pub mod proving;
pub mod effects_lab;
pub mod craters;
pub mod ice;
pub mod relief;
pub mod snowtown;
pub mod amoeba;
pub mod devonian;
pub mod devonian_pbr;
pub mod amoeba_creatures;
pub mod amoeba_farm;
pub mod amoeba_ground;
pub mod landing;
pub mod drones;
pub mod custom;
pub mod desert;
pub mod dropship;
mod far;
pub mod foliage;
pub mod ground_tiles;
pub mod heavy;
mod insects;
#[cfg(test)]
mod lod_tests;
pub mod normandy;
mod officer;
mod panes;
mod passerby;
mod props;
pub mod rooms;
pub mod refinery;
pub mod soldier;
mod terrain;
pub mod town;
pub mod vanguard;
pub mod viaduct;
pub mod model_lab;
mod weapons;
mod ww2;
pub mod gadgets;
mod gore;
pub mod remains;
mod aircraft;
pub mod vehicles;
pub mod water_lab;
#[allow(dead_code)] // the previous alien
mod xeno;
pub mod xenoprime;
mod zombie;

pub use terrain::{grass_cover, ground_soil, natural_height, raycast_ground, set_ground_profile, terrain_ceiling, terrain_height, GroundProfile};

use wiel_engine::mesh::flat::tag_material;
use wiel_engine::mesh::{build_parallel, optimize, MeshKind, MeshTraits, OptimizedMesh};
use wiel_engine::types::{MeshData, MeshIndex, MAT_CHITIN, MAT_CONCRETE, MAT_GUNMETAL, MAT_PAINT, MAT_PLAIN, MAT_SKIN};
use crate::game::ids::MeshId;

pub(in crate::game) fn build(id: usize) -> MeshData {
    panes::furnish(raw(id))
}

fn raw(id: usize) -> MeshData {
    match id {
        i if i == MeshId::Terrain as usize => terrain::earth(),
        i if i == MeshId::Box as usize => props::unit_box(),
        i if i == MeshId::Cylinder as usize => props::unit_cylinder(),
        i if i == MeshId::Tree as usize => props::conifer(0),
        i if i == MeshId::Sandbag as usize => props::sandbags(),
        i if i == MeshId::Crate as usize => props::supply_crate(),
        i if i == MeshId::RuinWall as usize => props::ruin_wall(),
        i if i == MeshId::HumanoidBody as usize => soldier::body(),
        i if i == MeshId::HumanoidHead as usize => soldier::helmet(),
        i if i == MeshId::HumanoidUpperArm as usize => soldier::upper_arm(),
        i if i == MeshId::WeaponRifle as usize => weapons::rifle(),
        i if i == MeshId::Tracer as usize => props::tracer(),
        i if i == MeshId::Particle as usize => props::particle(),
        i if i == MeshId::ZombieUnified as usize => zombie::build(0),
        i if i == MeshId::Dropship as usize => dropship::build(),
        i if i == MeshId::DropshipRamp as usize => dropship::ramp(),
        i if i == MeshId::DropshipCabin as usize => dropship::cabin(),
        i if i == MeshId::DropshipCanopy as usize => dropship::canopy(),
        i if i == MeshId::AlienHiveSpire as usize => props::hive_spire(),
        i if i == MeshId::AlienEgg as usize => props::alien_egg(),
        i if i == MeshId::XenomorphUnified as usize => creatures::alien(false),
        i if i == MeshId::XenoSpitter as usize => xeno::build_spitter(0),
        i if i == MeshId::XenoSpitterLod as usize => xeno::build_spitter(1),
        i if i == MeshId::TerrainAlien as usize => terrain::alien(),
        i if i == MeshId::WeaponPistol as usize => weapons::pistol(),
        i if i == MeshId::WeaponSmg as usize => weapons::smg(),
        i if i == MeshId::WeaponFlamer as usize => weapons::flamer(),
        i if i == MeshId::WeaponM249 as usize => weapons::m249(),
        i if i == MeshId::HumanoidForearm as usize => soldier::forearm(false),
        i if i == MeshId::HumanoidForearmR as usize => soldier::forearm(true),
        i if i == MeshId::HumanoidThigh as usize => soldier::thigh(),
        i if i == MeshId::HumanoidFace as usize => soldier::face(),
        i if i == MeshId::HumanoidShin as usize => soldier::shin(),
        i if i == MeshId::ZombieLod as usize => zombie::build(1),
        i if i == MeshId::XenomorphLod as usize => creatures::alien(true),
        i if i == MeshId::TreeLod as usize => props::conifer(1),
        i if i == MeshId::Barrel as usize => props::barrel(),
        i if i == MeshId::Truck as usize => props::truck(),
        i if i == MeshId::Watchtower as usize => props::watchtower(),
        i if i == MeshId::GrassPatch as usize => props::grass_patch(),
        i if i == MeshId::Rock as usize => props::rock(),
        i if i == MeshId::HiveArch as usize => props::hive_arch(),
        i if i == MeshId::BarbedWire as usize => props::barbed_wire(),
        i if i == MeshId::ResinWall as usize => props::resin_wall(),
        i if i == MeshId::Rubble as usize => props::rubble(),
        i if i == MeshId::DeadTree as usize => props::dead_tree(),
        i if i == MeshId::HouseWall as usize => props::house_wall(),
        i if i == MeshId::HiveTendrils as usize => props::hive_tendrils(),
        i if i == MeshId::OfficerBody as usize => officer::body(),
        i if i == MeshId::OfficerFace as usize => officer::face(),
        i if i == MeshId::OfficerHelmet as usize => officer::helmet(),
        i if i == MeshId::OfficerUpperArmL as usize => officer::upper_arm(false),
        i if i == MeshId::OfficerUpperArmR as usize => officer::upper_arm(true),
        i if i == MeshId::OfficerForearmL as usize => officer::forearm(false, false),
        i if i == MeshId::OfficerForearmR as usize => officer::forearm(true, false),
        i if i == MeshId::OfficerThighL as usize => officer::thigh(false),
        i if i == MeshId::OfficerThighR as usize => officer::thigh(true),
        i if i == MeshId::OfficerShin as usize => officer::shin(),
        i if i == MeshId::OfficerForearmOpenL as usize => officer::forearm(false, true),
        i if i == MeshId::OfficerForearmOpenR as usize => officer::forearm(true, true),
        i if i == MeshId::WeaponCarbine as usize => carbine::build(),
        i if i == MeshId::TerrainWaste as usize => terrain::waste(),
        i if i == MeshId::TerrainCity as usize => tag_material(city::terrain_city(), MAT_CONCRETE),
        i if i == MeshId::TowerTall as usize => tag_material(city::tower_tall(), MAT_CONCRETE),
        i if i == MeshId::TowerBlock as usize => tag_material(city::tower_block(), MAT_CONCRETE),
        i if i == MeshId::Billboard as usize => tag_material(city::billboard(), MAT_PLAIN),
        i if i == MeshId::BillboardTall as usize => tag_material(city::billboard_tall(), MAT_PLAIN),
        i if i == MeshId::Sedan as usize => tag_material(city::sedan_civilian(), MAT_PAINT),
        i if i == MeshId::Taxi as usize => tag_material(city::sedan_taxi(), MAT_PAINT),
        i if i == MeshId::PoliceCar as usize => tag_material(city::sedan_police(), MAT_PAINT),
        i if i == MeshId::Ambulance as usize => tag_material(city::ambulance(), MAT_PAINT),
        i if i == MeshId::StreetLamp as usize => tag_material(city::street_lamp(), MAT_PAINT),
        i if i == MeshId::TrafficLight as usize => tag_material(city::traffic_light(), MAT_PAINT),
        i if i == MeshId::CivicTorso as usize => passerby::torso(),
        i if i == MeshId::CivicCoat as usize => passerby::coat(),
        i if i == MeshId::CivicHips as usize => passerby::hips(),
        i if i == MeshId::CivicHead as usize => passerby::head(),
        i if i == MeshId::CivicHairShort as usize => passerby::hair_short(),
        i if i == MeshId::CivicHairLong as usize => passerby::hair_long(),
        i if i == MeshId::CivicCap as usize => passerby::cap(),
        i if i == MeshId::CivicUpperArm as usize => passerby::upper_arm(),
        i if i == MeshId::CivicForearm as usize => passerby::forearm(),
        i if i == MeshId::CivicHand as usize => passerby::hand(),
        i if i == MeshId::CivicThigh as usize => passerby::thigh(),
        i if i == MeshId::CivicShin as usize => passerby::shin(),
        i if i == MeshId::TrafficPost as usize => tag_material(city::traffic_post(), MAT_PAINT),
        i if i == MeshId::CityStairs as usize => tag_material(city::city_stairs(), MAT_PLAIN),
        i if i == MeshId::Barrier as usize => tag_material(city::barrier(), MAT_PAINT),
        i if i == MeshId::TankWreck as usize => tag_material(city::tank_wreck(), MAT_PAINT),
        i if i == MeshId::Bomber as usize => tag_material(city::bomber(), MAT_PAINT),
        i if i == MeshId::MachineSpire as usize => tag_material(city::machine_spire(), MAT_GUNMETAL),
        i if i == MeshId::StormCloud as usize => tag_material(city::storm_cloud(), MAT_PLAIN),
        i if i == MeshId::Raptor as usize => creatures::selected_raptor(),
        i if i == MeshId::Rex as usize => creatures::rex(),
        i if i == MeshId::Squid as usize => tag_material(beasts::squid(), MAT_SKIN),
        i if i == MeshId::Android as usize => tag_material(beasts::android(), MAT_GUNMETAL),
        i if i == MeshId::Juggernaut as usize => tag_material(beasts::juggernaut(), MAT_GUNMETAL),
        i if i == MeshId::Sentinel as usize => tag_material(beasts::sentinel(), MAT_GUNMETAL),
        i if i == MeshId::Walker as usize => tag_material(beasts::walker(), MAT_GUNMETAL),
        i if i == MeshId::DroneGun as usize => drones::gun(),
        i if i == MeshId::DroneMissile as usize => drones::missile_carrier(),
        i if i == MeshId::Missile as usize => drones::missile(),
        i if i == MeshId::TerrainRefinery as usize => terrain::refinery(),
        i if i == MeshId::HallBase as usize => refinery::hall_base(),
        i if i == MeshId::HallTop as usize => refinery::hall_top(),
        i if i == MeshId::Container as usize => refinery::container(false),
        i if i == MeshId::ContainerBurst as usize => refinery::container(true),
        i if i == MeshId::StorageTank as usize => refinery::storage_tank(),
        i if i == MeshId::Column as usize => refinery::column(),
        i if i == MeshId::PipeRack as usize => refinery::pipe_rack(),
        i if i == MeshId::Flare as usize => refinery::flare(),
        i if i == MeshId::LandingPad as usize => refinery::landing_pad(),
        i if i == MeshId::Habitat as usize => refinery::habitat(),
        i if i == MeshId::Dome as usize => refinery::dome(),
        i if i == MeshId::LabStation as usize => refinery::lab_station(),
        i if i == MeshId::Beacon as usize => refinery::beacon(),
        i if i == MeshId::Hangar as usize => refinery::hangar(),
        i if i == MeshId::Mothership as usize => refinery::mothership(),
        i if i == MeshId::ColonyGround as usize => refinery::colony_ground(),
        i if i == MeshId::Helicopter as usize => vehicles::helicopter(),
        i if i == MeshId::Rotor as usize => vehicles::rotor(),
        i if i == MeshId::AssaultBoat as usize => vehicles::boat(),
        i if i == MeshId::JetSki as usize => vehicles::jet_ski(),
        i if i == MeshId::TowerGlass as usize => tag_material(city::tower_glass(), MAT_CONCRETE),
        i if i == MeshId::Bus as usize => tag_material(city::bus(), MAT_PAINT),
        i if i == MeshId::FireTruck as usize => tag_material(city::fire_truck(), MAT_PAINT),
        i if i == MeshId::Carrier as usize => carrier::ship(),
        i if i == MeshId::Islet as usize => carrier::islet(),
        i if i == MeshId::Jet as usize => carrier::jet(),
        i if i == MeshId::Sea as usize => carrier::sea(),
        i if i == MeshId::LocalWater as usize => custom::water_disk(),
        i if i == MeshId::Seabed as usize => carrier::seabed(),
        i if i == MeshId::LittleBird as usize => vehicles::little_bird(),
        i if i == MeshId::LittleRotor as usize => vehicles::little_rotor(),
        i if i == MeshId::Osprey as usize => vehicles::osprey(),
        i if i == MeshId::Nacelle as usize => vehicles::nacelle(),
        i if i == MeshId::ProRotor as usize => vehicles::prop_rotor(),
        i if i == MeshId::SelectRing as usize => vehicles::select_ring(),
        i if i == MeshId::TerrainJungle as usize => jungle::terrain(),
        i if i == MeshId::RiverWater as usize => jungle::water(),
        i if i == MeshId::JungleTree as usize => jungle::tree(),
        i if i == MeshId::Palm as usize => jungle::palm(),
        i if i == MeshId::Fern as usize => jungle::fern(),
        i if i == MeshId::Temple as usize => jungle::temple(),
        i if i == MeshId::TerrainIce as usize => antarctica::terrain(),
        i if i == MeshId::Serac as usize => antarctica::serac(),
        i if i == MeshId::IceModule as usize => antarctica::module(),
        i if i == MeshId::Radome as usize => antarctica::radome(),
        i if i == MeshId::FortressIsle as usize => fortress::terrain(),
        i if i == MeshId::FortWall as usize => fortress::wall(),
        i if i == MeshId::FortTower as usize => fortress::tower(),
        i if i == MeshId::FortGate as usize => fortress::gate(),
        i if i == MeshId::FortBarracks as usize => fortress::barracks(),
        i if i == MeshId::Hedgehog as usize => fortress::hedgehog(),
        i if i == MeshId::JetVtol as usize => jets::body(),
        i if i == MeshId::JetNozzle as usize => jets::nozzle(),
        i if i == MeshId::JetGear as usize => jets::gear(),
        i if i == MeshId::TwinBase as usize => flak::twin_base(),
        i if i == MeshId::TwinCradle as usize => flak::twin_cradle(),
        i if i == MeshId::HeavyBase as usize => flak::heavy_base(),
        i if i == MeshId::HeavyCradle as usize => flak::heavy_cradle(),
        i if i == MeshId::RocketTruck as usize => flak::truck_base(),
        i if i == MeshId::RocketPod as usize => flak::truck_pod(),
        i if i == MeshId::Hovercraft as usize => landing::hovercraft(),
        i if i == MeshId::HoverRamp as usize => landing::ramp(),
        i if i == MeshId::Armor as usize => landing::armor(),
        i if i == MeshId::ArmorTurret as usize => landing::armor_turret(),
        i if i == MeshId::Parachute as usize => landing::parachute(),
        i if i == MeshId::Cabin as usize => landing::cabin(),
        i if i == MeshId::TerrainLab as usize => lab::floor(),
        i if i == MeshId::LabYard as usize => lab::yard(),
        i if i == MeshId::LabBall as usize => lab::ball(),
        i if i == MeshId::LabCrate as usize => lab::crate_box(),
        i if i == MeshId::LabHoop as usize => lab::hoop(),
        i if i == MeshId::TerrainWaterLab as usize => water_lab::ground(),
        i if i == MeshId::WaterLabSea as usize => water_lab::surface(),
        i if i == MeshId::TerrainWall as usize => downtown::ground(),
        i if i == MeshId::Tenement as usize => downtown::tenement(),
        i if i == MeshId::Brownstone as usize => downtown::brownstone(),
        i if i == MeshId::Masonry as usize => downtown::masonry(),
        i if i == MeshId::OfficeRibs as usize => downtown::office(),
        i if i == MeshId::AdBlock as usize => downtown::ad_block(),
        i if i == MeshId::Exchange as usize => downtown::exchange(),
        i if i == MeshId::SkylineDeco as usize => downtown::deco(),
        i if i == MeshId::SkylineSlab as usize => downtown::tower_slab(),
        i if i == MeshId::TowerCrane as usize => downtown::crane(),
        i if i == MeshId::RoofBillboard as usize => downtown::roof_billboard(),
        i if i == MeshId::PoliceCruiser as usize => traffic::car(traffic::Body::Police, true),
        i if i == MeshId::PatrolCar as usize => traffic::car(traffic::Body::Patrol, true),
        i if i == MeshId::SchoolBus as usize => traffic::school_bus(true),
        i if i == MeshId::BoxTruck as usize => traffic::box_truck(true),
        i if i == MeshId::Cab as usize => traffic::car(traffic::Body::Cab, true),
        i if i == MeshId::Saloon as usize => traffic::car(traffic::Body::Saloon, true),
        i if i == MeshId::Pickup as usize => traffic::car(traffic::Body::Pickup, true),
        i if i == MeshId::BurntCar as usize => traffic::car(traffic::Body::Burnt, true),
        i if i == MeshId::Humvee as usize => traffic::humvee(true),
        i if i == MeshId::CargoTruck as usize => traffic::cargo(true),
        i if i == MeshId::JerseyBarrier as usize => checkpoint::jersey(false),
        i if i == MeshId::StripedBarrier as usize => checkpoint::jersey(true),
        i if i == MeshId::BagWall as usize => checkpoint::bag_wall(),
        i if i == MeshId::LooseBags as usize => checkpoint::loose_bags(),
        i if i == MeshId::RazorWire as usize => checkpoint::razor_wire(),
        i if i == MeshId::MedContainer as usize => checkpoint::med_container(),
        i if i == MeshId::GuardTower as usize => checkpoint::guard_tower(),
        i if i == MeshId::GateWall as usize => checkpoint::gate_wall(false),
        i if i == MeshId::GateWallMark as usize => checkpoint::gate_wall(true),
        i if i == MeshId::GatePortal as usize => checkpoint::gate_portal(),
        i if i == MeshId::CommShelter as usize => checkpoint::comm_shelter(),
        i if i == MeshId::Payphones as usize => checkpoint::payphones(),
        i if i == MeshId::AmmoStack as usize => checkpoint::ammo_stack(),
        i if i == MeshId::TripodGun as usize => checkpoint::tripod_gun(),
        i if i == MeshId::FallenA as usize => checkpoint::fallen(0),
        i if i == MeshId::FallenB as usize => checkpoint::fallen(1),
        i if i == MeshId::Hydrant as usize => checkpoint::hydrant(),
        i if i == MeshId::NewsBoxes as usize => checkpoint::news_boxes(),
        i if i == MeshId::WeaponShotgun as usize => arms::shotgun(),
        i if i == MeshId::WeaponLauncher as usize => arms::launcher(),
        i if i == MeshId::WeaponMissile as usize => arms::missile_launcher(),
        i if i == MeshId::CombatKnife as usize => arms::knife(),
        i if i == MeshId::HandGrenade as usize => arms::grenade(),
        i if i == MeshId::GuidedMissile as usize => arms::missile(),
        i if i == MeshId::House as usize => bigcity::house(0),
        i if i == MeshId::HouseGable as usize => bigcity::house(1),
        i if i == MeshId::Fence as usize => bigcity::fence(),
        i if i == MeshId::StreetTree as usize => bigcity::street_tree(0),
        i if i == MeshId::Warehouse as usize => bigcity::warehouse(),
        i if i == MeshId::Gantry as usize => bigcity::gantry(),
        i if i == MeshId::CargoShip as usize => bigcity::cargo_ship(),
        i if i == MeshId::Bollard as usize => bigcity::bollard(),
        i if i == MeshId::Bench as usize => bigcity::bench(),
        i if i == MeshId::Fountain as usize => bigcity::fountain(),
        i if i == MeshId::Dumpster as usize => bigcity::dumpster(),
        i if i == MeshId::CornerShop as usize => bigcity::corner_shop(),
        i if i == MeshId::Bay as usize => bigcity::bay(),
        i if i == MeshId::WeaponRevolver as usize => arms::revolver(),
        i if i == MeshId::WeaponSniper as usize => arms::sniper(),
        i if i == MeshId::SaloonBody as usize => traffic::car(traffic::Body::Saloon, false),
        i if i == MeshId::CabBody as usize => traffic::car(traffic::Body::Cab, false),
        i if i == MeshId::PatrolBody as usize => traffic::car(traffic::Body::Patrol, false),
        i if i == MeshId::CruiserBody as usize => traffic::car(traffic::Body::Police, false),
        i if i == MeshId::PickupBody as usize => traffic::car(traffic::Body::Pickup, false),
        i if i == MeshId::HumveeBody as usize => traffic::humvee(false),
        i if i == MeshId::CargoBody as usize => traffic::cargo(false),
        i if i == MeshId::BoxTruckBody as usize => traffic::box_truck(false),
        i if i == MeshId::SchoolBody as usize => traffic::school_bus(false),
        i if i == MeshId::MotorcycleBody as usize => traffic::motorcycle([0.42, 0.025, 0.02], false),
        i if i == MeshId::MotorcycleBlackBody as usize => traffic::motorcycle([0.022, 0.023, 0.028], false),
        i if i == MeshId::SedanBody as usize => fleet::sedan(fleet::Livery::Civilian),
        i if i == MeshId::TaxiBody as usize => fleet::sedan(fleet::Livery::Taxi),
        i if i == MeshId::PoliceBody as usize => fleet::sedan(fleet::Livery::Police),
        i if i == MeshId::BusBody as usize => fleet::bus(),
        i if i == MeshId::AmbulanceBody as usize => fleet::ambulance(),
        i if i == MeshId::FireTruckBody as usize => fleet::fire_truck(),
        i if i == MeshId::Tank as usize => tank::whole(),
        i if i == MeshId::TankHull as usize => tank::hull(),
        i if i == MeshId::TankTurret as usize => tank::turret(),
        i if i == MeshId::TankRuin as usize => tank::wreck(),
        i if i == MeshId::Hatchback as usize => family::whole(family::Kind::Hatchback),
        i if i == MeshId::HatchbackBody as usize => family::body(family::Kind::Hatchback),
        i if i == MeshId::Suv as usize => family::whole(family::Kind::Suv),
        i if i == MeshId::SuvBody as usize => family::body(family::Kind::Suv),
        i if i == MeshId::PanelVan as usize => family::whole(family::Kind::Van),
        i if i == MeshId::PanelVanBody as usize => family::body(family::Kind::Van),
        i if i == MeshId::TankRolling as usize => tank::rolling(),
        i if i == MeshId::TankGun as usize => tank::gun(),
        i if i == MeshId::TankLink as usize => tank::track_link(),
        i if i == MeshId::TankSprocket as usize => tank::drive_wheel(),
        i if i == MeshId::MediumTank as usize => sherman::whole(),
        i if i == MeshId::MediumHull as usize => sherman::hull(),
        i if i == MeshId::MediumRolling as usize => sherman::rolling(),
        i if i == MeshId::MediumTurret as usize => sherman::turret(),
        i if i == MeshId::MediumGun as usize => sherman::gun(),
        i if i == MeshId::MediumLink as usize => sherman::track_link(),
        i if i == MeshId::MediumWheel as usize => sherman::wheel(),
        i if i == MeshId::MediumSprocket as usize => sherman::drive_wheel(),
        i if i == MeshId::SmokeGrenade as usize => arms::smoke_grenade(),
        i if i == MeshId::StunGrenade as usize => arms::stun_grenade(),
        i if i == MeshId::MagPistol as usize => firearms::mag_pistol(),
        i if i == MeshId::MagSmg as usize => firearms::mag_smg(),
        i if i == MeshId::MagRifle as usize => firearms::mag_rifle(),
        i if i == MeshId::MagBelt as usize => firearms::mag_belt(),
        i if i == MeshId::MagShells as usize => firearms::mag_shells(),
        i if i == MeshId::MagGrenades as usize => firearms::mag_grenades(),
        i if i == MeshId::MagClip as usize => firearms::mag_clip(),
        i if i == MeshId::MagCell as usize => firearms::mag_cell(),
        i if i == MeshId::MagTank as usize => firearms::mag_tank(),
        i if i == MeshId::WheelCar as usize => chassis::car(),
        i if i == MeshId::WheelTruck as usize => chassis::truck(),
        i if i == MeshId::WheelTwin as usize => chassis::twin(),
        i if i == MeshId::WheelRough as usize => chassis::rough(),
        i if i == MeshId::WheelBike as usize => chassis::bike(),
        i if i == MeshId::Motorcycle as usize => traffic::motorcycle([0.42, 0.025, 0.02], true),
        i if i == MeshId::MotorcycleBlack as usize => traffic::motorcycle([0.022, 0.023, 0.028], true),
        i if i == MeshId::Podium as usize => bigcity::podium(),
        i if i == MeshId::Outskirts as usize => bigcity::outskirts(),
        i if i == MeshId::WeaponColt as usize => ww2::colt(),
        i if i == MeshId::WeaponThompson as usize => ww2::thompson(),
        i if i == MeshId::WeaponGarand as usize => ww2::garand(),
        i if i == MeshId::WeaponCarbineM1 as usize => ww2::carbine_m1(),
        i if i == MeshId::WeaponBar as usize => ww2::bar(),
        i if i == MeshId::WeaponTrenchGun as usize => ww2::trench_gun(),
        i if i == MeshId::WeaponBazooka as usize => ww2::bazooka(),
        i if i == MeshId::WeaponMg42 as usize => ww2::mg42(),
        i if i == MeshId::WeaponSpringfield as usize => ww2::springfield(),
        i if i == MeshId::WeaponKar98 as usize => ww2::kar98(false),
        i if i == MeshId::WeaponKar98Scope as usize => ww2::kar98(true),
        i if i == MeshId::WeaponMp40 as usize => ww2::mp40(),
        i if i == MeshId::WeaponLuger as usize => ww2::luger(),
        i if i == MeshId::HelmetM1 as usize => ww2::helmet_m1(),
        i if i == MeshId::HelmetStahl as usize => ww2::helmet_stahl(),
        i if i == MeshId::KitGi as usize => ww2::kit_gi(),
        i if i == MeshId::KitWehrmacht as usize => ww2::kit_wehrmacht(),
        i if i == MeshId::TerrainNormandy as usize => normandy::terrain(),
        i if i == MeshId::Higgins as usize => normandy::higgins(),
        i if i == MeshId::HigginsRamp as usize => normandy::higgins_ramp(),
        i if i == MeshId::BoatLoad as usize => normandy::boat_load(),
        i if i == MeshId::Pillbox as usize => normandy::pillbox(),
        i if i == MeshId::Casemate as usize => normandy::casemate(),
        i if i == MeshId::Gun88 as usize => normandy::gun_88(),
        i if i == MeshId::BelgianGate as usize => normandy::belgian_gate(),
        i if i == MeshId::MinedStake as usize => normandy::mined_stake(),
        i if i == MeshId::Destroyer as usize => normandy::destroyer(),
        i if i == MeshId::Balloon as usize => normandy::balloon(),
        i if i == MeshId::RoomPlain as usize => rooms::cube(rooms::Stuff::Plain),
        i if i == MeshId::RoomWood as usize => rooms::cube(rooms::Stuff::Wood),
        i if i == MeshId::RoomStone as usize => rooms::cube(rooms::Stuff::Stone),
        i if i == MeshId::RoomCloth as usize => rooms::cube(rooms::Stuff::Cloth),
        i if i == MeshId::Bulldozer as usize => town::bulldozer(),
        i if i == MeshId::TerrainTown as usize => town::ground(&town::ROADS, false, &crate::game::world::town::LOTS.map(|(a, b)| (a.into(), b.into()))),
        i if i == MeshId::TerrainSiege as usize => town::ground(&town::SIEGE_ROADS, true, &crate::game::world::siege::LOTS.map(|(a, b)| (a.into(), b.into()))),
        i if i == MeshId::SwatTruck as usize => fleet::swat(true),
        i if i == MeshId::SwatBody as usize => fleet::swat(false),
        i if i == MeshId::RoadSign as usize => bigcity::road_sign(),
        i if i == MeshId::Parasol as usize => bigcity::parasol(),
        i if i == MeshId::Lifeguard as usize => bigcity::lifeguard(),
        i if i == MeshId::HayBale as usize => bigcity::hay_bale(),
        i if i == MeshId::WeaponGatling as usize => heavy::gatling(),
        i if i == MeshId::GatlingBarrels as usize => heavy::gatling_barrels(),
        i if i == MeshId::WeaponPlasma as usize => heavy::plasma(),
        i if i == MeshId::WeaponSmart as usize => heavy::smart_gun(),
        i if i == MeshId::WeaponMelta as usize => heavy::melta_gun(),
        i if i == MeshId::ConcreteWall as usize => works::wall(works::Style::Army),
        i if i == MeshId::AlloyWall as usize => works::wall(works::Style::Colony),
        i if i == MeshId::Palisade as usize => works::palisade(works::Style::Army),
        i if i == MeshId::EnergyFence as usize => works::palisade(works::Style::Colony),
        i if i == MeshId::LaserWire as usize => works::laser_wire(),
        i if i == MeshId::GateFrame as usize => works::gate_frame(works::Style::Army),
        i if i == MeshId::GateFrameAlloy as usize => works::gate_frame(works::Style::Colony),
        i if i == MeshId::GateLeaf as usize => works::gate_leaf(works::Style::Army),
        i if i == MeshId::GateLeafAlloy as usize => works::gate_leaf(works::Style::Colony),
        i if i == MeshId::MastTower as usize => works::colony_tower(),
        i if i == MeshId::TurretBase as usize => works::turret_base(works::Style::Army),
        i if i == MeshId::TurretBaseAlloy as usize => works::turret_base(works::Style::Colony),
        i if i == MeshId::GunHead as usize => works::turret_head(works::Head::Gun, works::Style::Army),
        i if i == MeshId::GunHeadAlloy as usize => works::turret_head(works::Head::Gun, works::Style::Colony),
        i if i == MeshId::CannonHead as usize => works::turret_head(works::Head::Cannon, works::Style::Army),
        i if i == MeshId::RailHead as usize => works::turret_head(works::Head::Cannon, works::Style::Colony),
        i if i == MeshId::FlameHead as usize => works::turret_head(works::Head::Flame, works::Style::Army),
        i if i == MeshId::TeslaHead as usize => works::turret_head(works::Head::Flame, works::Style::Colony),
        i if i == MeshId::MissileHead as usize => works::turret_head(works::Head::Missile, works::Style::Army),
        i if i == MeshId::MissileHeadAlloy as usize => works::turret_head(works::Head::Missile, works::Style::Colony),
        i if i == MeshId::FloodLamp as usize => works::flood_lamp(works::Style::Army),
        i if i == MeshId::FloodLampAlloy as usize => works::flood_lamp(works::Style::Colony),
        i if i == MeshId::Mines as usize => works::mines(works::Style::Army),
        i if i == MeshId::MinesAlloy as usize => works::mines(works::Style::Colony),
        i if i == MeshId::Generator as usize => works::generator(works::Style::Army),
        i if i == MeshId::Reactor as usize => works::generator(works::Style::Colony),
        i if i == MeshId::BunkerSmall as usize => works::shell(works::Style::Army, false),
        i if i == MeshId::BunkerLarge as usize => works::shell(works::Style::Army, true),
        i if i == MeshId::BunkerRoofSmall as usize => works::roof(works::Style::Army, false),
        i if i == MeshId::BunkerRoofLarge as usize => works::roof(works::Style::Army, true),
        i if i == MeshId::ModuleSmall as usize => works::shell(works::Style::Colony, false),
        i if i == MeshId::ModuleLarge as usize => works::shell(works::Style::Colony, true),
        i if i == MeshId::ModuleRoofSmall as usize => works::roof(works::Style::Colony, false),
        i if i == MeshId::ModuleRoofLarge as usize => works::roof(works::Style::Colony, true),
        i if i == MeshId::AdobeSmall as usize => works::shell(works::Style::Adobe, false),
        i if i == MeshId::AdobeLarge as usize => works::shell(works::Style::Adobe, true),
        i if i == MeshId::AdobeRoofSmall as usize => works::roof(works::Style::Adobe, false),
        i if i == MeshId::AdobeRoofLarge as usize => works::roof(works::Style::Adobe, true),
        i if i == MeshId::Bunk as usize => works::bunk(),
        i if i == MeshId::Shelf as usize => works::shelf(),
        i if i == MeshId::MapTable as usize => works::table(),
        i if i == MeshId::ScreenDesk as usize => works::console(),
        i if i == MeshId::MedBed as usize => works::med_bed(),
        i if i == MeshId::GunRack as usize => works::gun_rack(),
        i if i == MeshId::Dozer as usize => machines::dozer(),
        i if i == MeshId::Rover as usize => machines::rover(),
        i if i == MeshId::Apc as usize => machines::apc(),
        i if i == MeshId::ApcTurret as usize => machines::apc_turret(),
        i if i == MeshId::Lander as usize => machines::lander(),
        i if i == MeshId::LanderRamp as usize => machines::lander_ramp(),
        i if i == MeshId::Mesa as usize => desert::mesa(),
        i if i == MeshId::Butte as usize => desert::butte(),
        i if i == MeshId::RockArch as usize => desert::rock_arch(),
        i if i == MeshId::Boulder as usize => desert::boulder(),
        i if i == MeshId::Saguaro as usize => desert::saguaro(),
        i if i == MeshId::Sagebrush as usize => desert::sagebrush(),
        i if i == MeshId::Yucca as usize => desert::yucca(),
        i if i == MeshId::Highway as usize => desert::highway(),
        i if i == MeshId::WaterTower as usize => desert::water_tower(),
        i if i == MeshId::Windmill as usize => desert::windmill(),
        i if i == MeshId::GasStation as usize => desert::gas_station(),
        i if i == MeshId::CapTree as usize => planet::cap_tree(),
        i if i == MeshId::Frond as usize => planet::frond(),
        i if i == MeshId::Crystal as usize => planet::crystal(),
        i if i == MeshId::HiveBlock as usize => planet::hive_block(),
        i if i == MeshId::HiveRoof as usize => planet::hive_roof(),
        i if i == MeshId::HiveMouth as usize => planet::hive_mouth(),
        i if i == MeshId::ShipBay as usize => refinery::bay(true),
        i if i == MeshId::ShipDeck as usize => starship::deck(),
        i if i == MeshId::ShipHull as usize => starship::hull(),
        i if i == MeshId::Asteroid as usize => starship::asteroid(),
        i if i == MeshId::AlienRiver as usize => hive_world::river_water(),
        i if i == MeshId::HiveMound as usize => hive_world::hive_mound(),
        i if i == MeshId::HexComb as usize => hive_world::hex_comb(),
        i if i == MeshId::HiveTower as usize => hive_world::hive_tower(),
        i if i == MeshId::RibArch as usize => hive_world::rib_arch(),
        i if i == MeshId::SporePod as usize => hive_world::spore_pod(),
        i if i == MeshId::Drifter as usize => hive_world::drifter(),
        i if i == MeshId::Skimmer as usize => hive_world::skimmer(),
        i if i == MeshId::SkimmerWing as usize => hive_world::skimmer_wing(),
        i if i == MeshId::Crawler as usize => hive_world::crawler(),
        i if i == MeshId::TerrainChimera as usize => chimera::terrain(),
        i if i == MeshId::ChimeraLake as usize => chimera::water(),
        i if i == MeshId::Amalgam as usize => tag_material(insects::rounded(chimera::flesh::amalgam()), MAT_SKIN),
        i if i == MeshId::Sower as usize => tag_material(insects::rounded(chimera::flesh::sower()), MAT_SKIN),
        i if i == MeshId::Harpy as usize => tag_material(insects::rounded(chimera::flesh::harpy()), MAT_SKIN),
        i if i == MeshId::Lurker as usize => tag_material(insects::rounded(chimera::flesh::lurker()), MAT_SKIN),
        i if i == MeshId::BroodSac as usize => tag_material(insects::rounded(chimera::flesh::brood_sac()), MAT_SKIN),
        i if i == MeshId::ChimeraHeart as usize => tag_material(insects::rounded(chimera::flesh::heart()), MAT_SKIN),
        i if i == MeshId::Puddle as usize => gore::puddle(wiel_engine::types::MAT_GLAZED_CERAMIC),
        i if i == MeshId::PuddleGlow as usize => gore::puddle(wiel_engine::types::MAT_GLOW),
        i if i == MeshId::BloodDrop as usize => gore::blood_drop(wiel_engine::types::MAT_GLAZED_CERAMIC),
        i if (MeshId::Oak as usize..=MeshId::Stump as usize).contains(&i) => plants::build(i).expect("a plant"),
        i if studio_props::is_one(i) => studio_props::build(i),
        i if (MeshId::Crafted0 as usize..=MeshId::Crafted23 as usize).contains(&i) => custom::empty(),
        i if i == MeshId::AcidDrop as usize => gore::blood_drop(wiel_engine::types::MAT_GLOW),
        i if i == MeshId::Meat as usize => gore::meat(),
        i if i == MeshId::Shrapnel as usize => gore::shrapnel(),
        i if i == MeshId::DeadHead as usize => gore::dead(&[1], [0.0, 1.60, 0.03]),
        i if i == MeshId::DeadTorso as usize => gore::dead(&[0], [0.0, 1.18, 0.0]),
        i if i == MeshId::DeadArm as usize => gore::dead(&[2], [0.20, 1.27, 0.0]),
        i if i == MeshId::DeadForearm as usize => gore::dead(&[8], [0.205, 0.98, 0.0]),
        i if i == MeshId::DeadThigh as usize => gore::dead(&[4], [0.10, 0.70, 0.0]),
        i if i == MeshId::DeadShin as usize => gore::dead(&[6], [0.105, 0.28, 0.0]),
        i if i == MeshId::DeadArmRight as usize => gore::dead(&[3], [-0.20, 1.27, 0.0]),
        i if i == MeshId::DeadForearmRight as usize => gore::dead(&[9], [-0.205, 0.98, 0.0]),
        i if i == MeshId::DeadThighRight as usize => gore::dead(&[5], [-0.10, 0.70, 0.0]),
        i if i == MeshId::DeadShinRight as usize => gore::dead(&[7], [-0.105, 0.28, 0.0]),
        i if i == MeshId::XenoHead as usize => gore::xeno(&[1, 8, 9], [0.0, 1.50, 0.20]),
        i if i == MeshId::XenoTorso as usize => gore::xeno(&[0, 10, 11], [0.0, 1.10, 0.0]),
        i if i == MeshId::XenoArm as usize => gore::xeno(&[3], [0.30, 1.05, 0.04]),
        i if i == MeshId::XenoLeg as usize => gore::xeno(&[5], [0.16, 0.40, 0.0]),
        i if i == MeshId::XenoTail as usize => gore::xeno(&[6, 7], [0.0, 0.85, -1.10]),
        i if i == MeshId::PlasticCharge as usize => gadgets::c4(),
        i if i == MeshId::FireCharge as usize => gadgets::fire_charge(),
        i if i == MeshId::GasCharge as usize => gadgets::gas_charge(),
        i if i == MeshId::Claymore as usize => gadgets::claymore(),
        i if i == MeshId::SentryBase as usize => gadgets::sentry_base(),
        i if i == MeshId::SentryHead as usize => gadgets::sentry_head(),
        i if i == MeshId::SentryCase as usize => gadgets::sentry_case(),
        i if i == MeshId::LeoRack as usize => super::leo::rack(),
        i if i == MeshId::TerrainLeo as usize => super::leo::terrain(),
        i if i == MeshId::TerrainProving as usize => proving::floor(),
        i if i == MeshId::ProvingSigns as usize => proving::signs(),
        i if i == MeshId::TerrainEffects as usize => effects_lab::ground(),
        i if i == MeshId::EffectsSigns as usize => effects_lab::signs(),
        i if i == MeshId::TerrainSnowTown as usize => snowtown::ground(),
        i if i == MeshId::SnowTownIce as usize => ice::sheet(),
        i if i == MeshId::IceCracks as usize => ice::cracks(),
        i if i == MeshId::IcePlate as usize => ice::plate(),
        i if i == MeshId::GroundPatches as usize => {
            let pool = craters::pool();
            MeshData { vertices: pool.vertices, indices: pool.indices }
        }
        i if i == MeshId::SnowTownDetail as usize => snowtown::detail(),
        i if i == MeshId::TerrainAmoeba as usize => amoeba::terrain(),
        i if i == MeshId::AmoebaWater as usize => amoeba::water(),
        i if i == MeshId::AmoebaBarn as usize => amoeba_farm::barn(),
        i if i == MeshId::AmoebaRoads as usize => amoeba_ground::roads(),
        i if i == MeshId::AmoebaShore as usize => amoeba_ground::shore(),
        i if i == MeshId::AmoebaKelp as usize => amoeba_ground::kelp(),
        i if i == MeshId::AmoebaReeds as usize => amoeba_ground::reeds(),
        i if i == MeshId::AmoebaCorn as usize => amoeba_ground::corn(),
        i if i == MeshId::AmoebaWoods as usize => amoeba_ground::woods(),
        i if i == MeshId::AmoebaSilo as usize => amoeba_farm::silo(),
        i if i == MeshId::AmoebaFarHouse as usize => amoeba_farm::far_house(false),
        i if i == MeshId::AmoebaFarGable as usize => amoeba_farm::far_house(true),
        i if i == MeshId::AmoebaPane as usize => amoeba_farm::pane(),
        i if i == MeshId::AmoebaShards as usize => amoeba_farm::shards(),
        i if i == MeshId::AmoebaSurface as usize => amoeba::surface(),
        i if i == MeshId::AmoebaCreep as usize => amoeba_ground::creep(),
        i if i == MeshId::AmoebaCavern as usize => amoeba::cavern(),
        i if i == MeshId::AmoebaBody as usize => amoeba_creatures::alpha::larva(),
        i if i == MeshId::AmoebaFish as usize => amoeba_creatures::fish(),
        i if i == MeshId::AmoebaFrog as usize => amoeba_creatures::frog(),
        i if i == MeshId::AmoebaInsect as usize => amoeba_creatures::insect(),
        i if i == MeshId::AmoebaDog as usize => amoeba_creatures::dog(),
        i if i == MeshId::AmoebaCow as usize => amoeba_creatures::cow(),
        i if i == MeshId::AmoebaCocoon as usize => amoeba_creatures::wall_cocoon(),
        i if i == MeshId::AmoebaStalker as usize => amoeba_creatures::alpha::stalker(),
        i if i == MeshId::AmoebaPredator as usize => amoeba_creatures::alpha::predator(),
        i if i == MeshId::AmoebaApex as usize => amoeba_creatures::alpha::apex(),
        i if i == MeshId::AmoebaLeaper as usize => amoeba_creatures::strains::leaper(),
        i if i == MeshId::AmoebaAbductor as usize => amoeba_creatures::strains::abductor(),
        i if i == MeshId::AmoebaSpitter as usize => amoeba_creatures::strains::spitter(),
        i if i == MeshId::AmoebaBrute as usize => amoeba_creatures::strains::brute(),
        i if i == MeshId::AmoebaFist as usize => amoeba_creatures::strains::fist(),
        i if i == MeshId::AmoebaMaw as usize => amoeba_creatures::strains::maw(),
        i if i == MeshId::AmoebaGrowth as usize => amoeba_creatures::strains::growth(),
        i if i == MeshId::AmoebaLink as usize => amoeba_creatures::parts::link(),
        i if i == MeshId::AmoebaTip as usize => amoeba_creatures::parts::tip(),
        i if i == MeshId::AmoebaLimb as usize => amoeba_creatures::parts::limb(),
        i if i == MeshId::AmoebaFoot as usize => amoeba_creatures::parts::foot(),
        i if i == MeshId::AmoebaBlade as usize => amoeba_creatures::parts::blade(),
        i if i == MeshId::AmoebaJaw as usize => amoeba_creatures::parts::jaw(),
        i if i == MeshId::AmoebaRibs as usize => amoeba_creatures::parts::ribs(),
        i if i == MeshId::AmoebaRipple as usize => amoeba_creatures::parts::ripple(),
        i if i == MeshId::AmoebaMark as usize => amoeba_creatures::parts::mark(),
        i if i == MeshId::AmoebaFishTail as usize => amoeba_creatures::fish_tail(),
        i if i == MeshId::AmoebaDogLeg as usize => amoeba_creatures::dog_leg(),
        i if i == MeshId::AmoebaCowLeg as usize => amoeba_creatures::cow_leg(),
        i if i == MeshId::HollowFloor as usize => hollow::floor(),
        i if i == MeshId::HollowWalls as usize => hollow::shell(),
        i if i == MeshId::HollowCeiling as usize => hollow::ceiling(),
        i if i == MeshId::HollowDig as usize => hollow::dig(),
        i if i == MeshId::DoorLeaf as usize => hollow::door_leaf(),
        i if i == MeshId::DoorFrame as usize => hollow::door_frame(),
        i if i == MeshId::HollowPanel as usize => hollow::panel(),
        i if i == MeshId::HollowTank as usize => hollow::tank(false),
        i if i == MeshId::HollowTankBroken as usize => hollow::tank(true),
        i if i == MeshId::HollowPlinth as usize => hollow::plinth(),
        i if i == MeshId::HollowCore as usize => hollow::core(),
        i if i == MeshId::CityPolice as usize => civic::police(),
        i if i == MeshId::CityHospital as usize => civic::hospital(),
        i if i == MeshId::CityMall as usize => civic::mall(),
        i if i == MeshId::CityBarracks as usize => civic::barracks(),
        i if i == MeshId::BareTorso as usize => passerby::bare_torso(),
        i if i == MeshId::BareShin as usize => passerby::bare_shin(),
        i if i == MeshId::Swimsuit as usize => passerby::swimsuit(),
        i if i == MeshId::Shorts as usize => passerby::shorts(),
        i if i == MeshId::BeachTowel as usize => bigcity::towel(),
        i if i == MeshId::VolleyNet as usize => bigcity::volley_net(),
        i if i == MeshId::BeachBall as usize => bigcity::beach_ball(),
        i if (MeshId::ArmPistol as usize..=MeshId::ArmLuger as usize).contains(&i) => arsenal::weapon(i - MeshId::ArmPistol as usize),
        i if i == MeshId::ViaductSpan as usize => viaduct::build(viaduct::Part::Span, 0),
        i if i == MeshId::ViaductJoin as usize => viaduct::build(viaduct::Part::Join, 0),
        i if i == MeshId::ViaductRise as usize => viaduct::build(viaduct::Part::Rise, 0),
        i if i == MeshId::ViaductFoot as usize => viaduct::build(viaduct::Part::Foot, 0),
        i if i == MeshId::ViaductRamp as usize => viaduct::build(viaduct::Part::Ramp, 0),
        i if i == MeshId::LabSigns as usize => model_lab::signs(),
        i if i == MeshId::LabFloor as usize => model_lab::floor(),
        i if (MeshId::LabRifle as usize..MeshId::LabSigns as usize).contains(&i) => model_lab::imported(i - MeshId::LabRifle as usize),
        i if i == MeshId::VaultFloor as usize => vault::floor(),
        i if i == MeshId::VaultUpper as usize => vault::upper(),
        i if i == MeshId::VaultLower as usize => vault::lower(),
        i if i == MeshId::VaultHalls as usize => vault::halls(),
        i if i == MeshId::VaultHall as usize => vault::hall_of_hands(),
        i if i == MeshId::VaultCeiling as usize => vault::ceiling(),
        i if i == MeshId::VaultPipes as usize => vault::pipes(),
        i if i == MeshId::VaultWater as usize => vault::water(),
        i if i == MeshId::VaultSlab as usize => vault::slab(),
        i if i == MeshId::VaultHands as usize => vault::hands(),
        i if i == MeshId::VaultColumn as usize => vault::column(),
        i if i == MeshId::VaultLeaf as usize => vault::leaf(),
        i if i == MeshId::VaultPlug as usize => vault::plug(),
        i if i == MeshId::SuitBody as usize => exosuit::body(),
        i if i == MeshId::SuitThigh as usize => exosuit::thigh(),
        i if i == MeshId::SuitShin as usize => exosuit::shin(),
        i if i == MeshId::SuitArm as usize => exosuit::arm(),
        i if i == MeshId::SuitCannon as usize => exosuit::cannon(),
        i if i == MeshId::SuitBarrels as usize => exosuit::barrels(),
        i if i == MeshId::SuitTorch as usize => exosuit::torch(),
        i if i == MeshId::SuitCockpit as usize => exosuit::cockpit(),
        i if i == MeshId::VanguardBody as usize => vanguard::body(),
        i if i == MeshId::VanguardHead as usize => vanguard::head(),
        i if i == MeshId::VanguardUpperArm as usize => vanguard::upper_arm(),
        i if i == MeshId::VanguardForearm as usize => vanguard::forearm(),
        i if i == MeshId::VanguardThigh as usize => vanguard::thigh(),
        i if i == MeshId::VanguardShin as usize => vanguard::shin(),
        i if i == MeshId::VanguardBlade as usize => vanguard::blade(),
        i if i == MeshId::VanguardCapeSeg as usize => vanguard::cape_segment(),
        i if i == MeshId::VanguardScarfSeg as usize => vanguard::scarf_segment(),
        i if i == MeshId::Creep as usize => chimera::flesh::creep(),
        i if i == MeshId::Scarab as usize => tag_material(insects::rounded(insects::scarab()), MAT_CHITIN),
        i if i == MeshId::Mantis as usize => tag_material(insects::rounded(insects::mantis()), MAT_CHITIN),
        i if i == MeshId::HiveQueen as usize => tag_material(insects::rounded(insects::queen()), MAT_CHITIN),
        i if i == MeshId::SandWorm as usize => tag_material(insects::rounded(insects::worm()), MAT_SKIN),
        i if i == MeshId::Tyrant as usize => tag_material(insects::rounded(insects::tyrant()), MAT_SKIN),
        i if i == MeshId::BuilderDroid as usize => tag_material(insects::builder(), MAT_PAINT),
        i if i == MeshId::Backpack as usize => loot::backpack(),
        i if i == MeshId::JerryCan as usize => loot::jerry_can(),
        i if i == MeshId::MedCase as usize => loot::med_case(),
        i if i == MeshId::AmmoCan as usize => loot::ammo_can(),
        i if i == MeshId::TerrainXenoPrime as usize => xenoprime::terrain(),
        i if i == MeshId::XenoPrimeDrone as usize => xenoprime::drone(0),
        i if i == MeshId::XenoPrimeWarrior as usize => xenoprime::warrior(0),
        i if i == MeshId::XenoPrimeWarriorLod as usize => xenoprime::warrior(1),
        i if i == MeshId::XenoPrimeQueen as usize => xenoprime::queen(),
        i if i == MeshId::XenoPrimeEgg as usize => xenoprime::ovomorph(),
        i if i == MeshId::XenoPrimeFacehugger as usize => xenoprime::facehugger(),
        i if i == MeshId::TerrainDevonian as usize => devonian::terrain(),
        i if i == MeshId::DevonianSurface as usize => devonian::surface(),
        i if i == MeshId::DevonianArmor as usize => devonian::armor(),
        i if i == MeshId::DevonianJaw as usize => devonian::jaw(),
        i if i == MeshId::DevonianTrunk as usize => devonian::trunk(),
        i if i == MeshId::DevonianTail as usize => devonian::tail(),
        i if i == MeshId::DevonianFin as usize => devonian::fin(),
        i if i == MeshId::DevonianAmmonoid as usize => devonian::ammonoid(),
        i if i == MeshId::DevonianTrilobite as usize => devonian::trilobite(),
        i if i == MeshId::DevonianCrinoid as usize => devonian::crinoid(),
        i if i == MeshId::DevonianCoral as usize => devonian::coral(),
        i if i == MeshId::DevonianSponge as usize => devonian::sponge(),
        i if i == MeshId::TerrainAirfield as usize => terrain::airfield(),
        i if i == MeshId::ChinookHull as usize => chinook::chinook_hull(),
        i if i == MeshId::ChinookRotor as usize => chinook::chinook_rotor(),
        i if i == MeshId::ChinookRamp as usize => chinook::chinook_ramp(),
        i if i == MeshId::DoorMinigun as usize => chinook::door_minigun(),
        i if i == MeshId::TractorHull as usize => tractor::tractor_hull(),
        i if i == MeshId::LightPlane2 as usize => planes::light_plane_2(),
        i if i == MeshId::UtilityPlane8 as usize => planes::utility_plane_8(),
        i if i == MeshId::Ac130Gunship as usize => planes::ac130_gunship(),
        i if i == MeshId::MilitaryDrone as usize => planes::military_drone(),
        i if i == MeshId::SpaceFighter as usize => spacecraft::space_fighter(),
        i if i == MeshId::SpaceShuttle as usize => spacecraft::space_shuttle(),
        i if i == MeshId::CorvetteHull as usize => warships::corvette_hull(),
        i if i == MeshId::DestroyerHull as usize => warships::destroyer_hull(),
        i if i == MeshId::NavalTurret as usize => warships::naval_turret(),
        _ => catalog::build(id).unwrap_or_else(|| unreachable!("mesh id {id} has no builder")),
    }
}

fn traits(id: usize) -> MeshTraits {
    use MeshId::*;
    let any = |list: &[MeshId]| list.iter().any(|&m| m as usize == id);
    if id == LocalWater as usize {
        return MeshTraits { kind: MeshKind::Full, water: true, casts_shadow: false, organic: false, shadow_mesh: None };
    }
    let kind = if any(&[Terrain, TerrainAlien, TerrainXenoPrime, TerrainWaste, TerrainRefinery, TerrainJungle, TerrainIce, FortressIsle, TerrainNormandy, TerrainLab, LabYard, LabFloor, TerrainLeo, TerrainProving, TerrainEffects, TerrainSnowTown, TerrainAmoeba, TerrainWaterLab, TerrainChimera, TerrainDevonian, TerrainAirfield]) {
        MeshKind::Terrain
    } else if any(&[ZombieLod, XenomorphLod, XenoSpitterLod, XenoPrimeWarriorLod, Raptor, Rex, Squid, Android, Juggernaut, Sentinel, Walker, Scarab, Mantis, HiveQueen, SandWorm, Tyrant, BuilderDroid, Amalgam, Sower, Harpy, Lurker, BroodSac, ChimeraHeart]) {
        MeshKind::Creature
    } else if any(&[VaultFloor, VaultUpper, VaultLower, VaultHalls, VaultHall, VaultCeiling, VaultWater, HollowFloor, HollowWalls, HollowCeiling, HollowDig, ZombieUnified, XenomorphUnified, XenoSpitter, XenoPrimeDrone, XenoPrimeWarrior, XenoPrimeQueen, Tree, TreeLod, TerrainCity, TerrainWall, TerrainTown, TerrainSiege, SnowTownIce, SnowTownDetail, IceCracks, AmoebaWater, AmoebaCavern, AmoebaRoads, AmoebaKelp, AmoebaReeds, AmoebaCorn, AmoebaWoods, AmoebaFarHouse, AmoebaFarGable, AmoebaPane, AmoebaShards, AmoebaSurface, AmoebaCreep, OfficeRibs, Carrier, Sea, WaterLabSea, DevonianSurface, Seabed, Islet, SelectRing, AmoebaRipple, AmoebaMark, RiverWater, JungleTree, Palm, Fern, StreetTree, Bay, Outskirts, Sagebrush, Yucca, Frond, AlienRiver, ChimeraLake, Drifter, Skimmer, SkimmerWing, Oak, Birch, Willow, Bush, FlowerBush, Reeds, FallenLog, Stump]) {
        MeshKind::Full
    } else if any(&[GrassPatch]) {
        MeshKind::Grass
    } else if any(&[AmoebaBarn, AmoebaShore, BarbedWire, RazorWire, Tenement, Brownstone, Masonry, AdBlock, Exchange, House, HouseGable, Fence, CornerShop, Gantry, Podium, CityPolice, CityHospital, CityMall, CityBarracks, RoadSign, Parasol, Lifeguard, LaserWire, Windmill, WaterTower, VolleyNet, ViaductSpan, ViaductJoin, ViaductRise, ViaductFoot, ViaductRamp]) || studio_props::is_thin(id) {
        MeshKind::Thin
    } else {
        catalog::kind(id).unwrap_or(MeshKind::Static)
    };
    let flat = any(&[VaultFloor, VaultUpper, VaultLower, VaultHalls, VaultHall, VaultCeiling, VaultWater, VaultPipes, SuitCockpit, HollowFloor, HollowWalls, HollowCeiling, HollowDig, TerrainCity, TerrainWall, TerrainTown, TerrainSiege, SnowTownIce, SnowTownDetail, IceCracks, IcePlate, AmoebaWater, AmoebaCavern, AmoebaRoads, AmoebaKelp, AmoebaReeds, AmoebaCorn, AmoebaWoods, AmoebaFarHouse, AmoebaFarGable, AmoebaPane, AmoebaShards, AmoebaSurface, AmoebaCreep, TerrainProving, RazorWire, LooseBags, FallenA, FallenB, ColonyGround, Islet, Sea, WaterLabSea, DevonianSurface, Seabed, SelectRing, AmoebaRipple, AmoebaMark, RiverWater, AlienRiver, ChimeraLake, Asteroid, Fern, Reeds, StormCloud, Tracer, Particle, BloodDrop, AcidDrop, Puddle, PuddleGlow, HiveTendrils, BarbedWire, Rubble, Cabin, DropshipCabin, LabHoop, Bay, Outskirts, Sagebrush, Yucca, Frond, Highway, LaserWire, Mines, MinesAlloy, RoomWood, RoomStone, RoomCloth]);
    MeshTraits {
        kind,
        organic: any(&[MossRock, RockSlab, RockSpire, RockPile, Mesa, Butte, RockArch, Boulder, HiveBlock, HiveRoof, HiveMouth, AlienHiveSpire, HiveArch, ResinWall, HiveTendrils, HexComb, HiveTower, HiveMound, RibArch, SporePod, Crawler, Asteroid, XenoPrimeEgg, XenoPrimeFacehugger]),
        casts_shadow: !flat && catalog::casts_shadow(id) && !matches!(kind, MeshKind::Terrain | MeshKind::Grass),
        water: any(&[Sea, WaterLabSea, DevonianSurface, RiverWater, AlienRiver, ChimeraLake, Bay, VaultWater, SnowTownIce, AmoebaWater, AmoebaPane, AmoebaShards]),
        // Conifer shadows are soft blobs at 8 cm per texel: the LOD tree is enough.
        shadow_mesh: any(&[Tree]).then_some(TreeLod.into()),
    }
}

/// Number of dynamic mesh slots reserved for `MODEL SHOWCASE` live `.glb` hot-reload.
pub const STUDIO_SLOTS: usize = 8;

/// Mesh of tile `k` of the maps made in the editor. The slots of the studio and `kits` go after them.
pub fn custom_tile(k: usize) -> MeshIndex {
    MeshIndex(foliage::first() + foliage::count() + k)
}

/// Dynamic mesh slot `k` (`0..STUDIO_SLOTS`) reserved for `MODEL SHOWCASE` live `.glb` assets.
pub fn studio_slot(k: usize) -> MeshIndex {
    MeshIndex(foliage::first() + foliage::count() + custom::MOST_TILES + k)
}

/// Material IDs live on vertices, so each gallery cube needs a distinct mesh.
pub fn gallery_cube(k: usize) -> MeshIndex {
    MeshIndex(kits::first() + kits::count() + remains::count() + k)
}

/// Builds every mesh in `MeshId` order, then those of `city_meshes`, of `town`, the ground tiles, the plants of `foliage`, those of the maps made in the editor, the dynamic studio showcase slots, `kits` and `remains`, and prepares them for the GPU.
pub fn build_all_meshes() -> Vec<OptimizedMesh> {
    let imported = assets::load();
    let first = city_meshes::count();
    let tiles = first + town::count();
    let plants = tiles + ground_tiles::count();
    let made = plants + foliage::count();
    let kit = made + custom::MOST_TILES + STUDIO_SLOTS;
    let cut = kit + kits::count();
    let gallery = cut + remains::count();
    let materials = &super::texture_lab::ENGINE_MATS;
    let meshes = build_parallel(MeshId::ALL_COUNT + gallery + materials.len(), |id| match id.checked_sub(MeshId::ALL_COUNT) {
        Some(k) if k >= gallery => {
            let mut cube = wiel_engine::mesh::builder::MeshBuilder::new(materials[k - gallery].1);
            cube.bx(glam::Vec3::ZERO, glam::Vec3::ONE, [1.0; 3]);
            optimize(cube.finish_raw(), MeshTraits { casts_shadow: true, ..Default::default() })
        }
        Some(k) if k >= cut => optimize(remains::piece(k - cut), MeshTraits { casts_shadow: true, ..Default::default() }),
        Some(k) if k >= kit => optimize(kits::build(k - kit), kits::traits(k - kit)),
        Some(k) if k >= made => custom::placeholder(),
        Some(k) if k >= plants => optimize(foliage::build(k - plants), foliage::traits(k - plants)),
        Some(k) if k >= tiles => optimize(ground_tiles::build(k - tiles), ground_tiles::traits()),
        Some(k) if k >= first => optimize(town::build(k - first), town::traits(k - first)),
        Some(k) => optimize(city_meshes::build(k), city_meshes::traits(k)),
        None if keeps_order(id) => ready(id),
        // The alien of `assets` was replaced by the one of `creatures`
        None => optimize(imported[id].clone().filter(|_| id != MeshId::XenomorphUnified as usize && id != MeshId::XenomorphLod as usize).unwrap_or_else(|| build(id)), traits(id)),
    });
    for (id, mesh) in meshes.iter().enumerate().take(MeshId::ALL_COUNT) {
        craters::learn(id, mesh);
        ice::learn(id, mesh);
    }
    meshes
}

/// Meshes that are written while playing: their vertices stay as they were made.
fn keeps_order(id: usize) -> bool {
    [MeshId::GroundPatches, MeshId::SnowTownIce, MeshId::IceCracks].iter().any(|&m| m as usize == id)
}

/// Mesh `id` as it is sent, for those that no file replaces.
fn ready(id: usize) -> OptimizedMesh {
    if id == MeshId::GroundPatches as usize {
        craters::pool()
    } else if keeps_order(id) {
        ice::in_order(build(id), traits(id))
    } else {
        optimize(build(id), traits(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Triangle budgets protect the TOASTER target: hordes are bounded by the LOD meshes.
    #[test]
    fn meshes_are_valid_and_within_budget() {
        let meshes = build_parallel(MeshId::ALL_COUNT, build);
        assert_eq!(meshes.len(), MeshId::ALL_COUNT);
        for (id, m) in meshes.iter().enumerate() {
            let tris = m.indices.len() / 3;
            println!("mesh {id:2}: {:6} verts {tris:6} tris", m.vertices.len());
            assert!(!m.vertices.is_empty() && m.indices.len() % 3 == 0, "mesh {id} is empty or malformed");
            assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()), "mesh {id} index out of range");
            assert!(m.vertices.iter().all(|v| v.position.iter().all(|c| c.is_finite())), "mesh {id} has NaN");
        }
        let tris = |id: MeshId| meshes[id as usize].indices.len() / 3;
        assert!(tris(MeshId::ZombieLod) <= 1_400);
        assert!(tris(MeshId::XenomorphLod) <= 1_800);
        assert!(tris(MeshId::TreeLod) <= 200);
        assert!(tris(MeshId::GrassPatch) <= 600);
        // Beast rigs: the part id range selects the species animation in anim_beast.wgsl.
        for (id, lo, hi) in [
            (MeshId::Raptor, 0, 6),
            (MeshId::Rex, 116, 121),
            (MeshId::Squid, 16, 27),
            (MeshId::Android, 32, 37),
            (MeshId::Juggernaut, 32, 37),
            (MeshId::Sentinel, 48, 57),
            (MeshId::Walker, 64, 70),
            (MeshId::Scarab, 80, 90),
            (MeshId::Mantis, 80, 90),
            (MeshId::HiveQueen, 80, 90),
            (MeshId::SandWorm, 96, 98),
            (MeshId::Amalgam, 32, 37),
            (MeshId::Sower, 16, 27),
            (MeshId::Harpy, 100, 103),
            (MeshId::Lurker, 104, 110),
            (MeshId::BroodSac, 112, 114),
            (MeshId::ChimeraHeart, 112, 114),
            (MeshId::Tyrant, 0, 6),
            (MeshId::BuilderDroid, 32, 37),
        ] {
            let verts = &meshes[id as usize].vertices;
            assert!(verts.iter().all(|v| (lo..=hi).contains(&v.normal[3])), "{id:?} part out of range");
            assert!(verts.iter().any(|v| v.color[3] == wiel_engine::types::MAT_GLOW), "{id:?} has no glow");
        }
        // Ground meshes stay at y >= 0 on the flat city.
        assert!(meshes[MeshId::TerrainCity as usize].vertices.iter().all(|v| v.position[1] >= 0.0));
    }

    /// Triangle winding must agree with the shading normals (area weighted).
    #[test]
    fn winding_matches_normals() {
        for (id, m) in build_parallel(MeshId::ALL_COUNT, build).iter().enumerate() {
            let (mut good, mut bad) = (0.0f32, 0.0f32);
            for t in m.indices.chunks_exact(3) {
                let v: [&wiel_engine::types::Vertex; 3] = [0, 1, 2].map(|k| &m.vertices[t[k] as usize]);
                let p = v.map(|v| glam::Vec3::from_array(v.position));
                let n: glam::Vec3 = v.iter().map(|v| glam::Vec3::new(v.normal[0] as f32, v.normal[1] as f32, v.normal[2] as f32)).sum();
                let g = (p[1] - p[0]).cross(p[2] - p[0]);
                if g.length_squared() < 1e-14 {
                    continue;
                }
                // Two-sided foliage blades intentionally contain one flipped copy.
                if v[0].color[3] == wiel_engine::types::MAT_FOLIAGE || v[0].color[3] == wiel_engine::types::MAT_BARK {
                    continue;
                }
                if g.dot(n) > 0.0 { good += g.length() } else { bad += g.length() }
            }
            println!("winding {id:2}: {:.4}", bad / (good + bad).max(1e-9));
            assert!(bad <= good * 0.02, "mesh {id}: {bad} m2 inverted of {}", good + bad);
        }
    }
}
