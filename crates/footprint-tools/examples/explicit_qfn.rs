//! An 8-lead QFN with an exposed pad, from an explicit recommendation: every land, opening and
//! minimum is given, and the board is exactly that.
//!
//! `python ../pcb-dev.py footprint run -p footprint-tools --no-default-features --example explicit_qfn`

use ecad_model::Point;
use ecad_model::board::PadShape;
use ecad_model::geometry::Size;
use ecad_model::layer::Side;
use footprint_tools::explicit::{
    self, Contact, Land, Minima, Mounting, Paste, Population, Revision, Spec, Window,
};

fn recommendation() -> Spec {
    let body = Size::new(3_000_000, 3_000_000);
    let mut spec = Spec::new("QFN-8 + EP", Mounting::Surface, body, 900_000);
    spec.designator = "U1".into();
    spec.revision = Revision {
        label: "drawing 12, revision B".into(),
        ..Revision::default()
    };
    spec.first_contact = "1".into();
    spec.minima = Minima {
        copper_clearance: 100_000,
        mask_web: 80_000,
        paste_web: 150_000,
        ..Minima::default()
    };
    // Four leads down the left side, four up the right.
    for i in 0..8 {
        let (x, row) = if i < 4 { (-1, i) } else { (1, 7 - i) };
        let at = Point::new(x * 1_400_000, 975_000 - row * 650_000);
        let id = (i + 1).to_string();
        let lead = Size::new(400_000, 300_000);
        spec.contacts.push(Contact::rect(&id, at, lead, 25_000));
        spec.lands.push(Land {
            shape: PadShape::RoundRect {
                corner_radius: 60_000,
            },
            mask_margin: 50_000,
            paste: Paste::Inset(0),
            ..Land::smd(
                id,
                Point::new(x * 1_450_000, at.y),
                Size::new(600_000, 400_000),
            )
        });
    }
    // The exposed pad, its paste split in four.
    let pad = Size::new(1_600_000, 2_300_000);
    let window = |x, y| Window {
        offset: Point::new(x, y),
        size: Size::new(600_000, 900_000),
        shape: PadShape::Rect,
    };
    let windows = [-1, 1]
        .into_iter()
        .flat_map(|y| [-1, 1].map(|x| window(x * 400_000, y * 550_000)));
    spec.contacts
        .push(Contact::rect("9", Point::ZERO, pad, 50_000));
    spec.lands.push(Land {
        mask_margin: 50_000,
        paste: Paste::Windows(windows.collect()),
        ..Land::smd("9", Point::ZERO, Size::new(1_700_000, 2_400_000))
    });
    spec
}

fn main() -> Result<(), explicit::Error> {
    let spec = recommendation();
    for population in [Population::Populated, Population::DoNotPopulate] {
        let board = explicit::build(&spec, population)?;
        explicit::verify(&spec, &board, population)?;
        let paste = (board.pads.iter())
            .filter(|p| p.has_paste(Side::Top))
            .count();
        println!(
            "{population:?}: {} lands, {} windows, {paste} stencil openings",
            spec.lands.len(),
            board.pads.len() - spec.lands.len(),
        );
    }
    Ok(())
}
