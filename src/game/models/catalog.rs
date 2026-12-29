//! Models that need nothing but a line here: mesh, size, budget and builder. The editor takes its
//! pages from this list, and the insides of the buildings take the solid boxes.
//!
//! Every model stands on y = 0, centered, with its front toward +Z.

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::mesh::builder::{hash2, Rgb};
use wiel_engine::mesh::MeshKind;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::{InstanceRaw, MeshData};

use super::{food, furniture as f};
use crate::game::ids::MeshId;
use crate::game::world::Kit;

pub struct Model {
    pub mesh: MeshId,
    /// Page of the editor.
    pub page: &'static str,
    /// Name in saved maps: never change it.
    pub name: &'static str,
    pub label: &'static str,
    /// Real width, height and depth in meters. It is also the solid box of what does not lie on something.
    pub size: Vec3,
    /// Kilograms.
    pub mass: f32,
    /// Triangles at full detail, at most.
    #[cfg_attr(not(test), allow(dead_code))]
    pub budget: u32,
    /// Legs and bars that must not disappear with distance.
    pub thin: bool,
    pub build: fn() -> MeshData,
}

const LIVING: &str = "LIVING ROOM";
const BEDROOM: &str = "BEDROOM";
const ROOMS: &str = "KITCHEN AND BATH";
const WORK: &str = "WORK";
const SHOP: &str = "SHOP";
const GOODS: &str = "GOODS";
const FOOD: &str = "FOOD";

#[allow(clippy::too_many_arguments)]
const fn m(mesh: MeshId, page: &'static str, name: &'static str, label: &'static str, (w, h, d): (f32, f32, f32), mass: f32, budget: u32, thin: bool, build: fn() -> MeshData) -> Model {
    Model { mesh, page, name, label, size: Vec3::new(w, h, d), mass, budget, thin, build }
}

