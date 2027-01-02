//! Reading chosen pages of a PDF, its text and pictures, and files that ask for too much.

use std::collections::HashMap;
use std::sync::Arc;

use crate::source::{FONT, X, at, bomb, document, file, file_of, soic_page, stream};
use footprint_tools::pdf::{self, Document, PdfError};
use footprint_tools::{Error, drawing};

/// FP-PDF-1.5: a page beyond the budget costs only those who ask for it.
#[test]
fn other_pages_cost_nothing() {
    let (one, three) = (at(50.0, 700.0, "one"), at(50.0, 700.0, "three"));
    let bytes = Arc::new(document(&[&one, "/X Do", &three], X, &bomb(9)));
    let e = pdf::pages(bytes.to_vec()).expect_err("the second page is too much");
    assert!(e.to_string().contains("page 2 draws too much"), "{e}");

    // The document shares the caller's bytes.
    let read = pdf::pages_in(bytes.clone(), 3..=5).expect("the third is harmless");
    let words: Vec<_> = read.iter().flat_map(|p| &p.words).collect();
    assert_eq!((read[0].number, words[0].text.as_str()), (3, "three"));
    assert_eq!((read.len(), words.len()), (1, 1));

    let doc = Document::open(bytes).expect("opens");
    assert_eq!(doc.page_count(), 3);
    assert_eq!(doc.words(1).expect("reads").words[0].text, "one");
    assert_eq!(doc.words(2), Err(PdfError::TooMuch { page: 2 }));
    assert_eq!(doc.text(3).expect("reads").rows, "three");
    for page in [0, 4] {
        assert_eq!(doc.words(page), Err(PdfError::NoPage { page, count: 3 }));
    }
    // A search ends at the page that does.
    let found: Vec<_> = doc.texts().map(|t| t.map(|t| t.drawn)).collect();
    assert_eq!(
        found,
        [Ok("one".to_owned()), Err(PdfError::TooMuch { page: 2 })]
    );
}

/// FP-PDF-1.9: a few kilobytes of a page can unpack to any length.
#[test]
fn contents_and_text_without_end_are_refused() {
    // Packed to a 64th: `81` repeats the byte behind it 128 times.
    let blanks = |megabytes: usize| {
        stream(
            "/Filter [/ASCIIHexDecode /RunLengthDecode]",
            &("8120".repeat(megabytes << 13) + "80"),
        )
    };
    let page = |content: usize| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents {content} 0 R \
             /Resources << /Font << /F 3 0 R >> >> >>"
        )
    };
    let bytes = file(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [4 0 R 5 0 R 6 0 R] /Count 3 >>".to_owned(),
        FONT.to_owned(),
        page(7),
        page(8),
        page(9),
        stream("", &at(1.0, 1.0, "one")),
        blanks(65),
        stream("", &at(1.0, 1.0, &"A".repeat(1_000_001))),
    ]);
    let doc = Document::open(bytes).expect("opens");
    let mut reader = doc.reader();
    for page in [2, 3] {
        assert_eq!(doc.words(page), Err(PdfError::TooMuch { page }));
        assert_eq!(reader.text(page), Err(PdfError::TooMuch { page }));
    }
    assert_eq!(reader.text(1).expect("reads").rows, "one");
}

