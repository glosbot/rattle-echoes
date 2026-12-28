// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What cannot be done says so.

use crate::parts::*;
use feature::{BevelSize, Radius, Rounding, fillet};
use geom::{Curve, Segment};
use num::Fault;

fn fault(part: &mut Part, edges: Vec<u32>, size: BevelSize) -> Fault {
    part.try_bevel(edges, size).err().expect("no bevel fits").fault
}

#[test]
fn a_bevel_larger_than_its_face() {
    // 38 mm fit on the upper side and not on the wall below it, which is 6 mm high.
    let mut part = Part::prism(&[rectangle(40.0, 40.0)], 1.0, 7.0);
    let edge = part.edges(|p| p.z > 6.0 && p.y > 19.0);
    let faces = &part.topology.edges[edge[0] as usize].faces;
    let flipped = part.topology.faces[faces[0] as usize].centre.z < 6.0;
    let size = |first: f64, second: f64| BevelSize::Two { first, second, flipped };
    let whole = part.volume();
    let done = part.try_bevel(edge.clone(), size(38.0, 4.0)).unwrap();
    close(whole - done.volume(), 40.0 * 38.0 * 4.0 / 2.0);
    assert_eq!(fault(&mut part, edge, size(4.0, 38.0)), Fault::Refused);

    let mut disc = Part::prism(&[circle(0.0, 0.0, 5.0)], 0.0, 10.0);
    let edge = disc.edges(|p| p.z == 10.0);
    assert_eq!(fault(&mut disc, edge.clone(), BevelSize::Equal(5.5)), Fault::Refused);
    for size in [0.0, -1.0, f64::NAN] {
        assert_eq!(fault(&mut disc, edge.clone(), BevelSize::Equal(size)), Fault::Refused);
    }
    assert_eq!(fault(&mut disc, vec![99], BevelSize::Equal(1.0)), Fault::Argument);
    assert_eq!(fault(&mut disc, vec![edge[0], edge[0]], BevelSize::Equal(1.0)), Fault::Argument);
}

#[test]
fn an_angle_that_never_reaches_the_other_face() {
    let mut part = Part::prism(&[rectangle(20.0, 20.0)], 0.0, 10.0);
    let size = BevelSize::Angle { first: 1.0, angle: std::f64::consts::FRAC_PI_2, flipped: false };
    assert_eq!(fault(&mut part, vec![0], size), Fault::Refused);
}

#[test]
fn a_smooth_edge() {
    let mut part = Part::prism(&[rounded(20.0, 30.0, 3.0)], 0.0, 10.0);
    let upright = part.edges(|p| p.z == 5.0);
    assert_eq!(fault(&mut part, upright.clone(), BevelSize::Equal(1.0)), Fault::Refused);
    assert_eq!(no_round(&mut part, &[(upright.clone(), 1.0)]), Fault::Refused);
    // Beside an edge that can be rounded, there is nothing to do for the smooth ones
    let above = part.edges(|p| p.z == 10.0);
    let both = [upright, above.clone()].concat();
    assert_eq!((part.chosen(&above, 1.0), part.chosen(&both, 1.0)), (0, 1));
    let (alone, together) = (part.round(above, 1.0), part.round(both, 1.0));
    assert_eq!((together.topology.faces.len(), together.volume()), (alone.topology.faces.len(), alone.volume()));
}

#[test]
fn a_bevel_that_ends_at_a_round_wall() {
    let mut part = Part::prism(&[rectangle(40.0, 40.0), hole(half(8.0))], 0.0, 10.0);
    let edges = part.edges(|p| p.z == 10.0 && p.x.abs() < 10.0 && p.y.abs() < 10.0);
    assert_eq!(edges.len(), 2);
    assert_eq!(fault(&mut part, edges, BevelSize::Equal(1.0)), Fault::Missing);
}

#[test]
fn a_pin_in_the_way() {
    let mut shapes = body::Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(20.0, 20.0)], 0.0, 5.0);
    let pin = prism(&mut shapes, &[circle(8.0, 0.0, 1.0)], 5.0, 8.0);
    let body = body::join(&shapes, &[&plate, &pin]).unwrap();
    let mut part = Part::new(shapes, body);
    let edge = part.edges(|p| p.z == 5.0 && p.x == 10.0);
    assert_eq!(fault(&mut part, edge.clone(), BevelSize::Equal(2.0)), Fault::Missing);
    assert!(part.try_bevel(edge, BevelSize::Equal(0.9)).is_ok());
}

fn no_round(part: &mut Part, roundings: &[(Vec<u32>, f64)]) -> Fault {
    part.round_all(roundings).err().expect("no rounding fits").fault
}