/// In the order of `MeshId`, from its first one. Models of a page go together.
pub const MODELS: [Model; 41] = [
    m(MeshId::Sofa, LIVING, "sofa", "SOFA", (1.6, 0.85, 0.90), 48.0, 1800, false, f::sofa),
    m(MeshId::BedDouble, BEDROOM, "bed_double", "DOUBLE BED", (1.60, 0.95, 2.10), 60.0, 1800, false, || f::bed(1.60)),
    m(MeshId::BedSingle, BEDROOM, "bed_single", "SINGLE BED", (1.0, 0.95, 2.10), 36.0, 1800, false, || f::bed(1.0)),
    m(MeshId::DiningTable, LIVING, "table", "TABLE", (1.40, 0.75, 0.90), 28.0, 700, true, f::dining_table),
    m(MeshId::WoodChair, LIVING, "chair", "CHAIR", (0.45, 0.90, 0.50), 5.0, 800, true, f::wood_chair),
    m(MeshId::SwivelChair, WORK, "swivel_chair", "OFFICE CHAIR", (0.66, 1.10, 0.66), 12.0, 1700, true, f::swivel_chair),
    m(MeshId::Wardrobe, BEDROOM, "wardrobe", "WARDROBE", (1.0, 2.0, 0.60), 65.0, 1100, false, f::wardrobe),
    m(MeshId::Drawers, BEDROOM, "drawers", "DRAWERS", (0.90, 0.80, 0.45), 32.0, 1100, false, f::drawers),
    m(MeshId::Bookcase, LIVING, "bookcase", "BOOKCASE", (1.0, 1.90, 0.32), 38.0, 1500, false, f::bookcase),
    m(MeshId::KitchenCounter, ROOMS, "counter", "SINK", (1.20, 1.16, 0.62), 60.0, 1400, false, f::kitchen_counter),
    m(MeshId::Stove, ROOMS, "stove", "STOVE", (0.60, 0.95, 0.62), 50.0, 1400, false, f::stove),
    m(MeshId::Fridge, ROOMS, "fridge", "FRIDGE", (0.70, 1.85, 0.70), 70.0, 700, false, f::fridge),
    m(MeshId::Toilet, ROOMS, "toilet", "TOILET", (0.40, 0.80, 0.68), 30.0, 1500, false, f::toilet),
    m(MeshId::Washbasin, ROOMS, "washbasin", "WASHBASIN", (0.55, 1.02, 0.46), 18.0, 1200, false, f::washbasin),
    m(MeshId::Television, LIVING, "television", "TELEVISION", (1.20, 1.15, 0.40), 30.0, 800, false, f::television),
    m(MeshId::PottedPlant, LIVING, "potted_plant", "PLANT", (0.70, 1.15, 0.70), 12.0, 950, true, f::potted_plant),
    m(MeshId::OfficeDesk, WORK, "desk", "DESK", (1.50, 0.74, 0.75), 35.0, 900, false, f::office_desk),
    m(MeshId::Computer, WORK, "computer", "COMPUTER", (0.72, 0.48, 0.52), 9.0, 900, false, f::computer),
    m(MeshId::FilingCabinet, WORK, "filing", "FILES", (0.46, 1.32, 0.62), 30.0, 600, false, f::filing_cabinet),
    m(MeshId::Locker, WORK, "locker", "LOCKER", (0.60, 1.90, 0.55), 34.0, 700, false, f::locker),
    m(MeshId::ShopShelf, SHOP, "shop_shelf", "SHELF", (1.0, 1.75, 0.80), 42.0, 750, false, f::shop_shelf),
    m(MeshId::DrinksFridge, SHOP, "drinks", "DRINKS", (1.25, 2.0, 0.75), 120.0, 4000, false, f::drinks_fridge),
    m(MeshId::Checkout, SHOP, "checkout", "CHECKOUT", (0.80, 1.30, 2.20), 90.0, 1300, false, f::checkout),
    m(MeshId::FruitStand, SHOP, "fruit_stand", "FRUIT STAND", (0.90, 0.90, 1.30), 38.0, 750, false, f::fruit_stand),
    m(MeshId::FruitPile, GOODS, "fruit_pile", "FRUIT", (0.80, 0.27, 1.16), 60.0, 3400, false, f::fruit_pile),
    m(MeshId::GoodsCans, GOODS, "goods_cans", "CANS", (0.92, 0.22, 0.23), 16.0, 1850, false, f::goods_cans),
    m(MeshId::GoodsBoxes, GOODS, "goods_boxes", "BOXES", (0.92, 0.32, 0.20), 6.0, 600, false, f::goods_boxes),
    m(MeshId::GoodsBottles, GOODS, "goods_bottles", "BOTTLES", (0.92, 0.31, 0.20), 14.0, 1600, false, f::goods_bottles),
    m(MeshId::Booth, SHOP, "booth", "BOOTH", (1.20, 1.0, 0.60), 40.0, 600, false, f::booth),
    m(MeshId::Grill, ROOMS, "grill", "GRILL", (1.40, 1.05, 0.75), 55.0, 1500, false, f::grill),
    m(MeshId::HospitalBed, WORK, "hospital_bed", "HOSPITAL BED", (0.95, 1.05, 2.10), 80.0, 2200, true, f::hospital_bed),
    m(MeshId::DripStand, WORK, "drip", "DRIP STAND", (0.48, 1.90, 0.47), 5.0, 900, true, f::drip_stand),
    m(MeshId::PalletLoad, SHOP, "pallet", "PALLET", (1.20, 1.15, 1.0), 350.0, 1500, false, f::pallet_load),
    m(MeshId::TinCan, FOOD, "tin_can", "CAN", (0.075, 0.110, 0.075), 0.45, 500, false, food::tin_can),
    m(MeshId::WaterBottle, FOOD, "water", "WATER", (0.066, 0.220, 0.066), 0.5, 700, false, food::water_bottle),
    m(MeshId::Bread, FOOD, "bread", "BREAD", (0.260, 0.090, 0.110), 0.5, 600, false, food::bread),
    m(MeshId::Apple, FOOD, "apple", "APPLE", (0.078, 0.075, 0.080), 0.2, 350, false, food::apple),
    m(MeshId::Bananas, FOOD, "bananas", "BANANAS", (0.175, 0.042, 0.098), 0.35, 500, false, food::bananas),
    m(MeshId::FieldRation, FOOD, "field_ration", "RATION", (0.209, 0.048, 0.124), 0.5, 400, false, food::field_ration),
    m(MeshId::BandageRoll, FOOD, "bandage", "BANDAGE", (0.082, 0.061, 0.092), 0.1, 550, false, food::bandage),
    m(MeshId::BroadleafPlant, LIVING, "broadleaf_plant", "BROADLEAF", (0.645, 1.10, 0.571), 14.0, 3200, false, f::broadleaf_plant),
];

