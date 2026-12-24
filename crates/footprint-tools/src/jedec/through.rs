//! Outlines of through-hole packages.

use super::{Names, Outline, Rows, bsc, max, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::{Family, Form};

pub(super) fn all() -> Vec<Outline> {
    let mut out = dual_in_line();
    out.extend(in_line());
    out.extend(zig_zag());
    out.extend(small_in_line());
    out.extend(axial());
    out.extend(radial());
    out
}

/// A row in thousandths of an inch, to the hundredth of a millimetre.
fn mil(min: f64, nom: f64, max: f64) -> Dim {
    let mm = |v: f64| (v * 2.54).round() / 100.0;
    n(mm(min), mm(nom), mm(max))
}

/// The same without a nominal.
fn mils(min: f64, max: f64) -> Dim {
    Dim {
        nom: None,
        ..mil(min, min, max)
    }
}

/// The same as rows of a table.
fn mil_rows(all: &[(&'static str, f64, f64)]) -> Rows {
    all.iter().map(|&(s, a, b)| (s, mils(a, b))).collect()
}

/// Rows in millimetres that have two limits.
fn mm_rows(all: &[(&'static str, f64, f64)]) -> Rows {
    all.iter().map(|&(s, a, b)| (s, r(a, b))).collect()
}

/// A variation of a registration: its letters, its pins, its length and the leads at its ends.
type Variation = (&'static str, usize, Dim, Ends);

/// What the sizes of one registration of dual-in-line packages share.
struct Dual {
    prefix: &'static str,
    /// What they are called before the pin count, in their titles and by others.
    title: &'static str,
    kinds: &'static [&'static str],
    /// Between the rows, and between the leads of one.
    row: f64,
    pitch: f64,
    /// All rows but the length and those two.
    rows: Vec<(&'static str, Dim)>,
    /// Width of the leads at the ends of those sizes that have half ones there.
    half: Dim,
}

/// The leads at the ends of a size: like the others, or cut to the half that is inwards.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ends {
    Full,
    Half,
}

impl Dual {
    fn size(
        &self,
        id: &str,
        pins: usize,
        standard: &'static str,
        long: Dim,
        ends: Ends,
    ) -> Outline {
        let mut rows = self.rows.clone();
        rows.extend([("D", long), ("e", bsc(self.pitch)), ("eA", bsc(self.row))]);
        if ends == Ends::Half {
            rows.push(("b3", self.half));
        }
        let pitch = if self.pitch < 2.5 {
            format!("{} mm pitch, ", self.pitch)
        } else {
            String::new()
        };
        let family = Family::DualInLine {
            prefix: self.prefix.into(),
            pins,
        };
        let what = format!("{}-{pins}, {pitch}rows {} mm apart", self.title, self.row);
        outline(id, standard, what, family, rows).classes(self.kinds)
    }

    /// Variations that go by the letters of their registration.
    fn variations(&self, standard: &'static str, all: &[Variation]) -> Vec<Outline> {
        let of = standard.trim_start_matches("JEDEC ");
        (all.iter())
            .map(|&(v, pins, long, ends)| {
                self.size(&format!("{of}-{v}"), pins, standard, long, ends)
            })
            .collect()
    }
}

/// MS-001, MS-010, MS-011 and others of plastic, and MS-030 to MS-032 of ceramic.
fn dual_in_line() -> Vec<Outline> {
    let mut out = plastic();
    out.extend(shrink());
    out.extend(ceramic());
    out.extend(brazed());
    out.extend(oscillators());
    out
}

const DIP: &[&str] = &["DIP", "PDIP", "DIL", "SPDIP"];
const SDIP: &[&str] = &["SDIP"];
const SBDIP: &[&str] = &["SBDIP", "DIPC"];
const CDIP: &[&str] = &["CDIP", "CERDIP"];

fn plastic() -> Vec<Outline> {
    use Ends::{Full, Half};
    let dual = |row, rows, half| Dual {
        prefix: "DIP",
        title: "DIP",
        kinds: DIP,
        row,
        pitch: 2.54,
        rows,
        half,
    };
    let ms001 = dual(
        7.62,
        vec![
            ("A", max(5.33)),
            ("A1", r(0.38, 0.76)),
            ("A2", mil(115.0, 130.0, 195.0)),
            ("b", mil(14.0, 18.0, 22.0)),
            ("b1", mil(45.0, 60.0, 70.0)),
            ("c", mil(8.0, 10.0, 14.0)),
            ("E1", mil(240.0, 250.0, 280.0)),
            ("L", mil(115.0, 130.0, 150.0)),
        ],
        mil(30.0, 39.0, 45.0),
    );
    let mo001 = dual(
        7.62,
        vec![
            ("A", r(2.92, 5.46)),
            ("A1", r(0.38, 1.75)),
            ("b", r(0.38, 0.53)),
            ("b1", r(1.02, 1.78)),
            ("c", r(0.20, 0.30)),
            ("E1", r(5.71, 7.11)),
            ("L", r(2.54, 3.81)),
        ],
        ms001.half,
    );
    let mo095 = dual(
        7.62,
        vec![
            ("A", max(4.57)),
            ("A1", r(0.38, 0.76)),
            ("A2", n(3.05, 3.43, 3.81)),
            ("b", n(0.36, 0.46, 0.56)),
            ("b1", n(1.14, 1.27, 1.52)),
            ("c", n(0.20, 0.25, 0.38)),
            ("E1", n(6.99, 7.24, 7.49)),
            ("L", n(2.79, 3.30, 3.81)),
        ],
        n(0.76, 1.02, 1.14),
    );
    let ms010 = dual(
        10.16,
        vec![
            ("A", max(5.33)),
            ("A1", r(0.38, 0.76)),
            ("A2", mil(125.0, 140.0, 195.0)),
            ("b", mil(14.0, 18.0, 22.0)),
            ("b1", mil(45.0, 60.0, 65.0)),
            ("c", mils(9.0, 15.0)),
            ("E1", mil(330.0, 360.0, 390.0)),
            ("L", mil(115.0, 130.0, 160.0)),
        ],
        ms001.half,
    );
    let ms011 = dual(
        15.24,
        vec![
            ("A", max(6.35)),
            ("A1", r(0.38, 0.76)),
            ("A2", mils(125.0, 195.0)),
            ("b", mils(14.0, 22.0)),
            ("b1", mils(30.0, 70.0)),
            ("c", mils(8.0, 15.0)),
            ("E1", mils(485.0, 580.0)),
            ("L", mils(115.0, 200.0)),
        ],
        ms001.half,
    );
    let mo015 = dual(
        15.24,
        vec![
            ("A", mils(170.0, 200.0)),
            ("A1", mils(15.0, 50.0)),
            ("b", mils(16.0, 22.0)),
            ("b1", mils(45.0, 67.0)),
            ("c", mils(9.0, 15.0)),
            ("E1", mils(530.0, 560.0)),
            ("L", mils(120.0, 150.0)),
        ],
        ms001.half,
    );
    let mo016 = dual(
        22.86,
        vec![
            ("A", max(5.59)),
            ("A1", r(0.38, 0.76)),
            ("A2", n(3.81, 4.32, 4.83)),
            ("b", n(0.36, 0.46, 0.56)),
            ("b1", n(1.27, 1.52, 1.78)),
            ("c", n(0.20, 0.25, 0.38)),
            ("E1", n(20.07, 20.32, 21.34)),
            ("L", n(2.79, 3.30, 3.81)),
        ],
        ms001.half,
    );
    let common = "Common use (typical)";
    let mut out = vec![
        ms001
            .size("DIP-4", 4, common, r(4.70, 5.16), Full)
            .typical(&["*"]),
        mo001
            .size("DIP-6", 6, "JEDEC MO-001-AM", r(8.13, 9.39), Full)
            .names(&["MO-001-AM"]),
        ms001
            .size(
                "DIP-8",
                8,
                "JEDEC MS-001-BA",
                mil(355.0, 365.0, 400.0),
                Half,
            )
            .names(&["MS-001-BA"]),
        ms001
            .size(
                "DIP-14",
                14,
                "JEDEC MS-001-AA",
                mil(735.0, 750.0, 775.0),
                Full,
            )
            .names(&["MS-001-AA"]),
        ms001
            .size(
                "DIP-16",
                16,
                "JEDEC MS-001-BB",
                mil(735.0, 755.0, 775.0),
                Half,
            )
            .names(&["MS-001-BB"]),
        ms001
            .size(
                "DIP-18",
                18,
                "JEDEC MS-001-AC",
                mil(880.0, 900.0, 920.0),
                Full,
            )
            .names(&["MS-001-AC"]),
        ms001
            .size(
                "DIP-20",
                20,
                "JEDEC MS-001-AD",
                mil(980.0, 1030.0, 1060.0),
                Full,
            )
            .names(&["MS-001-AD"]),
        ms001
            .size(
                "DIP-22",
                22,
                "JEDEC MS-001-AE",
                mil(1145.0, 1155.0, 1165.0),
                Full,
            )
            .names(&["MS-001-AE"]),
        ms001
            .size(
                "DIP-24",
                24,
                "JEDEC MS-001-AF",
                mil(1230.0, 1250.0, 1280.0),
                Full,
            )
            .names(&["MS-001-AF"]),
        mo095
            .size(
                "DIP-28",
                28,
                "JEDEC MO-095-AH",
                n(34.16, 34.67, 35.18),
                Half,
            )
            .names(&["MO-095-AH"]),
        ms010
            .size(
                "DIP-22-10.16",
                22,
                "JEDEC MS-010-AA",
                mil(1065.0, 1085.0, 1120.0),
                Full,
            )
            .names(&["MS-010-AA"]),
        ms010
            .size(
                "DIP-24-10.16",
                24,
                "JEDEC MS-010-AB",
                mil(1165.0, 1185.0, 1220.0),
                Full,
            )
            .names(&["MS-010-AB"]),
        ms011
            .size(
                "DIP-24-15.24",
                24,
                "JEDEC MS-011-AA",
                mils(1150.0, 1290.0),
                Full,
            )
            .names(&["MS-011-AA"]),
        ms011
            .size(
                "DIP-28-15.24",
                28,
                "JEDEC MS-011-AB",
                mils(1380.0, 1565.0),
                Full,
            )
            .names(&["MS-011-AB"]),
        mo015
            .size("DIP-32", 32, "JEDEC MO-015-AP", mils(1600.0, 1670.0), Full)
            .names(&["MO-015-AP"]),
        ms011
            .size("DIP-40", 40, "JEDEC MS-011-AC", mils(1980.0, 2095.0), Full)
            .names(&["MS-011-AC"]),
        ms011
            .size("DIP-48", 48, "JEDEC MS-011-AD", mils(2385.0, 2480.0), Full)
            .names(&["MS-011-AD"]),
        mo016
            .size(
                "DIP-64",
                64,
                "JEDEC MO-016-AD",
                n(81.28, 81.53, 81.79),
                Full,
            )
            .names(&["MO-016-AD"]),
    ];
    // The other variations of the same, by their letters.
    out.extend(ms001.variations(
        "JEDEC MS-001",
        &[
            ("AB", 16, mil(780.0, 790.0, 800.0), Full),
            ("AG", 28, mil(1385.0, 1405.0, 1425.0), Full),
            ("BC", 18, mil(845.0, 870.0, 880.0), Half),
            ("BD", 22, mil(1020.0, 1030.0, 1060.0), Half),
            ("BE", 24, mil(1160.0, 1185.0, 1195.0), Half),
            ("BF", 28, mil(1345.0, 1365.0, 1400.0), Half),
        ],
    ));
    out.extend(ms010.variations(
        "JEDEC MS-010",
        &[
            ("AC", 28, mil(1365.0, 1385.0, 1420.0), Full),
            ("AD", 32, mil(1565.0, 1585.0, 1620.0), Full),
        ],
    ));
    out.extend(mo095.variations(
        "JEDEC MO-095",
        &[
            ("AA", 8, mil(355.0, 365.0, 375.0), Half),
            ("AB", 14, mil(645.0, 665.0, 685.0), Half),
            ("AC", 16, mil(745.0, 765.0, 785.0), Half),
            ("AD", 18, mil(845.0, 865.0, 885.0), Half),
            ("AE", 20, mil(945.0, 965.0, 985.0), Half),
            ("AF", 22, mil(1045.0, 1065.0, 1085.0), Half),
            ("AG", 24, mil(1145.0, 1165.0, 1185.0), Half),
            ("AJ", 32, mil(1545.0, 1565.0, 1585.0), Half),
        ],
    ));
    out.extend(mo016.variations(
        "JEDEC MO-016",
        &[
            ("AA", 36, n(45.21, 45.47, 45.72), Full),
            ("AB", 50, n(64.39, 64.64, 64.90), Full),
            ("AC", 52, n(66.93, 67.18, 67.44), Full),
        ],
    ));
    // Registrations with one or two sizes, and rows of their own.
    let half = ms001.half;
    for (standard, row, rows, sizes) in single_sizes() {
        out.extend(dual(row, rows, half).variations(standard, &sizes));
    }
    out
}

/// Registrations of plastic ones with sizes that share no rows with others: the registration, the
/// distance between the rows, the common rows and the sizes.
fn single_sizes() -> [(&'static str, f64, Rows, Vec<Variation>); 6] {
    use Ends::{Full, Half};
    let flat = |b1: [f64; 2], c: [f64; 2], l: f64, e1: [f64; 2]| {
        mil_rows(&[
            ("A", 90.0, 140.0),
            ("b", 15.0, 23.0),
            ("b1", b1[0], b1[1]),
            ("c", c[0], c[1]),
            ("E1", e1[0], e1[1]),
            ("L", 100.0, l),
        ])
    };
    let mut low = flat([35.0, 55.0], [8.0, 12.0], 150.0, [240.0, 285.0]);
    low.push(("A1", mils(20.0, 70.0)));
    let mut wide = flat([44.0, 55.0], [8.0, 12.0], 150.0, [440.0, 480.0]);
    wide.push(("A1", mils(20.0, 65.0)));
    [
        (
            "JEDEC MO-001",
            7.62,
            low,
            vec![
                ("AJ", 14, mils(685.0, 760.0), Full),
                ("AK", 16, mils(800.0, 840.0), Full),
            ],
        ),
        (
            "JEDEC MO-001",
            7.62,
            mil_rows(&[
                ("A", 160.0, 200.0),
                ("A1", 20.0, 45.0),
                ("b", 15.0, 20.0),
                ("b1", 44.0, 70.0),
                ("c", 8.0, 12.0),
                ("E1", 240.0, 260.0),
                ("L", 120.0, 150.0),
            ]),
            vec![("AL", 16, mils(815.0, 890.0), Full)],
        ),
        (
            "JEDEC MO-122",
            7.62,
            vec![
                ("A", max(4.32)),
                ("A1", r(0.38, 0.76)),
                ("A2", mil(85.0, 88.0, 115.0)),
                ("b", mil(14.0, 18.0, 22.0)),
                ("b1", mil(45.0, 60.0, 70.0)),
                ("c", mils(8.0, 15.0)),
                ("E1", mil(240.0, 250.0, 280.0)),
                ("L", mil(115.0, 125.0, 160.0)),
            ],
            vec![
                ("AA", 14, mil(725.0, 750.0, 795.0), Full),
                ("AB", 16, mil(745.0, 750.0, 840.0), Half),
                ("AC", 20, mil(925.0, 950.0, 1050.0), Half),
            ],
        ),
        (
            "JEDEC MO-024",
            12.70,
            mil_rows(&[
                ("A", 145.0, 175.0),
                ("A1", 30.0, 50.0),
                ("b", 15.0, 20.0),
                ("b1", 40.0, 50.0),
                ("c", 8.0, 15.0),
                ("E1", 390.0, 410.0),
                ("L", 100.0, 140.0),
            ]),
            vec![("AA", 24, mils(1240.0, 1260.0), Full)],
        ),
        (
            "JEDEC MO-024",
            12.70,
            wide,
            vec![("AB", 24, mils(1230.0, 1270.0), Full)],
        ),
        (
            "JEDEC MO-015",
            15.24,
            mil_rows(&[
                ("A", 90.0, 150.0),
                ("A1", 20.0, 65.0),
                ("b", 15.0, 20.0),
                ("b1", 45.0, 55.0),
                ("c", 8.0, 12.0),
                ("E1", 480.0, 520.0),
                ("L", 100.0, 180.0),
            ]),
            vec![("AN", 24, mils(1150.0, 1220.0), Full)],
        ),
    ]
}

/// Plastic ones with their leads 1.778 mm apart: MS-019 to MS-021 and MO-026.
fn shrink() -> Vec<Outline> {
    use Ends::{Full, Half};
    let dual = |row, rows, half| Dual {
        prefix: "DIP",
        title: "Shrink DIP",
        kinds: SDIP,
        row,
        pitch: 1.778,
        rows,
        half,
    };
    // Height, width and length of the leads, which are as wide in the first sizes.
    let rows = |a2: [f64; 3], e1: [f64; 3], l: [f64; 3], fine: bool| {
        let [a2, e1, l] = [a2, e1, l].map(|[a, b, c]| mil(a, b, c));
        vec![
            ("A", max(5.08)),
            ("A1", r(0.51, 0.89)),
            ("A2", a2),
            (
                "b",
                if fine {
                    mil(14.0, 18.0, 22.0)
                } else {
                    mil(15.0, 18.0, 22.0)
                },
            ),
            (
                "b1",
                if fine {
                    mil(30.0, 40.0, 45.0)
                } else {
                    mil(35.0, 40.0, 45.0)
                },
            ),
            ("c", mil(9.0, 10.0, 15.0)),
            ("E1", e1),
            ("L", l),
        ]
    };
    let (half, narrow) = (mil(25.0, 29.0, 33.0), mil(22.0, 29.0, 33.0));
    let ms019 = [
        [120.0, 130.0, 180.0],
        [240.0, 252.0, 270.0],
        [100.0, 130.0, 150.0],
    ];
    let ms020 = [
        [120.0, 150.0, 180.0],
        [500.0, 540.0, 570.0],
        [100.0, 130.0, 140.0],
    ];
    let rows19 = |fine| rows(ms019[0], ms019[1], ms019[2], fine);
    let rows20 = |fine| rows(ms020[0], ms020[1], ms020[2], fine);
    let mut out = dual(7.62, rows19(false), half).variations(
        "JEDEC MS-019",
        &[
            ("AA", 14, mil(600.0, 610.0, 620.0), Full),
            ("AB", 16, mil(600.0, 610.0, 620.0), Half),
            ("AC", 18, mil(740.0, 750.0, 760.0), Full),
            ("AD", 20, mil(740.0, 750.0, 760.0), Half),
            ("AE", 22, mil(880.0, 890.0, 900.0), Full),
            ("AF", 24, mil(880.0, 890.0, 900.0), Half),
        ],
    );
    out.extend(dual(7.62, rows19(true), narrow).variations(
        "JEDEC MS-019",
        &[("BA", 24, mil(890.0, 900.0, 910.0), Half)],
    ));
    let mo026 = vec![
        ("A", mil(140.0, 148.0, 200.0)),
        ("A1", r(0.51, 0.89)),
        ("A2", mil(120.0, 140.0, 180.0)),
        ("b", mil(14.0, 18.0, 23.0)),
        ("b1", mil(30.0, 40.0, 55.0)),
        ("c", mil(8.0, 10.0, 14.0)),
        ("E1", mil(300.0, 350.0, 370.0)),
        ("L", mil(100.0, 120.0, 150.0)),
    ];
    out.extend(dual(10.16, mo026, half).variations(
        "JEDEC MO-026",
        &[
            ("BE", 24, mil(840.0, 860.0, 910.0), Full),
            ("BA", 28, mil(970.0, 1000.0, 1120.0), Full),
            ("BB", 30, mil(1050.0, 1070.0, 1120.0), Full),
            ("BC", 32, mil(1120.0, 1140.0, 1190.0), Full),
            ("BD", 36, mil(1260.0, 1280.0, 1330.0), Full),
            ("CA", 32, mil(1080.0, 1100.0, 1120.0), Half),
        ],
    ));
    out.extend(dual(15.24, rows20(false), half).variations(
        "JEDEC MS-020",
        &[
            ("AA", 40, mil(1440.0, 1450.0, 1460.0), Full),
            ("AB", 42, mil(1440.0, 1450.0, 1460.0), Half),
            ("AC", 48, mil(1800.0, 1810.0, 1820.0), Full),
            ("AD", 52, mil(1800.0, 1810.0, 1820.0), Half),
        ],
    ));
    out.extend(dual(15.24, rows20(true), narrow).variations(
        "JEDEC MS-020",
        &[("BA", 42, mil(1490.0, 1500.0, 1510.0), Half)],
    ));
    let mut ms021 = rows(
        ms020[0],
        [650.0, 670.0, 690.0],
        [100.0, 130.0, 150.0],
        false,
    );
    ms021.retain(|row| row.0 != "b");
    ms021.push(("b", mil(14.0, 18.0, 22.0)));
    out.extend(dual(19.05, ms021, half).variations(
        "JEDEC MS-021",
        &[("AA", 64, mil(2260.0, 2270.0, 2280.0), Full)],
    ));
    out
}

/// Ceramic ones with their leads brazed to their sides, or held at them: MS-015 and MO-037 to
/// MO-039.
fn brazed() -> Vec<Outline> {
    let dual = |title, row, rows| Dual {
        prefix: "DIPC",
        title,
        kinds: SBDIP,
        row,
        pitch: 2.54,
        rows,
        half: mils(45.0, 65.0),
    };
    let full = |all: &[(&'static str, usize, f64, f64)]| -> Vec<Variation> {
        (all.iter())
            .map(|&(v, pins, a, b)| (v, pins, mils(a, b), Ends::Full))
            .collect()
    };
    let mut out = Vec::new();
    for (row, width, sizes) in [
        (
            7.62,
            [280.0, 310.0],
            full(&[
                ("AA", 8, 500.0, 540.0),
                ("AB", 14, 730.0, 770.0),
                ("AC", 16, 780.0, 820.0),
                ("AD", 18, 880.0, 920.0),
                ("AE", 20, 980.0, 1020.0),
                ("AF", 22, 1080.0, 1120.0),
                ("AG", 24, 1180.0, 1220.0),
                ("AH", 28, 1380.0, 1420.0),
            ]),
        ),
        (
            10.16,
            [380.0, 410.0],
            full(&[
                ("BA", 20, 980.0, 1020.0),
                ("BB", 22, 1060.0, 1100.0),
                ("BC", 24, 1180.0, 1220.0),
                ("BD", 28, 1380.0, 1420.0),
            ]),
        ),
        (
            15.24,
            [580.0, 610.0],
            full(&[
                ("CA", 24, 1180.0, 1220.0),
                ("CB", 28, 1380.0, 1420.0),
                ("CC", 32, 1580.0, 1620.0),
                ("CD", 36, 1780.0, 1820.0),
                ("CE", 40, 1980.0, 2020.0),
                ("CF", 48, 2375.0, 2430.0),
                ("CG", 52, 2575.0, 2630.0),
            ]),
        ),
        (
            22.86,
            [880.0, 910.0],
            full(&[("DA", 50, 2475.0, 2530.0), ("DB", 64, 3175.0, 3230.0)]),
        ),
    ] {
        let rows = mil_rows(&[
            ("A", 85.0, 200.0),
            ("A1", 25.0, 70.0),
            ("b", 15.0, 22.0),
            ("b1", 45.0, 65.0),
            ("c", 9.0, 15.0),
            ("E1", width[0], width[1]),
            ("L", 125.0, 200.0),
        ]);
        out.extend(dual("Side-brazed DIP", row, rows).variations("JEDEC MS-015", &sizes));
    }
    // Height and standoff, lead, width and length.
    for (standard, v, pins, row, a, a1, b, e1, d) in [
        (
            "JEDEC MO-037",
            "AA",
            22,
            10.16,
            [2.29, 4.44],
            [0.64, 1.39],
            0.584,
            [9.66, 10.41],
            [26.42, 28.44],
        ),
        (
            "JEDEC MO-038",
            "AA",
            24,
            15.24,
            [2.20, 4.80],
            [0.51, 1.77],
            0.584,
            [14.61, 15.49],
            [29.88, 30.98],
        ),
        (
            "JEDEC MO-038",
            "AB",
            28,
            15.24,
            [2.20, 4.80],
            [0.51, 1.77],
            0.584,
            [14.74, 15.49],
            [35.06, 36.22],
        ),
        (
            "JEDEC MO-038",
            "AC",
            40,
            15.24,
            [2.20, 4.80],
            [0.51, 1.77],
            0.584,
            [14.74, 15.49],
            [50.30, 51.56],
        ),
        (
            "JEDEC MO-039",
            "AA",
            50,
            22.86,
            [2.80, 4.82],
            [0.77, 1.77],
            0.533,
            [22.46, 23.21],
            [62.87, 64.38],
        ),
    ] {
        let rows = mm_rows(&[
            ("A", a[0], a[1]),
            ("A1", a1[0], a1[1]),
            ("b", 0.381, b),
            ("b1", 0.97, 1.52),
            ("c", 0.204, 0.304),
            ("E1", e1[0], e1[1]),
            ("L", 3.18, 4.44),
        ]);
        let size = [(v, pins, r(d[0], d[1]), Ends::Full)];
        out.extend(dual("Side-leaded DIP", row, rows).variations(standard, &size));
    }
    out
}

/// The rows that the ceramic ones have besides the height, the width and the length.
fn sealed(high: f64, width: Dim) -> Vec<(&'static str, Dim)> {
    vec![
        ("A", max(high)),
        ("A1", r(0.38, 0.76)),
        ("A2", mils(140.0, 175.0)),
        ("b", mils(15.0, 23.0)),
        ("b1", mils(45.0, 65.0)),
        ("c", mils(8.0, 14.0)),
        ("E1", width),
        ("L", mils(125.0, 200.0)),
    ]
}

fn ceramic() -> Vec<Outline> {
    use Ends::{Full, Half};
    let dual = |row, rows| Dual {
        prefix: "CDIP",
        title: "Ceramic DIP",
        kinds: CDIP,
        row,
        pitch: 2.54,
        rows,
        half: mils(23.0, 45.0),
    };
    let ms030 = dual(7.62, sealed(5.08, mil(280.0, 288.0, 296.0)));
    let ms032 = dual(15.24, sealed(5.72, mil(512.0, 520.0, 528.0)));
    let mut out = vec![
        ms030
            .size(
                "CDIP-8",
                8,
                "JEDEC MO-036-AA",
                mil(372.0, 380.0, 388.0),
                Half,
            )
            .names(&["MO-036-AA"]),
        ms030
            .size(
                "CDIP-14",
                14,
                "JEDEC MS-030-AB",
                mil(752.0, 760.0, 780.0),
                Full,
            )
            .names(&["MS-030-AB"]),
        ms030
            .size(
                "CDIP-16",
                16,
                "JEDEC MS-030-AC",
                mil(752.0, 760.0, 780.0),
                Half,
            )
            .names(&["MS-030-AC"]),
        ms030
            .size(
                "CDIP-18",
                18,
                "JEDEC MS-030-AD",
                mil(882.0, 890.0, 910.0),
                Full,
            )
            .names(&["MS-030-AD"]),
        ms030
            .size(
                "CDIP-20",
                20,
                "JEDEC MS-030-AE",
                mil(942.0, 950.0, 970.0),
                Half,
            )
            .names(&["MS-030-AE"]),
        ms032
            .size(
                "CDIP-24",
                24,
                "JEDEC MS-032-AA",
                mil(1242.0, 1250.0, 1270.0),
                Full,
            )
            .names(&["MS-032-AA"]),
        ms032
            .size(
                "CDIP-28",
                28,
                "JEDEC MS-032-AB",
                mil(1442.0, 1450.0, 1470.0),
                Full,
            )
            .names(&["MS-032-AB"]),
        ms032
            .size(
                "CDIP-40",
                40,
                "JEDEC MS-032-AD",
                mil(2042.0, 2050.0, 2070.0),
                Full,
            )
            .names(&["MS-032-AD"]),
    ];
    let mut wide = sealed(5.72, mil(569.0, 577.0, 595.0));
    wide.retain(|row| row.0 != "A2");
    wide.push(("A2", mils(140.0, 180.0)));
    let more: [(&'static str, f64, Rows, &[Variation]); 5] = [
        (
            "JEDEC MS-030",
            7.62,
            sealed(5.08, mil(240.0, 248.0, 256.0)),
            &[("AA", 8, mil(372.0, 380.0, 388.0), Half)],
        ),
        (
            "JEDEC MS-030",
            7.62,
            ms030.rows,
            &[
                ("AF", 24, mil(1242.0, 1250.0, 1270.0), Full),
                ("AG", 28, mil(1442.0, 1450.0, 1470.0), Full),
            ],
        ),
        (
            "JEDEC MS-031",
            10.16,
            sealed(5.72, mil(372.0, 380.0, 388.0)),
            &[("AA", 22, mil(1062.0, 1070.0, 1090.0), Half)],
        ),
        (
            "JEDEC MS-032",
            15.24,
            sealed(5.72, mil(569.0, 577.0, 585.0)),
            &[("AC", 32, mil(1642.0, 1650.0, 1670.0), Full)],
        ),
        (
            "JEDEC MO-103",
            15.24,
            wide,
            &[
                ("AA", 24, mil(1242.0, 1250.0, 1280.0), Full),
                ("AB", 28, mil(1442.0, 1450.0, 1480.0), Full),
                ("AC", 40, mil(2042.0, 2050.0, 2080.0), Full),
                ("AD", 32, mil(1642.0, 1650.0, 1680.0), Full),
            ],
        ),
    ];
    for (standard, row, rows, sizes) in more {
        out.extend(dual(row, rows).variations(standard, sizes));
    }
    out
}

/// Oscillators in a metal can on the pins of a DIP.
fn oscillators() -> Vec<Outline> {
    let mut out = Vec::new();
    for (pins, row, long) in [(14, 7.62, 20.32), (8, 7.62, 12.70)] {
        out.push(
            outline(
                format!("OSC-DIP-{pins}"),
                "Common use (typical)",
                format!("Oscillator can with the pins of a DIP-{pins}"),
                Family::DualInLine {
                    prefix: "OSC".into(),
                    pins,
                },
                vec![
                    ("A", max(5.50)),
                    ("b", tol(0.46, 0.05)),
                    ("D", tol(long, 0.20)),
                    ("E1", tol(12.70, 0.20)),
                    ("e", bsc(2.54)),
                    ("eA", bsc(row)),
                    ("L", tol(6.0, 0.50)),
                ],
            )
            .names(if pins == 14 {
                &["OSCILLATOR_DIP-14"]
            } else {
                &["OSCILLATOR_DIP-8"]
            })
            .typical(&["*"]),
        );
        // Only the corner pins are there.
        if let Some(o) = out.last_mut() {
            o.numbers = if pins == 14 {
                vec!["1", "", "", "", "", "", "7", "8", "", "", "", "", "", "14"]
            } else {
                vec!["1", "", "", "4", "5", "", "", "8"]
            };
        }
    }
    out
}

/// Resistor networks.
fn in_line() -> Vec<Outline> {
    let mut out = Vec::new();
    for pins in 4..=14 {
        // Molded ones, and ones dipped in resin.
        for (id, prefix, what, high, stands, deep) in [
            ("SIP", "SIP", "resistor network", 5.08, r(0.40, 0.90), 2.30),
            (
                "RESISTOR-SIP",
                "RESSIP",
                "dipped resistor network",
                5.08,
                tol(0.60, 0.20),
                2.20,
            ),
        ] {
            let long = pins as f64 * 2.54;
            let dipped = prefix == "RESSIP";
            let long = if dipped { long - 0.10 } else { long };
            let mut rows = vec![
                ("A", max(high)),
                ("A1", stands),
                ("b", tol(0.50, 0.05)),
                ("c", tol(0.25, 0.05)),
                ("D", tol(long, 0.25)),
                ("E1", tol(deep, 0.20)),
                ("e", bsc(2.54)),
                ("L", tol(3.40, 0.30)),
            ];
            if dipped {
                rows.push(("b1", tol(1.10, 0.10)));
            }
            let classes: &[&str] = if dipped {
                &["RESISTOR-SIP", "R_ARRAY_SIP"]
            } else {
                &["SIP", "SIL"]
            };
            out.push(
                outline(
                    format!("{id}-{pins}"),
                    "Common use (typical)",
                    format!("SIP-{pins} {what}, 2.54 mm pitch"),
                    Family::SingleInLine {
                        prefix: prefix.into(),
                        pins,
                    },
                    rows,
                )
                .classes(classes)
                .typical(&["*"]),
            );
        }
    }
    out
}

/// Zig-zag packages, whose leads go to the front and the back in turn: MO-054 and MO-072.
fn zig_zag() -> Vec<Outline> {
    // The positions of a package of 20 without the tenth.
    let gap: &[&str] = &[
        "1", "2", "3", "4", "5", "6", "7", "8", "9", "", "11", "12", "13", "14", "15", "16", "17",
        "18", "19", "20",
    ];
    let usual = vec![
        ("A", n(8.89, 9.53, 10.16)),
        ("A1", n(0.76, 1.34, 1.91)),
        ("b", n(0.40, 0.50, 0.60)),
        ("c", n(0.20, 0.28, 0.36)),
        ("E1", n(2.54, 2.80, 3.05)),
        ("L", n(2.54, 3.18, 3.81)),
    ];
    let mut high = usual.clone();
    high[0].1 = n(11.45, 12.08, 12.70);
    let first = mm_rows(&[
        ("A", 7.045, 9.652),
        ("A1", 1.524, 3.048),
        ("b", 0.356, 0.700),
        ("c", 0.178, 0.305),
        ("E1", 2.286, 3.302),
        ("L", 2.54, 3.81),
    ]);
    let old = "JEDEC MO-054-AA";
    [
        (
            16,
            old,
            &["MO-054-AA", "MO-054"] as Names,
            r(19.558, 20.726),
            first,
        ),
        (
            19,
            "JEDEC MO-072-AA",
            &["MO-072-AA"],
            n(24.89, 25.78, 26.67),
            usual.clone(),
        ),
        (
            20,
            "JEDEC MO-072-AB",
            &["MO-072-AB"],
            n(24.89, 25.78, 26.67),
            usual.clone(),
        ),
        (
            24,
            "JEDEC MO-072-AC",
            &["MO-072-AC"],
            n(29.97, 30.86, 31.75),
            usual.clone(),
        ),
        (
            28,
            "JEDEC MO-072-AD",
            &["MO-072-AD"],
            n(35.05, 35.94, 36.83),
            usual,
        ),
        (
            40,
            "JEDEC MO-072-AE",
            &["MO-072-AE"],
            n(50.29, 51.18, 52.07),
            high,
        ),
    ]
    .into_iter()
    .map(|(pins, standard, names, long, mut rows)| {
        rows.extend([("D", long), ("e", bsc(1.27)), ("e1", bsc(2.54))]);
        let family = Family::SingleInLine {
            prefix: "ZIP".into(),
            pins: if pins == 19 { 20 } else { pins },
        };
        let what = format!("ZIP-{pins}, 1.27 mm pitch, two rows 2.54 mm apart");
        let mut o = outline(format!("ZIP-{pins}"), standard, what, family, rows).names(names);
        if pins == 19 {
            o.numbers = gap.to_vec();
        }
        o
    })
    .collect()
}

/// Small transistors in a box with their leads in line, in the sizes of JEITA.
fn small_in_line() -> Vec<Outline> {
    // Width, depth, height, lead width and thickness, front to the middle of the leads, pitch.
    [
        (
            "SC-71",
            "JEITA SC-71",
            [r(6.60, 7.10), r(2.20, 2.70), r(6.20, 6.70)],
            [r(0.40, 0.65), r(0.35, 0.60)],
            r(1.04, 1.44),
            2.54,
        ),
        (
            "SC-72",
            "JEITA SC-72",
            [r(3.80, 4.30), r(1.80, 2.60), r(4.80, 5.30)],
            [r(0.30, 0.50), r(0.30, 0.50)],
            r(0.55, 1.10),
            1.27,
        ),
    ]
    .into_iter()
    .map(|(id, standard, [wide, deep, high], [b, c], front, pitch)| {
        outline(
            id,
            standard,
            format!("{id} small transistor, {pitch} mm pitch"),
            Family::SingleInLine {
                prefix: "SIP".into(),
                pins: 3,
            },
            vec![
                // On leads that show for 2 mm.
                ("A", high),
                ("A1", tol(2.00, 0.20)),
                ("b", b),
                ("c", c),
                ("D", wide),
                ("E1", deep),
                ("Q", front),
                ("e", bsc(pitch)),
                ("L", tol(3.30, 0.30)),
            ],
        )
        .typical(&["A1", "L"])
    })
    .collect()
}

fn axial() -> Vec<Outline> {
    let mut out = Vec::new();
    for (id, standard, names, l, d, b) in [
        (
            "DO-34",
            "JEDEC DO-204-AG",
            &["DO-204AG", "SOD-68", "DO-34_SOD68"] as Names,
            r(2.16, 3.04),
            r(1.27, 1.90),
            r(0.46, 0.56),
        ),
        (
            "DO-35",
            "JEDEC DO-204-AH",
            &["DO-204AH", "SOD-27", "DO-35_SOD27", "SC-40", "SC-48"],
            n(3.05, 3.90, 4.25),
            r(1.53, 2.00),
            r(0.46, 0.56),
        ),
        (
            "DO-41",
            "JEDEC DO-204-AL",
            &["DO-204AL", "SOD-66", "DO-41_SOD81"],
            r(4.06, 5.21),
            r(2.04, 2.72),
            r(0.71, 0.86),
        ),
        (
            "DO-15",
            "JEDEC DO-204-AC",
            &["DO-204AC", "DO-204-AC", "SC-39"],
            r(5.80, 7.62),
            r(2.65, 3.55),
            r(0.69, 0.89),
        ),
        (
            "DO-201AD",
            "JEDEC DO-201-AD",
            // DO-27 is what the parts are called; the AA of DO-201 that it was has thinner leads.
            &["DO-201", "DO-201-AD", "DO-27"],
            r(7.20, 9.53),
            r(4.80, 5.30),
            r(1.22, 1.32),
        ),
        (
            "A-405",
            "Common use",
            &["DO-41_A-405"],
            r(4.10, 5.20),
            r(2.00, 2.70),
            r(0.53, 0.64),
        ),
        (
            "DO-201AE",
            "JEDEC DO-201-AE",
            &["DO-201-AE"],
            r(7.50, 9.00),
            r(4.78, 5.33),
            r(0.94, 1.07),
        ),
        (
            "P600",
            "Common use",
            &["R-6", "P600_R-6"],
            r(8.60, 9.10),
            r(8.60, 9.10),
            r(1.20, 1.30),
        ),
        (
            "DO-7",
            "JEDEC DO-204-AA",
            &["DO-204AA", "DO-204-AA", "SC-1A"],
            r(5.85, 7.62),
            r(2.16, 2.71),
            r(0.46, 0.55),
        ),
        (
            "DO-14",
            "JEDEC DO-204-AB",
            &["DO-204AB", "DO-204-AB"],
            r(5.85, 7.62),
            r(2.75, 3.55),
            r(0.46, 0.55),
        ),
        (
            "DO-16",
            "JEDEC DO-204-AD",
            &["DO-204AD", "DO-204-AD"],
            r(1.27, 2.54),
            max(1.27),
            r(0.23, 0.33),
        ),
        (
            "DO-26",
            "JEDEC DO-204-AE",
            &["DO-204AE", "DO-204-AE", "SC-3"],
            r(8.75, 10.41),
            r(5.59, 6.60),
            r(0.69, 0.99),
        ),
        (
            "DO-29",
            "JEDEC DO-204-AF",
            &["DO-204AF", "DO-204-AF"],
            r(8.00, 9.14),
            r(3.05, 3.81),
            r(0.74, 0.83),
        ),
        (
            "DO-204AK",
            "JEDEC DO-204-AK",
            &["DO-204-AK"],
            r(3.81, 4.45),
            r(1.66, 1.90),
            r(0.36, 0.40),
        ),
        (
            "DO-204AM",
            "JEDEC DO-204-AM",
            &["DO-204-AM"],
            r(3.18, 5.20),
            r(1.27, 2.79),
            r(0.64, 0.91),
        ),
        (
            "DO-204AN",
            "JEDEC DO-204-AN",
            &["DO-204-AN"],
            r(5.08, 5.84),
            r(2.54, 3.05),
            r(0.71, 0.86),
        ),
        (
            "DO-204AP",
            "JEDEC DO-204-AP",
            &["DO-204-AP"],
            r(3.18, 4.57),
            r(2.54, 3.81),
            r(0.74, 0.89),
        ),
        (
            "DO-204AR",
            "JEDEC DO-204-AR",
            &["DO-204-AR"],
            r(9.27, 9.52),
            r(6.10, 6.35),
            r(1.22, 1.32),
        ),
        (
            "DO-201AA",
            "JEDEC DO-201-AA",
            &["DO-201-AA"],
            r(7.24, 9.52),
            r(4.83, 5.33),
            r(0.71, 0.91),
        ),
        (
            "DO-32",
            "JEDEC DO-201-AB",
            &["DO-201AB", "DO-201-AB"],
            r(8.72, 9.52),
            r(5.97, 6.35),
            r(0.71, 0.81),
        ),
        (
            "DO-39",
            "JEDEC DO-201-AC",
            &["DO-201AC", "DO-201-AC"],
            r(3.56, 4.06),
            r(3.31, 3.81),
            r(0.71, 0.91),
        ),
        (
            "SC-47",
            "JEITA SC-47",
            &[],
            r(4.90, 5.80),
            max(2.80),
            r(0.72, 0.87),
        ),
        (
            "SC-54",
            "JEITA SC-54",
            &[],
            n(6.50, 8.00, 10.00),
            n(5.00, 6.00, 6.50),
            n(1.20, 1.30, 1.40),
        ),
    ] {
        let diode = outline(
            id,
            standard,
            format!("{id} axial diode"),
            Family::Axial {
                prefix: "DIOAD".into(),
                vertical: false,
            },
            vec![("L", l), ("D", d), ("b", b)],
        )
        .names(names);
        // Whisker diodes in glass, wider than the usual ones of glass.
        out.push(if matches!(id, "DO-7" | "DO-14") {
            diode.form(Form::Glass)
        } else {
            diode
        });
    }
    for (id, names, l, d, b) in [
        (
            "DIN0204",
            &["R_AXIAL_DIN0204", "AXIAL-0204"] as Names,
            3.6,
            1.6,
            0.5,
        ),
        ("DIN0207", &["R_AXIAL_DIN0207", "AXIAL-0207"], 6.3, 2.5, 0.6),
        ("DIN0309", &["R_AXIAL_DIN0309", "AXIAL-0309"], 9.0, 3.2, 0.6),
        ("DIN0411", &["R_AXIAL_DIN0411", "AXIAL-0411"], 9.9, 3.6, 0.7),
        (
            "DIN0414",
            &["R_AXIAL_DIN0414", "AXIAL-0414"],
            11.9,
            4.5,
            0.8,
        ),
        (
            "DIN0516",
            &["R_AXIAL_DIN0516", "AXIAL-0516"],
            15.5,
            5.0,
            0.8,
        ),
        (
            "DIN0614",
            &["R_AXIAL_DIN0614", "AXIAL-0614"],
            14.3,
            5.7,
            0.8,
        ),
        (
            "DIN0617",
            &["R_AXIAL_DIN0617", "AXIAL-0617"],
            17.0,
            6.0,
            0.8,
        ),
        (
            "DIN0918",
            &["R_AXIAL_DIN0918", "AXIAL-0918"],
            18.0,
            9.0,
            0.8,
        ),
        (
            "DIN0922",
            &["R_AXIAL_DIN0922", "AXIAL-0922"],
            20.0,
            9.0,
            0.8,
        ),
    ] {
        out.push(
            outline(
                id,
                "DIN 44061 and 44064 sizes (typical)",
                format!("{id} axial resistor, {l} x {d} mm"),
                Family::Axial {
                    prefix: "RESAD".into(),
                    vertical: false,
                },
                vec![
                    ("L", tol(l, 0.05 * l)),
                    ("D", tol(d, 0.08 * d)),
                    ("b", tol(b, 0.05)),
                ],
            )
            .names(names)
            .typical(&["*"]),
        );
    }
    out
}

/// Radial electrolytic capacitors, lamps and crystals.
fn radial() -> Vec<Outline> {
    let mut out = Vec::new();
    for (d, e, b, h) in [
        (4.0, 1.5, 0.45, 7.0),
        (5.0, 2.0, 0.50, 11.0),
        (6.3, 2.5, 0.50, 11.0),
        (8.0, 3.5, 0.60, 11.5),
        (10.0, 5.0, 0.60, 12.5),
        (12.5, 5.0, 0.60, 20.0),
        (16.0, 7.5, 0.80, 25.0),
        (18.0, 7.5, 0.80, 35.5),
        (22.0, 10.0, 0.80, 40.0),
    ] {
        out.push(
            outline(
                format!("CAP-RADIAL-{d}x{h}"),
                "Common use (typical)",
                format!("Radial electrolytic capacitor, {d} mm can, {e} mm lead spacing"),
                Family::Radial {
                    pins: 2,
                    prefix: "CAPPRD".into(),
                },
                vec![
                    ("A", max(h + 1.0)),
                    ("b", tol(b, 0.05)),
                    ("D", n(d - 0.3, d, d + 0.5)),
                    ("e", bsc(e)),
                ],
            )
            .typical(&["*"]),
        );
    }
    out.extend(film_capacitors());
    for (id, names, l, w, a) in [
        (
            "HC-49-U",
            &["HC-49/U", "CRYSTAL_HC49-U", "HC-49", "HC-18/U"] as Names,
            11.05,
            4.65,
            13.46,
        ),
        (
            "HC-49-US",
            &["HC-49/US", "HC-49S", "CRYSTAL_HC49-4H"],
            11.05,
            4.65,
            4.20,
        ),
    ] {
        out.push(
            outline(
                id,
                "IEC 60122-3 (typical)",
                format!("{id} crystal, {a} mm high"),
                Family::Radial {
                    pins: 2,
                    prefix: "XTALR".into(),
                },
                vec![
                    ("A", max(a)),
                    ("b", tol(0.43, 0.05)),
                    ("e", bsc(4.88)),
                    ("L", tol(l, 0.30)),
                    ("W", tol(w, 0.20)),
                ],
            )
            .names(names)
            .typical(&["*"]),
        );
    }
    out.push(
        outline(
            "HC-49-SMD",
            "Common use (typical)",
            "HC-49 crystal on a surface-mount base",
            Family::Can {
                prefix: "XTAL".into(),
            },
            vec![
                ("A", max(4.30)),
                ("D", tol(4.70, 0.20)),
                ("E", tol(11.40, 0.20)),
                ("L", tol(12.70, 0.30)),
                ("Lp", tol(4.10, 0.30)),
                ("b", tol(0.60, 0.10)),
            ],
        )
        .names(&["HC-49/US-SMD", "CRYSTAL_SMD_HC49-SD"])
        .typical(&["*"]),
    );
    out
}

/// Film capacitors in a box, with two leads or with two on either side.
fn film_capacitors() -> Vec<Outline> {
    // Lead spacing and diameter, and length, width and height of the boxes that have it.
    type Boxes = (f64, f64, &'static [[f64; 3]]);
    let two: [Boxes; 7] = [
        (
            5.0,
            0.50,
            &[
                [7.2, 2.5, 6.5],
                [7.2, 3.5, 7.5],
                [7.2, 4.5, 9.5],
                [7.2, 6.0, 11.0],
            ],
        ),
        (7.5, 0.60, &[[10.0, 4.0, 9.0], [10.0, 5.0, 10.5]]),
        (
            10.0,
            0.60,
            &[[13.0, 4.0, 9.0], [13.0, 5.0, 11.0], [13.0, 6.0, 12.0]],
        ),
        (
            15.0,
            0.80,
            &[
                [18.0, 5.0, 11.0],
                [18.0, 6.0, 12.0],
                [18.0, 7.5, 13.5],
                [18.0, 8.5, 14.5],
                [18.0, 11.0, 18.5],
            ],
        ),
        (
            22.5,
            0.80,
            &[
                [26.5, 6.0, 15.0],
                [26.5, 7.0, 16.0],
                [26.5, 8.5, 16.5],
                [26.5, 10.5, 18.5],
            ],
        ),
        (
            27.5,
            0.80,
            &[
                [31.5, 11.0, 21.0],
                [31.5, 13.0, 25.0],
                [31.5, 15.0, 24.5],
                [31.5, 18.0, 33.0],
            ],
        ),
        (
            37.5,
            1.00,
            &[[41.5, 16.0, 28.5], [41.5, 20.0, 39.5], [41.5, 28.0, 42.5]],
        ),
    ];
    // The same with two leads on either side, and how far those are apart.
    let four: [(f64, f64, f64, [f64; 3]); 5] = [
        (37.5, 10.2, 1.00, [41.5, 20.0, 39.5]),
        (37.5, 10.2, 1.00, [41.5, 28.0, 42.5]),
        (37.5, 20.3, 1.00, [41.5, 30.0, 45.0]),
        (52.5, 20.3, 1.20, [57.5, 30.0, 45.0]),
        (52.5, 20.3, 1.20, [57.5, 35.0, 50.0]),
    ];
    let two = (two.into_iter())
        .flat_map(|(e, b, boxes)| boxes.iter().map(move |size| (e, None, b, *size)));
    let four = four
        .into_iter()
        .map(|(e, e1, b, size)| (e, Some(e1), b, size));
    two.chain(four)
        .map(|(e, e1, b, [l, w, h])| {
            let mut rows = vec![
                ("A", tol(h, 0.30)),
                ("b", tol(b, 0.05)),
                ("e", bsc(e)),
                ("L", tol(l, 0.30)),
                ("W", tol(w, 0.30)),
            ];
            rows.extend(e1.map(|v| ("e1", bsc(v))));
            let pins = if e1.is_some() { 4 } else { 2 };
            let more = if e1.is_some() { "-4" } else { "" };
            outline(
                format!("CAP-FILM-{l}x{w}x{h}{more}"),
                "Common use (typical)",
                if e1.is_some() {
                    format!("Film capacitor in a box, leads 1 and 2 on one side and 3 and 4 on the other, {e} mm apart")
                } else {
                    format!("Film capacitor in a box, {e} mm lead spacing")
                },
                Family::Radial {
                    pins,
                    prefix: "CAPRR".into(),
                },
                rows,
            )
            .typical(&["*"])
        })
        .collect()
}
