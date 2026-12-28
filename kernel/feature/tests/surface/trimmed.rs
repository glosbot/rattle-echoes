// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sheets divided and trimmed.

use super::help::*;
use body::{Body, Shapes, topology};
use feature::sphere;
use feature::surface::{Cutter, Keep, Lies, delete_faces, divided, trim, unstitch};
use geom::Frame;
use num::Vec3;
use std::f64::consts::{PI, TAU};

fn plate(shapes: &mut Shapes) -> Body {
    flat(shapes, Frame::WORLD, &rectangle([-10.0, -8.0], [10.0, 8.0]), &[])
}

/// The skin of a solid.
fn skin(shapes: &mut Shapes, solid: &Body) -> Body {
    let parts = topology(shapes, solid).expect("faces");
    let mut faces = unstitch(shapes, solid, &parts, &[]).expect("its skin");
    assert_eq!(faces.len(), 1);
    faces.remove(0)
}

#[test]
fn a_plate_by_a_plane() {
    let mut shapes = Shapes::default();
    let sheet = plate(&mut shapes);
    let knife = plane(at(3.0, 0.0, 5.0), at(1.0, 0.0, 0.4));
    // At z = 0 the plane is at x = 5
    let cutter = [Cutter::Plane(&knife)];
    let front = trim(&mut shapes, &sheet, &cutter, &Keep::Front).expect("the front");
    area(&shapes, &front, 5.0 * 16.0);
    let back = trim(&mut shapes, &sheet, &cutter, &Keep::Back).expect("the back");
    area(&shapes, &back, 15.0 * 16.0);
    let pieces = divided(&mut shapes, &sheet, &cutter).expect("two pieces");
    let mut lies: Vec<Lies> = pieces.iter().map(|piece| piece.lies[0]).collect();
    lies.sort_by_key(|own| *own as u8);
    assert_eq!(lies, [Lies::Front, Lies::Back]);
    // One that misses, and one in which the sheet lies
    let far = level(2.0);
    assert!(
        trim(&mut shapes, &sheet, &[Cutter::Plane(&far)], &Keep::Front).expect("nothing").mesh.triangles.is_empty()
    );
    let same = divided(&mut shapes, &sheet, &[Cutter::Plane(&Frame::WORLD)]).expect("whole");
    assert_eq!((same.len(), same[0].lies[0]), (1, Lies::On));
}

#[test]
fn a_plate_by_a_solid_in_the_middle_and_at_the_border() {
    let mut shapes = Shapes::default();
    let sheet = plate(&mut shapes);
    let drill = raised(&mut shapes, level(-3.0), circle([1.0, 2.0], 4.0), 6.0, true);
    let cutter = [Cutter::Body(&drill)];
    let hole = trim(&mut shapes, &sheet, &cutter, &Keep::Outside).expect("a hole");
    area(&shapes, &hole, 320.0 - 16.0 * PI);
    let disc = trim(&mut shapes, &sheet, &cutter, &Keep::Inside).expect("a disc");
    area(&shapes, &disc, 16.0 * PI);
    // Touches the border from inside: a circle that shares one point with it
    let touching = raised(&mut shapes, level(-3.0), circle([6.0, 0.0], 4.0), 6.0, true);
    let left = trim(&mut shapes, &sheet, &[Cutter::Body(&touching)], &Keep::Outside).expect("a sickle");
    area(&shapes, &left, 320.0 - 16.0 * PI);
    // Half over the border
    let half = raised(&mut shapes, level(-3.0), circle([10.0, 0.0], 4.0), 6.0, true);
    let left = trim(&mut shapes, &sheet, &[Cutter::Body(&half)], &Keep::Outside).expect("a bite");
    area(&shapes, &left, 320.0 - 8.0 * PI);
}

#[test]
fn a_solid_whose_face_lies_in_the_sheet() {
    let mut shapes = Shapes::default();
    let sheet = plate(&mut shapes);
    let block = raised(&mut shapes, Frame::WORLD, rectangle([-2.0, -2.0], [3.0, 20.0]), 4.0, true);
    let kept = trim(&mut shapes, &sheet, &[Cutter::Body(&block)], &Keep::Inside).expect("the common part");
    area(&shapes, &kept, 50.0);
}

