// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings beside a wall that bends more sharply than the ball. Each height leaves an outline at an even distance
//! from the wall, and where that would cross itself it has a corner.

use crate::parts::*;
use feature::{Loft, Section, loft};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Fault, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, TAU};

const HIGH: f64 = 3.0;

/// The integral from a to b, with few steps for a smooth function.
fn few(a: f64, b: f64, height: impl Fn(f64) -> f64) -> f64 {
    const STEPS: i32 = 100;
    let step = (b - a) / f64::from(STEPS);
    let part = |i: i32| {
        let from = a + step * f64::from(i);
        (height(from) + 4.0 * height(from + step / 2.0) + height(from + step)) * step / 6.0
    };
    (0..STEPS).map(part).sum()
}

/// An outline that looks the same in all four quarters. The angle runs once around it.
trait Outline {
    fn point(&self, angle: f64) -> Vec3;

    /// An angle at which it bends so little that no outline beside it has left the quarter there.
    fn even(&self) -> f64;

    /// The point so far outside of the outline.
    fn beside(&self, angle: f64, away: f64) -> Vec3 {
        let along = self.point(angle + 1e-5) - self.point(angle - 1e-5);
        self.point(angle) + v(along.y, -along.x, 0.0) * (away / along.length())
    }

    /// The area of a quarter with this distance from the outline, up to where it crosses the axes.
    fn quarter(&self, away: f64) -> f64 {
        const STEPS: i32 = 400;
        let end = |last: f64, outside: &dyn Fn(Vec3) -> bool| {
            let at = |step: i32| self.even() + (last - self.even()) * f64::from(step) / f64::from(STEPS);
            let there = |angle: f64| outside(self.beside(angle, away));
            let Some(step) = (1..STEPS).find(|step| there(at(*step))) else { return last };
            let (mut inside, mut behind) = (at(step - 1), at(step));
            for _ in 0..60 {
                let middle = (inside + behind) / 2.0;
                if there(middle) { behind = middle } else { inside = middle }
            }
            inside
        };
        few(end(0.0, &|p| p.y < 0.0), end(FRAC_PI_2, &|p| p.x < 0.0), |angle| {
            let along = (self.beside(angle + 1e-4, away) - self.beside(angle - 1e-4, away)) / 2e-4;
            self.beside(angle, away).cross(along).z / 2.0
        })
    }

    /// What a ball leaves between a floor and a wall with this outline (side 1), or takes away at its end (side -1).
    fn by_hand(&self, radius: f64, side: f64) -> f64 {
        let own = self.quarter(0.0);
        few(0.0, FRAC_PI_2, |turn| {
            let away = radius * (1.0 - turn.sin());
            4.0 * (self.quarter(side * away) - own) * radius * turn.sin()
        })
    }

    fn border(&self) -> Border {
        const COUNT: usize = 96;
        let points: Vec<Vec3> = (0..COUNT).map(|i| self.point(i as f64 / COUNT as f64 * TAU)).collect();
        let spline = Spline::fitted(&points, true, [None, None]).expect("a curve through different points");
        let (start, end) = spline.domain();
        outline(vec![Segment { curve: Curve::Spline(spline.into()), start, end }])
    }
}

/// An outline with a narrow waist: a circle whose radius grows and shrinks twice.
struct Waist;

impl Outline for Waist {
    fn point(&self, angle: f64) -> Vec3 {
        v(angle.cos(), angle.sin(), 0.0) * (2.0 + 0.9 * (2.0 * angle).cos())
    }

    fn even(&self) -> f64 {
        0.7
    }
}

/// An ellipse with two sharp tips.
struct Lens;

impl Outline for Lens {
    fn point(&self, angle: f64) -> Vec3 {
        v(3.0 * angle.cos(), 1.5 * angle.sin(), 0.0)
    }

    fn even(&self) -> f64 {
        1.2
    }
}

/// A square with round corners that bend with a radius of about 0.5 mm. Its sides are 3.6 mm apart in the middle.
struct Tile;

impl Outline for Tile {
    fn point(&self, angle: f64) -> Vec3 {
        let corner = v(-(3.0 * angle).cos(), (3.0 * angle).sin(), 0.0);
        v(angle.cos(), angle.sin(), 0.0) * 2.0 + corner * 0.2
    }

    fn even(&self) -> f64 {
        0.2
    }
}

