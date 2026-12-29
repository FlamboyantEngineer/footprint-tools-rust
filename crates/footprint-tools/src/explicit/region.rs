//! Plane regions in integer nanometres, compared exactly.
//!
//! Coordinates stay within a few metres ([`super::limits`]), so cross products fit `i128` with
//! room to square them: every test below is exact, without a tolerance.

use ecad_model::geometry::{BBox, Contour, Coord, PathSegment, Point, Polygon};

/// How far a chord may stray from its curve.
const CHORD: f64 = 500.0;
/// Added to a required distance for each curved outline: the chord error and its rounding.
const CURVE_ALLOWANCE: Coord = 501;

/// A connected region with voids.
#[derive(Debug, Clone)]
pub(super) struct Region {
    /// The outline, then the voids.
    rings: Vec<Vec<Point>>,
    bounds: BBox,
    allowance: Coord,
}

impl Region {
    /// The region of one polygon, or why it is none.
    pub(super) fn new(polygon: &Polygon) -> Result<Self, &'static str> {
        let rings: Vec<Vec<Point>> = std::iter::once(&polygon.outline)
            .chain(&polygon.holes)
            .map(|c| c.flatten(CHORD))
            .collect();
        for (i, ring) in rings.iter().enumerate() {
            if ring.len() < 3 {
                return Err("a ring has collapsed");
            }
            if !simple(ring) {
                return Err("a ring crosses or touches itself");
            }
            let first = double(ring[0]);
            for (j, other) in rings[..i].iter().enumerate() {
                if edges(ring).any(|(a, b)| edges(other).any(|(c, d)| touch(a, b, c, d))) {
                    return Err("a void touches another ring");
                }
                // The outline holds every void; voids lie outside each other.
                let nested = locate(&[other], first) == Place::Inside
                    || (j > 0 && locate(&[ring], double(other[0])) == Place::Inside);
                if nested != (j == 0) {
                    return Err("a void lies outside the outline or in another void");
                }
            }
        }
        // Twice the area, without the voids.
        let area = |r: &Vec<Point>| {
            edges(r)
                .map(|(a, b)| cross(Point::ZERO, a, b))
                .sum::<i128>()
        };
        let voids: i128 = rings[1..].iter().map(|r| area(r).abs()).sum();
        if area(&rings[0]).abs() - voids < 2 {
            return Err("the region has no area");
        }
        let mut bounds = BBox::EMPTY;
        for p in &rings[0] {
            bounds.include(*p);
        }
        Ok(Self {
            rings,
            bounds,
            allowance: if curved(&polygon.outline) {
                CURVE_ALLOWANCE
            } else {
                0
            },
        })
    }

    /// The region without the voids that `closed` picks, by whether each holds a point.
    pub(super) fn filled(&self, closed: impl Fn(&dyn Fn(Point) -> bool) -> bool) -> Self {
        let (outline, voids) = self.rings.split_at(1);
        let left = voids.iter().filter(|void| {
            let holds = |p: Point| locate(&[void.as_slice()], double(p)) == Place::Inside;
            !closed(&holds)
        });
        Self {
            rings: outline.iter().chain(left).cloned().collect(),
            ..self.clone()
        }
    }

    /// Whether a point lies in one of its voids.
    pub(super) fn has_void_at(&self, p: Point) -> bool {
        let voids = self.rings.iter().skip(1);
        voids
            .map(|void| locate(&[void.as_slice()], double(p)))
            .any(|place| place == Place::Inside)
    }

    fn edges(&self) -> impl Iterator<Item = (Point, Point)> {
        self.rings.iter().flat_map(|r| edges(r))
    }

    fn locate(&self, p2: [i128; 2]) -> Place {
        locate(&self.rings, p2)
    }

    /// Whether `inner` lies in the region, at least `margin` from its edges. The same outline
    /// fits itself at zero margin.
    pub(super) fn contains(&self, inner: &Region, margin: Coord) -> bool {
        if margin == 0 && self.rings == inner.rings {
            return true;
        }
        let required = margin + self.allowance + inner.allowance;
        self.covers(inner)
            && (required == 0
                || self
                    .edges()
                    .all(|(a, b)| inner.edges().all(|(c, d)| apart(a, b, c, d, required))))
    }

    /// Whether every point of `inner` is in the region or on its edge.
    fn covers(&self, inner: &Region) -> bool {
        let (o, i) = (&self.bounds, &inner.bounds);
        if i.min.x < o.min.x || i.min.y < o.min.y || i.max.x > o.max.x || i.max.y > o.max.y {
            return false;
        }
        // The edges of `inner` stay in the region. An edge that crosses none of the region's
        // can only leave it at a vertex of the region on the edge: test between those.
        for (a, b) in inner.edges() {
            let mut stops = vec![a, b];
            for (c, d) in self.edges() {
                if !near(a, b, c, d, 1) {
                    continue;
                }
                if cut(a, b, c, d) {
                    return false;
                }
                if on(c, a, b) {
                    stops.push(c);
                }
            }
            stops.sort_by_key(|p| dot(a, b, *p));
            let outside =
                |w: &[Point]| w[0] != w[1] && self.locate(between(w[0], w[1])) == Place::Outside;
            if stops.windows(2).any(outside) {
                return false;
            }
        }
        // No void of the region lies in the inside of `inner`. Neither ring crosses the other,
        // so one point inside the void decides. Take it on a line between vertex heights.
        self.rings[1..].iter().all(|void| {
            let low = void.iter().map(|p| p.y).min().unwrap_or(0);
            let next = std::iter::once(void)
                .chain(&inner.rings)
                .flatten()
                .map(|p| p.y)
                .filter(|y| *y > low)
                .min()
                .unwrap_or(low);
            let y2 = i128::from(low) + i128::from(next);
            let crossings = |ring: &[Point]| -> Vec<[i128; 2]> {
                edges(ring)
                    .filter_map(|(a, b)| crossing(a, b, y2))
                    .collect()
            };
            let Some(left) = crossings(void).into_iter().min_by(order) else {
                return false;
            };
            let before = inner
                .rings
                .iter()
                .flat_map(|r| crossings(r))
                .filter(|x| order(x, &left).is_le())
                .count();
            before % 2 == 0
        })
    }

    /// Whether the regions do not meet and are at least `gap` (1 or more) apart.
    pub(super) fn clear(&self, other: &Region, gap: Coord) -> bool {
        let required = gap + self.allowance + other.allowance;
        let (a, b) = (&self.bounds, &other.bounds);
        if a.max.x + required <= b.min.x
            || b.max.x + required <= a.min.x
            || a.max.y + required <= b.min.y
            || b.max.y + required <= a.min.y
        {
            return true;
        }
        self.edges()
            .all(|(a, b)| other.edges().all(|(c, d)| apart(a, b, c, d, required)))
            && self.locate(double(other.rings[0][0])) == Place::Outside
            && other.locate(double(self.rings[0][0])) == Place::Outside
    }
}

