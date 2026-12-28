// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pairs of surfaces whose crossing is a line, a circle or an ellipse.

use super::area::{Area, Borders, Side, TOUCH, joined};
use super::hits::{Thread, thread_and_thread};
use super::pieces::touch_point;
use super::{Crossing, Line, Touch};
use crate::{Curve, Frame, Segment, Surface};
use num::Vec3;
use std::f64::consts::PI;

/// Directions that differ by less than this are the same: 1e-7 mm on 100 mm.
const PARALLEL: f64 = 1e-9;
/// Axes and centres this close together are the same.
const TOGETHER: f64 = 1e-7;

/// Whole curves on which two whole surfaces cross or touch.
#[derive(Default, Debug)]
pub struct Known {
    pub lines: Vec<Curve>,
    pub touching: Vec<Curve>,
    /// Single places where they touch.
    pub points: Vec<Vec3>,
    /// They are the same surface.
    pub same: bool,
}

pub fn known(a: &Surface, b: &Surface) -> Option<Known> {
    match (a, b) {
        (Surface::Plane { frame: one }, Surface::Plane { frame: two }) => {
            return Some(planes(one, two));
        }
        (Surface::Cylinder { frame: one, radius: r }, Surface::Cylinder { frame: two, radius: s }) => {
            if one.z.cross(two.z).length() <= PARALLEL {
                let apart = across(two.origin - one.origin, one.z);
                if apart.length() > TOGETHER {
                    return Some(parallel_cylinders(one, *r, apart, *s));
                }
            } else if (r - s).abs() <= TOGETHER {
                return equal_cylinders(one, two, *r);
            }
        }
        (Surface::Plane { frame }, Surface::Cylinder { frame: axis, radius })
        | (Surface::Cylinder { frame: axis, radius }, Surface::Plane { frame }) => {
            if across(frame.z, axis.z).length() > PARALLEL {
                return Some(plane_and_cylinder(frame, axis, *radius));
            }
        }
        (Surface::Plane { frame }, Surface::Cone { frame: axis, radius, half_angle })
        | (Surface::Cone { frame: axis, radius, half_angle }, Surface::Plane { frame }) => {
            if across(frame.z, axis.z).length() > PARALLEL {
                return plane_and_cone(frame, axis, *radius, *half_angle);
            }
        }
        (Surface::Plane { frame }, Surface::Torus { frame: axis, major, minor })
        | (Surface::Torus { frame: axis, major, minor }, Surface::Plane { frame }) => {
            // The plane holds the axis: it cuts the tube at both sides
            let offset = (axis.origin - frame.origin).dot(frame.z);
            if frame.z.dot(axis.z).abs() <= PARALLEL && offset.abs() <= TOGETHER {
                let out = axis.z.cross(frame.z).unit()?;
                let origin = axis.origin - frame.z * offset;
                let circle = |out: Vec3| Curve::Circle {
                    frame: Frame { origin: origin + out * *major, x: out, y: axis.z, z: out.cross(axis.z) },
                    radius: *minor,
                };
                return Some(Known { lines: vec![circle(out), circle(-out)], ..Known::default() });
            }
        }
        _ => {}
    }
    around_one_axis(a, b)
}

/// The part of a vector at right angles to an axis.
fn across(way: Vec3, axis: Vec3) -> Vec3 {
    way - axis * way.dot(axis)
}

fn planes(one: &Frame, two: &Frame) -> Known {
    let line = one.z.cross(two.z);
    let offset = (two.origin - one.origin).dot(one.z);
    if line.length() <= PARALLEL {
        return Known { same: offset.abs() <= TOUCH, ..Known::default() };
    }
    // The point next to the middle of both origins
    let middle = (one.origin + two.origin) * 0.5;
    let (p, q) = ((one.origin - middle).dot(one.z), (two.origin - middle).dot(two.z));
    let origin = middle + (two.z.cross(line) * p + line.cross(one.z) * q) / line.dot(line);
    let Some(direction) = line.unit() else {
        return Known::default();
    };
    Known { lines: vec![Curve::Line { origin, direction }], ..Known::default() }
}

