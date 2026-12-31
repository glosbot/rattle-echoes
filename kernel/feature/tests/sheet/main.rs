// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces moved beside a body, and solids made from them, with areas and volumes found by hand.

#[path = "../edges/parts.rs"]
#[allow(dead_code)]
mod parts;

use body::measure::Tree;
use body::{Body, Mesh, Shapes};
use feature::{Axis, Knife, Revolve, offset, revolve, split, thicken};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Fault, Matrix, Result, Vec3};
use parts::{Part, circle, close, line, outline, polygon, rectangle, rounded, v};
use std::f64::consts::{PI, TAU};

/// The face at a place on the surface.
#[track_caller]
fn face(part: &Part, x: f64, y: f64, z: f64) -> u32 {
    let nearest = Tree::new(&part.body.mesh).expect("triangles").nearest(v(x, y, z));
    assert!(nearest.distance < 0.003, "nothing is at {x} {y} {z}, but {} mm beside it", nearest.distance);
    let at = |face: &body::Face| face.triangles.contains(&nearest.triangle);
    part.topology.faces.iter().position(at).expect("each triangle has a face") as u32
}

fn try_offset(part: &Part, faces: &[u32], distance: f64) -> Result<Part> {
    let mut shapes = part.shapes.clone();
    let body = offset(&mut shapes, &part.body, &part.topology, faces, distance)?;
    assert!(!body.solid);
    let part = Part::new(shapes, body);
    part.lies_on_its_surfaces();
    Ok(part)
}

#[track_caller]
fn beside(part: &Part, faces: &[u32], distance: f64) -> Part {
    try_offset(part, faces, distance).unwrap_or_else(|error| panic!("{error}"))
}

fn try_thick(sheet: &Part, thickness: f64, symmetric: bool) -> Result<Part> {
    let mut shapes = sheet.shapes.clone();
    let body = thicken(&mut shapes, &sheet.body, thickness, symmetric)?;
    assert!(body.solid);
    let part = Part::new(shapes, body);
    assert_eq!(part.body.mesh.check(), Ok(()));
    part.lies_on_its_surfaces();
    Ok(part)
}

#[track_caller]
fn thick(sheet: &Part, thickness: f64, symmetric: bool) -> Part {
    try_thick(sheet, thickness, symmetric).unwrap_or_else(|error| panic!("{error}"))
}

fn area(part: &Part) -> f64 {
    body::measure(&part.shapes, &part.body).expect("measures").area
}

/// 40 x 30 x 20 mm, standing on z = 0.
fn block() -> Part {
    Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0)
}

/// The top, the side at x = 20, and the rounding with the radius 5 between them.
fn bend() -> Part {
    let mut block = block();
    let edge = block.edges(|p| p.x == 20.0 && p.z == 20.0);
    let block = block.round(edge, 5.0);
    let slant = 5.0 * (1.0 - 0.5f64.sqrt());
    let faces = [(0.0, 20.0), (20.0 - slant, 20.0 - slant), (20.0, 10.0)].map(|(x, z)| face(&block, x, 0.0, z));
    beside(&block, &faces, 0.0)
}

#[test]
fn the_top_of_a_block() {
    let block = block();
    let top = face(&block, 0.0, 0.0, 20.0);
    for distance in [0.0, 3.0, -4.0] {
        let sheet = beside(&block, &[top], distance);
        close(area(&sheet), 1200.0);
        assert!(sheet.body.mesh.points.iter().all(|p| p.z == 20.0 + distance), "{distance}");
    }
    let sheet = beside(&block, &[top], 0.0);
    for (thickness, symmetric, low, high) in
        [(2.0, false, 20.0, 22.0), (-2.0, false, 18.0, 20.0), (2.0, true, 18.0, 22.0), (-2.0, true, 18.0, 22.0)]
    {
        let plate = thick(&sheet, thickness, symmetric);
        close(plate.volume(), 1200.0 * (high - low));
        assert_eq!(plate.faces(), [6, 0, 0]);
        let size = body::measure(&plate.shapes, &plate.body).expect("a size");
        assert!((size.low - v(-20.0, -15.0, low)).length() < 1e-6, "{thickness} {symmetric}");
        assert!((size.high - v(20.0, 15.0, high)).length() < 1e-6, "{thickness} {symmetric}");
    }
}