fn curved(c: &Contour) -> bool {
    c.segments
        .iter()
        .any(|s| matches!(s, PathSegment::Arc { .. }))
}

fn edges(ring: &[Point]) -> impl Iterator<Item = (Point, Point)> {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(a, b)| (*a, *b))
}

/// Cross product of `a - o` and `b - o`: positive when `b` lies left of the ray to `a`.
fn cross(o: Point, a: Point, b: Point) -> i128 {
    let (a, b) = (a - o, b - o);
    i128::from(a.x) * i128::from(b.y) - i128::from(a.y) * i128::from(b.x)
}

fn dot(o: Point, a: Point, b: Point) -> i128 {
    let (a, b) = (a - o, b - o);
    i128::from(a.x) * i128::from(b.x) + i128::from(a.y) * i128::from(b.y)
}

/// Whether `p` lies on the segment, ends included.
fn on(p: Point, a: Point, b: Point) -> bool {
    let within = |p: Coord, a: Coord, b: Coord| (a.min(b)..=a.max(b)).contains(&p);
    within(p.x, a.x, b.x) && within(p.y, a.y, b.y) && cross(a, b, p) == 0
}

/// Whether the segments cross at a point inside both.
fn cut(a: Point, b: Point, c: Point, d: Point) -> bool {
    cross(a, b, c).signum() * cross(a, b, d).signum() < 0
        && cross(c, d, a).signum() * cross(c, d, b).signum() < 0
}

/// Whether the segments have a point in common.
fn touch(a: Point, b: Point, c: Point, d: Point) -> bool {
    near(a, b, c, d, 1)
        && (cut(a, b, c, d) || on(a, c, d) || on(b, c, d) || on(c, a, b) || on(d, a, b))
}

