//! Universal per-vehicle cargo inventory built on top of `crate::game::items::Pack`.
//!
//! Every vehicle owns a `VehicleCargo` whose usable grid is bounded by its `CargoClass`.
//! All operations are zero-allocation in the hot path and preserve item integrity during transfers.

use crate::game::items::{self, Item, ItemKind, Pack, Spot};
use crate::game::vehicles::VehicleKind;
use crate::game::weapons::WeaponKind;

/// Storage class determining a vehicle's usable `(cols, rows)` inventory grid inside `Pack`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CargoClass {
    Small,
    Medium,
    Medical,
    Large,
    Heavy,
    UavBay,
}

impl CargoClass {
    /// Usable `(cols, rows)` dimensions, clamped to `items::COLS` x `items::ROWS`.
    pub fn dims(self) -> (u8, u8) {
        let (w, h) = match self {
            Self::Small => (4, 3),
            Self::Medium => (6, 4),
            Self::Medical => (6, 5),
            Self::Large => (8, 6),
            Self::Heavy => (10, 7),
            Self::UavBay => (4, 3),
        };
        (w.min(items::COLS), h.min(items::ROWS))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "SMALL UTILITY",
            Self::Medium => "MEDIUM TRUNK",
            Self::Medical => "MEDICAL BAY",
            Self::Large => "LARGE CARGO",
            Self::Heavy => "HEAVY HOLD",
            Self::UavBay => "UAV EQUIPMENT BAY",
        }
    }
}

/// Maps every `VehicleKind` to its storage class.
pub fn cargo_class(kind: VehicleKind) -> CargoClass {
    match kind {
        VehicleKind::Motorcycle | VehicleKind::JetSki | VehicleKind::Dozer | VehicleKind::Earthmover => CargoClass::Small,
        VehicleKind::Car
        | VehicleKind::Hatchback
        | VehicleKind::Suv
        | VehicleKind::Humvee
        | VehicleKind::Boat
        | VehicleKind::LittleBird
        | VehicleKind::Rover => CargoClass::Medium,
        VehicleKind::Van => CargoClass::Medical,
        VehicleKind::Truck
        | VehicleKind::PanelVan
        | VehicleKind::Apc
        | VehicleKind::Bus
        | VehicleKind::SchoolBus
        | VehicleKind::BlackHawk
        | VehicleKind::Tank
        | VehicleKind::MediumTank => CargoClass::Large,
        VehicleKind::Osprey | VehicleKind::Dropship => CargoClass::Heavy,
    }
}

/// Inventory container attached to a single vehicle instance.
#[derive(Clone, Debug)]
pub struct VehicleCargo {
    pub class: CargoClass,
    pub pack: Pack,
}

impl VehicleCargo {
    /// Creates an empty cargo bay for the given class.
    pub fn new(class: CargoClass) -> Self {
        Self { class, pack: Pack::default() }
    }

