// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::area::net;
use super::*;
use crate::{Frame, Surface};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub(super) fn frame(origin: Vec3, z: Vec3) -> Frame {
    Frame::around(origin, z).unwrap()
}

pub(super) fn plane(origin: Vec3, z: Vec3) -> Surface {
    Surface::Plane { frame: frame(origin, z) }
}

pub(super) fn cylinder(origin: Vec3, z: Vec3, radius: f64) -> Surface {
    Surface::Cylinder { frame: frame(origin, z), radius }
}

pub(super) fn cone(origin: Vec3, z: Vec3, radius: f64, half_angle: f64) -> Surface {
    Surface::Cone { frame: frame(origin, z), radius, half_angle }
}

pub(super) fn sphere(origin: Vec3, radius: f64) -> Surface {
    Surface::Sphere { frame: frame(origin, v(0.3, -0.5, 1.0)), radius }
}

pub(super) fn torus(origin: Vec3, z: Vec3, major: f64, minor: f64) -> Surface {
    Surface::Torus { frame: frame(origin, z), major, minor }
}

pub(super) fn window(surface: Surface, window: [f64; 4]) -> Area {
    Area { surface, borders: Borders::Window(window) }
}

/// The same piece of the surface as a spline.
pub(super) fn as_spline(surface: &Surface, window: [f64; 4]) -> Area {
    Area::whole(Surface::Spline(net(surface, window).into()))
}

pub(super) fn off(surface: &Surface, p: Vec3) -> f64 {
    surface.nearest(p).distance.abs()
}

/// Every line lies on both surfaces and in both areas and runs the right way.
pub(super) fn sound(a: &Area, b: &Area, crossing: &Crossing, tolerance: f64) {
    for (index, line) in crossing.lines.iter().enumerate() {
        let segment = &line.segment;
        let (from, to) = (segment.start.clamp(-100.0, 100.0), segment.end.clamp(-100.0, 100.0));
        for i in 0..=200 {
            let t = from + (to - from) * i as f64 / 200.0;
            let p = segment.curve.point(t);
            let worst = off(&a.surface, p).max(off(&b.surface, p));
            assert!(worst <= tolerance, "line {index} is {worst:e} off at {t}: {p:?}");
            if i % 20 == 10 {
                let foot = (a.surface.nearest(p), b.surface.nearest(p));
                let (Some(na), Some(nb)) = (a.surface.normal(foot.0.u, foot.0.v), b.surface.normal(foot.1.u, foot.1.v))
                else {
                    continue;
                };
                let way = segment.curve.derivatives(t)[1] * (to - from).signum();
                let line = na.cross(nb);
                if line.length() > 1e-2 {
                    assert!(
                        line.dot(way) > 0.9 * line.length() * way.length(),
                        "line {index} runs the wrong way at {t}"
                    );
                }
            }
        }
        if line.closed {
            assert!((segment.start_point() - segment.end_point()).length() < 1e-9);
        }
        for on in &line.on {
            for p in [segment.curve.point(on.t), a.surface.point(on.a.0, on.a.1), b.surface.point(on.b.0, on.b.1)] {
                assert!((p - on.point).length() < 1e-9, "{:e} {on:?} {:?}", (p - on.point).length(), line.on.len());
            }
        }
    }
}

/// How far a point is from the nearest line.
pub(super) fn from_lines(crossing: &Crossing, p: Vec3) -> f64 {
    let far = |line: &Line| {
        let Segment { curve, start, end } = &line.segment;
        let (low, high) = (start.min(*end), start.max(*end));
        let mut best = curve.point(low.max(-1e3)).min_distance(curve.point(high.min(1e3)), p);
        let t = curve.nearest(p);
        let t = curve.period().map_or(t, |period| t + ((low - t) / period).ceil() * period);
        if t >= low && t <= high {
            best = best.min((curve.point(t) - p).length());
        }
        best
    };
    crossing.lines.iter().map(far).fold(f64::INFINITY, f64::min)
}

