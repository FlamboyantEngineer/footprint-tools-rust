//! Which document a datasheet is and which parts it covers, from its text.
//!
//! Makers print the number of the document and its revision on the cover, the parts it covers in the
//! header, and every ordering code in a table. The functions work on plain text, such as
//! [`rows`](crate::table::Page::text) of the pages, and need no feature. They read only what is
//! labelled as such: a part number in a paragraph can be that of another part.

use std::collections::BTreeSet;

/// Labels in front of a document's number.
const NUMBER_LABELS: [&str; 7] = [
    "PUBLICATION ORDER NUMBER",
    "DOCUMENT NUMBER",
    "DOCUMENT NO.",
    "DOCUMENT ID",
    "DOC. NO.",
    "DOC ID",
    "DOCID",
];

/// Headings of a table of ordering codes.
const ORDERING_HEADINGS: [&str; 6] = [
    "orderable part number",
    "ordering information",
    "ordering code",
    "orderable device",
    "order number",
    "ordering part number",
];

/// Longest ordering code, characters.
const MAX_CODE: usize = 100;

/// Where `label` stands in a line as a word of its own or the start of one, whatever its case: the
/// texts behind it.
fn behind<'a>(line: &'a str, label: &str) -> impl Iterator<Item = &'a str> {
    line.char_indices().filter_map(move |(i, _)| {
        let start = line.get(i..i + label.len())?;
        let is_new = !line[..i].ends_with(char::is_alphanumeric);
        (is_new && start.eq_ignore_ascii_case(label)).then(|| &line[i + label.len()..])
    })
}

/// The number that the maker gives the document, from the text of its cover: what stands behind a
/// label such as `Document Number:`, the code in front of a line of dates, such as
/// `SLOS068AB – JUNE 1976 – REVISED OCTOBER 2024`, or the one in front of a page number, such as
/// `DS20005565C-page 1`.
pub fn document_number(cover: &str) -> Option<String> {
    cover.lines().find_map(|line| {
        let line = line.trim();
        let labelled = NUMBER_LABELS.iter().find_map(|label| {
            behind(line, label).find_map(|text| {
                let text = text.trim_start_matches(|c: char| c.is_whitespace() || ":#".contains(c));
                let code = first_code(text)?;
                let is_code = |b: u8| b.is_ascii_alphanumeric() || b"._-/".contains(&b);
                code.bytes().all(is_code).then_some(code)
            })
        });
        let dated = || {
            let revised = line.to_ascii_uppercase().contains("REVISED");
            let code = first_code(line)?;
            let letters = code.bytes().take_while(u8::is_ascii_alphabetic).count();
            let is_code = |b: u8| b.is_ascii_alphanumeric() || b"._".contains(&b);
            (revised
                && line.contains(['\u{2013}', '\u{2014}', '-'])
                && letters >= 3
                && code.bytes().all(is_code))
            .then_some(code)
        };
        let code = (labelled.or_else(dated)).or_else(|| Some(paged(line)?.0));
        code.map(str::to_owned)
    })
}

/// The first word of a text, when it can be the number of a document.
fn first_code(text: &str) -> Option<&str> {
    let word = text.split_whitespace().next()?;
    let code = word.trim_end_matches([',', ';', ':']);
    let plausible = (3..=48).contains(&code.len()) && code.bytes().any(|b| b.is_ascii_digit());
    plausible.then_some(code)
}

/// The number of a document of Microchip in front of a page number, and its last letter, which is
/// the revision.
fn paged(line: &str) -> Option<(&str, &str)> {
    line.split_whitespace().find_map(|word| {
        let (code, _) = word.split_once("-page")?;
        let (digits, letter) = code.strip_prefix("DS")?.split_at_checked(8)?;
        let is_mark = matches!(letter.as_bytes(), [b'A'..=b'Z']);
        (is_mark && digits.bytes().all(|b| b.is_ascii_digit())).then_some((code, letter))
    })
}

