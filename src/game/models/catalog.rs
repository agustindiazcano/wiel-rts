//! Models that need nothing but a line here: mesh, size, budget and builder. The editor takes its
//! pages from this list, and the insides of the buildings take the solid boxes.
//!
//! Every model stands on y = 0, centered, with its front toward +Z.

use glam::Vec3;
use wiel_engine::types::MeshData;

use super::furniture as f;
use crate::game::ids::MeshId;
use crate::game::world::Kit;

pub struct Model {
    pub mesh: MeshId,
    /// Page of the editor.
    pub page: &'static str,
    /// Name in saved maps: never change it.
    pub name: &'static str,
    pub label: &'static str,
    /// Real width, height and depth in meters. It is also the solid box.
    pub size: Vec3,
    /// Triangles at full detail, at most.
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

#[allow(clippy::too_many_arguments)]
const fn m(mesh: MeshId, page: &'static str, name: &'static str, label: &'static str, (w, h, d): (f32, f32, f32), budget: u32, thin: bool, build: fn() -> MeshData) -> Model {
    Model { mesh, page, name, label, size: Vec3::new(w, h, d), budget, thin, build }
}

/// In the order of `MeshId`, from its first one. Models of a page go together.
pub const MODELS: [Model; 33] = [
    m(MeshId::Sofa, LIVING, "sofa", "SOFA", (1.6, 0.85, 0.90), 1800, false, f::sofa),
    m(MeshId::BedDouble, BEDROOM, "bed_double", "DOUBLE BED", (1.60, 0.95, 2.10), 1800, false, || f::bed(1.60)),
    m(MeshId::BedSingle, BEDROOM, "bed_single", "SINGLE BED", (1.0, 0.95, 2.10), 1800, false, || f::bed(1.0)),
    m(MeshId::DiningTable, LIVING, "table", "TABLE", (1.40, 0.75, 0.90), 700, true, f::dining_table),
    m(MeshId::WoodChair, LIVING, "chair", "CHAIR", (0.45, 0.90, 0.50), 800, true, f::wood_chair),
    m(MeshId::SwivelChair, WORK, "swivel_chair", "OFFICE CHAIR", (0.66, 1.10, 0.66), 1700, true, f::swivel_chair),
    m(MeshId::Wardrobe, BEDROOM, "wardrobe", "WARDROBE", (1.0, 2.0, 0.60), 1100, false, f::wardrobe),
    m(MeshId::Drawers, BEDROOM, "drawers", "DRAWERS", (0.90, 0.80, 0.45), 1100, false, f::drawers),
    m(MeshId::Bookcase, LIVING, "bookcase", "BOOKCASE", (1.0, 1.90, 0.32), 1500, false, f::bookcase),
    m(MeshId::KitchenCounter, ROOMS, "counter", "SINK", (1.20, 1.16, 0.62), 1400, false, f::kitchen_counter),
    m(MeshId::Stove, ROOMS, "stove", "STOVE", (0.60, 0.95, 0.62), 1400, false, f::stove),
    m(MeshId::Fridge, ROOMS, "fridge", "FRIDGE", (0.70, 1.85, 0.70), 700, false, f::fridge),
    m(MeshId::Toilet, ROOMS, "toilet", "TOILET", (0.40, 0.80, 0.68), 1500, false, f::toilet),
    m(MeshId::Washbasin, ROOMS, "washbasin", "WASHBASIN", (0.55, 1.02, 0.46), 1200, false, f::washbasin),
    m(MeshId::Television, LIVING, "television", "TELEVISION", (1.20, 1.15, 0.40), 800, false, f::television),
    m(MeshId::PottedPlant, LIVING, "potted_plant", "PLANT", (0.70, 1.15, 0.70), 950, true, f::potted_plant),
    m(MeshId::OfficeDesk, WORK, "desk", "DESK", (1.50, 0.74, 0.75), 900, false, f::office_desk),
    m(MeshId::Computer, WORK, "computer", "COMPUTER", (0.72, 0.48, 0.52), 900, false, f::computer),
    m(MeshId::FilingCabinet, WORK, "filing", "FILES", (0.46, 1.32, 0.62), 600, false, f::filing_cabinet),
    m(MeshId::Locker, WORK, "locker", "LOCKER", (0.60, 1.90, 0.55), 700, false, f::locker),
    m(MeshId::ShopShelf, SHOP, "shop_shelf", "SHELF", (1.0, 1.75, 0.80), 750, false, f::shop_shelf),
    m(MeshId::DrinksFridge, SHOP, "drinks", "DRINKS", (1.25, 2.0, 0.75), 4000, false, f::drinks_fridge),
    m(MeshId::Checkout, SHOP, "checkout", "CHECKOUT", (0.80, 1.30, 2.20), 1300, false, f::checkout),
    m(MeshId::FruitStand, SHOP, "fruit_stand", "FRUIT STAND", (0.90, 0.90, 1.30), 750, false, f::fruit_stand),
    m(MeshId::FruitPile, GOODS, "fruit_pile", "FRUIT", (0.80, 0.27, 1.16), 3400, false, f::fruit_pile),
    m(MeshId::GoodsCans, GOODS, "goods_cans", "CANS", (0.92, 0.22, 0.23), 1850, false, f::goods_cans),
    m(MeshId::GoodsBoxes, GOODS, "goods_boxes", "BOXES", (0.92, 0.32, 0.20), 600, false, f::goods_boxes),
    m(MeshId::GoodsBottles, GOODS, "goods_bottles", "BOTTLES", (0.92, 0.31, 0.20), 1600, false, f::goods_bottles),
    m(MeshId::Booth, SHOP, "booth", "BOOTH", (1.20, 1.0, 0.60), 600, false, f::booth),
    m(MeshId::Grill, ROOMS, "grill", "GRILL", (1.40, 1.05, 0.75), 1500, false, f::grill),
    m(MeshId::HospitalBed, WORK, "hospital_bed", "HOSPITAL BED", (0.95, 1.05, 2.10), 2200, true, f::hospital_bed),
    m(MeshId::DripStand, WORK, "drip", "DRIP STAND", (0.48, 1.90, 0.47), 900, true, f::drip_stand),
    m(MeshId::PalletLoad, SHOP, "pallet", "PALLET", (1.20, 1.15, 1.0), 1500, false, f::pallet_load),
];

const FIRST: usize = MODELS[0].mesh as usize;

fn find(id: usize) -> Option<&'static Model> {
    MODELS.get(id.checked_sub(FIRST)?)
}

