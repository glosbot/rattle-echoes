// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies from exact faces, as a STEP file has them. The sizes are worked out by hand.

use body::exact::{Body, Edge, Face, Loop, Shell, Side};
use body::faces::Kept;
use body::{Coarse, Shapes, faces, light, lines, measure, topology};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn frame(origin: Vec3) -> Frame {
    Frame { origin, ..Frame::WORLD }
}

/// A solid that is put together edge by edge. Corners in the same place are one.
#[derive(Default)]
struct Make(Body);

impl Make {
    fn corner(&mut self, p: Vec3) -> u32 {
        let found = self.0.corners.iter().position(|q| (*q - p).length() < 1e-9);
        found.unwrap_or_else(|| {
            self.0.corners.push(p);
            self.0.corners.len() - 1
        }) as u32
    }

    fn edge(&mut self, curve: Segment) -> u32 {
        let (start, end) = (self.corner(curve.start_point()), self.corner(curve.end_point()));
        self.0.edges.push(Edge { curve, start, end });
        self.0.edges.len() as u32 - 1
    }

    /// The straight edge between two places; the same one from both sides.
    fn line(&mut self, a: Vec3, b: Vec3) -> Side {
        let (from, to) = (self.corner(a), self.corner(b));
        let known = |edge: &Edge| matches!(edge.curve.curve, Curve::Line { .. });
        for (i, edge) in self.0.edges.iter().enumerate().filter(|(_, edge)| known(edge)) {
            if [edge.start, edge.end] == [from, to] || [edge.end, edge.start] == [from, to] {
                return Side { edge: i as u32, forward: edge.start == from };
            }
        }
        let curve = Curve::Line { origin: a, direction: (b - a).unit().unwrap() };
        Side { edge: self.edge(Segment { curve, start: 0.0, end: (b - a).length() }), forward: true }
    }

    fn circle(&mut self, frame: Frame, radius: f64) -> u32 {
        self.arc(frame, radius, 0.0, TAU)
    }

    fn arc(&mut self, frame: Frame, radius: f64, start: f64, end: f64) -> u32 {
        self.edge(Segment { curve: Curve::Circle { frame, radius }, start, end })
    }

    fn face(&mut self, surface: Surface, flipped: bool, loops: Vec<Vec<Side>>) {
        let loops = loops.into_iter().map(Loop::Edges).collect();
        self.0.faces.push(Face { name: String::new(), color: None, surface, flipped, loops });
    }

    /// A flat face with these corners, seen from outside.
    fn flat(&mut self, corners: &[Vec3]) {
        let n = corners.len();
        let sides = (0..n).map(|i| self.line(corners[i], corners[(i + 1) % n])).collect();
        let z = (corners[1] - corners[0]).cross(corners[2] - corners[1]);
        let frame = Frame::around(corners[0], z).unwrap();
        self.face(Surface::Plane { frame }, false, vec![sides]);
    }

    fn solid(mut self) -> Body {
        self.0.solid = true;
        self.0.shells = vec![Shell { closed: true, faces: (0..self.0.faces.len() as u32).collect() }];
        self.0
    }
}

fn side(edge: u32, forward: bool) -> Side {
    Side { edge, forward }
}

/// Makes the body and compares it: volume, area, how many faces, edges and corners.
fn expect(name: &str, exact: &Body, volume: f64, area: f64, counts: [usize; 3]) {
    compare(name, exact, volume, area, counts, [1e-7, 0.0021]);
}

/// With the part of the size by which it may differ, and how far the triangles may lie beside their surfaces.
fn compare(name: &str, exact: &Body, volume: f64, area: f64, counts: [usize; 3], [part, beside]: [f64; 2]) {
    let mut shapes = Shapes::default();
    let body = faces::body(&mut shapes, exact).unwrap_or_else(|error| panic!("{name}: {error}"));
    if exact.solid {
        body.mesh.check().unwrap();
    }
    let size = measure(&shapes, &body).unwrap_or_else(|error| panic!("{name}: {error}"));
    let near = |a: f64, b: f64| (a - b).abs() <= part * b.abs().max(1.0);
    assert!(near(size.volume, volume), "{name}: volume {} for {volume}", size.volume);
    assert!(near(size.area, area), "{name}: area {} for {area}", size.area);
    let t = topology(&shapes, &body).unwrap();
    assert_eq!([t.faces.len(), t.edges.len(), t.corners.len()], counts, "{name}: faces, edges, corners");
    let coarse = Coarse { distance: 0.05, angle: 0.2, normals: 0.3 };
    let light = light(&shapes, &body, &t, &coarse).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert!(light.is_some(), "{name}: the mesh for the eye finds other edges");
    for (triangle, surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        let middle = triangle.iter().fold(Vec3::ZERO, |sum, i| sum + body.mesh.points[*i as usize]) / 3.0;
        let off = shapes.surfaces[*surface as usize].nearest(middle).distance;
        assert!(off.abs() <= beside, "{name}: a triangle lies {off} mm beside its surface");
    }
    // The same input gives the same bits
    let mut again = Shapes::default();
    assert_eq!(faces::body(&mut again, exact).unwrap(), body, "{name}");
}

fn cuboid(make: &mut Make, [x, y, z]: [f64; 3]) {
    let p =
        |i: usize| v(if i & 1 > 0 { x } else { 0.0 }, if i & 2 > 0 { y } else { 0.0 }, if i & 4 > 0 { z } else { 0.0 });
    for corners in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
        make.flat(&corners.map(p));
    }
}

#[test]
fn a_box() {
    let mut make = Make::default();
    cuboid(&mut make, [2.0, 3.0, 4.0]);
    expect("box", &make.solid(), 24.0, 52.0, [6, 12, 8]);
}

