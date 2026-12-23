//! Every type of package the generator can make, with the built-in outlines of each.

use footprint_tools::jedec::{self, Outline};
use footprint_tools::spec::Family;
use footprint_tools::{Error, lookup};

/// The chip sizes, and arrays of them.
const RESISTORS: &[&str] = &["0*", "1*", "2*", "3*", "4X*", "8X*"];
const CHIP_LEDS: &[&str] = &["LED-0201", "LED-0402", "LED-0603", "LED-0805", "LED-1206"];
const CHIP_LEDS_OF_FOUR: &[&str] = &[
    "LED-0404-4",
    "LED-0603-4",
    "LED-0606-4",
    "LED-0805-4",
    "LED-1210-4",
];

/// What the list has for a type of package.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Kind {
    /// One package: a [package name](lookup::find) or a spec in TOML.
    One(&'static str),
    /// The built-in outlines with these ids, or whose ids start with what is before a `*`. One
    /// that fits several goes to the closest.
    Outlines(&'static [&'static str]),
    /// The same, and more packages with their titles.
    More(
        &'static [&'static str],
        &'static [(&'static str, &'static str)],
    ),
    /// Every chip size, for a part with this letter in names, and more packages with their titles.
    Chips(&'static str, &'static [(&'static str, &'static str)]),
}
use Kind::{Chips, More, One, Outlines};