fn parallel_cylinders(one: &Frame, r: f64, apart: Vec3, s: f64) -> Known {
    let d = apart.length();
    let (x, y) = (apart / d, one.z.cross(apart / d));
    let line = |along: f64, beside: f64| Curve::Line { origin: one.origin + x * along + y * beside, direction: one.z };
    if (d - (r + s)).abs() <= TOUCH {
        return Known { touching: vec![line(r + (d - r - s) * 0.5, 0.0)], ..Known::default() };
    }
    if (d - (r - s).abs()).abs() <= TOUCH {
        return Known { touching: vec![line(if r > s { r } else { -r }, 0.0)], ..Known::default() };
    }
    if d > r + s || d < (r - s).abs() {
        return Known::default();
    }
    let along = (d * d + (r - s) * (r + s)) / (2.0 * d);
    let beside = ((r - along) * (r + along)).max(0.0).sqrt();
    Known { lines: vec![line(along, beside), line(along, -beside)], ..Known::default() }
}

/// Cylinders with one radius whose axes meet cross in two ellipses, which cross each other where the cylinders touch.
fn equal_cylinders(one: &Frame, two: &Frame, radius: f64) -> Option<Known> {
    let normal = one.z.cross(two.z);
    let sine = normal.length();
    let apart = two.origin - one.origin;
    if apart.dot(normal).abs() > TOGETHER * sine {
        return None;
    }
    let normal = normal / sine;
    // Where the axes meet
    let along = apart.cross(two.z).dot(normal) / sine;
    let origin = one.origin + one.z * along;
    let ellipse = |other: Vec3| {
        // In the plane that holds the normal and the middle of both axes
        let long = (one.z + other).unit()?;
        let half = one.z.dot(long);
        Some(Curve::Ellipse {
            frame: Frame { origin, x: long, y: normal, z: long.cross(normal) },
            major: radius / (1.0 - half * half).sqrt(),
            minor: radius,
        })
    };
    let lines = vec![ellipse(two.z)?, ellipse(-two.z)?];
    Some(Known { lines, points: vec![origin + normal * radius, origin - normal * radius], ..Known::default() })
}

fn plane_and_cylinder(plane: &Frame, axis: &Frame, radius: f64) -> Known {
    let slope = plane.z.dot(axis.z);
    let offset = (plane.origin - axis.origin).dot(plane.z);
    let out = across(plane.z, axis.z);
    if slope.abs() <= PARALLEL {
        // The plane runs along the axis
        let side = axis.z.cross(out);
        let line = |beside: f64| Curve::Line { origin: axis.origin + out * offset + side * beside, direction: axis.z };
        if (offset.abs() - radius).abs() <= TOUCH {
            return Known { touching: vec![line(0.0)], ..Known::default() };
        }
        if offset.abs() > radius {
            return Known::default();
        }
        let beside = ((radius - offset) * (radius + offset)).sqrt();
        return Known { lines: vec![line(beside), line(-beside)], ..Known::default() };
    }
    // The longer axis of the ellipse runs up the plane
    let origin = axis.origin + axis.z * (offset / slope);
    let long = axis.z - plane.z * slope;
    let (Some(x), Some(y)) = (long.unit(), plane.z.cross(long).unit()) else {
        return Known::default();
    };
    let frame = Frame { origin, x, y, z: plane.z };
    Known { lines: vec![Curve::Ellipse { frame, major: radius / slope.abs(), minor: radius }], ..Known::default() }
}

/// `None` where the crossing is a parabola or a hyperbola.
fn plane_and_cone(plane: &Frame, axis: &Frame, radius: f64, half_angle: f64) -> Option<Known> {
    let (tan, slope) = (half_angle.tan(), plane.z.dot(axis.z));
    let tip = axis.origin - axis.z * (radius / tan);
    let offset = (plane.origin - tip).dot(plane.z);
    let steepest = across(plane.z, axis.z).unit()?;
    let level = plane.z.cross(axis.z).unit()?;
    // The sine of the angle between the plane and the axis is |slope|. The plane holds lines of the cone when that is
    // at most the sine of the half angle.
    let (sine, cosine) = (half_angle.sin().abs(), half_angle.cos());
    let flat = (1.0 - slope * slope).max(0.0).sqrt();
    if offset.abs() <= TOUCH {
        if (slope.abs() - sine).abs() <= PARALLEL {
            let direction = (steepest * -slope + axis.z * flat).unit()?;
            return Some(Known { touching: vec![Curve::Line { origin: tip, direction }], ..Known::default() });
        }
        if slope.abs() > sine {
            return Some(Known { points: vec![tip], ..Known::default() });
        }
        // Lines at height 1 with x steepest + y level: x flat + slope = 0 and x² + y² = tan²
        let x = -slope / flat;
        let y = (tan * tan - x * x).max(0.0).sqrt();
        let line = |y: f64| Some(Curve::Line { origin: tip, direction: (axis.z + steepest * x + level * y).unit()? });
        return Some(Known { lines: vec![line(y)?, line(-y)?], points: vec![tip], ..Known::default() });
    }
    if slope.abs() <= sine + 1e-6 {
        return None;
    }
    // The ends of the longer axis: where the plane meets the two lines of the cone in the steepest plane
    let end = |side: f64| {
        let way = steepest * (side * tan) + axis.z;
        tip + way * (offset / way.dot(plane.z))
    };
    let (p, q) = (end(1.0), end(-1.0));
    let origin = (p + q) * 0.5;
    let x = (p - q).unit()?;
    let major = (p - q).length() * 0.5;
    // minor² = major² (slope² - sine²) / cosine²
    let minor = major * ((slope.abs() - sine) * (slope.abs() + sine)).sqrt() / cosine;
    let frame = Frame { origin, x, y: plane.z.cross(x), z: plane.z };
    Some(Known { lines: vec![Curve::Ellipse { frame, major, minor }], ..Known::default() })
}