/// The wall as files have it: one loop along the lower circle, up the seam, back along the upper circle and down again.
fn round(wall: Surface, low: (f64, f64), high: (f64, f64)) -> Body {
    let mut make = Make::default();
    let circles = [low, high].map(|(radius, z)| make.circle(frame(v(0.0, 0.0, z)), radius));
    let seam = make.line(v(low.0, 0.0, low.1), v(high.0, 0.0, high.1));
    let up = side(seam.edge, true);
    make.face(wall, false, vec![vec![side(circles[0], true), up, side(circles[1], false), side(seam.edge, false)]]);
    make.face(Surface::Plane { frame: frame(v(0.0, 0.0, low.1)) }, true, vec![vec![side(circles[0], false)]]);
    make.face(Surface::Plane { frame: frame(v(0.0, 0.0, high.1)) }, false, vec![vec![side(circles[1], true)]]);
    make.solid()
}

#[test]
fn round_walls() {
    let bar = round(Surface::Cylinder { frame: Frame::WORLD, radius: 3.0 }, (3.0, 0.0), (3.0, 10.0));
    expect("cylinder", &bar, 90.0 * PI, 78.0 * PI, [3, 2, 0]);
    // From radius 5 to 2 over a height of 4: the wall is 5 long
    let half_angle = -(3.0f64 / 4.0).atan();
    let cup = round(Surface::Cone { frame: Frame::WORLD, radius: 5.0, half_angle }, (5.0, 0.0), (2.0, 4.0));
    expect("cut cone", &cup, 4.0 / 3.0 * PI * 39.0, PI * (35.0 + 29.0), [3, 2, 0]);
    // The same walls as spline surfaces, whose parameters are no angles
    let Segment { curve: Curve::Spline(line), .. } = spline(&Segment {
        curve: Curve::Line { origin: v(5.0, 0.0, 0.0), direction: v(-0.6, 0.0, 0.8) },
        start: 0.0,
        end: 5.0,
    }) else {
        panic!("no spline")
    };
    let wall = Surface::Spline(Arc::new(geom::SplineSurface::revolved(&line, &Frame::WORLD, 0.0, TAU)));
    expect("cut cone as a spline", &around(wall, (5.0, 0.0), (2.0, 4.0)), 4.0 / 3.0 * PI * 39.0, PI * 64.0, [3, 2, 0]);
}