    /// Creates a cargo bay sized and pre-stocked with sensible starter gear for `kind`.
    pub fn for_vehicle(kind: VehicleKind) -> Self {
        let mut cargo = Self::new(cargo_class(kind));
        match kind {
            VehicleKind::Van => {
                // Ambulance medical bay.
                cargo.store(Item::new(ItemKind::Medkit));
                cargo.store(Item::new(ItemKind::Medkit));
                cargo.store(Item::new(ItemKind::Defibrillator));
                cargo.store(Item::new(ItemKind::Bandage));
                cargo.store(Item::new(ItemKind::Bandage));
                cargo.store(Item::new(ItemKind::Bandage));
                cargo.store(Item::new(ItemKind::Adrenaline));
                cargo.store(Item::new(ItemKind::Adrenaline));
            }
            VehicleKind::Truck | VehicleKind::Apc | VehicleKind::Humvee => {
                cargo.store(Item::new(ItemKind::RepairKit));
                cargo.store(Item::new(ItemKind::JerryCan));
                cargo.store(Item::new(ItemKind::Mag(WeaponKind::AssaultRifle)));
                cargo.store(Item::new(ItemKind::Mag(WeaponKind::AssaultRifle)));
                cargo.store(Item::new(ItemKind::Bandage));
            }
            VehicleKind::Tank | VehicleKind::MediumTank => {
                cargo.store(Item::new(ItemKind::RepairKit));
                cargo.store(Item::new(ItemKind::JerryCan));
                cargo.store(Item::new(ItemKind::Extinguisher));
                cargo.store(Item::new(ItemKind::Bandage));
            }
            VehicleKind::Car | VehicleKind::Hatchback | VehicleKind::Suv => {
                cargo.store(Item::new(ItemKind::RepairKit));
                cargo.store(Item::new(ItemKind::Bandage));
            }
            VehicleKind::PanelVan => {
                cargo.store(Item::new(ItemKind::RepairKit));
                cargo.store(Item::new(ItemKind::JerryCan));
                cargo.store(Item::new(ItemKind::Bandage));
            }
            VehicleKind::Motorcycle | VehicleKind::JetSki => {
                cargo.store(Item::new(ItemKind::Bandage));
                cargo.store(Item::new(ItemKind::Ration));
            }
            VehicleKind::Dozer | VehicleKind::Earthmover => {
                cargo.store(Item::new(ItemKind::RepairKit));
                cargo.store(Item::new(ItemKind::Hammer));
            }
            VehicleKind::Bus | VehicleKind::SchoolBus => {
                cargo.store(Item::new(ItemKind::Medkit));
                cargo.store(Item::new(ItemKind::Bandage));
                cargo.store(Item::new(ItemKind::Bandage));
                cargo.store(Item::new(ItemKind::Extinguisher));
            }
            VehicleKind::Boat => {
                cargo.store(Item::new(ItemKind::RepairKit));
                cargo.store(Item::new(ItemKind::JerryCan));
                cargo.store(Item::new(ItemKind::Bandage));
            }
            VehicleKind::Rover => {
                cargo.store(Item::new(ItemKind::RepairKit));
                cargo.store(Item::new(ItemKind::Medkit));
                cargo.store(Item::new(ItemKind::Bandage));
            }
            VehicleKind::LittleBird => {
                cargo.store(Item::new(ItemKind::Medkit));
                cargo.store(Item::new(ItemKind::Mag(WeaponKind::AssaultRifle)));
                cargo.store(Item::new(ItemKind::Mag(WeaponKind::AssaultRifle)));
                cargo.store(Item::new(ItemKind::Bandage));
            }
            VehicleKind::BlackHawk | VehicleKind::Osprey | VehicleKind::Dropship => {
                cargo.store(Item::new(ItemKind::Medkit));
                cargo.store(Item::new(ItemKind::Mag(WeaponKind::AssaultRifle)));
                cargo.store(Item::new(ItemKind::Mag(WeaponKind::AssaultRifle)));
                cargo.store(Item::new(ItemKind::Bandage));
                cargo.store(Item::new(ItemKind::Bandage));
                cargo.store(Item::new(ItemKind::RepairKit));
            }
        }
        cargo
    }

    /// Finds the first free spot for `kind` inside `self.class.dims()` (trying both orientations).
    fn spot_for(&self, kind: ItemKind) -> Option<Spot> {
        let (max_w, max_h) = self.class.dims();
        let (iw, ih) = kind.size();
        [false, true].into_iter().find_map(|turned| {
            let (w, h) = if turned { (ih, iw) } else { (iw, ih) };
            if w > max_w || h > max_h {
                return None;
            }
            (0..=max_h - h)
                .flat_map(|y| (0..=max_w - w).map(move |x| (x, y, turned)))
                .find(|&spot| self.pack.fits(kind, spot, None))
        })
    }

    /// Returns whether `item` fits within this cargo bay's bounds and current contents.
    pub fn can_fit(&self, item: Item) -> bool {
        self.spot_for(item.kind).is_some()
    }

