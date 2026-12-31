// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where two bodies touch that share no room. The areas are written down by hand.

use crate::grid::Maker;
use crate::shapes::{area, cube, surfaces, v};
use body::{Body, Mesh, Shapes, contact, cut};
use geom::{Frame, Surface};
use num::{Fault, Vec3};
use std::f64::consts::PI;

/// A block whose six sides are surfaces of their own.
fn block(shapes: &mut Shapes, frame: &Frame, low: [f64; 3], high: [f64; 3]) -> Body {
    let mut mesh = cube(low, high, 0);
    let ways = [-Vec3::Z, Vec3::Z, -Vec3::Y, Vec3::X, Vec3::Y, -Vec3::X];
    let numbers = ways.map(|way| {
        let origin = if way.x + way.y + way.z < 0.0 { low } else { high };
        let plane = Frame::around(frame.point(v(origin[0], origin[1], origin[2])), frame.vector(way)).unwrap();
        shapes.number(Surface::Plane { frame: plane })
    });
    mesh.points.iter_mut().for_each(|p| *p = frame.point(*p));
    mesh.surfaces.iter_mut().for_each(|surface| *surface = numbers[*surface as usize]);
    Body { mesh, solid: true }
}

/// Upright, far away, and turned so that nothing is parallel to an axis.
fn frames() -> [Frame; 3] {
    let far = Frame { origin: v(4000.0, -2500.0, 900.0), ..Frame::WORLD };
    [Frame::WORLD, far, Frame::new(v(3.0, -7.0, 11.0), v(0.3, -0.5, 0.8), v(1.0, 0.2, 0.1)).unwrap()]
}

fn touch(shapes: &Shapes, a: &Body, b: &Body) -> Mesh {
    let found = contact(shapes, a, b).unwrap();
    assert!(!found.solid);
    found.mesh
}

#[track_caller]
fn is_near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-6, "{found} instead of {expected}");
}

#[test]
fn a_box_on_another_one() {
    for frame in frames() {
        let mut shapes = Shapes::default();
        let under = block(&mut shapes, &frame, [0.0; 3], [10.0, 10.0, 5.0]);
        let over = block(&mut shapes, &frame, [4.0, 3.0, 5.0], [14.0, 14.0, 9.0]);
        for (a, b, up) in [(&under, &over, 1.0), (&over, &under, -1.0)] {
            let found = touch(&shapes, a, b);
            is_near(area(&found), 42.0);
            // It belongs to the first one, and looks as its face does
            assert_eq!(surfaces(&found), [if up > 0.0 { under.mesh.surfaces[1] } else { over.mesh.surfaces[0] }]);
            for t in &found.triangles {
                let [p, q, r] = t.map(|i| found.points[i as usize]);
                is_near((q - p).cross(r - p).unit().unwrap().dot(frame.z), up);
                [p, q, r].into_iter().for_each(|p| is_near(frame.local(p).z, 5.0));
            }
        }
        // As large as each other, and beside it on the same table
        let same = block(&mut shapes, &frame, [0.0, 0.0, 5.0], [10.0, 10.0, 6.0]);
        is_near(area(&touch(&shapes, &under, &same)), 100.0);
        let beside = block(&mut shapes, &frame, [10.0, 2.0, 0.0], [12.0, 5.0, 5.0]);
        is_near(area(&touch(&shapes, &under, &beside)), 15.0);
    }
}

#[test]
fn a_block_in_a_pocket_touches_five_sides() {
    for frame in frames() {
        let mut shapes = Shapes::default();
        let whole = block(&mut shapes, &frame, [0.0; 3], [30.0, 20.0, 9.0]);
        let tool = block(&mut shapes, &frame, [5.0, 6.0, 4.0], [15.0, 14.0, 20.0]);
        let pocket = cut(&shapes, &whole, &[&tool]).unwrap();
        // One that fills it, and stands out by 1
        let full = block(&mut shapes, &frame, [5.0, 6.0, 4.0], [15.0, 14.0, 10.0]);
        let found = touch(&shapes, &full, &pocket);
        is_near(area(&found), 10.0 * 8.0 + 2.0 * 5.0 * (10.0 + 8.0));
        assert_eq!(surfaces(&found).len(), 5);
        is_near(area(&touch(&shapes, &pocket, &full)), 260.0);
        // And one with play at two sides
        let loose = block(&mut shapes, &frame, [5.0, 7.0, 4.0], [14.0, 14.0, 7.0]);
        is_near(area(&touch(&shapes, &loose, &pocket)), 9.0 * 7.0 + 3.0 * (9.0 + 7.0));
    }
}

