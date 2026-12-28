// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that are pushed, moved, replaced and taken away, with sizes worked out by hand.

use body::{Body, Shapes, Topology, cut, join, measure, topology};
use feature::{
    Axis, Bevel, BevelSize, End, Extrude, Radius, Rounding, Target, chamfer, cone, cuboid, delete_face, extrude,
    fillet, move_face, offset_face, open_face, replace_face, round_face, turn,
};
use geom::{Frame, Surface};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::PI;

fn at(x: f64, y: f64, z: f64) -> Frame {
    Frame { origin: Vec3::new(x, y, z), ..Frame::WORLD }
}

/// A block from the origin, with its corner there.
fn block(shapes: &mut Shapes, from: [f64; 3], size: [f64; 3]) -> Body {
    let [x, y, z] = size;
    let middle = at(from[0] + x / 2.0, from[1] + y / 2.0, from[2] + z / 2.0);
    cuboid(shapes, &middle, Vec3::new(x, y, z)).unwrap()
}

fn pin(shapes: &mut Shapes, from: [f64; 3], radius: f64, height: f64) -> Body {
    let [x, y, z] = from;
    let end = |z: f64| End { centre: Vec3::new(x, y, z), radius };
    cone(shapes, end(z), end(z + height)).unwrap()
}

/// The faces whose surface fits, by a rule about a point on it and its normal.
fn on_plane(shapes: &Shapes, parts: &Topology, p: [f64; 3], normal: [f64; 3]) -> u32 {
    let (p, n) = (Vec3::new(p[0], p[1], p[2]), Vec3::new(normal[0], normal[1], normal[2]));
    let fits = |face: &body::Face| {
        let Surface::Plane { frame } = &shapes.surfaces[face.surface as usize] else { return false };
        let out = if face.reversed { -frame.z } else { frame.z };
        frame.local(p).z.abs() < 1e-6 && out.dot(n) > 0.999
    };
    parts.faces.iter().position(fits).unwrap() as u32
}

fn round_ones(shapes: &Shapes, parts: &Topology) -> Vec<u32> {
    let round = |i: &usize| !matches!(shapes.surfaces[parts.faces[*i].surface as usize], Surface::Plane { .. });
    (0..parts.faces.len()).filter(round).map(|i| i as u32).collect()
}

#[track_caller]
fn volume(shapes: &Shapes, body: &Body, wanted: f64, faces: usize) {
    let own = measure(shapes, body).unwrap().volume;
    assert!((own - wanted).abs() < 1e-6 * wanted, "{own} instead of {wanted}");
    assert_eq!(topology(shapes, body).unwrap().faces.len(), faces);
}