    /// Stores `item` in the first free spot within `self.class.dims()`. Returns `false` if full or oversized.
    pub fn store(&mut self, item: Item) -> bool {
        if let Some(spot) = self.spot_for(item.kind) {
            self.pack.put(item, spot);
            true
        } else {
            false
        }
    }

    /// Removes and returns the item at `index`, preserving the order of remaining items.
    pub fn remove(&mut self, index: usize) -> Option<Item> {
        if index < self.pack.items().len() {
            Some(self.pack.remove(index))
        } else {
            None
        }
    }

    pub fn total_weight(&self) -> f32 {
        self.pack.weight()
    }

    pub fn item_count(&self) -> usize {
        self.pack.items().len()
    }
}

/// Slot-aligned storage of per-vehicle `VehicleCargo` instances managed by `VehicleManager`.
#[derive(Clone, Debug, Default)]
pub struct CargoPool {
    slots: Vec<VehicleCargo>,
}

impl CargoPool {
    pub fn new() -> Self {
        Self { slots: Vec::new() }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self { slots: Vec::with_capacity(capacity) }
    }

    /// Appends a pre-stocked cargo bay for `kind` and returns its slot index.
    pub fn push_for(&mut self, kind: VehicleKind) -> usize {
        let idx = self.slots.len();
        self.slots.push(VehicleCargo::for_vehicle(kind));
        idx
    }

    pub fn get(&self, idx: usize) -> Option<&VehicleCargo> {
        self.slots.get(idx)
    }