fn spline(segment: &Segment) -> Segment {
    let spline = segment.to_spline();
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// As `round`, for a wall whose normal may point inwards.
fn around(wall: Surface, low: (f64, f64), high: (f64, f64)) -> Body {
    let mut body = round(wall, low, high);
    let middle = v((low.0 + high.0) / 2.0, 0.0, (low.1 + high.1) / 2.0);
    let foot = body.faces[0].surface.nearest(middle);
    body.faces[0].flipped = body.faces[0].surface.normal(foot.u, foot.v).unwrap().x < 0.0;
    body
}

#[test]
fn around_a_tip() {
    for as_spline in [false, true] {
        // 3 wide and 4 high, the tip on top; the wall is 5 long
        let mut make = Make::default();
        let circle = make.circle(Frame::WORLD, 3.0);
        let seam = make.line(v(3.0, 0.0, 0.0), v(0.0, 0.0, 4.0));
        let cone = Surface::Cone { frame: Frame::WORLD, radius: 3.0, half_angle: -(0.75f64).atan() };
        let line = make.0.edges[seam.edge as usize].curve.to_spline();
        let turned = Surface::Spline(Arc::new(geom::SplineSurface::revolved(&line, &Frame::WORLD, 0.0, TAU)));
        let wall = if as_spline { turned } else { cone };
        let foot = wall.nearest(v(1.5, 0.0, 2.0));
        let flipped = wall.normal(foot.u, foot.v).unwrap().x < 0.0;
        let up = side(seam.edge, true);
        make.face(wall, flipped, vec![vec![side(circle, true), up, side(seam.edge, false)]]);
        make.face(Surface::Plane { frame: Frame::WORLD }, true, vec![vec![side(circle, false)]]);
        // `measure` looks closer at the facets near the tip of a cone, but not near one of a spline surface
        let (name, part) = if as_spline { ("tip of a spline surface", 4e-6) } else { ("cone with its tip", 1e-7) };
        compare(name, &make.solid(), 12.0 * PI, 24.0 * PI, [2, 1, 0], [part, 0.0021]);
    }
    // A quarter of the cone: the tip is a corner
    let mut make = Make::default();
    let arc = make.arc(Frame::WORLD, 3.0, 0.0, FRAC_PI_2);
    let (tip, x, y) = (v(0.0, 0.0, 4.0), v(3.0, 0.0, 0.0), v(0.0, 3.0, 0.0));
    let sides = vec![side(arc, true), make.line(y, tip), make.line(tip, x)];
    make.face(Surface::Cone { frame: Frame::WORLD, radius: 3.0, half_angle: -(0.75f64).atan() }, false, vec![sides]);
    let sides = vec![make.line(Vec3::ZERO, y), side(arc, false), make.line(x, Vec3::ZERO)];
    make.face(Surface::Plane { frame: Frame::WORLD }, true, vec![sides]);
    make.flat(&[Vec3::ZERO, x, tip]);
    make.flat(&[Vec3::ZERO, tip, y]);
    expect("quarter of a cone", &make.solid(), 3.0 * PI, 6.0 * PI + 12.0, [4, 6, 4]);
}

#[test]
fn balls() {
    let ball = Surface::Sphere { frame: frame(v(1.0, 2.0, 3.0)), radius: 2.0 };
    let mut make = Make::default();
    make.face(ball.clone(), false, Vec::new());
    expect("ball", &make.solid(), 32.0 / 3.0 * PI, 16.0 * PI, [1, 0, 0]);
    // As some programs write it: a seam from pole to pole, there and back
    let mut make = Make::default();
    let seam = Frame { origin: v(1.0, 2.0, 3.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let seam = make.arc(seam, 2.0, -FRAC_PI_2, FRAC_PI_2);
    make.face(ball, false, vec![vec![side(seam, true), side(seam, false)]]);
    expect("ball with a seam", &make.solid(), 32.0 / 3.0 * PI, 16.0 * PI, [1, 0, 0]);
    // A dome of height h on a ball with radius 5 has the volume π h² (15 - h) / 3 and the round area 10 π h
    for h in [0.5f64, 5.0, 9.0] {
        let (z, radius) = (5.0 - h, (25.0 - (5.0 - h) * (5.0 - h)).sqrt());
        let mut make = Make::default();
        let circle = make.circle(frame(v(0.0, 0.0, z)), radius);
        make.face(Surface::Sphere { frame: Frame::WORLD, radius: 5.0 }, false, vec![vec![side(circle, true)]]);
        make.face(Surface::Plane { frame: frame(v(0.0, 0.0, z)) }, true, vec![vec![side(circle, false)]]);
        let area = 10.0 * PI * h + PI * radius * radius;
        expect("dome", &make.solid(), PI * h * h * (15.0 - h) / 3.0, area, [2, 1, 0]);
    }
}

#[test]
fn rings() {
    let ring = Surface::Torus { frame: Frame::WORLD, major: 5.0, minor: 2.0 };
    let mut make = Make::default();
    make.face(ring.clone(), false, Vec::new());
    expect("ring", &make.solid(), 40.0 * PI * PI, 40.0 * PI * PI, [1, 0, 0]);
    // The upper half, and the lower one: their borders run around the axis, on both sides of the seam of the tube
    for upper in [true, false] {
        let mut make = Make::default();
        let [inner, outer] = [3.0, 7.0].map(|radius| make.circle(Frame::WORLD, radius));
        make.face(ring.clone(), false, vec![vec![side(outer, upper)], vec![side(inner, !upper)]]);
        make.face(
            Surface::Plane { frame: Frame::WORLD },
            upper,
            vec![vec![side(outer, !upper)], vec![side(inner, upper)]],
        );
        expect("half of a ring", &make.solid(), 20.0 * PI * PI, 20.0 * PI * PI + 40.0 * PI, [2, 2, 0]);
    }
    // Half of the way around: the borders run around the tube
    let mut make = Make::default();
    let ends = [1.0, -1.0].map(|x| Frame { origin: v(5.0 * x, 0.0, 0.0), x: Vec3::X * x, y: Vec3::Z, z: Vec3::Y * -x });
    let [first, last] = ends.map(|frame| make.circle(frame, 2.0));
    make.face(ring, false, vec![vec![side(first, false)], vec![side(last, true)]]);
    make.face(Surface::Plane { frame: ends[0] }, false, vec![vec![side(first, true)]]);
    make.face(Surface::Plane { frame: ends[1] }, true, vec![vec![side(last, false)]]);
    expect("bent bar", &make.solid(), 20.0 * PI * PI, 20.0 * PI * PI + 8.0 * PI, [3, 2, 0]);
}

/// A ring from which flat sides are cut off, this far from the axis, so that only holes are left as borders.
#[test]
fn flat_sides_on_a_ring() {
    const MAJOR: f64 = 5.0;
    const MINOR: f64 = 2.0;
    let sum = |a: f64, b: f64, height: &dyn Fn(f64) -> f64| {
        // Steps that get short at both ends, where the height is steep
        let count = 20000;
        let at = |i: i32| (1.0 - (PI * f64::from(i) / f64::from(count)).cos()) / 2.0 * (b - a) + a;
        (0..count).map(|i| (at(i + 1) - at(i)) * height((at(i) + at(i + 1)) / 2.0)).sum::<f64>()
    };
    // The last one goes around three quarters of the tube
    for sides in [&[3.7][..], &[6.0, 5.5]] {
        let ring = Surface::Torus { frame: Frame::WORLD, major: MAJOR, minor: MINOR };
        let mut make = Make::default();
        let mut holes = Vec::new();
        let (mut volume, mut area) = (2.0 * PI * PI * MAJOR * MINOR * MINOR, 4.0 * PI * PI * MAJOR * MINOR);
        for (turn, &far) in sides.iter().enumerate() {
            let turn = TAU * turn as f64 / 3.0;
            let flat = Frame {
                origin: v(far * turn.cos(), far * turn.sin(), 0.0),
                x: v(-turn.sin(), turn.cos(), 0.0),
                y: Vec3::Z,
                z: v(turn.cos(), turn.sin(), 0.0),
            };
            // The border, seen from the middle of the flat side
            let place = |angle: f64| {
                let (mut low, mut high) = (0.0, 2.0 * (MAJOR + MINOR));
                for _ in 0..60 {
                    let middle = (low + high) / 2.0;
                    let p = v(middle * angle.cos(), middle * angle.sin(), 0.0);
                    if (far.hypot(p.x) - MAJOR).hypot(p.y) < MINOR { low = middle } else { high = middle }
                }
                flat.point(v(low * angle.cos(), low * angle.sin(), 0.0))
            };
            let places: Vec<Vec3> = (0..600).map(|i| place(TAU * f64::from(i) / 600.0)).collect();
            let border = geom::Spline::through_closed(&places).unwrap();
            let (start, end) = border.domain();
            let border = make.edge(Segment { curve: Curve::Spline(Arc::new(border)), start, end });
            make.face(Surface::Plane { frame: flat }, false, vec![vec![side(border, true)]]);
            holes.push(vec![side(border, false)]);
            let beyond = |radius: f64| if radius > far { (radius * radius - far * far).sqrt() } else { 0.0 };
            let cut = |radius: f64| radius * radius * (far / radius).min(1.0).acos() - far * beyond(radius);
            let wide = |z: f64| (MINOR * MINOR - z * z).sqrt();
            volume -= sum(-MINOR, MINOR, &|z| cut(MAJOR + wide(z)) - cut(MAJOR - wide(z)));
            area += sum(-MINOR, MINOR, &|z| 2.0 * (beyond(MAJOR + wide(z)) - beyond(MAJOR - wide(z))));
            let last = ((far - MAJOR) / MINOR).acos();
            area -= sum(-last, last, &|angle| {
                let radius = MAJOR + MINOR * angle.cos();
                2.0 * MINOR * radius * (far / radius).min(1.0).acos()
            });
        }
        let count = sides.len();
        make.face(ring, false, holes);
        // Beside the highest line of the ring a line on the map is bent sideways, and a few facets lie up to 0.0023 mm away
        let name = format!("a ring with {count} flat sides");
        compare(&name, &make.solid(), volume, area, [1 + count, count, 0], [1e-6, 0.0025]);
    }
}

/// A pipe with radii 4 and 5 and slots through its wall, each from an angle to another and from one height to another.
fn pipe(height: f64, slots: &[[f64; 4]]) -> Body {
    let mut make = Make::default();
    let (walls, ends): (Vec<f64>, [f64; 2]) = (vec![4.0, 5.0], [0.0, height]);
    let circles: Vec<Vec<u32>> =
        walls.iter().map(|r| ends.iter().map(|z| make.circle(frame(v(0.0, 0.0, *z)), *r)).collect()).collect();
    let at = |radius: f64, angle: f64, z: f64| v(radius * angle.cos(), radius * angle.sin(), z);
    let mut loops = vec![Vec::new(), Vec::new()];
    for &[from, to, low, high] in slots {
        let arcs: Vec<[u32; 2]> =
            walls.iter().map(|r| [low, high].map(|z| make.arc(frame(v(0.0, 0.0, z)), *r, from, to))).collect();
        for (wall, radius) in walls.iter().enumerate() {
            // Seen from outside of the pipe a hole runs clockwise: up, around, down, back
            let up = make.line(at(*radius, from, low), at(*radius, from, high));
            let down = make.line(at(*radius, to, high), at(*radius, to, low));
            let outside = vec![up, side(arcs[wall][1], true), down, side(arcs[wall][0], false)];
            let turned = outside.iter().rev().map(|s| side(s.edge, !s.forward)).collect();
            loops[wall].push(if wall == 1 { outside } else { turned });
        }
        for (k, z) in [low, high].into_iter().enumerate() {
            let one = make.line(at(4.0, from, z), at(5.0, from, z));
            let two = make.line(at(5.0, to, z), at(4.0, to, z));
            let sides = vec![one, side(arcs[1][k], true), two, side(arcs[0][k], false)];
            let turned = sides.iter().rev().map(|s| side(s.edge, !s.forward)).collect();
            // The slot is above its floor and below its ceiling
            make.face(
                Surface::Plane { frame: frame(v(0.0, 0.0, z)) },
                k == 1,
                vec![if k == 0 { sides } else { turned }],
            );
        }
        make.flat(&[at(4.0, from, low), at(4.0, from, high), at(5.0, from, high), at(5.0, from, low)]);
        make.flat(&[at(4.0, to, low), at(5.0, to, low), at(5.0, to, high), at(4.0, to, high)]);
    }
    for (wall, radius) in walls.iter().enumerate() {
        let outer = wall == 1;
        let mut all = vec![vec![side(circles[wall][0], outer)], vec![side(circles[wall][1], !outer)]];
        all.append(&mut loops[wall]);
        make.face(Surface::Cylinder { frame: Frame::WORLD, radius: *radius }, !outer, all);
    }
    for (k, z) in ends.into_iter().enumerate() {
        let sides = vec![vec![side(circles[1][k], k == 1)], vec![side(circles[0][k], k == 0)]];
        make.face(Surface::Plane { frame: frame(v(0.0, 0.0, z)) }, k == 0, sides);
    }
    make.solid()
}

#[test]
fn holes_in_a_round_wall() {
    // Per slot of angle a and height h: 4.5 a h less volume, 9 a h less wall, 9 a + 2 h more inside of the slot
    let sizes = |height: f64, slots: &[[f64; 4]]| {
        let (mut volume, mut area) = (9.0 * PI * height, 18.0 * PI * height + 18.0 * PI);
        for [from, to, low, high] in slots {
            let (a, h) = (to - from, high - low);
            volume -= 4.5 * a * h;
            area += 9.0 * a + 2.0 * h - 9.0 * a * h;
        }
        (volume, area)
    };
    let one = [[0.3, 1.1, 2.0, 5.0]];
    let (volume, area) = sizes(8.0, &one);
    expect("pipe with a slot", &pipe(8.0, &one), volume, area, [8, 16, 8]);
    // Each slot leaves a bridge of 0.4 radians, on alternating sides: no straight way leads from one end to the other
    let three: Vec<[f64; 4]> = (0..3)
        .map(|k| {
            let from = 0.2 + PI * k as f64;
            [from, from + TAU - 0.4, 1.0 + k as f64, 1.5 + k as f64]
        })
        .collect();
    let (volume, area) = sizes(5.0, &three);
    expect("pipe with three slots", &pipe(5.0, &three), volume, area, [16, 40, 24]);
}

#[test]
fn an_open_wall() {
    let mut make = Make::default();
    let circles = [0.0, 7.0].map(|z| make.circle(frame(v(0.0, 0.0, z)), 3.0));
    let sides = vec![vec![side(circles[0], true)], vec![side(circles[1], false)]];
    make.face(Surface::Cylinder { frame: Frame::WORLD, radius: 3.0 }, false, sides);
    let mut wall = make.solid();
    wall.solid = false;
    wall.shells[0].closed = false;
    expect("open wall", &wall, 0.0, 42.0 * PI, [1, 2, 0]);
}

/// Half of the front of a tent, whose sides turn by only 23.6 degrees at one corner. This corner was once taken for a
/// place on a curve, and the area was 6151 mm².
#[test]
fn an_open_sheet_with_a_gentle_corner() {
    let mut make = Make::default();
    make.flat(&[v(-105.0, 0.0, 0.0), v(-34.0, 0.0, 0.0), v(0.0, 0.0, 78.0), v(0.0, 0.0, 135.0)]);
    let mut sheet = make.solid();
    sheet.solid = false;
    sheet.shells[0].closed = false;
    // Half of 105 x 135, without half of 34 x 78
    expect("front of a tent", &sheet, 0.0, 5761.5, [1, 4, 4]);
}

/// A sheet over a line of 40 mm, with two parabolas that meet 30 mm above it and turn by only 15 degrees there.
#[test]
fn an_open_sheet_whose_curves_meet_at_a_gentle_corner() {
    let [a, b, top] = [v(0.0, 0.0, 0.0), v(40.0, 0.0, 0.0), v(20.0, 30.0, 0.0)];
    let parabola = |points: [Vec3; 3]| {
        let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let spline = Spline { degree: 2, knots, points: points.to_vec(), weights: Vec::new() };
        Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
    };
    let (right, left) = (parabola([b, v(35.0, 28.0, 0.0), top]), parabola([a, v(5.0, 28.0, 0.0), top]));
    // The left one runs against the loop: once its edge does, once the edge runs against its curve
    let against = Segment { start: 1.0, end: 0.0, ..left.clone() };
    for (left, forward) in [(left, false), (against, true)] {
        let mut make = Make::default();
        let sides = vec![make.line(a, b), side(make.edge(right.clone()), true), side(make.edge(left), forward)];
        make.face(Surface::Plane { frame: Frame::WORLD }, false, vec![sides]);
        let mut sheet = make.solid();
        sheet.solid = false;
        sheet.shells[0].closed = false;
        // The triangle, and beside each of its two upper sides two thirds of the triangle around the parabola
        expect("two parabolas", &sheet, 0.0, 600.0 + 2.0 * 205.0 * 2.0 / 3.0, [1, 3, 3]);
    }
}

/// A sheet of 105 x 72 mm with round corners of 14 mm. Its sides go on smoothly into the corners; one curve was once put
/// through all of them, and the area was 7413 mm².
#[test]
fn an_open_sheet_with_round_corners() {
    let mut make = Make::default();
    let mut sides = Vec::new();
    let places = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    for (i, (x, y)) in places.into_iter().enumerate() {
        let turn = i as f64 * FRAC_PI_2;
        sides.push(side(make.arc(frame(v(38.5 * x, 22.0 * y, 0.0)), 14.0, turn, turn + FRAC_PI_2), true));
        let (x, y) = (v(38.5, 0.0, 0.0), v(0.0, 22.0, 0.0));
        let [from, to] = match i {
            0 => [x + y, y - x].map(|p| p + v(0.0, 14.0, 0.0)),
            1 => [y - x, -x - y].map(|p| p - v(14.0, 0.0, 0.0)),
            2 => [-x - y, x - y].map(|p| p - v(0.0, 14.0, 0.0)),
            _ => [x - y, x + y].map(|p| p + v(14.0, 0.0, 0.0)),
        };
        sides.push(make.line(from, to));
    }
    make.face(Surface::Plane { frame: Frame::WORLD }, false, vec![sides]);
    let mut sheet = make.solid();
    sheet.solid = false;
    sheet.shells[0].closed = false;
    expect("round corners", &sheet, 0.0, 105.0 * 72.0 - (4.0 - PI) * 14.0 * 14.0, [1, 8, 8]);
}

/// A round plate, 1 mm thick and with a radius of 5 mm, with a round hole of 2 mm so far from its centre, in a direction
/// in which no step of the wall ends. The first face is the wall around the plate, and its edges are the first two.
fn plate(far: f64) -> Body {
    let at = |z: f64| v(far * 0.3f64.cos(), far * 0.3f64.sin(), z);
    let mut make = Make::default();
    let ends = [0.0, 1.0];
    let outer = ends.map(|z| make.circle(frame(v(0.0, 0.0, z)), 5.0));
    let inner = ends.map(|z| make.circle(frame(at(z)), 2.0));
    make.face(
        Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 },
        false,
        vec![vec![side(outer[0], true)], vec![side(outer[1], false)]],
    );
    make.face(
        Surface::Cylinder { frame: frame(at(0.0)), radius: 2.0 },
        true,
        vec![vec![side(inner[0], false)], vec![side(inner[1], true)]],
    );
    for k in [0, 1] {
        let plane = Surface::Plane { frame: frame(v(0.0, 0.0, ends[k])) };
        make.face(plane, k == 0, vec![vec![side(outer[k], k == 1)], vec![side(inner[k], k == 0)]]);
    }
    make.solid()
}

/// A hole that leaves 0.0001 mm to the wall: coarse steps would cross there.
const NARROW: f64 = 2.9999;

#[test]
fn narrow_walls_get_finer_steps() {
    expect("narrow wall", &plate(NARROW), 21.0 * PI, 56.0 * PI, [4, 4, 0]);
}

#[test]
fn a_face_keeps_its_triangles() {
    // The plate with the hole somewhere else: the wall stays the same. How many triangles does it have?
    let wall = Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 };
    let moved = |from: f64, to: f64| {
        let mut shapes = Shapes::default();
        let old = faces::body(&mut shapes, &plate(from)).unwrap();
        let number = shapes.number(wall.clone());
        let known = topology(&shapes, &old).unwrap();
        let along = lines(&shapes, &old, &known).unwrap().expect("the edges of the same body");
        assert!(along.iter().all(|line| line.first() == line.last()));
        let kept = known.faces.iter().find(|face| face.surface == number).unwrap();
        let line = |height: f64| {
            let at = |i: usize| known.edges[i].curve.start_point();
            let i = (0..4).find(|i| (at(*i).z - height).abs() < 1e-9 && at(*i).x.hypot(at(*i).y) > 4.9999).unwrap();
            let mut line = along[i].clone();
            // Counter-clockwise, like the edges of the plate
            if old.mesh.points[line[0] as usize].cross(old.mesh.points[line[1] as usize]).z < 0.0 {
                line.reverse();
            }
            line
        };
        let lines = [line(0.0), line(1.0)];
        let kept = Kept { mesh: &old.mesh, lines: &lines, faces: &[Some(&kept.triangles)] };
        let new = faces::body_with(&mut shapes, &plate(to), &kept).unwrap();
        new.mesh.check().unwrap();
        let size = measure(&shapes, &new).unwrap();
        assert!((size.volume - 21.0 * PI).abs() < 1e-6 && (size.area - 56.0 * PI).abs() < 1e-6, "{size:?}");
        let count = |body: &body::Body| body.mesh.surfaces.iter().filter(|surface| **surface == number).count();
        (count(&old), count(&new))
    };
    let (many, still) = moved(NARROW, 1.0);
    assert_eq!(many, still);
    // The other way round it needs closer points on its edges, so it is cut anew
    let (few, now) = moved(1.0, NARROW);
    assert!(few < many && few < now, "{few}, {now} and {many}");
}

/// Where a corner of a kept edge is a little beside a round wall, the facets of the new wall begin there and not at its
/// place on the wall, and still none of them is too far away from it.
#[test]
fn a_corner_beside_its_wall() {
    let wall = Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 };
    let mut shapes = Shapes::default();
    let mut mesh = faces::body(&mut shapes, &plate(1.0)).unwrap().mesh;
    let top = shapes.number(Surface::Plane { frame: frame(v(0.0, 0.0, 1.0)) });
    let top: Vec<u32> = (0..mesh.triangles.len()).filter(|t| mesh.surfaces[*t] == top).map(|t| t as u32).collect();
    // The points of an edge above, counter-clockwise from the place where the edge begins
    let line = |middle: Vec3, radius: f64| {
        let mut line: Vec<(f64, u32)> = Vec::new();
        for (i, p) in mesh.points.iter().enumerate() {
            let away = *p - middle;
            if away.z.abs() < 1e-9 && (away.x.hypot(away.y) - radius).abs() < 1e-6 {
                line.push(((away.y.atan2(away.x) + 1e-9).rem_euclid(TAU), i as u32));
            }
        }
        line.sort_by(|a, b| a.0.total_cmp(&b.0));
        line.push(line[0]);
        line.into_iter().map(|(_, i)| i).collect::<Vec<u32>>()
    };
    let lines = [vec![], line(v(0.0, 0.0, 1.0), 5.0), vec![], line(v(0.3f64.cos(), 0.3f64.sin(), 1.0), 2.0)];
    let moved = &mut mesh.points[lines[1][5] as usize];
    *moved = v(moved.x * (1.0 - 2e-4), moved.y * (1.0 - 2e-4), 1.0);
    let moved = *moved;
    let kept = Kept { mesh: &mesh, lines: &lines, faces: &[None, None, None, Some(&top)] };
    let new = faces::body_with(&mut shapes, &plate(1.0), &kept).unwrap().mesh;
    new.check().unwrap();
    assert!(new.points.contains(&moved));
    let number = shapes.number(wall.clone());
    for (t, _) in new.triangles.iter().zip(&new.surfaces).filter(|(_, surface)| **surface == number) {
        let corners = t.map(|i| new.points[i as usize]);
        for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (corners[a], corners[b])) {
            let off = wall.nearest((a + b) * 0.5).distance.abs();
            assert!((a.z - b.z).abs() < 1e-9 && off < 0.0025 || off <= geom::DISTANCE, "{off} between {a:?} and {b:?}");
        }
    }
}