/// The types of packages by group: at least one for every family, form and name prefix.
pub(crate) const KINDS: &[(&str, &[(&str, Kind)])] = &[
    (
        "Chips",
        &[
            ("Resistor", Outlines(RESISTORS)),
            (
                "Capacitor",
                Chips("C", &[("Array 4X0603-FLAT", "CAPCAF80P160X320X60-8N")]),
            ),
            ("Inductor and ferrite bead", Chips("L", &[])),
            ("Varistor", Chips("VAR", &[])),
            ("Fuse", Outlines(&["FUSE-*"])),
        ],
    ),
    (
        "SMT LEDs",
        &[
            ("Chip", Outlines(CHIP_LEDS)),
            ("Chip, 4 terminals", Outlines(CHIP_LEDS_OF_FOUR)),
            ("Chip, concave terminals", One("LEDSC180X120X60-2N")),
            ("Chip, flat terminals", One("LEDSF180X120X60-2N")),
            ("3528, PLCC", Outlines(&["LED-3528-*"])),
            (
                "5050, 3535 and 2020",
                Outlines(&["LED-5050-*", "LED-3535-*", "LED-2020-*"]),
            ),
            (
                "2835, 3014, 3030 and 5730",
                Outlines(&["LED-2835", "LED-3014", "LED-3030", "LED-5730"]),
            ),
            ("Molded", One("LEDM3528X190N")),
            ("DFN", One("LEDDFN2012X60N")),
        ],
    ),
    (
        "SMT Diodes",
        &[
            ("Chip", Outlines(&["DIODE-*"])),
            ("SMA, SMB, SMC", Outlines(&["SMA", "SMB", "SMC"])),
            ("SMP", Outlines(&["SMP", "MICROSMP"])),
            ("SOD, flat leads", Outlines(&["SOD-*", "SMF"])),
            ("SOD, flat leads, any size", One("SODFL2512X100N")),
            ("SOD, gull wings", Outlines(&["SOD-123", "SOD-323"])),
            ("MELF", Outlines(&["DO-213A*", "MICROMELF"])),
            ("DFN", Outlines(&["DFN1006-2", "DFN0603-2"])),
            ("DFN, any size", One("DIODFN140X90X50-2N")),
            ("Bridge rectifier, chip", Outlines(&["BRIDGE-*"])),
            (
                "Bridge rectifier, gull wings",
                Outlines(&["TO-269AA", "ABS", "DFS"]),
            ),
        ],
    ),
    (
        "Round and molded two-lead parts",
        &[
            ("Resistor MELF", Outlines(&["MM*"])),
            ("Tantalum capacitor", Outlines(&["EIA-*"])),
            ("Aluminium electrolytic", Outlines(&["CAPAE-*"])),
            ("Molded capacitor", One("CAPM3216X180N")),
            ("Molded capacitor, polarized", One("CAPPM3216X180N")),
            ("Molded inductor", One("INDM3225X220N")),
            ("Molded inductor, wire wound", One("INDPM3225X220N")),
            ("Molded resistor", One("RESM5025X250N")),
            ("Molded fuse", One("FUSM5025X250N")),
        ],
    ),
    (
        "Power inductors",
        &[
            ("Molded", Outlines(&["INDUCTOR-MOLDED-*"])),
            ("Shielded, standard", Outlines(&["INDUCTOR-SHIELDED-*"])),
            ("Shielded, tower", Outlines(&["INDUCTOR-TOWER-*"])),
            ("Shielded, corner", Outlines(&["INDUCTOR-CORNER-*"])),
            ("Shielded, base", Outlines(&["INDUCTOR-BASE-*"])),
        ],
    ),
    (
        "Small terminals under the body",
        &[
            ("Transistor DFN", Outlines(&["DFN1006-3"])),
            ("Transistor DFN, any size", One("TRXDFN120X80X50-3N")),
            ("Capacitor DFN", One("CAPDFN2012X60N")),
        ],
    ),
    (
        "Crystals and oscillators",
        &[
            ("Crystal, four terminals", Outlines(&["XTAL-*"])),
            ("Oscillator", Outlines(&["OSC-*"])),
            ("Oscillator DIP", Outlines(&["OSC-DIP-*"])),
            ("Crystal HC-49", Outlines(&["HC-49-*"])),
            ("Crystal DFN, any size", One("XTALDFN200X120X60N")),
            ("Oscillator, any size", One("OSCDFN300P600X400X130-4N")),
            ("Oscillator, corner concave", One("OSCCC600X400X130N")),
            ("Oscillator, side concave", One("OSCSC254P500X700X180-4N")),
            ("Crystal, side concave", One("XTALSC320X250X80N")),
            ("Oscillator, J-leads", One("OSCJ508P900X1400X470-4N")),
            ("Oscillator, L-leads", One("OSCL508P900X1400X470-4N")),
            ("Crystal, bent leads", One("XTAL900X450X430N")),
        ],
    ),
    (
        "SOIC, SOP and SOT",
        &[
            (
                "SOIC, SOP and HSOP",
                Outlines(&[
                    "SOP-4*", "LSOP-4", "MS-012-*", "MS-013-*", "MO-119-*", "MO-155-*", "HSOP-*",
                ]),
            ),
            (
                "SSOP, HSSOP and PowerSSO",
                Outlines(&["MO-150-*", "MO-118-*", "HSSOP-*", "PowerSSO-*"]),
            ),
            ("QSOP", Outlines(&["MO-137-*"])),
            (
                "TSSOP and HTSSOP",
                Outlines(&["TSSOP-*", "MO-153-*", "HTSSOP-*"]),
            ),
            ("TVSOP", Outlines(&["MO-194-*"])),
            ("MSOP", Outlines(&["MSOP-*"])),
            ("TSOP I", Outlines(&["MO-142-*"])),
            ("TSOP II", Outlines(&["TSOP-II-*"])),
            (
                "SOT-23",
                Outlines(&["SOT-23*", "TSOT-23-*", "SOT-26-*", "SOT-346"]),
            ),
            ("SC-70", Outlines(&["SC-70*"])),
            (
                "SOT-143 and SOT-343",
                Outlines(&["SOT-143", "SOT-343", "SC-82AA"]),
            ),
            ("SOT-223", Outlines(&["SOT-223*"])),
            ("SOT-416 and SOT-523", Outlines(&["SOT-416", "SOT-523"])),
            (
                "SOT, flat leads",
                Outlines(&["SOT-5*", "SOT-6*", "SOT-7*", "SOT-9*"]),
            ),
            ("HDSOP: DDPAK, QDPAK, TOLT", Outlines(&["HDSOP-*"])),
            ("SMDIP", Outlines(&["SMDIP-*"])),
            ("SOJ", Outlines(&["MS-023-*", "MS-027-*"])),
            ("SOL, leads bent in", One("SOL127P900X380-26N")),
            ("Ceramic flat pack", One("CFP127P1000X240-14N")),
            ("DIP with butt leads", One("DIPB254P900X500-8N")),
        ],
    ),
    (
        "Power packages with a tab",
        &[
            ("SOT-89", Outlines(&["SOT-89*"])),
            ("DPAK", Outlines(&["TO-252-*"])),
            ("D2PAK", Outlines(&["TO-263-*"])),
            ("D3PAK", Outlines(&["TO-268-*"])),
            ("TO-277A", Outlines(&["TO-277A"])),
            ("LFPAK", Outlines(&["LFPAK-*"])),
            ("TOLL", Outlines(&["TOLL"])),
            ("Tab, any size", One("TO240P1050X240-3N")),
        ],
    ),
    (
        "QFP, QFN and chip carriers",
        &[
            ("LQFP", Outlines(&["LQFP-*"])),
            ("TQFP", Outlines(&["TQFP-*"])),
            ("PQFP", Outlines(&["PQFP-*"])),
            (
                "Ceramic QFP",
                One(
                    "[family]\ntype = \"chip_carrier\"\nprefix = \"CQFP\"\npins_x = 16\npins_y = 16\n\n[dims]\ne = 0.8\nb = [0.3, 0.45]\nL = [0.45, 0.75]\nE = 17.2\nE1 = 14\nD = 17.2\nD1 = 14\nA = 2.45\nA1 = 0.2\nc = 0.15\n",
                ),
            ),
            ("QFN", Outlines(&["QFN-*"])),
            ("QFN, MO-241", Outlines(&["MO-241-*"])),
            ("DFN", Outlines(&["DFN-*", "MO-240-*"])),
            ("PLCC", Outlines(&["MS-018-*", "MS-016-*"])),
            ("PLCC, any size", One("PLCC127P1500X1500X440-36N")),
            ("PLCC, pin 1 at the side", One("PLCCS127P1700X1700X440-36N")),
            ("LCC", Outlines(&["LCC-*"])),
            ("LCC, pin 1 at the side", One("LCCS65P820X820X220-40N")),
        ],
    ),
    (
        "Grid arrays",
        &[
            ("BGA", Outlines(&["BGA-*"])),
            ("BGA, collapsing balls", One("BGA100C80P10X10_900X900X120N")),
            ("BGA, staggered", One("BGAS50C80P10X10_900X900X120N")),
            ("Land grid, round", One("LGA64C80P8X8_700X700X90N")),
            ("Land grid, square", One("LGA64S80P8X8_700X700X90N")),
            ("Column grid", One("CGA64C127P8X8_1100X1100X500N")),
            ("Pillar grid", One("PCGA64S127P8X8_1100X1100X500N")),
            ("Pin grid", One("PGA100P254C10R10L2700X2700H450B")),
        ],
    ),
    (
        "Axial parts",
        &[
            (
                "Resistor with bands",
                More(
                    &["DIN0*"],
                    &[
                        ("Standing, 6.4 x 2.4 mm", "RESADV300W55L640D240B"),
                        (
                            "Plain cylinder, no bands",
                            "jedec = \"DIN0617\"\n\n[body]\nform = \"cylinder\"\nbands = []\n",
                        ),
                    ],
                ),
            ),
            (
                "Glass diode",
                More(
                    &["DO-34", "DO-35"],
                    &[(
                        "DO-41, glass",
                        "jedec = \"DO-41\"\n\n[body]\nform = \"glass\"\n",
                    )],
                ),
            ),
            (
                "Diode",
                Outlines(&["DO-41", "DO-15", "DO-201*", "A-405", "P600"]),
            ),
            ("Resistor, rectangular", One("RESAR900W55L640T240H240B")),
            (
                "Resistor, rectangular, standing",
                One("RESARV300W55L640T240H240B"),
            ),
            ("Diode, standing", One("DIOADV300W55L640D240B")),
            ("Electrolytic capacitor", One("CAPPAD1500W70L1000D450B")),
            ("Inductor", One("INDAD1200W60L900D350B")),
            ("Fuse", One("FUSAD1000W60L700D280B")),
            ("Wire jumper", One("JUMP762W60B")),
        ],
    ),
    (
        "Radial capacitors and other two-lead parts",
        &[
            ("Electrolytic capacitor", Outlines(&["CAP-RADIAL-*"])),
            ("Film capacitor", Outlines(&["CAP-FILM-*"])),
            ("Disc capacitor", One("CAPRB500W50L620T300H900B")),
            ("Varistor", One("VARRB500W60L700T400H1000B")),
            ("Resettable fuse", One("FUSRB500W50L750T310H1200B")),
            ("Inductor", One("INDRD500W60D800H1000B")),
        ],
    ),
    (
        "Through-hole LEDs",
        &[
            (
                "Round",
                Outlines(&["LED-1.8MM", "LED-3MM*", "LED-5MM*", "LED-8MM", "LED-10MM"]),
            ),
            (
                "Tower, rectangular, side view",
                Outlines(&["LED-2MM-TOWER", "LED-RECT-*", "LED-SIDE-*"]),
            ),
            ("Four leads in a square", Outlines(&["LED-SUPERFLUX-*"])),
            (
                "5 mm, water clear",
                One("jedec = \"LED-5MM\"\n\n[body]\nfinish = \"clear\"\n"),
            ),
            (
                "5 mm, green",
                One("jedec = \"LED-5MM\"\n\n[body]\ncolor = \"green\"\n"),
            ),
        ],
    ),
    (
        "DIP, SIP and ZIP",
        &[
            ("DIP", Outlines(&["DIP-*"])),
            ("Ceramic DIP", Outlines(&["CDIP-*"])),
            ("Side-brazed DIP", One("DIPC762W48P254L1100H500Q8B")),
            ("DIP socket", One("DIPS762W48P254L1100H500Q8B")),
            ("SIP", Outlines(&["SIP-*"])),
            ("Resistor array SIP", Outlines(&["RESISTOR-SIP-*"])),
            ("ZIP", One("ZIP300W48P127L2100H900Q16B")),
        ],
    ),
    (
        "Through-hole transistors",
        &[
            ("TO-92", Outlines(&["TO-92*"])),
            ("TO-126", Outlines(&["TO-126-*"])),
            ("TO-220", Outlines(&["TO-220-*"])),
            ("TO-220F, full plastic", Outlines(&["TO-220F-*"])),
            ("TO-247", Outlines(&["TO-247-*"])),
            ("TO-264", Outlines(&["TO-264-*"])),
            ("TO-218 and TO-3P", Outlines(&["TO-218-*", "TO-3P*"])),
            ("TO-251, IPAK", Outlines(&["TO-251-*"])),
            ("TO-262, I2PAK", Outlines(&["TO-262-*"])),
            (
                "TO-3 and other cans with a flange",
                Outlines(&["TO-3", "TO-38-*"]),
            ),
            (
                "TO-18 and other small cans",
                Outlines(&["TO-18-*", "TO-46-*", "TO-52-*", "TO-72-*", "TO-17-*"]),
            ),
            (
                "TO-39 and TO-5",
                Outlines(&["TO-39-*", "TO-5-*", "TO-11-*", "TO-8-*"]),
            ),
            (
                "TO-99, TO-100 and other many-lead cans",
                Outlines(&["TO-99-*", "TO-75-*", "TO-78-*", "TO-100-*"]),
            ),
            (
                "TO-18, glass window",
                One("jedec = \"TO-18-3\"\n\n[body]\nform = \"window\"\n"),
            ),
            (
                "TO-46, lens",
                One("jedec = \"TO-46-3\"\n\n[body]\nform = \"lens\"\n"),
            ),
        ],
    ),
    (
        "Through-hole bridge rectifiers",
        &[
            ("In line", Outlines(&["GB*", "KBP", "KBL", "KBU"])),
            ("Round", Outlines(&["WOB*"])),
            ("Square", Outlines(&["KBPC*", "BR-*"])),
        ],
    ),
    (
        "Pin headers and sockets",
        &[
            ("Header, one row", One("PinHeader_1x06_P2.54mm_Vertical")),
            ("Header, two rows", One("PinHeader_2x05_P2.54mm_Vertical")),
            (
                "Header, right angle",
                One("PinHeader_1x06_P2.54mm_Horizontal"),
            ),
            (
                "Header, right angle, two rows",
                One("PinHeader_2x05_P2.54mm_Horizontal"),
            ),
            ("Header, 2 mm", One("PinHeader_2x05_P2.00mm_Vertical")),
            ("Header, 1.27 mm", One("PinHeader_2x05_P1.27mm_Vertical")),
            ("Shrouded header", One("IDC-Header_2x05_P2.54mm_Vertical")),
            (
                "Shrouded header, right angle",
                One("IDC-Header_2x05_P2.54mm_Horizontal"),
            ),
            (
                "Shrouded header, 2 mm",
                One("BoxHeader_2x05_P2.00mm_Vertical"),
            ),
            (
                "Shrouded header, 1.27 mm",
                One("BoxHeader_2x05_P1.27mm_Vertical"),
            ),
            (
                "Shrouded header SMT",
                One("BoxHeader_2x05_P1.27mm_Vertical_SMD"),
            ),
            ("Header SMT", One("PinHeader_2x05_P2.54mm_Vertical_SMD")),
            (
                "Header SMT, 1.27 mm",
                One("PinHeader_2x05_P1.27mm_Vertical_SMD"),
            ),
            (
                "Header SMT, one row",
                One("PinHeader_1x06_P2.54mm_Vertical_SMD_Pin1Left"),
            ),
            ("Socket, 2 mm", One("PinSocket_2x05_P2.00mm_Vertical")),
            ("Socket, 1.27 mm", One("PinSocket_2x05_P1.27mm_Vertical")),
            ("Socket SMT", One("PinSocket_2x05_P2.54mm_Vertical_SMD")),
            ("Socket, one row", One("PinSocket_1x06_P2.54mm_Vertical")),
            ("Socket, two rows", One("PinSocket_2x05_P2.54mm_Vertical")),
            (
                "Socket, right angle",
                One("PinSocket_1x06_P2.54mm_Horizontal"),
            ),
            (
                "Socket, right angle, two rows",
                One("PinSocket_2x05_P2.54mm_Horizontal"),
            ),
        ],
    ),
    (
        "Test points",
        &[
            ("Round", One("TPCW60D250H500B")),
            ("Square", One("TPRW60L250H500B")),
        ],
    ),
];

