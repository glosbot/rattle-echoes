// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Volumes and faces worked out by hand.

use crate::hand;
use crate::parts::*;
use body::{Body, Shapes};
use feature::{Bevel, BevelSize};
use std::f64::consts::PI;

const TOP: f64 = 10.0;

fn on_top(p: num::Vec3) -> bool {
    p.z == TOP
}

#[test]
fn one_edge_of_a_box() {
    let mut part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, TOP);
    let edge = part.edges(|p| on_top(p) && p.x == 10.0);
    assert_eq!(edge.len(), 1);
    let done = part.bevel(edge, 2.0);
    close(done.volume(), 6000.0 - 30.0 * 2.0);
    assert_eq!(done.faces(), [7, 0, 0]);
}

#[test]
fn two_distances_and_an_angle() {
    let mut part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, TOP);
    let edge = part.edges(|p| on_top(p) && p.x == 10.0);
    let top_first = {
        let first = part.topology.edges[edge[0] as usize].faces[0];
        part.topology.faces[first as usize].centre.z == TOP
    };
    for flipped in [false, true] {
        let size = BevelSize::Two { first: 3.0, second: 1.0, flipped };
        let done = part.try_bevel(edge.clone(), size).unwrap();
        close(done.volume(), 6000.0 - 30.0 * 1.5);
        // The top keeps 17 or 19 of its 20 mm.
        let top = done.topology.faces.iter().find(|face| face.centre.z == TOP).unwrap();
        close(top.area, if top_first != flipped { 17.0 } else { 19.0 } * 30.0);
        let size = BevelSize::Angle { first: 3.0, angle: PI / 6.0, flipped };
        close(part.try_bevel(edge.clone(), size).unwrap().volume(), 6000.0 - 30.0 * 4.5 * (PI / 6.0).tan());
    }
}

/// What a bevel around a rectangle with these sides takes away.
fn frame(a: f64, b: f64, d: f64) -> f64 {
    (a + b) * d * d - 4.0 / 3.0 * d * d * d
}

#[test]
fn around_the_top_of_a_box() {
    let mut part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, TOP);
    let edges = part.edges(on_top);
    let done = part.bevel(edges, 2.0);
    close(done.volume(), 6000.0 - frame(20.0, 30.0, 2.0));
    assert_eq!(done.faces(), [10, 0, 0]);
}

#[test]
fn around_a_square_hole() {
    let mut part = Part::prism(&[rectangle(20.0, 30.0), hole(rectangle(6.0, 4.0))], 0.0, TOP);
    let edges = part.edges(|p| on_top(p) && p.x.abs() < 5.0 && p.y.abs() < 5.0);
    assert_eq!(edges.len(), 4);
    let done = part.bevel(edges, 1.5);
    close(done.volume(), 6000.0 - 240.0 - (10.0 * 1.5 * 1.5 + 4.0 / 3.0 * 1.5f64.powi(3)));
    assert_eq!(done.faces(), [14, 0, 0]);
}

#[test]
fn three_bevels_in_a_corner() {
    let (d, mut part) = (2.0, Part::prism(&[rectangle(20.0, 30.0)], 0.0, TOP));
    let edges = part.edges(|p| p.x == 10.0 && p.y == 15.0 || on_top(p) && (p.x == 10.0 || p.y == 15.0));
    assert_eq!(edges.len(), 3);
    let done = part.bevel(edges, d);
    let length = 20.0 + 30.0 + TOP;
    // In the cube at the corner a sixth stays.
    close(done.volume(), 6000.0 - (length - 3.0 * d) * d * d / 2.0 - 5.0 / 6.0 * d.powi(3));
    assert_eq!(done.faces(), [10, 0, 0]);
}

