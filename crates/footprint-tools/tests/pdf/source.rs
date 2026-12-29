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