#[test]
fn a_tube_a_ball_a_ring_and_a_cone_by_a_plane() {
    let mut shapes = Shapes::default();
    let tube = raised(&mut shapes, Frame::WORLD, circle([0.0, 0.0], 5.0), 20.0, false);
    // Aslant through (0, 0, 8): the mean height counts
    let knife = plane(at(0.0, 0.0, 8.0), at(0.5, 0.2, 1.0));
    let below = trim(&mut shapes, &tube, &[Cutter::Plane(&knife)], &Keep::Back).expect("the lower part");
    area(&shapes, &below, TAU * 5.0 * 8.0);
    // Along the axis: a strip of a third of a turn
    let along = plane(at(2.5, 0.0, 0.0), Vec3::X);
    let strip = trim(&mut shapes, &tube, &[Cutter::Plane(&along)], &Keep::Front).expect("a strip");
    area(&shapes, &strip, TAU / 3.0 * 5.0 * 20.0);

    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).expect("a ball");
    let ball = skin(&mut shapes, &ball);
    for normal in [Vec3::Z, Vec3::X, at(1.0, 2.0, -0.5), Vec3::Y] {
        let knife = plane(normal.unit().expect("a direction") * 2.0, normal);
        let cap = trim(&mut shapes, &ball, &[Cutter::Plane(&knife)], &Keep::Front).expect("a cap");
        area(&shapes, &cap, TAU * 5.0 * 3.0);
        let rest = trim(&mut shapes, &ball, &[Cutter::Plane(&knife)], &Keep::Back).expect("the rest");
        area(&shapes, &rest, TAU * 5.0 * 7.0);
    }

    let ring = turned(&mut shapes, circle([8.0, 0.0], 2.0));
    let ring = skin(&mut shapes, &ring);
    let whole = TAU * 8.0 * TAU * 2.0;
    let half = trim(&mut shapes, &ring, &[Cutter::Plane(&plane(Vec3::ZERO, Vec3::Y))], &Keep::Front).expect("half");
    area(&shapes, &half, whole / 2.0);
    // By Pappus, the outer half has its middle 2 * 2 / pi further out
    let across = trim(&mut shapes, &ring, &[Cutter::Plane(&plane(Vec3::ZERO, Vec3::X))], &Keep::Front).expect("a bow");
    area(&shapes, &across, whole / 2.0);

    let cone = turned(&mut shapes, lines(&[[0.0, 0.0], [6.0, 0.0], [0.0, 8.0]], true));
    let parts = topology(&shapes, &cone).expect("faces");
    let floor = parts.faces.iter().position(|face| face.centre.y.abs() < 1e-9).expect("a floor") as u32;
    let cone = delete_faces(&mut shapes, &cone, &parts, &[floor]).expect("its side");
    let tip =
        trim(&mut shapes, &cone, &[Cutter::Plane(&plane(at(0.0, 4.0, 0.0), Vec3::Y))], &Keep::Front).expect("a tip");
    area(&shapes, &tip, PI * 3.0 * 5.0);
    let foot =
        trim(&mut shapes, &cone, &[Cutter::Plane(&plane(at(0.0, 4.0, 0.0), Vec3::Y))], &Keep::Back).expect("a foot");
    area(&shapes, &foot, PI * 45.0);
    let half =
        trim(&mut shapes, &cone, &[Cutter::Plane(&plane(Vec3::ZERO, Vec3::X))], &Keep::Front).expect("half a cone");
    area(&shapes, &half, PI * 30.0);
}

#[test]
fn by_a_sketch() {
    let mut shapes = Shapes::default();
    let sheet = plate(&mut shapes);
    let chains = [circle([0.0, 0.0], 6.0), circle([0.0, 0.0], 3.0)];
    let sketch = [Cutter::Sketch { place: &level(40.0), chains: &chains }];
    let ring = trim(&mut shapes, &sheet, &sketch, &Keep::Back).expect("a ring");
    area(&shapes, &ring, 27.0 * PI);
    let rest = trim(&mut shapes, &sheet, &sketch, &Keep::Front).expect("the rest");
    area(&shapes, &rest, 320.0 - 27.0 * PI);
    // An open chain with a bend; its front is on the right
    let bend = [lines(&[[0.0, -20.0], [0.0, 0.0], [20.0, 0.0]], false)];
    let sketch = [Cutter::Sketch { place: &Frame::WORLD, chains: &bend }];
    let right = trim(&mut shapes, &sheet, &sketch, &Keep::Front).expect("a quarter");
    area(&shapes, &right, 80.0);
    // Picked by points
    let at = [at(5.0, -5.0, 0.0)];
    let picked = trim(&mut shapes, &sheet, &sketch, &Keep::At(&at)).expect("a quarter");
    area(&shapes, &picked, 80.0);
    let others = trim(&mut shapes, &sheet, &sketch, &Keep::Without(&at)).expect("the rest");
    area(&shapes, &others, 240.0);
}