/// FP-PDF-1.6: a table reads row by row, though the file draws it column by column.
#[test]
fn text_has_rows_and_the_drawing_order() {
    let mut content = String::new();
    for (x, column) in [
        (50.0, ["Code", "AX100", "AX200"]),
        (200.0, ["Package", "SOIC-8", "QFN-16"]),
        (350.0, ["Pins", "8", "16"]),
    ] {
        for (i, cell) in column.iter().enumerate() {
            content += &at(x, 700.0 - 20.0 * i as f64, cell);
        }
    }
    // Reads upwards at the edge of the page.
    content += "BT /F 10 Tf 0 1 -1 0 20 300 Tm (Preliminary data) Tj ET\n";
    let doc = Document::open(document(&[&content, ""], "", &[])).expect("opens");
    let text = doc.text(1).expect("reads");
    assert_eq!(
        text.rows,
        "Code Package Pins\nAX100 SOIC-8 8\nAX200 QFN-16 16\nPreliminary data"
    );
    assert_eq!(
        text.drawn,
        "Code\nAX100\nAX200\nPackage\nSOIC-8\nQFN-16\nPins\n8\n16\nPreliminary data"
    );
    assert!(text.contains("AX200  QFN-16\n16") && text.contains("AX100 AX200"));
    assert!(
        text.text_orders()
            .eq([text.drawn.as_str(), text.rows.as_str()])
    );
    assert!(!text.contains("AX100 QFN-16") && !text.contains(" "));
    // The mark of a footnote is small and raised by half a line.
    let note =
        "BT /F 6 Tf 50 705.2 Td (\\(1\\)) Tj ET\n".to_owned() + &at(60.0, 700.0, "Typical values");
    let noted = Document::open(document(&[&note], "", &[])).expect("opens");
    assert_eq!(noted.text(1).expect("reads").drawn, "(1) Typical values");
    let empty = doc.text(2).expect("reads");
    assert!(!text.is_empty() && empty.is_empty());
    assert!(empty.text_orders().eq([""]));
}

/// FP-PDF-1.2: a wide letter does not end a word and a narrow gap behind a narrow one does.
#[test]
fn words_end_where_the_font_says() {
    // `W` is 0.944 em wide and `i` 0.222: the same distance is no gap after one and one after the
    // other.
    let content = at(100.0, 700.0, "W")
        + &at(110.0, 700.0, "W")
        + &at(200.0, 700.0, "i")
        + &at(204.0, 700.0, "i");
    let doc = Document::open(document(&[&content], "", &[])).expect("opens");
    let page = doc.words(1).expect("reads");
    let words: Vec<&str> = page.words.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(words, ["WW", "i", "i"]);
    assert!((page.words[0].x1 - 119.44).abs() < 0.01, "{:?}", page.words);
}

/// FP-PDF-1.2: bold made of an outline over the filled text is one text. Text that is only
/// outlined stays, and so does what stands next to it.
#[test]
fn outlined_bold_text_is_read_once() {
    let text = "BT /F 10 Tf 2 Tr 100 700 Td (4.90 bold) Tj 1 Tr 100 0 Td (outline) Tj \
                0 Tr 100 0 Td (11) Tj ET\n";
    let doc = Document::open(document(&[text], "", &[])).expect("opens");
    let text = doc.text(1).expect("reads");
    assert_eq!(text.rows, "4.90 bold outline 11");
    assert_eq!(text.drawn.trim(), "4.90 bold outline 11");
}

/// FP-PDF-1.7
#[test]
fn a_header_keeps_the_parts_apart_from_the_title() {
    let content = at(300.0, 780.0, "Dual amplifier")
        + &at(50.0, 780.0, "AX100, AX200")
        + &at(50.0, 100.0, "footer");
    let doc = Document::open(document(&[&content], "", &[])).expect("opens");
    let header = doc.header_text(1, 0.22).expect("reads");
    assert_eq!(header, "AX100, AX200\nDual amplifier\n");
}

/// FP-PDF-1.3
#[test]
fn what_is_no_pdf_says_why() {
    let page = b"<html><body>Please sign in</body></html>".to_vec();
    assert_eq!(Document::open(page.clone()).err(), Some(PdfError::NotPdf));
    assert!(matches!(pdf::pages(page), Err(Error::Parse(_))));
    let empty = file(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
    ]);
    let e = Document::open(empty).err();
    assert!(
        matches!(e, Some(PdfError::NoPages | PdfError::NotPdf)),
        "{e:?}"
    );
    let locked = String::from_utf8(document(&["", ""], "", &[]))
        .expect("text")
        .replace(
            "/Root 1 0 R",
            "/Root 1 0 R /ID [<00112233445566778899aabbccddeeff> <00112233445566778899aabbccddeeff>] \
             /Encrypt << /Filter /Standard /V 2 /R 3 /Length 128 /P -4 \
             /O <000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f> \
             /U <000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f> >>",
        );
    let e = Document::open(locked.into_bytes()).expect_err("needs a password");
    assert_eq!(e, PdfError::Encrypted);
    assert!(e.to_string().contains("password"));
}