/// The revision of a document, from the text of its cover: `Rev. B` as it is printed, the letters
/// that end a document number of Texas Instruments or Microchip, or else the whole line that says
/// when it was revised. A heading such as `Revision History` is none.
pub fn revision(cover: &str) -> Option<String> {
    cover.lines().find_map(|line| {
        let marked = behind(line, "rev").find_map(|text| {
            let long = text.get(.."ision".len());
            let long = long.is_some_and(|t| t.eq_ignore_ascii_case("ision"));
            let from = if long { &text["ision".len()..] } else { text };
            let mark = from.trim_start_matches(|c: char| c.is_whitespace() || ".:".contains(c));
            let word = mark.split_whitespace().next()?;
            let word = word.trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
            let label = line.len() - text.len() - "rev".len();
            let end = line.len() - mark.len() + word.len();
            is_mark(word, !long && mark.len() == from.len()).then(|| line[label..end].to_owned())
        });
        let marked = marked.or_else(|| Some(paged(line)?.1.to_owned()));
        marked.or_else(|| {
            let code = line.split_whitespace().next()?;
            let dated = line.to_ascii_uppercase().contains("REVISED")
                && code.bytes().any(|b| b.is_ascii_digit());
            dated.then(|| literature_suffix(code).unwrap_or(line.trim()).to_owned())
        })
    })
}

/// Whether a word marks a revision: a number, a number with dots, or one to three capitals, also
/// joined, as in `B`, `6`, `1.2` and `A02`. Analog Devices has `PrA` for a preliminary sheet, and
/// Infineon a star in front of one or two capitals, as in `*K`.
fn is_mark(word: &str, touches_rev: bool) -> bool {
    // REVIEW and REVAMP end in what looks like a three-letter revision.
    if touches_rev && matches!(word, "IEW" | "AMP") {
        return false;
    }
    if let Some(letters) = word.strip_prefix('*') {
        return (1..=2).contains(&letters.len()) && letters.bytes().all(|b| b.is_ascii_uppercase());
    }
    let word = word.strip_prefix("Pr").unwrap_or(word);
    let capitals = word.bytes().filter(u8::is_ascii_uppercase).count();
    (1..=8).contains(&word.len())
        && capitals <= 3
        && (word.bytes()).all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'.')
        && !matches!(word, "NO" | "OF" | "TO" | "AND" | "BY")
}

/// `C` of `SLVSD98C`: a literature number of Texas Instruments is `S`, three letters and three
/// letters or digits, the last one a digit, and then the revision.
fn literature_suffix(word: &str) -> Option<&str> {
    let code = word.split(|c: char| !c.is_ascii_alphanumeric()).next()?;
    let (name, suffix) = code.split_at_checked(7)?;
    (name.starts_with('S')
        && name.bytes().take(4).all(|b| b.is_ascii_uppercase())
        && name.ends_with(|c: char| c.is_ascii_digit())
        && (1..=2).contains(&suffix.len())
        && suffix.bytes().all(|b| b.is_ascii_uppercase()))
    .then_some(suffix)
}