/// Whether the boxes of two segments are less than `gap` apart along both axes.
fn near(a: Point, b: Point, c: Point, d: Point, gap: Coord) -> bool {
    a.x.min(b.x) - c.x.max(d.x) < gap
        && c.x.min(d.x) - a.x.max(b.x) < gap
        && a.y.min(b.y) - c.y.max(d.y) < gap
        && c.y.min(d.y) - a.y.max(b.y) < gap
}

/// Whether two segments are at least `gap` (1 or more) apart.
fn apart(a: Point, b: Point, c: Point, d: Point, gap: Coord) -> bool {
    !near(a, b, c, d, gap)
        || (!touch(a, b, c, d)
            && far(a, c, d, gap)
            && far(b, c, d, gap)
            && far(c, a, b, gap)
            && far(d, a, b, gap))
}

/// Whether `p` is at least `gap` from the segment.
fn far(p: Point, a: Point, b: Point, gap: Coord) -> bool {
    let limit = i128::from(gap) * i128::from(gap);
    let (along, length) = (dot(a, b, p), dot(a, b, b));
    if along <= 0 {
        dot(a, p, p) >= limit
    } else if along >= length {
        dot(b, p, p) >= limit
    } else {
        let c = cross(a, b, p);
        c * c >= limit * length
    }
}

