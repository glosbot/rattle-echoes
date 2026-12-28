// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::help::*;
use body::{Body, Shapes, topology};
use feature::sphere;
use feature::surface::{Cutter, Keep, Meets, patch, patch_border, stitch, trim, unstitch};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Fault, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

fn curves(border: Border) -> Vec<Segment> {
    border.into_iter().map(|(_, curve)| curve).collect()
}

fn whole_circle(place: Frame, radius: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: place, radius }, start: 0.0, end: TAU }
}

/// The edge of a sheet nearest to a point.
fn edge(shapes: &Shapes, sheet: &Body, p: Vec3) -> u32 {
    let parts = topology(shapes, sheet).expect("borders");
    let far = |edge: &body::Edge| (edge.curve.curve.point(edge.curve.nearest(p)) - p).length();
    (0..parts.edges.len()).min_by(|a, b| far(&parts.edges[*a]).total_cmp(&far(&parts.edges[*b]))).expect("one") as u32
}

/// The cover and the sheet together, whose front has not to be turned.
#[track_caller]
fn covered(shapes: &mut Shapes, sheet: &Body, p: Vec3, meets: Meets) -> (Body, Body) {
    let parts = topology(shapes, sheet).expect("borders");
    let at = edge(shapes, sheet, p);
    let cover = patch_border(shapes, sheet, &parts, at, meets).expect("a cover");
    let made = stitch(shapes, &[sheet, &cover], 1e-6, true).expect("both together");
    assert_eq!(made.bodies.len(), 1);
    // Points near the common border: the front of the sewn body is that of the cover, too
    let normal = |body: &Body, t: usize| {
        let [a, b, c] = body.mesh.triangles[t].map(|p| body.mesh.points[p as usize]);
        ((a + b + c) / 3.0, (b - a).cross(c - a))
    };
    let whole = &made.bodies[0];
    let (middle, own) = normal(&cover, 0);
    let near = (0..whole.mesh.triangles.len())
        .map(|t| normal(whole, t))
        .min_by(|a, b| (a.0 - middle).length().total_cmp(&(b.0 - middle).length()))
        .expect("a triangle");
    let first = normal(sheet, 0);
    let same = (0..whole.mesh.triangles.len()).map(|t| normal(whole, t)).find(|t| (t.0 - first.0).length() < 1e-9);
    let turned = same.is_some_and(|t| t.1.dot(first.1) < 0.0);
    assert_eq!(near.1.dot(own) > 0.0, !turned, "the front does not go on");
    (cover, made.bodies.into_iter().next().expect("one"))
}

#[test]
fn flat_borders() {
    let mut shapes = Shapes::default();
    // The curves come in any order and direction
    let mut sides = curves(rectangle([0.0, 0.0], [8.0, 5.0]));
    sides.swap(1, 2);
    sides[1] = sides[1].reversed();
    let hole = curves(circle([3.0, 2.0], 1.0));
    let body = patch(&mut shapes, &sides, std::slice::from_ref(&hole)).expect("a plate with a hole");
    area(&shapes, &body, 40.0 - PI);
    assert_eq!((size(&shapes, &body).1, size(&shapes, &body).2), (1, 5));
    // Along a wave, in a slanted plane far away
    let points = [at(0.0, 5.0, 0.0), at(3.0, 6.0, 0.0), at(6.0, 4.0, 0.0), at(9.0, 5.0, 0.0)];
    let wave = Spline::through(&points, None, None).expect("a wave");
    let (start, end) = wave.domain();
    let under: f64 = {
        // Simpson over a fine division: the area below the wave
        let f = |i: usize| {
            let t = start + (end - start) * i as f64 / 6000.0;
            let [p, way, _] = wave.derivatives(t);
            p.y * way.x
        };
        let sum: f64 = (0..3000).map(|i| f(2 * i) + 4.0 * f(2 * i + 1) + f(2 * i + 2)).sum();
        sum * (end - start) / 6000.0 / 3.0
    };
    let mut outline = curves(lines(&[[9.0, 5.0], [9.0, 0.0], [0.0, 0.0], [0.0, 5.0]], false));
    outline.push(Segment { curve: Curve::Spline(Arc::new(wave)), start, end });
    let body = patch(&mut shapes, &outline, &[]).expect("below a wave");
    near(size(&shapes, &body).0.area, under, 1e-6);
    refused(patch(&mut shapes, &outline[..3], &[]), "open");
    refused(patch(&mut shapes, &[], &[]), "no curves");
    refused(patch(&mut shapes, &sides, &[curves(circle([30.0, 2.0], 1.0))]), "outside");
    refused(patch(&mut shapes, &sides, &[hole, curves(circle([3.0, 2.0], 0.5))]), "in another");
    refused(patch(&mut shapes, &sides, &[curves(circle([8.0, 2.0], 1.0))]), "crosses");
    let bow = curves(lines(&[[0.0, 0.0], [4.0, 4.0], [4.0, 0.0], [0.0, 3.0]], true));
    refused(patch(&mut shapes, &bow, &[]), "crosses");
    let back = [line(Vec3::ZERO, Vec3::X), line(Vec3::X, Vec3::ZERO)];
    refused(patch(&mut shapes, &back, &[]), "nothing");
}

