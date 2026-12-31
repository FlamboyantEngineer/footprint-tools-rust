//! Every form of every family, those that no standard's outline has included.

use std::collections::BTreeMap;

use crate::outlines;
use footprint_tools::dim::Dim;
use footprint_tools::ipc::Density;
use footprint_tools::package::{Land, LandShape};
use footprint_tools::spec::Family;
use footprint_tools::supplied::fit;
use footprint_tools::{
    Error, Generated, Pick, Settings, Spec, component, ecad, explicit, export, generate_with,
    lookup,
};

/// Forms beyond those checked by both generation and lookup.
const FORMS: &[&str] = &[
    "XTALDFN200X120X60N",
    "RESCAXS70P180X280X60-8N",
    "OSCSC254P500X700X180-4N",
    "LEDSF180X120X60-2N",
    "FUSSC3216X60N",
    "OSCL508P900X1400X470-4N",
    "SOTFL65P230X60-6N",
    "LCC127P1020X1020X220-24N",
    "CGA64S127P8X8_1100X1100X500N",
    "PCGA64S127P8X8_1100X1100X500N",
    "LGA64C80P8X8_700X700X90N",
    "CAPRR500W50L720T250H700A",
    "LEDRD254W50D400H700B",
    "CDIP762W48P254L1100H500Q8B",
    "DIPC762W48P254L1100H500Q8B",
    "ZIP300W48P127L2100H900Q16B",
    "HDRRA10W64P254_2X5_1270X254X508B",
    "HDRBV10W64P254_2X5_2032X884X880B",
    "HDRBRA10W64P254_2X5_2032X880X884B",
    "HDRSV5W64P254_1X5_1270X254X850B",
    "HDRSRA5W64P254_1X5_1270X850X254B",
    "TO254P950X500-3B",
    "TO508P950X500-8B",
    "LEDSOL150P350X200-4N",
    "LEDSOFL150P350X100-4N",
    "LEDM3528X190N",
];

/// The outlines of the families whose names do not say their form.
const OUTLINES: &[&str] = &[
    "TO-92",
    "TO-220-3",
    "TO-220-5",
    "TO-220-3-LYING",
    "TO-247-3",
    "TO-220-3-FACE-DOWN",
    "TO-220-11",
    "TO-220F-3",
    "TO-247-4",
    "TO-92-TRIANGLE",
    "TO-3",
    "KBPC6",
    "GBU",
    "CAP-FILM-41.5x20x39.5-4",
    "LED-SUPERFLUX-5MM",
    "LED-5050-4",
    "HSOP-20-UP",
    "SMP",
    "TO-39-3",
    "SMA",
    "SOD-323F",
    "SOT-89",
    "TO-252-3",
    "HC-49-SMD",
];

fn all() -> impl Iterator<Item = (&'static str, Spec)> {
    crate::common::IPC_NAMES
        .iter()
        .chain(FORMS)
        .chain(OUTLINES)
        .map(|name| {
            let found = lookup::find(name).unwrap_or_else(|e| panic!("{name}: {e}"));
            (*name, found[0].spec.clone())
        })
}

fn made(spec: &Spec, pick: Pick, density: Density) -> Result<Generated, Error> {
    let settings = Settings {
        density,
        ..Settings::default()
    };
    generate_with(spec, pick, &BTreeMap::new(), &settings)
}

fn clear(a: &Land, b: &Land) -> f64 {
    let part = |l: &Land| match l.shape {
        LandShape::Circle => ([l.center; 2], l.size[0] / 2.0),
        _ => (l.bounds(), 0.0),
    };
    let ((p, m), (q, n)) = (part(a), part(b));
    let gap = |k: usize| (p[0][k] - q[1][k]).max(q[0][k] - p[1][k]);
    let (x, y) = (gap(0), gap(1));
    let between = if x > 0.0 && y > 0.0 {
        x.hypot(y)
    } else {
        x.max(y)
    };
    between - m - n
}

