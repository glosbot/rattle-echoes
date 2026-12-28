// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies whose edges follow one curve with different points: the foot of a tray, whose chamfer ends in an outline with
//! round corners from which a second body goes on.

use crate::grid::Maker;
use crate::shapes::{v, volume};
use body::{Body, Mesh, Shapes, cut, intersect, join, measure};
use geom::{Frame, Surface};
use num::Vec3;
use std::collections::BTreeSet;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// Half of the side of the foot at its wide end, and the radius of its corners there.
const HALF: f64 = 20.75;
const ROUND: f64 = 4.0;

/// The outline of a square with round corners at a height, `inset` smaller all around; each corner has `steps` edges.
fn outline(inset: f64, height: f64, steps: u32) -> Vec<Vec3> {
    let (middle, radius) = (HALF - ROUND, ROUND - inset);
    let corner = |i: u32| {
        let (x, y) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][i as usize];
        (0..=steps).map(move |k| {
            let (sine, cosine) = (FRAC_PI_2 * (i as f64 + k as f64 / steps as f64)).sin_cos();
            v(x * middle + radius * cosine, y * middle + radius * sine, height)
        })
    };
    (0..4).flat_map(corner).collect()
}

/// A body with straight sides between outlines one above the other, given as inset and height.
fn stack(make: &mut Maker, levels: &[(f64, f64)], steps: u32) -> Body {
    let mut mesh = Mesh::default();
    let count = 4 * (steps + 1);
    for &(inset, height) in levels {
        mesh.points.extend(outline(inset, height, steps).into_iter().map(|p| make.frame.point(p)));
    }
    let frame = make.frame;
    let mut plane = |origin: Vec3, z: Vec3| {
        make.shapes.number(Surface::Plane { frame: Frame::around(frame.point(origin), frame.vector(z)).unwrap() })
    };
    let ends = [levels[0], levels[levels.len() - 1]].map(|level| plane(v(0.0, 0.0, level.1), Vec3::Z));
    for i in 1..count - 1 {
        mesh.triangles.push([0, i + 1, i]);
        mesh.surfaces.push(ends[0]);
        let last = count * (levels.len() as u32 - 1);
        mesh.triangles.push([last, last + i, last + i + 1]);
        mesh.surfaces.push(ends[1]);
    }
    for (level, pair) in levels.windows(2).enumerate() {
        let [(inset, low), (above, high)] = [pair[0], pair[1]];
        let slope = (inset - above) / (high - low);
        for i in 0..count {
            let (corner, step) = (i / (steps + 1), i % (steps + 1));
            let (sine, cosine) = (FRAC_PI_2 * corner as f64).sin_cos();
            let surface = if step == steps {
                let out = v(-sine, cosine, -slope);
                Surface::Plane {
                    frame: Frame::around(
                        frame.point(v(-sine, cosine, 0.0) * (HALF - inset) + Vec3::Z * low),
                        frame.vector(out),
                    )
                    .unwrap(),
                }
            } else {
                let middle = v(cosine - sine, sine + cosine, 0.0) * (HALF - ROUND);
                let frame = Frame { origin: frame.point(middle + Vec3::Z * low), ..frame };
                let radius = ROUND - inset;
                if slope == 0.0 {
                    Surface::Cylinder { frame, radius }
                } else {
                    Surface::Cone { frame, radius, half_angle: slope.atan() }
                }
            };
            let surface = make.shapes.number(surface);
            let [a, b] = [i, (i + 1) % count].map(|i| level as u32 * count + i);
            mesh.triangles.extend([[a, b, b + count], [a, b + count, a + count]]);
            mesh.surfaces.extend([surface; 2]);
        }
    }
    Body { mesh, solid: true }
}

/// The exact volume between two outlines.
fn between((inset, low): (f64, f64), (above, high): (f64, f64)) -> f64 {
    let area = |inset: f64| {
        let radius = ROUND - inset;
        4.0 * (HALF - inset).powi(2) - (4.0 - PI) * radius * radius
    };
    // The area is a square function of the height.
    (high - low) * (area(inset) + 4.0 * area((inset + above) / 2.0) + area(above)) / 6.0
}

fn places() -> [Frame; 2] {
    [Frame::WORLD, Frame::new(v(3.0, -7.0, 11.0), v(0.3, -0.5, 0.8), v(1.0, 0.2, 0.1)).unwrap()]
}

