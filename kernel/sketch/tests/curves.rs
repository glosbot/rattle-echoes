// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves, chains and areas of drawings that are worked out by hand.

use geom::{Frame, Segment};
use num::{Fault, Vec3};
use sketch::{Curve, CurveKind, Drawing, areas, areas_together, chain, paths};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn p(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

/// A drawing whose curves hang together by the numbers of their points.
struct Pen(Drawing);

impl Pen {
    fn new(points: &[Vec3]) -> Pen {
        Pen(Drawing { points: points.to_vec(), ..Drawing::default() })
    }

    fn add(&mut self, kind: CurveKind) -> u32 {
        self.0.curves.push(Curve { kind, construction: false, reference: false });
        self.0.curves.len() as u32 - 1
    }

    fn point(&mut self, place: Vec3) -> u32 {
        self.0.points.push(place);
        self.0.points.len() as u32 - 1
    }

    fn line(&mut self, start: u32, end: u32) -> u32 {
        self.add(CurveKind::Line { start, end })
    }

    fn circle(&mut self, x: f64, y: f64, radius: f64) -> u32 {
        let centre = self.point(p(x, y));
        self.add(CurveKind::Circle { centre, radius })
    }

    /// Four lines, counter-clockwise from the lower left corner.
    fn rectangle(&mut self, x: [f64; 2], y: [f64; 2]) -> u32 {
        let corners = [p(x[0], y[0]), p(x[1], y[0]), p(x[1], y[1]), p(x[0], y[1])].map(|corner| self.point(corner));
        (0..4).map(|i| self.line(corners[i], corners[(i + 1) % 4])).min().unwrap()
    }

    fn polygon(&mut self, corners: &[Vec3]) {
        let corners: Vec<u32> = corners.iter().map(|&corner| self.point(corner)).collect();
        for (i, &corner) in corners.iter().enumerate() {
            self.line(corner, corners[(i + 1) % corners.len()]);
        }
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// The areas as size, centre in the coordinates of the sketch and number of borders.
fn found(drawing: &Drawing) -> Vec<(f64, Vec3, usize)> {
    let told = |area: &sketch::Area| (area.size, area.place.point(area.centre), area.borders.len());
    areas(drawing).unwrap().iter().map(told).collect()
}

fn agree(drawing: &Drawing, expected: &[(f64, Vec3, usize)]) {
    let found = found(drawing);
    let same =
        |a: &(f64, Vec3, usize), b: &(f64, Vec3, usize)| near(a.0, b.0) && (a.1 - b.1).length() < 1e-9 && a.2 == b.2;
    let all = found.len() == expected.len() && found.iter().zip(expected).all(|(a, b)| same(a, b));
    assert!(all, "{found:?}\ninstead of\n{expected:?}");
}

#[test]
fn areas_have_holes_with_islands_in_them() {
    let mut pen = Pen::new(&[]);
    pen.rectangle([0.0, 40.0], [0.0, 20.0]);
    pen.circle(10.0, 10.0, 6.0);
    pen.circle(10.0, 10.0, 2.0);
    pen.rectangle([28.0, 32.0], [8.0, 12.0]);
    let ring = PI * 32.0;
    let rest = 800.0 - PI * 36.0 - 16.0;
    let x = (800.0 * 20.0 - PI * 36.0 * 10.0 - 16.0 * 30.0) / rest;
    let centre = p(10.0, 10.0);
    // What lies in a hole comes before the area with the hole, the disc in the ring as well.
    agree(&pen.0, &[(16.0, p(30.0, 10.0), 1), (PI * 4.0, centre, 1), (ring, centre, 2), (rest, p(x, 10.0), 3)]);

    // The outer border runs counter-clockwise and the numbers are those of the curves.
    let areas = areas(&pen.0).unwrap();
    let numbers = |border: &sketch::Border| {
        let mut numbers: Vec<u32> = border.iter().map(|(number, _)| *number).collect();
        numbers.sort();
        numbers
    };
    assert_eq!(numbers(&areas[3].borders[0]), [0, 1, 2, 3]);
    let mut holes = areas[3].borders[1..].iter().map(numbers).collect::<Vec<_>>();
    holes.sort();
    assert_eq!(holes, [vec![4], vec![6, 7, 8, 9]]);
    for area in &areas {
        for (i, border) in area.borders.iter().enumerate() {
            assert_eq!(turning(border) > 0.0, i == 0);
        }
    }
}

/// Twice the area to the left of a border, by its points.
fn turning(border: &sketch::Border) -> f64 {
    let points: Vec<Vec3> = border
        .iter()
        .flat_map(|(_, piece)| {
            let step = (piece.end - piece.start) / 16.0;
            (0..16).map(move |i| piece.curve.point(piece.start + step * f64::from(i)))
        })
        .collect();
    (0..points.len()).map(|i| points[i].cross(points[(i + 1) % points.len()]).z).sum()
}

#[test]
fn a_crossing_cuts_curves_into_areas() {
    // Two circles through each other: two moons and a lens.
    let mut pen = Pen::new(&[]);
    pen.circle(0.0, 0.0, 5.0);
    pen.circle(6.0, 0.0, 5.0);
    let half = 0.6f64.acos();
    let lens = 2.0 * (25.0 * half - 3.0 * 4.0);
    let moon = 25.0 * PI - lens;
    let sizes: Vec<f64> = found(&pen.0).iter().map(|area| area.0).collect();
    // From one moon the other one is reached through the lens.
    assert!(sizes.len() == 3 && near(sizes[0], moon) && near(sizes[1], lens) && near(sizes[2], moon), "{sizes:?}");
}

#[test]
fn only_drawn_curves_make_areas() {
    let mut pen = Pen::new(&[]);
    pen.rectangle([0.0, 10.0], [0.0, 10.0]);
    let middle = pen.rectangle([4.0, 6.0], [-5.0, 15.0]);
    // From the right one into the middle, and from there clockwise into the lower, the left and the upper one.
    agree(
        &pen.0,
        &[
            (10.0, p(5.0, 12.5), 1),
            (40.0, p(2.0, 5.0), 1),
            (10.0, p(5.0, -2.5), 1),
            (20.0, p(5.0, 5.0), 1),
            (40.0, p(8.0, 5.0), 1),
        ],
    );
    for curve in &mut pen.0.curves[middle as usize..] {
        curve.construction = true;
    }
    agree(&pen.0, &[(100.0, p(5.0, 5.0), 1)]);

    // A circle above the plane has an area of its own there; a line that goes up has none.
    let above = pen.point(Vec3::new(5.0, 5.0, 1.0));
    pen.add(CurveKind::Circle { centre: above, radius: 1.0 });
    let low = pen.point(p(0.0, 5.0));
    pen.line(low, above);
    // The last digits off the plane do not matter.
    pen.0.points[0].z = 1e-9;
    agree(&pen.0, &[(100.0, p(5.0, 5.0), 1), (PI, Vec3::new(5.0, 5.0, 1.0), 1)]);
    assert!(areas(&pen.0).unwrap()[0].borders[0].iter().all(|(_, piece)| piece.start_point().z == 0.0));
    agree(&Drawing::default(), &[]);
}

/// Curves border areas with others at the same height. The plane comes first, then the heights as they were drawn.
#[test]
fn areas_lie_at_the_height_of_their_curves() {
    let at = |x: f64, y: f64, z: f64| Vec3::new(x, y, z);
    let mut pen = Pen::new(&[]);
    // A frame of 4 x 3 with a hole of radius 1 above, a half disc below, and a small square in the plane.
    pen.polygon(&[at(0.0, 0.0, 7.0), at(4.0, 0.0, 7.0), at(4.0, 3.0, 7.0), at(0.0, 3.0, 7.0)]);
    let centre = pen.point(at(2.0, 1.5, 7.0));
    pen.add(CurveKind::Circle { centre, radius: 1.0 });
    let [centre, start, end] = [at(0.0, 0.0, -2.5), at(3.0, 0.0, -2.5), at(-3.0, 0.0, -2.5)].map(|c| pen.point(c));
    pen.add(CurveKind::Arc { centre, start, end });
    pen.line(end, start);
    pen.rectangle([0.0, 0.5], [0.0, 0.5]);
    // The centre of a half disc lies 4 r / 3 pi from the middle.
    let expected = [
        (0.25, p(0.25, 0.25), 1),
        (PI, at(2.0, 1.5, 7.0), 1),
        (12.0 - PI, at(2.0, 1.5, 7.0), 2),
        (4.5 * PI, at(0.0, 4.0 / PI, -2.5), 1),
    ];
    agree(&pen.0, &expected);

    // On a plane that looks along x: its x is y, its y is z.
    let sketch = Frame { origin: at(100.0, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    for (area, x) in areas(&pen.0).unwrap().iter().zip([100.0, 107.0, 107.0, 97.5]) {
        assert_eq!(area.place_in(&sketch), Frame { origin: at(x, 0.0, 0.0), ..sketch });
        assert!(area.borders.iter().flatten().all(|(_, piece)| piece.start_point().z == 0.0) && area.centre.z == 0.0);
    }
}

/// Two squares side by side in the plane, a disc in a square above it, all four put together.
#[test]
fn areas_of_two_planes_put_together() {
    let mut pen = Pen::new(&[]);
    pen.rectangle([0.0, 2.0], [0.0, 1.0]);
    let [below, above] = [p(1.0, -1.0), p(1.0, 3.0)].map(|place| pen.point(place));
    let across = pen.line(below, above);
    pen.polygon(&[p(0.0, 0.0), p(4.0, 0.0), p(4.0, 4.0), p(0.0, 4.0)].map(|p| p + Vec3::Z * 7.0));
    let centre = pen.point(Vec3::new(2.0, 2.0, 7.0));
    pen.add(CurveKind::Circle { centre, radius: 1.0 });
    let all = areas(&pen.0).unwrap();
    let place = |x: f64, z: f64, size: f64| {
        let is_there =
            |area: &sketch::Area| near(area.centre.x, x) && near(area.place.origin.z, z) && near(area.size, size);
        all.iter().position(is_there).unwrap()
    };
    let (left, right) = (place(0.5, 0.0, 1.0), place(1.5, 0.0, 1.0));
    let (disc, frame) = (place(2.0, 7.0, PI), place(2.0, 7.0, 16.0 - PI));
    let told = |wanted: &[usize]| -> Vec<(f64, f64, usize)> {
        let found = areas_together(&pen.0, wanted).unwrap();
        found.iter().map(|area| (area.size, area.place.origin.z, area.borders.len())).collect()
    };
    // In the order in which they are asked for, whatever their plane is.
    assert_eq!(told(&[frame, right, disc, left]), [(16.0, 7.0, 1), (2.0, 0.0, 1)]);
    assert_eq!(told(&[left, disc, right]), [(2.0, 0.0, 1), (all[disc].size, 7.0, 1)]);
    // One that shares nothing is the one in the list.
    assert_eq!(areas_together(&pen.0, &[right, frame]).unwrap(), [all[right].clone(), all[frame].clone()]);
    let whole = areas_together(&pen.0, &[left, right]).unwrap();
    assert_eq!(whole[0].borders[0].len(), 4);
    assert!(whole[0].borders[0].iter().all(|&(number, _)| number != across));
    assert_eq!(areas_together(&pen.0, &[]).unwrap(), []);
    assert_eq!(areas_together(&pen.0, &[4]).unwrap_err().fault, Fault::Refused);
}

/// Curves that go up or stand upright border areas in their own plane, and it does not matter which way they run.
#[test]
fn areas_lie_in_the_plane_of_their_curves() {
    let at = |x: f64, y: f64, z: f64| Vec3::new(x, y, z);
    // The size, the centre and the side to which the area looks.
    let tilted = [at(0.0, 7.0, 1.0), at(2.0, 7.0, 1.0), at(2.0, 9.0, 1.5), at(0.0, 9.0, 1.5)];
    let along_x = [at(0.0, 0.0, 0.0), at(2.0, 0.0, 0.0), at(2.0, 0.0, 2.0), at(0.0, 0.0, 2.0)];
    let along_y = [at(5.0, 1.0, 1.0), at(5.0, 4.0, 1.0), at(5.0, 4.0, 3.0), at(5.0, 1.0, 3.0)];
    let expected = [
        (tilted, 17f64.sqrt(), at(1.0, 8.0, 1.25), at(0.0, -1.0, 4.0).unit().unwrap()),
        (along_x, 4.0, at(1.0, 0.0, 1.0), Vec3::Y),
        (along_y, 6.0, at(5.0, 2.5, 2.0), Vec3::X),
    ];
    for turned in [false, true] {
        let mut pen = Pen::new(&[]);
        for (mut corners, ..) in expected {
            if turned {
                corners.reverse();
            }
            pen.polygon(&corners);
        }
        let sizes = expected.map(|(_, size, centre, _)| (size, centre, 1));
        agree(&pen.0, &sizes);
        for (area, (.., out)) in areas(&pen.0).unwrap().iter().zip(expected) {
            assert!((area.place.z - out).length() < 1e-12, "{:?} instead of {out:?}", area.place.z);
        }
    }

    // A square with two sides a little higher, and one whose last corner is off the plane of the others.
    let mut pen = Pen::new(&[]);
    let corners = [at(0.0, 0.0, 3.0), at(2.0, 0.0, 3.0), at(2.0, 2.0, 3.0), at(0.0, 2.0, 3.0)];
    for i in 0..4 {
        let up = Vec3::Z * if i < 2 { 0.0 } else { 0.1 };
        let ends = [corners[i] + up, corners[(i + 1) % 4] + up].map(|corner| pen.point(corner));
        pen.line(ends[0], ends[1]);
    }
    pen.polygon(&[at(0.0, 0.0, 5.0), at(2.0, 0.0, 5.0), at(2.0, 2.0, 5.0), at(0.0, 2.0, 5.1)]);
    agree(&pen.0, &[]);
}

#[test]
fn only_the_drawn_piece_has_to_lie_in_the_plane() {
    // A chord and its arc of 0.02 radians on a circle of ten metres, tilted around the chord by 1e-8 radians. The far
    // side of the circle is 2e-4 mm off the plane, the arc itself 5e-9 mm.
    let (radius, angle, tilt) = (1e4, 0.02f64, 1e-8f64);
    let half = radius * (angle / 2.0).sin();
    let up = Vec3::new(0.0, tilt.cos(), tilt.sin());
    let origin = up * (-radius * (angle / 2.0).cos());
    let frame = Frame::new(origin, Vec3::X.cross(up), Vec3::X).unwrap();
    let curve = geom::Curve::Circle { frame, radius };
    let arc = Segment { curve, start: FRAC_PI_2 - angle / 2.0, end: FRAC_PI_2 + angle / 2.0 };
    let mut pen = Pen::new(&[p(-half, 0.0), p(half, 0.0)]);
    pen.line(0, 1);
    pen.add(CurveKind::Exact { curve: arc, start: 1, end: 0 });
    let found = areas(&pen.0).unwrap();
    // The segment of a circle: half of r² (angle - sin angle), with the series of the sine.
    let size = radius * radius / 2.0 * (angle.powi(3) / 6.0 - angle.powi(5) / 120.0);
    assert!(found.len() == 1 && (found[0].size - size).abs() < 1e-5, "{found:?} instead of {size}");
}

#[test]
fn a_hundred_metres_away_everything_is_the_same() {
    let (x, y) = (1e5, -1e5);
    let mut pen = Pen::new(&[]);
    let first = pen.rectangle([x, x + 10.0], [y, y + 10.0]);
    pen.circle(x + 5.0, y + 5.0, 2.0);
    let found = found(&pen.0);
    let sizes = [4.0 * PI, 100.0 - 4.0 * PI];
    assert!(found.len() == 2 && found.iter().zip(sizes).all(|(area, size)| (area.0 - size).abs() < 1e-8), "{found:?}");
    assert!(found.iter().all(|area| (area.1 - p(x + 5.0, y + 5.0)).length() < 1e-8), "{found:?}");
    assert_eq!(chain(&pen.0, first, false).unwrap(), [0, 1, 2, 3]);
}

#[test]
fn a_number_without_a_point_or_a_curve_is_a_broken_drawing() {
    let straight =
        Segment { curve: geom::Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 0.0, end: 1.0 };
    let kinds = [
        CurveKind::Line { start: 0, end: 7 },
        CurveKind::Circle { centre: 7, radius: 1.0 },
        CurveKind::Arc { centre: 7, start: 0, end: 1 },
        CurveKind::Ellipse { centre: 7, major: Vec3::X, minor: 0.5, ends: None },
        CurveKind::Fitted { points: vec![0, 1, 7], closed: false, directions: [None, None] },
        CurveKind::Control { points: vec![0, 1, 7], degree: 2, closed: false },
        CurveKind::Exact { curve: straight, start: 0, end: 7 },
    ];
    for kind in kinds {
        let mut pen = Pen::new(&[p(0.0, 0.0), p(1.0, 0.0)]);
        let curve = pen.add(kind.clone());
        let faults = [
            pen.0.segment(curve).unwrap_err().fault,
            areas(&pen.0).unwrap_err().fault,
            chain(&pen.0, curve, false).unwrap_err().fault,
            paths(&pen.0, &[curve]).unwrap_err().fault,
        ];
        assert_eq!(faults, [Fault::Broken; 4], "{kind:?}");
    }
    assert_eq!(chain(&Drawing::default(), 0, true).unwrap_err().fault, Fault::Broken);
    assert_eq!(paths(&Drawing::default(), &[0]).unwrap_err().fault, Fault::Broken);
    assert!(paths(&Drawing::default(), &[]).unwrap().is_empty());
}

#[test]
fn arcs_run_counter_clockwise_from_their_start() {
    let mut pen = Pen::new(&[p(1.0, 1.0), p(4.0, 1.0), p(1.0, 4.0)]);
    let quarter = pen.add(CurveKind::Arc { centre: 0, start: 1, end: 2 });
    let rest = pen.add(CurveKind::Arc { centre: 0, start: 2, end: 1 });
    let whole = pen.add(CurveKind::Arc { centre: 0, start: 1, end: 1 });
    let length = |curve| pen.0.segment(curve).unwrap().length();
    assert!(near(length(quarter), 3.0 * FRAC_PI_2) && near(length(rest), 9.0 * FRAC_PI_2));
    assert!(near(length(whole), 3.0 * TAU));
    let segment = pen.0.segment(quarter).unwrap();
    let middle = segment.curve.point((segment.start + segment.end) / 2.0);
    assert!((middle - p(1.0 + 3.0 * 0.5f64.sqrt(), 1.0 + 3.0 * 0.5f64.sqrt())).length() < 1e-12);

    pen.0.points[2] = p(1.0, 4.1);
    assert_eq!(pen.0.segment(quarter).unwrap_err().fault, Fault::Refused);
    assert_eq!(pen.0.segment(9).unwrap_err().fault, Fault::Broken);
    pen.0.points.truncate(2);
    assert_eq!(pen.0.segment(quarter).unwrap_err().fault, Fault::Broken);
}

#[test]
fn ellipses_run_counter_clockwise_too() {
    // The longer axis points up, so the start on it is at the top.
    let mut pen = Pen::new(&[p(2.0, 3.0), p(2.0, 8.0), p(-1.0, 3.0)]);
    let whole = pen.add(CurveKind::Ellipse { centre: 0, major: p(0.0, 5.0), minor: 3.0, ends: None });
    let quarter = pen.add(CurveKind::Ellipse { centre: 0, major: p(0.0, 5.0), minor: 3.0, ends: Some([1, 2]) });
    let whole = pen.0.segment(whole).unwrap();
    assert!((whole.start_point() - p(2.0, 8.0)).length() < 1e-12 && near(whole.end - whole.start, TAU));
    let quarter = pen.0.segment(quarter).unwrap();
    assert!((quarter.start_point() - p(2.0, 8.0)).length() < 1e-12);
    assert!((quarter.end_point() - p(-1.0, 3.0)).length() < 1e-12);
    assert!(near(quarter.end - quarter.start, FRAC_PI_2));
}

#[test]
fn splines_go_through_or_along_their_points() {
    let points = [p(0.0, 0.0), p(4.0, 3.0), p(9.0, -1.0), p(12.0, 5.0), p(3.0, 9.0)];
    let mut pen = Pen::new(&points);
    let all: Vec<u32> = (0..5).collect();
    let fitted = |points: Vec<u32>, closed| CurveKind::Fitted { points, closed, directions: [None, None] };
    let open = pen.add(fitted(all.clone(), false));
    let closed = pen.add(fitted(all.clone(), true));
    let back = pen.add(fitted(vec![0, 1, 2, 3, 4, 0], false));
    for curve in [open, closed, back] {
        let segment = pen.0.segment(curve).unwrap();
        for point in points {
            assert!((segment.curve.point(segment.nearest(point)) - point).length() < 1e-9);
        }
        let gap = (segment.end_point() - segment.start_point()).length();
        assert!(if curve == open { near(gap, points[4].length()) } else { gap < 1e-9 });
    }
    // Back at its first point, the spline is the closed one.
    assert_eq!(pen.0.segment(closed).unwrap(), pen.0.segment(back).unwrap());

    // Three control points of degree 2 are a parabola: its middle is a quarter, a half and a quarter of them.
    let along = pen.add(CurveKind::Control { points: vec![0, 1, 2], degree: 2, closed: false });
    let segment = pen.0.segment(along).unwrap();
    assert!((segment.start_point() - points[0]).length() < 1e-12 && (segment.end_point() - points[2]).length() < 1e-12);
    let middle = segment.curve.point((segment.start + segment.end) / 2.0);
    assert!((middle - p(4.25, 1.25)).length() < 1e-12);

    // A closed one of degree 3 begins at a sixth, two thirds and a sixth of three neighbours, without a kink.
    let round = pen.add(CurveKind::Control { points: all, degree: 3, closed: true });
    let segment = pen.0.segment(round).unwrap();
    let start = (points[0] + points[1] * 4.0 + points[2]) / 6.0;
    assert!((segment.start_point() - start).length() < 1e-12 && (segment.end_point() - start).length() < 1e-12);
    let ways = [segment.start, segment.end].map(|t| segment.curve.derivatives(t)[1]);
    assert!((ways[0] - ways[1]).length() < 1e-9);

    let few = pen.add(CurveKind::Control { points: vec![0, 1], degree: 3, closed: false });
    assert_eq!(pen.0.segment(few).unwrap_err().fault, Fault::Refused);
}

/// A slot of two lines and two half circles, a line that touches nothing, and a line from the slot's corner.
fn slot() -> Pen {
    let points = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 4.0), p(0.0, 4.0), p(10.0, 2.0), p(0.0, 2.0)];
    let mut pen = Pen::new(&points);
    pen.line(0, 1);
    pen.line(2, 3);
    pen.add(CurveKind::Arc { centre: 4, start: 1, end: 2 });
    pen.add(CurveKind::Arc { centre: 5, start: 3, end: 0 });
    pen
}

#[test]
fn chains_follow_the_ends_of_the_curves() {
    let mut pen = slot();
    // All around, in the direction of the curve that was asked for.
    assert_eq!(chain(&pen.0, 0, false).unwrap(), [0, 2, 1, 3]);
    assert_eq!(chain(&pen.0, 2, true).unwrap(), [2, 1, 3, 0]);
    let far = [pen.point(p(20.0, 0.0)), pen.point(p(25.0, 0.0))];
    let alone = pen.line(far[0], far[1]);
    assert_eq!(chain(&pen.0, alone, false).unwrap(), [alone]);
    let circle = pen.circle(22.0, 0.0, 2.0);
    assert_eq!(chain(&pen.0, circle, false).unwrap(), [circle]);

    // An open chain begins at its end, wherever the walk began. Two points in one place count as one.
    let corner = pen.point(p(25.0, 0.0));
    let up = pen.point(p(25.0, 5.0));
    let left = pen.point(p(20.0, 5.0));
    let second = pen.line(corner, up);
    let third = pen.line(left, up);
    assert_eq!(chain(&pen.0, second, false).unwrap(), [alone, second, third]);
    assert_eq!(chain(&pen.0, third, false).unwrap(), [third, second, alone]);
    assert_eq!(chain(&pen.0, second, true).unwrap(), [second]);

    // At a fork nobody can tell the way, except along the tangent.
    let away = pen.point(p(10.0, -9.0));
    let fork = pen.line(1, away);
    assert_eq!(chain(&pen.0, 0, false).unwrap_err().fault, Fault::Refused);
    assert_eq!(chain(&pen.0, 0, true).unwrap(), [0, 2, 1, 3]);
    pen.0.curves[fork as usize].construction = true;
    assert_eq!(chain(&pen.0, 0, false).unwrap(), [0, 2, 1, 3]);
}

#[test]
fn paths_are_closed_or_open_runs_of_the_given_curves() {
    let mut pen = slot();
    let ends = [pen.point(p(20.0, 0.0)), pen.point(p(25.0, 0.0)), pen.point(p(25.0, 5.0))];
    let first = pen.line(ends[1], ends[0]);
    let second = pen.line(ends[1], ends[2]);
    let numbers = |curves: &[u32]| -> Vec<Vec<u32>> {
        let paths = paths(&pen.0, curves).unwrap();
        for border in &paths {
            for pair in border.windows(2) {
                assert!((pair[0].1.end_point() - pair[1].1.start_point()).length() < 1e-9);
            }
        }
        paths.iter().map(|border| border.iter().map(|(number, _)| *number).collect()).collect()
    };
    assert_eq!(numbers(&[1, second, 0, 2, 3, first]), [vec![1, 3, 0, 2], vec![first, second]]);
    // Without the fourth curve the slot is open, and only the given curves count.
    assert_eq!(numbers(&[0, 2, 1]), [vec![0, 2, 1]]);
    assert_eq!(numbers(&[3, 2]), [vec![3], vec![2]]);
    assert_eq!(numbers(&[]), Vec::<Vec<u32>>::new());
    // The first given curve of a run keeps its direction.
    let border = &paths(&pen.0, &[second, first]).unwrap()[0];
    assert!((border[0].1.start_point() - p(20.0, 0.0)).length() < 1e-12);
    assert!((border[1].1.end_point() - p(25.0, 5.0)).length() < 1e-12);
    // A curve given twice would be walked twice.
    assert_eq!(paths(&pen.0, &[0, 0]).unwrap_err().fault, Fault::Refused);
}