/// FP-FAM-9.1: every form has lands apart, a model that stands on them, a component and a
/// recommendation.
#[test]
fn every_form_is_a_whole_package() {
    let forms: Vec<_> = all().collect();
    let wrong = std::sync::Mutex::new(Vec::new());
    let fails = |e: String| wrong.lock().unwrap().push(e);
    outlines::each(&forms, |(name, spec)| {
        for density in Density::ALL {
            let g = made(spec, Pick::Nom, density).unwrap_or_else(|e| panic!("{name}: {e}"));
            let lands = &g.footprint.lands;
            for (i, a) in lands.iter().enumerate() {
                for b in &lands[..i] {
                    let d = clear(a, b);
                    if d < 0.12 {
                        fails(format!("{name}: {} to {}: {d}", a.number, b.number));
                    }
                }
            }
            if let Err(e) = explicit::from_generated(&g).and_then(|s| {
                let built = explicit::build(&s, explicit::Population::Populated)?;
                explicit::verify(&s, &built, explicit::Population::Populated)
            }) {
                fails(format!("{name}: {e}"));
            }
        }
        for pick in Pick::ALL {
            let g = made(spec, pick, Density::B).unwrap_or_else(|e| panic!("{name}: {e}"));
            for s in &g.model.solids {
                if !s.sheet && !s.is_closed() {
                    fails(format!("{name}: {} is open", s.name));
                }
            }
            match component::from_generated(&g) {
                Ok(component::Component::Supplied(s)) => {
                    let d = &s.diagnostics;
                    if !(d.unbound.is_empty() && d.conflicts.is_empty()) {
                        fails(format!("{name}: {:?} {:?}", d.unbound, d.conflicts));
                    }
                }
                Ok(_) => fails(format!("{name}: a drawing")),
                Err(e) => fails(format!("{name}: {e}")),
            }
            if pick == Pick::Nom {
                let t = crate::common::triangles(&g);
                match fit(&t, &g.footprint, Some([0.0; 3])) {
                    Ok(f) if f.offset[0].hypot(f.offset[1]) < 0.2 => {}
                    other => fails(format!("{name}: {other:?}")),
                }
            }
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// FP-VAL-1.1: whatever a row or a count is set to, the answer is a footprint or a message.
#[test]
fn no_value_of_any_form_panics() {
    let forms: Vec<_> = all().collect();
    let values = [
        Dim::basic(f64::NAN),
        Dim::basic(f64::INFINITY),
        Dim::basic(0.0),
        Dim::basic(-1.0),
        Dim::basic(1e-9),
        Dim::basic(0.01),
        Dim::basic(0.3),
        Dim::basic(3.0),
        Dim::basic(40.0),
        Dim::basic(1e9),
        Dim::new(0.001, 1.0, 1000.0),
    ];
    outlines::each(&forms, |(name, spec)| {
        let run = |spec: &Spec, what: &str| {
            let tried = std::panic::catch_unwind(|| {
                for pick in [Pick::Min, Pick::Max] {
                    let Ok(g) = made(spec, pick, Density::A) else {
                        return;
                    };
                    for l in &g.footprint.lands {
                        assert!(l.center.iter().all(|v| v.is_finite()), "{l:?}");
                        assert!(l.size.iter().all(|v| v.is_finite() && *v > 0.0), "{l:?}");
                    }
                    ecad::to_board(&g.footprint, Vec::new());
                    export::glb::write(&g.model, "x");
                }
            });
            assert!(tried.is_ok(), "{name} with {what}");
        };
        let family = spec
            .family
            .clone()
            .or_else(|| {
                let id = spec.jedec.as_deref()?;
                footprint_tools::jedec::find(id).map(footprint_tools::jedec::Outline::family)
            })
            .unwrap();
        for row in family.rows() {
            for v in &values {
                let mut spec = spec.clone();
                spec.dims.set(row.symbol, *v);
                run(&spec, &format!("{} = {v:?}", row.symbol));
            }
            // What a form asks for has a value in the tables of the names and outlines.
            assert!(
                !row.required || spec.dims.get(row.symbol).is_some(),
                "{name} has no {}",
                row.symbol
            );
        }
        for n in [0, 1, 3, 5, 4_000_000_000, usize::MAX] {
            let mut spec = spec.clone();
            let mut family = family.clone();
            match &mut family {
                Family::Dfn { pins, .. }
                | Family::ChipArray { pins, .. }
                | Family::SmallOutline { pins, .. }
                | Family::Tab { pins, .. }
                | Family::DualInLine { pins, .. }
                | Family::SingleInLine { pins, .. }
                | Family::Flange { pins, .. }
                | Family::RoundCan { pins, .. }
                | Family::Header { pins, .. } => *pins = n,
                Family::ChipCarrier { pins_x, .. } => *pins_x = n,
                Family::GridArray { rows, .. } => *rows = n,
                _ => return,
            }
            spec.family = Some(family);
            run(&spec, &format!("{n} pins"));
        }
    });
}