    pub fn get_mut(&mut self, idx: usize) -> Option<&mut VehicleCargo> {
        self.slots.get_mut(idx)
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn clear(&mut self) {
        self.slots.clear();
    }

    /// Moves an item from a vehicle's cargo bay into `dst`, only if `dst` has room.
    pub fn transfer_to_pack(&mut self, vehicle_idx: usize, item_idx: usize, dst: &mut Pack) -> bool {
        let Some(cargo) = self.slots.get_mut(vehicle_idx) else {
            return false;
        };
        let Some(&item) = cargo.pack.items().get(item_idx) else {
            return false;
        };
        let Some(spot) = dst.spot_for(item.kind) else {
            return false;
        };
        let removed = cargo.pack.remove(item_idx);
        dst.put(removed, spot);
        true
    }

    /// Moves an item from `src` into a vehicle's cargo bay, respecting `CargoClass::dims()`.
    pub fn transfer_from_pack(&mut self, src: &mut Pack, item_idx: usize, vehicle_idx: usize) -> bool {
        let Some(cargo) = self.slots.get_mut(vehicle_idx) else {
            return false;
        };
        let Some(&item) = src.items().get(item_idx) else {
            return false;
        };
        let Some(spot) = cargo.spot_for(item.kind) else {
            return false;
        };
        let removed = src.remove(item_idx);
        cargo.pack.put(removed, spot);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_KINDS: [VehicleKind; 22] = [
        VehicleKind::BlackHawk,
        VehicleKind::LittleBird,
        VehicleKind::Osprey,
        VehicleKind::Dropship,
        VehicleKind::Boat,
        VehicleKind::JetSki,
        VehicleKind::Motorcycle,
        VehicleKind::Car,
        VehicleKind::Van,
        VehicleKind::Humvee,
        VehicleKind::Truck,
        VehicleKind::Bus,
        VehicleKind::Dozer,
        VehicleKind::SchoolBus,
        VehicleKind::Earthmover,
        VehicleKind::Rover,
        VehicleKind::Apc,
        VehicleKind::Tank,
        VehicleKind::MediumTank,
        VehicleKind::Hatchback,
        VehicleKind::Suv,
        VehicleKind::PanelVan,
    ];

    #[test]
    fn every_vehicle_kind_maps_to_valid_class_within_pack_bounds() {
        for kind in ALL_KINDS {
            let class = cargo_class(kind);
            let (w, h) = class.dims();
            assert!(w > 0 && w <= items::COLS, "{kind:?} width {w} out of bounds");
            assert!(h > 0 && h <= items::ROWS, "{kind:?} height {h} out of bounds");
            assert!(!class.label().is_empty());

            let cargo = VehicleCargo::for_vehicle(kind);
            assert_eq!(cargo.class, class);
            assert!(cargo.item_count() > 0, "{kind:?} should spawn with starter items");
            for item in cargo.pack.items() {
                let (iw, ih) = item.extent();
                assert!(item.x + iw <= w, "{kind:?} item {:?} exceeds cargo width {w}", item.kind);
                assert!(item.y + ih <= h, "{kind:?} item {:?} exceeds cargo height {h}", item.kind);
            }
        }
    }

    #[test]
    fn ambulance_spawns_prestocked_with_medical_items() {
        let cargo = VehicleCargo::for_vehicle(VehicleKind::Van);
        assert_eq!(cargo.class, CargoClass::Medical);
        assert!(cargo.pack.count(ItemKind::Bandage) >= 2);
        assert!(cargo.pack.count(ItemKind::Medkit) >= 1);
        assert!(cargo.pack.count(ItemKind::Defibrillator) >= 1);
    }

    #[test]
    fn storing_respects_cargo_class_bounds_and_refuses_overflow() {
        let mut small = VehicleCargo::new(CargoClass::Small);
        assert_eq!(small.class.dims(), (4, 3));

        // Oversized rifle (5x2) cannot fit in a 4x3 utility pack even when rotated.
        let rifle = Item::new(ItemKind::Weapon(WeaponKind::AssaultRifle));
        assert!(!small.can_fit(rifle));
        assert!(!small.store(rifle));
        assert_eq!(small.item_count(), 0);

        // Fill all 12 cells with 1x1 bandages, then verify the 13th is refused.
        for _ in 0..12 {
            assert!(small.store(Item::new(ItemKind::Bandage)));
        }
        assert_eq!(small.item_count(), 12);
        assert!(!small.store(Item::new(ItemKind::Bandage)));
        assert_eq!(small.item_count(), 12);
    }

    #[test]
    fn bidirectional_transfer_preserves_item_count_and_integrity() {
        let mut pool = CargoPool::new();
        let idx = pool.push_for(VehicleKind::Humvee);
        let initial_cargo_count = pool.get(idx).unwrap().item_count();
        let initial_weight = pool.get(idx).unwrap().total_weight();

        let mut player = Pack::default();
        let bandage = Item::with(ItemKind::Bandage, 1);
        assert!(player.add(bandage));
        let initial_player_count = player.items().len();

        // Transfer player -> vehicle.
        assert!(pool.transfer_from_pack(&mut player, 0, idx));
        assert_eq!(player.items().len(), initial_player_count - 1);
        assert_eq!(pool.get(idx).unwrap().item_count(), initial_cargo_count + 1);

        // Transfer back vehicle -> player (the newly added item is at the end).
        let last_idx = pool.get(idx).unwrap().item_count() - 1;
        assert!(pool.transfer_to_pack(idx, last_idx, &mut player));
        assert_eq!(player.items().len(), initial_player_count);
        assert_eq!(pool.get(idx).unwrap().item_count(), initial_cargo_count);
        assert!((pool.get(idx).unwrap().total_weight() - initial_weight).abs() < 1e-4);

        // Out-of-bounds transfers fail safely without mutating either container.
        assert!(!pool.transfer_to_pack(99, 0, &mut player));
        assert!(!pool.transfer_to_pack(idx, 99, &mut player));
        assert!(!pool.transfer_from_pack(&mut player, 99, idx));
        assert!(!pool.transfer_from_pack(&mut player, 0, 99));
        assert_eq!(player.items().len(), initial_player_count);
        assert_eq!(pool.get(idx).unwrap().item_count(), initial_cargo_count);
    }
}