#[test]
fn a_foot_that_goes_on_below_its_chamfer() {
    for frame in places() {
        for (steps, others) in [(24, 15), (24, 13), (15, 24), (12, 12)] {
            let mut make = Maker::new(frame, ROUND, 0.0);
            let (levels, ends) = ([(0.0, 0.0), (0.0, 2.15), (2.4, 4.55)], [(2.4, 4.55), (2.4, 6.0)]);
            let wide = stack(&mut make, &levels, steps);
            let narrow = stack(&mut make, &ends, others);
            let foot = join(&make.shapes, &[&wide, &narrow]).unwrap();
            // Two ends; four walls and four corners at each of the three heights.
            assert_eq!(make.count(&foot), [14, 12], "{steps} and {others} steps");
            let exact = between(levels[0], levels[1]) + between(levels[1], levels[2]) + between(ends[0], ends[1]);
            let found = measure(&make.shapes, &foot).unwrap().volume;
            assert!((found - exact).abs() < 1e-6 * exact, "{steps} and {others} steps: {found}, not {exact}");
            // And away again.
            let rest = cut(&make.shapes, &foot, &[&narrow]).unwrap();
            assert_eq!(make.count(&rest), [10, 8], "{steps} and {others} steps");
            assert!(intersect(&make.shapes, &wide, &narrow).unwrap().mesh.triangles.is_empty());
        }
    }
}

#[test]
fn a_countersunk_hole_in_two_cuts() {
    for frame in places() {
        for (steps, others) in [(24, 15), (24, 13), (15, 24)] {
            let mut make = Maker::new(frame, ROUND, 0.0);
            let block = make.block(40.0, 0.0, 10.0);
            let (wide, narrow) = ([(0.0, 0.0), (2.4, 2.4)], [(2.4, 2.4), (2.4, 10.0)]);
            let tools = [stack(&mut make, &wide, steps), stack(&mut make, &narrow, others)];
            let hole = cut(&make.shapes, &block, &[&tools[0], &tools[1]]).unwrap();
            assert_eq!(make.count(&hole), [6 + 8, 8], "{steps} and {others} steps, together");
            let first = cut(&make.shapes, &block, &[&tools[0]]).unwrap();
            let hole = cut(&make.shapes, &first, &[&tools[1]]).unwrap();
            assert_eq!(make.count(&hole), [6 + 8, 8], "{steps} and {others} steps, one after the other");
            let exact = 80.0 * 80.0 * 10.0 - between(wide[0], wide[1]) - between(narrow[0], narrow[1]);
            let found = measure(&make.shapes, &hole).unwrap().volume;
            assert!((found - exact).abs() < 1e-6 * exact, "{steps} and {others} steps: {found}, not {exact}");
        }
    }
}

#[test]
fn a_cone_and_a_cylinder_share_the_points_of_their_circle() {
    // Of the 25 and 16 points around a corner, 4 are the same.
    for (steps, others, points) in [(24, 15, 37), (15, 24, 37), (12, 12, 13)] {
        for frame in places() {
            let mut make = Maker::new(frame, ROUND, 0.0);
            let wide = stack(&mut make, &[(0.0, 0.0), (2.4, 2.4)], steps);
            let narrow = stack(&mut make, &[(2.4, 2.4), (2.4, 4.2)], others);
            let foot = join(&make.shapes, &[&wide, &narrow]).unwrap().mesh;
            let is_at = |corner: u32, height: f64| (frame.local(foot.points[corner as usize]).z - height).abs() < 1e-6;
            // The corners of the faces of one kind at a height.
            let around = |is_kind: fn(&Surface) -> bool, height: f64| -> BTreeSet<u32> {
                let faces = foot.triangles.iter().zip(&foot.surfaces);
                let own = faces.filter(|(_, surface)| is_kind(&make.shapes.surfaces[**surface as usize]));
                own.flat_map(|(t, _)| *t).filter(|&corner| is_at(corner, height)).collect()
            };
            let cone = [0.0, 2.4].map(|height| around(|surface| matches!(surface, Surface::Cone { .. }), height));
            let rod = [2.4, 4.2].map(|height| around(|surface| matches!(surface, Surface::Cylinder { .. }), height));
            assert_eq!(cone[1], rod[0], "{steps} and {others} steps");
            // A line runs on from each of them to the other end of both faces.
            for end in cone.iter().chain(&rod) {
                assert_eq!(end.len(), 4 * points, "{steps} and {others} steps");
            }
            // Nothing lies flat between the two.
            assert!(!foot.triangles.iter().any(|t| t.iter().all(|&corner| is_at(corner, 2.4))));
        }
    }
}