#[test]
fn two_faces_at_a_sharp_edge() {
    let block = block();
    let faces = [face(&block, 0.0, 0.0, 20.0), face(&block, 20.0, 0.0, 10.0)];
    for distance in [2.0, -2.0] {
        let sheet = beside(&block, &faces, distance);
        close(area(&sheet), (40.0 + distance + 20.0 + distance) * 30.0);
    }
    let sheet = beside(&block, &faces, 0.0);
    close(thick(&sheet, 2.0, false).volume(), (42.0 * 22.0 - 40.0 * 20.0) * 30.0);
    close(thick(&sheet, -2.0, false).volume(), (40.0 * 20.0 - 38.0 * 18.0) * 30.0);
    let both = thick(&sheet, 1.0, true);
    close(both.volume(), (41.0 * 21.0 - 39.0 * 19.0) * 30.0);
    // Two skins, two rims at the ends, and one at each side in which both faces end
    assert_eq!(both.faces(), [8, 0, 0]);
}

#[test]
fn a_sheet_bent_around_a_rounding() {
    let sheet = bend();
    let flat = (35.0 + 15.0) * 30.0;
    let quarter = |r: f64| PI / 4.0 * r * r * 30.0;
    close(area(&sheet), flat + PI / 2.0 * 5.0 * 30.0);
    let all = [0, 1, 2];
    for distance in [2.0, -2.0, -4.999] {
        close(area(&beside(&sheet, &all, distance)), flat + PI / 2.0 * (5.0 + distance) * 30.0);
    }
    for distance in [2.0, -2.0, -4.999, -5.0 + 1e-7, -5.0] {
        let solid = thick(&sheet, distance, false);
        close(solid.volume(), flat * distance.abs() + (quarter(5.0 + distance) - quarter(5.0)).abs());
        assert_eq!(solid.faces()[1], if distance < -4.9999 { 1 } else { 2 }, "{distance}");
    }
    // Behind the centre of the rounding the two flat faces cross
    let crossed = beside(&sheet, &all, -6.0);
    close(area(&crossed), (34.0 + 14.0) * 30.0);
    let profile = 40.0 * 20.0 - (1.0 - PI / 4.0) * 25.0;
    close(thick(&sheet, -6.0, false).volume(), (profile - 34.0 * 14.0) * 30.0);
}

#[test]
fn the_side_of_a_rod() {
    let rod = Part::prism(&[circle(0.0, 0.0, 10.0)], 0.0, 20.0);
    let side = face(&rod, 10.0, 0.0, 10.0);
    for distance in [2.0, -3.0] {
        close(area(&beside(&rod, &[side], distance)), TAU * (10.0 + distance) * 20.0);
    }
    let sheet = beside(&rod, &[side], 0.0);
    let ring = |a: f64, b: f64| PI * (b * b - a * a) * 20.0;
    for (thickness, symmetric, low, high) in
        [(2.0, false, 10.0, 12.0), (-2.0, false, 8.0, 10.0), (2.0, true, 8.0, 12.0)]
    {
        let pipe = thick(&sheet, thickness, symmetric);
        close(pipe.volume(), ring(low, high));
        assert_eq!(pipe.faces(), [2, 2, 0]);
    }
    for distance in [-10.0 + 1e-7, -10.0, -10.0 - 1e-7, -12.0] {
        for error in [try_offset(&rod, &[side], distance).err(), try_thick(&sheet, distance, false).err()] {
            let text = error.expect("no room for the face").text;
            assert!(text.contains("a cylinder with the radius 10 mm") && text.contains("vanishes"), "{text}");
        }
    }
}

/// The part of a ball with the radius 10 mm around the origin above a height. A turned arc, as the rim of a ball that
/// `split` cuts runs through the middles of facets, 0.0004 mm beside the ball.
fn cap(height: f64) -> Part {
    let mut shapes = Shapes::default();
    let rim = v((100.0 - height * height).sqrt(), height, 0.0);
    let arc = Curve::Circle { frame: Frame::WORLD, radius: 10.0 };
    let arc = Segment { curve: arc, start: rim.y.atan2(rim.x), end: TAU / 4.0 };
    let border = outline(vec![line(v(0.0, height, 0.0), rim), arc, line(v(0.0, 10.0, 0.0), v(0.0, height, 0.0))]);
    // The outlines lie in x and z
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: v(0.0, -1.0, 0.0) };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place, borders: &[border], axis, start: 0.0, end: TAU, solid: true };
    let body = revolve(&mut shapes, &step).expect("a part of a ball");
    Part::new(shapes, body)
}

