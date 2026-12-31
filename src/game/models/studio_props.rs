//! Bridges, piers, fences, rocks and street furniture of the map editor. `props.py`, `rocks.py` and `street.py` of `tools/studio-models` write them,
//! and `wiel_studio sculpt` makes the `.glb`: change them there.

use wiel_engine::types::MeshData;

use super::blender;
use super::decks::Deck;
use crate::game::ids::MeshId;

macro_rules! glb {
    ($file:literal) => {
        include_bytes!(concat!("../../../assets/models/studio/", $file, ".glb"))
    };
}

/// Each mesh, its file and its node.
const MODELS: [(MeshId, &[u8], &str); 20] = [
    (MeshId::WoodBridge, glb!("bridge_wood"), "Bridge"),
    (MeshId::StoneBridge, glb!("bridge_stone"), "Bridge"),
    (MeshId::Pier, glb!("pier"), "Pier"),
    (MeshId::WoodFence, glb!("fence_wood"), "Fence"),
    (MeshId::PicketFence, glb!("fence_picket"), "Fence"),
    (MeshId::StoneFence, glb!("wall_stone"), "Wall"),
    (MeshId::IronFence, glb!("fence_iron"), "Fence"),
    (MeshId::FarmGate, glb!("gate_farm"), "Gate"),
    (MeshId::MossRock, glb!("boulder"), "Rock"),
    (MeshId::RockSlab, glb!("rock_slab"), "Rock"),
    (MeshId::RockSpire, glb!("rock_spire"), "Rock"),
    (MeshId::RockPile, glb!("rock_pile"), "Rock"),
    (MeshId::ParkBench, glb!("bench"), "Bench"),
    (MeshId::Signpost, glb!("signpost"), "Sign"),
    (MeshId::DangerSign, glb!("danger_sign"), "Sign"),
    (MeshId::Lantern, glb!("lantern"), "Lantern"),
    (MeshId::PowerPole, glb!("power_pole"), "Pole"),
    (MeshId::TrashCan, glb!("trash_can"), "Bin"),
    (MeshId::SteelDumpster, glb!("dumpster"), "Dumpster"),
    (MeshId::TirePile, glb!("tires"), "Tires"),
];

pub fn is_one(id: usize) -> bool {
    MODELS.iter().any(|m| m.0 as usize == id)
}

/// Seen from both sides, so it is not simplified as something solid.
pub fn is_thin(id: usize) -> bool {
    is_one(id) && !(MeshId::MossRock as usize..=MeshId::RockPile as usize).contains(&id)
}

pub fn build(id: usize) -> MeshData {
    let (_, glb, node) = MODELS.iter().find(|m| m.0 as usize == id).expect("asked with `is_one`");
    blender::load(&[glb], &[node]).remove(0)
}

/// Where one walks on it. The heights are those of `props.py`.
pub fn deck(mesh: MeshId) -> Option<&'static Deck> {
    const WOOD: Deck = Deck { half: 1.75, line: &[(0.0, 1.95), (4.6, 1.90), (7.0, 1.30)] };
    const STONE: Deck = Deck { half: 2.2, line: &[(0.0, 2.60), (3.0, 2.45), (6.0, 2.00), (9.0, 1.30)] };
    const PIER: Deck = Deck { half: 1.45, line: &[(0.0, 1.5), (6.0, 1.5)] };
    Some(match mesh {
        MeshId::WoodBridge => &WOOD,
        MeshId::StoneBridge => &STONE,
        MeshId::Pier => &PIER,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The planks are where the feet go.
    #[test]
    fn decks_match_their_models() {
        for (id, ..) in MODELS {
            let Some(deck) = deck(id) else { continue };
            let mesh = build(id as usize);
            for &(far, height) in deck.line {
                let near = |v: &&wiel_engine::types::Vertex| (v.position[2].abs() - far).abs() < 0.35 && v.position[0].abs() < deck.half - 0.1 && v.position[1] < height + 0.5;
                let top = mesh.vertices.iter().filter(near).map(|v| v.position[1]).fold(f32::MIN, f32::max);
                // Large slabs only have vertices at their corners
                assert!(top == f32::MIN || (top - height).abs() < 0.12, "{id:?} at {far}: {top} and not {height}");
            }
            let long = mesh.vertices.iter().map(|v| v.position[2]).fold(0.0, f32::max);
            assert!((long - deck.line.last().unwrap().0).abs() < 0.4, "{id:?} is {long} long");
        }
    }
}
