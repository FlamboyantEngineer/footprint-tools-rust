//! A two-terminal chip in the first pockets of its tape, on a 180 mm reel.
//!
//! `python ../pcb-dev.py footprint run -p footprint-tools --example component_reel -- [file.glb]`
//! also writes the scene.

use ecad_model::Side;
use ecad_model::geometry::{Point, Size, to_mm};
use footprint_tools::Pick;
use footprint_tools::carrier::{
    Colors, Details, Feed, Holes, Package, Presentation, Reel, Row, Sample, Tape, Winding,
    build_reel,
};
use footprint_tools::component::{
    self, Appearance, Dimension, Drawing, Error, Selection, Template,
};
use footprint_tools::explicit::Contact;

fn chip() -> Result<Drawing, Error> {
    let mut d = Drawing::new("Chip 1608", "A", Template::WrappedChip);
    let size = Size::new(400_000, 700_000);
    d.contacts = vec![
        Contact::rect("1", Point::new(-750_000, 0), size, 20_000),
        Contact::rect("2", Point::new(750_000, 0), size, 20_000),
    ];
    d.first_contact = "1".into();
    d.dimensions = vec![
        Dimension::bilateral("body_width", 1_600_000, 20_000)?,
        Dimension::bilateral("body_depth", 800_000, 20_000)?,
        Dimension::bilateral("height", 600_000, 40_000)?,
        Dimension::basic("pitch", 1_500_000)?,
        Dimension::basic("coplanarity", 0)?,
        Dimension::bilateral("contact_length", 400_000, 20_000)?,
        Dimension::bilateral("contact_width", 700_000, 20_000)?,
        Dimension::bilateral("contact_thickness", 100_000, 10_000)?,
    ];
    Ok(d)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let drawing = chip()?;
    let nominal = component::build(&drawing, &Selection::Pick(Pick::Nom))?.into();
    let largest = component::build(&drawing, &Selection::Pick(Pick::Max))?;
    let reel = Reel {
        flange: 180_000_000,
        hub: 60_000_000,
        quantity: 4_000,
        leader: 400_000_000,
        trailer: 300_000_000,
        winding: Winding::Estimated,
        details: Details::Illustration,
    };
    let tape = Tape {
        width: 8_000_000,
        gauge: 250_000,
        first_pocket: Point::new(2_000_000, 2_750_000),
        pocket_pitch: 4_000_000,
        cavity: [1_100_000, 2_200_000, 800_000],
        cavity_tolerance: [50_000; 3],
        holes: Holes {
            row: Row::Upper,
            edge: 1_750_000,
            first: 0,
            pitch: 4_000_000,
            diameter: 1_500_000,
        },
        feed: Feed::PositiveX,
        film: None,
    };
    let package = Package {
        component: &nominal,
        appearance: &Appearance::default(),
        marking: None,
        envelope: largest.bounds(),
        polarized: false,
    };
    let lies = Presentation {
        up: Side::Top,
        rotation: 90.0,
    };
    let sample = Sample::readable(&reel, &tape);
    let mut loaded = build_reel(&reel, &tape, &package, &lies, &sample)?;
    loaded.set_colors(Colors {
        reel: [240, 240, 235],
        ..Colors::default()
    });
    let first = loaded.pockets[0].first_contact;
    println!(
        "{} pockets on {} mm of tape, wound to {:.1} mm; pin 1 of the first at ({}, {}) mm",
        loaded.pockets.len(),
        to_mm(loaded.strip[1] - loaded.strip[0]),
        to_mm(loaded.winding),
        to_mm(first.x),
        to_mm(first.y),
    );
    if let Some(path) = std::env::args_os().nth(1) {
        std::fs::write(path, component::glb(&loaded.view(), "reel"))?;
    }
    Ok(())
}