/// FP-PDF-4.9: the outline's page and the two behind it are enough.
#[test]
fn a_drawing_is_read_from_its_page() {
    let content = soic_page();
    let bytes = document(&["/X Do", &content], X, &bomb(9));
    let doc = Document::open(bytes).expect("opens");
    let (spec, notes) = drawing::draft_at(&doc, 2, "ax100.pdf").expect("reads the table");
    assert_eq!(
        spec.dims.get("D").and_then(|d| d.nom),
        Some(4.9),
        "{notes:?}"
    );
    let e = drawing::draft_at(&doc, 1, "ax100.pdf").expect_err("too much");
    assert!(e.to_string().contains("page 1 draws too much"), "{e}");
    let e = drawing::draft_at(&doc, 3, "ax100.pdf").expect_err("no such page");
    assert!(e.to_string().contains("no page 3"), "{e}");
}

/// FP-PDF-4.9: a page behind the named one that does not read is left out with a note.
#[test]
fn a_page_behind_the_named_one_can_be_unreadable() {
    let bytes = document(&[&soic_page(), "/X Do", ""], X, &bomb(9));
    let doc = Document::open(bytes).expect("opens");
    let (spec, notes) = drawing::draft_at(&doc, 1, "ax100.pdf").expect("the table");
    assert_eq!(spec.dims.get("D").and_then(|d| d.nom), Some(4.9));
    let said = (notes.iter()).filter(|n| n.code == footprint_tools::codes::PAGE_UNREAD);
    let said: Vec<&str> = said.map(|n| n.message.as_str()).collect();
    assert!(
        said.first()
            .is_some_and(|n| n.contains("page 2 draws too much")),
        "{said:?}"
    );
    // Without anything on the named page, the one behind it is why nothing was found.
    let bytes = document(&["", "/X Do"], X, &bomb(9));
    let doc = Document::open(bytes).expect("opens");
    let e = drawing::draft_at(&doc, 1, "ax100.pdf").expect_err("nothing");
    assert!(e.to_string().contains("page 2 draws too much"), "{e}");
}

#[cfg(feature = "pdf-render")]
mod pictures {
    use super::*;
    use footprint_tools::pdf::{MAX_PAGE_SIDE, MAX_SIDE, Picture};

    const WHOLE: [f64; 4] = [0.0, 0.0, 1.0, 1.0];

    fn drawn(content: &str, resources: &str, more: &[String]) -> Result<Picture, PdfError> {
        let doc = Document::open(document(&[content], resources, more)).expect("opens");
        doc.render(1, WHOLE, 200)
    }

    fn refused(name: &str, content: &str, resources: &str, more: &[String]) {
        let made = drawn(content, resources, more);
        assert_eq!(made, Err(PdfError::TooMuch { page: 1 }), "{name}");
    }

    fn pixel(p: &Picture, x: u32, y: u32) -> [u8; 4] {
        let i = 4 * (y * p.width + x) as usize;
        [0, 1, 2, 3].map(|k| p.rgba[i + k])
    }

    /// FP-PDF-1.8
    #[test]
    fn a_page_or_a_part_of_it_is_drawn() {
        // The upper left quarter is red.
        let bytes = document(&["1 0 0 rg 0 400 300 400 re f"], "", &[]);
        let doc = Document::open(bytes).expect("opens");
        let whole = doc.render(1, WHOLE, 400).expect("draws");
        assert_eq!((whole.width, whole.height), (300, 400));
        assert_eq!(whole.rgba.len(), 300 * 400 * 4);
        assert_eq!(pixel(&whole, 10, 10), [255, 0, 0, 255]);
        assert_eq!(pixel(&whole, 290, 10), [255; 4]);
        assert_eq!(pixel(&whole, 10, 390), [255; 4]);
        let part = doc.render(1, [0.25, 0.25, 0.5, 0.5], 400).expect("draws");
        assert_eq!((part.width, part.height), (150, 200));
        assert_eq!(pixel(&part, 5, 5), [255, 0, 0, 255]);
        assert_eq!(pixel(&part, 145, 195), [255; 4]);
        for (region, side) in [
            ([0.5, 0.0, 0.6, 1.0], 400),
            ([-0.1, 0.0, 0.5, 1.0], 400),
            ([0.0, 0.0, 0.0, 1.0], 400),
            ([f64::NAN, 0.0, 1.0, 1.0], 400),
            (WHOLE, 0),
            (WHOLE, MAX_SIDE + 1),
            ([0.0, 0.0, 0.01, 0.01], MAX_PAGE_SIDE + 1),
        ] {
            let made = doc.render(1, region, side);
            assert!(matches!(made, Err(PdfError::View(_))), "{region:?} {side}");
        }
    }

