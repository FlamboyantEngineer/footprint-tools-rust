//! SVG drawing of a footprint, for previews and documentation.

use std::fmt::Write as _;

use crate::footprint::{Draw, Footprint, Layer};
use crate::package::{Land, LandShape};

fn color(l: Layer) -> &'static str {
    match l {
        Layer::Silk => "#f2f2f2",
        Layer::Fab => "#c8a85a",
        Layer::Courtyard => "#ff4fd8",
    }
}

fn land_path(l: &Land, grow: f64) -> String {
    let (w, h) = (l.size[0] + 2.0 * grow, l.size[1] + 2.0 * grow);
    let (x, y) = (l.center[0], -l.center[1]);
    let rot = if l.rotation == 0.0 {
        String::new()
    } else {
        format!(" transform=\"rotate({} {x} {y})\"", -l.rotation)
    };
    match &l.shape {
        LandShape::Circle => format!(
            "<circle cx=\"{x:.4}\" cy=\"{y:.4}\" r=\"{:.4}\"{rot}/>",
            w.max(h) / 2.0
        ),
        LandShape::Oval => {
            let r = w.min(h) / 2.0;
            format!(
                "<rect x=\"{:.4}\" y=\"{:.4}\" width=\"{w:.4}\" height=\"{h:.4}\" rx=\"{r:.4}\"{rot}/>",
                x - w / 2.0,
                y - h / 2.0
            )
        }
        LandShape::RoundRect(k) => {
            let r = (crate::ecad::corner_radius(l, *k) + grow).max(0.0);
            format!(
                "<rect x=\"{:.4}\" y=\"{:.4}\" width=\"{w:.4}\" height=\"{h:.4}\" rx=\"{r:.4}\"{rot}/>",
                x - w / 2.0,
                y - h / 2.0
            )
        }
        LandShape::Rect => format!(
            "<rect x=\"{:.4}\" y=\"{:.4}\" width=\"{w:.4}\" height=\"{h:.4}\"{rot}/>",
            x - w / 2.0,
            y - h / 2.0
        ),
        LandShape::Polygon(p) => {
            let pts = crate::plan::grow(p, grow)
                .iter()
                .map(|q| format!("{:.4},{:.4}", x + q[0], y - q[1]))
                .collect::<Vec<_>>()
                .join(" ");
            format!("<polygon points=\"{pts}\"/>")
        }
        LandShape::Chamfered {
            chamfer: c,
            corners,
            ..
        } => {
            let (x0, y0, x1, y1) = (x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0);
            let c = c + grow * 0.4142;
            let mut p = Vec::new();
            // SVG Y is down: top-left of the footprint is (x0, y0).
            if corners[0] {
                p.extend([[x0, y0 + c], [x0 + c, y0]]);
            } else {
                p.push([x0, y0]);
            }
            if corners[1] {
                p.extend([[x1 - c, y0], [x1, y0 + c]]);
            } else {
                p.push([x1, y0]);
            }
            if corners[3] {
                p.extend([[x1, y1 - c], [x1 - c, y1]]);
            } else {
                p.push([x1, y1]);
            }
            if corners[2] {
                p.extend([[x0 + c, y1], [x0, y1 - c]]);
            } else {
                p.push([x0, y1]);
            }
            let pts = p
                .iter()
                .map(|q| format!("{:.4},{:.4}", q[0], q[1]))
                .collect::<Vec<_>>()
                .join(" ");
            format!("<polygon points=\"{pts}\"{rot}/>")
        }
    }
}