#[test]
fn a_block_grows_and_shrinks() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [0.0; 3], [40.0, 30.0, 10.0]);
    let parts = topology(&shapes, &body).unwrap();
    let top = on_plane(&shapes, &parts, [0.0, 0.0, 10.0], [0.0, 0.0, 1.0]);
    let side = on_plane(&shapes, &parts, [40.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let higher = offset_face(&mut shapes, &body, &parts, &[(top, 5.0)]).unwrap();
    volume(&shapes, &higher, 40.0 * 30.0 * 15.0, 6);
    let both = offset_face(&mut shapes, &body, &parts, &[(top, -4.0), (side, 2.0)]).unwrap();
    volume(&shapes, &both, 42.0 * 30.0 * 6.0, 6);
    let error = offset_face(&mut shapes, &body, &parts, &[(top, -10.0)]).unwrap_err();
    assert_eq!(error.fault, Fault::Refused, "{error}");
    let error = offset_face(&mut shapes, &body, &parts, &[(top, -12.0)]).unwrap_err();
    assert_eq!(error.fault, Fault::Refused, "{error}");
    let tilt = turn(&Axis { origin: Vec3::new(20.0, 0.0, 10.0), direction: Vec3::Y }, -0.2).unwrap();
    let tilted = move_face(&mut shapes, &body, &parts, &[top], &tilt).unwrap();
    volume(&shapes, &tilted, 40.0 * 30.0 * 10.0, 6);
}

#[test]
fn a_hole_goes_moves_and_widens() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [40.0, 30.0, 10.0]);
    let tool = pin(&mut shapes, [15.0, 12.0, -1.0], 4.0, 12.0);
    let body = cut(&shapes, &plate, &[&tool]).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let wall = round_ones(&shapes, &parts);
    let whole = delete_face(&mut shapes, &body, &parts, &wall).unwrap();
    volume(&shapes, &whole, 12000.0, 6);
    let wide = offset_face(&mut shapes, &body, &parts, &[(wall[0], -2.0)]).unwrap();
    volume(&shapes, &wide, 12000.0 - PI * 360.0, 7);
    let wide = round_face(&mut shapes, &body, &parts, &wall, 5.0).unwrap();
    volume(&shapes, &wide, 12000.0 - PI * 250.0, 7);
    let shift = Matrix { origin: Vec3::new(10.0, 3.0, 0.0), ..Matrix::IDENTITY };
    let moved = move_face(&mut shapes, &body, &parts, &wall, &shift).unwrap();
    volume(&shapes, &moved, 12000.0 - PI * 160.0, 7);
    // Half beyond the side
    let shift = Matrix { origin: Vec3::new(25.0, 0.0, 0.0), ..Matrix::IDENTITY };
    let half = move_face(&mut shapes, &body, &parts, &wall, &shift).unwrap();
    // The side is now two faces
    volume(&shapes, &half, 12000.0 - PI * 80.0, 8);
    let shift = Matrix { origin: Vec3::new(60.0, 0.0, 0.0), ..Matrix::IDENTITY };
    let error = move_face(&mut shapes, &body, &parts, &wall, &shift).unwrap_err();
    assert_eq!(error.fault, Fault::Refused, "{error}");
}

#[test]
fn roundings_and_bevels_go() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [0.0; 3], [40.0, 30.0, 10.0]);
    let parts = topology(&shapes, &body).unwrap();
    let sets: [Vec<u32>; 3] = [
        vec![0],
        (0..12)
            .filter(|e| {
                parts.edges[*e as usize].curve.start_point().z + parts.edges[*e as usize].curve.end_point().z > 19.0
            })
            .collect(),
        (0..12).collect(),
    ];
    for edges in sets {
        let rounding = Rounding { edges: edges.clone(), radius: Radius::Constant(2.0), smooth: false };
        let rounded = fillet(&mut shapes, &body, &parts, &[rounding], true).unwrap();
        let own = topology(&shapes, &rounded).unwrap();
        let round = round_ones(&shapes, &own);
        let sharp = delete_face(&mut shapes, &rounded, &own, &round).unwrap_or_else(|e| panic!("{edges:?}: {e}"));
        volume(&shapes, &sharp, 12000.0, 6);
        let other = Rounding { edges: edges.clone(), radius: Radius::Constant(3.0), smooth: false };
        let wanted = fillet(&mut shapes, &body, &parts, &[other], true).unwrap();
        let wanted = measure(&shapes, &wanted).unwrap().volume;
        let count = own.faces.len();
        let more = round_face(&mut shapes, &rounded, &own, &round, 3.0).unwrap_or_else(|e| panic!("{edges:?}: {e}"));
        volume(&shapes, &more, wanted, count);
        let bevel = Bevel { edges: edges.clone(), size: BevelSize::Equal(2.0) };
        let bevelled = chamfer(&mut shapes, &body, &parts, &[bevel]).unwrap();
        let own = topology(&shapes, &bevelled).unwrap();
        let slanted: Vec<u32> = (0..own.faces.len() as u32)
            .filter(|i| {
                let Surface::Plane { frame } = &shapes.surfaces[own.faces[*i as usize].surface as usize] else {
                    return true;
                };
                [frame.z.x, frame.z.y, frame.z.z].iter().all(|x| x.abs() < 0.99)
            })
            .collect();
        let sharp = delete_face(&mut shapes, &bevelled, &own, &slanted).unwrap_or_else(|e| panic!("{edges:?}: {e}"));
        volume(&shapes, &sharp, 12000.0, 6);
    }
}