/// A column whose outline stays the same and moves sideways with the height. Its walls have a joint at each height.
fn leaning(heights: &[f64], aside: impl Fn(f64) -> f64) -> Part {
    let mut shapes = Default::default();
    let border = [Lens.border()];
    let place = |z: f64| Frame { origin: v(0.0, aside(z), z), ..Frame::WORLD };
    let sections: Vec<Section> = heights.iter().map(|z| Section { place: place(*z), borders: &border }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    let body = loft(&mut shapes, &step).expect("a column");
    Part::new(shapes, body)
}

fn splines(part: &Part) -> usize {
    let faces = part.topology.faces.iter();
    faces.filter(|face| matches!(part.shapes.surfaces[face.surface as usize], Surface::Spline(_))).count()
}

#[track_caller]
fn adds(before: &Part, after: &Part, wanted: f64) {
    let got = after.volume() - before.volume();
    assert!((got - wanted).abs() <= 1e-4 * wanted.abs(), "adds {got}, by hand {wanted}");
}

/// The waist bends with a radius of 0.48 mm.
#[test]
fn a_ball_that_is_wider_than_a_hollow() {
    for (radius, faces) in [(0.4, 1), (0.6, 2), (1.0, 2)] {
        let mut shapes = Default::default();
        let floor = prism(&mut shapes, &[rectangle(20.0, 20.0)], -2.0, 0.0);
        let pin = prism(&mut shapes, &[Waist.border()], -1.0, HIGH);
        let body = body::join(&shapes, &[&floor, &pin]).expect("a body");
        let mut part = Part::new(shapes, body);
        let edges = part.edges(|p| p.z.abs() < 1e-6 && p.x.abs() < 5.0 && p.y.abs() < 5.0);
        assert_eq!(edges.len(), 1);
        assert_eq!(part.chosen(&edges, radius), faces - 1);
        let round = part.round(edges, radius);
        adds(&part, &round, Waist.by_hand(radius, 1.0));
        assert_eq!((splines(&round), round.topology.faces.len()), (1 + faces, 8 + faces));
    }
}

/// The tips bend with a radius of 0.75 mm.
#[test]
fn a_ball_that_is_wider_than_a_tip() {
    for (radius, faces) in [(0.6, 1), (0.76, 2), (0.9, 2), (1.3, 2)] {
        let mut part = Part::prism(&[Lens.border()], 0.0, HIGH);
        let edges = part.edges(|p| (p.z - HIGH).abs() < 1e-6);
        assert_eq!(edges.len(), 1);
        assert_eq!(part.chosen(&edges, radius), faces - 1);
        let round = part.round(edges, radius);
        adds(&part, &round, Lens.by_hand(radius, -1.0));
        assert_eq!((splines(&round), round.topology.faces.len()), (1 + faces, 3 + faces));
    }
}

/// The tips of the column lie one behind the other along a slanted wall. A ball that touches both sides of such a tip
/// leaves a crease. When the column leans far enough, the crease comes out on the wall, and one part cuts the wall.
///
/// What goes away was added up slice by slice: at each height the outline of the ball's way, without its loops.
#[test]
fn a_tip_that_runs_at_a_slant() {
    for (lean, wanted) in [(0.6, -3.69246), (1.2, -7.06465)] {
        let mut part = leaning(&[0.0, HIGH], |z| lean * z);
        let edges = part.edges(|p| (p.z - HIGH).abs() < 1e-6);
        assert_eq!(edges.len(), 1);
        let round = part.round(edges, 0.9);
        adds(&part, &round, wanted);
        assert_eq!((splines(&round), round.topology.faces.len()), (3, 5));
    }
}

/// The same column 400 mm above the ground. Where the border on the wall runs out, the arcs of the rounding leave the wall
/// so slowly that the last digits of a place decide over their angle, and up here those are coarser.
#[test]
fn a_tip_far_away_from_the_origin() {
    let up = 400.0;
    let mut part = leaning(&[up, up + HIGH], |z| 1.2 * (z - up));
    let edges = part.edges(|p| (p.z - up - HIGH).abs() < 1e-6);
    let round = part.round(edges, 0.908);
    adds(&part, &round, -7.18425);
    assert_eq!((splines(&round), round.topology.faces.len()), (3, 5));
}

/// The wall bends a little more or less suddenly at each of the heights through which it goes, and with it the borders
/// of the rounding. What goes away was added up in the same way.
#[test]
fn a_tip_that_runs_along_a_wall_of_several_pieces() {
    let mut part = leaning(&[0.0, 0.75, 1.5, 2.25, HIGH], |z| 1.2 * z + 0.1 * (z * TAU / HIGH).sin());
    let edges = part.edges(|p| (p.z - HIGH).abs() < 1e-6);
    assert_eq!(edges.len(), 1);
    let round = part.round(edges, 0.9);
    adds(&part, &round, -6.44186);
    assert_eq!((splines(&round), round.topology.faces.len()), (3, 5));
}

/// Two joints that lie 0.3 mm apart, with walls that bend a little less from the upper one on. The volume is added up
/// slice by slice. The triangles of the rounding once came to no end here: three of their corners lay in one line of the
/// map, and dividing them brought back the same places.
#[test]
fn a_tip_with_two_joints_close_together() {
    let bend = 2.049;
    let mut part = leaning(&[0.0, 1.749, bend, HIGH], |z| 1.2 * z.min(bend) + 0.8 * (z - bend).max(0.0));
    let edges = part.edges(|p| (p.z - HIGH).abs() < 1e-6);
    let round = part.round(edges, 0.9);
    adds(&part, &round, -6.4509);
    assert_eq!((splines(&round), round.topology.faces.len()), (3, 5));
}

/// With a wider ball the creases of two corners come closer together.
#[test]
fn a_ball_that_leaves_little_between_two_corners() {
    let mut part = Part::prism(&[Tile.border()], 0.0, HIGH);
    let edges = part.edges(|p| (p.z - HIGH).abs() < 1e-6);
    let round = part.round(edges.clone(), 0.9);
    assert_eq!((splines(&round), round.topology.faces.len()), (5, 7));
    let error = part.try_round(edges, 1.5).err().expect("no room between the creases");
    assert_eq!(error.fault, Fault::Refused, "{error:?}");
}