#[test]
fn a_rod_in_a_hole_of_its_size() {
    for frame in frames() {
        let mut make = Maker::new(frame, 5.0, 0.0);
        let (plate, drill) = (make.block(20.0, 0.0, 8.0), make.rod(64, 0.1, -1.0, 9.0));
        let hole = cut(&make.shapes, &plate, &[&drill]).unwrap();
        let rod = make.rod(200, 0.0, -2.0, 6.0);
        for (a, b) in [(&rod, &hole), (&hole, &rod)] {
            let found = touch(&make.shapes, a, b);
            // The facets of the hole are up to 0.006 mm beside the circle
            let expected = 2.0 * PI * 5.0 * 6.0;
            assert!((area(&found) - expected).abs() < 1e-3 * expected, "{} instead of {expected}", area(&found));
            assert_eq!(surfaces(&found).len(), 1);
        }
        // With play
        make.radius = 4.9;
        let thin = make.rod(200, 0.0, -2.0, 6.0);
        assert_eq!(touch(&make.shapes, &thin, &hole), Mesh::default());
    }
}

#[test]
fn a_line_or_a_point_is_no_contact() {
    for frame in frames() {
        let mut shapes = Shapes::default();
        let one = block(&mut shapes, &frame, [0.0; 3], [10.0, 10.0, 5.0]);
        for low in [[10.0, 0.0, 5.0], [10.0, 10.0, 5.0], [10.0, 10.0, 2.0], [11.0, 0.0, 0.0], [0.0, 0.0, 5.001]] {
            let other = block(&mut shapes, &frame, low, low.map(|x| x + 6.0));
            assert_eq!(touch(&shapes, &one, &other), Mesh::default(), "{low:?}");
            assert_eq!(touch(&shapes, &other, &one), Mesh::default(), "{low:?}");
        }

        // A rod against a wall and against another rod, with a corner and with a facet there, and the pole of a ball on a
        // table
        for turn in [0.0, PI / 40.0, 0.03] {
            let mut make = Maker::new(frame, 5.0, 0.0);
            let rod = make.rod(40, turn, 0.0, 30.0);
            let wall = make.body(&[(5.0, -9.0), (15.0, -9.0), (15.0, 9.0), (5.0, 9.0)], -1.0, 31.0);
            let bowl = make.bowl(40, turn, 10);
            let table = make.block(20.0, -8.0, -5.0);
            make.frame.origin = frame.point(v(10.0, 0.0, 0.0));
            let second = make.rod(40, turn, 0.0, 30.0);
            for (a, b) in [(&rod, &wall), (&rod, &second), (&bowl, &table)] {
                assert_eq!(touch(&make.shapes, a, b), Mesh::default(), "{turn}");
                assert_eq!(touch(&make.shapes, b, a), Mesh::default(), "{turn}");
            }
        }
    }
}

#[test]
fn what_cannot_touch_is_refused() {
    let mut shapes = Shapes::default();
    let solid = block(&mut shapes, &Frame::WORLD, [0.0; 3], [1.0; 3]);
    let sheet = Body { solid: false, ..solid.clone() };
    let refused = contact(&shapes, &solid, &sheet).unwrap_err();
    assert_eq!(
        (refused.fault, &*refused.text),
        (Fault::Refused, "touch: the second body is a surface body, not a solid")
    );
    let mut open = block(&mut shapes, &Frame::WORLD, [0.0, 0.0, 1.0], [1.0, 1.0, 2.0]);
    open.mesh.triangles.pop();
    open.mesh.surfaces.pop();
    assert_eq!(contact(&shapes, &solid, &open).unwrap_err().fault, Fault::Broken);
}

/// A cut whose tool is not given has faces that come from nowhere: `traced` leaves them without a source, `origins` refuses.
#[test]
fn faces_that_a_step_made_itself_have_no_source() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, &Frame::WORLD, [0.0; 3], [4.0, 3.0, 2.0]);
    let tool = block(&mut shapes, &Frame::WORLD, [3.0, -1.0, 1.0], [5.0, 4.0, 3.0]);
    let result = body::cut(&shapes, &plate, &[&tool]).unwrap();
    let [before, after] = [&plate, &result].map(|body| body::topology(&shapes, body).unwrap());
    let all = body::traced(&shapes, &[(&plate, &before)], (&result, &after)).unwrap();
    // The step has two faces of its own, all six of the plate are there still, four of them smaller
    assert_eq!(all.sources.iter().filter(|sources| sources.is_empty()).count(), 2);
    assert!(all.left[0].iter().all(|left| left.len() == 1));
    assert_eq!(all.unchanged[0].iter().filter(|same| **same).count(), 2);
    assert!(body::origins(&shapes, &[&plate], &result).unwrap_err().text.contains("lies on no face"));
}