trait MinDistance {
    fn min_distance(self, other: Vec3, p: Vec3) -> f64;
}

impl MinDistance for Vec3 {
    fn min_distance(self, other: Vec3, p: Vec3) -> f64 {
        (self - p).length().min((other - p).length())
    }
}

/// Walks over A along `steps` lines each way, finds by halving where B's side changes, and asks for a line there.
/// `side` is positive in front of B. Returns how many places it found.
pub(super) fn complete(
    a: &Surface,
    [u0, u1, v0, v1]: [f64; 4],
    b: &Area,
    crossing: &Crossing,
    steps: usize,
    tolerance: f64,
) -> usize {
    let mut count = 0;
    let at = |i: usize, j: f64, turned: bool| {
        let (s, t) = ((i as f64 + 0.37) / steps as f64, j);
        let (s, t) = if turned { (t, s) } else { (s, t) };
        a.point(u0 + (u1 - u0) * s, v0 + (v1 - v0) * t)
    };
    for turned in [false, true] {
        for i in 0..steps {
            let side = |j: f64| b.surface.nearest(at(i, j, turned)).distance;
            let fine = 4 * steps;
            let mut last = side(0.0);
            for j in 1..=fine {
                let (mut low, mut high) = ((j - 1) as f64 / fine as f64, j as f64 / fine as f64);
                let next = side(high);
                if last * next < 0.0 && (last - next).abs() < 1.0 {
                    let below = last < 0.0;
                    for _ in 0..60 {
                        let middle = (low + high) * 0.5;
                        if (side(middle) < 0.0) == below { low = middle } else { high = middle }
                    }
                    let p = at(i, low, turned);
                    let foot = b.surface.nearest(p);
                    // A change of side beside the border of B is none
                    if foot.distance.abs() < 1e-9 {
                        let far = from_lines(crossing, p);
                        assert!(far <= tolerance, "a line is missing at {p:?}, the next one is {far} away");
                        count += 1;
                    }
                }
                last = next;
            }
        }
    }
    count
}

pub(super) fn cross(a: &Area, b: &Area, tolerance: f64) -> Crossing {
    let crossing = surfaces(a, b, tolerance).unwrap();
    sound(a, b, &crossing, tolerance);
    assert_eq!(crossing, surfaces(a, b, tolerance).unwrap(), "not the same bits");
    crossing
}

pub(super) fn points(crossing: &Crossing) -> Vec<Vec3> {
    let point = |touch: &Touch| {
        if let Touch::Point(p) = touch { Some(*p) } else { None }
    };
    crossing.touches.iter().filter_map(point).collect()
}

pub(super) fn length(segment: &Segment) -> f64 {
    let spline = segment.to_spline();
    let (from, to) = spline.domain();
    spline.length(from, to)
}