    /// FP-PDF-1.8: a part is as sharp as it is asked for, and costs only itself.
    #[test]
    fn a_small_part_is_drawn_sharper_than_the_page() {
        // A red square of 6 points, a hundredth of the page's width, 30 points from the corner.
        let bytes = document(&["1 0 0 rg 30 764 6 6 re f"], "", &[]);
        let doc = Document::open(bytes).expect("opens");
        let part = doc.render(1, [0.0, 0.0, 0.1, 0.1], 16_384).expect("draws");
        assert_eq!((part.width, part.height), (1229, 1639));
        // 20.48 pixels a point.
        for (x, y, red) in [
            (620, 620, true),
            (730, 730, true),
            (608, 620, false),
            (745, 730, false),
        ] {
            let color = if red { [255, 0, 0, 255] } else { [255; 4] };
            assert_eq!(pixel(&part, x, y), color, "{x}, {y}");
        }
        let whole = doc.render(1, WHOLE, 16_384);
        assert!(matches!(whole, Err(PdfError::View(_))), "{whole:?}");
        // The same pixels as in the picture of the page.
        let whole = doc.render(1, WHOLE, 4000).expect("draws");
        let part = doc
            .render(1, [0.04, 0.03, 0.05, 0.05], 4000)
            .expect("draws");
        for (x, y) in [(29, 29), (30, 30), (31, 40), (59, 59), (60, 60)] {
            assert_eq!(pixel(&part, x, y), pixel(&whole, x + 120, y + 120));
        }
    }