#[test]
fn a_rounded_block_follows() {
    let mut shapes = Shapes::default();
    for all in [false, true] {
        let body = block(&mut shapes, [0.0; 3], [40.0, 30.0, 10.0]);
        let long = block(&mut shapes, [0.0; 3], [40.0, 30.0, 14.0]);
        let round = |body: &Body, shapes: &mut Shapes| {
            let parts = topology(shapes, body).unwrap();
            let top = |e: &u32| {
                all || (parts.edges[*e as usize].curve.start_point().z > 9.0
                    && parts.edges[*e as usize].curve.end_point().z > 9.0)
            };
            let edges = (0..12).filter(top).collect();
            fillet(shapes, body, &parts, &[Rounding { edges, radius: Radius::Constant(2.0), smooth: false }], true)
                .unwrap()
        };
        let (rounded, wanted) = (round(&body, &mut shapes), round(&long, &mut shapes));
        let own = topology(&shapes, &rounded).unwrap();
        let top = on_plane(&shapes, &own, [0.0, 0.0, 10.0], [0.0, 0.0, 1.0]);
        let pulled = offset_face(&mut shapes, &rounded, &own, &[(top, 4.0)]).unwrap();
        let wanted = measure(&shapes, &wanted).unwrap().volume;
        volume(&shapes, &pulled, wanted, own.faces.len());
    }
}

#[test]
fn a_boss_through_things() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [40.0, 30.0, 10.0]);
    let boss = block(&mut shapes, [5.0, 5.0, 10.0], [10.0, 10.0, 5.0]);
    let body = join(&shapes, &[&plate, &boss]).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let top = on_plane(&shapes, &parts, [6.0, 6.0, 15.0], [0.0, 0.0, 1.0]);
    // Down into the plate: a pocket, and further a hole
    let pocket = offset_face(&mut shapes, &body, &parts, &[(top, -8.0)]).unwrap();
    volume(&shapes, &pocket, 12000.0 - 300.0, 11);
    let hole = offset_face(&mut shapes, &body, &parts, &[(top, -16.0)]).unwrap();
    volume(&shapes, &hole, 12000.0 - 1000.0, 10);
    let walls: Vec<u32> = (0..parts.faces.len() as u32).filter(|i| parts.faces[*i as usize].centre.z > 10.0).collect();
    assert_eq!(walls.len(), 5);
    let flat = delete_face(&mut shapes, &body, &parts, &walls).unwrap();
    volume(&shapes, &flat, 12000.0, 6);
    let slope = Frame::around(Vec3::new(10.0, 10.0, 20.0), Vec3::new(1.0, 0.0, 4.0)).unwrap();
    let cut =
        replace_face(&mut shapes, &body, &parts, &[top], Target::Surface(&Surface::Plane { frame: slope })).unwrap();
    volume(&shapes, &cut, 12000.0 + 1000.0, 11);
    let error = delete_face(&mut shapes, &body, &parts, &[top]).unwrap_err();
    assert_eq!(error.fault, Fault::Refused, "{error}");
}

