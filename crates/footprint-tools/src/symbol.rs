//! Schematic symbols with a pin list and optional free drawing, and edits to those of a library: what
//! `schematic-tools` has for them, for callers that need no more than one crate.
//!
//! [`SymbolSpec`] draws with [`build`], and [`crate::part::draw`] makes a symbol with its footprint.

pub use schematic_tools::edit::{
    ShapeDescription, SymbolEdit, apply, describe_shapes, schema as edit_schema,
};
pub use schematic_tools::shape::Primitive;
pub use schematic_tools::symbol::*;
