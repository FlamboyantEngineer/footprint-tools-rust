//! The parts without a die: a resistor chip has its resistive element on the ceramic, and the others
//! are one block between their terminals.

use super::{Area, RESISTIVE, unfit};
use crate::Error;
use crate::boolean::{cut, join};
use crate::model::colors;
use crate::package::{Lead, Package, Side};
use crate::solid::{Material, Solid};
use crate::spec::{Family, Inside};

/// Thickness of a printed resistor, mm.
const FILM: f64 = 0.01;
/// Share of the width of a terminal that the element has.
const WIDE: f64 = 0.7;
/// How far it goes on under a terminal that lies on the ceramic, as a share of the terminal.
const LAP: f64 = 0.2;

/// Thickness of the metal of an end cap, mm, and the most of it as a share of the cap's shortest side.
const COAT: f64 = 0.05;
const MOST_COAT: f64 = 0.2;

impl Family {
    /// Whether the part is a resistor, capacitor, inductor, fuse or varistor. For a simulation its body
    /// is one block.
    pub fn passive(&self) -> bool {
        let (Family::Chip { prefix }
        | Family::MoldedFlat { prefix }
        | Family::Melf { prefix }
        | Family::Can { prefix }
        | Family::Dfn { prefix, .. }
        | Family::ChipArray { prefix, .. }
        | Family::ChipFeedthrough { prefix }
        | Family::CornerConcave { prefix }
        | Family::Axial { prefix, .. }
        | Family::Radial { prefix, .. }
        | Family::SingleInLine { prefix, .. }) = self
        else {
            return false;
        };
        let kinds = ["RES", "CAP", "IND", "FUS", "VAR"];
        kinds.iter().any(|k| prefix.starts_with(k))
    }

    /// Whether the part is a molded tantalum or polymer capacitor, which has a pellet and a lead frame.
    pub(super) fn has_pellet(&self) -> bool {
        matches!(self, Family::MoldedFlat { prefix } if prefix.starts_with("CAPMP"))
    }

    /// Whether [`Spec::inside`](crate::spec::Spec::inside) draws resistive elements on the ceramic of
    /// this part, a chip resistor or an array of them.
    pub fn resistive(&self) -> bool {
        matches!(self, Family::Chip { prefix } | Family::ChipArray { prefix, .. }
            if prefix.starts_with("RES"))
    }
}

/// Makes one block of the body of a passive part, hollow where its metal is, with the resistive
/// elements of a chip resistor on it. The text is a note for the author of the spec.
///
/// # Errors
/// When the element asked for does not fit on the ceramic.
pub(super) fn fit(
    asked: &Inside,
    family: &Family,
    pkg: &Package,
    all: &mut Vec<Solid>,
) -> Result<Option<String>, Error> {
    let own = |s: &Solid| s.sheet || s.material == Material::Marking || s.name.starts_with("pin_");
    let (mut kept, parts): (Vec<Solid>, Vec<Solid>) =
        std::mem::take(all).into_iter().partition(own);
    let cores = hollow_caps(pkg, &mut kept);
    let metal: Vec<Solid> = (kept.iter())
        .filter(|s| s.name.starts_with("pin_"))
        .cloned()
        .collect();
    // The elements take the place of the glaze that covers them.
    let glaze = |s: &Solid| family.resistive() && s.name == "glaze";
    let parts: Vec<Solid> = parts.into_iter().filter(|s| !glaze(s)).collect();
    let mut elements = Vec::new();
    if let (true, Some(ceramic)) = (family.resistive(), parts.iter().find(|s| s.name == "body")) {
        for element in on_ceramic(asked, pkg, ceramic, &metal)? {
            let tools: Vec<&Solid> = metal.iter().collect();
            elements.push(cut(&element, &tools).unwrap_or(element));
        }
    }
    let tools: Vec<&Solid> = metal.iter().chain(&elements).collect();
    let block = join(&parts.iter().chain(&cores).collect::<Vec<_>>());
    let block = block.and_then(|b| cut(&b, &tools)).map(|b| Solid {
        name: "body".into(),
        material: Material::Body,
        color: if family.resistive() && b.color == colors::RESISTOR {
            colors::WHITE
        } else {
            b.color
        },
        ..b
    });
    let note = if block.is_none() {
        Some("inside: the pieces of the body could not be made one block".into())
    } else if elements.is_empty() {
        Some("inside: the body of this part is one block".into())
    } else {
        None
    };
    match block {
        Some(block) => kept.insert(0, block),
        None => kept.extend(parts),
    }
    kept.extend(elements);
    *all = kept;
    Ok(note)
}

