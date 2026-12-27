//! File exports: the 3D model as STEP, VRML, glTF and STL, and the footprint as an SVG drawing.
//!
//! Every writer takes what [`crate::generate`] made and returns the file's contents; none can
//! fail. Libraries for KiCad and Altium go through [`crate::ecad`].

pub mod glb;
pub mod step;
pub mod stl;
pub mod svg;
pub mod wrl;

/// `name` as the name of a file on every system, and of a footprint in a library that keeps each in a
/// file: without the blanks around it, and with `_` for each control character and each of
/// `/ \ : * ? " < > |`, and for a blank name. The rule is that of `kicad_tools::library::safe_name`.
///
/// ```
/// use footprint_tools::export::safe_name;
///
/// assert_eq!(safe_name("电阻 0402 (1005)"), "电阻 0402 (1005)");
/// assert_eq!(safe_name("SOIC-8/N"), "SOIC-8_N");
/// ```
pub fn safe_name(name: &str) -> String {
    let refused = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
    let name = name.trim();
    if name.is_empty() {
        return "_".to_owned();
    }
    name.replace(refused, "_")
}