/// A built-in outline as the list shows it.
struct Listed {
    outline: Outline,
    /// Its place in [`KINDS`]: the group and the type in it.
    kind: Option<(usize, usize)>,
}

/// A package of the list: what is shown, what it opens and what more to say about it.
#[derive(Debug, Clone)]
pub(crate) struct Package {
    /// Empty for a type that is one package.
    pub title: String,
    pub what: String,
    pub about: String,
}

/// The packages of each type, in the order of [`KINDS`].
pub(crate) fn packages() -> Vec<Vec<Vec<Package>>> {
    let mut listed: Vec<Listed> = (jedec::all().into_iter())
        .map(|outline| Listed {
            kind: closest(&outline),
            outline,
        })
        .collect();
    // Chip sizes by their code, from 008004 up, before the arrays of them.
    listed.sort_by_cached_key(|l| {
        let id = is_chip(&l.outline).then(|| l.outline.id.clone());
        (id.is_none(), id)
    });
    let built_in = |g: usize, k: usize| {
        let own = listed.iter().filter(move |l| l.kind == Some((g, k)));
        own.map(|l| Package {
            title: title(&l.outline),
            what: l.outline.id.clone(),
            about: l.outline.description.clone(),
        })
    };
    let others = |more: &'static [(&'static str, &'static str)]| {
        more.iter().map(|(title, what)| Package {
            title: (*title).to_owned(),
            what: (*what).to_owned(),
            about: String::new(),
        })
    };
    let of_kind = |g: usize, k: usize, kind: Kind| -> Vec<Package> {
        match kind {
            One(what) => vec![Package {
                title: String::new(),
                what: what.to_owned(),
                about: String::new(),
            }],
            Outlines(_) => built_in(g, k).collect(),
            More(_, more) => built_in(g, k).chain(others(more)).collect(),
            Chips(letter, more) => (listed.iter())
                .filter(|l| is_chip(&l.outline))
                .map(|l| Package {
                    title: title(&l.outline),
                    what: format!("{letter}{}", l.outline.id),
                    about: String::new(),
                })
                .chain(others(more))
                .collect(),
        }
    };
    let groups = KINDS.iter().enumerate();
    groups
        .map(|(g, (_, kinds))| {
            let kinds = kinds.iter().enumerate();
            kinds.map(|(k, (_, kind))| of_kind(g, k, *kind)).collect()
        })
        .collect()
}

