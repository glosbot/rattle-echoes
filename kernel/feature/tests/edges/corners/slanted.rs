// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Arcs that end in a flat face which leans or stands beside their axis. Whoever rounds first and cuts then gets the same
//! body as the other way round: that is the second way for each of these.

use crate::parts::*;
use body::{Body, Shapes};
use feature::BevelSize;
use geom::Frame;
use num::{Fault, Vec3};
use std::f64::consts::PI;

/// Takes away what lies in front of a plane through `at`, in the direction `out`.
fn cut(part: &Part, at: Vec3, out: Vec3) -> Part {
    let mut shapes = part.shapes.clone();
    let place = Frame::around(at, out.unit().unwrap()).unwrap();
    let block = placed(&mut shapes, place, &[rectangle(200.0, 200.0)], 0.0, 100.0);
    let body = body::cut(&shapes, &part.body, &[&block]).unwrap();
    Part::new(shapes, body)
}

fn same(got: &Part, wanted: &Part) {
    assert_eq!(got.topology.faces.len(), wanted.topology.faces.len());
    let [got, wanted] = [got, wanted].map(|part| body::measure(&part.shapes, &part.body).unwrap());
    close(got.volume, wanted.volume);
    close(got.area, wanted.area);
    assert!((got.centre - wanted.centre).length() < 1e-5);
}

/// Rounds the arc of a rim before and after the cut, or bevels it.
fn both_ways(whole: &mut Part, rim: impl Fn(Vec3) -> bool, plane: (Vec3, Vec3), radius: f64, fits: bool) {
    let edges = whole.edges(&rim);
    assert_eq!(edges.len(), 1);
    let mut left = cut(whole, plane.0, plane.1);
    let arcs: Vec<u32> = left.edges(|p| rim(p) && (p - plane.0).dot(plane.1) < 0.0);
    assert_eq!(arcs.len(), 1, "{plane:?}");
    if !fits {
        assert_eq!(left.try_round(arcs.clone(), radius).err().unwrap().fault, Fault::Refused);
        assert_eq!(left.try_bevel(arcs, BevelSize::Equal(radius)).err().unwrap().fault, Fault::Refused);
        return;
    }
    same(&left.round(arcs.clone(), radius), &cut(&whole.round(edges.clone(), radius), plane.0, plane.1));
    same(&left.bevel(arcs, radius), &cut(&whole.bevel(edges, radius), plane.0, plane.1));
}

fn on_circle(p: Vec3, radius: f64, height: f64) -> bool {
    (p.z - height).abs() < 1e-3 && (p.x.hypot(p.y) - radius).abs() < 1e-3
}

/// The upper rim of a bar of radius 10 and height 20, cut by planes of all slopes that leave a long or a short arc.
#[test]
fn the_rim_of_a_bar_that_is_cut_aslant() {
    let mut bar = Part::prism(&[circle(0.0, 0.0, 10.0)], 0.0, 20.0);
    for slope in [0.3f64, 1.1, 1.9, 2.5] {
        for off in [-6.0, 9.0] {
            for radius in [0.5, 3.0] {
                let out = Vec3::new(slope.sin(), 0.0, slope.cos());
                // This plane leaves nothing of the side at the height where the rounding would end.
                let fits = !(slope == 2.5 && off < 0.0 && radius == 3.0);
                both_ways(&mut bar, |p| on_circle(p, 10.0, 20.0), (v(off, 0.0, 20.0), out), radius, fits);
            }
        }
    }
}

/// The foot of a round post on a plate, an inner arc, and the rim of a hole.
#[test]
fn inner_arcs_and_holes_that_are_cut_aslant() {
    let mut shapes = Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(60.0, 60.0)], -8.0, 0.0);
    let post = prism(&mut shapes, &[circle(0.0, 0.0, 10.0)], -1.0, 12.0);
    let body: Body = body::join(&shapes, &[&plate, &post]).unwrap();
    let mut foot = Part::new(shapes, body);
    let mut hole = Part::prism(&[rectangle(60.0, 60.0), hole(circle(0.0, 0.0, 10.0))], -8.0, 0.0);
    for slope in [0.7, 1.2, PI / 2.0, 2.0] {
        for off in [-6.0, 3.0] {
            let out = Vec3::new(slope.sin(), 0.0, slope.cos());
            both_ways(&mut foot, |p| on_circle(p, 10.0, 0.0), (v(off, 0.0, 0.0), out), 2.0, true);
            both_ways(&mut hole, |p| on_circle(p, 10.0, 0.0), (v(off, 0.0, 0.0), out), 2.0, true);
        }
    }
}