#[test]
fn borders_in_no_plane() {
    let mut shapes = Shapes::default();
    let corners = [at(0.0, 0.0, 0.0), at(4.0, 0.0, 0.0), at(4.0, 4.0, 4.0), at(0.0, 4.0, 0.0)];
    let sides: Vec<Segment> = (0..4).map(|i| line(corners[i], corners[(i + 1) % 4])).collect();
    let saddle = patch(&mut shapes, &sides, &[]).expect("a saddle");
    let same = feature::surface::ruled_between(&mut shapes, &sides[0], &sides[2].reversed()).expect("the same");
    near(size(&shapes, &saddle).0.area, size(&shapes, &same).0.area, 1e-6);
    // Two arcs and two lines: a quarter of a tube
    let arc_at = |x: f64| {
        let frame = Frame::new(at(x, 0.0, 0.0), Vec3::X, Vec3::Y).expect("a frame");
        Segment { curve: Curve::Circle { frame, radius: 5.0 }, start: 0.0, end: PI / 2.0 }
    };
    let sides = [
        arc_at(0.0),
        line(at(0.0, 0.0, 5.0), at(7.0, 0.0, 5.0)),
        arc_at(7.0),
        line(at(0.0, 5.0, 0.0), at(7.0, 5.0, 0.0)),
    ];
    let roof = patch(&mut shapes, &sides, &[]).expect("a roof");
    near(size(&shapes, &roof).0.area, PI / 2.0 * 35.0, 1e-5);
    // Three sides: a corner of a ball has one corner at each axis
    let quarter = |z: Vec3, x: Vec3| Segment {
        curve: Curve::Circle { frame: Frame::new(Vec3::ZERO, z, x).expect("a frame"), radius: 5.0 },
        start: 0.0,
        end: PI / 2.0,
    };
    let sail = [quarter(Vec3::Z, Vec3::X), quarter(Vec3::X, Vec3::Y), quarter(Vec3::Y, Vec3::Z)];
    let sail = patch(&mut shapes, &sail, &[]).expect("a sail");
    let (measure, faces, edges) = size(&shapes, &sail);
    assert_eq!((faces, edges), (1, 3));
    assert!(measure.area > 25.0 * 3.0f64.sqrt() / 2.0 && measure.area < 25.0 * PI / 2.0 * 1.1, "{}", measure.area);
    let mut five = corners.to_vec();
    five.push(at(-2.0, 2.0, 1.0));
    let five: Vec<Segment> = (0..5).map(|i| line(five[i], five[(i + 1) % 5])).collect();
    assert_eq!(patch(&mut shapes, &five, &[]).expect_err("five sides").fault, Fault::Missing);
}