#[test]
fn a_part_of_a_ball() {
    for height in [0.0, 6.0, -6.0] {
        let cap = cap(height);
        let sheet = beside(&cap, &[face(&cap, 0.0, 0.0, 10.0)], 0.0);
        close(area(&sheet), TAU * 10.0 * (10.0 - height));
        // The rim is a cone around the centre: the solid is a share of the whole hollow ball
        let share = |low: f64, high: f64| TAU / 3.0 * (1.0 - height / 10.0) * (high.powi(3) - low.powi(3));
        close(thick(&sheet, 2.0, false).volume(), share(10.0, 12.0));
        close(thick(&sheet, -2.0, false).volume(), share(8.0, 10.0));
    }
}

#[test]
fn a_pipe_that_is_cut_at_a_slant() {
    // The normals along the ellipse at its end lie level: the rim is a screw, no plane and no cone
    let rod = Part::prism(&[circle(0.0, 0.0, 10.0)], -20.0, 20.0);
    let place = Frame::new(v(0.0, 0.0, 5.0), v(-1.0, 0.0, 2.0), Vec3::Y).expect("a plane");
    let mut shapes = rod.shapes.clone();
    let parts = split(&mut shapes, &rod.body, Knife::Plane(&place)).expect("two parts");
    let below = |body: &&Body| body.mesh.points.iter().any(|p| p.z == -20.0);
    let lower = Part::new(shapes, parts.iter().find(below).expect("the lower part").clone());
    let sheet = beside(&lower, &[face(&lower, 10.0, 0.0, -10.0)], 0.0);
    // Opposite places of the end are 5 mm high in the mean, and the bottom is at -20
    close(area(&sheet), TAU * 10.0 * 25.0);
    let pipe = thick(&sheet, 2.0, false);
    close(pipe.volume(), PI * (144.0 - 100.0) * 25.0);
    let pipe = thick(&sheet, -2.0, false);
    close(pipe.volume(), PI * (100.0 - 64.0) * 25.0);
}

#[test]
fn the_whole_skin_of_a_block() {
    let block = block();
    let all: Vec<u32> = (0..6).collect();
    let sheet = beside(&block, &all, 2.0);
    close(area(&sheet), 2.0 * (44.0 * 34.0 + 44.0 * 24.0 + 34.0 * 24.0));
    let skin = beside(&block, &all, 0.0);
    close(thick(&skin, -2.0, false).volume(), 40.0 * 30.0 * 20.0 - 36.0 * 26.0 * 16.0);
}

#[test]
fn what_is_refused() {
    let block = block();
    let top = face(&block, 0.0, 0.0, 20.0);
    let fault = |result: Result<Part>| result.err().expect("an error").fault;
    assert_eq!(fault(try_offset(&block, &[], 1.0)), Fault::Argument);
    assert_eq!(fault(try_offset(&block, &[6], 1.0)), Fault::Argument);
    assert_eq!(fault(try_offset(&block, &[top], f64::NAN)), Fault::Refused);
    assert_eq!(fault(try_thick(&block, 1.0, false)), Fault::Refused);
    let sheet = beside(&block, &[top], 0.0);
    for thickness in [0.0, 1e-4, f64::NAN, f64::INFINITY] {
        assert_eq!(fault(try_thick(&sheet, thickness, false)), Fault::Refused);
    }
}

#[test]
fn a_border_that_comes_to_a_sharp_edge_at_a_slant() {
    // The end at y = 0 runs aslant to the edge between the top and the side: y = x / 4, also for the moved top. The side
    // ends at y = 5 as before. `tests/walls/slant.rs` has more of them
    let slanted = Part::prism(&[polygon(&[(0.0, 0.0), (20.0, 5.0), (20.0, 30.0), (0.0, 30.0)])], 0.0, 10.0);
    let faces = [face(&slanted, 10.0, 15.0, 10.0), face(&slanted, 20.0, 15.0, 5.0)];
    for by in [1.0, -1.0] {
        let x = 20.0 + by;
        close(area(&beside(&slanted, &faces, by)), 30.0 * x - x * x / 8.0 + 25.0 * (10.0 + by));
    }
}