#[test]
fn a_cutter_that_ends_inside() {
    let mut shapes = Shapes::default();
    let sheet = plate(&mut shapes);
    let short = [lines(&[[0.0, -20.0], [0.0, 0.0]], false)];
    let sketch = [Cutter::Sketch { place: &Frame::WORLD, chains: &short }];
    assert_eq!(divided(&mut shapes, &sheet, &sketch).expect("whole").len(), 1);
    refused(trim(&mut shapes, &sheet, &sketch, &Keep::Front), "ends inside");
    // With another one that closes the way
    let other = [lines(&[[-20.0, 0.0], [20.0, 0.0]], false)];
    let both = [sketch[0], Cutter::Sketch { place: &Frame::WORLD, chains: &other }];
    let pieces = divided(&mut shapes, &sheet, &both).expect("three pieces");
    assert_eq!(pieces.len(), 3);
}

#[test]
fn a_sheet_of_several_faces() {
    let mut shapes = Shapes::default();
    // A channel: three walls, 10 long
    let walls = lines(&[[0.0, 6.0], [0.0, 0.0], [8.0, 0.0], [8.0, 6.0]], false);
    let channel = raised(&mut shapes, Frame::WORLD, walls, 10.0, false);
    let across = plane(at(0.0, 0.0, 4.0), at(0.0, 0.3, 1.0));
    let pieces = divided(&mut shapes, &channel, &[Cutter::Plane(&across)]).expect("two pieces");
    assert_eq!(pieces.len(), 2);
    let sum: f64 = pieces.iter().map(|piece| size(&shapes, &piece.body).0.area).sum();
    near(sum, 200.0, 1e-9);
    // Parallel to the floor: the two walls fall apart
    let above = plane(at(0.0, 2.0, 0.0), Vec3::Y);
    let pieces = divided(&mut shapes, &channel, &[Cutter::Plane(&above)]).expect("three pieces");
    assert_eq!(pieces.len(), 3);
    // Along an edge, where it only touches; and in the plane of the floor
    let aslant = plane(Vec3::ZERO, at(1.0, 1.0, 0.0));
    let pieces = divided(&mut shapes, &channel, &[Cutter::Plane(&aslant)]).expect("one piece");
    assert_eq!(pieces.len(), 1);
    let floor = plane(Vec3::ZERO, Vec3::Y);
    let pieces = divided(&mut shapes, &channel, &[Cutter::Plane(&floor)]).expect("three pieces");
    assert_eq!(pieces.len(), 3);
}

#[test]
fn tiny_huge_and_far_away() {
    let mut shapes = Shapes::default();
    let far = Frame { origin: at(1e5, -2e5, 3e4), ..Frame::WORLD };
    let sheet = flat(&mut shapes, far, &rectangle([-1000.0, -1000.0], [1000.0, 1000.0]), &[]);
    let drill = Frame { origin: far.origin - Vec3::Z, ..Frame::WORLD };
    let drill = raised(&mut shapes, drill, circle([7.0, 9.0], 0.05), 2.0, true);
    let spot = trim(&mut shapes, &sheet, &[Cutter::Body(&drill)], &Keep::Inside).expect("a spot");
    near(size(&shapes, &spot).0.area, PI * 0.0025, 1e-7);
    let rest = trim(&mut shapes, &sheet, &[Cutter::Body(&drill)], &Keep::Outside).expect("the rest");
    near(size(&shapes, &rest).0.area, 4e6 - PI * 0.0025, 1e-5);
}

#[test]
fn what_cannot_be_trimmed() {
    let mut shapes = Shapes::default();
    let solid = raised(&mut shapes, Frame::WORLD, circle([0.0, 0.0], 5.0), 8.0, true);
    let sheet = plate(&mut shapes);
    let cutter = [Cutter::Plane(&Frame::WORLD)];
    let nothing = Body { mesh: Default::default(), solid: false };
    refused(trim(&mut shapes, &solid, &cutter, &Keep::Front), "solid");
    refused(trim(&mut shapes, &sheet, &cutter, &Keep::Inside), "solid");
    refused(trim(&mut shapes, &sheet, &cutter, &Keep::At(&[])), "point");
    refused(trim(&mut shapes, &nothing, &cutter, &Keep::Front), "empty");
    refused(trim(&mut shapes, &sheet, &[Cutter::Sketch { place: &Frame::WORLD, chains: &[] }], &Keep::Front), "curves");
    let parts = topology(&shapes, &solid).expect("faces");
    let faces = unstitch(&mut shapes, &solid, &parts, &[]).expect("sheets");
    let result = trim(&mut shapes, &faces[0], &[Cutter::Body(&nothing)], &Keep::Front);
    refused(result, "empty");
}