#[test]
fn covers_of_open_sheets() {
    let mut shapes = Shapes::default();
    let tube = raised(&mut shapes, Frame::WORLD, circle([0.0, 0.0], 5.0), 8.0, false);
    let (lid, cup) = covered(&mut shapes, &tube, at(5.0, 0.0, 8.0), Meets::Edge);
    area(&shapes, &lid, 25.0 * PI);
    let (_, can) = covered(&mut shapes, &cup, at(5.0, 0.0, 0.0), Meets::Edge);
    assert!(can.solid);
    near(size(&shapes, &can).0.volume, 200.0 * PI, 1e-6);
    // Half a ball goes on from a tube at each end
    let (dome, cup) = covered(&mut shapes, &tube, at(5.0, 0.0, 8.0), Meets::Tangent);
    area(&shapes, &dome, 50.0 * PI);
    near(size(&shapes, &dome).0.centre.z, 8.0 + 2.5, 1e-7);
    let (_, pill) = covered(&mut shapes, &cup, at(5.0, 0.0, 0.0), Meets::Tangent);
    near(size(&shapes, &pill).0.volume, 200.0 * PI + 4.0 / 3.0 * PI * 125.0, 1e-5);
    // What was cut off from a ball comes back, the small part and the large one
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).expect("a ball");
    let parts = topology(&shapes, &ball).expect("a ball");
    let skin = unstitch(&mut shapes, &ball, &parts, &[]).expect("its skin").remove(0);
    let place = level(3.0);
    for (keep, height) in [(Keep::Back, 2.0), (Keep::Front, 8.0)] {
        let cut = trim(&mut shapes, &skin, &[Cutter::Plane(&place)], &keep).expect("a part");
        let (cap, whole) = covered(&mut shapes, &cut, at(4.0, 0.0, 3.0), Meets::Tangent);
        area(&shapes, &cap, TAU * 5.0 * height);
        near(size(&shapes, &whole).0.volume, 4.0 / 3.0 * PI * 125.0, 1e-5);
    }
    // A hole in a plate: the plate goes on
    let sheet = flat(&mut shapes, Frame::WORLD, &rectangle([-9.0, -9.0], [9.0, 9.0]), &[circle([1.0, 0.0], 3.0)]);
    let (plug, whole) = covered(&mut shapes, &sheet, at(4.0, 0.0, 0.0), Meets::Tangent);
    area(&shapes, &plug, 9.0 * PI);
    assert_eq!(size(&shapes, &whole).1, 1);
    // From a reversed sheet, too
    let back = feature::surface::reverse(&tube).expect("the back");
    let (dome, _) = covered(&mut shapes, &back, at(5.0, 0.0, 8.0), Meets::Tangent);
    area(&shapes, &dome, 50.0 * PI);
}

#[test]
fn covers_that_are_refused() {
    let mut shapes = Shapes::default();
    let sheet = flat(&mut shapes, Frame::WORLD, &rectangle([0.0, 0.0], [8.0, 5.0]), &[]);
    let mut cover = |sheet: &Body, p: Vec3, meets: Meets| {
        let parts = topology(&shapes, sheet).expect("borders");
        let at = edge(&shapes, sheet, p);
        patch_border(&mut shapes, sheet, &parts, at, meets)
    };
    refused(cover(&sheet, Vec3::ZERO, Meets::Tangent), "lead away");
    let mut shapes = Shapes::default();
    let box_open = raised(&mut shapes, Frame::WORLD, rectangle([0.0, 0.0], [8.0, 5.0]), 4.0, false);
    let parts = topology(&shapes, &box_open).expect("borders");
    let top = edge(&shapes, &box_open, at(4.0, 0.0, 4.0));
    let error = patch_border(&mut shapes, &box_open, &parts, top, Meets::Tangent).expect_err("upright walls");
    assert_eq!(error.fault, Fault::Missing);
    let lid = patch_border(&mut shapes, &box_open, &parts, top, Meets::Edge).expect("a lid");
    area(&shapes, &lid, 40.0);
    let upright = edge(&shapes, &box_open, at(0.0, 0.0, 2.0));
    refused(patch_border(&mut shapes, &box_open, &parts, upright, Meets::Edge), "between two faces");
    refused(patch_border(&mut shapes, &box_open, &parts, 99, Meets::Edge), "no edge");
    let solid = raised(&mut shapes, Frame::WORLD, circle([0.0, 0.0], 5.0), 8.0, true);
    let parts = topology(&shapes, &solid).expect("borders");
    refused(patch_border(&mut shapes, &solid, &parts, 0, Meets::Edge), "solid");
    // A nearly closed line is open, and one with a gap below the limit is not
    let gap = |by: f64| {
        let mut sides = curves(rectangle([0.0, 0.0], [8.0, 5.0]));
        sides[0].end -= by;
        sides
    };
    refused(patch(&mut shapes, &gap(1e-3), &[]), "open");
    let ring = whole_circle(level(1.0), 2.0);
    let disc = patch(&mut shapes, std::slice::from_ref(&ring), &[]).expect("a disc");
    area(&shapes, &disc, 4.0 * PI);
    assert!(matches!(shapes.surfaces[disc.mesh.surfaces[0] as usize], Surface::Plane { .. }));
}