#[test]
fn faces_that_run_into_each_other() {
    // The two sides of a slot 3 mm wide, and its floor
    let slot =
        [(0.0, 0.0), (23.0, 0.0), (23.0, 20.0), (13.0, 20.0), (13.0, 5.0), (10.0, 5.0), (10.0, 20.0), (0.0, 20.0)];
    let part = Part::prism(&[polygon(&slot)], 0.0, 30.0);
    let faces = [face(&part, 10.0, 12.0, 15.0), face(&part, 11.5, 5.0, 15.0), face(&part, 13.0, 12.0, 15.0)];
    close(area(&beside(&part, &faces, 1.0)), (14.0 + 1.0 + 14.0) * 30.0);
    for distance in [1.5, 2.0] {
        let error = try_offset(&part, &faces, distance).err().expect("no room between them");
        assert!(error.text.contains("face "), "{}", error.text);
    }
}

/// Places in x and z, turned around z.
fn turned(corners: &[(f64, f64)]) -> Part {
    let mut shapes = Shapes::default();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: v(0.0, -1.0, 0.0) };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let borders = [polygon(corners)];
    let step = Revolve { place, borders: &borders, axis, start: 0.0, end: TAU, solid: true };
    let body = revolve(&mut shapes, &step).expect("a turned part");
    Part::new(shapes, body)
}

/// The same outline moved outwards: its sides but the one on the axis go along their normals, and neighbours go on until
/// they meet. None where a side has no length left.
fn wider(corners: &[(f64, f64)], distance: f64) -> Option<Vec<(f64, f64)>> {
    wider_without(corners, distance, 0)
}

/// The way along a side.
fn way(all: &[(f64, f64)], i: usize) -> (f64, f64) {
    let (from, to) = (all[i], all[(i + 1) % all.len()]);
    (to.0 - from.0, to.1 - from.1)
}

/// As `wider`, without the sides whose bit is set in `gone`.
fn wider_without(corners: &[(f64, f64)], distance: f64, gone: u32) -> Option<Vec<(f64, f64)>> {
    let count = corners.len();
    let left: Vec<usize> = (0..count).filter(|i| gone & 1 << i == 0).collect();
    let sides: Vec<[f64; 3]> = left
        .iter()
        .copied()
        .map(|i| {
            let ((x, z), (next_x, next_z)) = (corners[i], corners[(i + 1) % count]);
            let length = (next_x - x).hypot(next_z - z);
            let (a, b) = ((next_z - z) / length, (x - next_x) / length);
            [a, b, a * x + b * z + if x == 0.0 && next_x == 0.0 { 0.0 } else { distance }]
        })
        .collect();
    let old: Vec<(f64, f64)> = left.iter().map(|i| way(corners, *i)).collect();
    let count = left.len();
    let moved: Vec<(f64, f64)> = (0..count)
        .map(|i| {
            let ([a, b, c], [d, e, f]) = (sides[(i + count - 1) % count], sides[i]);
            let size = a * e - b * d;
            ((c * e - b * f) / size, (a * f - c * d) / size)
        })
        .collect();
    let goes_on = |i: usize| {
        let (old, new) = (old[i], way(&moved, i));
        old.0 * new.0 + old.1 * new.1 > 0.0
    };
    (moved.iter().all(|(x, _)| *x > -1e-9) && (0..count).all(goes_on)).then_some(moved)
}