/// Known pairs, with the number of lines and of touches.
pub(super) fn known_pairs() -> Vec<(Surface, Surface, usize, usize)> {
    let o = v(1.0, 2.0, -0.5);
    let z = v(0.2, -0.3, 1.0).unit().unwrap();
    let (x, _) = {
        let frame = frame(o, z);
        (frame.x, frame.y)
    };
    let tilted = (z + x * 0.4).unit().unwrap();
    let flat = (x + z * 0.1).unit().unwrap();
    vec![
        (plane(o, z), plane(v(3.0, 0.0, 1.0), x), 1, 0),
        (plane(o, z), plane(o + z, z), 0, 0),
        (plane(o, z), plane(o + x, -z), 0, 1),
        (plane(o, z), cylinder(o + z, z, 2.0), 1, 0),
        (plane(o, tilted), cylinder(o + z, z, 2.0), 1, 0),
        (plane(o, x), cylinder(o + x * 0.5, z, 2.0), 2, 0),
        (plane(o, x), cylinder(o + x * 2.0, z, 2.0), 0, 1),
        (plane(o, x), cylinder(o + x * 2.1, z, 2.0), 0, 0),
        (plane(o, z), sphere(o + z * 0.5 + x, 2.0), 1, 0),
        (plane(o, z), sphere(o + z * 2.0 + x, 2.0), 0, 1),
        (plane(o, z), cone(o + z * 3.0, z, 2.0, 0.5), 1, 0),
        (plane(o, z), cone(o + z * 3.0, z, 2.0, -0.5), 1, 0),
        (plane(o, tilted), cone(o + z * 3.0, z, 2.0, 0.5), 1, 0),
        (plane(o, tilted), cone(o + z * 3.0, -z, 2.0, 0.7), 1, 0),
        // Through the tip: two whole lines, cut there, or the tip alone
        (plane(o, flat), cone(o + z, z, 0.5f64.tan(), 0.5), 4, 1),
        (plane(o, tilted), cone(o + z, z, 0.5f64.tan(), 0.5), 0, 1),
        (plane(o, z), torus(o + z * 0.3, z, 3.0, 1.0), 2, 0),
        (plane(o, z), torus(o + z, z, 3.0, 1.0), 0, 1),
        (plane(o, x), torus(o, z, 3.0, 1.0), 2, 0),
        (sphere(o, 2.0), sphere(o + tilted * 2.5, 1.5), 1, 0),
        (sphere(o, 2.0), sphere(o + tilted * 3.5, 1.5), 0, 1),
        (sphere(o, 2.0), sphere(o + tilted * 0.5, 1.5), 0, 1),
        (sphere(o, 2.0), sphere(o + tilted * 0.4, 1.5), 0, 0),
        (sphere(o, 2.0), cylinder(o + z * 7.0, z, 1.5), 2, 0),
        (sphere(o, 2.0), cylinder(o + z * 7.0, z, 2.0), 0, 1),
        (sphere(o, 2.0), cone(o + z * 7.0, z, 1.5, 0.1), 2, 0),
        (sphere(o, 2.0), torus(o + z * 0.5, z, 2.0, 0.7), 2, 0),
        (cylinder(o, z, 2.0), cone(o, z, 3.0, 0.3), 2, 0),
        (cylinder(o, z, 2.0), torus(o, z, 2.5, 0.7), 2, 0),
        (cylinder(o, z, 2.0), torus(o, z, 2.7, 0.7), 0, 1),
        (cone(o, z, 2.0, 0.4), cone(o + z, -z, 2.0, 0.3), 2, 0),
        (cone(o, z, 2.0, 0.4), torus(o, z, 2.3, 0.7), 2, 0),
        (torus(o, z, 2.0, 0.7), torus(o + z * 0.4, -z, 2.3, 0.7), 2, 0),
        (cylinder(o, z, 2.0), cylinder(o + x * 2.5, -z, 1.0), 2, 0),
        (cylinder(o, z, 2.0), cylinder(o + x * 3.0, -z, 1.0), 0, 1),
        (cylinder(o, z, 2.0), cylinder(o + x, z, 1.0), 0, 1),
        (cylinder(o, z, 2.0), cylinder(o + x * 0.5, z, 1.0), 0, 0),
        (cylinder(o, z, 2.0), cylinder(o + z, -z, 2.0), 0, 1),
        // Two ellipses, cut where they cross
        (cylinder(o, z, 2.0), cylinder(o + tilted, tilted, 2.0), 4, 2),
        (cylinder(o, z, 2.0), cylinder(o + x, x, 2.0), 4, 2),
    ]
}

#[test]
fn known_crossings_are_exact() {
    for (index, (a, b, lines, touches)) in known_pairs().into_iter().enumerate() {
        for (a, b) in [(&a, &b), (&b, &a)] {
            let (a, b) = (Area::whole(a.clone()), Area::whole(b.clone()));
            let crossing = cross(&a, &b, 1e-9);
            assert_eq!((crossing.lines.len(), crossing.touches.len()), (lines, touches), "pair {index}: {crossing:?}");
            assert!(crossing.lines.iter().all(|line| line.exact) && crossing.unclear.is_empty());
        }
    }
}