/// The curves are splines here: nothing but the stored border tells them once the cutter is gone.
#[test]
fn a_ball_and_a_tube_by_a_drill_beside_the_middle() {
    let mut shapes = Shapes::default();
    // Half as thick as the ball and through its middle on one side: the window of Viviani, 2 r^2 (pi - 2) on each half
    let ball = sphere(&mut shapes, Vec3::ZERO, 6.0).expect("a ball");
    let ball = skin(&mut shapes, &ball);
    let drill = raised(&mut shapes, level(0.0), circle([3.0, 0.0], 3.0), 10.0, true);
    let window = trim(&mut shapes, &ball, &[Cutter::Body(&drill)], &Keep::Inside).expect("a window");
    area(&shapes, &window, 2.0 * 36.0 * (PI - 2.0) / 2.0);
    let rest = trim(&mut shapes, &ball, &[Cutter::Body(&drill)], &Keep::Outside).expect("the rest");
    area(&shapes, &rest, 4.0 * PI * 36.0 - 36.0 * (PI - 2.0));

    // Two equal tubes that cross at a right angle: 8 r^2 of each lies in one half of the other
    let tube = raised(&mut shapes, level(-20.0), circle([0.0, 0.0], 5.0), 40.0, false);
    let place = plane(at(-20.0, 0.0, 0.0), Vec3::X);
    let across = raised(&mut shapes, place, circle([0.0, 0.0], 3.0), 40.0, true);
    let inner = trim(&mut shapes, &tube, &[Cutter::Body(&across)], &Keep::Inside).expect("two windows");
    // Twice the integral of 2 sqrt(9 - y^2) * 5 / sqrt(25 - y^2) over y from -3 to 3, with y = 3 sin t
    let steps = 200_000;
    let sum: f64 = (0..steps)
        .map(|i| {
            let t = (f64::from(i) + 0.5) / f64::from(steps) * PI - PI / 2.0;
            18.0 * t.cos().powi(2) * 5.0 / (25.0 - 9.0 * t.sin().powi(2)).sqrt()
        })
        .sum();
    area(&shapes, &inner, 2.0 * sum * PI / f64::from(steps));
    let edges = topology(&shapes, &inner).expect("faces").edges;
    assert_eq!(edges.len(), 2);
}

/// Taken out of a solid, the wall keeps the curves that only the crossing of two surfaces told before.
#[test]
fn the_wall_of_a_hole_across_a_bar() {
    let mut shapes = Shapes::default();
    let can = raised(&mut shapes, Frame::WORLD, circle([0.0, 0.0], 5.0), 20.0, true);
    let place = plane(at(-10.0, 0.0, 10.0), Vec3::X);
    let hole = raised(&mut shapes, place, circle([0.0, 0.0], 3.0), 20.0, true);
    let solid = body::cut(&shapes, &can, &[&hole]).expect("a bar with a hole");
    let parts = topology(&shapes, &solid).expect("faces");
    let sheets = unstitch(&mut shapes, &solid, &parts, &[]).expect("its faces");
    // The hole is 2 sqrt(25 - (3 sin t)^2) long at the angle t
    let steps = 2000;
    let long = |i: i32| 2.0 * (25.0 - (3.0 * (f64::from(i) * TAU / f64::from(steps)).sin()).powi(2)).sqrt();
    let wall = (0..steps).map(long).sum::<f64>() * 3.0 * TAU / f64::from(steps);
    let areas = sheets.iter().map(|sheet| size(&shapes, sheet).0.area);
    let off = areas.map(|area| (area - wall).abs()).fold(f64::INFINITY, f64::min);
    assert!(off < 1e-5, "{off} beside {wall}");
}

