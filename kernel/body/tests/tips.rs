// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that hold both tips of a surface, and faces over almost all of a sphere. The areas are worked out by hand.

use body::exact::{Body, Edge, Face, Loop, Shell, Side};
use body::{Shapes, faces, measure};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Error, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// A lemon or an apple: an arc of the radius 30 mm whose middle lies behind the axis or before it,
/// turned around it. In the axis itself it makes a sphere.
#[derive(Clone, Copy)]
struct Turned {
    /// How far the middle of the arc lies from the axis; negative behind it.
    out: f64,
    /// The angle of the arc at which it ends in the axis, 0 is the place farthest out.
    tip: f64,
}

const RADIUS: f64 = 30.0;

impl Turned {
    fn new(out: f64) -> Turned {
        Turned { out, tip: (-out / RADIUS).acos() }
    }

    /// How far a place lies beside the surface, and the normal there. Of a lemon only the part of the ring beyond the axis
    /// is there, of an apple the part before it.
    fn look(&self, p: Vec3) -> (f64, Vec3) {
        let x = Vec3::new(p.x, p.y, 0.0).unit().unwrap_or(Vec3::X);
        let away = p - x * self.out;
        (away.length() - RADIUS, away.unit().unwrap())
    }

    fn surface(&self) -> Surface {
        if self.out == 0.0 {
            return Surface::Sphere { frame: Frame::WORLD, radius: RADIUS };
        }
        let mut arc = self.meridian(0.0, -self.tip, self.tip).to_spline();
        let last = arc.points.len() - 1;
        for end in [0, last] {
            arc.points[end].x = 0.0;
        }
        Surface::Spline(Arc::new(SplineSurface::revolved(&arc, &Frame::WORLD, 0.0, TAU)))
    }

    /// The arc at an angle around the axis.
    fn meridian(&self, u: f64, from: f64, to: f64) -> Segment {
        let x = Vec3::new(u.cos(), u.sin(), 0.0);
        let frame = Frame { origin: x * self.out, x, y: Vec3::Z, z: x.cross(Vec3::Z) };
        Segment { curve: Curve::Circle { frame, radius: RADIUS }, start: from, end: to }
    }

    /// The circle at an angle of the arc.
    fn parallel(&self, a: f64, from: f64, to: f64) -> Segment {
        let frame = Frame { origin: Vec3::Z * (RADIUS * a.sin()), ..Frame::WORLD };
        let curve = Curve::Circle { frame, radius: self.out + RADIUS * a.cos() };
        Segment { curve, start: from, end: to }
    }

    /// The area between two parallels and two meridians.
    fn area(&self, u: [f64; 2], a: [f64; 2]) -> f64 {
        (u[1] - u[0]) * RADIUS * (self.out * (a[1] - a[0]) + RADIUS * (a[1].sin() - a[0].sin()))
    }

    fn whole(&self) -> f64 {
        self.area([0.0, TAU], [-self.tip, self.tip])
    }
}

/// The whole surface with these windows cut out of it, each from u to u and from angle to angle, as a sheet. A window
/// that reaches a tip has three sides.
fn with_windows(shape: Turned, windows: &[[f64; 4]]) -> Body {
    let mut body = Body::default();
    let mut loops = Vec::new();
    for &[u0, u1, a0, a1] in windows {
        // The face lies outside of the window, so this one is walked clockwise
        let mut walk = Vec::new();
        for (curve, height) in [
            (shape.meridian(u0, a0, a1), 0.0),
            (shape.parallel(a1, u0, u1), a1),
            (shape.meridian(u1, a1, a0), 0.0),
            (shape.parallel(a0, u1, u0), a0),
        ] {
            if height.abs() < shape.tip {
                walk.push(curve);
            }
        }
        let first = body.corners.len() as u32;
        let count = walk.len() as u32;
        let mut sides = Vec::new();
        for (i, curve) in (0u32..).zip(walk) {
            body.corners.push(curve.start_point());
            sides.push(Side { edge: body.edges.len() as u32, forward: true });
            body.edges.push(Edge { curve, start: first + i, end: first + (i + 1) % count });
        }
        loops.push(Loop::Edges(sides));
    }
    let surface = shape.surface();
    body.faces.push(Face { name: String::new(), color: None, surface, flipped: false, loops });
    body.shells.push(Shell { closed: windows.is_empty(), faces: vec![0] });
    body
}

/// Makes the face and compares its area, summed over its triangles, with the one worked out by hand.
fn expect(name: &str, shape: Turned, windows: &[[f64; 4]]) {
    let mut shapes = Shapes::default();
    let start = std::time::Instant::now();
    let exact = with_windows(shape, windows);
    let made = faces::body(&mut shapes, &exact).unwrap_or_else(|error: Error| panic!("{name}: {error}"));
    let mesh = &made.mesh;
    println!("{name}: {} triangles in {:?}", mesh.triangles.len(), start.elapsed());
    let gone: f64 = windows.iter().map(|&[u0, u1, a0, a1]| shape.area([u0, u1], [a0, a1])).sum();
    let area = shape.whole() - gone;
    let corner = |i: u32| mesh.points[i as usize];
    let mut found = 0.0;
    for t in &mesh.triangles {
        let [a, b, c] = t.map(corner);
        let across = (b - a).cross(c - a);
        found += across.length() / 2.0;
        let middle = (a + b + c) / 3.0;
        let (beside, normal) = shape.look(middle);
        assert!(beside.abs() < 0.0021, "{name}: a triangle {beside} mm beside its surface at {middle:?}");
        let size = [b - a, c - b, a - c].iter().map(|side| side.length()).fold(0.0, f64::max);
        let turned = normal.dot(across);
        assert!(turned > -1e-5 * size * size, "{name}: a triangle at {middle:?} looks inwards");
    }
    assert!(
        (found - area).abs() < 3e-4 * area,
        "{name}: the area {found} for {area}, {} triangles",
        mesh.triangles.len()
    );
    let exactly = measure(&shapes, &made).unwrap().area;
    assert!((exactly - area).abs() < 1e-5 * area, "{name}: measured as {exactly} instead of {area}");
    // Every side has a neighbour but for those along the windows
    let mut sides: Vec<[u32; 2]> =
        mesh.triangles.iter().flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]]).collect();
    sides.sort_unstable();
    let free = sides.iter().filter(|[a, b]| sides.binary_search(&[*b, *a]).is_err());
    let long: f64 = free.map(|side| (corner(side[0]) - corner(side[1])).length()).sum();
    let borders: f64 = exact.edges.iter().map(|edge| edge.curve.length()).sum();
    assert!((long - borders).abs() < 1e-3 * borders.max(1e-9), "{name}: free sides {long} mm long, borders {borders}");
}