/// The outline of a surface in a plane through its axis: `out` from the axis, `up` along it.
#[derive(Clone, Copy, Debug)]
enum Outline {
    /// out = start + slope * up
    Line {
        start: f64,
        slope: f64,
    },
    Circle {
        out: f64,
        up: f64,
        radius: f64,
    },
    Level {
        up: f64,
    },
}

/// Surfaces that turn around the same axis cross in circles around it.
fn around_one_axis(a: &Surface, b: &Surface) -> Option<Known> {
    let axis = |surface: &Surface| match surface {
        Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } | Surface::Torus { frame, .. } => Some(*frame),
        _ => None,
    };
    let centre = |surface: &Surface| match surface {
        Surface::Sphere { frame, .. } => Some(frame.origin),
        _ => None,
    };
    let frame = match (axis(a), axis(b)) {
        (Some(frame), _) | (None, Some(frame)) => frame,
        _ => match (a, b) {
            (Surface::Sphere { frame, .. }, Surface::Plane { frame: plane })
            | (Surface::Plane { frame: plane }, Surface::Sphere { frame, .. }) => {
                Frame { origin: frame.origin, ..*plane }
            }
            (Surface::Sphere { frame: one, .. }, Surface::Sphere { frame: two, .. }) => {
                if (two.origin - one.origin).length() <= TOGETHER {
                    *one
                } else {
                    Frame::around(one.origin, two.origin - one.origin)?
                }
            }
            _ => return None,
        },
    };
    let fits = |surface: &Surface| match surface {
        Surface::Plane { frame: plane } => across(plane.z, frame.z).length() <= PARALLEL,
        Surface::Spline(_) => false,
        surface => {
            let origin = centre(surface).or(axis(surface).map(|axis| axis.origin)).unwrap_or(frame.origin);
            let straight = axis(surface).is_none_or(|axis| axis.z.cross(frame.z).length() <= PARALLEL);
            straight && across(origin - frame.origin, frame.z).length() <= TOGETHER
        }
    };
    if !fits(a) || !fits(b) {
        return None;
    }
    let outline = |surface: &Surface| {
        let up = |p: Vec3| (p - frame.origin).dot(frame.z);
        Some(match surface {
            Surface::Plane { frame: plane } => Outline::Level { up: up(plane.origin) },
            Surface::Cylinder { radius, .. } => Outline::Line { start: *radius, slope: 0.0 },
            Surface::Cone { frame: own, radius, half_angle } => {
                let slope = half_angle.tan() * own.z.dot(frame.z).signum();
                Outline::Line { start: radius - slope * up(own.origin), slope }
            }
            Surface::Sphere { frame: own, radius } => Outline::Circle { out: 0.0, up: up(own.origin), radius: *radius },
            Surface::Torus { frame: own, major, minor } => {
                Outline::Circle { out: *major, up: up(own.origin), radius: *minor }
            }
            Surface::Spline(_) => return None,
        })
    };
    let (one, two) = (outline(a)?, outline(b)?);
    // Seen from the other side of the axis
    let mirrored = match two {
        Outline::Line { start, slope } => Some(Outline::Line { start: -start, slope: -slope }),
        Outline::Circle { out, up, radius } if out != 0.0 => Some(Outline::Circle { out: -out, up, radius }),
        _ => None,
    };
    let mut result = Known::default();
    let mut found: Vec<(f64, f64)> = Vec::new();
    for other in [Some(two), mirrored].into_iter().flatten() {
        let Some(places) = outlines(one, other) else {
            result.same = true;
            return Some(result);
        };
        for (out, up, touches) in places {
            let out = out.abs();
            if found.iter().any(|&(o, u)| (o - out).abs() + (u - up).abs() <= 2.0 * TOGETHER) {
                continue;
            }
            found.push((out, up));
            let origin = frame.origin + frame.z * up;
            let circle = Curve::Circle { frame: Frame { origin, ..frame }, radius: out };
            if out <= TOUCH {
                result.points.push(origin);
            } else if touches {
                result.touching.push(circle);
            } else {
                result.lines.push(circle);
            }
        }
    }
    Some(result)
}

