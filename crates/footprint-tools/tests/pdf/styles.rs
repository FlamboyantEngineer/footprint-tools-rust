//! Dimension tables in the styles that makers print: notes columns, footnotes, inches beside or in
//! brackets behind millimetres, ranges, limits, variants of a package and lowered indexes.

use footprint_tools::codes;
use footprint_tools::dim::{Qualifier, Unit};
use footprint_tools::pdf;
use footprint_tools::spec::Family;
use footprint_tools::table::{Extracted, Page, draft_spec, extract};

use crate::source::{at, document};

fn read(text: &str) -> Extracted {
    extract(&[Page::from_text(1, text)]).expect("a table")
}

/// Minimum, nominal and maximum of a row, to the nearest 0.1 µm; nothing for a row that is not there.
fn row(found: &Extracted, symbol: &str) -> [Option<f64>; 3] {
    let dim = found.table().get(symbol).copied().unwrap_or_default();
    [dim.min, dim.nom, dim.max].map(|v| v.map(|v| (v * 1e4).round() / 1e4))
}

fn all(min: f64, nom: f64, max: f64) -> [Option<f64>; 3] {
    [Some(min), Some(nom), Some(max)]
}

fn range(min: f64, max: f64) -> [Option<f64>; 3] {
    [Some(min), None, Some(max)]
}

fn nominal(nom: f64) -> [Option<f64>; 3] {
    [None, Some(nom), None]
}

/// The notes with this code.
fn notes(found: &Extracted, code: &str) -> Vec<String> {
    let those = found.notes.iter().filter(|n| n.code == code);
    those.map(|n| n.message.clone()).collect()
}

const NONE: [&str; 0] = [];

/// FP-PDF-2.15
#[test]
fn a_notes_column_gives_no_values() {
    let found = read(
        "\
8-LEAD SOIC
                MILLIMETERS
SYMBOL     MIN     NOM     MAX     NOTES
A          1.35            1.75    (4)
A1         0.10            0.25
b          0.31            0.51    1
c          0.17            0.25    1,2
D          4.80    4.90    5.00    3
E                  6.00 BSC        2, 3
E1         3.80    3.90    4.00    3.5
e                  1.27 BSC        5
L          0.40            1.27    1-3
",
    );
    for (symbol, dim) in [
        ("A", range(1.35, 1.75)),
        ("A1", range(0.10, 0.25)),
        ("b", range(0.31, 0.51)),
        ("c", range(0.17, 0.25)),
        ("D", all(4.80, 4.90, 5.00)),
        ("E", nominal(6.00)),
        ("E1", all(3.80, 3.90, 4.00)),
        ("e", nominal(1.27)),
        ("L", range(0.40, 1.27)),
    ] {
        assert_eq!(row(&found, symbol), dim, "{symbol}");
    }
    assert_eq!(notes(&found, codes::TABLE_ROW), NONE);

    // Without a heading, close to the last column, and in front of the first one.
    let found = read(
        "\
8-LEAD SOIC MILLIMETERS
SYMBOL NOTE  MIN   NOM   MAX
A            1.35        1.75 (4)
b      1     0.31        0.51 1
c      1,2   0.17        0.25 2
D      3     4.80  4.90  5.00 3
e                  1.27 BSC 3
",
    );
    for (symbol, dim) in [
        ("A", range(1.35, 1.75)),
        ("b", range(0.31, 0.51)),
        ("c", range(0.17, 0.25)),
        ("D", all(4.80, 4.90, 5.00)),
        ("e", nominal(1.27)),
    ] {
        assert_eq!(row(&found, symbol), dim, "{symbol}");
    }
    assert_eq!(notes(&found, codes::TABLE_ROW), NONE);
}