const FIRST: usize = MODELS[0].mesh as usize;

fn find(id: usize) -> Option<&'static Model> {
    MODELS.get(id.checked_sub(FIRST)?)
}

/// Name and kilograms per cubic meter of the box of a model, for whoever wants to lift it.
pub fn weight(mesh: MeshId) -> Option<(&'static str, f32)> {
    find(mesh as usize).map(|m| (m.label, m.mass / (m.size.x * m.size.y * m.size.z)))
}

/// Size of the box of a model.
pub fn size(mesh: MeshId) -> Option<Vec3> {
    find(mesh as usize).map(|m| m.size)
}

/// How much a blow with it hurts, against that of something hard of the same weight.
pub fn hardness(mesh: MeshId) -> f32 {
    match find(mesh as usize) {
        Some(m) if m.mesh == MeshId::TinCan => 0.5,
        Some(m) if m.page == FOOD => 0.1,
        Some(m) if matches!(m.mesh, MeshId::Sofa | MeshId::BedDouble | MeshId::BedSingle | MeshId::FruitPile | MeshId::BroadleafPlant) => 0.4,
        _ => 1.0,
    }
}

pub fn build(id: usize) -> Option<MeshData> {
    find(id).map(|m| (m.build)())
}

/// Levels of detail of a model. Leaves would be the first thing to go, so plants keep them all.
pub fn kind(id: usize) -> Option<MeshKind> {
    find(id).map(|m| if m.mesh == MeshId::PottedPlant { MeshKind::Full } else if m.thin { MeshKind::Thin } else { MeshKind::Static })
}

/// Goods stand on shelves indoors: their shadow is not seen.
pub fn casts_shadow(id: usize) -> bool {
    find(id).map_or(true, |m| m.page != GOODS)
}

const fn kit(m: &Model) -> Kit {
    Kit { name: m.name, label: m.label, mesh: m.mesh, scale: Vec3::ONE, color: [1.0; 4], solid: if m.size.y < 0.4 { None } else { Some(m.size) }, stops_bullets: m.size.y > 1.0, bounds: None }
}

/// Goods are not drawn from behind, where the shelf hides them.
fn one_sided(mesh: MeshId) -> bool {
    matches!(mesh, MeshId::GoodsCans | MeshId::GoodsBoxes | MeshId::GoodsBottles)
}

/// Direction that looks to +Z after some quarter turns: +X after one.
pub fn quarter_turn(q: u8, v: Vec2) -> Vec2 {
    match q % 4 {
        0 => v,
        1 => Vec2::new(v.y, -v.x),
        2 => -v,
        _ => Vec2::new(-v.y, v.x),
    }
}

/// A model in its place inside a building.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Placed {
    pub mesh: MeshId,
    pub at: Vec3,
    /// Quarter turns from +Z toward +X.
    pub quarter: u8,
    pub tint: Rgb,
}

impl Placed {
    pub fn size(&self) -> Vec3 {
        find(self.mesh as usize).map_or(Vec3::ONE, |m| m.size)
    }