#[test]
fn what_is_kept_has_to_fit() {
    let mut shapes = Shapes::default();
    let old = faces::body(&mut shapes, &plate(0.0)).unwrap();
    let faces = |triangles: &'static [u32]| [Some(triangles)];
    let refused = |lines: &[Vec<u32>], faces: &[Option<&[u32]>]| {
        let kept = Kept { mesh: &old.mesh, lines, faces };
        faces::body_with(&mut Shapes::default(), &plate(1.0), &kept).unwrap_err()
    };
    // No points along the edges, an edge that is not closed there, points and triangles that do not exist
    for lines in [vec![], vec![vec![0, 1, 2]; 2], vec![vec![u32::MAX, 0, u32::MAX]; 2]] {
        assert_eq!(refused(&lines, &faces(&[0])).fault, Fault::Argument);
    }
    assert_eq!(refused(&[vec![0, 1, 0], vec![2, 3, 2]], &faces(&[u32::MAX])).fault, Fault::Argument);
}

/// A block with one side rounded: a wall 5 high and 10 long, whose end is a quarter of a round bar. The rounding has
/// this radius, and the edges are drawn for 5.
fn rounded(radius: f64) -> Body {
    let mut make = Make::default();
    let p = |x: f64, y: f64, z: f64| v(x, y, z);
    let arc = |y: f64| Frame { origin: v(5.0, y, 0.0), x: -Vec3::X, y: Vec3::Z, z: Vec3::Y };
    let [front, back] = [0.0, 4.0].map(|y| make.arc(arc(y), 5.0, 0.0, FRAC_PI_2));
    let mut end = |y: f64, arc: Side, corners: [(f64, f64); 4]| {
        let mut sides: Vec<Side> =
            corners.windows(2).map(|w| make.line(p(w[0].0, y, w[0].1), p(w[1].0, y, w[1].1))).collect();
        sides.push(arc);
        let z = if y == 0.0 { -Vec3::Y } else { Vec3::Y };
        let plane = Surface::Plane { frame: Frame::around(p(0.0, y, 0.0), z).unwrap() };
        make.face(plane, false, vec![sides]);
    };
    end(0.0, side(front, false), [(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (5.0, 5.0)]);
    end(4.0, side(back, true), [(5.0, 5.0), (10.0, 5.0), (10.0, 0.0), (0.0, 0.0)]);
    make.flat(&[p(0.0, 0.0, 0.0), p(0.0, 4.0, 0.0), p(10.0, 4.0, 0.0), p(10.0, 0.0, 0.0)]);
    make.flat(&[p(10.0, 0.0, 0.0), p(10.0, 4.0, 0.0), p(10.0, 4.0, 5.0), p(10.0, 0.0, 5.0)]);
    make.flat(&[p(5.0, 0.0, 5.0), p(10.0, 0.0, 5.0), p(10.0, 4.0, 5.0), p(5.0, 4.0, 5.0)]);
    let across = make.line(p(5.0, 0.0, 5.0), p(5.0, 4.0, 5.0));
    let below = make.line(p(0.0, 4.0, 0.0), p(0.0, 0.0, 0.0));
    let wall = Surface::Cylinder { frame: arc(0.0), radius };
    make.face(wall, false, vec![vec![side(front, true), across, side(back, false), below]]);
    make.solid()
}

#[test]
fn a_gap_beside_a_rounding() {
    // By hand: the quarter of a bar beside a square of 5
    let sizes = |radius: f64| {
        let quarter = PI * radius * radius / 4.0;
        let volume = 4.0 * (25.0 + quarter);
        (volume, 2.0 * (25.0 + quarter) + 4.0 * (5.0 + radius + 5.0 + 5.0 + FRAC_PI_2 * radius))
    };
    let (volume, area) = sizes(5.0);
    expect("no gap", &rounded(5.0), volume, area, [6, 12, 8]);
    let look = |radius: f64| {
        let mut shapes = Shapes::default();
        let body = faces::body(&mut shapes, &rounded(radius)).unwrap();
        measure(&shapes, &body).map(|size| (size, topology(&shapes, &body).unwrap()))
    };
    // Files have such gaps: the rounding ends 0.04 mm below the wall
    let (size, t) = look(4.96).unwrap();
    let (volume, area) = sizes(4.96);
    assert!((size.volume - volume).abs() < 1e-9 * volume, "volume {} for {volume}", size.volume);
    // The facet that ends at the wall leans by the width of the gap
    assert!((size.area - area).abs() < 2e-5 * area, "area {} for {area}", size.area);
    assert_eq!([t.faces.len(), t.edges.len(), t.corners.len()], [6, 12, 8]);
    // More is another surface
    let error = look(4.9).unwrap_err();
    assert!(error.text.contains("away from the surface that it should lie on"), "{error}");
}

#[test]
fn what_does_not_fit_is_refused() {
    let refused = |name: &str, body: &Body, words: &str| {
        let error = faces::body(&mut Shapes::default(), body).unwrap_err();
        assert!(error.fault == Fault::Refused && error.text.contains(words), "{name}: {error:?}");
    };
    let mut make = Make::default();
    cuboid(&mut make, [2.0, 3.0, 4.0]);
    let whole = make.solid();
    let mut open = whole.clone();
    open.faces.pop();
    refused("a side is missing", &open, "open");
    let mut turned = whole.clone();
    for face in &mut turned.faces {
        face.flipped = true;
        for border in &mut face.loops {
            let Loop::Edges(sides) = border else { continue };
            sides.reverse();
            sides.iter_mut().for_each(|side| side.forward = !side.forward);
        }
    }
    refused("inside out", &turned, "inwards");
    let mut make = Make::default();
    make.flat(&[v(0.0, 0.0, 0.0), v(2.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(2.0, 1.5, 0.0)]);
    refused("a border that crosses itself", &make.solid(), "cross");
    let mut broken = whole;
    broken.corners[3].x = f64::NAN;
    refused("not a number", &broken, "corner");
}

/// The message names the place, so that whoever reads it finds the face.
#[test]
fn a_border_that_comes_to_a_tip_twice_is_missing() {
    let mut make = Make::default();
    let (tip, at) = (v(0.0, 0.0, 4.0), |angle: f64| v(3.0 * angle.cos(), 3.0 * angle.sin(), 0.0));
    let mut sides = Vec::new();
    for from in [0.0, 1.0] {
        let arc = make.arc(Frame::WORLD, 3.0, from, from + 0.5);
        sides.extend([make.line(tip, at(from)), side(arc, true), make.line(at(from + 0.5), tip)]);
    }
    make.face(Surface::Cone { frame: Frame::WORLD, radius: 3.0, half_angle: -(0.75f64).atan() }, false, vec![sides]);
    let error = faces::body(&mut Shapes::default(), &make.solid()).unwrap_err();
    let words = "face 0, on a cone: a face whose border comes to the tip of its surface more than once, at 0.0000 0.0000 4.0000, is";
    assert!(error.fault == Fault::Missing && error.text.starts_with(words), "{error:?}");
}

/// On a curved face it cannot be told whether the borders cross or the kernel needs more points than it takes.
#[test]
fn borders_that_cross_on_a_curved_face_are_a_limit() {
    let mut make = Make::default();
    let at = |angle: f64, z: f64| v(5.0 * angle.cos(), 5.0 * angle.sin(), z);
    let level = |make: &mut Make, z: f64, from: f64, to: f64| {
        let frame = Frame { origin: v(0.0, 0.0, z), ..Frame::WORLD };
        side(make.arc(frame, 5.0, from, to), true)
    };
    // Up at the angle 0, along the top to 2, down through the way on which it began, and back below it
    let sides = vec![
        level(&mut make, 0.0, 0.0, 2.0),
        make.line(at(2.0, 0.0), at(2.0, 2.0)),
        level(&mut make, 2.0, 2.0, 1.0),
        make.line(at(1.0, 2.0), at(1.0, -1.0)),
        level(&mut make, -1.0, 1.0, 0.0),
        make.line(at(0.0, -1.0), at(0.0, 0.0)),
    ];
    make.face(Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 }, false, vec![sides]);
    let error = faces::body(&mut Shapes::default(), &make.solid()).unwrap_err();
    assert!(error.fault == Fault::Limit && error.text.contains("cross each other, or"), "{error:?}");
}

/// A plate of 40 x 40 with two holes that touch in one corner: triangles of 10 x 8 / 2 each. The common corner is one
/// point of the mesh, not a triangle between two.
#[test]
fn two_holes_that_touch_in_a_corner() {
    let mut make = Make::default();
    let mut ring = |corners: &[Vec3]| -> Vec<Side> {
        (0..corners.len()).map(|i| make.line(corners[i], corners[(i + 1) % corners.len()])).collect()
    };
    let square = ring(&[v(-20.0, -20.0, 0.0), v(20.0, -20.0, 0.0), v(20.0, 20.0, 0.0), v(-20.0, 20.0, 0.0)]);
    let right = ring(&[v(0.0, 0.0, 0.0), v(8.0, 5.0, 0.0), v(8.0, -5.0, 0.0)]);
    let left = ring(&[v(0.0, 0.0, 0.0), v(-8.0, -5.0, 0.0), v(-8.0, 5.0, 0.0)]);
    make.face(Surface::Plane { frame: Frame::WORLD }, false, vec![square, right, left]);
    make.0.shells = vec![Shell { closed: false, faces: vec![0] }];
    let mut shapes = Shapes::default();
    let body = faces::body(&mut shapes, &make.0).unwrap();
    let area = measure(&shapes, &body).unwrap().area;
    assert!((area - 1520.0).abs() < 1e-9, "{area}");
}

/// A tube of radius `r` around a way that goes `quarters` quarter turns around the z axis at `ring` from it and rises by
/// `rise` in each of them, as a CAD program sweeps a circle along a helix. u goes around the tube, v along it.
fn tube_along_a_helix(ring: f64, r: f64, rise: f64, quarters: usize) -> geom::SplineSurface {
    let half = 0.5f64.sqrt();
    // The circle in the plane of x and z, as nine points with weights
    let ways = [(1., 0.), (1., 1.), (0., 1.), (-1., 1.), (-1., 0.), (-1., -1.), (0., -1.), (1., -1.), (1., 0.)];
    let mut points = Vec::new();
    let mut weights = Vec::new();
    let count = 2 * quarters + 1;
    for (i, (a, b)) in ways.into_iter().enumerate() {
        let (out, up) = (ring + r * a, r * b);
        for k in 0..count {
            // Every quarter turn: its beginning, the corner of its square, and its end, which begins the next one
            let turn = (k / 2) as f64 * FRAC_PI_2 + if k % 2 == 1 { FRAC_PI_2 / 2.0 } else { 0.0 };
            let far = if k % 2 == 1 { out / half } else { out };
            points.push(v(far * turn.cos(), far * turn.sin(), up + rise * k as f64 / 2.0));
            weights.push([1.0, half][i % 2] * [1.0, half][k % 2]);
        }
    }
    let knots = |quarters: usize| {
        let mut knots = vec![0.0];
        (0..=quarters).for_each(|i| knots.extend([i as f64, i as f64]));
        knots.push(quarters as f64);
        knots
    };
    geom::SplineSurface { degree_u: 2, degree_v: 2, knots_u: knots(4), knots_v: knots(quarters), points, weights }
}

/// The two ends of a long tube are far from each other along it and close in space. The first triangles run from one end
/// to the other, around the whole helix: they have to be divided there before anything is asked about their shape. Without
/// that the face of nine quarter turns needed more than four million triangles.
#[test]
fn a_tube_of_more_than_two_turns_along_a_helix() {
    let (ring, r, rise, quarters) = (5.0, 0.8, 0.75, 9);
    let surface = tube_along_a_helix(ring, r, rise, quarters);
    let mut make = Make::default();
    let spline = |curve: geom::Spline| {
        let (start, end) = (curve.knots[curve.degree], curve.knots[curve.points.len()]);
        Segment { curve: Curve::Spline(Arc::new(curve)), start, end }
    };
    let low = make.edge(spline(surface.line_at_v(0.0)));
    let seam = make.edge(spline(surface.line_at_u(0.0)));
    let high = make.edge(spline(surface.line_at_v(quarters as f64)));
    let side = |edge, forward| Side { edge, forward };
    let border = vec![side(low, true), side(seam, true), side(high, false), side(seam, false)];
    make.face(Surface::Spline(Arc::new(surface.clone())), false, vec![border]);
    make.0.solid = false;
    make.0.shells = vec![Shell { closed: false, faces: vec![0] }];

    let mut shapes = Shapes::default();
    let body = faces::body(&mut shapes, &make.0).unwrap();
    let count = body.mesh.triangles.len();
    assert!(count < 100_000, "{count} triangles");
    // The area from the surface itself, by the rule of three places of Gauss on many squares
    let places = [(-(0.6f64).sqrt(), 5.0 / 9.0), (0.0, 8.0 / 9.0), (0.6f64.sqrt(), 5.0 / 9.0)];
    let mut exact = 0.0;
    for i in 0..4 * 16 {
        for j in 0..quarters * 32 {
            for (a, wa) in places {
                for (b, wb) in places {
                    let at = surface.derivatives((i as f64 + 0.5 + a / 2.0) / 16.0, (j as f64 + 0.5 + b / 2.0) / 32.0);
                    exact += wa * wb * at.u.cross(at.v).length() / 4.0 / (16.0 * 32.0);
                }
            }
        }
    }
    // Facets within 0.002 mm of a tube of 0.8 mm lose less than half a hundredth of its area
    let facets: f64 = body
        .mesh
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| body.mesh.points[i as usize]);
            (b - a).cross(c - a).length() / 2.0
        })
        .sum();
    assert!((facets - exact).abs() < 5e-3 * exact, "{facets}, not {exact}");
    assert!(
        body.mesh
            .triangles
            .iter()
            .flatten()
            .all(|&i| { surface.nearest(body.mesh.points[i as usize]).distance.abs() < 0.002 })
    );
}