/// Draws the footprint: copper, paste, mask outline, silkscreen, fabrication and courtyard,
/// with pad numbers.
pub fn write(fp: &Footprint) -> String {
    let [lo, hi] = fp.courtyard;
    let m = 0.8;
    let (x0, y0, w, h) = (
        lo[0] - m,
        -hi[1] - m - 1.2,
        hi[0] - lo[0] + 2.0 * m,
        hi[1] - lo[1] + 2.0 * m + 2.4,
    );
    let mut s = String::new();
    let _ = write!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{x0:.3} {y0:.3} {w:.3} {h:.3}\" width=\"{:.0}\" height=\"{:.0}\" style=\"background:#001023\">",
        w * 60.0,
        h * 60.0
    );
    s.push_str(
        "<g fill=\"none\" stroke=\"#3a7bd5\" stroke-width=\"0.02\" stroke-dasharray=\"0.08 0.05\">",
    );
    for l in &fp.lands {
        s.push_str(&match &l.mask {
            Some(m) => land_path(&l.opening(m), 0.0),
            None => land_path(l, l.mask_margin.unwrap_or(0.05)),
        });
    }
    s.push_str("</g><g fill=\"#c83434\">");
    for l in &fp.lands {
        s.push_str(&land_path(l, 0.0));
    }
    s.push_str("</g><g fill=\"#d9d9d9\" fill-opacity=\"0.45\">");
    for l in &fp.lands {
        match &l.paste {
            Some(openings) => {
                for a in openings {
                    s.push_str(&land_path(&l.opening(a), 0.0));
                }
            }
            None if l.drill.is_none() => s.push_str(&land_path(l, l.paste_margin)),
            None => {}
        }
    }
    s.push_str("</g><g fill=\"#000\">");
    for l in &fp.lands {
        if let Some(d) = l.drill {
            let _ = write!(
                s,
                "<circle cx=\"{:.4}\" cy=\"{:.4}\" r=\"{:.4}\"/>",
                l.center[0],
                -l.center[1],
                d / 2.0
            );
        }
    }
    // Unplated holes have no copper to show them: they get a rim.
    for h in &fp.holes {
        let _ = write!(
            s,
            "<circle cx=\"{:.4}\" cy=\"{:.4}\" r=\"{:.4}\" stroke=\"#9fb3c8\" stroke-width=\"0.03\"/>",
            h.at[0],
            -h.at[1],
            h.diameter / 2.0
        );
    }
    s.push_str("</g>");
    for d in &fp.draws {
        match d {
            Draw::Line { layer, a, b, width } => {
                let _ = write!(
                    s,
                    "<line x1=\"{:.4}\" y1=\"{:.4}\" x2=\"{:.4}\" y2=\"{:.4}\" stroke=\"{}\" stroke-width=\"{width}\" stroke-linecap=\"round\"/>",
                    a[0],
                    -a[1],
                    b[0],
                    -b[1],
                    color(*layer)
                );
            }
            Draw::Circle {
                layer,
                center,
                radius,
                width,
                filled,
            } => {
                let fill = if *filled { color(*layer) } else { "none" };
                let _ = write!(
                    s,
                    "<circle cx=\"{:.4}\" cy=\"{:.4}\" r=\"{radius:.4}\" fill=\"{fill}\" stroke=\"{}\" stroke-width=\"{width}\"/>",
                    center[0],
                    -center[1],
                    color(*layer)
                );
            }
            Draw::Polygon {
                layer,
                points,
                width,
            } => {
                let pts = points
                    .iter()
                    .map(|p| format!("{:.4},{:.4}", p[0], -p[1]))
                    .collect::<Vec<_>>()
                    .join(" ");
                let _ = write!(
                    s,
                    "<polygon points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width}\" stroke-linejoin=\"round\"/>",
                    color(*layer)
                );
            }
        }
    }
    s.push_str("<g font-family=\"sans-serif\" fill=\"#fff\" text-anchor=\"middle\" dominant-baseline=\"central\">");
    for l in &fp.lands {
        let size = (l.size[0].min(l.size[1]) * 0.55).clamp(0.08, 0.6);
        let _ = write!(
            s,
            "<text x=\"{:.4}\" y=\"{:.4}\" font-size=\"{size:.3}\">{}</text>",
            l.center[0],
            -l.center[1],
            escape(&l.number)
        );
    }
    let _ = write!(
        s,
        "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"0.5\" fill=\"#9fb3c8\">{}</text>",
        x0 + w / 2.0,
        y0 + 0.6,
        escape(&fp.name)
    );
    s.push_str("</g></svg>");
    s
}

fn escape(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
