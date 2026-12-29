//! Whether contacts, lands, openings and holes fit each other.

use ecad_model::board::Pad;
use ecad_model::geometry::{Contour, Coord, Point, Polygon};
use ecad_model::layer::{Layer, Side};

use super::region::Region;
use super::{Contact, Envelope, Error, Rule, Spec, Subject};

type Features = Vec<(Subject, Region)>;

/// The copper, open mask and stencil of a footprint on the component face.
#[derive(Default)]
pub(super) struct Pattern {
    copper: Features,
    mask: Features,
    paste: Features,
}

/// The region of an opening, which must be one piece.
fn region(polygons: &[Polygon], subject: &Subject, what: &str) -> Result<Region, Error> {
    let fail = |why: &str| {
        Error::new(
            Rule::Topology,
            subject.clone(),
            format!("the {what}: {why}"),
        )
    };
    match polygons {
        [one] => Region::new(one).map_err(fail),
        [] => Err(fail("nothing is left of it")),
        _ => Err(fail("it falls apart")),
    }
}

/// A contact grown by its tolerance, each half rounded up to the nanometre.
fn envelope(c: &Contact) -> Contour {
    let half = Point::new(
        (c.size.width + 1) / 2 + c.tolerance,
        (c.size.height + 1) / 2 + c.tolerance,
    );
    match c.envelope {
        Envelope::Rect => Contour::rect(c.center - half, c.center + half),
        Envelope::Circle => Contour::circle(c.center, half.x),
    }
}

impl Pattern {
    /// Adds the land of `contact` with its stencil windows, all in the package frame.
    pub(super) fn add(
        &mut self,
        spec: &Spec,
        contact: &Contact,
        pad: &Pad,
        windows: &[Pad],
    ) -> Result<(), Error> {
        let land = Subject::Land(contact.id.clone());
        let fail = |rule, detail: &str| Err(Error::new(rule, land.clone(), detail));
        let copper = pad
            .copper_on(Layer::TOP_COPPER)
            .map_or_else(Vec::new, |c| pad.placed_polygons(&c, 0));
        let copper = region(&copper, &land, "copper")?;
        let mask = pad.placed_polygons(
            &pad.mask_geometry(Side::Top),
            pad.mask_margin.unwrap_or_default(),
        );
        let mask = region(&mask, &land, "mask opening")?;
        let body = Polygon::simple(envelope(contact));
        let body = region(&[body], &Subject::Contact(contact.id.clone()), "contact")?;
        if let Some(drill) = &pad.drill {
            let hole = Polygon::simple(drill.contour(pad.position, pad.rotation));
            let hole = region(&[hole], &land, "drill")?;
            if !hole.contains(&body, 0) {
                return fail(
                    Rule::ContactFit,
                    "the drill does not admit the contact with its tolerance",
                );
            }
            if !copper.contains(&hole, spec.minima.annular_ring) {
                return fail(Rule::AnnularRing, "too little copper around the drill");
            }
            if !mask.contains(&hole, 0) {
                return fail(Rule::ContactFit, "the mask opening does not hold the drill");
            }
        } else {
            // A part that goes through a free hole in its land stands on the ring around it.
            let filled =
                |area: &Region| area.filled(|void| spec.holes.iter().any(|h| void(h.position)));
            for (area, what) in [(&copper, "copper"), (&mask, "mask opening")] {
                if !filled(area).contains(&body, 0) {
                    let detail = format!("the {what} does not hold the contact with its tolerance");
                    return fail(Rule::ContactFit, &detail);
                }
            }
        }
        let own = std::iter::once((land.clone(), pad));
        let windows = windows.iter().enumerate().map(|(index, w)| {
            let land = contact.id.clone();
            (Subject::Window { land, index }, w)
        });
        for (subject, stencil) in own.chain(windows) {
            if !stencil.has_paste(Side::Top) {
                continue;
            }
            let paste = region(
                &stencil.paste_polygons(Side::Top),
                &subject,
                "paste opening",
            )?;
            for (area, what) in [(&copper, "copper"), (&mask, "mask opening")] {
                if !area.contains(&paste, 0) {
                    let detail = format!("the paste opening leaves the {what}");
                    return Err(Error::new(Rule::PasteFit, subject, detail));
                }
            }
            self.paste.push((subject, paste));
        }
        self.copper.push((land.clone(), copper));
        self.mask.push((land, mask));
        Ok(())
    }

    /// Checks every separation, once all lands are in.
    pub(super) fn check_separation(&self, spec: &Spec) -> Result<(), Error> {
        let m = &spec.minima;
        for (features, gap, rule, what) in [
            (
                &self.copper,
                m.copper_clearance,
                Rule::CopperClearance,
                "copper",
            ),
            (&self.mask, m.mask_web, Rule::MaskWeb, "mask openings"),
            (&self.paste, m.paste_web, Rule::PasteWeb, "paste openings"),
        ] {
            for (i, (subject, area)) in features.iter().enumerate() {
                clear(subject, area, &features[..i], gap, rule, what)?;
            }
        }
        let mut holes = Features::new();
        for (i, h) in spec.holes.iter().enumerate() {
            let subject = Subject::Hole(i);
            let outline = Polygon::simple(h.drill.contour(h.position, 0.0));
            let area = region(&[outline], &subject, "hole")?;
            for (others, what) in [
                (&self.copper, "hole and copper"),
                (&self.mask, "hole and mask opening"),
                (&holes, "holes"),
            ] {
                // The ring of a part around its own hole may come up to it: a drawing asks for that.
                let (around, others): (Features, Features) =
                    (others.iter().cloned()).partition(|(_, land)| land.has_void_at(h.position));
                for (others, gap) in [(&around, 0), (&others, m.copper_clearance)] {
                    clear(&subject, &area, others, gap, Rule::HoleClearance, what)?;
                }
            }
            holes.push((subject, area));
        }
        for (i, k) in spec.keepouts.iter().enumerate() {
            let subject = Subject::Keepout(i);
            let area = region(std::slice::from_ref(k), &subject, "outline")?;
            for (others, what) in [
                (&self.copper, "keepout and copper"),
                (&holes, "keepout and hole"),
            ] {
                let gap = m.copper_clearance;
                clear(&subject, &area, others, gap, Rule::KeepoutClearance, what)?;
            }
        }
        Ok(())
    }
}

fn clear(
    subject: &Subject,
    area: &Region,
    others: &[(Subject, Region)],
    gap: Coord,
    rule: Rule,
    what: &str,
) -> Result<(), Error> {
    match others.iter().find(|(_, o)| !area.clear(o, gap)) {
        None => Ok(()),
        Some((other, _)) => Err(Error {
            other: Some(other.clone()),
            ..Error::new(
                rule,
                subject.clone(),
                format!("{what} overlap or are less than {gap} nm apart"),
            )
        }),
    }
}