/// Sides that go on into round corners without a kink: nothing but the stored curves tells where one ends.
#[test]
fn slots_and_round_corners() {
    let mut shapes = Shapes::default();
    let mut slot = lines(&[[0.0, -2.0], [8.0, -2.0]], false);
    slot.extend(arc([8.0, 0.0], 2.0, -PI / 2.0, PI / 2.0));
    slot.extend(lines(&[[8.0, 2.0], [0.0, 2.0]], false));
    slot.extend(arc([0.0, 0.0], 2.0, PI / 2.0, 1.5 * PI));
    let wanted = 32.0 + 4.0 * PI;
    let sheet = flat(&mut shapes, level(1.0), &slot, &[]);
    area(&shapes, &sheet, wanted);
    assert_eq!(size(&shapes, &sheet).2, 4);
    // Out of a plate, moved, and as the face of a solid
    let plate = flat(&mut shapes, Frame::WORLD, &rectangle([-9.0, -9.0], [20.0, 9.0]), &[]);
    let sketch = [Cutter::Sketch { place: &Frame::WORLD, chains: std::slice::from_ref(&slot) }];
    let hole = trim(&mut shapes, &plate, &sketch, &Keep::Front).expect("a plate with a slot");
    area(&shapes, &hole, 29.0 * 18.0 - wanted);
    assert_eq!(size(&shapes, &hole).2, 8);
    let turn = num::Matrix { x: Vec3::Y, y: Vec3::Z, z: Vec3::X, origin: at(3.0, 70.0, -4.0) };
    let moved = feature::moved(&mut shapes, &hole, &turn).expect("elsewhere");
    area(&shapes, &moved, 29.0 * 18.0 - wanted);
    assert_eq!(size(&shapes, &moved).2, 8);
    let bar = raised(&mut shapes, level(30.0), slot, 5.0, true);
    let parts = topology(&shapes, &bar).expect("faces");
    let faces = unstitch(&mut shapes, &bar, &parts, &[]).expect("sheets");
    let sizes: Vec<_> = faces.iter().map(|face| size(&shapes, face)).collect();
    assert_eq!(sizes.iter().filter(|size| (size.0.area - wanted).abs() < 1e-6 && size.2 == 4).count(), 2);
}

/// This and the next ones came out of a search with cuts at random.
#[test]
fn a_long_way_around_a_ring() {
    let mut shapes = Shapes::default();
    // The larger piece of a ring goes around it the long way, between two borders with wide bends
    let ring = turned(&mut shapes, circle([5.0, 0.0], 2.0));
    let ring = skin(&mut shapes, &ring);
    let aslant = plane(at(2.874797, 1.726225, -2.625683), at(0.715073, -0.616957, -0.328685));
    let pieces = divided(&mut shapes, &ring, &[Cutter::Plane(&aslant)]).expect("two pieces");
    assert_eq!(pieces.len(), 2);
    let areas: Vec<f64> = pieces.iter().map(|piece| size(&shapes, &piece.body).0.area).collect();
    near(areas.iter().sum(), 40.0 * PI * PI, 1e-5);
}

/// A drill that lies nearly flat leaves pieces of a long ellipse on both sides of a hole. Nothing but the
/// stored curves tells them.
#[test]
fn pieces_of_a_long_ellipse() {
    let mut shapes = Shapes::default();
    let hole = circle([-0.484, 0.0], 1.5);
    let plate = flat(&mut shapes, Frame::WORLD, &rectangle([-6.0, -5.0], [7.0, 5.0]), &[hole]);
    let way = at(0.983378, -0.137365, 0.118737).unit().expect("a direction");
    let foot = at(-1.166451, -1.81172, 0.912681) - way * 30.0;
    let drill = raised(&mut shapes, plane(foot, way), circle([0.0, 0.0], 2.72365), 60.0, true);
    let pieces = divided(&mut shapes, &plate, &[Cutter::Body(&drill)]).expect("three pieces");
    let areas: Vec<f64> = pieces.iter().map(|piece| size(&shapes, &piece.body).0.area).collect();
    assert_eq!(areas.len(), 3);
    near(areas.iter().sum(), 130.0 - 2.25 * PI, 1e-6);
}

