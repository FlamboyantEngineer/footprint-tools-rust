//! File exports of the 3D model.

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
