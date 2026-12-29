//! VRML shape names when many leads share one pad number (FP-FILE-1.4).

use std::collections::HashSet;

use footprint_tools::Model;
use footprint_tools::export::wrl;
use footprint_tools::solid::{Material, Solid};

fn model(names: impl Iterator<Item = String>) -> Model {
    Model {
        solids: names
            .map(|n| Solid::cuboid(&n, [0.5; 4], Material::Metal, [0.0; 3], [1.0; 3]))
            .collect(),
        markings: Vec::new(),
    }
}

fn names(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|l| l.strip_prefix("DEF ")?.split(' ').next())
        .collect()
}

#[test]
fn repeated_names_count_up_past_real_ones() {
    let m = model(
        ["pin_1", "pin_1_2", "pin_1", "pin_1", "pin_1_2"]
            .map(str::to_owned)
            .into_iter(),
    );
    let text = wrl::write(&m);
    assert_eq!(
        names(&text),
        ["pin_1", "pin_1_2", "pin_1_3", "pin_1_4", "pin_1_2_2"]
    );
}

/// The time grows with the number of solids, not with its square: the 30 000 of one name take
/// about as long as 30 000 of different names.
#[test]
fn thousands_of_one_name_are_quick() {
    const N: usize = 30_000;
    let time = |m: &Model| {
        let t = std::time::Instant::now();
        let text = wrl::write(m);
        let took = t.elapsed();
        assert_eq!(names(&text).into_iter().collect::<HashSet<_>>().len(), N);
        took
    };
    let different = time(&model((0..N).map(|k| format!("pin_{k}"))));
    let one = time(&model((0..N).map(|_| "pin_1".to_owned())));
    assert!(
        one < different * 5 + std::time::Duration::from_secs(2),
        "{one:?} against {different:?}"
    );
}