/// FP-PDF-2.4: a list beside the table, with a column of its own.
#[test]
fn a_symbol_right_of_the_columns_keeps_its_value() {
    let found = read(
        "\
QFN-32 MM
SYMBOL   MIN    NOM    MAX    NOTES  SYMBOL   TOL
A        0.80   0.90   1.00          aaa      0.10
b        0.18   0.25   0.30   9      bbb      0.20
                                     ccc      0.12
",
    );
    assert_eq!(row(&found, "b"), all(0.18, 0.25, 0.30));
    assert_eq!(row(&found, "ccc"), [None, None, Some(0.12)]);
    assert_eq!(found.rows.len(), 3);
}

/// FP-PDF-2.15: what was read first stays, and a note says what was not taken.
#[test]
fn a_second_value_in_a_column_is_noted() {
    let found = read(
        "\
8-LEAD SOIC MILLIMETERS
SYMBOL   MIN         MAX
A        1.35 1.40   1.75
E        5.80        6.20
",
    );
    assert_eq!(row(&found, "A"), range(1.35, 1.75));
    let said = notes(&found, codes::TABLE_ROW);
    assert!(
        matches!(said.as_slice(), [n] if n.contains("row A") && n.contains("1.4")),
        "{said:?}"
    );
    // A sentence above the table is no title of a column.
    let found = read("SOIC-8 MM\n    Note: see page 2\nDIM   MIN   MAX\nA     1.35  1.75\n");
    assert_eq!(row(&found, "A"), range(1.35, 1.75));
    // A whole number can be a value.
    let found =
        read("SOIC-8 MM\nDIM   MIN   NOM   MAX\nD     4.9   5     5.1\nE     6     6.2   6.4\n");
    assert_eq!(row(&found, "D"), all(4.9, 5.0, 5.1));
    assert_eq!(row(&found, "E"), all(6.0, 6.2, 6.4));
    assert_eq!(notes(&found, codes::TABLE_ROW), NONE);
}

/// FP-PDF-2.10
#[test]
fn inches_in_brackets_are_the_same_dimension() {
    let table = |caption: &str, rows: &str| format!("8-LEAD SOIC\n{caption}\n{rows}");
    let first = "\
SYMBOL    MIN             MAX
A         1.35 (.053)     1.75 (.069)
D         4.80 (.189)     5.00 (.197)
E         5.80 (.228)     6.20 (.244)
b         0.31 (.012)     0.51 (.020)
e         1.27 (.050) BSC
";
    let swapped = "\
SYMBOL    MIN             MAX
A         .053 (1.35)     .069 (1.75)
D         .189 (4.80)     .197 (5.00)
E         .228 (5.80)     .244 (6.20)
b         .012 (0.31)     .020 (0.51)
e         .050 (1.27) BSC
";
    let square = |t: &str| t.replace('(', "[").replace(')', "]");
    let joined = |t: &str| t.replace(" (", "(");
    for text in [
        table("DIMENSIONS IN MILLIMETERS (INCHES)", first),
        table("MM (IN)", first),
        table("MILLIMETERS", first),
        table("INCHES (MILLIMETERS)", swapped),
        table("Dimensions in inches (mm)", swapped),
        table("INCHES", swapped),
        square(&table("INCHES (MILLIMETERS)", swapped)),
        square(&table("MM (INCH)", first)),
        joined(&table("MM(INCH)", first)),
        joined(&table("INCH(MM)", swapped)),
    ] {
        let found = read(&text);
        assert_eq!(found.unit, Unit::Mm, "{text}");
        assert_eq!(row(&found, "A"), range(1.35, 1.75), "{text}");
        assert_eq!(row(&found, "D"), range(4.80, 5.00), "{text}");
        assert_eq!(row(&found, "E"), range(5.80, 6.20), "{text}");
        assert_eq!(row(&found, "b"), range(0.31, 0.51), "{text}");
        assert_eq!(row(&found, "e"), nominal(1.27), "{text}");
        let e = found.table().get("e").map(|e| e.qualifier);
        assert_eq!(e, Some(Qualifier::Basic), "{text}");
        assert_eq!(notes(&found, codes::TABLE_ROW), NONE, "{text}");
    }
}