#[test]
fn all_edges_of_a_box() {
    let (d, mut part) = (2.0, Part::prism(&[rectangle(20.0, 30.0)], 0.0, TOP));
    let done = part.bevel((0..12).collect(), d);
    let length = 4.0 * (20.0 + 30.0 + TOP);
    close(done.volume(), 6000.0 - (length - 24.0 * d) * d * d / 2.0 - 8.0 * 5.0 / 6.0 * d.powi(3));
    assert_eq!(done.faces(), [26, 0, 0]);
}

#[test]
fn rim_of_a_disc_and_of_a_hole() {
    let (outer, inner, d) = (15.0, 6.0, 1.2);
    let mut part = Part::prism(&[circle(1.0, 2.0, outer), hole(circle(1.0, 2.0, inner))], 0.0, TOP);
    let whole = PI * (outer * outer - inner * inner) * TOP;
    close(part.volume(), whole);
    let edges = part.edges(on_top);
    assert_eq!(edges.len(), 2);
    let done = part.bevel(edges, d);
    let lost = PI * ((outer + inner) * d * d + (d.powi(3) - d.powi(3)) / 3.0);
    close(done.volume(), whole - lost);
    assert_eq!(done.faces(), [2, 2, 2]);
}

/// What a bevel around a rounded rectangle takes away.
fn rounded_frame(a: f64, b: f64, radius: f64, d: f64) -> f64 {
    let area = |s: f64| (a - 2.0 * s) * (b - 2.0 * s) - (4.0 - PI) * (radius - s).max(0.0).powi(2);
    sum(0.0, d.min(radius), |s| area(0.0) - area(s)) + sum(d.min(radius), d, |s| area(0.0) - area(s))
}

#[test]
fn a_rounded_plate_with_bevels_below_at_and_above_its_corner_radius() {
    for (radius, d, faces) in [(3.0, 1.0, [10, 4, 4]), (0.4, 0.4, [10, 4, 4]), (1.0, 1.5, [10, 4, 4])] {
        let mut part = Part::prism(&[rounded(20.0, 30.0, radius)], 0.0, TOP);
        let edges = part.edges(on_top);
        assert_eq!(edges.len(), 8);
        let whole = part.volume();
        let done = part.bevel(edges, d);
        close(done.volume(), whole - rounded_frame(20.0, 30.0, radius, d));
        assert_eq!(done.faces(), faces, "radius {radius}, bevel {d}");
    }
}

/// A sleeve whose hole is wider up to z = 2.
fn stepped(wide: f64, narrow: f64) -> Part {
    let mut shapes = Shapes::default();
    let sleeve = prism(&mut shapes, &[circle(0.0, 0.0, 18.0), hole(circle(0.0, 0.0, narrow))], 0.0, TOP);
    let step = prism(&mut shapes, &[circle(0.0, 0.0, wide)], -1.0, 2.0);
    let body = body::cut(&shapes, &sleeve, &[&step]).unwrap();
    Part::new(shapes, body)
}

#[test]
fn a_bevel_as_large_as_the_step_it_sits_on() {
    let (wide, narrow): (f64, f64) = (12.0, 11.3);
    let mut part = stepped(wide, narrow);
    let edge = part.edges(|p| p.z == 2.0 && (p.x.hypot(p.y) - narrow).abs() < 1e-9);
    assert_eq!(edge.len(), 1);
    let (whole, d) = (part.volume(), wide - narrow);
    let done = part.bevel(edge.clone(), d);
    let by_hand = PI * (narrow * d * d + d.powi(3) / 3.0);
    close(whole - done.volume(), by_hand);
    // The layers, which judge larger bodies, have to find it as well.
    let bevel = Bevel { edges: edge, size: BevelSize::Equal(d) };
    let layers = hand::volume(&part.shapes, &part.topology, &[bevel]).unwrap();
    assert!((layers - by_hand).abs() < 5e-6 * by_hand, "{layers}, by hand {by_hand}");
    // The step is gone.
    assert_eq!(done.faces(), [2, 3, 1]);
}