/// Whether two texts name one revision: `Rev. C`, `REV C,` and `C` do.
pub fn same_revision(a: &str, b: &str) -> bool {
    let mark = |text: &str| {
        let text = text.trim();
        let behind = |label: &str| {
            let start = text.get(..label.len())?;
            let rest = &text[label.len()..];
            // `Revo` is no label, and `RevB` is one with its mark.
            let end = rest.trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
            let is_label = !rest.starts_with(char::is_alphanumeric) || is_mark(end, label == "rev");
            (start.eq_ignore_ascii_case(label) && is_label).then_some(rest)
        };
        let word = (behind("revision").or_else(|| behind("rev"))).unwrap_or(text);
        word.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let (a, b) = (mark(a), mark(b));
    !a.is_empty() && a == b
}

/// The parts that a datasheet's header lists, from its text with a line for each piece, as
/// `pdf::Document::header_text` gives it: the lines that are nothing but part numbers with commas
/// between them.
pub fn title_parts(header: &str) -> Vec<String> {
    let is_part = |s: &str| {
        (3..=48).contains(&s.len())
            && s.bytes().any(|b| b.is_ascii_digit())
            && s.bytes().any(|b| b.is_ascii_alphabetic())
            && (s.bytes()).all(|b| b.is_ascii_alphanumeric() || b"-+._".contains(&b))
    };
    let mut out: Vec<String> = Vec::new();
    for line in header.lines() {
        let line = line.trim().trim_end_matches(',');
        let parts = line.split(',').map(str::trim);
        if !line.contains(',') || !parts.clone().all(is_part) {
            continue;
        }
        for part in parts {
            if !out.iter().any(|p| p.eq_ignore_ascii_case(part)) {
                out.push(part.to_owned());
            }
        }
    }
    out
}

/// The ordering codes on a page whose text has a line for each row: the first word of every line
/// below a heading such as `Orderable Device`, and the others of a list, when it starts with one of
/// `models`.
pub fn ordering_codes(page: &str, models: &[String]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let below = page.lines().skip_while(|line| !is_ordering_heading(line));
    for line in below.skip(1).filter(|line| !is_ordering_heading(line)) {
        let list = line.contains(" and ") || line.contains(',');
        let words = line.split(',').flat_map(str::split_whitespace);
        for word in words.take(if list { usize::MAX } else { 1 }) {
            let code = word.trim_matches([';', ':', '(', ')']);
            let known = |m: &String| {
                !m.is_empty()
                    && (code.get(..m.len())).is_some_and(|start| start.eq_ignore_ascii_case(m))
            };
            if code.len() <= MAX_CODE
                && (code.bytes()).all(|b| b.is_ascii_alphanumeric() || b"._-/#+".contains(&b))
                && models.iter().any(known)
            {
                out.insert(code.to_owned());
            }
        }
    }
    out
}

fn is_ordering_heading(line: &str) -> bool {
    let line = line.to_ascii_lowercase();
    ORDERING_HEADINGS.iter().any(|h| line.contains(h))
}

/// Whether the text has an ordering code as a whole: `LM123` is not in `LM123A`, `LM123-5` or
/// `LM123/1`, nor in `LM123.5`, but is at the end of a sentence. Upper and lower case differ.
pub fn contains_code(text: &str, code: &str) -> bool {
    let joins = |c: char| c.is_alphanumeric() || matches!(c, '_' | '+' | '-' | '/');
    !code.is_empty()
        && text.match_indices(code).any(|(at, _)| {
            let mut behind = text[at + code.len()..].chars();
            let goes_on = match behind.next() {
                Some('.' | '#') => behind.next().is_some_and(char::is_alphanumeric),
                next => next.is_some_and(joins),
            };
            !goes_on && text[..at].chars().next_back().is_none_or(|c| !joins(c))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FP-SHEET-1.1
    #[test]
    fn the_document_number_is_labelled_or_leads_the_dates() {
        for (cover, number) in [
            (
                "AX100\nSLOS068AB \u{2013} JUNE 1976 \u{2013} REVISED OCTOBER 2024",
                Some("SLOS068AB"),
            ),
            ("Document Number: 002-14826 Rev. *K", Some("002-14826")),
            ("DocID 025832, Rev 5", Some("025832")),
            ("DocID\u{a0}025832", Some("025832")),
            ("The AX100-5 was revised - see page 3", None),
            ("Document number\u{2009}", None),
            ("\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}", None),
        ] {
            assert_eq!(document_number(cover).as_deref(), number, "{cover}");
        }
    }

    /// FP-SHEET-1.2
    #[test]
    fn the_revision_is_what_the_cover_prints() {
        for (cover, mark) in [
            ("SLVSD98C - JUNE 2017 - REVISED MARCH 2023", "C"),
            ("SLUSCK6A \u{2013} MAY 2016 \u{2013} REVISED JULY 2016", "A"),
            (
                "SLOS068AB \u{2013} JUNE 1976 \u{2013} REVISED OCTOBER 2024",
                "AB",
            ),
            ("DS8668 Rev 6, March 2020", "Rev 6"),
            ("Rev. C, 2021", "Rev. C"),
            ("Rev. PrA", "Rev. PrA"),
            ("REVAMP under REVIEW\nRevB, 2021", "RevB"),
            ("RevisionC3, 2021", "RevisionC3"),
            ("Revision History on page 40\nDS100 Rev. 1.2", "Rev. 1.2"),
            ("DS100 revised in 2020", "DS100 revised in 2020"),
        ] {
            assert_eq!(revision(cover).as_deref(), Some(mark), "{cover}");
        }
        assert_eq!(revision("Revision History\nREV HISTORY OF AX100"), None);
    }

    /// FP-SHEET-1.1, 1.2: lines from the covers and footers of several makers.
    #[test]
    fn makers_write_both_in_their_own_way() {
        for (line, number, mark) in [
            (
                "S21-0867-Rev. C, 16-Aug-2021 1 Document Number: 91017",
                Some("91017"),
                Some("Rev. C"),
            ),
            ("R01DS0131EJ0100 Rev.1.00", None, Some("Rev.1.00")),
            ("2012.04 - Rev.B", None, Some("Rev.B")),
            ("Revision: 1.7", None, Some("Revision: 1.7")),
            (
                "Document Number: 002-14826 Rev. *K",
                Some("002-14826"),
                Some("Rev. *K"),
            ),
            ("DS20005565C-page 1", Some("DS20005565C"), Some("C")),
            (
                "(c) 2016 Publication Order Number: AX358/D",
                Some("AX358/D"),
                None,
            ),
            ("PREVIEW OF REVERSE AND REVIEW A", None, None),
            ("Rev. of the data, reviewed 3 times", None, None),
            ("mydocument number: 1234", None, None),
        ] {
            assert_eq!(document_number(line).as_deref(), number, "{line}");
            assert_eq!(revision(line).as_deref(), mark, "{line}");
        }
        assert!(same_revision("Rev. *K", "*K"));
        assert!(same_revision("Rev.1.00", "Revision: 1.00"));
    }

    /// FP-SHEET-1.2
    #[test]
    fn a_revision_is_the_same_with_and_without_its_label() {
        for text in ["Rev. C", "REV C,", "c", "Revision C"] {
            assert!(same_revision(text, "C"), "{text}");
        }
        assert!(!same_revision("Rev. C", "Rev. D"));
        assert!(!same_revision("Rev.", ""));
        assert!(!same_revision("Revo", "o"));
        assert!(!same_revision("REVIEW", "IEW"));
        for (touching, mark) in [
            ("REV0", "0"),
            ("RevB", "Rev. B"),
            ("Revision2", "REV 2"),
            ("Rev1.2,", "1.2"),
        ] {
            assert!(same_revision(touching, mark), "{touching}");
        }
    }

    /// FP-SHEET-1.3
    #[test]
    fn a_header_lists_the_parts() {
        let header = "AX100, AX200-Q1, ax100,\nLow noise, dual amplifier\nAX300\nwww.example.com";
        assert_eq!(title_parts(header), ["AX100", "AX200-Q1"]);
    }

    /// FP-SHEET-1.4
    #[test]
    fn ordering_codes_come_from_the_table_alone() {
        let models = ["AX100".to_owned(), "AX200".to_owned()];
        let page = "Use an AX100B here\nOrderable Device Package\nAX100DR SOIC-8 with AX200\n\
                    LM358 SOIC-8\nax200/NOPB SOT-23\nAX100A, AX100C and (AX200X)";
        let codes: Vec<String> = ordering_codes(page, &models).into_iter().collect();
        assert_eq!(
            codes,
            ["AX100A", "AX100C", "AX100DR", "AX200X", "ax200/NOPB"]
        );
        assert!(ordering_codes("AX100DR SOIC-8", &models).is_empty());
        let list = ordering_codes("Ordering code\nAX100#PBF,AX200#TR", &models);
        assert_eq!(
            list,
            BTreeSet::from(["AX100#PBF".to_owned(), "AX200#TR".to_owned()])
        );
    }

    /// FP-SHEET-1.5
    #[test]
    fn a_code_is_found_only_as_a_whole() {
        for text in [
            "ax100-q1 ax100a ax100.5 ax100/1 xax100 ax100+ ax100#PBF",
            "",
        ] {
            assert!(!contains_code(text, "ax100"), "{text}");
        }
        for text in ["ax100", "the ax100.", "(ax100), ax100a", "ax100a ax100"] {
            assert!(contains_code(text, "ax100"), "{text}");
        }
        assert!(!contains_code("ax100", ""));
    }
}
