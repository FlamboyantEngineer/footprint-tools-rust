//! Every type of package the generator can make, with the built-in outlines of each.

use footprint_tools::jedec::{self, Outline};
use footprint_tools::spec::Family;
use footprint_tools::{Error, lookup};

/// The chip sizes, and arrays of them.
const RESISTORS: &[&str] = &["0*", "1*", "2*", "3*", "4X*", "8X*"];
/// Chip LEDs, of two and of four terminals.
const CHIP_LEDS: &[&str] = &["LED-0*", "LED-1206", "LED-1210-4"];

/// What the list has for a type of package.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Kind {
    /// One package: a [package name](lookup::find) or a spec in TOML.
    One(&'static str),
    /// The built-in outlines with these ids, or whose ids start and end with what is around a `*`. One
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

/// A type of package: its name, more words to find it by, and what the list has for it.
pub(crate) type Type = (&'static str, &'static str, Kind);

/// The types of packages by group, each with more words to find it by: at least one for every
/// family, form and name prefix. Parts with a look of their own are grouped by part, and packages
/// that hold anything by package; what mounts on the surface comes first.
pub(crate) const KINDS: &[(&str, &[Type])] = &[
    (
        "Resistors",
        &[
            ("Chip", "resistor array thermistor", Outlines(RESISTORS)),
            ("MELF", "cylindrical", Outlines(&["MM*"])),
            ("Molded", "", One("RESM5025X250N")),
            (
                "Axial",
                "resistor with bands",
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
                "Axial, rectangular",
                "cement",
                More(
                    &[],
                    &[
                        ("Lying, 6.4 x 2.4 mm", "RESAR900W55L640T240H240B"),
                        ("Standing, 6.4 x 2.4 mm", "RESARV300W55L640T240H240B"),
                    ],
                ),
            ),
            (
                "SIP array",
                "resistor network",
                Outlines(&["RESISTOR-SIP-*"]),
            ),
            ("Wire jumper", "zero ohm link", One("JUMP762W60B")),
        ],
    ),
    (
        "Capacitors",
        &[
            (
                "Chip",
                "ceramic MLCC",
                Chips("C", &[("Array 4X0603-FLAT", "CAPCAF80P160X320X60-8N")]),
            ),
            (
                "Molded",
                "tantalum polymer",
                More(
                    &["EIA-*"],
                    &[
                        ("3.2 x 1.6 mm, no polarity", "CAPM3216X180N"),
                        ("3.2 x 1.6 mm, polarized", "CAPPM3216X180N"),
                    ],
                ),
            ),
            ("DFN", "", One("CAPDFN2012X60N")),
            (
                "Electrolytic, SMT",
                "aluminum aluminium can polymer",
                Outlines(&["CAPAE-*"]),
            ),
            (
                "Electrolytic, radial",
                "aluminum aluminium can polymer",
                Outlines(&["CAP-RADIAL-*"]),
            ),
            (
                "Electrolytic, axial",
                "aluminum aluminium can",
                One("CAPPAD1500W70L1000D450B"),
            ),
            ("Film", "box", Outlines(&["CAP-FILM-*"])),
            ("Disc", "ceramic radial", One("CAPRB500W50L620T300H900B")),
        ],
    ),
    (
        "Inductors",
        &[
            ("Chip", "ferrite bead", Chips("L", &[])),
            (
                "Molded",
                "power",
                More(
                    &["INDUCTOR-MOLDED-*"],
                    &[
                        ("3.2 x 2.5 mm", "INDM3225X220N"),
                        ("3.2 x 2.5 mm, wire wound", "INDPM3225X220N"),
                    ],
                ),
            ),
            (
                "Shielded, standard",
                "power square",
                Outlines(&["INDUCTOR-SHIELDED-*"]),
            ),
            ("Shielded, tower", "power", Outlines(&["INDUCTOR-TOWER-*"])),
            (
                "Shielded, corner",
                "power",
                Outlines(&["INDUCTOR-CORNER-*"]),
            ),
            ("Shielded, base", "power", Outlines(&["INDUCTOR-BASE-*"])),
            ("Axial", "", One("INDAD1200W60L900D350B")),
            ("Radial", "", One("INDRD500W60D800H1000B")),
        ],
    ),
    (
        "Fuses and varistors",
        &[
            ("Fuse, chip", "", Outlines(&["FUSE-*"])),
            ("Fuse, molded", "", One("FUSM5025X250N")),
            ("Fuse, axial", "", One("FUSAD1000W60L700D280B")),
            (
                "Fuse, disc",
                "resettable radial PTC",
                One("FUSRB500W50L750T310H1200B"),
            ),
            ("Varistor, chip", "", Chips("VAR", &[])),
            (
                "Varistor, disc",
                "radial MOV",
                One("VARRB500W60L700T400H1000B"),
            ),
        ],
    ),
    (
        "Diodes",
        &[
            ("Chip", "", Outlines(&["DIODE-*"])),
            ("MELF", "cylindrical", Outlines(&["DO-213A*", "MICROMELF"])),
            (
                "SMA, SMB and SMC",
                "DO-214",
                Outlines(&["SMA", "SMB", "SMC", "DO-214*"]),
            ),
            (
                "SMP",
                "flat, with a plate",
                Outlines(&["SMP", "MICROSMP", "DO-221B*"]),
            ),
            (
                "SOD, gull wings",
                "",
                Outlines(&["SOD-123", "SOD-323", "DO-215*", "SC-77*", "SC-78"]),
            ),
            (
                "SOD, flat leads",
                "",
                More(
                    &[
                        "SOD-*", "SMF", "DO-219*", "DO-221A*", "SC-80", "SC-90*", "SC-104*",
                    ],
                    &[("2.5 x 1.2 mm", "SODFL2512X100N")],
                ),
            ),
            (
                "DFN",
                "",
                More(
                    &[
                        "DFN1006-2",
                        "DFN0603-2",
                        "MO-343-*",
                        "MO-236-AC",
                        "MO-236-AD",
                        "MO-236-EA",
                    ],
                    &[("1.4 x 0.9 mm", "DIODFN140X90X50-2N")],
                ),
            ),
            (
                "Axial",
                "glass",
                More(
                    &[
                        "DO-34", "DO-35", "DO-41", "DO-15", "DO-201*", "A-405", "P600", "DO-7",
                        "DO-14", "DO-16", "DO-26", "DO-29", "DO-32", "DO-39", "DO-204*", "SC-47",
                        "SC-54",
                    ],
                    &[
                        (
                            "DO-41, glass",
                            "jedec = \"DO-41\"\n\n[body]\nform = \"glass\"\n",
                        ),
                        ("Standing, 6.4 x 2.4 mm", "DIOADV300W55L640D240B"),
                    ],
                ),
            ),
            ("Bridge, chip", "rectifier", Outlines(&["BRIDGE-*"])),
            (
                "Bridge, gull wings",
                "rectifier",
                Outlines(&["TO-269AA", "ABS", "DFS"]),
            ),
            (
                "Bridge, in line",
                "rectifier",
                Outlines(&["GB*", "KBP", "KBL", "KBU"]),
            ),
            ("Bridge, round", "rectifier", Outlines(&["WOB*"])),
            ("Bridge, square", "rectifier", Outlines(&["KBPC*", "BR-*"])),
        ],
    ),
    (
        "LEDs",
        &[
            (
                "Chip",
                "SMT",
                More(
                    CHIP_LEDS,
                    &[
                        ("Concave terminals, 1.8 x 1.2 mm", "LEDSC180X120X60-2N"),
                        ("Flat terminals, 1.8 x 1.2 mm", "LEDSF180X120X60-2N"),
                    ],
                ),
            ),
            (
                "SON",
                "without exposed pad USON XSON",
                Outlines(&[
                    "MO-252-*",
                    "MO-287-*",
                    "MO-236-BA",
                    "MO-236-DA",
                    "MO-196-*",
                    "MO-197-*",
                    "MO-209-*",
                ]),
            ),
            (
                "PLCC",
                "SMT gull wings",
                More(
                    &["LED-3528-*", "LED-5050-*", "LED-3535-*"],
                    &[("3.5 x 2.8 mm, molded", "LEDM3528X190N")],
                ),
            ),
            (
                "Flat leads",
                "SMT",
                Outlines(&["LED-2020-*", "LED-2835", "LED-3014", "LED-3030", "LED-5730"]),
            ),
            ("DFN", "SMT", One("LEDDFN2012X60N")),
            (
                "Through-hole, round",
                "lamp",
                Outlines(&["LED-1.8MM", "LED-3MM*", "LED-5MM*", "LED-8MM", "LED-10MM"]),
            ),
            (
                "Through-hole, rectangular and tower",
                "lamp side view",
                Outlines(&["LED-2MM-TOWER", "LED-RECT-*", "LED-SIDE-*"]),
            ),
            (
                "Through-hole, four leads",
                "lamp square superflux",
                Outlines(&["LED-SUPERFLUX-*"]),
            ),
        ],
    ),
    (
        "Crystals and oscillators",
        &[
            (
                "Crystal, SMT",
                "DFN",
                More(
                    &["XTAL-*"],
                    &[
                        ("2 x 1.2 mm", "XTALDFN200X120X60N"),
                        ("3.2 x 2.5 mm, side concave", "XTALSC320X250X80N"),
                    ],
                ),
            ),
            (
                "Crystal, HC-49",
                "",
                More(
                    &["HC-49-*"],
                    &[("9 x 4.5 mm, bent leads", "XTAL900X450X430N")],
                ),
            ),
            (
                "Oscillator, SMT",
                "DFN",
                More(
                    &["OSC-*"],
                    &[
                        ("6 x 4 mm", "OSCDFN300P600X400X130-4N"),
                        ("6 x 4 mm, corner concave", "OSCCC600X400X130N"),
                        ("5 x 7 mm, side concave", "OSCSC254P500X700X180-4N"),
                    ],
                ),
            ),
            (
                "Oscillator, J-leads and L-leads",
                "",
                More(
                    &[],
                    &[
                        ("J-leads, 9 x 14 mm", "OSCJ508P900X1400X470-4N"),
                        ("L-leads, 9 x 14 mm", "OSCL508P900X1400X470-4N"),
                    ],
                ),
            ),
            (
                "Oscillator, DIP",
                "through-hole can",
                Outlines(&["OSC-DIP-*"]),
            ),
        ],
    ),
    (
        "SOIC, SOP and SOT",
        &[
            (
                "SOT-23",
                "TSOT SOT-26",
                Outlines(&[
                    "SOT-23*",
                    "TSOT-23-*",
                    "SOT-26-*",
                    "SOT-346",
                    "HSOT-23-*",
                    "TO-236-*",
                    "SC-59*",
                    "SC-95",
                    "SC-96",
                ]),
            ),
            (
                "SC-70",
                "SOT-323 SOT-353 SOT-363",
                Outlines(&["SC-70*", "MO-223-*"]),
            ),
            (
                "SOT-143 and SOT-343",
                "",
                Outlines(&["SOT-143", "SOT-343", "SC-61*", "SC-82*"]),
            ),
            (
                "SOT-416 and SOT-523",
                "",
                Outlines(&["SOT-416", "SOT-523", "SC-75*"]),
            ),
            (
                "SOT, flat leads",
                "",
                Outlines(&[
                    "SOT-5*", "SOT-6*", "SOT-7*", "SOT-9*", "SOT-490", "SOT-323F", "MO-293-*",
                    "SC-81", "SC-105*", "SC-106*", "SC-107*",
                ]),
            ),
            ("SOT-89", "", Outlines(&["SOT-89*", "TO-243-*"])),
            ("SOT-223", "", Outlines(&["SOT-223*"])),
            (
                "SOIC, SOP and HSOP",
                "",
                Outlines(&[
                    "SOP-4*",
                    "LSOP-4",
                    "MS-012-*",
                    "MS-013-*",
                    "MO-119-*",
                    "MO-155-*",
                    "HSOP-*",
                    "MO-046-*",
                    "MO-059-*",
                    "MO-099-*",
                    "MO-120-*",
                    "MO-166-*",
                    "MO-174",
                    "MO-175-*",
                    "MO-180-*",
                    "MO-184-*",
                    "MO-189-AA-1",
                    "MO-189-BA-1",
                    "MO-189-BB-1",
                    "MO-189-BC-1",
                    "MO-226-*",
                    "MO-230-*",
                ]),
            ),
            (
                "SSOP, HSSOP and PowerSSO",
                "",
                Outlines(&[
                    "MO-150-*",
                    "MO-118-*",
                    "HSSOP-*",
                    "PowerSSO-*",
                    "MO-117-*",
                    "MO-152-*",
                    "MO-154-*",
                    "MO-164-*",
                    "MO-271-*",
                    "MO-272-*",
                    "MO-286-*",
                ]),
            ),
            ("QSOP", "", Outlines(&["MO-137-*"])),
            (
                "TSSOP, HTSSOP and TVSOP",
                "",
                Outlines(&["TSSOP-*", "MO-153-*", "HTSSOP-*", "MO-194-*"]),
            ),
            ("MSOP", "", Outlines(&["MSOP-*", "MO-187-*", "MO-345-*"])),
            (
                "TSOP",
                "TSOP I TSOP II",
                Outlines(&[
                    "MO-142-*",
                    "TSOP-II-*",
                    "MS-024-*",
                    "MS-025-*",
                    "MO-135-*",
                    "MO-182-*",
                    "MO-183-*",
                    "MO-249-*",
                    "MO-259-*",
                ]),
            ),
            (
                "SOJ and SOL",
                "J-leads",
                More(
                    &[
                        "MS-023-*", "MS-027-*", "MO-077-*", "MO-088-*", "MO-091-*", "MO-105-*",
                        "MO-121-*", "MO-123-*", "MO-124-*", "MO-165-*", "MO-181-*", "MO-199-*",
                    ],
                    &[("SOL-26, leads bent in", "SOL127P900X380-26N")],
                ),
            ),
            ("Ceramic flat pack", "CFP", One("CFP127P1000X240-14N")),
        ],
    ),
    (
        "Power packages, SMT",
        &[
            (
                "DPAK",
                "TO-252",
                Outlines(&["TO-252-*", "TS-003-AA", "MO-306-AA", "SC-98*"]),
            ),
            (
                "D2PAK",
                "TO-263",
                More(
                    &["TO-263-*", "TS-005-AA"],
                    &[("Three leads, 2.4 mm pitch", "TO240P1050X240-3N")],
                ),
            ),
            ("D3PAK", "TO-268", Outlines(&["TO-268-*"])),
            ("Header, wide", "MO-169", Outlines(&["MO-169-*"])),
            ("TO-277", "SMPC", Outlines(&["TO-277A"])),
            ("TO-278", "SC-97", Outlines(&["TO-278-*", "SC-97"])),
            ("LFPAK", "", Outlines(&["LFPAK-*", "MO-235-*"])),
            ("TOLL", "TOLG", Outlines(&["TOLL", "MO-319", "MO-327-*"])),
            (
                "DDPAK, QDPAK and TOLT",
                "HDSOP top side cooling",
                Outlines(&["HDSOP-*", "MO-359-*"]),
            ),
        ],
    ),
    (
        "QFP, QFN and DFN",
        &[
            ("LQFP", "", Outlines(&["LQFP-*"])),
            ("TQFP", "", Outlines(&["TQFP-*", "MO-212-*"])),
            (
                "PQFP",
                "",
                Outlines(&[
                    "PQFP-*",
                    "MS-022-*",
                    "MS-029-*",
                    "MO-071-*",
                    "MO-108-*",
                    "MO-112-*",
                    "MO-189-AA",
                    "MO-189-BA",
                    "MO-189-BB",
                    "MO-189-BC",
                ]),
            ),
            (
                "Ceramic QFP",
                "CQFP",
                Outlines(&["MO-082-*", "MO-084-*", "MO-114-*"]),
            ),
            (
                "QFN",
                "DHVQFN MO-241",
                Outlines(&[
                    "QFN-*", "MO-241-*", "WQFN-*", "UQFN-*", "MO-251-*", "MO-254-*", "MO-255-*",
                    "MO-247-*", "MO-257-*", "MO-263-*",
                ]),
            ),
            (
                "DFN",
                "SON transistor",
                More(
                    &[
                        "DFN-*",
                        "UDFN-*",
                        "MO-240-*",
                        "MO-245-*",
                        "MO-232-*",
                        "MO-340-*",
                        "MO-364-*",
                        "DFN1006-3",
                        "MO-236-AA",
                        "MO-236-AB",
                        "SC-102",
                        "SC-103",
                    ],
                    &[("Transistor, 1.2 x 0.8 mm", "TRXDFN120X80X50-3N")],
                ),
            ),
            (
                "PLCC",
                "chip carrier J-leads",
                More(
                    &["MS-018-*", "MS-016-*", "MO-047-*", "MO-087-*"],
                    &[
                        ("PLCC-36", "PLCC127P1500X1500X440-36N"),
                        ("PLCC-36, pin 1 at the side", "PLCCS127P1700X1700X440-36N"),
                    ],
                ),
            ),
            (
                "Ceramic, three plates",
                "TO-276 transistor",
                Outlines(&["TO-276-*"]),
            ),
            (
                "LCC",
                "leadless chip carrier",
                More(
                    &["LCC-*", "MO-041-*", "MS-014-*"],
                    &[("LCC-40, pin 1 at the side", "LCCS65P820X820X220-40N")],
                ),
            ),
        ],
    ),
    (
        "Grid arrays",
        &[
            (
                "BGA, 1 mm and wider",
                "ball grid",
                Outlines(&["BGA-*-1.0", "BGA-*-1.27", "BGA-*-1.5"]),
            ),
            (
                "BGA, 0.65 to 0.8 mm",
                "ball grid FBGA",
                Outlines(&["BGA-*-0.8", "BGA-*-0.75", "BGA-*-0.7", "BGA-*-0.65"]),
            ),
            (
                "BGA, 0.5 mm and finer",
                "ball grid FBGA WLCSP",
                Outlines(&["BGA-*-0.5", "BGA-*-0.4", "BGA-*-0.35"]),
            ),
            (
                "BGA, other grids",
                "ball staggered two pitches",
                More(
                    &["BGA-*"],
                    &[("BGA-50, staggered", "BGAS50C80P10X10_900X900X120N")],
                ),
            ),
            ("BGA, ceramic", "ball CBGA", Outlines(&["CBGA-*"])),
            (
                "LGA",
                "land",
                More(
                    &[],
                    &[
                        ("LGA-64, round lands", "LGA64C80P8X8_700X700X90N"),
                        ("LGA-64, square lands", "LGA64S80P8X8_700X700X90N"),
                    ],
                ),
            ),
            (
                "CGA",
                "column pillar CCGA",
                More(
                    &["CGA-*"],
                    &[
                        ("CGA-64, columns", "CGA64C127P8X8_1100X1100X500N"),
                        ("CGA-64, pillars", "PCGA64S127P8X8_1100X1100X500N"),
                    ],
                ),
            ),
            (
                "PGA",
                "pin through-hole",
                More(
                    &["MS-017-*"],
                    &[("PGA-100, full grid", "PGA100P254C10R10L2700X2700H450B")],
                ),
            ),
        ],
    ),
    (
        "DIP, SIP and ZIP",
        &[
            (
                "DIP",
                "",
                Outlines(&[
                    "DIP-*", "MS-001-*", "MS-010-*", "MO-001-*", "MO-015-*", "MO-016-*",
                    "MO-024-*", "MO-095-*", "MO-122-*",
                ]),
            ),
            (
                "Shrink DIP",
                "SDIP",
                Outlines(&["MS-019-*", "MS-020-*", "MS-021-*", "MO-026-*"]),
            ),
            (
                "DIP, SMT leads",
                "SMDIP gull wings",
                More(&["SMDIP-*"], &[("DIP-8, butt leads", "DIPB254P900X500-8N")]),
            ),
            (
                "Ceramic DIP",
                "CDIP",
                Outlines(&["CDIP-*", "MS-030-*", "MS-031-*", "MS-032-*", "MO-103-*"]),
            ),
            (
                "Side-brazed DIP",
                "SBDIP",
                Outlines(&["MS-015-*", "MO-037-*", "MO-038-*", "MO-039-*"]),
            ),
            ("DIP socket", "", One("DIPS762W48P254L1100H500Q8B")),
            ("SIP", "", Outlines(&["SIP-*"])),
            ("ZIP", "", Outlines(&["ZIP-*"])),
        ],
    ),
    (
        "TO packages, through-hole",
        &[
            (
                "TO-92",
                "",
                Outlines(&["TO-92*", "SC-51", "SC-71", "SC-72"]),
            ),
            ("TO-126", "", Outlines(&["TO-126-*"])),
            ("TO-220", "", Outlines(&["TO-220-*", "MO-048-*"])),
            (
                "TO-220F",
                "full plastic",
                Outlines(&["TO-220F-*", "TO-281-*", "MO-168-*"]),
            ),
            ("TO-218 and TO-3P", "", Outlines(&["TO-218-*", "TO-3P*"])),
            ("TO-247", "", Outlines(&["TO-247-*", "TO-274-*"])),
            ("TO-264", "", Outlines(&["TO-264-*"])),
            (
                "TO-251 and TO-262",
                "IPAK I2PAK",
                Outlines(&["TO-251-*", "TO-262-*", "TO-273-*"]),
            ),
            (
                "Metal case, flange-mounted",
                "TO-254 TO-257",
                Outlines(&["TO-254-*", "TO-257-*", "TO-258-*", "TO-267-*"]),
            ),
            (
                "Small metal can",
                "TO-18 TO-46 TO-72",
                More(
                    &[
                        "TO-18-*", "TO-46-*", "TO-52-*", "TO-72-*", "TO-17-*", "TO-206-*",
                    ],
                    &[
                        (
                            "TO-18-3, glass window",
                            "jedec = \"TO-18-3\"\n\n[body]\nform = \"window\"\n",
                        ),
                        (
                            "TO-46-3, lens",
                            "jedec = \"TO-46-3\"\n\n[body]\nform = \"lens\"\n",
                        ),
                    ],
                ),
            ),
            (
                "Medium metal can",
                "TO-5 TO-39 TO-99",
                Outlines(&[
                    "TO-39-*", "TO-5-*", "TO-11-*", "TO-8-*", "TO-99-*", "TO-75-*", "TO-78-*",
                    "TO-100-*", "TO-205-*", "TO-80-*", "TO-101-*", "MO-006-*",
                ]),
            ),
            (
                "Flanged metal can",
                "TO-3",
                Outlines(&["TO-3", "TO-66", "TO-38-*"]),
            ),
        ],
    ),
    (
        "Pin headers and sockets",
        &[
            (
                "Header",
                "",
                More(
                    &[],
                    &[
                        ("1 x 6, 2.54 mm", "PinHeader_1x06_P2.54mm_Vertical"),
                        ("2 x 5, 2.54 mm", "PinHeader_2x05_P2.54mm_Vertical"),
                        ("2 x 5, 2.00 mm", "PinHeader_2x05_P2.00mm_Vertical"),
                        ("2 x 5, 1.27 mm", "PinHeader_2x05_P1.27mm_Vertical"),
                    ],
                ),
            ),
            (
                "Header, right angle",
                "",
                More(
                    &[],
                    &[
                        ("1 x 6, 2.54 mm", "PinHeader_1x06_P2.54mm_Horizontal"),
                        ("2 x 5, 2.54 mm", "PinHeader_2x05_P2.54mm_Horizontal"),
                    ],
                ),
            ),
            (
                "Header, SMT",
                "",
                More(
                    &[],
                    &[
                        (
                            "1 x 6, 2.54 mm",
                            "PinHeader_1x06_P2.54mm_Vertical_SMD_Pin1Left",
                        ),
                        ("2 x 5, 2.54 mm", "PinHeader_2x05_P2.54mm_Vertical_SMD"),
                        ("2 x 5, 1.27 mm", "PinHeader_2x05_P1.27mm_Vertical_SMD"),
                    ],
                ),
            ),
            (
                "Shrouded header",
                "box IDC",
                More(
                    &[],
                    &[
                        ("2 x 5, 2.54 mm", "IDC-Header_2x05_P2.54mm_Vertical"),
                        ("2 x 5, 2.00 mm", "BoxHeader_2x05_P2.00mm_Vertical"),
                        ("2 x 5, 1.27 mm", "BoxHeader_2x05_P1.27mm_Vertical"),
                    ],
                ),
            ),
            (
                "Shrouded header, right angle",
                "box IDC",
                One("IDC-Header_2x05_P2.54mm_Horizontal"),
            ),
            (
                "Shrouded header, SMT",
                "box IDC",
                One("BoxHeader_2x05_P1.27mm_Vertical_SMD"),
            ),
            (
                "Socket",
                "female",
                More(
                    &[],
                    &[
                        ("1 x 6, 2.54 mm", "PinSocket_1x06_P2.54mm_Vertical"),
                        ("2 x 5, 2.54 mm", "PinSocket_2x05_P2.54mm_Vertical"),
                        ("2 x 5, 2.00 mm", "PinSocket_2x05_P2.00mm_Vertical"),
                        ("2 x 5, 1.27 mm", "PinSocket_2x05_P1.27mm_Vertical"),
                    ],
                ),
            ),
            (
                "Socket, right angle",
                "female",
                More(
                    &[],
                    &[
                        ("1 x 6, 2.54 mm", "PinSocket_1x06_P2.54mm_Horizontal"),
                        ("2 x 5, 2.54 mm", "PinSocket_2x05_P2.54mm_Horizontal"),
                    ],
                ),
            ),
            (
                "Socket, SMT",
                "female",
                One("PinSocket_2x05_P2.54mm_Vertical_SMD"),
            ),
        ],
    ),
    (
        "Test points",
        &[(
            "Test point",
            "",
            More(
                &[],
                &[("Round", "TPCW60D250H500B"), ("Square", "TPRW60L250H500B")],
            ),
        )],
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
    /// The ids of the outlines that this one stands for: the same package under another name, and
    /// those that differ in how they are mounted.
    pub also: Vec<String>,
}

impl Package {
    fn new(title: impl Into<String>, what: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            what: what.into(),
            about: String::new(),
            also: Vec::new(),
        }
    }

    /// Whether it opens this, or stands for it.
    pub fn is(&self, what: &str) -> bool {
        self.what == what || self.also.iter().any(|id| id == what)
    }
}

/// The packages of each type, in the order of [`KINDS`].
pub(crate) fn packages() -> Vec<Vec<Vec<Package>>> {
    let mut listed: Vec<Listed> = (jedec::all().into_iter())
        .map(|outline| Listed {
            kind: closest(&outline),
            outline,
        })
        .collect();
    // Chip sizes by their code, from 008004 up, before the arrays of them, and grids by their
    // balls.
    listed.sort_by_cached_key(|l| {
        let id = is_chip(&l.outline).then(|| l.outline.id.clone());
        let balls = matches!(l.outline.family(), Family::Bga { .. });
        let balls = if balls { l.outline.pin_count() } else { 0 };
        (id.is_none(), id, balls)
    });
    let built_in = |g: usize, k: usize| {
        let own = listed.iter().filter(|l| l.kind == Some((g, k)));
        let own: Vec<&Outline> = own.map(|l| &l.outline).collect();
        let mut shown: Vec<(&Outline, Package)> = Vec::new();
        for o in own {
            let lies = matches!(o.family(), Family::Flange { lying: true, .. });
            let same = shown.iter_mut().find(|(first, _)| {
                if lies {
                    first.id == upright(&o.id)
                } else {
                    first.is_same_package(o)
                }
            });
            if let Some((_, package)) = same {
                if !lies {
                    package.title = format!("{}, {}", package.title, title(o));
                }
                package.about = format!("{} {}", package.about, o.description);
                package.also.push(o.id.clone());
            } else {
                let mut package = Package::new(title(o), &o.id);
                package.about.clone_from(&o.description);
                shown.push((o, package));
            }
        }
        shown.into_iter().map(|(_, package)| package)
    };
    let others = |more: &'static [(&'static str, &'static str)]| {
        more.iter().map(|(title, what)| Package::new(*title, *what))
    };
    let of_kind = |g: usize, k: usize, kind: Kind| -> Vec<Package> {
        match kind {
            One(what) => vec![Package::new("", what)],
            Outlines(_) => built_in(g, k).collect(),
            More(_, more) => built_in(g, k).chain(others(more)).collect(),
            Chips(letter, more) => (listed.iter())
                .filter(|l| is_chip(&l.outline))
                .map(|l| Package::new(title(&l.outline), format!("{letter}{}", l.outline.id)))
                .chain(others(more))
                .collect(),
        }
    };
    let groups = KINDS.iter().enumerate();
    groups
        .map(|(g, (_, kinds))| {
            let kinds = kinds.iter().enumerate();
            kinds.map(|(k, (.., kind))| of_kind(g, k, *kind)).collect()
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
        for (k, (.., kind)) in kinds.iter().enumerate() {
            let (Outlines(patterns) | More(patterns, _)) = kind else {
                continue;
            };
            for p in *patterns {
                let fits = match p.split_once('*') {
                    Some((start, end)) => o.id.starts_with(start) && o.id.ends_with(end),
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

/// The id of the outline that stands, of one that may lie.
pub(crate) fn upright(id: &str) -> &str {
    let lies = MOUNTS.iter().find_map(|(_, end)| {
        let ends = !end.is_empty();
        id.strip_suffix(end).filter(|_| ends)
    });
    lies.unwrap_or(id)
}

/// How a package with a flange is mounted, and how the id of its outline then ends.
pub(crate) const MOUNTS: [(Mount, &str); 3] = [
    (Mount::Upright, ""),
    (Mount::Lying, "-LYING"),
    (Mount::FaceDown, "-FACE-DOWN"),
];

/// How a package with a flange is mounted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mount {
    /// On its leads.
    Upright,
    /// On its flange, its leads bent.
    Lying,
    /// The same, on its face.
    FaceDown,
}

/// What the row of an outline says. Ids that are common names stay, with what a standard calls
/// them (`SOIC-8, MS-012-AA`); the others give way to the size (`0603 (1608 metric)`,
/// `5.9 x 6.2 mm, 3.3 mm high`).
fn title(o: &Outline) -> String {
    let (first, rest) = (o.description.split_once(", ")).unwrap_or((&o.description, ""));
    let named = ["Diode ", "Bridge ", "LED ", "Fuse "];
    let id = o.id.as_str();
    let after = |starts: &[&str]| starts.iter().find_map(|s| id.strip_prefix(s));
    if let Some(sizes) = first.strip_prefix("Chip ") {
        sizes.to_owned()
    } else if named.iter().any(|n| first.starts_with(n)) {
        first.to_owned()
    } else if after(&["MS-", "MO-"]).is_some() {
        format!("{first}, {id}")
    } else if let Some(own) = after(&["RESISTOR-", "OSC-DIP"]) {
        // `SIP-8` and `DIP-14`.
        if own.starts_with('-') {
            format!("DIP{own}")
        } else {
            own.to_owned()
        }
    } else if after(&["INDUCTOR-", "XTAL-", "OSC-"]).is_some() {
        rest.to_owned()
    } else if let Some(size) = after(&["CAPAE-", "CAP-RADIAL-", "CAP-FILM-"]) {
        let (size, leads) = match size.strip_suffix("-4") {
            Some(size) => (size, ", four leads"),
            None => (size, ""),
        };
        format!("{} mm{leads}", size.replace('x', " x "))
    } else if let Some(lens) = after(&["LED-SUPERFLUX-"]) {
        format!("{} mm lens", lens.trim_end_matches("MM"))
    } else if first.starts_with("Round lamp") {
        rest.to_owned()
    } else if first.ends_with(" lamp") {
        o.description.replacen(" lamp", "", 1)
    } else {
        after(&["LED-"]).unwrap_or(id).to_owned()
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

    /// FP-VIEW-5.1: each outline is in one row, by itself or behind the one it is a copy or a
    /// lying form of, and no two rows of a type read the same.
    #[test]
    fn every_outline_has_one_row() {
        let mut rows = BTreeMap::new();
        for ((group, kinds), types) in KINDS.iter().zip(packages()) {
            for ((kind, ..), packages) in kinds.iter().zip(types) {
                assert!(!packages.is_empty(), "{group}, {kind} is empty");
                let titles: BTreeSet<_> = packages.iter().map(|p| p.title.clone()).collect();
                assert_eq!(titles.len(), packages.len(), "{group}, {kind}: {titles:?}");
                for p in packages {
                    for id in std::iter::once(p.what).chain(p.also) {
                        *rows.entry(id).or_insert(0) += 1;
                    }
                }
            }
        }
        for o in jedec::all() {
            assert_eq!(rows.get(&o.id), Some(&1), "{}", o.id);
        }
    }

    /// FP-VIEW-5.1: what the rows say.
    #[test]
    fn rows_read_as_sizes_and_names() {
        let all: Vec<Package> = packages().into_iter().flatten().flatten().collect();
        for (id, title) in [
            ("0603", "0603 (1608 metric)"),
            ("MS-012-AA", "SOIC-8, MS-012-AA"),
            ("INDUCTOR-SHIELDED-6033", "5.9 x 6.2 mm, 3.3 mm high"),
            ("CAPAE-6.3x5.8", "6.3 x 5.8 mm"),
            ("CAP-FILM-41.5x20x39.5-4", "41.5 x 20 x 39.5 mm, four leads"),
            ("LED-3528-4", "3528-4"),
            ("LED-5MM-FLAT", "5 mm, flat on top"),
            ("LED-RECT-5X2", "Rectangular, 5 x 2 mm"),
            ("RESISTOR-SIP-8", "SIP-8"),
            ("OSC-DIP-14", "DIP-14"),
            ("TO-39-3", "TO-5-3, TO-11-3, TO-39-3"),
            ("TO-220-3-FACE-DOWN", "TO-220-3"),
        ] {
            let row = all.iter().find(|p| p.is(id)).expect("a row");
            assert_eq!(row.title, title, "{id}");
        }
    }
}