    /// FP-PDF-1.9: a host sets the budget of a picture too.
    #[test]
    fn the_budget_of_a_picture_can_be_set() {
        let form = stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 9 9]",
            "0 0 9 9 re f",
        );
        let bytes = document(&["/X Do /X Do"], X, &[form]);
        let doc = Document::open(bytes).expect("opens");
        assert!(doc.render(1, WHOLE, 100).is_ok());
        let mut limits = pdf::Limits::default();
        limits.forms = 1;
        let made = doc.with_limits(limits).render(1, WHOLE, 100);
        assert_eq!(made, Err(PdfError::TooMuch { page: 1 }));
    }

    /// FP-PDF-1.9: what draws itself over and over is refused, by whatever way it does.
    #[test]
    fn drawings_without_end_are_refused() {
        refused("forms", "/X Do", X, &bomb(9));

        let tile = |bounds: &str| {
            stream(
                &format!(
                    "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 {bounds} \
                     /Resources << {} >>",
                    X.replace("4 0 R", "5 0 R")
                ),
                "/X Do",
            )
        };
        let shifted = |levels: usize| -> Vec<String> {
            bomb(levels)
                .into_iter()
                .map(|o| {
                    (4..13).rev().fold(o, |o, n| {
                        o.replace(&format!("/X {n} 0 R"), &format!("/X {} 0 R", n + 1))
                    })
                })
                .collect()
        };
        let patterns = "/Pattern << /P 4 0 R >>";
        let paint = "/Pattern cs /P scn 0 0 600 800 re f ";
        let small = "/BBox [0 0 50 50] /XStep 50 /YStep 50";
        let mut more = vec![tile(small)];
        more.extend(shifted(1));
        assert!(drawn(paint, patterns, &more).is_ok());
        // 100 forms a tile, and each fill draws the tile again.
        more.truncate(1);
        more.extend(shifted(3));
        assert!(drawn(paint, patterns, &more).is_ok());
        let fills = format!("{paint}{}", "0 0 9 9 re f ".repeat(1000));
        refused("fills", &fills, patterns, &more);
        // The tile is drawn over itself a million times.
        more[0] = tile("/BBox [0 0 5000 5000] /XStep 5 /YStep 5");
        refused("steps", paint, patterns, &more);

        // A font whose glyphs draw the forms.
        let font = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
                    /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 65 /LastChar 65 /Widths [1000] \
                    /Encoding << /Differences [65 /A] >> /CharProcs << /A 5 0 R >> \
                    /Resources << /XObject << /X 6 0 R >> >> >>";
        let glyphs = |levels: usize| {
            let mut more = vec![font.to_owned(), stream("", "1000 0 d0 /X Do")];
            more.extend(bomb(levels).into_iter().map(|o| {
                (4..13).rev().fold(o, |o, n| {
                    o.replace(&format!("/X {n} 0 R"), &format!("/X {} 0 R", n + 2))
                })
            }));
            more
        };
        let text = |n: usize| format!("BT /G 10 Tf 50 700 Td ({}) Tj ET", "A".repeat(n));
        let fonts = "/Font << /G 4 0 R >>";
        let page = |n: usize, levels: usize| {
            let bytes = String::from_utf8(document(&[&text(n)], "", &glyphs(levels)));
            let bytes = bytes.expect("text").replace("/Font << /F 3 0 R >>", fonts);
            Document::open(bytes.into_bytes()).expect("opens")
        };
        assert!(page(100, 3).render(1, WHOLE, 200).is_ok());
        let e = page(5000, 3).render(1, WHOLE, 200);
        assert_eq!(e, Err(PdfError::TooMuch { page: 1 }));
        // Reading the text does not draw the glyphs.
        assert!(page(5000, 3).words(1).is_ok());

        let mask = "<< /Type /ExtGState /SMask << /S /Alpha /G 4 0 R >> >>";
        let states = format!("/ExtGState << /M {mask} >>");
        refused("mask", "/M gs 0 0 9 9 re f", &states, &bomb(9));
    }

    /// FP-PDF-1.9: the renderer makes room for the size an image states.
    #[test]
    fn an_image_of_an_impossible_size_is_refused() {
        let image = |w: u32, h: u32, more: &str| {
            stream(
                &format!(
                    "/Type /XObject /Subtype /Image /Width {w} /Height {h} /BitsPerComponent 8 \
                     /ColorSpace /DeviceGray {more}"
                ),
                "xxxx",
            )
        };
        let place = "q 600 0 0 800 0 0 cm /X Do Q ";
        assert!(drawn(place, X, &[image(2, 2, "")]).is_ok());
        refused("large", place, X, &[image(100_000, 100_000, "")]);
        let masked = [image(2, 2, "/SMask 5 0 R"), image(100_000, 100_000, "")];
        refused("mask", place, X, &masked);
        // Each is as large as an image may be, and the page has five.
        let often = place.repeat(5);
        refused("often", &often, X, &[image(16_384, 16_384, "")]);
        let inline = "q 600 0 0 800 0 0 cm BI /W 100000 /H 100000 /BPC 8 /CS /G ID xxxx EI Q";
        refused("inline", inline, "", &[]);
        // Its text reads all the same.
        let content = format!("{place}{}", at(50.0, 700.0, "words"));
        let bytes = document(&[&content], X, &[image(100_000, 100_000, "")]);
        let doc = Document::open(bytes).expect("opens");
        assert_eq!(doc.text(1).expect("reads").rows, "words");
    }
}

