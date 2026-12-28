// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether a point is in a solid with exact surfaces. The facets get these wrong: they lie up to 0.002 mm beside the
//! surface, and the points here are as close to it as that.

use crate::measure_apart::Whole;
use crate::measure_spline::{round_side, spline, swept};
use crate::models::*;
use crate::shapes::*;
use body::Mesh;
use body::measure::{Place, Tree, exact_place};
use num::{Error, Fault, Vec2, Vec3};
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

/// "On" up to this distance, in mm.
const ON: f64 = 1e-5;
/// How far the points are from the surface, on both sides of it.
const STEPS: [f64; 4] = [1.1e-5, 1e-4, 1e-3, 2.1e-3];

/// Place, tolerance and answer are taken where the model stands before it is moved.
fn check(model: Model, points: &[(Vec3, Place)]) {
    for by in places() {
        let there = Whole::new(model.at_place(&by));
        for &(p, wanted) in points {
            assert_eq!(exact_place(&there.body(), by.point(p), ON), Ok(Some(wanted)), "{p:?} moved by {by:?}");
        }
    }
}

/// Points beside places of the surface; the second vector leads out of the body there and has length 1.
fn beside(places: impl IntoIterator<Item = (Vec3, Vec3)>) -> Vec<(Vec3, Place)> {
    let mut points = Vec::new();
    for (place, out) in places {
        points.extend([0.0, 0.5e-5, -0.5e-5].map(|off| (place + out * off, Place::On)));
        points.extend(
            STEPS.iter().flat_map(|&off| [(place + out * off, Place::Outside), (place - out * off, Place::Inside)]),
        );
    }
    points
}

/// Directions around z that meet corners of the facets, their middles and places between.
fn around() -> Vec<Vec3> {
    let mut random = Random(11);
    let mut angles = vec![0.0, TAU / 4.0];
    angles.extend((0..12).map(|_| between(&mut random, 0.0, TAU)));
    angles.into_iter().map(|angle: f64| v(angle.cos(), angle.sin(), 0.0)).collect()
}

#[test]
fn beside_planes_and_edges_and_corners() {
    let model = || box_model(v(-4.0, -3.0, -2.0), v(4.0, 3.0, 2.0));
    check(model(), &beside([(v(1.0, 0.5, 2.0), Vec3::Z), (v(4.0, 0.2, 0.3), Vec3::X)]));
    // Along the middle between the two sides that meet in an edge, and between the three of a corner, a point inside
    // is nearer to the sides than to the edge.
    for off in STEPS.map(|off| 2.0 * off) {
        let edge = v(4.0, 3.0, 0.7);
        let corner = v(4.0, 3.0, 2.0);
        let mut points = Vec::new();
        for i in 0..8 {
            let signs = [i & 1, i >> 1 & 1, i >> 2].map(|bit| if bit == 0 { -off } else { off });
            let place = |own: &[f64]| if own.iter().all(|s| *s < 0.0) { Place::Inside } else { Place::Outside };
            points.push((edge + v(signs[0], signs[1], signs[2]), place(&signs[..2])));
            points.push((corner + v(signs[0], signs[1], signs[2]), place(&signs)));
        }
        // Straight above the edge and the corner, where a side only says that the point is on its plane.
        points.push((edge + Vec3::X * off, Place::Outside));
        points.push((corner + Vec3::Z * off, Place::Outside));
        check(model(), &points);
    }
    check(model(), &[(v(4.0, 3.0, 2.0), Place::On), (v(4.0, 3.0, 0.7), Place::On)]);
}

