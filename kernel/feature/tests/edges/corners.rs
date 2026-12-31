// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners in which roundings end or go on although more than two of them, or none exactly, fit together there. All
//! volumes and areas are worked out by hand, as integrals over the cross-section or over the height.

mod bend;
mod ends;
mod faults;
mod resting;
mod setback;
mod slanted;

use crate::parts::*;
use crate::rounds::{corner, lost, near, takes};
use feature::{Axis, Revolve, revolve};
use geom::{Curve, Frame, Surface};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Half the width of the tab.
const HALF: f64 = 2.0;
/// The slope of the cone, 30 degrees.
const RISE: f64 = PI / 6.0;

/// A disc of radius 10 whose upper edge at the height 4 runs up a cone, and a tab whose upper side is level with that
/// edge. So the edge is an outer one all around, but an inner one along the tab. In each corner beside the tab four
/// edges and four faces meet.
fn disc_with_a_tab() -> Part {
    let up = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let height = 4.0 + 4.0 * RISE.tan();
    let outline = polygon(&[(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (6.0, height), (0.0, height)]);
    let mut part = Part::prism(&[rectangle(1.0, 1.0)], 0.0, 1.0);
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turned = Revolve { place: up, borders: &[outline], axis, start: 0.0, end: TAU, solid: true };
    let disc = revolve(&mut part.shapes, &turned).expect("a disc");
    let tab = polygon(&[(-HALF, 7.0), (HALF, 7.0), (HALF, 13.0), (-HALF, 13.0)]);
    let tab = prism(&mut part.shapes, &[tab], 0.0, 4.0);
    Part::new(part.shapes.clone(), body::join(&part.shapes, &[&disc, &tab]).expect("one body"))
}

/// The integral of a weight over what the rounding takes away at the outer edge, by the distance from the axis.
fn taken(radius: f64, weight: impl Fn(f64) -> f64) -> f64 {
    let (x, z) = (10.0 - radius, 4.0 - radius * RISE.tan());
    // The ball touches the cylinder at the angle 0 and the cone at 60 degrees.
    sum(0.0, FRAC_PI_2 - RISE, |angle| {
        let at = x + radius * angle.cos();
        (4.0 + (10.0 - at) * RISE.tan() - z - radius * angle.sin()) * weight(at) * radius * angle.sin()
    })
}

/// The same over what it adds at the inner edge along the tab.
fn added(radius: f64, weight: impl Fn(f64) -> f64) -> f64 {
    let reach = radius * (RISE / 2.0).tan();
    let (x, z) = (10.0 + reach, 4.0 + radius);
    // The ball touches the tab right below its centre, and the cone 30 degrees further inwards.
    let part = |angle: f64| {
        let at = x - radius * angle.sin();
        (z - radius * angle.cos() - 4.0 - (10.0 - at).max(0.0) * RISE.tan()) * weight(at) * radius * angle.cos()
    };
    let edge = (reach / radius).asin();
    sum(0.0, edge, part) + sum(edge, RISE, part)
}

fn upper_edge(part: &Part) -> Vec<u32> {
    part.edges(|p| (p.z - 4.0).abs() < 1e-9 && (p.x.hypot(p.y) - 10.0).abs() < 1e-9)
}

#[test]
fn an_edge_that_turns_from_an_outer_into_an_inner_one() {
    for radius in [0.2, 0.5, 1.5] {
        let mut part = disc_with_a_tab();
        let edges = upper_edge(&part);
        assert_eq!(edges.len(), 2);
        let done = part.round(edges, radius);
        // Both roundings end in the sides of the tab, where one of the two faces beside each of them ends.
        let along_tab = |at: f64| at * 2.0 * (HALF / at).asin();
        let around = |at: f64| at * TAU - along_tab(at);
        near(&part, &done, taken(radius, around) - added(radius, along_tab), 1e-4);

        // The sides of the tab grow by both cross-sections, as they are cut there.
        let across = |at: f64| at / (at * at - HALF * HALF).sqrt();
        let side = 4.0 * (13.0 - (100.0 - HALF * HALF).sqrt()) + taken(radius, across) + added(radius, across);
        let sides = done.topology.faces.iter().filter(|face| {
            let plane = matches!(done.shapes.surfaces[face.surface as usize], Surface::Plane { frame } if frame.z.x.abs() > 0.9);
            plane && face.centre.x.abs() > HALF - 1e-6
        });
        let areas: Vec<f64> = sides.map(|face| face.area).collect();
        assert_eq!(areas.len(), 2);
        areas.into_iter().for_each(|area| close(area, side));
        // A torus along each edge, and nothing else is new.
        let tori = |part: &Part| {
            let round =
                |face: &&body::Face| matches!(part.shapes.surfaces[face.surface as usize], Surface::Torus { .. });
            part.topology.faces.iter().filter(round).count()
        };
        assert_eq!((tori(&done), done.topology.faces.len()), (2, part.topology.faces.len() + 2));
    }
}

/// One of the two alone goes on as an edge that is an inner one instead of an outer one. No ball can end there.
#[test]
fn half_of_such_an_edge_is_missing() {
    let mut part = disc_with_a_tab();
    for edge in upper_edge(&part) {
        assert_eq!(part.try_round(vec![edge], 0.5).err().expect("missing").fault, Fault::Missing);
    }
}

/// How long each half of the bent plate is.
const LONG: f64 = 40.0;

/// A plate whose upper wall has a bend in its middle, by twice this angle: an outer corner when it is positive, an inner
/// one otherwise. Each half ends square.
fn bent_plate(half: f64) -> Part {
    let (sin, cos) = half.sin_cos();
    let at = |side: f64, along: f64, depth: f64| (side * (along * cos - depth * sin), -along * sin - depth * cos);
    let [left, right] = [-1.0, 1.0].map(|side| [at(side, LONG, 0.0), at(side, LONG, 6.0)]);
    let corners = [left[0], left[1], (-10.0, -20.0), (10.0, -20.0), right[1], right[0], (0.0, 0.0)];
    Part::prism(&[polygon(&corners)], 0.0, 10.0)
}

fn bent_edge(part: &Part) -> Vec<u32> {
    let edges = part.edges(|p| p.z == 10.0 && p.y > -4.0 && (1.0..0.6 * LONG).contains(&p.x.abs()));
    assert_eq!(edges.len(), 2);
    edges
}

#[test]
fn edges_that_are_almost_one_line_meet_in_a_mitre() {
    for degrees in [0.01, 0.17, 0.4, -0.01, -0.17, -0.4, 8.0, -8.0] {
        let half = f64::to_radians(degrees);
        for radius in [0.3, 3.0] {
            let mut part = bent_plate(half);
            let edges = bent_edge(&part);
            let done = part.round(edges, radius);
            // As deep as `depth` in the plate, each half is shorter by `depth` times the tangent. The integral of that
            // depth over the cross-section is r³ (5/6 - π/4).
            let depth = radius.powi(3) * (5.0 / 6.0 - PI / 4.0);
            takes(&part, &done, 2.0 * (LONG * corner(radius) - half.tan() * depth));
            assert_eq!(done.round_faces(), [9, 2, 0, 0], "{degrees} degrees, {radius} mm");
            let area = LONG * radius * FRAC_PI_2 - radius * radius * half.tan() * (FRAC_PI_2 - 1.0);
            for face in &done.topology.faces {
                if matches!(done.shapes.surfaces[face.surface as usize], Surface::Cylinder { .. }) {
                    close(face.area, area);
                }
            }
        }
    }
}

#[test]
fn bevels_that_are_almost_one_line_meet_in_a_mitre() {
    for degrees in [0.17, 0.4, -0.17, -0.4] {
        let half = f64::to_radians(degrees);
        for size in [0.3, 3.0] {
            let mut part = bent_plate(half);
            let edges = bent_edge(&part);
            let done = part.bevel(edges, size);
            // The centre of the triangle lies at a third of its depth.
            takes(&part, &done, size * size * (LONG - half.tan() * size / 3.0));
            assert_eq!(done.faces(), [11, 0, 0], "{degrees} degrees, {size} mm");
        }
    }
}

/// A plate whose upper wall has a side of each of these lengths. Between two of them it bends by an angle in degrees:
/// an outer corner when it is positive, an inner one otherwise. Its two ends are square.
fn winding_plate(sides: &[f64], bends: &[f64]) -> (Part, Vec<u32>) {
    let mut wall = vec![(0.0, 0.0)];
    let (mut at, mut heading) = ((0.0, 0.0), 0.0);
    for (number, side) in sides.iter().enumerate() {
        at = (at.0 + side * f64::cos(heading), at.1 + side * f64::sin(heading));
        wall.push(at);
        heading -= bends.get(number).map_or(0.0, |bend| bend.to_radians());
    }
    let last = heading;
    let middles: Vec<_> = wall.windows(2).map(|w| v((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0, 10.0)).collect();
    let mut corners =
        vec![(0.0, -5.0), (0.0, -30.0), (at.0, -30.0), (at.0 + 5.0 * last.sin(), at.1 - 5.0 * last.cos())];
    corners.extend(wall.into_iter().rev());
    let part = Part::prism(&[polygon(&corners)], 0.0, 10.0);
    let edges = part.edges(|p| middles.iter().any(|middle| (p - *middle).length() < 1e-9));
    assert_eq!(edges.len(), sides.len());
    (part, edges)
}

/// The flatter a corner is, the further from it the wall around it crosses the line where a bevel or rounding ends on
/// the face above. Here that is further than one of the two sides is long. All the same they meet in a mitre.
#[test]
fn slight_bends_beside_short_sides() {
    let plates: [(&[f64], &[f64]); 6] = [
        // Going inwards, where such a side would have nothing left
        (&[8.0, 0.9, 7.0], &[-9.0, -2.4]),
        (&[8.0, 0.2, 7.0], &[-16.0, -24.0]),
        // Less than 6 degrees beside long sides
        (&[8.0, 7.0], &[-2.4]),
        // Going outwards, where the first side would go on through the corner behind the second one
        (&[8.0, 0.5, 7.0], &[12.0, -40.0]),
        (&[8.0, 0.09, 0.3, 7.0], &[15.0, -10.0, 12.0]),
        (&[8.0, 2.8, 1.7, 7.0], &[1.2, -24.0, -2.4]),
    ];
    for (sides, bends) in plates {
        let long: f64 = sides.iter().sum();
        let tangents: f64 = bends.iter().map(|bend| 2.0 * (bend.to_radians() / 2.0).tan()).sum();
        for size in [0.3, 0.15] {
            let (mut part, edges) = winding_plate(sides, bends);
            let [flat, ..] = part.faces();
            // As deep as `depth` in the plate, each mitre shortens both sides by `depth` times the tangent.
            let done = part.round(edges.clone(), size);
            let depth = size.powi(3) * (5.0 / 6.0 - PI / 4.0);
            takes(&part, &done, long * corner(size) - tangents * depth);
            assert_eq!(done.round_faces(), [flat, sides.len(), 0, 0], "{sides:?} {bends:?}, {size} mm round");

            let done = part.bevel(edges, size);
            takes(&part, &done, long * size * size / 2.0 - tangents * size.powi(3) / 6.0);
            assert_eq!(done.faces(), [flat + sides.len(), 0, 0], "{sides:?} {bends:?}, {size} mm");
        }
    }
}

/// A side between two outer corners that is too short for the mitres at both of its ends. Above the height at which
/// nothing of it is left its neighbours meet each other.
#[test]
fn a_side_that_a_rounding_uses_up() {
    let (long, short, half, radius) = (8.0, 0.1, f64::to_radians(20.0), 0.5);
    let (mut part, edges) = winding_plate(&[long, short, long], &[40.0, 40.0]);
    let done = part.round(edges, radius);
    let least = short / (2.0 * half.tan());
    let length = |depth: f64| {
        let first = depth.min(least);
        let rest = depth - first;
        2.0 * long + short - 4.0 * half.tan() * first - 2.0 * (2.0 * half).tan() * rest
    };
    let taken = sum(0.0, FRAC_PI_2, |angle| {
        let depth = radius * (1.0 - angle.cos());
        length(depth) * radius * (1.0 - angle.sin()) * radius * angle.sin()
    });
    takes(&part, &done, taken);
    assert_eq!(done.round_faces()[1], 3);
}

/// There the crossing of the two cylinders is no mitre.
#[test]
fn different_sizes_on_edges_that_are_almost_one_line() {
    let mut part = bent_plate(-0.003);
    let edges = bent_edge(&part);
    let sizes = [(vec![edges[0]], 1.0), (vec![edges[1]], 1.5)];
    assert_eq!(part.round_all(&sizes).err().expect("missing").fault, Fault::Missing);
}

/// The width of the grooves below is twice this.
const SLOT: f64 = 0.4;

/// A plate with its upper wall at y = 0 and a groove that begins there with a round end, whose centre lies `inset`
/// inside of the wall. It leans to the right by an angle from the direction straight into the plate.
fn grooved_plate(lean: f64, inset: f64, deep: f64) -> Part {
    let mut part = Part::prism(&[polygon(&[(-10.0, -10.0), (30.0, -10.0), (30.0, 0.0), (-10.0, 0.0)])], 0.0, 4.0);
    let way = v(lean.sin(), -lean.cos(), 0.0);
    let left = v(-lean.cos(), -lean.sin(), 0.0) * SLOT;
    let centre = v(0.0, -inset, 0.0);
    let far = centre + way * (12.0 / lean.cos());
    let turn = arc(centre.x, centre.y, SLOT, lean, lean + PI);
    let groove = outline(vec![
        turn,
        line(centre + left, far + left),
        line(far + left, far - left),
        line(far - left, centre - left),
    ]);
    let groove = prism(&mut part.shapes, &[groove], 4.0 - deep, 6.0);
    Part::new(part.shapes.clone(), body::cut(&part.shapes, &part.body, &[&groove]).expect("a groove"))
}

/// The area of the plate left of the groove, when it has grown by `grown` on its groove side and shrunk by `wall` at
/// its upper wall.
fn left_of_the_groove(lean: f64, inset: f64, wall: f64, grown: f64) -> f64 {
    let width = SLOT + grown;
    // Depths are counted from the centre of the round end. It ends at the depth `end` and goes on into the straight side.
    let (from, to, end) = (wall - inset, 10.0 - inset, width * lean.sin());
    let below =
        |depth: f64| (depth * (width * width - depth * depth).sqrt() + width * width * (depth / width).asin()) / 2.0;
    let round = if from < end { below(end) - below(from.max(-width)) } else { 0.0 };
    let start = from.max(end);
    let straight = |depth: f64| width * lean.cos() * depth - (depth - end).powi(2) / 2.0 * lean.tan();
    10.0 * (to - from) - round - (straight(to) - straight(start))
}

/// The upper edges at the wall, around the end of the groove and along its left side.
fn beside_the_groove(part: &Part, lean: f64) -> [Vec<u32>; 3] {
    let left = |p: Vec3| p.z == 4.0 && p.x < lean.tan() * -p.y;
    let wall = part.edges(|p| left(p) && p.y == 0.0);
    let inner = part.edges(|p| left(p) && p.y < 0.0 && p.y > -9.9 && p.x > -9.0);
    let bent = |edge: &u32| matches!(part.topology.edges[*edge as usize].curve.curve, Curve::Circle { .. });
    let (round, straight): (Vec<u32>, Vec<u32>) = inner.into_iter().partition(bent);
    assert_eq!((wall.len(), round.len(), straight.len()), (1, 1, 1));
    [wall, round, straight]
}

/// The rounding of the wall leaves the plate partly through the round end of the groove and partly through its side.
#[test]
fn an_edge_that_ends_at_a_groove_with_a_round_end() {
    for (lean, inset) in [(PI / 6.0, 0.0), (PI / 3.0, 0.0), (0.3, 0.1)] {
        for radius in [0.1, 0.3, 0.7] {
            let mut part = grooved_plate(lean, inset, 2.0);
            let [wall, ..] = beside_the_groove(&part, lean);
            let done = part.round(wall, radius);
            takes(&part, &done, lost(radius, |s| left_of_the_groove(lean, inset, s, 0.0)));
            assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 1);
        }
    }
}

/// Rounded along the wall, around the end of the groove and along its side, the plate loses at every height what lies
/// within the same distance from any of the three.
#[test]
fn the_corner_between_a_wall_and_a_groove_with_a_round_end() {
    for (lean, inset) in [(PI / 6.0, 0.0), (PI / 3.0, 0.0), (0.3, 0.1), (-0.09, 0.06)] {
        for radius in [0.1, 0.3, 0.7] {
            let mut part = grooved_plate(lean, inset, 2.0);
            let edges = beside_the_groove(&part, lean).concat();
            let done = part.round(edges, radius);
            takes(&part, &done, lost(radius, |s| left_of_the_groove(lean, inset, s, s)));
        }
    }
}

/// Here all of the short arc is so near to the wall that the ball touches the top only beyond it. That works while the
/// wall's edge is rounded, too, as above; alone it has no place.
#[test]
fn a_short_arc_beside_a_sharp_wall_has_no_room() {
    let (lean, inset) = (-0.09, 0.06);
    let mut part = grooved_plate(lean, inset, 2.0);
    let [_, round, straight] = beside_the_groove(&part, lean);
    let error = part.try_round([round, straight].concat(), 0.3).err().expect("no room");
    assert_eq!(error.fault, Fault::Refused, "{error:?}");
}

/// The ball touches the side of the groove as far below its edge as it is large. If the floor of the groove is higher
/// than that, it has nothing to rest on.
#[test]
fn a_groove_has_to_be_as_deep_as_the_ball() {
    let (lean, inset) = (PI / 6.0, 0.0);
    for (deep, radius) in [(0.25, 0.15), (0.4, 0.3), (0.25, 0.24)] {
        let mut part = grooved_plate(lean, inset, deep);
        let edges = beside_the_groove(&part, lean).concat();
        let done = part.round(edges, radius);
        takes(&part, &done, lost(radius, |s| left_of_the_groove(lean, inset, s, s)));
    }
    for (deep, radius) in [(0.25, 0.3), (0.25, 0.26), (0.4, 1.0)] {
        let mut part = grooved_plate(lean, inset, deep);
        let edges = beside_the_groove(&part, lean).concat();
        let error = part.try_round(edges, radius).err().expect("no room");
        assert_eq!(error.fault, Fault::Refused, "{error:?}");
    }
}
