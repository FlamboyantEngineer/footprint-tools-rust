//! Every kind of package the generator can make, each with its usual sizes, to look through.

use footprint_tools::{Error, jedec, lookup};

/// A package to open: its title, and a [package name](lookup::find) or a spec in TOML.
pub(crate) type Entry = (&'static str, &'static str);

/// The kinds by group: at least one for every family, form and name prefix.
pub(crate) const KINDS: &[(&str, &[Entry])] = &[
    (
        "Chips",
        &[
            ("Resistor", "0603"),
            ("Resistor, wide", "0612"),
            ("Capacitor", "CAPC1608X90N"),
            ("Capacitor, polarized", "CAPPC3216X180N"),
            ("Inductor", "INDC2012X125N"),
            ("Ferrite bead", "BEADC1608X95N"),
            ("Fuse", "FUSC3216X70N"),
            ("LED", "LEDC1608X80N"),
            ("Diode", "DIOC1608X80N"),
            ("Diode, no polarity", "DIONC1608X80N"),
            ("Thermistor", "THRMC1608X90N"),
            ("Varistor", "VARC2012X110N"),
        ],
    ),
    (
        "Chip arrays and chips with side terminals",
        &[
            ("Resistor array", "4X0603"),
            ("Array, convex E", "RESCAXE70P180X280X60-8N"),
            ("Array, convex S", "RESCAXS70P180X280X60-8N"),
            ("Array, concave", "RESCAV70P180X280X60-8N"),
            ("Array, flat", "CAPCAF70P180X280X60-8N"),
            ("Diode, side concave", "DIOSC180X120X60-2N"),
            ("LED, side concave", "LEDSC180X120X60-2N"),
            ("LED, side flat", "LEDSF180X120X60-2N"),
            ("Fuse, side concave", "FUSSC3216X60N"),
        ],
    ),
    (
        "Round and molded two-lead parts",
        &[
            ("Resistor MELF", "MMA0204"),
            ("Diode MELF, glass", "DO-213AA"),
            ("Diode MELF, molded", "DO-213AB"),
            ("Tantalum capacitor", "EIA-3216-18"),
            ("Molded capacitor", "CAPM3216X180N"),
            ("Molded capacitor, polarized", "CAPPM3216X180N"),
            ("Molded inductor", "INDM3225X220N"),
            ("Molded inductor, precision", "INDPM3225X220N"),
            ("Molded resistor", "RESM5025X250N"),
            ("Molded fuse", "FUSM5025X250N"),
            ("Molded LED", "LEDM3528X190N"),
            ("Diode SMA", "SMA"),
            ("Diode SMB", "SMB"),
            ("Diode SMC", "SMC"),
            ("Molded diode, no polarity", "DIONM5226X240N"),
            ("SOD-123F, flat leads", "SOD-123F"),
            ("SOD with flat leads, any size", "SODFL2512X100N"),
            ("SOD-123, gull wings", "SOD-123"),
            ("SOD-323, gull wings", "SOD-323"),
            ("Aluminium electrolytic", "CAPAE-6.3x5.8"),
        ],
    ),
    (
        "Small terminals under the body",
        &[
            ("Diode DFN", "DFN1006-2"),
            ("Transistor DFN", "DFN1006-3"),
            ("Diode DFN, any size", "DIODFN140X90X50-2N"),
            ("Transistor DFN, any size", "TRXDFN120X80X50-3N"),
            ("Capacitor DFN", "CAPDFN2012X60N"),
            ("LED DFN", "LEDDFN2012X60N"),
        ],
    ),
    (
        "Crystals and oscillators",
        &[
            ("Crystal, four terminals", "XTAL-3225-4"),
            ("Crystal DFN, any size", "XTALDFN200X120X60N"),
            ("Oscillator", "OSC-5032-4"),
            ("Oscillator, any size", "OSCDFN300P600X400X130-4N"),
            ("Oscillator, corner concave", "OSCCC600X400X130N"),
            ("Oscillator, side concave", "OSCSC254P500X700X180-4N"),
            ("Crystal, side concave", "XTALSC320X250X80N"),
            ("Oscillator, J-leads", "OSCJ508P900X1400X470-4N"),
            ("Oscillator, L-leads", "OSCL508P900X1400X470-4N"),
            ("Crystal HC-49, surface mount", "HC-49-SMD"),
            ("Crystal, bent leads", "XTAL900X450X430N"),
            ("Crystal HC-49", "HC-49-U"),
            ("Oscillator DIP-14", "OSC-DIP-14"),
            ("Oscillator DIP-8", "OSC-DIP-8"),
        ],
    ),
    (
        "SOIC, SOP and SOT",
        &[
            ("SOIC-8", "MS-012-AA"),
            ("SOIC-16, wide", "MS-013-AA"),
            ("SSOP", "MO-150-AC"),
            ("TSSOP-14", "TSSOP-14"),
            ("MSOP-8", "MSOP-8"),
            ("TSOP II", "TSOP-II-44"),
            ("SOT-23", "SOT-23"),
            ("SOT-23-5", "SOT-23-5"),
            ("SC-70-6", "SC-70-6"),
            ("SOT-143", "SOT-143"),
            ("SOT-223", "SOT-223"),
            ("SOT, flat leads", "SOTFL65P230X60-6N"),
            ("SOJ", "SOJ127P900X380-26N"),
            ("SOL, leads bent in", "SOL127P900X380-26N"),
            ("Ceramic flat pack", "CFP127P1000X240-14N"),
            ("DIP with butt leads", "DIPB254P900X500-8N"),
        ],
    ),
    (
        "Power packages with a tab",
        &[
            ("SOT-89", "SOT-89"),
            ("DPAK", "TO-252-3"),
            ("DPAK, five leads", "TO-252-5"),
            ("D2PAK", "TO-263-3"),
            ("D2PAK, seven leads", "TO-263-7"),
            ("D3PAK", "TO-268-3"),
            ("TO-277A", "TO-277A"),
            ("LFPAK 56", "LFPAK-56"),
            ("Tab, any size", "TO240P1050X240-3N"),
        ],
    ),
    (
        "QFP, QFN and chip carriers",
        &[
            ("LQFP-64", "LQFP-64-10x10-0.50"),
            ("TQFP-48", "TQFP-48-7x7-0.50"),
            ("PQFP", "QFP80P1720X1720X245-64N"),
            (
                "Ceramic QFP",
                "[family]\ntype = \"chip_carrier\"\nprefix = \"CQFP\"\npins_x = 16\npins_y = 16\n\n[dims]\ne = 0.8\nb = [0.3, 0.45]\nL = [0.45, 0.75]\nE = 17.2\nE1 = 14\nD = 17.2\nD1 = 14\nA = 2.45\nA1 = 0.2\nc = 0.15\n",
            ),
            ("QFN-16", "QFN50P300X300X80-17N"),
            ("QFN-32", "QFN50P500X500X80-33N"),
            ("DFN-8", "SON50P300X300X80-9N"),
            ("PLCC-20", "MS-018-AA"),
            ("PLCC-32, rectangular", "MS-016-AE"),
            ("PLCC, any size", "PLCC127P1500X1500X440-36N"),
            ("PLCC, pin 1 at the side", "PLCCS127P1700X1700X440-36N"),
            ("LCC-20", "LCC-20"),
            ("LCC, pin 1 at the side", "LCCS65P820X820X220-40N"),
        ],
    ),
    (
        "Grid arrays",
        &[
            ("BGA, collapsing balls", "BGA100C80P10X10_900X900X120N"),
            ("BGA, staggered", "BGAS50C80P10X10_900X900X120N"),
            ("Land grid, round", "LGA64C80P8X8_700X700X90N"),
            ("Land grid, square", "LGA64S80P8X8_700X700X90N"),
            ("Column grid", "CGA64C127P8X8_1100X1100X500N"),
            ("Pillar grid", "PCGA64S127P8X8_1100X1100X500N"),
            ("Pin grid", "PGA100P254C10R10L2700X2700H450B"),
        ],
    ),
    (
        "Axial parts",
        &[
            ("Carbon or metal film resistor", "DIN0207"),
            ("Resistor, 1/8 W", "DIN0204"),
            ("Resistor, 2 W", "DIN0516"),
            (
                "Resistor, six bands",
                "jedec = \"DIN0207\"\n\n[values]\nresistance = \"4.99k\"\ntolerance = \"0.1\"\ntempco = \"25\"\n",
            ),
            (
                "Resistor, plain cylinder",
                "jedec = \"DIN0617\"\n\n[body]\nform = \"cylinder\"\nbands = []\n",
            ),
            ("Resistor, any size", "RESAD900W55L640D240B"),
            ("Resistor, standing", "RESADV300W55L640D240B"),
            ("Resistor, rectangular", "RESAR900W55L640T240H240B"),
            (
                "Resistor, rectangular, standing",
                "RESARV300W55L640T240H240B",
            ),
            ("Glass diode DO-35", "DO-35"),
            ("Glass diode DO-34", "DO-34"),
            (
                "Glass diode DO-41",
                "jedec = \"DO-41\"\n\n[body]\nform = \"glass\"\n",
            ),
            ("Diode DO-41", "DO-41"),
            ("Diode DO-201AD", "DO-201AD"),
            ("Diode, standing", "DIOADV300W55L640D240B"),
            ("Electrolytic capacitor", "CAPPAD1500W70L1000D450B"),
            ("Inductor", "INDAD1200W60L900D350B"),
            ("Fuse", "FUSAD1000W60L700D280B"),
            ("Wire jumper", "JUMP762W60B"),
        ],
    ),
    (
        "Radial capacitors and other two-lead parts",
        &[
            ("Electrolytic, 5 mm", "CAP-RADIAL-5x11"),
            ("Electrolytic, 10 mm", "CAP-RADIAL-10x12.5"),
            ("Disc capacitor", "CAPRB500W50L620T300H900B"),
            ("Film capacitor", "CAPRR500W50L720T250H700B"),
            ("Varistor", "VARRB500W60L700T400H1000B"),
            ("Thermistor", "THRMRB500W50L600T350H900B"),
            ("Inductor", "INDRD500W60D800H1000B"),
        ],
    ),
    (
        "Through-hole LEDs",
        &[
            ("1.8 mm", "LED-1.8MM"),
            ("3 mm", "LED-3MM"),
            ("5 mm", "LED-5MM"),
            ("8 mm", "LED-8MM"),
            ("10 mm", "LED-10MM"),
            (
                "5 mm, water clear",
                "jedec = \"LED-5MM\"\n\n[body]\nfinish = \"clear\"\n",
            ),
            (
                "5 mm, green",
                "jedec = \"LED-5MM\"\n\n[body]\ncolor = \"green\"\n",
            ),
            ("5 mm, flat top", "LED-5MM-FLAT"),
            ("5 mm, two colors", "LED-5MM-3"),
            ("5 mm, RGB", "LED-5MM-4"),
            ("3 mm, two colors", "LED-3MM-3"),
            ("2 mm tower", "LED-2MM-TOWER"),
            ("Rectangular", "LED-RECT-5X2"),
            ("Side view", "LED-SIDE-4.5X1.6"),
        ],
    ),
    (
        "DIP, SIP and ZIP",
        &[
            ("DIP-8", "DIP-8"),
            ("DIP-28, narrow", "DIP-28"),
            ("DIP-40, wide", "DIP-40"),
            ("Ceramic DIP", "CDIP-14"),
            ("Side-brazed DIP", "DIPC762W48P254L1100H500Q8B"),
            ("DIP socket", "DIPS762W48P254L1100H500Q8B"),
            ("SIP", "SIP-8"),
            ("ZIP", "ZIP300W48P127L2100H900Q16B"),
        ],
    ),
    (
        "Transistor packages through the board",
        &[
            ("TO-92", "TO-92"),
            ("TO-92, wide", "TO-92-WIDE"),
            ("TO-126", "TO-126-3"),
            ("TO-220", "TO-220-3"),
            ("TO-220, two leads", "TO-220-2"),
            ("TO-220, five leads", "TO-220-5"),
            ("TO-220, lying", "TO-220-3-LYING"),
            ("TO-247", "TO-247-3"),
            ("TO-264", "TO-264-3"),
            ("TO-3P", "TO-3P-3"),
            ("TO-251, IPAK", "TO-251-3"),
            ("TO-262, I2PAK", "TO-262-3"),
            ("TO-3", "TO-3"),
            ("TO-18", "TO-18-3"),
            ("TO-39", "TO-39-3"),
            ("TO-99", "TO-99-8"),
        ],
    ),
    (
        "Pin headers and sockets",
        &[
            ("Header, one row", "PinHeader_1x06_P2.54mm_Vertical"),
            ("Header, two rows", "PinHeader_2x05_P2.54mm_Vertical"),
            ("Header, right angle", "PinHeader_1x06_P2.54mm_Horizontal"),
            (
                "Header, right angle, two rows",
                "PinHeader_2x05_P2.54mm_Horizontal",
            ),
            ("Header, 2 mm", "PinHeader_2x05_P2.00mm_Vertical"),
            ("Header, 1.27 mm", "PinHeader_2x05_P1.27mm_Vertical"),
            ("Socket, one row", "PinSocket_1x06_P2.54mm_Vertical"),
            ("Socket, two rows", "PinSocket_2x05_P2.54mm_Vertical"),
            ("Socket, right angle", "PinSocket_1x06_P2.54mm_Horizontal"),
            (
                "Socket, right angle, two rows",
                "PinSocket_2x05_P2.54mm_Horizontal",
            ),
            (
                "Socket on two spacers",
                "[family]\ntype = \"header\"\nprefix = \"HDRSV\"\nrows = 2\npins = 13\n\n[dims]\ne = 2.54\nA = 13.6\nA2 = 8.5\n",
            ),
            (
                "Socket with long pins",
                "[family]\ntype = \"header\"\nprefix = \"HDRSV\"\nrows = 2\npins = 20\n\n[dims]\ne = 2.54\nA = 8.5\nL = 11\n",
            ),
        ],
    ),
    (
        "Test points",
        &[("Round", "TPCW60D250H500B"), ("Square", "TPRW60L250H500B")],
    ),
];

