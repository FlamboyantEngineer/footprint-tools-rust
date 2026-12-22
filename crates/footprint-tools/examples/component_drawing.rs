//! An 8-lead gull-wing package from its dimensioned drawing: every contact and dimension is
//! given, and the solids are exactly those.
//!
//! `cargo run -p footprint-tools --example component_drawing`

use std::collections::BTreeMap;

use ecad_model::geometry::{Point, Size, to_mm};
use footprint_tools::Pick;
use footprint_tools::component::{
    self, Appearance, Dimension, Drawing, Error, Selection, Template, Visibility,
};
use footprint_tools::explicit::Contact;

fn drawing() -> Result<Drawing, Error> {
    let mut d = Drawing::new("SOIC-8", "drawing 7, revision B", Template::GullWing);
    // Four leads down the left side, four up the right.
    for i in 0..8 {
        let (x, row) = if i < 4 { (-1, i) } else { (1, 7 - i) };
        let at = Point::new(x * 2_700_000, 1_905_000 - row * 1_270_000);
        let id = (i + 1).to_string();
        d.contacts
            .push(Contact::rect(id, at, Size::new(680_000, 400_000), 20_000));
    }
    d.first_contact = "1".into();
    d.dimensions = vec![
        Dimension::bilateral("body_width", 3_900_000, 20_000)?,
        Dimension::bilateral("body_depth", 4_900_000, 20_000)?,
        // The molded body has a tolerance of its own.
        Dimension::bilateral("height", 1_600_000, 40_000)?.minus("standoff", 1_440_000, 1_520_000),
        Dimension::basic("pitch", 1_270_000)?,
        Dimension::basic("coplanarity", 0)?,
        Dimension::bilateral("contact_length", 680_000, 20_000)?,
        Dimension::bilateral("contact_width", 400_000, 20_000)?,
        Dimension::bilateral("standoff", 120_000, 10_000)?,
        Dimension::bilateral("lead_thickness", 120_000, 10_000)?,
    ];
    Ok(d)
}

fn main() -> Result<(), Error> {
    let drawing = drawing()?;
    let wide = BTreeMap::from([("body_width".to_owned(), 3_910_000)]);
    let selections = (Pick::ALL.into_iter().map(Selection::Pick)).chain([Selection::Custom(wide)]);
    for selection in selections {
        let package = component::build(&drawing, &selection)?;
        component::validate(&drawing, &selection, &package)?;
        let volume: f64 = (component::measure(&package.solids)?.iter())
            .map(|s| s.volume)
            .sum();
        let [lo, hi] = package.bounds();
        let size = [0, 1, 2].map(|k| to_mm(hi[k] - lo[k]));
        let solids = package.solids.len();
        let view = component::meshes(
            &package.into(),
            &Appearance::default(),
            Visibility::default(),
        )?;
        let triangles: usize = view.meshes.iter().map(|m| m.mesh.indices.len() / 3).sum();
        println!(
            "{selection:?}: {size:?} mm, {solids} solids of {volume:.3} mm³, {triangles} triangles"
        );
    }
    Ok(())
}
