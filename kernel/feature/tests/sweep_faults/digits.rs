// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The last digits of areas along bent splines. They once depended on the compiler from the eighth digit on: a step
//! towards the foot of a place was taken or not, and the direction there jumped with it. Here every wall is added up a
//! second way, over the parameters of its surface.

use super::inputs::{Made, across, circle, made, plain, square, through, v};
use feature::sweep;
use geom::{Frame, Helix, Segment, SplineSurface, Surface};
use num::Vec3;
use sketch::Border;
use std::f64::consts::PI;

/// Gauss' rule with five places in each span between knots.
const PLACES: [(f64, f64); 5] = [
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (0.906_179_845_938_664, 0.236_926_885_056_189_08),
    (-0.906_179_845_938_664, 0.236_926_885_056_189_08),
];

fn spans(knots: &[f64], domain: (f64, f64)) -> Vec<(f64, f64)> {
    let mut own: Vec<f64> = knots.iter().copied().filter(|t| *t >= domain.0 && *t <= domain.1).collect();
    own.dedup();
    let halves = own.windows(2).filter(|pair| pair[1] - pair[0] > 1e-12);
    halves.flat_map(|pair| [(pair[0], pair[0].midpoint(pair[1])), (pair[0].midpoint(pair[1]), pair[1])]).collect()
}

fn wall(surface: &SplineSurface) -> f64 {
    let (along_u, along_v) = (spans(&surface.knots_u, surface.domain_u()), spans(&surface.knots_v, surface.domain_v()));
    let shape = Surface::Spline(std::sync::Arc::new(surface.clone()));
    let mut sum = 0.0;
    for &(from, to) in &along_u {
        for &(low, high) in &along_v {
            let mut part = 0.0;
            for (x, first) in PLACES {
                for (y, second) in PLACES {
                    let at = |a: f64, b: f64, x: f64| a.midpoint(b) + (b - a) / 2.0 * x;
                    let d = shape.derivatives(at(from, to, x), at(low, high, y));
                    part += first * second * d.u.cross(d.v).length();
                }
            }
            sum += part * (to - from) * (high - low) / 4.0;
        }
    }
    sum
}

/// What is left is the rule in six places of a facet, about 1e-8 of the area. Before, these wires were up to 7e-8 off.
///
/// All walls of a body whose faces are whole spline surfaces between two flat ends.
fn compare(name: &str, made: &Made, ends: f64) {
    let mut own: Vec<u32> = made.body.mesh.surfaces.clone();
    own.sort_unstable();
    own.dedup();
    let walls = own.iter().map(|&surface| match &made.shapes.surfaces[surface as usize] {
        Surface::Spline(surface) => wall(surface),
        _ => 0.0,
    });
    let expected = walls.sum::<f64>() + 2.0 * ends;
    let off = (made.measure.area - expected).abs() / expected;
    println!("AREA {name}: {:.9}, by the walls {expected:.9}, {off:.0e} apart", made.measure.area);
    assert!(off < 2e-8, "{name}: {} is not {expected}", made.measure.area);
}

/// The square wire of two designs, as they make it.
fn bare(name: &str, helix: &Helix, side: f64) {
    let path = [helix.segment(1e-4).expect("a path")];
    let [start, way, ..] = helix.derivatives(0.0);
    let place = Frame::new(start, way, Vec3::Z.cross(way)).expect("a plane");
    let border = [square(side)];
    compare(name, &made(name, |shapes| sweep(shapes, &plain(place, &border, &path))), side * side);
}

#[test]
fn square_wires_along_a_helix() {
    let lean = ((3.0f64 - 6.5) / 18.0).atan();
    let cone = Helix::cone(Frame::WORLD, 6.5, lean, [4.0, 2.0], 6.0).expect("a helix");
    bare("cone", &cone, 0.45);
    bare("cylinder", &Helix::cylinder(Frame::WORLD, 18.0, 24.0, 1.7).expect("a helix"), 0.6);
}

fn along(name: &str, border: &Border, path: &Segment, end: f64) {
    let (borders, path) = ([border.clone()], [path.clone()]);
    let place = across(&path[0]);
    compare(name, &made(name, |shapes| sweep(shapes, &plain(place, &borders, &path))), end);
}

#[test]
fn rails_and_kerbs_along_bent_splines() {
    let ramp = [v(0.0, 0.0, 0.0), v(60.0, 5.0, 2.0), v(110.0, 45.0, 9.0), v(105.0, 105.0, 17.0), v(40.0, 130.0, 24.0)];
    along("kerb", &square(4.0), &through(&ramp, false), 16.0);
    let coaster =
        [v(0.0, 0.0, 30.0), v(35.0, 8.0, 12.0), v(70.0, -6.0, 26.0), v(100.0, 20.0, 9.0), v(80.0, 50.0, 15.0)];
    along("rail", &circle(1.1), &through(&coaster, false), PI * 1.21);
}

/// A straight wire has triangles 300 mm long and a tenth of a millimetre wide. A step towards the foot of a place that is
/// short beside such a triangle can lead a good way around the wire.
#[test]
fn a_long_straight_wire_as_a_spline() {
    let ends = vec![v(-150.0, 0.0, 0.0), v(150.0, 0.0, 0.0)];
    let straight = geom::Spline { degree: 1, knots: vec![0.0, 0.0, 1.0, 1.0], points: ends, weights: vec![] };
    let path = [super::inputs::whole(straight)];
    let wire = super::inputs::piped("wire", &path, 0.8, None);
    let (volume, area) = (PI * 0.16 * 300.0, PI * 0.8 * 300.0 + PI * 0.32);
    assert!((wire.measure.volume - volume).abs() < 1e-7 * volume, "{} is not {volume}", wire.measure.volume);
    assert!((wire.measure.area - area).abs() < 1e-7 * area, "{} is not {area}", wire.measure.area);
}