/// FP-PDF-2.10: the numbers say which is which when the words are wrong, and a bracket alone is a value.
#[test]
fn brackets_are_checked_against_the_value_before_them() {
    let found = read(
        "\
SOIC-8 MILLIMETERS (INCHES)
SYMBOL    MIN             MAX
A         .053 (1.35)     .069 (1.75)
D         .189 (4.80)     .197 (5.00)
",
    );
    assert_eq!(row(&found, "D"), range(4.80, 5.00));
    assert_eq!(
        notes(&found, codes::TABLE_UNIT).len(),
        1,
        "{:?}",
        found.notes
    );

    let found = read(
        "\
SOIC-8 MILLIMETERS (INCHES)
SYMBOL    MIN             MAX
A         1.35 (.053)     1.75 (.096)
A3        (0.20) REF
D         4.80 (.189)     5.00 (.197)
",
    );
    assert_eq!(row(&found, "A"), range(1.35, 1.75));
    assert_eq!(row(&found, "A3"), nominal(0.20));
    let said = notes(&found, codes::TABLE_ROW);
    assert!(
        matches!(said.as_slice(), [n] if n.contains("row A:")),
        "{said:?}"
    );
}

/// FP-PDF-2.11
#[test]
fn a_range_is_a_minimum_and_a_maximum() {
    let found = read(
        "\
8-LEAD SOIC
           MILLIMETERS
SYMBOL   MIN    NOM    MAX
A        1.35          1.75
A1       0.10          0.25
b        0.31          0.51
c        0.17 - 0.25
A2       1.25-1.65
h        0.25\u{2013}0.50
b1       0.28~0.48
c1       0.17-0.23 (4)
L1       0.95 to 1.05
D        4.80   4.90   5.00
E        5.80   6.00   6.20
E1       3.80   3.90   4.00
e               1.27 BSC
L        0.40          1.27
",
    );
    for (symbol, dim) in [
        ("c", range(0.17, 0.25)),
        ("A2", range(1.25, 1.65)),
        ("h", range(0.25, 0.50)),
        ("b1", range(0.28, 0.48)),
        ("c1", range(0.17, 0.23)),
        ("L1", range(0.95, 1.05)),
        ("D", all(4.80, 4.90, 5.00)),
        ("L", range(0.40, 1.27)),
    ] {
        assert_eq!(row(&found, symbol), dim, "{symbol}");
    }
    assert_eq!(found.rows.len(), 14);
    assert_eq!(notes(&found, codes::TABLE_ROW), NONE);
    // A dash in a column of its own is an empty cell, also between minima of two units.
    let found = read(
        "\
SOIC-8    INCHES           MM
DIM     MIN    MAX     MIN    MAX
K       0.004  -       0.10   -
E       0.228  0.244   5.80   6.20
",
    );
    assert_eq!(row(&found, "K"), [Some(0.10), None, None]);
}

/// FP-PDF-2.5: rows that are not read do not end the table, and each is named.
#[test]
fn a_row_that_cannot_be_read_is_named() {
    let found = read(
        "\
8-LEAD SOIC
           MILLIMETERS
SYMBOL   MIN    NOM    MAX
A        1.35          1.75
A1       0.1.0
A2       1.25x1.65
h        0.5.0
b1       0.28:0.48
c1       0.1.7
D        4.80   4.90   5.00
",
    );
    assert_eq!(row(&found, "D"), all(4.80, 4.90, 5.00));
    let said = notes(&found, codes::TABLE_ROW);
    for symbol in ["A1", "A2", "h", "b1", "c1"] {
        let named = |n: &&String| n.starts_with(&format!("row {symbol}:"));
        assert_eq!(said.iter().filter(named).count(), 1, "{symbol}: {said:?}");
    }
    // Values without a symbol that reads.
    let found = read(
        "\
SOIC-8 MM
DIM      MIN    NOM    MAX
A        1.35   1.55   1.75
\u{2206}        4.80   4.90   5.00
E        5.80   6.00   6.20
",
    );
    assert_eq!(found.rows.len(), 2);
    let said = notes(&found, codes::TABLE_ROW);
    assert!(
        matches!(said.as_slice(), [n] if n.contains("4.80 4.90 5.00")),
        "{said:?}"
    );
}