/// Makes each end cap of a chip a coat over the end of its block, and gives what the block has in it.
fn hollow_caps(pkg: &Package, solids: &mut [Solid]) -> Vec<Solid> {
    let mut cores = Vec::new();
    for (number, lead) in pkg.leads() {
        let Lead::EndCap {
            side,
            min,
            max,
            radius,
        } = lead
        else {
            continue;
        };
        let shortest = [0, 1, 2].map(|k| max[k] - min[k]);
        let shortest = shortest.into_iter().fold(f64::INFINITY, f64::min);
        let coat = COAT.min(MOST_COAT * shortest);
        let left = *side == Side::Left;
        let (mut lo, mut hi) = (min.map(|v| v + coat), max.map(|v| v - coat));
        // It goes on in the block.
        if left {
            hi[0] = max[0];
        } else {
            lo[0] = min[0];
        }
        let round = (radius - coat).max(0.0);
        let core = Solid::rounded_bar(
            "body",
            colors::WHITE,
            Material::Body,
            lo,
            hi,
            round,
            [left, !left],
        );
        let name = format!("pin_{number}");
        let Some(cap) = solids.iter_mut().find(|s| s.name == name) else {
            continue;
        };
        if let Some(thin) = cut(cap, &[&core]) {
            *cap = thin;
            cores.push(core);
        }
    }
    cores
}

/// An element between the two terminals of each pair, at the top of the ceramic.
fn on_ceramic(
    asked: &Inside,
    pkg: &Package,
    ceramic: &Solid,
    metal: &[Solid],
) -> Result<Vec<Solid>, Error> {
    let plan = |s: &Solid| {
        let (lo, hi) = s.bounds();
        Area {
            lo: [lo[0], lo[1]],
            hi: [hi[0], hi[1]],
        }
    };
    let (low, high) = ceramic.bounds();
    let (body, middle) = (plan(ceramic), pkg.body.at);
    // One terminal can be made of several solids.
    let mut terminals: Vec<(&str, Area)> = Vec::new();
    for s in metal {
        match terminals.iter_mut().find(|(name, _)| *name == s.name) {
            Some((_, area)) => *area = area.with(plan(s)),
            None => terminals.push((&s.name, plan(s))),
        }
    }
    let (left, right): (Vec<Area>, Vec<Area>) = (terminals.into_iter())
        .map(|(_, area)| area)
        .partition(|a| a.center()[0] < middle[0]);
    let thick = asked.die_thickness.unwrap_or(FILM);
    let most = 0.5 * (high[2] - low[2]);
    if thick <= 0.0 || thick > most {
        return Err(Error::Invalid(format!(
            "the resistive element is {thick:.3} mm thick, and the ceramic takes one of up to \
             {most:.3} mm"
        )));
    }
    let off = asked
        .die_at
        .map_or([0.0; 2], |at| [0, 1].map(|k| at[k] - middle[k]));
    let mut elements = Vec::new();
    for a in left {
        let far = |b: &Area| (b.center()[1] - a.center()[1]).abs();
        let Some(b) = right.iter().min_by(|p, q| far(p).total_cmp(&far(q))) else {
            continue;
        };
        let lap = LAP * a.size()[0].min(b.size()[0]);
        let room = Area {
            lo: [a.hi[0] - lap, a.lo[1].max(body.lo[1])],
            hi: [b.lo[0] + lap, a.hi[1].min(body.hi[1])],
        };
        let size = asked.die.unwrap_or([room.size()[0], WIDE * room.size()[1]]);
        let at = [0, 1].map(|k| room.center()[k] + off[k]);
        let element = Area::about(at, size);
        if !room.holds(element) || size.iter().any(|v| *v <= 0.0) {
            return Err(unfit("resistive element", element, room));
        }
        let z = [high[2] - thick, high[2]];
        elements.push(element.solid(RESISTIVE, colors::RESISTOR, Material::Body, z));
    }
    Ok(elements)
}