    /// Box of the model as it is turned.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let s = self.size();
        let half = if self.quarter % 2 == 1 { Vec3::new(s.z, 0.0, s.x) } else { Vec3::new(s.x, 0.0, s.z) } * 0.5;
        (self.at - half, self.at + half + Vec3::Y * s.y)
    }

    /// The same model in a building at `at` with some quarter turns.
    pub fn moved(&self, at: Vec3, turn: u8) -> Self {
        let p = quarter_turn(turn, Vec2::new(self.at.x, self.at.z));
        Self { at: at + Vec3::new(p.x, self.at.y, p.y), quarter: (self.quarter + turn) % 4, ..*self }
    }

    pub fn submit(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        if one_sided(self.mesh) && quarter_turn(self.quarter, Vec2::Y).dot(Vec2::new(eye.x - self.at.x, eye.z - self.at.z)) < 0.0 {
            return;
        }
        let size = self.size();
        let m = Mat4::from_rotation_translation(Quat::from_rotation_y(self.quarter as f32 * std::f32::consts::FRAC_PI_2), self.at);
        let [r, g, b] = self.tint;
        renderer.submit_static(self.mesh, InstanceRaw::new(m, [r, g, b, 1.0]), self.at + Vec3::Y * size.y * 0.5, size.length() * 0.5);
    }
}

/// What stands on the shelf `at` and `quarter`: one row of goods for each of its boards, some of them
/// empty. The same `seed` gives the same goods.
pub fn stock(at: Vec3, quarter: u8, seed: i32, mut put: impl FnMut(Placed)) {
    const COLORS: [Rgb; 6] = [[0.95, 0.42, 0.34], [1.05, 0.80, 0.36], [0.46, 0.66, 1.0], [0.50, 0.85, 0.44], [1.05, 1.05, 1.0], [1.0, 0.62, 0.38]];
    for side in 0..2u8 {
        for (row, y) in f::SHELF_ROWS.into_iter().enumerate() {
            let r = hash2(seed * 13 + row as i32 * 5, side as i32 + 3);
            if r > 0.90 {
                continue;
            }
            let mesh = match (r * 30.0) as usize {
                0..=8 => MeshId::GoodsCans,
                9..=19 => MeshId::GoodsBoxes,
                _ => MeshId::GoodsBottles,
            };
            let tint = if mesh == MeshId::GoodsBoxes { [1.0; 3] } else { COLORS[(r * 173.0) as usize % COLORS.len()] };
            let q = (quarter + side * 2) % 4;
            let out = quarter_turn(q, Vec2::Y * if row == 0 { 0.22 } else { 0.18 });
            put(Placed { mesh, at: at + Vec3::new(out.x, y, out.y), quarter: q, tint });
        }
    }
}

const PAGE_NAMES: [&str; 7] = [LIVING, BEDROOM, ROOMS, WORK, SHOP, GOODS, FOOD];

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut k = 0;
    while k < a.len() && k < b.len() && a[k] == b[k] {
        k += 1;
    }
    k == a.len() && k == b.len()
}

/// The models sorted by page, and where each page starts.
const SORTED: ([Kit; MODELS.len()], [usize; PAGE_COUNT + 1]) = {
    let mut kits = [const { kit(&MODELS[0]) }; MODELS.len()];
    let mut starts = [0; PAGE_COUNT + 1];
    let (mut n, mut p) = (0, 0);
    while p < PAGE_COUNT {
        let mut k = 0;
        while k < MODELS.len() {
            if same(MODELS[k].page, PAGE_NAMES[p]) {
                kits[n] = kit(&MODELS[k]);
                n += 1;
            }
            k += 1;
        }
        p += 1;
        starts[p] = n;
    }
    (kits, starts)
};
static KITS: [Kit; MODELS.len()] = SORTED.0;

pub const PAGE_COUNT: usize = PAGE_NAMES.len();