/// FP-PDF-2.4
#[test]
fn the_symbol_is_the_one_in_front_of_the_columns() {
    let found = read(
        "\
32-PIN QFN
                     MILLIMETERS
SYMBOL             MIN    NOM    MAX
A                  0.80   0.90   1.00
D/E                       5.00 BSC
D2/E2              3.40   3.50   3.60
b                  0.18   0.25   0.30
Lead 1 to 2 e             0.50 BSC
Pin 1 to end L     0.30   0.40   0.50
",
    );
    assert_eq!(row(&found, "D"), nominal(5.00));
    assert_eq!(row(&found, "E"), nominal(5.00));
    assert_eq!(row(&found, "D2"), all(3.40, 3.50, 3.60));
    assert_eq!(row(&found, "E2"), all(3.40, 3.50, 3.60));
    assert_eq!(row(&found, "e"), nominal(0.50));
    assert_eq!(row(&found, "L"), all(0.30, 0.40, 0.50));
    assert_eq!(found.rows.len(), 8);
    assert_eq!(notes(&found, codes::TABLE_ROW), NONE);
}

/// FP-PDF-2.12
#[test]
fn limits_behind_a_value_are_its_own() {
    for cells in [
        "4.90 +0.10 -0.05",
        "4.90 +0.10/-0.05",
        "4.90 +0.10 / -0.05",
        "4.90 -0.05 +0.10",
        "4.90+0.10/-0.05",
        "4.90 +0.10 \u{2212}0.05",
    ] {
        let found = read(&format!(
            "SOIC-8 MM\nDIM    MIN    NOM    MAX\nA      1.35   1.55   1.75\nD      {cells}\n"
        ));
        assert_eq!(row(&found, "D"), all(4.85, 4.90, 5.00), "{cells}");
        assert_eq!(notes(&found, codes::TABLE_ROW), NONE, "{cells}");
    }
}

/// FP-PDF-2.12
#[test]
fn an_impossible_row_is_left_out_with_a_note() {
    for (header, cells) in [
        ("MAX    NOM    MIN", "1.00   4.90   5.00"),
        ("MIN    NOM    MAX", "5.10   4.90   5.00"),
        ("MIN    NOM    MAX", "-4.80  4.90   5.00"),
        ("MIN    NOM    MAX", "0.10   \u{b1}0.20"),
    ] {
        let found = read(&format!(
            "SOIC-8 MM\nDIM    {header}\nE             6.00\nD      {cells}\n"
        ));
        assert_eq!(row(&found, "D"), [None; 3], "{cells}");
        let said = notes(&found, codes::TABLE_ROW);
        assert!(
            matches!(said.as_slice(), [n] if n.contains("row D")),
            "{said:?}"
        );
    }
    // Columns in the other order are fine.
    let found = read("SOIC-8 MM\nDIM    MAX    NOM    MIN\nD      5.00   4.90   4.80\n");
    assert_eq!(row(&found, "D"), all(4.80, 4.90, 5.00));
}

/// FP-PDF-2.3
#[test]
fn a_guessed_unit_is_noted_and_the_pitch_comes_before_the_words() {
    let inches = "\
SYMBOL   MIN     NOM     MAX
A        .053            .069
D        .189            .197
E        .228            .244
e                .050 BSC
";
    let found = read(&format!(
        "8-LEAD SOIC\n{inches}\n\nValues in millimeters are on the next page.\n"
    ));
    assert_eq!(found.unit, Unit::In);
    assert_eq!(row(&found, "e"), nominal(1.27));
    assert_eq!(notes(&found, codes::TABLE_UNIT).len(), 1);
    let plain = "\
SYMBOL   MIN     NOM     MAX
A        1.35            1.75
e                3.50 BSC
";
    let found = read(&format!(
        "8-LEAD SOIC\n{plain}\n\nAll the values above are in millimeters.\n"
    ));
    assert_eq!(found.unit, Unit::Mm);
    assert_eq!(notes(&found, codes::TABLE_UNIT).len(), 1);
}

