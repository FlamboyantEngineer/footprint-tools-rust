//! The built-in outlines, for tests of every one.

use footprint_tools::jedec;

/// Runs `check` on every outline, on all processors.
#[allow(dead_code, reason = "each test file uses one of the two")]
pub fn each_outline(check: impl Fn(&jedec::Outline) + Sync) {
    each(jedec::outlines(), check);
}

/// Runs `check` on all of them, on all processors.
pub fn each<T: Sync>(all: &[T], check: impl Fn(&T) + Sync) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(2, usize::from);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(o) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    check(o);
                }
            });
        }
    });
}
