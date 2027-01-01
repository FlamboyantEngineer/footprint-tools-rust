//! The codes of what the library says about its results, for a caller that filters, counts or
//! translates: [`Diagnostic::code`](ecad_model::Diagnostic::code). The sentences may change, the codes
//! do not. Those of a symbol and its pads are in [`schematic_tools::codes`].

/// Lands are shorter or narrower than their fillets ask for, to keep a clearance.
pub const LANDS_SHORTENED: &str = "footprint.lands.shortened";
/// The pitch leaves no room for the usual holes.
pub const HOLES_TIGHT: &str = "footprint.lands.holes-tight";
/// What a contact is that the numbers do not tell, such as the case of a transistor.
pub const CONTACT: &str = "footprint.lands.contact";
/// Rows of the dimension table that the family does not read; the items are their symbols.
pub const UNUSED_ROW: &str = "footprint.spec.unused-row";
/// A key of the spec that the family does not use; the item is its path.
pub const UNUSED_KEY: &str = "footprint.spec.unused-key";
/// Extra pads without a contact in the 3D model; the items are their numbers.
pub const PAD_WITHOUT_CONTACT: &str = "footprint.spec.pad-without-contact";
/// The family does not know the prefix of its name; the item is the prefix.
pub const UNKNOWN_PREFIX: &str = "footprint.spec.unknown-prefix";
/// The leads leave the body at another height than the spec asks for, which leaves no room for it.
pub const LEAD_EXIT: &str = "footprint.spec.lead-exit";
/// Joined pins that go through the board keep a hole and a pad each; the items are the pins.
pub const JOINED_THROUGH: &str = "footprint.pins.joined-through";
/// Leads that were to be fused stay separate; the items are the pins.
pub const LEADS_APART: &str = "footprint.pins.leads-apart";
/// A key of the pin map has no effect, because its position has no pad of its own; the item is the key's path.
pub const NO_POSITION: &str = "footprint.pins.no-position";
/// A key of the pin map names a position, and its text is the number of another pad; the item is the key's path.
pub const OTHER_NUMBER: &str = "footprint.pins.other-number";
/// Thermal vias are not within the exposed pad; the items are the paths of their positions.
pub const VIA_OUTSIDE: &str = "footprint.pins.via-outside";
/// Part of a body is drawn with another size than its row has, for lack of room; the item is the row's symbol.
pub const BODY_HELD: &str = "footprint.body.held";
/// Pads of different numbers overlap; the items are the numbers.
pub const PADS_OVERLAP: &str = "footprint.lands.overlap";
/// The sign of the polarity has no place on the silkscreen.
pub const POLARITY_LEFT_OUT: &str = "footprint.silkscreen.polarity-left-out";
/// The package has no room for the usual die or the metal of a lamp, so nothing is drawn inside.
pub const NO_ROOM_INSIDE: &str = "footprint.inside.no-room";
/// What is drawn inside the package differs from what was asked, or is a guess.
pub const INSIDE: &str = "footprint.inside.note";
/// A 3D model fits more than one way around.
pub const MODEL_FIT: &str = "footprint.model.several-fits";
/// The model for analysis fits more than one way around.
pub const ANALYSIS_FIT: &str = "footprint.analysis.several-fits";
/// The package has no generated inside for a model for analysis.
pub const NO_ANALYSIS: &str = "footprint.analysis.nothing-inside";
/// The unit or the pitch of a dimension table is doubtful.
pub const TABLE_UNIT: &str = "footprint.table.unit";
/// A row of a dimension table was not read in full; the item is its symbol.
pub const TABLE_ROW: &str = "footprint.table.row";
/// The kind of package or its count was read from the text beside a table, or derived.
pub const TABLE_GUESS: &str = "footprint.table.guess";
/// Which kind of package a table is for is not decided.
pub const TABLE_NO_FAMILY: &str = "footprint.table.no-family";
/// Other pages have dimension tables too; the items are their numbers.
pub const TABLE_ELSEWHERE: &str = "footprint.table.other-pages";
/// A table has columns for several variants of a package, of which the first was read.
pub const TABLE_VARIANTS: &str = "footprint.table.variants";
/// Something of a package drawing was assumed or simplified.
pub const DRAWING_GUESS: &str = "footprint.drawing.guess";
/// A package drawing was found but not read, and a table or another drawing was used instead.
pub const DRAWING_UNREAD: &str = "footprint.drawing.unread";
/// There are other package drawings too; the items are the numbers of their pages.
pub const DRAWING_ELSEWHERE: &str = "footprint.drawing.other-pages";
/// A page behind the one that was asked for does not read and was left out.
pub const PAGE_UNREAD: &str = "footprint.pdf.page-unread";