/// The piece has a bent and a straight side with the same two ends, and the straight one has no other point in the mesh.
#[test]
fn a_bite_out_of_the_straight_side_of_a_saddle() {
    let mut shapes = Shapes::default();
    let low = line(at(-5.0, -5.0, -2.0), at(5.0, -5.0, 3.0));
    let high = line(at(-5.0, 5.0, 3.0), at(5.0, 5.0, -1.0));
    let sheet = feature::surface::ruled_between(&mut shapes, &low, &high).expect("a saddle");
    let (foot, radius) = (at(-0.009489005697, 0.031771471597, -0.339619381152), 1.5677032955);
    let way = at(-0.91187789163, 0.301630467396, -0.278384216318).unit().expect("a direction");
    let drill = raised(&mut shapes, plane(foot - way * 30.0, way), circle([0.0, 0.0], radius), 60.0, true);
    // The height between the two sides by shares, and the area counted on a fine grid
    let count = 1500;
    let (mut inside, mut outside) = (0.0, 0.0);
    for i in 0..count * count {
        let middle = |k: i32| (f64::from(k) + 0.5) / f64::from(count);
        let (u, v) = (middle(i % count), middle(i / count));
        let z = (1.0 - v) * (5.0 * u - 2.0) + v * (3.0 - 4.0 * u);
        let (along, up) = ((5.0 * (1.0 - v) - 4.0 * v) / 10.0, ((3.0 - 4.0 * u) - (5.0 * u - 2.0)) / 10.0);
        let off = at(10.0 * u - 5.0, 10.0 * v - 5.0, z) - foot;
        let part = (1.0 + along * along + up * up).sqrt() * 100.0 / f64::from(count * count);
        if off.cross(way).length() < radius { inside += part } else { outside += part }
    }
    for (keep, wanted) in [(Keep::Inside, inside), (Keep::Outside, outside)] {
        let left = trim(&mut shapes, &sheet, &[Cutter::Body(&drill)], &keep).expect("a piece");
        near(size(&shapes, &left).0.area, wanted, 2e-3);
    }
}

/// A drill that reaches 0.004 beyond the side of a plate: all points of its border in the mesh lie on the one circle.
#[test]
fn a_hole_that_just_reaches_over_the_side() {
    let mut shapes = Shapes::default();
    let plate = flat(&mut shapes, Frame::WORLD, &rectangle([0.0, 0.0], [9.0, 12.0]), &[]);
    let (radius, over) = (4.0f64, 0.004f64);
    let drill = raised(&mut shapes, level(-1.0), circle([radius - over, 6.0], radius), 2.0, true);
    let half = ((radius - over) / radius).acos();
    let lost = PI * radius * radius - radius * radius * (half - half.sin() * half.cos());
    for (keep, wanted) in [(Keep::Inside, lost), (Keep::Outside, 108.0 - lost)] {
        let left = trim(&mut shapes, &plate, &[Cutter::Body(&drill)], &keep).expect("a piece");
        area(&shapes, &left, wanted);
    }
}

/// The face around two small holes in a ball had triangles that were folded over and counted twice.
#[test]
fn a_ball_with_two_small_holes() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).expect("a ball");
    let ball = skin(&mut shapes, &ball);
    let way = at(0.7024142354453558, 0.3725710580343284, -0.6064693302706224);
    let foot = at(2.511282178351453, 2.1965563394486853, 0.11109683145198979) - way * 30.0;
    let drill = raised(&mut shapes, plane(foot, way), circle([0.0, 0.0], 0.5069), 60.0, true);
    let pieces = divided(&mut shapes, &ball, &[Cutter::Body(&drill)]).expect("three pieces");
    let areas: Vec<f64> = pieces.iter().map(|piece| size(&shapes, &piece.body).0.area).collect();
    assert_eq!(areas.len(), 3);
    near(areas.iter().sum(), 100.0 * PI, 1e-3);
}

/// A ball that bites into a ring: its triangles were once divided without end.
#[test]
fn a_ball_bites_into_a_ring() {
    let mut shapes = Shapes::default();
    let ring = turned(&mut shapes, circle([5.0, 0.0], 2.0));
    let ring = skin(&mut shapes, &ring);
    // The radius of a ball with the volume that the search printed
    let radius = (297.5769308214455f64 * 0.75 / PI).cbrt();
    let middle = at(-0.25488077385451424, 2.713891965034514, -0.6145496508669122);
    let ball = sphere(&mut shapes, middle, radius).expect("a ball");
    let pieces = divided(&mut shapes, &ring, &[Cutter::Body(&ball)]).expect("two pieces");
    let areas: Vec<f64> = pieces.iter().map(|piece| size(&shapes, &piece.body).0.area).collect();
    assert_eq!(areas.len(), 2);
    near(areas.iter().sum(), 40.0 * PI * PI, 1e-3);
}
