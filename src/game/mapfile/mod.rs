//! What an agent puts on a map, in a layer of its own: `maps/<map>/agent_layer.json`. What the author
//! placed by hand is in another file, and nothing here can name it, so an agent cannot change it.
//!
//! `schema.rs` has the shape of the files, `validate.rs` says what is wrong with them before anything
//! changes, and `ground.rs` changes the ground in a way that can be taken back. `editor/agent.rs` puts
//! all of it on the map.
pub mod brush;
pub mod ground;
pub mod schema;
pub mod validate;

use std::sync::Arc;

use ground::Cells;
use schema::Entity;

/// Something of the layer and where it is on the map.
#[derive(Clone)]
pub struct Item {
    pub entity: Entity,
    pub hold: Hold,
}

#[derive(Clone)]
pub enum Hold {
    /// Place in `World::props`, which never changes.
    Prop(usize),
    /// `Mark::id` of a unit.
    Mark(u32),
    Ground(Arc<Cells>),
    Sky(Vec<Over>),
}

/// A setting of the map that the layer changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Over {
    pub name: String,
    /// Value of the author.
    pub under: String,
    pub over: String,
}

/// In the order in which it is applied.
#[derive(Clone, Default)]
pub struct Layer {
    pub items: Vec<Item>,
}

impl Layer {
    pub fn owns_prop(&self, i: usize) -> bool {
        self.items.iter().any(|t| matches!(t.hold, Hold::Prop(k) if k == i))
    }

    pub fn owns_mark(&self, id: u32) -> bool {
        id != 0 && self.items.iter().any(|t| matches!(t.hold, Hold::Mark(k) if k == id))
    }
}