/// Whether it is a size for any kind of chip.
fn is_chip(o: &Outline) -> bool {
    matches!(o.family(), Family::Chip { prefix } if prefix == "RESC")
}

/// The type whose pattern has the most in common with the id.
fn closest(o: &Outline) -> Option<(usize, usize)> {
    let mut best: Option<(usize, (usize, usize))> = None;
    for (g, (_, kinds)) in KINDS.iter().enumerate() {
        for (k, (_, kind)) in kinds.iter().enumerate() {
            let (Outlines(patterns) | More(patterns, _)) = kind else {
                continue;
            };
            for p in *patterns {
                let fits = match p.strip_suffix('*') {
                    Some(start) => o.id.starts_with(start),
                    None => o.id == *p,
                };
                if fits && best.is_none_or(|(most, _)| p.len() > most) {
                    best = Some((p.len(), (g, k)));
                }
            }
        }
    }
    best.map(|(_, at)| at)
}

/// The id, with the size or the usual name where it does not say it: `0603 (1608 metric)`,
/// `SOIC-8, MS-012-AA`.
fn title(o: &Outline) -> String {
    let first = o.description.split(',').next().unwrap_or_default();
    let named = ["Diode ", "Bridge ", "LED ", "Fuse "];
    if let Some(sizes) = first.strip_prefix("Chip ") {
        sizes.to_owned()
    } else if named.iter().any(|n| first.starts_with(n)) {
        first.to_owned()
    } else if o.id.starts_with("MS-") || o.id.starts_with("MO-") {
        format!("{first}, {}", o.id)
    } else {
        o.id.clone()
    }
}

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
        let whats = packages().into_iter().flatten().flatten().map(|p| p.what);
        for what in whats {
            let made = spec(&what)
                .and_then(|(_, text)| Spec::from_toml(&text))
                .and_then(|s| {
                    let family = s.resolved()?.0;
                    let g = generate_with(&s, Pick::Nom, &BTreeMap::new(), &Settings::default());
                    Ok((family, g?.package.ipc_name))
                });
            match made {
                Ok((family, name)) => {
                    families.insert(kind(family));
                    names.push(name);
                }
                Err(e) => wrong.push(format!("{what}: {e}")),
            }
        }
        // Other names of types that are there: beads and thermistors look like inductors and
        // resistors, parts with a polarity like those without, and diodes with end caps like
        // other chips.
        let same = [
            "BEADC", "THRMC", "THRMRB", "DIOC", "DIONC", "DIONM", "CAPPC",
        ];
        for group in lookup::prefixes() {
            let listed = |p: &&str| {
                // The sizes follow the prefix, those of test points with a letter.
                let own = |n: &String| {
                    let rest = n.strip_prefix(*p);
                    rest.is_some_and(|r| !r.starts_with(char::is_alphabetic) || p.starts_with("TP"))
                };
                same.contains(p) || names.iter().any(own)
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