/// What no judge refuses of itself: OpenCascade gives a hole of 1 mm where the wall of one of 4 mm goes in by 5 mm, and a
/// cut that misses the plate is no error there.
#[test]
fn what_does_not_close_is_refused_with_its_place() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [40.0, 30.0, 10.0]);
    let tool = pin(&mut shapes, [15.0, 12.0, -1.0], 4.0, 12.0);
    let body = cut(&shapes, &plate, &[&tool]).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let wall = round_ones(&shapes, &parts);
    let top = on_plane(&shapes, &parts, [0.0, 0.0, 10.0], [0.0, 0.0, 1.0]);
    let count = shapes.surfaces.len();
    let mut errors = Vec::new();
    // Exactly the radius, and more
    for by in [4.0, 5.0] {
        errors.push(offset_face(&mut shapes, &body, &parts, &[(wall[0], by)]).unwrap_err());
    }
    // The hole touches the side in a line: the plate would hang together there without any thickness. OpenCascade gives
    // such a body; here it is refused, as every body that touches itself.
    errors.push(round_face(&mut shapes, &body, &parts, &wall, 12.0).unwrap_err());
    // The top stands upright. On its head, by 170 degrees, it lies in the plane that leans by 10, so that is a body.
    let axis = Axis { origin: Vec3::new(20.0, 0.0, 10.0), direction: Vec3::Y };
    let matrix = turn(&axis, 90.0_f64.to_radians()).unwrap();
    errors.push(move_face(&mut shapes, &body, &parts, &[top], &matrix).unwrap_err());
    // A plane that never meets two neighbours, and one that lies below the bottom
    let upright = Surface::Plane { frame: Frame::around(Vec3::new(60.0, 0.0, 0.0), Vec3::X).unwrap() };
    let low = Surface::Plane { frame: at(0.0, 0.0, -3.0) };
    for surface in [&upright, &low] {
        errors.push(replace_face(&mut shapes, &body, &parts, &[top], Target::Surface(surface)).unwrap_err());
    }
    // A surface body that ends inside of the block
    let other = block(&mut shapes, [10.0, -5.0, 0.0], [20.0, 45.0, 14.0]);
    let own = topology(&shapes, &other).unwrap();
    let roof = on_plane(&shapes, &own, [20.0, 0.0, 14.0], [0.0, 0.0, 1.0]);
    let others: Vec<u32> = (0..6).filter(|face| *face != roof).collect();
    let sheet = open_face(&other, &own, &others).unwrap();
    errors.push(replace_face(&mut shapes, &body, &parts, &[top], Target::Sheet(&sheet)).unwrap_err());
    errors.push(delete_face(&mut shapes, &body, &parts, &[top]).unwrap_err());
    for error in &errors {
        assert_eq!(error.fault, Fault::Refused, "{error}");
        assert!(error.text.contains("face") && error.text.contains(" near "), "{error}");
        println!("{error}");
    }
    // A step that is refused leaves the table as it was, but for the block of the last one
    assert!(shapes.surfaces.len() <= count + 6);
    let wrong = [
        delete_face(&mut shapes, &body, &parts, &[]).unwrap_err(),
        delete_face(&mut shapes, &body, &parts, &[99]).unwrap_err(),
        offset_face(&mut shapes, &body, &parts, &[(top, f64::NAN)]).unwrap_err(),
        round_face(&mut shapes, &body, &parts, &wall, -1.0).unwrap_err(),
        open_face(&body, &parts, &[99]).unwrap_err(),
    ];
    for error in wrong {
        assert_eq!(error.fault, Fault::Argument, "{error}");
    }
    let all: Vec<u32> = (0..parts.faces.len() as u32).collect();
    assert_eq!(open_face(&body, &parts, &all).unwrap_err().fault, Fault::Refused);
    assert_eq!(delete_face(&mut shapes, &body, &parts, &all).unwrap_err().fault, Fault::Refused);
    assert_eq!(delete_face(&mut shapes, &sheet, &own, &[0]).unwrap_err().fault, Fault::Missing);
}

/// A boss that leaves its plate would be a second body.
#[test]
fn a_boss_does_not_leave_its_body() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [40.0, 30.0, 10.0]);
    let boss = pin(&mut shapes, [15.0, 12.0, 10.0], 4.0, 8.0);
    let body = join(&shapes, &[&plate, &boss]).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let mut own = round_ones(&shapes, &parts);
    own.push(on_plane(&shapes, &parts, [15.0, 12.0, 18.0], [0.0, 0.0, 1.0]));
    for by in [27.0, 60.0] {
        let shift = Matrix { origin: Vec3::new(by, 0.0, 0.0), ..Matrix::IDENTITY };
        let made = move_face(&mut shapes, &body, &parts, &own, &shift);
        if by < 30.0 {
            // Its axis is 2 mm beyond the side, and it hangs there by the rest
            volume(&shapes, &made.unwrap(), 12000.0 + 128.0 * PI, 9);
        } else {
            assert_eq!(made.unwrap_err().fault, Fault::Refused);
        }
    }
}