#[test]
fn beside_a_corner_that_goes_in() {
    // A square of 6 x 6 without the quarter in which x and y are positive.
    let outline = [(0.0, 0.0), (0.0, 3.0), (-3.0, 3.0), (-3.0, -3.0), (3.0, -3.0), (3.0, 0.0)];
    let outline = outline.map(|(x, y)| Vec2::new(x, y));
    let mut surfaces: Vec<_> = (0..6)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % 6]);
            plane(v(a.x, a.y, 0.0), v(b.y - a.y, a.x - b.x, 0.0))
        })
        .collect();
    surfaces.extend([plane(Vec3::ZERO, -Vec3::Z), plane(v(0.0, 0.0, 2.0), Vec3::Z)]);
    let mut points = Vec::new();
    for off in STEPS {
        for (x, y, z) in lattice() {
            // Not closer than `off` to any of the planes, and so not to the surface.
            let inside = !(x > 0.0 && y > 0.0);
            points.push((v(x, y, 0.0) * off + Vec3::Z, if inside { Place::Inside } else { Place::Outside }));
            let inside = inside && z < 0.0;
            points.push((v(0.0, 0.0, 2.0) + v(x, y, z) * off, if inside { Place::Inside } else { Place::Outside }));
        }
    }
    check(Model::new(surfaces, prism(&outline, 0.0, 2.0)), &points);
}

/// All ways to choose three numbers of these four.
fn lattice() -> impl Iterator<Item = (f64, f64, f64)> {
    let steps = [-2.0, -1.0, 1.0, 1.5];
    steps.into_iter().flat_map(move |x| steps.into_iter().flat_map(move |y| steps.into_iter().map(move |z| (x, y, z))))
}

#[test]
fn beside_a_round_bar_and_its_rim() {
    let side = around().into_iter().map(|out| (out * 5.0 + Vec3::Z * 3.3, out));
    check(round_bar(5.0, 0.0, 8.0), &beside(side));
    let mut points = Vec::new();
    for out in around() {
        let rim = out * 5.0 + Vec3::Z * 8.0;
        points.push((rim, Place::On));
        for off in STEPS {
            let (away, up) = (out * (2.0 * off), Vec3::Z * (2.0 * off));
            points.push((rim - away - up, Place::Inside));
            points.extend([rim + away + up, rim + away - up, rim - away + up, rim + up].map(|p| (p, Place::Outside)));
        }
    }
    check(round_bar(5.0, 0.0, 8.0), &points);
}

#[test]
fn beside_a_step_in_a_round_bar() {
    // From radius 5 to 3: at the foot of the thinner part the body goes in.
    let profile = [(0.0, 0.0), (5.0, 0.0), (5.0, 4.0), (3.0, 4.0), (3.0, 7.0), (0.0, 7.0)];
    let mesh = turned(&profile, &circle(1.0, sides(5.0), 0.0), |k, _| k as u32);
    let surfaces = vec![
        plane(Vec3::ZERO, -Vec3::Z),
        cylinder(Vec3::ZERO, Vec3::Z, 5.0),
        plane(v(0.0, 0.0, 4.0), Vec3::Z),
        cylinder(Vec3::ZERO, Vec3::Z, 3.0),
        plane(v(0.0, 0.0, 7.0), Vec3::Z),
    ];
    let mut points = Vec::new();
    for out in around() {
        let foot = out * 3.0 + Vec3::Z * 4.0;
        points.push((foot, Place::On));
        for off in STEPS {
            let (away, up) = (out * (2.0 * off), Vec3::Z * (2.0 * off));
            points.push((foot + away + up, Place::Outside));
            points.extend([foot - away - up, foot - away + up, foot + away - up].map(|p| (p, Place::Inside)));
        }
    }
    check(Model::new(surfaces, mesh), &points);
}