#[test]
fn a_bore_touches_a_cone_with_its_edge() {
    for frame in places() {
        for (steps, others) in [(90, 90), (90, 72), (64, 90), (48, 40)] {
            // The cone is as wide as the bore where the plate begins, and gets narrower inside of the bore.
            let mut make = Maker::new(frame, ROUND, 0.0);
            let block = make.block(8.0, 0.0, 3.0);
            let rod = make.rod(steps, 0.1, -1.0, 4.0);
            let plate = cut(&make.shapes, &block, &[&rod]).unwrap();
            let mut post = Maker::new(frame, ROUND, -3f64.sqrt());
            post.shapes = std::mem::take(&mut make.shapes);
            let cone = post.rod(others, 0.3, -1.0, 1.5);
            // Whole, and only a small piece of the circle.
            let small = post.body(&[(3.0, -0.7), (6.0, -0.7), (6.0, 0.2), (3.0, 0.2)], -0.5, 0.5);
            let [near, piece] = [&plate, &cone].map(|body| intersect(&post.shapes, body, &small).unwrap());
            for (a, b) in [(&plate, &cone), (&near, &piece)] {
                let what = format!("{steps} and {others} steps");
                for pair in [[a, b], [b, a]] {
                    let common = intersect(&post.shapes, pair[0], pair[1]).unwrap();
                    assert_eq!(common.mesh.triangles.len(), 0, "{what}: something is common");
                    let left = cut(&post.shapes, pair[0], &[pair[1]]).unwrap();
                    assert_eq!(post.count(&left), post.count(pair[0]), "{what}: the cut has made faces");
                    let [old, new] = [pair[0], &left].map(|body| measure(&post.shapes, body).unwrap().volume);
                    // New lines make the facets of the cone finer, and its volume a little larger.
                    assert!((old - new).abs() < 2e-5 * old, "{what}: {new} of {old} mm3 is left");
                }
            }
        }
    }
}

/// A rod whose axis goes through the origin, `lean` beside the direction that is `turn` round the z-axis. It ends `far`
/// away, and at the origin in a plane square to that direction, which has the surface `air`.
fn leaning_rod(shapes: &mut Shapes, far: f64, turn: f64, lean: f64, air: u32) -> Body {
    let (radius, sides) = (0.3, 32);
    let direction = |angle: f64| v(angle.cos(), angle.sin(), 0.0);
    let (axis, across) = (direction(turn + lean), direction(turn));
    let frame = Frame::new(Vec3::ZERO, axis, Vec3::Z).unwrap();
    let mut mesh = Mesh::default();
    for is_far in [false, true] {
        mesh.points.extend((0..sides).map(|i| {
            let (up, aside) = (TAU * i as f64 / sides as f64).sin_cos();
            let p = v(-axis.y, axis.x, 0.0) * (radius * aside) + Vec3::Z * (radius * up);
            p + axis * if is_far { far } else { -p.dot(across) / axis.dot(across) }
        }));
    }
    let side = shapes.number(Surface::Cylinder { frame, radius });
    let cap = shapes.number(Surface::Plane { frame: Frame::around(axis * far, axis).unwrap() });
    for i in 0..sides {
        let next = (i + 1) % sides;
        mesh.triangles.extend([[i, next, next + sides], [i, next + sides, i + sides]]);
        mesh.surfaces.extend([side; 2]);
        if i > 0 && next > 0 {
            mesh.triangles.extend([[0, next, i], [sides, sides + i, sides + next]]);
            mesh.surfaces.extend([air, cap]);
        }
    }
    if far < 0.0 {
        mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    Body { mesh, solid: true }
}

/// Two rods meet in a corner of half a degree, each on a wall. Beyond the corner each of them would dip into the wall of
/// the other one, and gets lines for that: at the end where the two meet, both get corners on them. That end has a plane
/// that is not its own, as with the tools of roundings, and nothing of it may be left.
#[test]
fn a_corner_on_a_line_stays_in_the_end_of_a_tool() {
    for (turn, sign) in [(0.0, 1.0), (0.0, -1.0), (FRAC_PI_4, 1.0), (FRAC_PI_4, -1.0)] {
        let mut shapes = Shapes::default();
        let air = shapes.surfaces.len() as u32;
        shapes.surfaces.push(Surface::Plane { frame: Frame::WORLD });
        let ways = [(-1.5, 0.004 * sign), (1.5, -0.004 * sign)];
        let rods = ways.map(|(far, lean)| leaning_rod(&mut shapes, far, turn, lean, air));
        for rod in &rods {
            assert!((volume(&rod.mesh) - 0.42).abs() < 0.01, "{}", volume(&rod.mesh));
        }
        let blocks = ways.map(|(far, lean)| {
            let up = v(-(turn + lean).sin(), (turn + lean).cos(), 0.0);
            let mut make = Maker::new(Frame::new(up * -0.3, up, Vec3::Z).unwrap(), 5.0, 0.0);
            make.shapes = std::mem::take(&mut shapes);
            let (low, high) = if far < 0.0 { (-2.0, 0.15) } else { (-0.15, 2.0) };
            let block = make.body(&[(-1.0, low), (1.0, low), (1.0, high), (-1.0, high)], -1.0, 0.0);
            shapes = make.shapes;
            block
        });
        let what = format!("turned by {turn}, side {sign}: something of the end is left");
        let all = join(&shapes, &[&blocks[0], &blocks[1], &rods[0], &rods[1]]).unwrap();
        assert!(!all.mesh.surfaces.contains(&air), "{what}");
        let block = join(&shapes, &[&blocks[0], &blocks[1]]).unwrap();
        let left = cut(&shapes, &block, &[&rods[0], &rods[1]]).unwrap();
        assert!(!left.mesh.surfaces.contains(&air), "{what}");
    }
}