/// Whether a ring meets itself nowhere but at the ends of consecutive edges.
fn simple(ring: &[Point]) -> bool {
    let n = ring.len();
    let at = |i: usize| (ring[i], ring[(i + 1) % n]);
    (0..n).all(|i| {
        let (a, b) = at(i);
        // The next edge may not fold back.
        let c = at((i + 1) % n).1;
        !on(c, a, b)
            && !on(a, b, c)
            && (i + 2..n).all(|j| {
                let (c, d) = at(j);
                (j + 1) % n == i || !touch(a, b, c, d)
            })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Inside,
    Edge,
    Outside,
}

/// Twice a point, so that the middle of two points is one of these too.
fn double(p: Point) -> [i128; 2] {
    between(p, p)
}

fn between(a: Point, b: Point) -> [i128; 2] {
    [
        i128::from(a.x) + i128::from(b.x),
        i128::from(a.y) + i128::from(b.y),
    ]
}

/// Where a doubled point lies in rings that do not cross, voids inside the outline.
fn locate<R: AsRef<[Point]>>(rings: &[R], p: [i128; 2]) -> Place {
    let mut inside = false;
    for (a, b) in rings.iter().flat_map(|r| edges(r.as_ref())) {
        let ([ax, ay], [bx, by]) = (double(a), double(b));
        let side = (bx - ax) * (p[1] - ay) - (by - ay) * (p[0] - ax);
        let within = |p: i128, a: i128, b: i128| (a.min(b)..=a.max(b)).contains(&p);
        if side == 0 && within(p[0], ax, bx) && within(p[1], ay, by) {
            return Place::Edge;
        }
        // A ray to the right crosses an edge going up on its left, one going down on its right.
        if (ay > p[1]) != (by > p[1]) && (side > 0) == (by > ay) {
            inside = !inside;
        }
    }
    if inside {
        Place::Inside
    } else {
        Place::Outside
    }
}

/// Where an edge crosses the height `y2 / 2`, which no vertex has: x as a fraction with a
/// positive denominator.
fn crossing(a: Point, b: Point, y2: i128) -> Option<[i128; 2]> {
    let ([ax, ay], [bx, by]) = (double(a), double(b));
    if (ay > y2) == (by > y2) {
        return None;
    }
    let (n, d) = (ax * (by - ay) + (bx - ax) * (y2 - ay), by - ay);
    Some(if d < 0 { [-n, -d] } else { [n, d] })
}

fn order(a: &[i128; 2], b: &[i128; 2]) -> std::cmp::Ordering {
    (a[0] * b[1]).cmp(&(b[0] * a[1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(points: &[(Coord, Coord)]) -> Contour {
        let points: Vec<Point> = points.iter().map(|(x, y)| Point::new(*x, *y)).collect();
        Contour::from_points(&points)
    }

    fn square(x: Coord, y: Coord, half: Coord) -> Contour {
        ring(&[
            (x - half, y - half),
            (x + half, y - half),
            (x + half, y + half),
            (x - half, y + half),
        ])
    }

    fn region(outline: Contour, holes: Vec<Contour>) -> Result<Region, &'static str> {
        Region::new(&Polygon { outline, holes })
    }

    #[test]
    fn rings_must_be_simple_and_nested() {
        assert!(region(square(0, 0, 10), vec![square(0, 0, 3), square(6, 6, 2)]).is_ok());
        for (outline, holes) in [
            (ring(&[(0, 0), (10, 10), (10, 0), (0, 10)]), vec![]),
            (ring(&[(0, 0), (10, 0), (20, 0)]), vec![]),
            (ring(&[(0, 0), (10, 0), (10, 10), (10, -5)]), vec![]),
            // A ring that touches itself at a vertex.
            (
                ring(&[(0, 0), (4, 0), (2, 2), (4, 4), (0, 4), (2, 2)]),
                vec![],
            ),
            (square(0, 0, 10), vec![square(20, 0, 3)]),
            (square(0, 0, 10), vec![square(7, 0, 3)]),
            (square(0, 0, 10), vec![square(0, 0, 10)]),
            (square(0, 0, 10), vec![square(0, 0, 20)]),
            (square(0, 0, 10), vec![square(-3, 0, 3), square(3, 0, 3)]),
            (square(0, 0, 10), vec![square(0, 0, 5), square(0, 0, 2)]),
            (square(0, 0, 10), vec![square(0, 0, 2), square(0, 0, 5)]),
        ] {
            let text = format!("{outline:?} {holes:?}");
            assert!(region(outline, holes).is_err(), "{text}");
        }
    }

    #[test]
    fn containment_follows_notches_and_voids() {
        // A U: the space between its arms is outside.
        let u = ring(&[
            (0, 0),
            (30, 0),
            (30, 30),
            (20, 30),
            (20, 10),
            (10, 10),
            (10, 30),
            (0, 30),
        ]);
        let u = region(u, vec![]).unwrap();
        assert!(u.contains(&region(square(15, 5, 5), vec![]).unwrap(), 0));
        // Every vertex on the U, the middle not.
        let bridge = region(ring(&[(0, 10), (30, 10), (30, 30), (0, 30)]), vec![]).unwrap();
        assert!(!u.contains(&bridge, 0));
        let lid = region(ring(&[(10, 10), (20, 10), (20, 30), (10, 30)]), vec![]).unwrap();
        assert!(!u.contains(&lid, 0));
        assert!(!u.clear(&lid, 1));

        let frame = region(square(0, 0, 20), vec![square(0, 0, 8)]).unwrap();
        let plug = region(square(0, 0, 8), vec![]).unwrap();
        assert!(!frame.contains(&plug, 0), "fills the void");
        assert!(!frame.contains(&region(square(0, 0, 15), vec![]).unwrap(), 0));
        let ring_in = region(square(0, 0, 15), vec![square(0, 0, 8)]).unwrap();
        assert!(frame.contains(&ring_in, 0));
        assert!(!frame.contains(&ring_in, 1));
        let ring_in = region(square(0, 0, 15), vec![square(0, 0, 10)]).unwrap();
        assert!(frame.contains(&ring_in, 2));
        assert!(!frame.contains(&ring_in, 3));
        // In the void, apart from the frame.
        let island = region(square(0, 0, 3), vec![]).unwrap();
        assert!(frame.clear(&island, 5));
        assert!(!frame.clear(&island, 6));
    }

    #[test]
    fn separation_is_exact_along_and_between_the_axes() {
        let a = region(square(0, 0, 100), vec![]).unwrap();
        // 300 and 400 beyond the corner: 500 apart.
        let b = region(square(500, 600, 100), vec![]).unwrap();
        assert!(a.clear(&b, 500) && !a.clear(&b, 501));
        // At the largest coordinates.
        let big = 1_280_000_000;
        let a = region(square(-big, -big, 50_000_000), vec![]).unwrap();
        let b = region(square(-big + 100_000_001, -big, 50_000_000), vec![]).unwrap();
        assert!(a.clear(&b, 1) && !a.clear(&b, 2));
        // Round regions keep the allowance.
        let ball = |x| region(Contour::circle(Point::new(x, 0), 100_000), vec![]).unwrap();
        assert!(!ball(0).clear(&ball(250_000), 50_000));
        assert!(ball(0).clear(&ball(251_002), 50_000));
        assert!(ball(0).contains(&ball(0), 0));
    }
}