/// A PDF whose catalog lists a mesh in a branch of its tree of names, and whose second page pins a
/// note twice, and a file that is not there.
fn carrier(mesh: &str) -> Vec<u8> {
    let page = |rest: &str| format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] {rest} >>");
    let pin = |spec: &str| {
        format!("<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 9 9] /FS {spec} >>")
    };
    file(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Kids [5 0 R 5 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        page(""),
        page("/Annots [9 0 R 9 0 R 10 0 R]"),
        "<< /Names [(a) 6 0 R] >>".to_owned(),
        format!(
            "<< /Type /Filespec /F (old.stl) /UF <FEFF0070006100720074002F00E9002E00730074006C> \
         /Desc (A mesh) /EF << {mesh} >> >>"
        ),
        stream("/Type /EmbeddedFile /Params << /Size 5 >>", "solid"),
        stream("/Type /EmbeddedFile", "a note"),
        pin("<< /F (C:\\\\notes\\\\read me.txt) /EF << /F 8 0 R >> >>"),
        pin("<< /F (gone.txt) /EF << /F 99 0 R >> >>"),
    ])
}

/// FP-PDF-1.11
#[test]
fn the_files_that_a_pdf_carries_are_listed_and_read() {
    let carrying = Document::open(carrier("/F 7 0 R")).unwrap();
    let files = carrying.files();
    let listed: Vec<_> = files
        .iter()
        .map(|f| {
            let bytes = carrying.file_bytes(f).unwrap();
            let text = String::from_utf8(bytes).unwrap();
            (
                f.name.as_str(),
                f.description.as_str(),
                f.page,
                f.stated_size,
                text,
            )
        })
        .collect();
    let mesh = ("é.stl", "A mesh", None, Some(5), "solid".to_owned());
    let note = ("read me.txt", "", Some(2), None, "a note".to_owned());
    assert_eq!(listed, [mesh.clone(), mesh, note]);
    let plain = Document::open(document(&[""], "", &[])).unwrap();
    assert_eq!(plain.files(), []);
    // A file of another document is not one of this.
    assert_eq!(
        plain.file_bytes(&files[2]),
        Err(PdfError::BadFile {
            name: "read me.txt".to_owned()
        })
    );
}

/// FP-PDF-1.11: the Unicode name can have its own stream, with its own size.
#[test]
fn the_attachment_stream_belongs_to_the_selected_name_and_document() {
    let carrying = Document::open(carrier("/F 8 0 R /UF 7 0 R")).unwrap();
    let files = carrying.files();
    let mesh = &files[0];
    assert_eq!(mesh.name, "é.stl");
    assert_eq!(mesh.stated_size, Some(5));
    assert_eq!(carrying.file_bytes(mesh).unwrap(), b"solid");

    // This document also has stream 7, as page contents.
    let other = Document::open(document(&["", "BT ET"], "", &[])).unwrap();
    assert_eq!(
        other.file_bytes(mesh),
        Err(PdfError::BadFile {
            name: mesh.name.clone()
        })
    );
}

/// FP-PDF-1.11: what cannot be read hides nothing behind it.
#[test]
fn a_damaged_entry_hides_no_other_file() {
    let objects: Vec<String> = [
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Kids [99 0 R 5 0 R] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] /Annots [99 0 R 7 0 R] >>",
        "null",
        "<< /Names [(a) 99 0 R (b) null 6 0 R (d) 6 0 R] >>",
        "<< /Type /Filespec /F (b.stl) /EF << /F 8 0 R >> >>",
        "<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 9 9] /FS << /F (n.txt) /EF << /F 9 0 R >> >> >>",
    ]
    .map(str::to_owned)
    .into_iter()
    .chain([
        stream("/Type /EmbeddedFile", "solid"),
        stream("/Type /EmbeddedFile", "a note"),
    ])
    .collect();
    let files = Document::open(file(&objects)).unwrap().files();
    let names: Vec<_> = files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["b.stl", "b.stl", "n.txt"]);
}

/// Zlib data of `count` times 258 zeros and one more.
fn zeros(count: usize) -> Vec<u8> {
    let (mut out, mut bits, mut used) = (vec![0x78, 0x01], 0_u64, 0_u32);
    let mut put = |value: u64, wide: u32, out: &mut Vec<u8>| {
        bits |= value << used;
        used += wide;
        while used >= 8 {
            out.push(bits as u8);
            bits >>= 8;
            used -= 8;
        }
    };
    // The last block, with the fixed codes; then a zero, and the codes of 258 bytes from one before.
    put(0b011, 3, &mut out);
    put(0b0000_1100, 8, &mut out);
    for _ in 0..count {
        put(0b1010_0011, 8, &mut out);
        put(0, 5, &mut out);
    }
    // The end, and as many bits as fill the last byte.
    put(0, 7 + 7, &mut out);
    out
}