pub fn build(id: usize) -> Option<MeshData> {
    find(id).map(|m| (m.build)())
}

pub fn is_thin(id: usize) -> bool {
    find(id).is_some_and(|m| m.thin)
}

/// Goods stand on shelves indoors: their shadow is not seen.
pub fn casts_shadow(id: usize) -> bool {
    find(id).map_or(true, |m| m.page != GOODS)
}

const fn kit(m: &Model) -> Kit {
    Kit { name: m.name, label: m.label, mesh: m.mesh, scale: Vec3::ONE, color: [1.0; 4], solid: Some(m.size), stops_bullets: m.size.y > 1.0, bounds: None }
}

const PAGE_NAMES: [&str; 6] = [LIVING, BEDROOM, ROOMS, WORK, SHOP, GOODS];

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
    use wiel_engine::mesh::{optimize, MeshKind, MeshTraits};

    #[test]
    fn the_list_follows_the_mesh_ids() {
        for (k, m) in MODELS.iter().enumerate() {
            assert_eq!(m.mesh as usize, FIRST + k, "{}", m.name);
        }
        assert_eq!(FIRST + MODELS.len(), MeshId::ALL_COUNT);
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

    /// Far away nobody pays for a chair.
    #[test]
    fn models_get_cheap_with_distance() {
        for m in &MODELS {
            let kind = if m.thin { MeshKind::Thin } else { MeshKind::Static };
            let o = optimize((m.build)(), MeshTraits { kind, ..Default::default() });
            let (full, last) = (o.lods[0].range.len() / 3, o.lods[o.lods.len() - 1].range.len() / 3);
            println!("{:14} {:?}", m.name, o.lods.iter().map(|l| l.range.len() / 3).collect::<Vec<_>>());
            assert!(last * 5 <= full * 3, "{}: {last} of {full}", m.name);
        }
    }
}
