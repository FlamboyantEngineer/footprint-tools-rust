//! Boxes around points, and rectangles in plan.

use std::array;
use std::borrow::Borrow;

use crate::plan::Ring;
use crate::solid::{P3, Solid};

/// The box around some boxes, lowest and highest corner. Without any it is turned inside out, from
/// infinity to minus infinity, and adds nothing to another box.
pub(crate) fn joined<const N: usize>(
    boxes: impl IntoIterator<Item = [[f64; N]; 2]>,
) -> [[f64; N]; 2] {
    let none = [[f64::INFINITY; N], [f64::NEG_INFINITY; N]];
    boxes.into_iter().fold(none, |[lo, hi], [a, b]| {
        [
            array::from_fn(|k| lo[k].min(a[k])),
            array::from_fn(|k| hi[k].max(b[k])),
        ]
    })
}

/// The box around some points, as [`joined`] gives that around boxes.
pub(crate) fn bounds<const N: usize>(
    points: impl IntoIterator<Item: Borrow<[f64; N]>>,
) -> [[f64; N]; 2] {
    joined(points.into_iter().map(|p| [*p.borrow(); 2]))
}

/// A rectangle in plan.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Area {
    pub lo: [f64; 2],
    pub hi: [f64; 2],
}

impl Area {
    pub fn about(at: [f64; 2], size: [f64; 2]) -> Self {
        Self {
            lo: [0, 1].map(|k| at[k] - size[k] / 2.0),
            hi: [0, 1].map(|k| at[k] + size[k] / 2.0),
        }
    }

    /// Between two corners in any order.
    pub fn between(p: [f64; 2], q: [f64; 2]) -> Self {
        let [lo, hi] = bounds([p, q]);
        Self { lo, hi }
    }

    /// Around some points, of which there has to be one.
    pub fn around<'a>(points: impl IntoIterator<Item = &'a [f64; 2]>) -> Option<Self> {
        let corners = points.into_iter().map(|p| Self { lo: *p, hi: *p });
        corners.reduce(Self::with)
    }

    /// What a box covers.
    pub fn under([x0, y0, _]: P3, [x1, y1, _]: P3) -> Self {
        Self {
            lo: [x0, y0],
            hi: [x1, y1],
        }
    }

    /// What the box around a solid covers.
    pub fn of(s: &Solid) -> Self {
        let (lo, hi) = s.bounds();
        Self::under(lo, hi)
    }

    /// Its outline, counter-clockwise.
    pub fn ring(self) -> Ring {
        let ([x0, y0], [x1, y1]) = (self.lo, self.hi);
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    pub fn grown(self, by: f64) -> Self {
        Self {
            lo: self.lo.map(|v| v - by),
            hi: self.hi.map(|v| v + by),
        }
    }

    pub fn within(self, o: Self) -> Self {
        Self {
            lo: [0, 1].map(|k| self.lo[k].max(o.lo[k])),
            hi: [0, 1].map(|k| self.hi[k].min(o.hi[k])),
        }
    }

    pub fn with(self, o: Self) -> Self {
        let [lo, hi] = joined([[self.lo, self.hi], [o.lo, o.hi]]);
        Self { lo, hi }
    }

    pub fn size(self) -> [f64; 2] {
        [0, 1].map(|k| self.hi[k] - self.lo[k])
    }

    pub fn center(self) -> [f64; 2] {
        [0, 1].map(|k| f64::midpoint(self.lo[k], self.hi[k]))
    }

    pub fn holds(self, o: Self) -> bool {
        (0..2).all(|k| self.lo[k] <= o.lo[k] + 1e-9 && o.hi[k] <= self.hi[k] + 1e-9)
    }

    pub fn meets(self, o: Self) -> bool {
        (0..2).all(|k| self.lo[k] < o.hi[k] && o.lo[k] < self.hi[k])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_around_nothing_adds_nothing() {
        let none = bounds::<3>([[0.0; 3]; 0]);
        assert_eq!(none, [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]]);
        let some = bounds([[1.0, 5.0, 2.0], [3.0, 4.0, 2.0]]);
        assert_eq!(some, [[1.0, 4.0, 2.0], [3.0, 5.0, 2.0]]);
        assert_eq!(joined([none, some, none]), some);
        assert!(Area::around(&[]).is_none());
    }

    #[test]
    fn two_corners_in_any_order_are_one_rectangle() {
        for (p, q) in [([1.0, 4.0], [3.0, 2.0]), ([3.0, 2.0], [1.0, 4.0])] {
            let area = Area::between(p, q);
            assert_eq!((area.lo, area.hi), ([1.0, 2.0], [3.0, 4.0]));
        }
    }
}