/// A document that carries the file `z.bin`, packed like this.
fn read_packed(filter: &str, body: &[u8]) -> Result<Vec<u8>, PdfError> {
    let mut packed = format!(
        "<< /Type /EmbeddedFile /Filter {filter} /Length {} >>\nstream\n",
        body.len()
    )
    .into_bytes();
    packed.extend(body);
    packed.extend(b"\nendstream");
    let document = Document::open(file_of(&[
        b"<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] >>",
        b"<< /Names [(z) << /F (z.bin) /EF << /F 5 0 R >> >>] >>",
        &packed,
    ]))
    .unwrap();
    let files = document.files();
    assert_eq!(files.len(), 1);
    document.file_bytes(&files[0])
}

/// FP-PDF-1.11: a part of a file is not handed out as the file.
#[test]
fn an_attached_file_that_is_cut_off_is_bad() {
    let whole = zeros(40);
    assert_eq!(
        read_packed("/FlateDecode", &whole),
        Ok(vec![0; 40 * 258 + 1])
    );
    let name = "z.bin".to_owned();
    let bad = Err(PdfError::BadFile { name });
    for end in [0, 1, 2, 3, 10, whole.len() - 2] {
        assert_eq!(read_packed("/FlateDecode", &whole[..end]), bad, "{end}");
    }
    assert_eq!(read_packed("/FooDecode", b"abc"), bad);
    assert_eq!(read_packed("[/ASCIIHexDecode /FooDecode]", b"00>"), bad);
    assert_eq!(read_packed("[/AHx null /Fl]", b"00>"), bad);
    assert_eq!(read_packed("[/AHx /Crypt]", b"00>"), bad);
    let mut needs_dictionary = whole;
    needs_dictionary[1] = 0x20;
    assert_eq!(read_packed("/FlateDecode", &needs_dictionary), bad);
}

/// LZW data, whose codes get wider one code sooner when `early`.
fn lzw(text: &[u8], early: bool) -> Vec<u8> {
    let (mut out, mut bits, mut used) = (Vec::new(), 0_u64, 0_u32);
    let mut codes: HashMap<Vec<u8>, u64> = HashMap::new();
    let (mut next, mut string) = (258_u64, Vec::new());
    let mut put = |code: u64, next: u64, out: &mut Vec<u8>| {
        // The reader is one string behind.
        let known = (next - 1).max(258) + u64::from(early);
        let wide = (known.ilog2() + 1).min(12);
        bits = (bits << wide) | code;
        used += wide;
        while used >= 8 {
            used -= 8;
            out.push((bits >> used) as u8);
        }
    };
    let code_of = |codes: &HashMap<Vec<u8>, u64>, s: &[u8]| match s {
        [one] => u64::from(*one),
        more => codes[more],
    };
    put(256, 258, &mut out);
    for &byte in text {
        let mut longer = string.clone();
        longer.push(byte);
        if longer.len() == 1 || codes.contains_key(&longer) {
            string = longer;
            continue;
        }
        put(code_of(&codes, &string), next, &mut out);
        string = vec![byte];
        if next < 4_096 {
            codes.insert(longer, next);
            next += 1;
        } else {
            put(256, 4_097, &mut out);
            codes.clear();
            next = 258;
        }
    }
    put(code_of(&codes, &string), next, &mut out);
    put(257, next + 1, &mut out);
    put(0, 258, &mut out);
    out
}

fn hex(data: &[u8]) -> Vec<u8> {
    let digit = |v: u8| b"0123456789abcdef"[usize::from(v)];
    (data.iter())
        .flat_map(|b| [digit(b >> 4), digit(b & 15), b' '])
        .chain(*b">")
        .collect()
}

