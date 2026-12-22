//! File exports: the 3D model as STEP, VRML, glTF and STL, and the footprint as an SVG drawing.
//!
//! Every writer takes what [`crate::generate`] made and returns the file's contents; none can
//! fail. Libraries for KiCad and Altium go through [`crate::ecad`].

pub mod glb;
pub mod step;
pub mod stl;
pub mod svg;
pub mod wrl;

/// A file name stem safe on every file system.
pub fn safe_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+') {
                c
            } else {
                '_'
            }
        })
        .collect()
}
