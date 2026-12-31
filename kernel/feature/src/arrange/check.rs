// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The check of a finished layout, on the exact curves.

use super::outline::Outline;
use super::{Layout, Nesting, Part, Plate, moved_borders};
use area2d::Border;
use geom::curve_tools::{Shape, near};
use geom::{Curve, Segment};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// How much nearer than the gap two exact outlines may be, in millimetres: the rounding of the search.
const SLACK: f64 = 1e-6;
/// Borders nearer than this may touch; then the area that the two have in common decides.
const CLOSE: f64 = 5e-3;
/// Chords for the test of a point lie this near to their curves.
const FINE: f64 = 1e-3;

/// Two areas this small count as none, in square millimetres for each millimetre of border.
const SLIVER: f64 = 1e-5;

/// An outline where it lies, with what the tests need.
struct Lying {
    borders: Vec<Border>,
    boxes: Vec<(Vec2, Vec2)>,
    /// One box around all of it.
    low: Vec2,
    high: Vec2,
    polygons: Vec<Vec<Vec2>>,
    length: f64,
}

impl Lying {
    fn new(borders: Vec<Border>) -> Result<Lying> {
        let outline = Outline { borders, size: 0.0 };
        let polygons = outline.polygons(FINE, &[])?;
        let mut boxes = Vec::new();
        let (mut low, mut high) = (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN));
        let mut length = 0.0;
        for (_, segment) in outline.borders.iter().flatten() {
            let (a, b) = box_of(segment);
            (low, high) = (Vec2::new(low.x.min(a.x), low.y.min(a.y)), Vec2::new(high.x.max(b.x), high.y.max(b.y)));
            boxes.push((a, b));
        }
        for ring in &polygons {
            length += (0..ring.len()).map(|i| (ring[(i + 1) % ring.len()] - ring[i]).length()).sum::<f64>();
        }
        Ok(Lying { borders: outline.borders, boxes, low, high, polygons, length })
    }

    /// Whether a point lies in the material, by the crossings of a ray.
    fn holds(&self, p: Vec2) -> bool {
        let mut odd = false;
        for ring in &self.polygons {
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * ((p.y - a.y) / (b.y - a.y)) {
                    odd = !odd;
                }
            }
        }
        odd
    }

    /// A corner of each border, in the order of the borders.
    fn samples(&self) -> impl Iterator<Item = Vec2> {
        self.polygons.iter().filter_map(|ring| ring.first().copied())
    }
}

/// A box around a segment: exact for lines, a little wide for the rest.
fn box_of(segment: &Segment) -> (Vec2, Vec2) {
    let points: Vec<Vec3> = match &segment.curve {
        Curve::Line { .. } => vec![segment.start_point(), segment.end_point()],
        Curve::Circle { frame, radius: major } | Curve::Ellipse { frame, major, .. } => {
            let r = Vec3::new(*major, *major, 0.0);
            vec![frame.origin - r, frame.origin + r]
        }
        Curve::Spline(spline) => spline.points.clone(),
    };
    points.iter().fold((Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN)), |(l, h), p| {
        (Vec2::new(l.x.min(p.x), l.y.min(p.y)), Vec2::new(h.x.max(p.x), h.y.max(p.y)))
    })
}

