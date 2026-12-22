//! PDF files that ask for more work than their size suggests.
#![cfg(feature = "pdf")]

use std::fmt::Write as _;
use std::sync::mpsc;
use std::time::Duration;

use footprint_tools::table::Page;
use footprint_tools::{Error, pdf};

/// A PDF file of these objects, numbered from 1. The first is the catalogue.
fn file(objects: &[String]) -> Vec<u8> {
    let mut out = "%PDF-1.7\n".to_owned();
    let mut at = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        at.push(out.len());
        let _ = write!(out, "{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let table = out.len();
    let n = objects.len() + 1;
    let _ = write!(out, "xref\n0 {n}\n0000000000 65535 f \n");
    for a in at {
        let _ = writeln!(out, "{a:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {n} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    );
    out.into_bytes()
}

fn stream(dict: &str, body: &str) -> String {
    format!(
        "<< {dict} /Length {} >>\nstream\n{body}\nendstream",
        body.len()
    )
}

/// The catalogue and one page that draws the form of object 5, or has it as an annotation.
fn head(annotation: bool) -> Vec<String> {
    let page = "/Type /Page /Parent 2 0 R /MediaBox [0 0 600 800]";
    vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        if annotation {
            format!(
                "<< {page} /Annots [<< /Type /Annot /Subtype /Stamp /Rect [0 0 600 800] /AP << /N 5 0 R >> >>] >>"
            )
        } else {
            format!("<< {page} /Contents 4 0 R /Resources << /XObject << /X 5 0 R >> >> >>")
        },
        stream("", "/X Do"),
    ]
}

/// A form that draws object `next` as `/X`.
fn form(next: Option<usize>, body: &str) -> String {
    let resources = next.map_or(String::new(), |n| {
        format!("/Resources << /XObject << /X {n} 0 R >> >>")
    });
    stream(
        &format!("/Type /XObject /Subtype /Form /BBox [0 0 600 800] {resources}"),
        body,
    )
}

const LINE: &str = "1 0 0 RG 0 0 m 9 9 l S";

/// Reads a file in a thread of its own, which is left behind when it takes too long.
fn read(name: &str, bytes: Vec<u8>) -> Result<Vec<Page>, Error> {
    let (done, result) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(pdf::pages(bytes));
    });
    // Far above the tenths of a second it takes, and far below the hours it took.
    result
        .recv_timeout(Duration::from_secs(60))
        .unwrap_or_else(|_| panic!("{name}: not read in time"))
}

/// `levels` forms, each drawing the next `times` times and the last one a line.
fn nested(annotation: bool, levels: usize, times: usize) -> Vec<u8> {
    let mut objects = head(annotation);
    for k in 1..levels {
        objects.push(form(Some(5 + k), &"/X Do ".repeat(times)));
    }
    objects.push(form(None, LINE));
    file(&objects)
}

#[test]
fn forms_nested_without_end_are_an_error() {
    for annotation in [false, true] {
        let bytes = nested(annotation, 9, 10);
        assert!(bytes.len() < 3000);
        let made = read("nested", bytes);
        assert!(matches!(made, Err(Error::Parse(_))), "{made:?}");
        let made = read("a few", nested(annotation, 4, 10)).unwrap();
        assert_eq!(made[0].strokes.len(), 1000);
    }
}

/// Whether such a file is read or refused is up to the reader of its objects, but it ends.
#[test]
fn forms_that_draw_themselves_end() {
    for times in [1, 2, 10] {
        let body = LINE.to_owned() + &" /X Do".repeat(times);
        let mut own = head(false);
        own.push(form(Some(5), &body));
        let mut each_other = head(false);
        each_other.extend([form(Some(6), &body), form(Some(5), &body)]);
        for (name, objects) in [("itself", own), ("each other", each_other)] {
            match read(name, file(&objects)) {
                Ok(pages) => assert!((1..1000).contains(&pages[0].strokes.len()), "{name}"),
                Err(e) => assert!(matches!(e, Error::Parse(_)), "{name}: {e}"),
            }
        }
    }
}

#[test]
fn a_large_form_drawn_often_is_an_error() {
    let mut objects = head(false);
    objects[3] = stream("", &"/X Do ".repeat(20_000));
    // 20 kB of comments.
    objects.push(form(
        None,
        &("%".to_owned() + &"x".repeat(20_000) + "\n" + LINE),
    ));
    let made = read("large", file(&objects));
    assert!(matches!(made, Err(Error::Parse(_))), "{made:?}");
}