#[test]
fn half_a_disc() {
    // What lies above y = height in a circle.
    let above = |radius: f64, height: f64| {
        radius * radius * (height / radius).acos() - height * (radius * radius - height * height).sqrt()
    };
    let (radius, d) = (8.0, 1.0);
    let mut part = Part::prism(&[half(radius)], 0.0, TOP);
    let (whole, edges) = (part.volume(), part.edges(on_top));
    assert_eq!(edges.len(), 2);
    let done = part.bevel(edges, d);
    close(whole - done.volume(), sum(0.0, d, |s| above(radius, 0.0) - above(radius - s, s)));
    assert_eq!(done.faces(), [4, 1, 1]);
}

#[test]
fn an_inner_edge_gets_material() {
    let corner = polygon(&[(0.0, 0.0), (20.0, 0.0), (20.0, 5.0), (5.0, 5.0), (5.0, 20.0), (0.0, 20.0)]);
    let mut part = Part::prism(&[corner], 0.0, TOP);
    let (whole, edge) = (part.volume(), part.edges(|p| p.x == 5.0 && p.y == 5.0));
    assert_eq!(edge.len(), 1);
    let done = part.bevel(edge, 3.0);
    close(done.volume() - whole, TOP * 4.5);
    assert_eq!(done.faces(), [9, 0, 0]);
}

#[test]
fn a_round_inner_edge_gets_material() {
    let mut shapes = Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(40.0, 40.0)], 0.0, 5.0);
    let pin = prism(&mut shapes, &[circle(0.0, 0.0, 6.0)], 5.0, 15.0);
    let body: Body = body::join(&shapes, &[&plate, &pin]).unwrap();
    let mut part = Part::new(shapes, body);
    let (whole, edge) = (part.volume(), part.edges(|p| p.z == 5.0 && p.x.hypot(p.y) < 7.0));
    assert_eq!(edge.len(), 1);
    let done = part.bevel(edge, 2.0);
    close(done.volume() - whole, sum(0.0, 2.0, |s| PI * ((6.0 + s).powi(2) - 36.0)));
    assert_eq!(done.faces(), [7, 1, 1]);
}

#[test]
fn a_bevel_that_ends_at_a_wall_and_one_in_a_slanted_face() {
    // A step across a block: its upper edge runs from the wall at x = 0 to the slanted face.
    let mut shapes = Shapes::default();
    let slanted = polygon(&[(0.0, 0.0), (20.0, 0.0), (26.0, 12.0), (0.0, 12.0)]);
    let low = prism(&mut shapes, &[slanted], 0.0, 5.0);
    let wall = prism(&mut shapes, &[polygon(&[(-4.0, -3.0), (0.0, -3.0), (0.0, 15.0), (-4.0, 15.0)])], 0.0, TOP);
    let body = body::join(&shapes, &[&low, &wall]).unwrap();
    let mut part = Part::new(shapes, body);
    let (whole, edge) = (part.volume(), part.edges(|p| p.z == 5.0 && p.y == 0.0));
    assert_eq!(edge.len(), 1);
    let d: f64 = 1.5;
    let done = part.bevel(edge, d);
    // At the depth y the edge is 20 + y / 2 long.
    close(whole - done.volume(), sum(0.0, d, |y| (d - y) * (20.0 + y / 2.0)));
}