fn apart(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> f64 {
    let dx = (a.0.x - b.1.x).max(b.0.x - a.1.x).max(0.0);
    let dy = (a.0.y - b.1.y).max(b.0.y - a.1.y).max(0.0);
    dx.hypot(dy)
}

/// The angle of a circle's point, between the ends of the arc or not.
fn on_arc(segment: &Segment, p: Vec3) -> bool {
    let t = segment.curve.nearest(p);
    let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
    let t = low + (t - low).rem_euclid(TAU);
    t <= high + 1e-12 || t >= low + TAU - 1e-12
}

/// From a point to a segment.
fn from_point(segment: &Segment, p: Vec3) -> f64 {
    (segment.curve.point(segment.nearest(p)) - p).length()
}

/// The smallest distance between two flat segments. Lines and circular arcs by their formulas, the rest by
/// `geom::curve_tools::near`.
fn segments(a: &Segment, b: &Segment) -> Result<f64> {
    let ends = [a.start_point(), a.end_point()]
        .iter()
        .map(|p| from_point(b, *p))
        .chain([b.start_point(), b.end_point()].iter().map(|p| from_point(a, *p)))
        .fold(f64::INFINITY, f64::min);
    let flat = |v: Vec3| Vec2::new(v.x, v.y);
    let inner = match (&a.curve, &b.curve) {
        (Curve::Line { .. }, Curve::Line { .. }) => {
            let (p, u) = (flat(a.start_point()), flat(a.end_point()) - flat(a.start_point()));
            let (q, v) = (flat(b.start_point()), flat(b.end_point()) - flat(b.start_point()));
            let across = u.cross(v);
            let t = (q - p).cross(v) / across;
            let w = (q - p).cross(u) / across;
            if across != 0.0 && (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&w) { 0.0 } else { f64::INFINITY }
        }
        (Curve::Line { .. }, Curve::Circle { frame, radius }) => line_arc(a, b, flat(frame.origin), *radius),
        (Curve::Circle { frame, radius }, Curve::Line { .. }) => line_arc(b, a, flat(frame.origin), *radius),
        (Curve::Circle { frame, radius }, Curve::Circle { frame: other, radius: second }) => {
            arc_arc(a, b, (flat(frame.origin), *radius), (flat(other.origin), *second))
        }
        _ => {
            let found = near(Shape::Curve(a), Shape::Curve(b))?;
            found.nearest().map_or(f64::INFINITY, |spot| spot.distance)
        }
    };
    Ok(ends.min(inner))
}

fn line_arc(line: &Segment, arc: &Segment, centre: Vec2, radius: f64) -> f64 {
    let flat = |v: Vec3| Vec2::new(v.x, v.y);
    let (p, u) = (flat(line.start_point()), flat(line.end_point()) - flat(line.start_point()));
    let length = u.dot(u);
    let foot = (centre - p).dot(u) / length;
    let off = (p + u * foot - centre).length();
    let point = |v: Vec2| Vec3::new(v.x, v.y, 0.0);
    if off <= radius {
        // The line crosses the circle: does it do so within both pieces?
        let half = ((radius * radius - off * off) / length).sqrt();
        let meets =
            [foot - half, foot + half].iter().any(|&t| (0.0..=1.0).contains(&t) && on_arc(arc, point(p + u * t)));
        if meets { 0.0 } else { f64::INFINITY }
    } else {
        let near = centre + (p + u * foot - centre) * (radius / off);
        if (0.0..=1.0).contains(&foot) && on_arc(arc, point(near)) { off - radius } else { f64::INFINITY }
    }
}

fn arc_arc(a: &Segment, b: &Segment, one: (Vec2, f64), two: (Vec2, f64)) -> f64 {
    let way = two.0 - one.0;
    let d = way.length();
    if d < 1e-12 {
        // Around the same centre the arcs keep the difference of the radii wherever their angles meet.
        let at = |s: &Segment, t: f64| s.curve.point(t);
        let meet = [a.start, a.end, (a.start + a.end) / 2.0].iter().any(|&t| on_arc(b, at(a, t)))
            || [b.start, b.end].iter().any(|&t| on_arc(a, at(b, t)));
        return if meet { (one.1 - two.1).abs() } else { f64::INFINITY };
    }
    let u = way * (1.0 / d);
    let point = |v: Vec2| Vec3::new(v.x, v.y, 0.0);
    let mut least = f64::INFINITY;
    // Where the circles cross.
    let along = (d * d + one.1 * one.1 - two.1 * two.1) / (2.0 * d);
    let square = one.1 * one.1 - along * along;
    if square >= 0.0 {
        let side = Vec2::new(-u.y, u.x) * square.sqrt();
        for p in [one.0 + u * along + side, one.0 + u * along - side] {
            if on_arc(a, point(p)) && on_arc(b, point(p)) {
                return 0.0;
            }
        }
    }
    // Where the way between them runs through both centres.
    for i in [one.1, -one.1] {
        for j in [two.1, -two.1] {
            let (p, q) = (one.0 + u * i, two.0 + u * j);
            if on_arc(a, point(p)) && on_arc(b, point(q)) {
                least = least.min((p - q).length());
            }
        }
    }
    least
}

/// The smallest distance between the borders, as far as it is below `limit`, and `limit` otherwise.
fn borders(a: &Lying, b: &Lying, limit: f64) -> Result<f64> {
    let mut least = limit;
    for ((_, one), &first) in a.borders.iter().flatten().zip(&a.boxes) {
        if apart(first, (b.low, b.high)) >= least {
            continue;
        }
        for ((_, two), &second) in b.borders.iter().flatten().zip(&b.boxes) {
            if apart(first, second) < least {
                least = least.min(segments(one, two)?);
            }
        }
    }
    Ok(least)
}

/// The area of all that two groups of borders give.
fn size_of(areas: &[area2d::Area]) -> f64 {
    areas.iter().map(|a| a.size).sum()
}

/// The smallest distance between two areas in the plane, each given by its borders (the outer one first, as
/// `area2d::Area` has them): 0 when their borders meet or one lies in the other.
pub fn clearance(a: &[Border], b: &[Border]) -> Result<f64> {
    let (a, b) = (Lying::new(a.to_vec())?, Lying::new(b.to_vec())?);
    let least = borders(&a, &b, f64::INFINITY)?;
    let inside = a.samples().any(|p| b.holds(p)) || b.samples().any(|p| a.holds(p));
    // So near to a border the chords do not tell on which side a corner lies; the common area does.
    let inside = if least > CLOSE {
        inside
    } else {
        size_of(&area2d::common(&a.borders, &b.borders)?) > SLIVER * a.length.min(b.length)
    };
    Ok(if inside { 0.0 } else { least })
}

/// Checks on the exact curves that a layout is sound: every two parts on a plate are at least the gap apart, within
/// 0.000001 mm, and no part lies in the material of another; every part is at least the margin from the border of its
/// plate and from its holes, and inside it. Borders that are nearer than 0.005 mm (with a gap or margin of 0) are
/// decided by the area that the two have in common, computed by `area2d::common` and `area2d::cut`: at most 0.00001
/// mm² for each millimetre of border. Errors are `Broken`.
pub fn check_layout(parts: &[Part], plates: &[Plate], nesting: &Nesting, layout: &Layout) -> Result<()> {
    let outlines: Vec<Outline> = parts.iter().map(|p| Outline::new(&p.outline)).collect::<Result<_>>()?;
    let grounds: Vec<Lying> =
        plates.iter().map(|p| Lying::new(Outline::new(&p.outline)?.borders)).collect::<Result<_>>()?;
    let mut lying = Vec::with_capacity(layout.placed.len());
    for placed in &layout.placed {
        let outline = outlines.get(placed.part).ok_or_else(|| Error::argument("a part that was not given"))?;
        lying.push(Lying::new(moved_borders(&outline.borders, &placed.matrix)?)?);
    }
    let name = |i: usize| format!("copy {} of part {}", layout.placed[i].copy, layout.placed[i].part);
    for (i, one) in lying.iter().enumerate() {
        let plate = layout.placed[i].plate;
        let used = layout.plates.get(plate).ok_or_else(|| Error::argument("a plate that was not opened"))?;
        let ground = grounds.get(used.kind).ok_or_else(|| Error::argument("a plate that was not given"))?;
        let margin = nesting.margin;
        let least = borders(one, ground, margin.max(CLOSE))?;
        if least < margin - SLACK {
            return Err(Error::broken(format!("{} is {least} mm from the border of its plate", name(i))));
        }
        let outside = if least < CLOSE {
            size_of(&area2d::cut(&one.borders, &ground.borders)?) > SLIVER * one.length
        } else {
            !one.samples().take(1).all(|p| ground.holds(p))
                // A hole of the plate that lies inside the outer border of a part.
                || ground.samples().skip(1).any(|p| one.holds(p))
        };
        if outside {
            return Err(Error::broken(format!("{} leaves its plate", name(i))));
        }
        for (j, two) in lying.iter().enumerate().skip(i + 1) {
            let gap = nesting.gap;
            if layout.placed[j].plate != plate || apart((one.low, one.high), (two.low, two.high)) > gap.max(CLOSE) {
                continue;
            }
            let least = borders(one, two, gap.max(CLOSE))?;
            if least < gap - SLACK {
                return Err(Error::broken(format!("{} and {} are {least} mm apart", name(i), name(j))));
            }
            let overlap = if least < CLOSE {
                size_of(&area2d::common(&one.borders, &two.borders)?) > SLIVER * one.length.min(two.length)
            } else {
                one.samples().take(1).any(|p| two.holds(p)) || two.samples().take(1).any(|p| one.holds(p))
            };
            if overlap {
                return Err(Error::broken(format!("{} and {} lie on each other", name(i), name(j))));
            }
        }
    }
    Ok(())
}