const TWO_SIZES: &str = "
             SO-8                  SO-14
DIM     MIN    NOM    MAX     MIN    NOM    MAX
N              8                     14
A       1.35   1.55   1.75    1.35   1.55   1.75
D       4.80   4.90   5.00    8.55   8.65   8.75
E       5.80   6.00   6.20    5.80   6.00   6.20
E1      3.80   3.90   4.00    3.80   3.90   4.00
b       0.31   0.41   0.51    0.31   0.41   0.51
e              1.27                  1.27
L       0.40   0.60   1.27    0.40   0.60   1.27
";

/// FP-PDF-2.13
#[test]
fn the_first_of_two_variants_is_read_wherever_the_unit_stands() {
    for unit in [
        "MILLIMETERS".to_owned(),
        format!("{:24}MILLIMETERS", ""),
        format!("{:30}MILLIMETERS", ""),
        format!("{:40}MILLIMETERS", ""),
        format!("{:12}MILLIMETERS{:14}MILLIMETERS", "", ""),
    ] {
        let found = read(&format!("SOIC\n{unit}{TWO_SIZES}"));
        assert_eq!(row(&found, "D"), all(4.80, 4.90, 5.00), "{unit}");
        assert_eq!(found.pins_hint, Some(8), "{unit}");
        let said = notes(&found, codes::TABLE_VARIANTS);
        assert!(
            matches!(said.as_slice(), [n] if n.contains('2') && n.contains("SO-8")),
            "{unit}: {said:?}"
        );
        assert_eq!(notes(&found, codes::TABLE_UNIT), NONE, "{unit}");
    }
}

/// FP-PDF-2.13: a variant that is only planned has columns and no values.
#[test]
fn a_variant_without_values_is_passed_over() {
    let found = read(
        "\
DFN MILLIMETERS
SYMBOL          AA                    AB             NOTE
        MIN.   NOM.   MAX.    MIN.   NOM.   MAX.
A                             0.65   0.80   0.95
b                             0.27          0.37     8
D                                    9.00 BSC.       4,5
e                                    0.50 BSC.
N                                    40              7
",
    );
    assert_eq!(row(&found, "A"), all(0.65, 0.80, 0.95));
    assert_eq!(row(&found, "b"), range(0.27, 0.37));
    assert_eq!((found.pins_hint, found.rows.len()), (Some(40), 4));
    let said = notes(&found, codes::TABLE_VARIANTS);
    assert!(
        matches!(said.as_slice(), [n] if n.contains("number 2")),
        "{said:?}"
    );
}

/// FP-PDF-2.13: two groups that agree by 25.4 are one package in two units, named or not.
#[test]
fn groups_that_agree_are_units() {
    let rows = "\
DIM     MIN    NOM    MAX     MIN    NOM    MAX
A       .053   .061   .069    1.35   1.55   1.75
D       .189   .193   .197    4.80   4.90   5.00
E       .228   .236   .244    5.80   6.00   6.20
e              .050                  1.27
";
    for caption in [
        "",
        "           INCHES               MILLIMETERS",
        "                                MILLIMETERS",
        "           INCHES",
        "                      MILLIMETERS",
    ] {
        let found = read(&format!("SOIC-8\n{caption}\n{rows}"));
        assert_eq!(found.unit, Unit::Mm, "{caption:?}");
        assert_eq!(row(&found, "D"), all(4.80, 4.90, 5.00), "{caption:?}");
        assert_eq!(notes(&found, codes::TABLE_VARIANTS), NONE, "{caption:?}");
    }
}

