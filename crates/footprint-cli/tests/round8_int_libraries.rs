//! The designator of the fabrication layer in library files (FP-FILE-3.6): a board shows it, and
//! what the library writers make is what they made of the variable.

use std::collections::BTreeMap;

use ecad_model::board::Board;
use footprint_tools::{Pick, Spec, ecad, generate, jedec};

/// Every family, with holes, an exposed pad, vias and mask-defined copper.
const MORE: [&str; 5] = [
    "family = { type = 'molded_flat', prefix = 'DIOM' }\n\
     dims = { L = 5.0, Lp = 1.2, b = 1.4, D = 4.3, E = 2.6, A = 2.3, A1 = 0.1 }",
    "family = { type = 'chip', prefix = 'CAPC' }\ndims = { L = 2.0, W = 1.25, T = 1.0, t = 0.4 }",
    "family = { type = 'bga', rows = 3, cols = 4 }\n\
     dims = { A = 1.2, A1 = 0.3, b = 0.4, D = 3, E = 4, e = 0.8 }\npins = { missing = ['A1'] }",
    "jedec = 'QFN-32-5x5-0.5'\n[pins.exposed]\npaste_grid = [2, 2]\n\
     vias = { drill = 0.3, diameter = 0.6, pitch = 1.1 }",
    "family = { type = 'custom' }\ndims = { A = 1.0, D = 5.0, E = 5.0 }\n\
     [[pins.extra]]\nnumber = '1'\nmask_defined = 0.05\nboxes = [[-2, -2, -1, 2], [-2, 1, 1, 2]]\n\
     [[pins.extra]]\nnumber = '2'\nat = [2, -1]\nsize = [1.6, 1.6]\ndrill = 0.8\n\
     [footprint]\nholes = [{ at = [0, -1], diameter = 0.9 }]",
];

fn kicad(b: &Board) -> String {
    let options = kicad_tools::write::FootprintOptions::default();
    let written = kicad_tools::write::footprint_with_report(b, &options).expect("a footprint");
    written.text
}

#[test]
fn the_libraries_are_those_of_the_variable() {
    let mut texts: Vec<String> = (jedec::all().iter())
        .map(|o| format!("jedec = \"{}\"", o.id))
        .collect();
    texts.extend(MORE.map(str::to_owned));
    let (mut boards, mut variables) = (Vec::new(), Vec::new());
    for text in &texts {
        let spec = Spec::from_toml(text).expect("a spec");
        let g =
            generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap_or_else(|e| panic!("{text}: {e}"));
        let board = ecad::to_board(&g.footprint, vec![]);
        // The same board with the variable in place of the designator.
        let mut variable = board.clone();
        let own = (variable.texts.iter_mut())
            .find(|t| t.role == ecad_model::board::TextRole::Plain)
            .expect("the reference on the fabrication layer");
        assert_eq!(own.text.text, "REF**");
        own.text.text = "${REFERENCE}".into();
        let file = kicad(&board);
        assert_eq!(file.matches("${REFERENCE}").count(), 1, "{text}");
        assert_eq!(file, kicad(&variable), "{text}");
        boards.push(board);
        variables.push(variable);
    }
    let altium = |boards: &[Board]| {
        let options = altium_tools::write::LibraryOptions {
            file_name: "parts.PcbLib".into(),
        };
        let written = altium_tools::write::pcblib(boards, &options);
        let said: Vec<String> = written
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect();
        (written.bytes, said)
    };
    let (own, variable) = (altium(&boards), altium(&variables));
    assert!(own.0 == variable.0, "the Altium library differs");
    assert_eq!(own.1, variable.1);
}