/// The moved outline without the sides that vanish: the fewest without which the others make an outline.
fn fewer(corners: &[(f64, f64)], distance: f64) -> Vec<Vec<(f64, f64)>> {
    let count = corners.len();
    for size in 1..=count - 3 {
        let sets = (0..1u32 << count).filter(|set| set.count_ones() as usize == size);
        let found: Vec<_> = sets.filter_map(|set| wider_without(corners, distance, set)).collect();
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

/// Area and volume of a turned outline (Guldin).
fn turned_sizes(corners: &[(f64, f64)]) -> [f64; 2] {
    let sides = corners.iter().zip(corners.iter().cycle().skip(1));
    let size = |((x, z), (next_x, next_z)): (&(f64, f64), &(f64, f64))| {
        let side = PI * (x + next_x) * (next_x - x).hypot(next_z - z);
        [side, PI / 3.0 * (next_z - z) * (x * x + x * next_x + next_x * next_x)]
    };
    sides.map(size).fold([0.0; 2], |all, one| [all[0] + one[0], all[1] + one[1]])
}

/// Moves the whole skin of a turned outline and compares it with the outline moved.
#[track_caller]
fn moves(corners: &[(f64, f64)], distance: f64) {
    let part = turned(corners);
    let all: Vec<u32> = (0..part.topology.faces.len() as u32).collect();
    let sheet = try_offset(&part, &all, distance);
    match (wider(corners, distance), sheet) {
        (Some(moved), Ok(sheet)) => {
            let known = body::measure(&sheet.shapes, &Body { solid: true, ..sheet.body.clone() }).expect("measures");
            let [area, volume] = turned_sizes(&moved);
            assert!((known.area - area).abs() < 1e-6 * area, "{corners:?} by {distance}: {} for {area}", known.area);
            assert!((known.volume - volume).abs() < 1e-6 * volume, "{corners:?} by {distance}: {known:?} for {volume}");
        }
        (None, Err(error)) => assert!(error.text.contains("face "), "{}", error.text),
        (Some(_), Err(error)) => panic!("{corners:?} by {distance}: {error}"),
        (None, Ok(sheet)) => {
            // Sides have vanished; the others go on until they meet. Of two such outlines only one keeps its distance
            // from all sides: inwards the smaller one, outwards the larger one
            let sizes = fewer(corners, distance).iter().map(|moved| turned_sizes(moved)).collect::<Vec<_>>();
            let [area, volume] =
                sizes.into_iter().min_by(|a, b| (distance * b[1]).total_cmp(&(distance * a[1]))).expect("an outline");
            let known = body::measure(&sheet.shapes, &Body { solid: true, ..sheet.body.clone() }).expect("measures");
            assert!((known.area - area).abs() < 1e-6 * area, "{corners:?} by {distance}: {} for {area}", known.area);
            assert!((known.volume - volume).abs() < 1e-6 * volume, "{corners:?} by {distance}: {known:?} for {volume}");
        }
    }
}

#[test]
fn a_roof_that_is_a_cone_moves_past_its_tip() {
    for degrees in [8.0, 30.0, 55.0, 80.0_f64] {
        let steep = degrees.to_radians().tan();
        // Up to a flat top, up to the tip, and up to a neck
        let roof = |x: f64| (x, 20.0 + (20.0 - x) * steep);
        let can = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)];
        let (flat, neck) = (roof(10.0), roof(6.0));
        let tops = [vec![flat, (0.0, flat.1)], vec![roof(0.0)], vec![neck, (6.0, neck.1 + 12.0), (0.0, neck.1 + 12.0)]];
        for top in tops {
            let corners = [&can[..], &top].concat();
            for distance in [60.0, 20.0, 0.5, -5.0, -12.0] {
                moves(&corners, distance);
            }
        }
    }
}

#[test]
fn a_tank_with_a_roof_gets_a_thick_skin() {
    let eave = 120.0 + 37.0 * 30.0_f64.to_radians().tan();
    let flat = vec![(0.0, 0.0), (55.0, 0.0), (55.0, 120.0), (18.0, eave), (0.0, eave)];
    let steep = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (10.0, 30.0), (0.0, 30.0)];
    let collar = 120.0 + 39.0 * 30.0_f64.to_radians().tan();
    let neck =
        vec![(0.0, 0.0), (55.0, 0.0), (55.0, 120.0), (16.0, collar), (16.0, collar + 32.0), (0.0, collar + 32.0)];
    for (corners, distance) in [(flat, 15.0), (steep, 20.0), (neck, 20.0)] {
        moves(&corners, distance);
        let part = turned(&corners);
        let all: Vec<u32> = (0..part.topology.faces.len() as u32).collect();
        let wall = thick(&beside(&part, &all, 0.0), distance, false);
        let moved = wider(&corners, distance).expect("it only grows");
        close(wall.volume(), turned_sizes(&moved)[1] - turned_sizes(&corners)[1]);
    }
}