/// FP-PDF-2.6
#[test]
fn angles_without_their_sign_are_left_out() {
    let found = read(
        "\
SOIC-8 MILLIMETERS
SYMBOL   MIN    NOM    MAX
A        1.35   1.55   1.75
\u{3b1}        0      4      8
\u{3b8}1       5             15
E        5.80   6.00   6.20
",
    );
    let symbols: Vec<&str> = found.rows.iter().map(|r| r.symbol.as_str()).collect();
    assert_eq!(symbols, ["A", "E"]);
    assert_eq!(notes(&found, codes::TABLE_ROW), NONE);
}

/// FP-PDF-2.14: the work grows with the text, not with its square or cube.
#[test]
fn many_headers_cost_no_more_than_their_text() {
    let begun = std::time::Instant::now();
    let _ = extract(&[Page::from_text(1, &"MIN MAX\n".repeat(20_000))]);
    let wide = format!(
        "{}\nA {}\n",
        "MIN MAX ".repeat(4_000),
        "1.0 2.0 ".repeat(4_000)
    );
    let _ = extract(&[Page::from_text(1, &wide)]);
    let _ = extract(&[Page::from_text(
        1,
        &format!("MIN MAX{}\nA 1.0", " MM".repeat(200_000)),
    )]);
    let symbols = (0..40_000_u32).map(|n| {
        let letter = |k: u32| char::from(b'a' + (n / 26_u32.pow(k) % 26) as u8);
        format!(
            "{}{}{}{} 1.0 2.0\n",
            letter(0),
            letter(1),
            letter(2),
            n % 100
        )
    });
    let _ = extract(&[Page::from_text(1, &symbols.collect::<String>())]);
    assert!(begun.elapsed().as_secs() < 30, "{:?}", begun.elapsed());
}

/// Text with a smaller piece behind it, which stands lower by `down`.
fn indexed(x: f64, y: f64, base: &str, index: &str, size: f64, down: f64) -> String {
    let wide = |c: char| match c {
        'D' | 'A' => {
            if c == 'D' {
                7.22
            } else {
                6.67
            }
        }
        'E' => 6.67,
        '.' => 2.78,
        _ => 5.56,
    };
    let end = x + base.chars().map(wide).sum::<f64>();
    at(x, y, base) + &format!("BT /F {size} Tf {end} {} Td ({index}) Tj ET\n", y - down)
}

/// FP-PDF-1.2
#[test]
fn a_lowered_index_belongs_to_its_symbol() {
    let rows = [
        ("A", "", ["0.80", "0.90", "1.00"]),
        ("A", "1", ["0.00", "0.02", "0.05"]),
        ("b", "", ["0.18", "0.25", "0.30"]),
        ("D", "2", ["3.40", "3.50", "3.60"]),
        ("D", "", ["4.90", "5.00", "5.10"]),
        ("E", "2", ["3.40", "3.50", "3.60"]),
        ("E", "", ["4.90", "5.00", "5.10"]),
        ("e", "", ["", "0.50", ""]),
        ("L", "", ["0.30", "0.40", "0.50"]),
    ];
    for (size, down) in [(6.5, 2.5), (6.0, 3.0), (7.0, 1.5), (6.0, 2.0)] {
        let mut content = at(50.0, 740.0, "32-PIN QFN") + &at(50.0, 720.0, "MILLIMETERS");
        for (k, title) in ["SYMBOL", "MIN", "NOM", "MAX"].iter().enumerate() {
            content += &at(50.0 + 100.0 * k as f64, 700.0, title);
        }
        for (i, (base, index, cells)) in rows.iter().enumerate() {
            let y = 685.0 - 14.0 * i as f64;
            content += &if index.is_empty() {
                at(50.0, y, base)
            } else {
                indexed(50.0, y, base, index, size, down)
            };
            for (k, cell) in cells.iter().enumerate().filter(|c| !c.1.is_empty()) {
                content += &at(150.0 + 100.0 * k as f64, y, cell);
            }
        }
        let pages = pdf::pages(document(&[&content], "", &[])).expect("a page");
        let found = extract(&pages).expect("a table");
        assert_eq!(row(&found, "D"), all(4.90, 5.00, 5.10), "{size} {down}");
        assert_eq!(row(&found, "D2"), all(3.40, 3.50, 3.60), "{size} {down}");
        assert_eq!(row(&found, "E2"), all(3.40, 3.50, 3.60), "{size} {down}");
        assert_eq!(row(&found, "A1"), all(0.00, 0.02, 0.05), "{size} {down}");
        assert_eq!(notes(&found, codes::TABLE_ROW), NONE, "{size} {down}");
        let sides = Family::NoLeadQuad {
            pins_x: 8,
            pins_y: 8,
        };
        assert_eq!(draft_spec(&found, "x").0.family, Some(sides));
    }
}