#[test]
fn beside_a_hole_a_cone_a_ball_and_a_ring() {
    let hole = around().into_iter().map(|out| (out * 10.0 + Vec3::Z, -out));
    check(drilled_block(12.0, 10.0, -3.0, 3.0), &beside(hole));
    // The radius falls from 6 to 2 on a height of 4: the way out leads up as much as it leads away.
    let slope = around().into_iter().map(|out| (out * 4.5 + Vec3::Z * 1.5, (out + Vec3::Z) * FRAC_1_SQRT_2));
    check(cone(6.0, 2.0, 4.0), &beside(slope));
    let ball = around().into_iter().map(|out| {
        let up = out * 0.8 + Vec3::Z * 0.6;
        (up * 7.0, up)
    });
    check(zones(7.0, &[]), &beside(ball));
    // Outside and inside of the ring, where it is round and where it is hollow.
    let ring_places = around().into_iter().flat_map(|out| {
        [0.6, -0.6].map(|away| {
            let up = out * away + Vec3::Z * 0.8;
            (out * 9.0 + up * 2.0, up)
        })
    });
    check(ring(9.0, 2.0), &beside(ring_places));
}

#[test]
fn beside_spline_surfaces() {
    let mut bar = round_bar(5.0, 0.0, 8.0);
    bar.shapes.surfaces[0] = spline(round_side(5.0, 0.0, 8.0, 0.123));
    check(bar, &beside(around().into_iter().map(|out| (out * 5.0 + Vec3::Z * 3.3, out))));
    let mut round = ring(3.0, 1.0);
    round.shapes.surfaces[0] = spline(swept(3.0, 1.0, 0.2, 0.2 + TAU));
    let places = around().into_iter().flat_map(|out| {
        [0.6, -0.6].map(|away| {
            let up = out * away + Vec3::Z * 0.8;
            (out * 3.0 + up, up)
        })
    });
    check(round, &beside(places));
}

#[test]
fn beside_a_tip() {
    // The tip has no direction that leads out. Its slope is as steep as it is wide.
    let tip = v(0.0, 0.0, 5.0);
    let mut points = vec![(tip, Place::On)];
    for off in STEPS {
        points.push((tip + Vec3::Z * off, Place::Outside));
        points.push((tip - Vec3::Z * (2.0 * off), Place::Inside));
        points.push((tip + v(0.6, 0.0, 0.8) * off, Place::Outside));
        points.push((tip + v(2.0, 0.0, -0.1) * off, Place::Outside));
    }
    check(cone(5.0, 0.0, 5.0), &points);
    // A plate 0.008 above the tip: a point in the gap has no clear way out along the line from the tip.
    let mut model = cone(5.0, 0.0, 5.0);
    let mut plate = box_model(v(-1.0, -1.0, 5.008), v(1.0, 1.0, 6.0));
    let first = model.shapes.surfaces.len() as u32;
    plate.body.mesh.surfaces.iter_mut().for_each(|surface| *surface += first);
    model.shapes.surfaces.extend(plate.shapes.surfaces);
    model.body.mesh = together(&[model.body.mesh, plate.body.mesh]);
    let whole = Whole::new(model);
    let limit = exact_place(&whole.body(), tip + Vec3::Z * 0.003, ON).unwrap_err();
    assert_eq!(limit.fault, Fault::Limit);
    assert_eq!(exact_place(&whole.body(), tip + Vec3::Z * 0.006, ON), Ok(Some(Place::Outside)));
}

#[test]
fn in_a_thin_wall_and_in_a_thin_gap() {
    // Both sides are within reach of the point, and as near as each other in the middle.
    let mut wall = Vec::new();
    for x in [-0.0019, -0.001, 0.0, 0.0004, 0.0019] {
        wall.push((v(x, 1.0, 1.0), Place::Inside));
        wall.push((v(x + 0.004, 1.0, 1.0), Place::Outside));
    }
    check(box_model(v(-0.002, -3.0, -3.0), v(0.002, 3.0, 3.0)), &wall);
    let mut gap = drilled_block(5.0, 2.0, 0.0, 4.0);
    // A bar in the hole that leaves 0.004 mm all around.
    let bar = round_bar(1.996, 0.0, 4.0);
    let first = gap.shapes.surfaces.len() as u32;
    let mut mesh = bar.body.mesh;
    mesh.surfaces.iter_mut().for_each(|surface| *surface += first);
    gap.shapes.surfaces.extend(bar.shapes.surfaces);
    gap.body.mesh = together(&[gap.body.mesh, mesh]);
    let points = around().into_iter().flat_map(|out| {
        let at = |radius: f64| out * radius + Vec3::Z * 2.0;
        let outside = [1.9962, 1.997, 1.998, 1.999, 1.9998].map(|radius| (at(radius), Place::Outside));
        let inside = [1.995, 1.9958, 2.0002, 2.001].map(|radius| (at(radius), Place::Inside));
        outside.into_iter().chain(inside).collect::<Vec<_>>()
    });
    check(gap, &points.collect::<Vec<_>>());
}

