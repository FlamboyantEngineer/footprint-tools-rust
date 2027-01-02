//! File exports: the 3D model as STEP, VRML, glTF and STL, and the footprint as an SVG drawing.
//!
//! Every writer takes what [`crate::generate`] made and returns the file's contents; none can
//! fail. Libraries for KiCad and Altium go through [`crate::ecad`].

pub mod glb;
pub mod step;
pub mod stl;
pub mod svg;
pub mod wrl;

/// IDs share one namespace per file. Keep the next suffix even if a later name
/// already has a number, so a long row of identical pin names takes linear time.
#[derive(Default)]
struct Names(std::collections::HashMap<String, usize>);

impl Names {
    fn unique(&mut self, base: String) -> String {
        let Some(mut n) = self.0.get(&base).copied() else {
            self.0.insert(base.clone(), 2);
            return base;
        };
        loop {
            let name = format!("{base}_{n}");
            n += 1;
            if let std::collections::hash_map::Entry::Vacant(slot) = self.0.entry(name.clone()) {
                slot.insert(2);
                self.0.insert(base, n);
                return name;
            }
        }
    }
}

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

#[cfg(test)]
mod tests {
    #[test]
    fn repeated_names_skip_reserved_suffixes() {
        let mut names = super::Names::default();
        let bases = ["pin", "pin_3", "pin", "pin", "pin_2", "pin"];
        assert_eq!(
            bases.map(|s| names.unique(s.to_owned())),
            ["pin", "pin_3", "pin_2", "pin_4", "pin_2_2", "pin_5"]
        );
    }
}