#[test]
fn a_pocket_that_is_a_cone_moves_past_its_tip() {
    for degrees in [20.0, 45.0, 70.0_f64] {
        let deep = 10.0 * degrees.to_radians().tan();
        let corners = [(0.0, 0.0), (60.0, 0.0), (60.0, 40.0 + deep), (15.0, 40.0 + deep), (5.0, 40.0), (0.0, 40.0)];
        for distance in [-12.0, -4.0, 1.0, 4.0, 9.0] {
            moves(&corners, distance);
        }
    }
}

#[test]
fn a_slab_with_round_corners_and_round_edges() {
    // The rings at the corners touch the flat faces along arcs, which the facets cut short
    let small = (40.0, 30.0, 8.0, 1.0, [2.0, -0.5]);
    let large = [1.0, 4.0].map(|radius| (140.0, 70.0, 12.0, radius, [2.0, 0.3]));
    for (x, y, corner, radius, distances) in [small, large[0], large[1]] {
        let mut slab = Part::prism(&[rounded(x, y, corner)], 0.0, 9.0);
        let edges = slab.edges(|p| p.z == 0.0 || p.z == 9.0);
        let slab = slab.round(edges, radius);
        let bottom = face(&slab, 0.0, 0.0, 0.0);
        let faces: Vec<u32> = (0..slab.topology.faces.len() as u32).filter(|face| *face != bottom).collect();
        for distance in distances {
            // A slab grows by its skin: every part of it is a sum of flat parts and of turned ones
            let (own, round) = (corner + distance, radius + distance);
            let flat = |cut: f64| (x - 2.0 * cut) * (y - 2.0 * cut) - (4.0 - PI) * (corner - cut) * (corner - cut);
            let around = |r: f64| 2.0 * (x - 2.0 * corner) + 2.0 * (y - 2.0 * corner) + TAU * r;
            let side = around(own) * (9.0 - 2.0 * radius);
            // A quarter of a circle turned around: its middle lies 2 r / π beside its centre (Guldin)
            let quarter = PI / 2.0 * round * around(corner - radius + 2.0 * round / PI);
            let sheet = beside(&slab, &faces, distance);
            let expected = flat(radius) + side + 2.0 * quarter;
            assert!((area(&sheet) - expected).abs() < 1e-6 * expected, "{x} {radius} by {distance}: {}", area(&sheet));
        }
    }
}

/// The wall over the parabola y = x² / 40 from x = 0 to 20, 30 mm high, with nothing but its triangles: its edges are
/// found again on the surface, and run with the lines of it or against them. `turned` tells which way u and v go.
fn bow(turned: [bool; 2]) -> Part {
    let points = [v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(20.0, 10.0, 0.0)];
    let ends = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let line = Spline { degree: 2, knots: ends, points: points.to_vec(), weights: Vec::new() };
    let line = if turned[0] { line.reversed() } else { line };
    let up = v(0.0, 0.0, 30.0);
    let surface = if turned[1] {
        SplineSurface::extruded(&line.moved(&Matrix { origin: up, ..Matrix::IDENTITY }), -up)
    } else {
        SplineSurface::extruded(&line, up)
    };
    let ways = (surface.domain_u(), surface.domain_v());
    let surface = Surface::Spline(surface.into());
    let patch = surface.facets(ways.0, ways.1, 0.002, (&[], &[])).expect("triangles");
    let mesh = Mesh { surfaces: vec![0; patch.triangles.len()], points: patch.points, triangles: patch.triangles };
    Part::new(Shapes { surfaces: vec![surface], ..Shapes::default() }, Body { mesh, solid: false })
}

/// Length of the parabola from x = 0 to 20: with s = x / 20 it is 10 (s √(1 + s²) + asinh s) at s = 1.
fn along_the_bow() -> f64 {
    10.0 * (2.0f64.sqrt() + 1.0f64.asinh())
}

const TURNS: [[bool; 2]; 4] = [[false, false], [true, false], [false, true], [true, true]];

#[test]
fn a_sheet_whose_edges_run_against_their_curves() {
    for turned in TURNS {
        let sheet = bow(turned);
        close(area(&sheet), along_the_bow() * 30.0);
        // As much is missing on the hollow side as is too much on the other
        let part = thick(&sheet, 0.5, true);
        close(body::measure(&part.shapes, &part.body).expect("measures").volume, along_the_bow() * 30.0);
        assert_eq!([part.topology.faces.len(), part.topology.edges.len(), part.topology.corners.len()], [6, 12, 8]);
    }
}