/// Bodies with sharp tips and deep pits, all of planes: there the facets are the exact surface, and what they say is
/// right for every point. Most of the points have a corner as the nearest place, whose sides often disagree.
#[test]
fn random_corners_against_the_facets() {
    let mut random = Random(5);
    let mut counts = [0; 3];
    for _ in 0..30 {
        let mut mesh = ball(1.0, 4, 5);
        mesh.points.iter_mut().for_each(|p| *p = *p * between(&mut random, 0.25, 1.75));
        mesh.surfaces = (0..mesh.triangles.len() as u32).collect();
        let normal = |[a, b, c]: [Vec3; 3]| plane(a, (b - a).cross(c - a));
        let corners = mesh.triangles.iter().map(|triangle| triangle.map(|p| mesh.points[p as usize]));
        let surfaces = corners.map(normal).collect();
        let points = mesh.points.clone();
        let whole = Whole::new(Model::new(surfaces, mesh));
        for corner in points {
            for _ in 0..60 {
                let way = v(
                    between(&mut random, -1.0, 1.0),
                    between(&mut random, -1.0, 1.0),
                    between(&mut random, -1.0, 1.0),
                );
                let p = corner + way * between(&mut random, 1e-4, 5e-3);
                if whole.tree.nearest(p).distance < 2.0 * ON {
                    continue;
                }
                let wanted = whole.tree.place(p, 0.0).unwrap();
                assert_eq!(exact_place(&whole.body(), p, ON), Ok(Some(wanted)), "{p:?} beside {corner:?}");
                counts[wanted as usize] += 1;
            }
        }
    }
    assert!(counts[Place::Inside as usize] > 5000 && counts[Place::Outside as usize] > 5000, "{counts:?}");
}

/// The opening of a pit touches the edge of the top in one place, so the top has two corners there. Below the top the pit
/// is wide: the sides that hang over it lead down as much as the top leads up. Only both corners together decide.
#[test]
fn beside_two_corners_of_one_face() {
    let points = vec![
        v(-4.0, 0.0, 0.0),
        v(4.0, 0.0, 0.0),
        v(4.0, 4.0, 0.0),
        v(-4.0, 4.0, 0.0),
        v(-4.0, 0.0, -4.0),
        v(4.0, 0.0, -4.0),
        v(4.0, 4.0, -4.0),
        v(-4.0, 4.0, -4.0),
        // The place that is touched, and the other two corners of the opening.
        Vec3::ZERO,
        v(0.3, 1.5, 0.0),
        v(-0.3, 1.5, 0.0),
        // The pit under the top, and its floor.
        v(3.0, 0.2, -0.2),
        v(-3.0, 0.2, -0.2),
        v(3.0, 0.3, -3.0),
        v(-3.0, 0.3, -3.0),
    ];
    let sides: [&[[u32; 3]]; 14] = [
        &[[8, 1, 9], [1, 2, 9], [9, 2, 3], [9, 3, 10], [10, 3, 0], [10, 0, 8]],
        &[[0, 4, 8], [4, 5, 8], [5, 1, 8]],
        &[[4, 6, 5], [4, 7, 6]],
        &[[5, 6, 1], [1, 6, 2]],
        &[[7, 2, 6], [7, 3, 2]],
        &[[4, 0, 7], [0, 3, 7]],
        &[[8, 9, 11]],
        &[[8, 11, 13]],
        &[[8, 13, 14]],
        &[[8, 14, 12]],
        &[[8, 12, 10]],
        &[[9, 13, 11]],
        &[[9, 14, 13], [9, 10, 14]],
        &[[10, 12, 14]],
    ];
    let mut mesh = Mesh { points, triangles: Vec::new(), surfaces: Vec::new() };
    let mut surfaces = Vec::new();
    for (number, side) in sides.iter().enumerate() {
        let [a, b, c] = side[0].map(|corner| mesh.points[corner as usize]);
        surfaces.push(plane(a, (b - a).cross(c - a)));
        mesh.triangles.extend_from_slice(side);
        mesh.surfaces.extend(side.iter().map(|_| number as u32));
    }
    let above = STEPS.map(|off| (Vec3::Z * off, Place::Outside));
    check(Model::new(surfaces, mesh), &above);
}

