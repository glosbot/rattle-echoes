// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A knife with ramps of splines that ends inside the body and is made longer.

use crate::make::*;
use body::{Body, Shapes};
use feature::{Extrude, Knife, split};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// The block, 140 x 60 x 52 mm, standing on the plane of a frame.
fn stock(shapes: &mut Shapes, stand: Frame) -> Body {
    raise(shapes, stand, &[rectangle(at(-70.0, -30.0), at(70.0, 30.0))], 0.0, 52.0).unwrap()
}

/// A surface body: an outline in the x-z plane of the block, pushed so far to both sides along its y.
fn knife(shapes: &mut Shapes, stand: Frame, wide: f64, pieces: Vec<Segment>) -> Body {
    let place = Frame { origin: stand.origin, x: stand.x, y: stand.z, z: -stand.y };
    let borders = [border(pieces)];
    let step = Extrude { place, borders: &borders, start: -wide, end: wide, taper: [0.0; 2], solid: false };
    feature::extrude(shapes, &step).unwrap()
}

fn piece(curve: Spline) -> Segment {
    let (start, end) = (curve.knots[0], *curve.knots.last().unwrap());
    Segment { curve: Curve::Spline(Arc::new(curve)), start, end }
}

/// Fitted through two places, level at both of them.
fn level_spline(a: Vec3, b: Vec3) -> Segment {
    piece(Spline::fitted(&[a, b], false, [Some(Vec3::X), Some(Vec3::X)]).unwrap())
}

/// The curve of degree 2 with these three corners.
fn parabola(corners: [Vec3; 3]) -> Segment {
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    piece(Spline { degree: 2, knots, points: corners.to_vec(), weights: Vec::new() })
}

fn two_ramps() -> Vec<Segment> {
    let c = [at(-78.0, 36.0), at(-62.0, 36.0), at(-48.0, 26.0), at(48.0, 26.0), at(62.0, 36.0), at(78.0, 36.0)];
    vec![line(c[0], c[1]), level_spline(c[1], c[2]), line(c[2], c[3]), level_spline(c[3], c[4]), line(c[4], c[5])]
}

/// Volume and area of both halves, the smaller one first.
fn halves(shapes: &mut Shapes, stand: Frame, tool: &Body, extend: bool) -> Result<Vec<[f64; 2]>> {
    let whole = stock(shapes, stand);
    let parts = split(shapes, &whole, Knife::Body { body: tool, extend })?;
    let mut sizes: Vec<[f64; 2]> = parts.iter().map(|body| size(shapes, body)).collect();
    sizes.sort_by(|a, b| a[0].total_cmp(&b[0]));
    Ok(sizes)
}

/// Both halves of a short knife that is made longer, against those of a wide one that reaches through.
fn as_a_wide_one(stand: Frame, short: Vec<Segment>, wide: Vec<Segment>) -> Vec<[f64; 2]> {
    let mut shapes = Shapes::default();
    let tool = knife(&mut shapes, stand, 20.0, short);
    let (made, _) = timed("made longer", || halves(&mut shapes, stand, &tool, true).unwrap());
    let tool = knife(&mut shapes, stand, 40.0, wide);
    let through = halves(&mut shapes, stand, &tool, false).unwrap();
    println!("made {made:?}\nwide {through:?}");
    assert_eq!((made.len(), through.len()), (2, 2));
    for (made, through) in made.iter().zip(&through) {
        near("volume as with a wide knife", made[0], through[0], 1e-2);
        near("area as with a wide knife", made[1], through[1], 1e-2);
    }
    made
}

/// Each ramp is as much above the middle of its height as below it.
fn low_part_of_two_ramps() -> f64 {
    60.0 * (26.0 * 96.0 + 2.0 * 31.0 * 14.0 + 2.0 * 36.0 * 8.0)
}

#[test]
fn a_surface_of_splines_made_longer() {
    let made = as_a_wide_one(Frame::WORLD, two_ramps(), two_ramps());
    // The part under the knife is the larger one.
    near("the lower half", made[1][0], low_part_of_two_ramps(), 1e-2);
    near("both halves", made[0][0] + made[1][0], 140.0 * 60.0 * 52.0, 1e-2);
}

#[test]
fn ramps_turned_in_space() {
    let stand = Frame::around(v(31.0, -17.0, 8.0), v(0.31, -0.57, 0.76)).unwrap();
    let made = as_a_wide_one(stand, two_ramps(), two_ramps());
    // The part under the knife is the larger one.
    near("the lower half", made[1][0], low_part_of_two_ramps(), 1e-2);
    near("both halves", made[0][0] + made[1][0], 140.0 * 60.0 * 52.0, 1e-2);
}

/// The knife ends inside along its curve, the parabola z = 26 + (x + 10)² / 160, which goes on to the top.
#[test]
fn a_ramp_that_ends_inside_goes_on() {
    let flat = || line(at(-78.0, 26.0), at(-10.0, 26.0));
    let short = vec![flat(), parabola([at(-10.0, 26.0), at(10.0, 26.0), at(30.0, 36.0)])];
    let long = parabola([at(-10.0, 26.0), at(30.0, 26.0), at(70.0, 66.0)]);
    let made = as_a_wide_one(Frame::WORLD, short, vec![flat(), long, line(at(70.0, 66.0), at(78.0, 66.0))]);
    let top = 40.0 * 2.6f64.sqrt() - 10.0;
    let under = 26.0 * (top + 70.0) + (top + 10.0).powi(3) / 480.0 + 52.0 * (70.0 - top);
    near("under the knife", made[1][0], 60.0 * under, 1e-2);
}

/// The splines turn back when they are made longer, but their free ends are outside of the block.
#[test]
fn a_ramp_that_ends_outside_need_not_go_on() {
    let pieces = || vec![line(at(-78.0, 26.0), at(48.0, 26.0)), level_spline(at(48.0, 26.0), at(76.0, 40.0))];
    as_a_wide_one(Frame::WORLD, pieces(), pieces());
}

/// x turns back at 1.5 times the length of the curve, long before the curve reaches the top.
#[test]
fn a_ramp_that_has_to_go_on_and_turns_back_is_refused() {
    let mut shapes = Shapes::default();
    let pieces =
        vec![line(at(-78.0, 26.0), at(-10.0, 26.0)), parabola([at(-10.0, 26.0), at(20.0, 26.0), at(30.0, 29.0)])];
    let tool = knife(&mut shapes, Frame::WORLD, 20.0, pieces);
    let Err(error) = halves(&mut shapes, Frame::WORLD, &tool, true) else { panic!("not refused") };
    let turns = Error::refused("split: the knife turns back when its spline surface is made longer");
    assert_eq!(error, turns);
}