/// Where two outlines meet: out, up, and whether they only touch there. `None` when they are the same.
fn outlines(one: Outline, two: Outline) -> Option<Vec<(f64, f64, bool)>> {
    use Outline::{Circle, Level, Line};
    Some(match (one, two) {
        (Level { up }, Level { up: other }) => {
            if (up - other).abs() <= TOUCH {
                return None;
            }
            Vec::new()
        }
        (Level { up }, Line { start, slope }) | (Line { start, slope }, Level { up }) => {
            vec![(start + slope * up, up, false)]
        }
        (Level { up: level }, Circle { out, up, radius }) | (Circle { out, up, radius }, Level { up: level }) => {
            let off = level - up;
            if (off.abs() - radius).abs() <= TOUCH {
                vec![(out, level, true)]
            } else if off.abs() > radius {
                Vec::new()
            } else {
                let beside = ((radius - off) * (radius + off)).sqrt();
                vec![(out + beside, level, false), (out - beside, level, false)]
            }
        }
        (Line { start: a, slope: k }, Line { start: b, slope: m }) => {
            if (k - m).abs() <= PARALLEL {
                if (a - b).abs() <= TOUCH {
                    return None;
                }
                return Some(Vec::new());
            }
            let up = (b - a) / (k - m);
            vec![(a + k * up, up, false)]
        }
        (Line { start, slope }, Circle { out, up, radius }) | (Circle { out, up, radius }, Line { start, slope }) => {
            // The foot of the centre on the line, whose direction is (slope, 1)
            let size = slope.hypot(1.0);
            let off = (out - start - slope * up) / size;
            let foot = (out - off / size, up + off * slope / size);
            if (off.abs() - radius).abs() <= TOUCH {
                vec![(foot.0, foot.1, true)]
            } else if off.abs() > radius {
                Vec::new()
            } else {
                let along = ((radius - off) * (radius + off)).sqrt() / size;
                vec![(foot.0 + slope * along, foot.1 + along, false), (foot.0 - slope * along, foot.1 - along, false)]
            }
        }
        (Circle { out: x, up: y, radius: r }, Circle { out: p, up: q, radius: s }) => {
            let (dx, dy) = (p - x, q - y);
            let d = dx.hypot(dy);
            if d <= TOGETHER && (r - s).abs() <= TOUCH {
                return None;
            }
            if d <= TOGETHER {
                return Some(Vec::new());
            }
            let (ex, ey) = (dx / d, dy / d);
            if (d - (r + s)).abs() <= TOUCH || (d - (r - s).abs()).abs() <= TOUCH {
                let reach = if d < r.max(s) && r < s { -r } else { r };
                return Some(vec![(x + ex * reach, y + ey * reach, true)]);
            }
            if d > r + s || d < (r - s).abs() {
                return Some(Vec::new());
            }
            let along = (d * d + (r - s) * (r + s)) / (2.0 * d);
            let beside = ((r - along) * (r + along)).sqrt();
            let (mx, my) = (x + ex * along, y + ey * along);
            vec![(mx - ey * beside, my + ex * beside, false), (mx + ey * beside, my - ex * beside, false)]
        }
    })
}