/// FP-PDF-1.2, 2.15: the mark of a footnote is no digit of the value in front of it.
#[test]
fn a_raised_mark_is_not_part_of_a_number() {
    for up in [1.0, 1.7, 2.5, 3.5] {
        let mut content = at(50.0, 720.0, "SOIC-8 MILLIMETERS");
        for (k, title) in ["SYMBOL", "MIN", "NOM", "MAX"].iter().enumerate() {
            content += &at(50.0 + 100.0 * k as f64, 700.0, title);
        }
        content += &at(50.0, 680.0, "A");
        content += &indexed(150.0, 680.0, "1.35", "2", 6.0, -up);
        content += &indexed(350.0, 680.0, "1.75", "4", 6.0, -up);
        content += &at(50.0, 660.0, "e");
        content += &indexed(250.0, 660.0, "1.27", "3", 6.0, -up);
        let pages = pdf::pages(document(&[&content], "", &[])).expect("a page");
        let found = extract(&pages).expect("a table");
        assert_eq!(row(&found, "A"), range(1.35, 1.75), "{up}");
        assert_eq!(row(&found, "e"), nominal(1.27), "{up}");
        assert_eq!(notes(&found, codes::TABLE_ROW), NONE, "{up}");
    }
}

/// FP-PDF-2.4, 2.15: the words behind MAX are still its title, and the column is as wide as they are.
#[test]
fn a_title_of_several_words_keeps_its_column() {
    for (min, nom, max) in [
        ("Min Value (mm)", "Nom Value (mm)", "Max Value (mm)"),
        ("Min. Value", "Nom. Value", "Max. Value"),
        (
            "Min Dimension (mm)",
            "Nom Dimension (mm)",
            "Max Dimension (mm)",
        ),
        ("MIN", "NOM", "MAX / REMARK"),
    ] {
        let line = |cells: [&str; 4]| {
            let [symbol, a, b, c] = cells;
            format!("{symbol:<9}{a:^22}{b:^22}{c:^22}\n")
        };
        let text = [
            "SOIC-8 millimeters\n".to_owned(),
            line(["Symbol", min, nom, max]),
            line(["A", "1.35", "", "1.75"]),
            line(["D", "4.80", "4.90", "5"]),
            line(["E", "5.80", "6.00", "6.20"]),
            line(["E1", "3.80", "3.90", "4"]),
            line(["L", "0.40", "", "1.27"]),
        ]
        .concat();
        let found = read(&text);
        for (symbol, dim) in [
            ("A", range(1.35, 1.75)),
            ("D", all(4.80, 4.90, 5.0)),
            ("E", all(5.80, 6.00, 6.20)),
            ("E1", all(3.80, 3.90, 4.0)),
            ("L", range(0.40, 1.27)),
        ] {
            assert_eq!(row(&found, symbol), dim, "{max}: {symbol}");
        }
    }
}

/// FP-PDF-2.4: a description that begins with a size.
#[test]
fn a_size_at_the_start_of_a_description_is_no_cell() {
    let found = read(
        "\
SOIC-8 MM
DESCRIPTION              SYMBOL   MIN    NOM    MAX
Height                   A        1.35          1.75
1.27-mm pitch            e               1.27
Span                     E        5.80   6.00   6.20
",
    );
    assert_eq!(row(&found, "e"), nominal(1.27));
    assert_eq!(found.rows.len(), 3);
}
