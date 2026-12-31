// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings as wide as a chord, against formulas.

use crate::parts::{Part, circle, close, polygon, rectangle, sum, v};
use feature::{Radius, Rounding, fillet, tangent_chain};
use geom::Surface;
use num::{Fault, Result};
use std::f64::consts::PI;

fn chord(part: &mut Part, edges: Vec<u32>, chord: f64) -> Result<Part> {
    let rounding = Rounding { edges, radius: Radius::Chord(chord), smooth: false };
    let body = fillet(&mut part.shapes, &part.body, &part.topology, &[rounding], true)?;
    let made = Part::new(part.shapes.clone(), body);
    crate::full::lies_on_its_surfaces(&made);
    Ok(made)
}

/// r² (cot(θ/2) − (π − θ)/2)
fn taken(r: f64, angle: f64) -> f64 {
    r * r * (1.0 / (angle / 2.0).tan() - (PI - angle) / 2.0)
}

#[test]
fn between_flat_faces() {
    let w = 3.0;
    for degrees in [30.0f64, 60.0, 90.0, 120.0, 160.0] {
        let angle = degrees.to_radians();
        let far = v(20.0 * angle.cos(), 20.0 * angle.sin(), 0.0);
        let mut part = Part::prism(&[polygon(&[(0.0, 0.0), (20.0, 0.0), (far.x, far.y)])], 0.0, 30.0);
        let edge = part.edges(|p| p.x.hypot(p.y) < 1e-6);
        let made = chord(&mut part, edge, w).expect("a rounding");
        let r = w / (2.0 * (angle / 2.0).cos());
        close(part.volume() - made.volume(), taken(r, angle) * 30.0);
    }
}

#[test]
fn edges_with_different_angles_in_one_step() {
    // A roof: 45, 45 and 90 degrees along the ridge and the eaves
    let mut part = Part::prism(&[polygon(&[(0.0, 0.0), (40.0, 0.0), (20.0, 20.0)])], 0.0, 30.0);
    let edges = part.edges(|p| (p.z - 15.0).abs() < 1.0);
    assert_eq!(edges.len(), 3);
    let made = chord(&mut part, edges, 2.0).expect("three roundings");
    let r = |angle: f64| 2.0 / (2.0 * (angle / 2.0).cos());
    let wanted = 2.0 * taken(r(PI / 4.0), PI / 4.0) + taken(r(PI / 2.0), PI / 2.0);
    close(part.volume() - made.volume(), wanted * 30.0);
}

#[test]
fn all_edges_of_a_block_and_a_rim() {
    let mut part = Part::prism(&[rectangle(30.0, 20.0)], 0.0, 12.0);
    let mut same = Part::prism(&[rectangle(30.0, 20.0)], 0.0, 12.0);
    let edges = part.edges(|_| true);
    let made = chord(&mut part, edges.clone(), 2.0 * 2f64.sqrt()).expect("a round block");
    close(made.volume(), same.round(edges, 2.0).volume());
    let mut pin = Part::prism(&[circle(0.0, 0.0, 10.0)], 0.0, 12.0);
    let rim = pin.edges(|p| p.z > 11.0);
    let made = chord(&mut pin, rim, 3.0).expect("a round rim");
    let r = 3.0 / 2f64.sqrt();
    // The part of a square beside a quarter disc, turned around the axis
    let own = sum(0.0, PI / 2.0, |a| {
        // Between the arc and the wall, at the height r cos a
        let x = 10.0 - r + r * a.sin();
        PI * (100.0 - x * x) * r * a.sin()
    });
    close(pin.volume() - made.volume(), own);
}

#[test]
fn along_an_oval_rim_the_radius_changes() {
    // A pin cut at a slant: the angle at its rim goes from 63 to 117 degrees
    let mut shapes = body::Shapes::default();
    let pin = crate::parts::prism(&mut shapes, &[circle(0.0, 0.0, 10.0)], 0.0, 40.0);
    let up = v(0.5, 0.0, 1.0).unit().expect("a way");
    let place = geom::Frame::around(v(0.0, 0.0, 22.0), up).expect("a frame");
    let block = crate::parts::placed(&mut shapes, place, &[rectangle(80.0, 80.0)], 0.0, 60.0);
    let body = body::cut(&shapes, &pin, &[&block]).expect("a cut pin");
    let mut part = Part::new(shapes, body);
    let edges = part.edges(|p| p.z > 10.0);
    let edges = tangent_chain(&part.shapes, &part.topology, &edges).expect("a chain");
    let made = chord(&mut part, edges, 2.5).expect("a rounding");
    // From a place on the border with the pin the ball that touches there and the slanted face is known, and with it the
    // other contact
    let of = |edge: &body::Edge, test: fn(&Surface) -> bool| {
        edge.faces.iter().any(|face| test(&made.shapes.surfaces[made.topology.faces[*face as usize].surface as usize]))
    };
    let round = |s: &Surface| matches!(s, Surface::Spline(_));
    let mut radii: Vec<f64> = Vec::new();
    for edge in made.topology.edges.iter().filter(|e| of(e, round) && of(e, |s| matches!(s, Surface::Cylinder { .. })))
    {
        for k in 0..40 {
            let curve = &edge.curve;
            let q = curve.curve.point(curve.start + (curve.end - curve.start) * (f64::from(k) + 0.37) / 40.0);
            let out = v(q.x, q.y, 0.0).unit().expect("beside the axis");
            let r = (v(0.0, 0.0, 22.0) - q).dot(up) / (1.0 - out.dot(up));
            let other = q - out * r + up * r;
            assert!(((other - q).length() - 2.5).abs() < 1e-5, "a chord of {}", (other - q).length());
            let mut near =
                made.topology.edges.iter().filter(|e| of(e, round) && of(e, |s| matches!(s, Surface::Plane { .. })));
            let off = |e: &body::Edge| (e.curve.curve.point(e.curve.nearest(other)) - other).length();
            assert!(near.any(|e| off(e) < 1e-5), "no border at {other:?}");
            radii.push(r);
        }
    }
    let (least, most) = radii.iter().fold((f64::MAX, 0.0f64), |(a, b), r| (a.min(*r), b.max(*r)));
    assert!(radii.len() >= 40 && most > 1.5 * least, "{least} to {most}");
}

#[test]
fn what_is_refused() {
    let mut part = Part::prism(&[rectangle(30.0, 20.0)], 0.0, 12.0);
    let edges = part.edges(|p| p.z > 11.0);
    for wrong in [0.0, -1.0, f64::NAN, f64::INFINITY, 60.0] {
        let why = chord(&mut part, edges.clone(), wrong).err().expect("a refusal");
        assert_eq!(why.fault, Fault::Refused, "{wrong}: {}", why.text);
    }
    assert_eq!(chord(&mut part, vec![99], 1.0).err().expect("a refusal").fault, Fault::Argument);
}