#[test]
fn a_plate_in_any_direction() {
    let borders = [rounded(20.0, 30.0, 1.0), hole(circle(-4.0, 9.0, 2.5)), hole(rectangle(4.0, 3.0))];
    let mut upright = Part::prism(&borders, 0.0, TOP);
    let edges = upright.edges(on_top);
    let whole = upright.volume();
    let done = upright.bevel(edges, 1.5);
    let hole = PI * (2.5 * 1.5 * 1.5 + 1.5f64.powi(3) / 3.0) + 7.0 * 1.5 * 1.5 + 4.0 / 3.0 * 1.5f64.powi(3);
    close(whole - done.volume(), rounded_frame(20.0, 30.0, 1.0, 1.5) + hole);

    let place = geom::Frame::new(v(31.0, -7.0, 12.0), v(1.0, -2.0, 0.7), v(1.0, 1.0, 0.0)).unwrap();
    let mut shapes = Shapes::default();
    let body = placed(&mut shapes, place, &borders, 0.0, TOP);
    let mut part = Part::new(shapes, body);
    let edges = part.edges(|p| (place.local(p).z - TOP).abs() < 1e-9);
    let tilted = part.bevel(edges.clone(), 1.5);
    close(tilted.volume(), done.volume());
    assert_eq!(tilted.faces(), done.faces());
    // The same again gives the same bits.
    let again = part.bevel(edges, 1.5);
    assert_eq!(tilted.body.mesh.triangles, again.body.mesh.triangles);
    let bits = |part: &Part| -> Vec<[u64; 3]> {
        part.body.mesh.points.iter().map(|p| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]).collect()
    };
    assert_eq!(bits(&tilted), bits(&again));
}

/// The foot of a tray: a block with round corners that a bevel takes away altogether, a straight neck on the end of it,
/// and a bevel around the neck. The round corners of the neck begin and end in circles that they share with a cone, and
/// their facets are wider than those of the tool.
#[test]
fn the_neck_on_a_bevel() {
    let area = |inset: f64| (42.0 - 2.0 * inset).powi(2) - (4.0 - PI) * (4.0 - inset).powi(2);
    let upright = geom::Frame::WORLD;
    let tilted = geom::Frame::new(v(31.0, -7.0, 12.0), v(1.0, -2.0, 0.7), v(1.0, 1.0, 0.0)).unwrap();
    for (place, up) in [(upright, 1.0), (upright, -1.0), (tilted, 1.0), (tilted, -1.0)] {
        let at = |height: f64| move |p: num::Vec3| (place.local(p).z - up * height).abs() < 1e-9;
        let mut shapes = Shapes::default();
        let block = placed(&mut shapes, place, &[rounded(42.0, 42.0, 4.0)], 0.0, up * 2.4);
        let mut part = Part::new(shapes, block);
        let edges = part.edges(at(2.4));
        let mut part = part.bevel(edges, 2.4);
        let neck = placed(&mut part.shapes, place, &[rounded(37.2, 37.2, 1.6)], up * 2.4, up * 5.0);
        let body = body::join(&part.shapes, &[&part.body, &neck]).unwrap();
        let mut part = Part::new(part.shapes, body);
        assert_eq!(part.faces(), [10, 4, 4]);
        let edges = part.edges(at(5.0));
        let done = part.bevel(edges, 0.8);
        assert_eq!(done.faces(), [14, 4, 8]);
        close(done.volume(), sum(0.0, 3.2, area) + 1.8 * area(2.4));
    }
}

/// The rim of a pocket with the shape of half a disc: in its two corners the bevels go on until they meet.
#[test]
fn the_rim_of_half_a_disc() {
    let mut part = Part::prism(&[rectangle(40.0, 40.0), hole(half(8.0))], 0.0, 10.0);
    let edges = part.edges(|p| p.z == 10.0 && p.x.abs() < 10.0 && p.y.abs() < 10.0);
    assert_eq!(edges.len(), 2);
    let done = part.bevel(edges, 1.0);
    // At the distance s from its lower end the slope has the outline of the pocket, wider by s
    let area = |s: f64| {
        let r: f64 = 8.0 + s;
        std::f64::consts::FRAC_PI_2 * r * r + s * (r * r - s * s).sqrt() + r * r * (s / r).asin()
    };
    close(part.volume() - done.volume(), sum(0.0, 1.0, |s| area(s) - area(0.0)));
    assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 2);
    done.lies_on_its_surfaces();
}