/// The way in which a script finds a wall: it halves the way between a point inside and one outside.
#[test]
fn a_wall_found_by_halving() {
    let bar = Whole::new(round_bar(5.0, 0.0, 8.0));
    for out in around() {
        let (mut inside, mut outside) = (4.0, 6.0);
        while outside - inside > 1e-9 {
            let middle = 0.5 * (inside + outside);
            match exact_place(&bar.body(), out * middle + Vec3::Z * 3.0, ON).unwrap() {
                Some(Place::Inside) => inside = middle,
                _ => outside = middle,
            }
        }
        assert!((inside - (5.0 - ON)).abs() < 1e-8, "{inside}");
    }
}

#[test]
fn where_there_is_no_answer() {
    let open = Whole::new(box_model(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0)));
    let p = v(0.5, 0.5, 1.0);
    let mut side = open.model.body.mesh.clone();
    side.triangles.truncate(4);
    side.surfaces.truncate(4);
    let tree = Tree::new(&side).unwrap();
    assert_eq!(tree.place_apart(v(0.5, 0.5, 0.5)), None);
    let body =
        body::measure::Thing::Body { shapes: &open.model.shapes, mesh: &side, topology: &open.topology, tree: &tree };
    assert_eq!(exact_place(&body, p, ON), Ok(None));
    let refused = exact_place(&open.face(5), p, ON).unwrap_err();
    assert_eq!(refused.fault, Fault::Refused);
    for tolerance in [-1e-9, 0.0051, f64::NAN] {
        assert_eq!(exact_place(&open.body(), p, tolerance).unwrap_err().fault, Fault::Argument);
    }
    // Facets 0.05 mm beside their surface say nothing about it.
    let whole = Whole::new(box_model(Vec3::ZERO, v(1.0, 1.0, 1.0)));
    let mut shapes = whole.model.shapes.clone();
    shapes.surfaces[5] = plane(v(0.0, 0.0, 1.05), Vec3::Z);
    let (mesh, topology, tree) = (&whole.model.body.mesh, &whole.topology, &whole.tree);
    let body = body::measure::Thing::Body { shapes: &shapes, mesh, topology, tree };
    let limit = exact_place(&body, v(0.5, 0.5, 1.0), ON).unwrap_err();
    assert_eq!(limit, Error::limit("the facets lie too far from their surface"));
    // Far away the facets are enough, near them they say nothing.
    assert_eq!(open.tree.place_apart(p + Vec3::Z * 0.009), None);
    assert_eq!(open.tree.place_apart(p + Vec3::Z * 0.011), Some(Place::Outside));
    assert_eq!(open.tree.place_apart(p - Vec3::Z * 0.011), Some(Place::Inside));
}

fn between(random: &mut Random, low: f64, high: f64) -> f64 {
    low + (high - low) * random.next()
}