const LEMON: f64 = -12.0;
const APPLE: f64 = 12.0;

#[test]
fn a_whole_lemon_and_a_whole_apple() {
    expect("lemon", Turned::new(LEMON), &[]);
    expect("apple", Turned::new(APPLE), &[]);
}

/// A ball stretched to the half axes 27, 28.5 and 30 mm. The box around it is that of its points, so they lie at its ends.
#[test]
fn the_box_around_a_stretched_ball() {
    let half = Vec3::new(27.0, 28.5, 30.0);
    let mut arc = Turned { out: 0.0, tip: FRAC_PI_2 }.meridian(0.0, -FRAC_PI_2, FRAC_PI_2).to_spline();
    let last = arc.points.len() - 1;
    for end in [0, last] {
        arc.points[end].x = 0.0;
    }
    let mut surface = SplineSurface::revolved(&arc, &Frame::WORLD, 0.0, TAU);
    surface.points.iter_mut().for_each(|p| *p = Vec3::new(p.x * half.x, p.y * half.y, p.z * half.z) / RADIUS);
    let mut exact = with_windows(Turned::new(LEMON), &[]);
    exact.faces[0].surface = Surface::Spline(Arc::new(surface));
    let mut shapes = Shapes::default();
    let made = faces::body(&mut shapes, &exact).unwrap();
    let found = measure(&shapes, &made).unwrap();
    assert!((found.high - half).length() < 1e-6 && (found.low + half).length() < 1e-6, "{found:?}");
}

#[test]
fn one_window_leaves_both_tips_in_the_face() {
    for (name, out) in [("lemon", LEMON), ("apple", APPLE), ("a lemon that is almost a ball", -0.01)] {
        expect(name, Turned::new(out), &[[0.3, 1.1, -0.2, 0.4]]);
        // Across the place where the angle around the axis begins again
        expect(name, Turned::new(out), &[[-0.4, 0.6, -0.5, 0.3]]);
    }
}

#[test]
fn windows_that_leave_no_straight_way_between_them() {
    for out in [LEMON, APPLE] {
        let rows: Vec<[f64; 4]> = (0..3)
            .flat_map(|row| {
                (0..5).map(move |i| {
                    let (u, a) = (TAU / 5.0 * (f64::from(i) + 0.5 * f64::from(row)), -0.5 + 0.4 * f64::from(row));
                    [u, u + 0.8, a, a + 0.25]
                })
            })
            .collect();
        expect("rows of windows", Turned::new(out), &rows);
    }
}

#[test]
fn a_slit_from_near_one_tip_to_near_the_other() {
    for out in [LEMON, APPLE] {
        let shape = Turned::new(out);
        let end = shape.tip - 0.02;
        expect("slit", shape, &[[1.0, 1.01, -end, end]]);
    }
}

#[test]
fn a_window_that_ends_in_a_tip() {
    for out in [LEMON, APPLE] {
        let shape = Turned::new(out);
        expect("at the lower tip", shape, &[[0.5, 1.5, -shape.tip, 0.1]]);
        expect("at the upper tip", shape, &[[0.5, 1.5, 0.1, shape.tip]]);
        expect("one at the tip, one beside", shape, &[[0.5, 1.5, 0.1, shape.tip], [2.0, 3.0, -0.4, 0.2]]);
    }
}

#[test]
fn a_piece_is_missing_from_tip_to_tip() {
    for out in [LEMON, APPLE] {
        let shape = Turned::new(out);
        for (from, to) in [(0.5, 1.5), (0.5, 4.5), (0.5, 0.6), (-0.3, 0.3)] {
            expect("from tip to tip", shape, &[[from, to, -shape.tip, shape.tip]]);
        }
    }
}

#[test]
fn a_sphere_with_narrow_slits() {
    let ball = Turned { out: 0.0, tip: FRAC_PI_2 };
    expect("a small window", ball, &[[0.0, 0.01, 0.0, 0.01]]);
    // Around almost all of the ball, so narrow that no place far from the borders lies in it
    // Two holes opposite to each other: the way out of the face is through a hole of 0.6 or 3 mm in a ball of 60
    for wide in [0.02, 0.05, 0.1] {
        let half = wide / 2.0;
        expect("two small holes", ball, &[[0.0, wide, -half, half], [PI, PI + wide, -half, half]]);
    }
    expect("a slit around", ball, &[[0.1, 6.2, 0.1, 0.1001]]);
    expect("a slit from pole to pole", ball, &[[0.1, 0.1002, -1.5, 1.5]]);
    let many: Vec<[f64; 4]> =
        (0..7).map(|i| [0.1, 6.2, -1.2 + 0.4 * f64::from(i), -1.1999 + 0.4 * f64::from(i)]).collect();
    expect("seven slits", ball, &many);
}