/// The general search, which sees only control points, finds the same lines.
#[test]
fn the_general_search_finds_the_known_crossings() {
    for (index, (a, b, _, touches)) in known_pairs().into_iter().enumerate() {
        let [one, two] = [&a, &b].map(|surface| match surface {
            Surface::Plane { .. } => window(surface.clone(), [-9.1, 9.3, -9.2, 9.0]),
            Surface::Sphere { .. } | Surface::Torus { .. } => Area::whole(surface.clone()),
            surface => window(surface.clone(), [-PI, PI, -10.1, 10.2]),
        });
        let splines = [&one, &two].map(|area| {
            let Some(side) = area.side(None) else { unreachable!() };
            as_spline(&area.surface, side.window)
        });
        let exact = cross(&one, &two, 1e-9);
        let found = cross(&splines[0], &splines[1], 1e-5);
        let sum = |crossing: &Crossing| crossing.lines.iter().map(|line| length(&line.segment)).sum::<f64>();
        assert!((sum(&exact) - sum(&found)).abs() < 1e-3, "pair {index}: {} and {}", sum(&exact), sum(&found));
        for line in &exact.lines {
            for i in 0..=20 {
                let Segment { curve, start, end } = &line.segment;
                let p = curve.point(start + (end - start) * i as f64 / 20.0);
                assert!(from_lines(&found, p) < 2e-5, "pair {index}: no line at {p:?}");
            }
        }
        assert_eq!(touches > 0, !found.touches.is_empty(), "pair {index}: {:?}", found.touches);
        assert!(found.unclear.is_empty(), "pair {index}: {:?}", found.unclear);
    }
}

#[test]
fn cylinders_that_cross_freely() {
    let one = Area::whole(cylinder(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 2.0));
    // Through the wall on both sides, and through one side only
    for (offset, radius, count) in [(0.0, 1.0, 2), (0.5, 1.2, 2), (1.5, 1.0, 1), (0.3, 3.0, 2), (0.0, 1.999, 2)] {
        let two = Area::whole(cylinder(v(offset, 0.0, 0.3), v(0.0, 1.0, 0.2), radius));
        let crossing = cross(&one, &two, 1e-3);
        assert_eq!(crossing.lines.len(), count, "{offset} {radius}");
        assert!(crossing.lines.iter().all(|line| line.closed));
        assert!(crossing.touches.is_empty() && crossing.unclear.is_empty());
        let found = complete(&one.surface, [-PI, PI, -9.0, 9.0], &two, &crossing, 60, 1e-3);
        assert!(found > 40);
        // A finer line is as good as asked
        let fine = cross(&one, &two, 1e-8);
        assert_eq!(fine.lines.len(), count);
    }
}

#[test]
fn a_line_that_crosses_itself() {
    // Viviani's curve: the cylinder touches the sphere from inside
    let ball = Area::whole(Surface::Sphere { frame: Frame::WORLD, radius: 2.0 });
    let tube = Area::whole(cylinder(v(1.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 1.0));
    let crossing = cross(&ball, &tube, 1e-3);
    assert_eq!(points(&crossing).len(), 1, "{:?}", crossing.touches);
    assert!((points(&crossing)[0] - v(2.0, 0.0, 0.0)).length() < 1e-6);
    assert_eq!(crossing.lines.len(), 2);
    assert!(crossing.unclear.is_empty(), "{:?}", crossing.unclear);
    complete(&ball.surface, [-PI, PI, -FRAC_PI_2, FRAC_PI_2], &tube, &crossing, 60, 2e-3);
    // A little aside there is one line, or there are two
    for (aside, count) in [(1e-3, 1), (-1e-3, 2), (1e-5, 1), (-1e-5, 2)] {
        let tube = Area::whole(cylinder(v(1.0 + aside, 0.0, 0.0), v(0.0, 0.0, 1.0), 1.0));
        let crossing = cross(&ball, &tube, 1e-3);
        assert_eq!((crossing.lines.len(), crossing.touches.len()), (count, 0), "{aside}: {crossing:?}");
        assert!(crossing.lines.iter().all(|line| line.closed) && crossing.unclear.is_empty());
    }
}