/// The top goes up by 4 mm while the rounding around it gets 3 mm instead of 2, and the hole 5 mm instead of 4.
#[test]
fn faces_and_roundings_change_together() {
    let mut shapes = Shapes::default();
    let make = |shapes: &mut Shapes, height: f64, radius: f64, hole: f64| {
        let plate = block(shapes, [0.0; 3], [40.0, 30.0, height]);
        let tool = pin(shapes, [15.0, 12.0, -1.0], hole, height + 2.0);
        let body = cut(shapes, &plate, &[&tool]).unwrap();
        let own = topology(shapes, &body).unwrap();
        let side = |e: &body::Edge| {
            let (a, b) = (e.curve.start_point(), e.curve.end_point());
            a.z + b.z > 2.0 * height - 0.1
                && (a - b).length() > 1.0
                && !matches!(e.curve.curve, geom::Curve::Circle { .. })
        };
        let edges = (0..).zip(&own.edges).filter(|(_, e)| side(e)).map(|(i, _)| i).collect();
        let rounding = Rounding { edges, radius: Radius::Constant(radius), smooth: false };
        fillet(shapes, &body, &own, &[rounding], true).unwrap()
    };
    let body = make(&mut shapes, 10.0, 2.0, 4.0);
    let wanted = make(&mut shapes, 14.0, 3.0, 5.0);
    let parts = topology(&shapes, &body).unwrap();
    let mut steps = vec![(on_plane(&shapes, &parts, [0.0, 0.0, 10.0], [0.0, 0.0, 1.0]), 4.0)];
    for face in round_ones(&shapes, &parts) {
        let hole = matches!(&shapes.surfaces[parts.faces[face as usize].surface as usize],
            Surface::Cylinder { radius, .. } if (radius - 4.0).abs() < 1e-9);
        steps.push((face, if hole { -1.0 } else { 1.0 }));
    }
    let made = offset_face(&mut shapes, &body, &parts, &steps).unwrap();
    let count = topology(&shapes, &wanted).unwrap().faces.len();
    volume(&shapes, &made, measure(&shapes, &wanted).unwrap().volume, count);
}

/// A steep wave goes up by 2 mm. The volumes are integrals of the exact offset curve, z dx between the walls, by Gauss's
/// rule with 50 pieces of 40 places: 15185.0319 mm3. OpenCascade measures this body only to 0.04 %.
#[test]
fn a_steep_free_face_goes_up() {
    let mut shapes = Shapes::default();
    let points = [(0.0, 15.0), (15.0, 32.0), (25.0, 2.0), (40.0, 18.0)].map(|(x, z)| Vec3::new(x, z, 0.0)).to_vec();
    let line = |i: u32, a: Vec3, b: Vec3| {
        let long = (b - a).length();
        let curve = geom::Curve::Line { origin: a, direction: (b - a) / long };
        (i, geom::Segment { curve, start: 0.0, end: long })
    };
    let (a, b, c) = (points[0], points[3], Vec3::new(40.0, 0.0, 0.0));
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let top = geom::Curve::Spline(std::sync::Arc::new(geom::Spline { degree: 3, knots, points, weights: Vec::new() }));
    let top = geom::Segment { curve: top, start: 1.0, end: 0.0 };
    let border = vec![line(0, Vec3::ZERO, c), line(1, c, b), (2, top), line(3, a, Vec3::ZERO)];
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let step = Extrude { place, borders: &[border], start: 0.0, end: -20.0, taper: [0.0; 2], solid: true };
    let body = extrude(&mut shapes, &step).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let free = |i: &u32| matches!(shapes.surfaces[parts.faces[*i as usize].surface as usize], Surface::Spline(_));
    let free = (0..6).find(free).unwrap();
    let higher = offset_face(&mut shapes, &body, &parts, &[(free, 2.0)]).unwrap();
    let size = measure(&shapes, &higher).unwrap().volume;
    assert!((size - 15185.0319).abs() < 0.02, "{size}");
}