/// Cuts lines that are known as a whole with the borders of both areas.
pub fn cut_known(known: Known, a: &Area, b: &Area) -> Result<Crossing, &'static str> {
    let mut result = Crossing { lines: Vec::new(), touches: Vec::new(), unclear: Vec::new() };
    // Only the borders matter here, so that a side without end may have any window
    let anywhere = (Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, 1.0, 1.0));
    let (Some(side_a), Some(side_b)) = (a.side(Some(anywhere)), b.side(Some(anywhere))) else {
        return Err("a surface has no end");
    };
    let holds = |p: Vec3| {
        let inside = |area: &Area, side: &Side| {
            matches!(area.borders, Borders::None) && !matches!(area.surface, Surface::Spline(_))
                || side.holds(side.find(p), p)
        };
        inside(a, &side_a) && inside(b, &side_b)
    };
    let edges: Vec<&Segment> = side_a.edges.iter().chain(&side_b.edges).collect();
    if known.same {
        let mut points: Vec<Vec3> = edges.iter().map(|edge| edge.curve.point((edge.start + edge.end) * 0.5)).collect();
        points.retain(|&p| holds(p));
        if edges.is_empty() || !points.is_empty() {
            result.touches.push(Touch::Area { points });
        }
        return Ok(result);
    }
    let threads: Vec<Thread> = edges.iter().map(|edge| Thread::new(edge)).collect();
    let around = threads.iter().map(|thread| thread.bounds()).reduce(joined);
    let pieces = |curve: &Curve| -> Result<Vec<(Segment, bool)>, &'static str> {
        let whole = match (curve, around) {
            (Curve::Line { .. }, None) => {
                Segment { curve: curve.clone(), start: f64::NEG_INFINITY, end: f64::INFINITY }
            }
            (Curve::Line { origin, direction }, Some((low, high))) => {
                let middle = ((low + high) * 0.5 - *origin).dot(*direction);
                let far = (high - low).length() * 0.5 + 1.0;
                Segment { curve: curve.clone(), start: middle - far, end: middle + far }
            }
            _ => Segment { curve: curve.clone(), start: -PI, end: PI },
        };
        let mut cuts: Vec<f64> = Vec::new();
        if !threads.is_empty() {
            let thread = Thread::new(&whole);
            for edge in &threads {
                let common = thread_and_thread(&thread, edge)?;
                cuts.extend(common.places.iter().map(|place| place.t));
                cuts.extend(common.along.iter().flat_map(|&(from, to)| [from, to]));
            }
        }
        // The lines cross each other where the surfaces touch
        let on_curve = known.points.iter().map(|&p| (p, curve.nearest(p)));
        cuts.extend(on_curve.filter(|&(p, t)| (curve.point(t) - p).length() <= 10.0 * TOUCH).map(|(_, t)| t));
        cuts.sort_by(f64::total_cmp);
        let speed = curve.derivatives(0.0)[1].length().max(curve.derivatives(PI / 2.0)[1].length());
        cuts.dedup_by(|b, a| (*b - *a) * speed <= 2.0 * TOUCH);
        let turns = curve.period().is_some();
        if turns && cuts.len() > 1 && (cuts[0] + 2.0 * PI - cuts[cuts.len() - 1]) * speed <= 2.0 * TOUCH {
            cuts.pop();
        }
        let mut ends = cuts;
        match (turns, ends.first().copied()) {
            (true, None) => ends = vec![-PI, PI],
            (true, Some(first)) => ends.push(first + 2.0 * PI),
            (false, _) => {
                ends.insert(0, whole.start);
                ends.push(whole.end);
            }
        }
        let mut result = Vec::new();
        for pair in ends.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let middle = match (start.is_finite(), end.is_finite()) {
                (true, true) => (start + end) * 0.5,
                (true, false) => start + 1.0,
                (false, true) => end - 1.0,
                (false, false) => 0.0,
            };
            if end > start && holds(curve.point(middle)) {
                let closed = turns && end - start >= 2.0 * PI * (1.0 - 1e-12);
                result.push((Segment { curve: curve.clone(), start, end }, closed));
            }
        }
        Ok(result)
    };
    for curve in &known.lines {
        for (segment, closed) in pieces(curve)? {
            let at = |t: f64| {
                let p = segment.curve.point(t);
                let normal = |surface: &Surface| {
                    let foot = surface.nearest(p);
                    surface.normal(foot.u, foot.v)
                };
                Some(normal(&a.surface)?.cross(normal(&b.surface)?))
            };
            let finite = |t: f64| t.clamp(-1e3, 1e3);
            let (from, to) = (finite(segment.start), finite(segment.end));
            let places = (1..8).map(|i| from + (to - from) * i as f64 / 8.0);
            let least = places.filter_map(&at).map(|line| line.length()).fold(1.0, f64::min);
            let middle = (from + to) * 0.5;
            let along = at(middle).unwrap_or(Vec3::ZERO).dot(segment.curve.derivatives(middle)[1]);
            let segment = if along < 0.0 { segment.reversed() } else { segment };
            result.lines.push(Line { segment, closed, exact: true, on: Vec::new(), least_angle: least.asin() });
        }
    }
    for curve in &known.touching {
        for (segment, closed) in pieces(curve)? {
            result.touches.push(Touch::Curve { segment, closed, exact: true });
        }
    }
    for &p in known.points.iter().filter(|&&p| holds(p)) {
        touch_point(&mut result.touches, p);
    }
    Ok(result)
}