/// Page `k` of the editor with these models.
pub fn page(k: usize) -> (&'static str, &'static [Kit]) {
    (PAGE_NAMES[k], &KITS[SORTED.1[k]..SORTED.1[k + 1]])
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiel_engine::mesh::{optimize, MeshTraits};

    #[test]
    fn the_list_follows_the_mesh_ids() {
        for (k, m) in MODELS.iter().enumerate() {
            assert_eq!(m.mesh as usize, FIRST + k, "{}", m.name);
        }
        assert_eq!(FIRST + MODELS.len(), MeshId::Puddle as usize, "a new model goes right before `Puddle`");
        assert_eq!((0..PAGE_COUNT).map(|k| page(k).1.len()).sum::<usize>(), MODELS.len(), "a page is missing in PAGE_NAMES");
    }

    #[test]
    fn models_have_their_real_size_and_keep_to_their_budget() {
        let mut wrong = Vec::new();
        for m in &MODELS {
            let mesh = (m.build)();
            let (lo, hi) = mesh.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v.position.into()), hi.max(v.position.into())));
            let (size, tris) = (hi - lo, mesh.indices.len() as u32 / 3);
            println!("{:14} {tris:5} of {:5} tris, {size:.2} for {:.2}", m.name, m.budget, m.size);
            let off = ((lo + hi) * 0.5).with_y(0.0);
            if tris > m.budget {
                wrong.push(format!("{}: {tris} triangles", m.name));
            }
            if lo.y.abs() > 0.006 || ((size - m.size) / m.size).abs().max_element() > 0.05 || off.abs().cmpgt(m.size * 0.03 + 0.005).any() {
                wrong.push(format!("{}: {size:.3} instead of {:.3}, from {:.3}, off its middle {off:.3}", m.name, m.size, lo.y));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_placed_model_turns_with_its_building() {
        let sofa = Placed { mesh: MeshId::Sofa, at: Vec3::new(2.0, 1.0, 3.0), quarter: 0, tint: [1.0; 3] };
        let p = sofa.moved(Vec3::new(10.0, 0.0, 0.0), 1);
        assert_eq!((p.at, p.quarter), (Vec3::new(13.0, 1.0, -2.0), 1));
        let turned = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Vec3::Z;
        assert!((turned - Vec3::X).length() < 1e-5 && quarter_turn(1, Vec2::Y) == Vec2::X);
        let (lo, hi) = p.bounds();
        assert!(((hi - lo) - Vec3::new(0.90, 0.85, 1.6)).length() < 1e-4);
    }

    /// Goods stay on their shelf and do not run into the board over them.
    #[test]
    fn goods_fit_on_the_shelves() {
        let shelf = Placed { mesh: MeshId::ShopShelf, at: Vec3::ZERO, quarter: 1, tint: [1.0; 3] };
        let (lo, hi) = shelf.bounds();
        for seed in 0..40 {
            let mut n = 0;
            stock(shelf.at, shelf.quarter, seed, |p| {
                let (a, b) = p.bounds();
                assert!(a.cmpge(lo - 0.01).all() && b.cmple(hi + 0.01).all(), "{p:?}");
                let over = f::SHELF_ROWS.into_iter().find(|y| *y > a.y + 0.1).unwrap_or(hi.y);
                assert!(b.y < over - 0.01, "{p:?} under {over}");
                n += 1;
            });
            assert!((4..=8).contains(&n));
        }
    }

    /// Far away nobody pays for a chair.
    #[test]
    fn models_get_cheap_with_distance() {
        for m in &MODELS {
            let kind = kind(m.mesh as usize).unwrap();
            if kind == MeshKind::Full {
                assert!(m.budget < 1000, "{} is always drawn whole", m.name);
                continue;
            }
            let o = optimize((m.build)(), MeshTraits { kind, ..Default::default() });
            let (full, last) = (o.lods[0].range.len() / 3, o.lods[o.lods.len() - 1].range.len() / 3);
            println!("{:14} {:?}", m.name, o.lods.iter().map(|l| l.range.len() / 3).collect::<Vec<_>>());
            assert!(last * 5 <= full * 3 || full < 300, "{}: {last} of {full}", m.name);
        }
    }
}