/// FP-PDF-1.11: every way of packing has a mark at its end.
#[test]
fn an_attached_file_that_is_cut_off_is_bad_however_it_is_packed() {
    let bad = Err(PdfError::BadFile {
        name: "z.bin".to_owned(),
    });
    let text: Vec<u8> = (0..30_000_u32).map(|i| (i * i / 7 % 51) as u8).collect();
    let late = "/LZWDecode /DecodeParms << /EarlyChange 0 >>";
    let in_hex = "[/ASCIIHexDecode /LZWDecode] /DecodeParms [null << /EarlyChange 0 >>]";
    let (early_codes, late_codes) = (lzw(&text, true), lzw(&text, false));
    let runs = [2, 7, 8, 9, 254, 5, 1, 6, 6, 128];
    let expanded = [7, 8, 9, 5, 5, 5, 6, 6];
    let plain = vec![0; 40 * 258 + 1];
    for (filter, body, expected) in [
        ("/LZWDecode", early_codes, text.as_slice()),
        (in_hex, hex(&late_codes), &text),
        (late, late_codes, &text),
        ("/RunLengthDecode", runs.to_vec(), &expanded),
        ("[/AHx /RL]", hex(&runs), &expanded),
        ("[/AHx /Fl]", hex(&zeros(40)), &plain),
        ("[/Crypt /AHx]", hex(b"solid"), b"solid"),
        (
            "/ASCII85Decode",
            b"87cUR D]i,\"Ebo7 z ~>".to_vec(),
            b"Hello World\0\0\0\0",
        ),
    ] {
        assert_eq!(read_packed(filter, &body).unwrap(), expected, "{filter}");
        // The last bytes can be filling.
        for end in [0, 1, 4, body.len() / 2, body.len() - 8] {
            assert_eq!(read_packed(filter, &body[..end]), bad, "{filter} {end}");
        }
    }
    // The mark of a step is not missed when the one behind it has its own.
    let open = hex(&zeros(40));
    let open = &open[..open.len() - 1];
    assert_eq!(read_packed("[/AHx /Fl]", open), Ok(plain));
    assert_eq!(read_packed("/AHx", b"a b c>"), Ok(vec![0xab, 0xc0]));
    // A TIFF predictor still needs the reader to turn differences into values.
    let predicted = "/LZW /DecodeParms << /Predictor 2 /Columns 3 >>";
    assert_eq!(
        read_packed(predicted, &lzw(&[1, 2, 3], true)),
        Ok(vec![1, 3, 6])
    );
    for (filter, body) in [
        ("/LZWDecode", &[0x80, 0x7f, 0xff, 0xff][..]),
        ("/ASCIIHexDecode", b"0g>"),
        ("/ASCII85Decode", b"uuuuu~>"),
        ("/ASCII85Decode", b"87cUR!~>"),
        ("/ASCII85Decode", b"87cUR~"),
        ("/A85", b"87cUR~x>"),
    ] {
        assert_eq!(read_packed(filter, body), bad, "{filter}");
    }
}

/// FP-PDF-1.12
#[test]
fn an_attached_file_without_end_is_refused() {
    let most = pdf::MAX_FILE_BYTES;
    let read = |filter: &str, body: &[u8]| read_packed(filter, body).map(|v| v.len());
    // One that could be too large but is not, and one that is.
    let near = most / 258 / 8;
    assert_eq!(read("/FlateDecode", &zeros(near)), Ok(near * 258 + 1));
    let name = "z.bin".to_owned();
    let refused = Err(PdfError::FileTooLarge { name });
    let long = zeros(most / 258 + 1);
    assert_eq!(read("/FlateDecode", &long), refused);
    // Packed twice, a small file can become any size.
    let twice = "[/FlateDecode /FlateDecode]";
    assert_eq!(read(twice, &long), refused);
    assert_eq!(read("[/AHx /FlateDecode]", &hex(&long)), refused);
    // A text form of more than the 65 kB that could become too much, and does not.
    let fits = zeros(100_000);
    assert_eq!(read("[/AHx /Fl]", &hex(&fits)), Ok(100_000 * 258 + 1));
    let runs = [[129, 0].repeat(most / 128 + 1), vec![128]].concat();
    assert_eq!(read("/RunLengthDecode", &runs), refused);
    assert_eq!(read("/ASCIIHexDecode", b"00 01>"), Ok(2));
}