/// A sheet folded sharply along its middle, as one spline surface. The normal jumps over the fold on every way across,
/// however short: that is no winding, and dividing such ways would never end.
#[test]
fn a_fold_inside_a_face() {
    // Two strips of 5 x 4 mm, the second turned back by 143 degrees
    let line = [v(0.0, 0.0, 0.0), v(5.0, 0.0, 0.0), v(1.0, 0.0, 3.0)];
    let points = [0.0, 4.0].iter().flat_map(|y| line.map(|p| p + Vec3::Y * *y)).collect();
    let surface = geom::SplineSurface {
        degree_u: 1,
        degree_v: 1,
        knots_u: vec![0.0, 0.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 1.0, 2.0, 2.0],
        points,
        weights: Vec::new(),
    };
    let mut make = Make::default();
    let spline = |curve: geom::Spline| {
        let (start, end) = (curve.knots[curve.degree], curve.knots[curve.points.len()]);
        Segment { curve: Curve::Spline(Arc::new(curve)), start, end }
    };
    let edges = [surface.line_at_v(0.0), surface.line_at_u(1.0), surface.line_at_v(2.0), surface.line_at_u(0.0)];
    let edges = edges.map(|curve| make.edge(spline(curve)));
    let border = edges.iter().zip([true, true, false, false]).map(|(&edge, forward)| Side { edge, forward }).collect();
    make.face(Surface::Spline(Arc::new(surface)), false, vec![border]);
    make.0.solid = false;
    make.0.shells = vec![Shell { closed: false, faces: vec![0] }];
    let mut shapes = Shapes::default();
    let body = faces::body(&mut shapes, &make.0).unwrap();
    let area: f64 = body
        .mesh
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| body.mesh.points[i as usize]);
            (b - a).cross(c - a).length() / 2.0
        })
        .sum();
    assert!((area - 40.0).abs() < 0.05, "{area}");
}