#[test]
fn a_rounding_larger_than_its_face() {
    let mut part = Part::prism(&[rectangle(40.0, 40.0)], 1.0, 7.0);
    let edge = part.edges(|p| p.z > 6.0 && p.y > 19.0);
    assert!(part.try_round(edge.clone(), 5.9).is_ok());
    assert_eq!(no_round(&mut part, &[(edge, 6.1)]), Fault::Refused);

    let mut disc = Part::prism(&[circle(0.0, 0.0, 5.0)], 0.0, 10.0);
    let rim = disc.edges(|p| p.z == 10.0);
    for radius in [5.5, 0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(no_round(&mut disc, &[(rim.clone(), radius)]), Fault::Refused);
    }
    assert_eq!(no_round(&mut disc, &[(vec![99], 1.0)]), Fault::Argument);
    assert_eq!(no_round(&mut disc, &[(rim.clone(), 1.0), (rim.clone(), 2.0)]), Fault::Argument);
    assert_eq!(no_round(&mut disc, &[]), Fault::Argument);
    // A ball larger than the hole does not reach its floor.
    let mut cup = Part::prism(&[circle(0.0, 0.0, 9.0)], 0.0, 10.0);
    let hole = prism(&mut cup.shapes, &[circle(0.0, 0.0, 3.0)], 2.0, 10.0);
    let mut cup = Part::new(cup.shapes.clone(), body::cut(&cup.shapes, &cup.body, &[&hole]).unwrap());
    let floor = cup.edges(|p| p.z == 2.0);
    assert!(cup.try_round(floor.clone(), 3.0).is_ok());
    assert_eq!(no_round(&mut cup, &[(floor, 3.5)]), Fault::Refused);
}

/// The largest ball in half a circle has half of its radius.
#[test]
fn a_ball_larger_than_its_window() {
    let mut window = Part::prism(&[rectangle(40.0, 40.0), hole(half(8.0))], 0.0, 10.0);
    let edge = window.edges(|p| p.x == 8.0 && p.y == 0.0);
    assert!(window.try_round(edge.clone(), 3.9).is_ok());
    assert_eq!(no_round(&mut window, &[(edge, 4.1)]), Fault::Refused);
}

/// The same window with a spline as its arc. There the steps to the ball could also have missed a place that exists.
#[test]
fn a_ball_larger_than_its_window_of_a_spline() {
    let mut border = half(8.0);
    let spline = border[0].1.to_spline();
    let (start, end) = spline.domain();
    border[0].1 = Segment { curve: Curve::Spline(spline.into()), start, end };
    let mut window = Part::prism(&[rectangle(40.0, 40.0), hole(border)], 0.0, 10.0);
    let edge = window.edges(|p| p.x > 7.9 && p.x < 8.1 && p.y.abs() < 1e-6);
    assert_eq!(edge.len(), 1);
    assert!(window.try_round(edge.clone(), 3.9).is_ok());
    let error = window.try_round(edge, 4.1).err().expect("no room");
    assert!(error.fault == Fault::Limit && error.text.contains("on a spline surface"), "{error:?}");
}

#[test]
fn roundings_that_are_missing() {
    let mut part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, 10.0);
    let corner = part.edges(|p| (p.z == 10.0 && (p.x == 10.0 || p.y == 15.0)) || (p.x == 10.0 && p.y == 15.0));
    assert_eq!(corner.len(), 3);
    let all = Rounding { edges: corner.clone(), radius: Radius::Constant(1.0), smooth: false };
    let soft = fillet(&mut part.shapes, &part.body, &part.topology, &[all], false);
    assert_eq!(soft.err().expect("missing").fault, Fault::Missing);

    let mut plate = Part::prism(&[rounded(20.0, 30.0, 3.0)], 0.0, 10.0);
    let straight = plate.edges(|p| p.z == 10.0 && (p.x.abs() == 10.0 || p.y.abs() == 15.0));
    let turns = plate.edges(|p| p.z == 10.0 && p.x.abs() < 10.0 && p.y.abs() < 15.0);
    assert_eq!((straight.len(), turns.len()), (4, 4));
    assert_eq!(no_round(&mut plate, &[(straight, 1.0), (turns, 1.5)]), Fault::Missing);
    // Larger than the radius of a corner, and without the edges beside it.
    let turns = plate.edges(|p| p.z == 10.0 && p.x.abs() < 10.0 && p.y.abs() < 15.0);
    assert_eq!(no_round(&mut plate, &[(turns, 4.0)]), Fault::Missing);

    let mut other = |radius: Radius, smooth: bool| {
        let rounding = Rounding { edges: vec![corner[0]], radius, smooth };
        fillet(&mut part.shapes, &part.body, &part.topology, &[rounding], true).err().expect("missing").fault
    };
    assert_eq!(other(Radius::Constant(1.0), true), Fault::Missing);
    // A changing radius works alone, but not where it meets another rounding.
    let along = Rounding { edges: vec![corner[0]], radius: Radius::Along(vec![(0.0, 1.0), (1.0, 2.0)]), smooth: false };
    let beside = Rounding { edges: vec![corner[1]], radius: Radius::Constant(1.0), smooth: false };
    let error = fillet(&mut part.shapes, &part.body, &part.topology, &[along, beside], true).err().expect("missing");
    assert_eq!(error.fault, Fault::Missing);
}