/// The title and the spec of the package that a name or a spec in TOML means.
pub(crate) fn spec(what: &str) -> Result<(String, String), Error> {
    if what.contains('=') {
        return Ok(("Linked spec".to_owned(), what.to_owned()));
    }
    if jedec::find(what).is_some() {
        return Ok((what.to_owned(), format!("jedec = \"{what}\"\n")));
    }
    let mut found = lookup::find(what)?;
    let first = found.swap_remove(0);
    Ok((first.name, first.spec.to_toml()?))
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use footprint_tools::{Pick, Settings, Spec, generate_with};

    /// FP-VIEW-5.1: everything the generator can make is there, and is made.
    #[test]
    fn every_kind_is_listed() {
        let (mut names, mut families) = (Vec::new(), BTreeSet::new());
        let mut wrong = Vec::new();
        let kind = |family| {
            let v = Spec {
                family: Some(family),
                ..Spec::default()
            };
            let text = v.to_toml().expect("a family is written");
            let line = |start: &str| {
                text.lines()
                    .find(|l| l.starts_with(start))
                    .map(str::to_owned)
            };
            (line("type"), line("prefix"))
        };
        for (group, entries) in KINDS {
            for (title, what) in *entries {
                let made = spec(what)
                    .and_then(|(_, text)| Spec::from_toml(&text))
                    .and_then(|s| {
                        let family = s.resolved()?.0;
                        let g =
                            generate_with(&s, Pick::Nom, &BTreeMap::new(), &Settings::default());
                        Ok((family, g?.package.ipc_name))
                    });
                match made {
                    Ok((family, name)) => {
                        families.insert(kind(family));
                        names.push(name);
                    }
                    Err(e) => wrong.push(format!("{group}, {title}: {e}")),
                }
            }
        }
        for group in lookup::prefixes() {
            let listed = |p: &&str| {
                // The sizes follow the prefix, those of test points with a letter.
                let own = |n: &String| {
                    let rest = n.strip_prefix(*p);
                    rest.is_some_and(|r| !r.starts_with(char::is_alphabetic) || p.starts_with("TP"))
                };
                names.iter().any(own)
            };
            if !group.iter().any(listed) {
                wrong.push(format!("none of {group:?}"));
            }
        }
        for o in jedec::all() {
            let k = kind(o.family());
            if !families.contains(&k) {
                wrong.push(format!("{}: {k:?}", o.id));
                families.insert(k);
            }
        }
        assert_eq!(wrong, [""; 0]);
    }
}
