//! The text of PDF files.

use std::fmt::Write as _;

/// A PDF file of these objects, numbered from 1. The first is the catalogue.
pub fn file(objects: &[String]) -> Vec<u8> {
    let objects: Vec<&[u8]> = objects.iter().map(String::as_bytes).collect();
    file_of(&objects)
}

pub fn file_of(objects: &[&[u8]]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut at = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        at.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(*o);
        out.extend(b"\nendobj\n");
    }
    let table = out.len();
    let n = objects.len() + 1;
    let mut end = format!("xref\n0 {n}\n0000000000 65535 f \n");
    for a in at {
        let _ = writeln!(end, "{a:010} 00000 n ");
    }
    let _ = write!(
        end,
        "trailer\n<< /Size {n} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    );
    out.extend(end.bytes());
    out
}

pub fn stream(dict: &str, body: &str) -> String {
    format!(
        "<< {dict} /Length {} >>\nstream\n{body}\nendstream",
        body.len()
    )
}

pub const FONT: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";

/// A document of pages with these contents. All share the resources, in which `/F` is Helvetica
/// (object 3), and the objects from 4 on.
pub fn document(contents: &[&str], resources: &str, more: &[String]) -> Vec<u8> {
    let first = 4 + more.len();
    let kids: Vec<String> = (0..contents.len())
        .map(|i| format!("{} 0 R", first + 2 * i))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} /MediaBox [0 0 600 800] \
             /Resources << /Font << /F 3 0 R >> {resources} >> >>",
            kids.join(" "),
            contents.len()
        ),
        FONT.to_owned(),
    ];
    objects.extend_from_slice(more);
    for (i, content) in contents.iter().enumerate() {
        let next = first + 2 * i + 1;
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /Contents {next} 0 R >>"
        ));
        objects.push(stream("", content));
    }
    file(&objects)
}

/// `text` at a place, from the bottom left as PDF has it.
pub fn at(x: f64, y: f64, text: &str) -> String {
    format!("BT /F 10 Tf {x} {y} Td ({text}) Tj ET\n")
}

/// The objects from 4 on of forms that draw each other, ten times over, `levels` deep: `/X 4 0 R`.
pub fn bomb(levels: usize) -> Vec<String> {
    let form = |resources: String, body: String| {
        stream(
            &format!("/Type /XObject /Subtype /Form /BBox [0 0 600 800] {resources}"),
            &body,
        )
    };
    let mut out: Vec<String> = (1..levels)
        .map(|k| {
            form(
                format!("/Resources << /XObject << /X {} 0 R >> >>", 4 + k),
                "/X Do ".repeat(10),
            )
        })
        .collect();
    out.push(form(String::new(), "1 0 0 RG 0 0 m 9 9 l S".to_owned()));
    out
}

pub const X: &str = "/XObject << /X 4 0 R >>";

pub const SOIC: &[&str] = &[
    "PACKAGE SOIC-8",
    "MILLIMETERS",
    "SYMBOL     MIN     NOM     MAX",
    "A     1.35     1.55     1.75",
    "D     4.80     4.90     5.00",
    "E     5.80     6.00     6.20",
    "E1     3.80     3.90     4.00",
    "L     0.40     0.60     1.27",
    "b     0.31     0.41     0.51",
    "e     1.27 BSC",
];

/// A SOIC-8 dimension table, with each cell drawn separately.
pub fn soic_page() -> String {
    let mut content = String::new();
    for (i, row) in SOIC.iter().enumerate() {
        for (k, cell) in row.split("     ").enumerate() {
            content += &at(50.0 + 100.0 * k as f64, 700.0 - 20.0 * i as f64, cell);
        }
    }
    content
}
