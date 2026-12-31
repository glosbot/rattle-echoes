// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Hidden lines where no judge has the right answer, at the limits, and with wrong input. The numbers come from formulas.

use body::{Body, Shapes, cut, join};
use drawing::{Kind, Line, Shown, View, hidden_lines, ink};
use feature::{Axis, End, Radius, Rounding, cone, cuboid, fillet, moved, sphere, torus};
use geom::Frame;
use num::{Fault, Matrix, Result, Vec3};
use std::f64::consts::PI;

const THIRD: f64 = 0.816_496_580_927_726;

fn block(shapes: &mut Shapes, low: [f64; 3], size: [f64; 3]) -> Result<Body> {
    let [low, size] = [low, size].map(|v| Vec3::new(v[0], v[1], v[2]));
    cuboid(shapes, &Frame { origin: low + size / 2.0, ..Frame::WORLD }, size)
}

fn length(lines: &[Line], is_it: impl Fn(&Line) -> bool) -> f64 {
    let own = lines.iter().filter(|line| !line.under && is_it(line));
    own.flat_map(|line| &line.flat).map(geom::Segment::length).sum()
}

fn both(lines: &[Line]) -> [f64; 2] {
    [length(lines, |line| line.visible), length(lines, |line| !line.visible)]
}

#[track_caller]
fn near(own: [f64; 2], right: [f64; 2], most: f64) {
    assert!((own[0] - right[0]).abs() < most && (own[1] - right[1]).abs() < most, "{own:?} instead of {right:?}");
}

/// The length of an ellipse, by the row of Gauss and Kummer.
fn oval(a: f64, b: f64) -> f64 {
    let h = ((a - b) / (a + b)).powi(2);
    let (mut sum, mut factor) = (1.0, 1.0);
    for n in 1..40 {
        factor *= (1.5 - f64::from(n)) / f64::from(n);
        sum += factor * factor * h.powi(n);
    }
    PI * (a + b) * sum
}

/// Two blocks on each other: their common edges are there twice and are drawn once. Of an edge
/// behind, 10 mm lie right under one in front.
#[test]
fn touching_blocks() -> Result<()> {
    let mut shapes = Shapes::default();
    let low = block(&mut shapes, [0.0; 3], [40.0, 30.0, 20.0])?;
    let high = block(&mut shapes, [0.0, 0.0, 20.0], [40.0, 30.0, 10.0])?;
    let lines = hidden_lines(&shapes, &[&low, &high], &View::isometric())?;
    near(both(&lines), [370.0 * THIRD, 160.0 * THIRD], 1e-9);
    Ok(())
}

/// A pin of 0.1 mm on a plate of a metre: a half of its foot lies behind it.
#[test]
fn tiny_on_huge() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [1000.0, 1000.0, 10.0])?;
    let end = |z| End { centre: Vec3::new(500.0, 500.0, z), radius: 0.05 };
    let pin = cone(&mut shapes, end(10.0), end(11.0))?;
    let both_joined = join(&shapes, &[&plate, &pin])?;
    let lines = hidden_lines(&shapes, &[&both_joined], &View::isometric())?;
    let rim = oval(0.05, 0.05 / 3f64.sqrt());
    near(both(&lines), [6032.0 * THIRD + 1.5 * rim, 2010.0 * THIRD + 0.5 * rim], 1e-6);
    Ok(())
}

/// A bar right through a ball, as two bodies. The numbers are those of `drawings_second.py`: the roots along each line of
/// sight, without triangles.
#[test]
fn bar_through_ball() -> Result<()> {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 12.0)?;
    let bar = block(&mut shapes, [-30.0, -3.0, -3.0], [60.0, 6.0, 6.0])?;
    let lines = hidden_lines(&shapes, &[&ball, &bar], &View::isometric())?;
    near(both(&lines), [183.592_765_5, 82.865_658_1], 1e-5);
    Ok(())
}

/// Seen from above, the lower edges of a block lie right under the upper ones: one line, not two.
#[test]
fn under_each_other() -> Result<()> {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, [0.0; 3], [40.0, 30.0, 20.0])?;
    let lines = hidden_lines(&shapes, &[&one], &View::top())?;
    assert_eq!(lines.iter().filter(|line| line.visible).count(), 4);
    assert_eq!(lines.iter().filter(|line| line.under).count(), 4);
    assert_eq!(ink(&lines, Shown { hidden: true, smooth: true }).strokes.len(), 4);
    Ok(())
}

/// A rounded block: where the rounding passes into a side along which one looks, there is an outline and no smooth edge.
#[test]
fn rounded_block() -> Result<()> {
    let mut shapes = Shapes::default();
    let raw = block(&mut shapes, [0.0; 3], [40.0, 30.0, 20.0])?;
    let topology = body::topology(&shapes, &raw)?;
    let upright = |p: Vec3, q: Vec3| (p - q).cross(Vec3::Z).length() < 1e-9;
    let chosen = |edge: &body::Edge| upright(edge.curve.start_point(), edge.curve.end_point());
    let edges = (0..).zip(&topology.edges).filter(|(_, edge)| chosen(edge)).map(|(i, _)| i).collect();
    let rounding = Rounding { edges, radius: Radius::Constant(5.0), smooth: false };
    let round = fillet(&mut shapes, &raw, &topology, &[rounding], false)?;
    let lines = hidden_lines(&shapes, &[&round], &View::front())?;
    // The frame of 40 x 20, and the two edges between the front and its roundings
    let sharp = length(&lines, |line| line.visible && line.kind != Kind::Smooth);
    let smooth = length(&lines, |line| line.visible && line.kind == Kind::Smooth);
    near([sharp, smooth], [120.0, 40.0], 1e-9);
    Ok(())
}

/// Turning the bodies and the view together changes nothing.
#[test]
fn turned_together() -> Result<()> {
    let mut shapes = Shapes::default();
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 20.0, 6.0)?;
    let ball = sphere(&mut shapes, Vec3::new(3.0, 1.0, 2.0), 9.0)?;
    let view = View::along(Vec3::new(-2.0, 0.3, -1.0), Vec3::Z)?;
    let first = both(&hidden_lines(&shapes, &[&ring, &ball], &view)?);
    let frame = Frame::new(Vec3::new(500.0, -200.0, 90.0), Vec3::new(1.0, 2.0, 3.0), Vec3::X).expect("a frame");
    let put = Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
    let [ring, ball] = [moved(&mut shapes, &ring, &put)?, moved(&mut shapes, &ball, &put)?];
    let place = view.place;
    let place = Frame { origin: frame.origin, x: put.vector(place.x), y: put.vector(place.y), z: put.vector(place.z) };
    near(both(&hidden_lines(&shapes, &[&ring, &ball], &View::onto(place))?), first, 2e-5);
    Ok(())
}

/// The pieces of a curve lie on each other without a gap, and all of a circle is there.
#[test]
fn pieces_are_whole() -> Result<()> {
    let mut shapes = Shapes::default();
    let end = |z| End { centre: Vec3::Z * z, radius: 8.0 };
    let bar = cone(&mut shapes, end(0.0), end(20.0))?;
    let lines = hidden_lines(&shapes, &[&bar], &View::isometric())?;
    let round: f64 = lines.iter().filter(|line| line.kind == Kind::Sharp).map(|line| line.curve.length()).sum();
    assert!((round - 32.0 * PI).abs() < 1e-9);
    let low: Vec<&Line> = lines.iter().filter(|line| line.curve.start_point().z.abs() < 1e-9).collect();
    let halves: Vec<_> = low.iter().filter(|line| line.kind == Kind::Sharp).map(|line| line.curve.length()).collect();
    assert!(halves.len() == 2 && halves.iter().all(|half| (half - 8.0 * PI).abs() < 1e-6), "{halves:?}");
    Ok(())
}

#[test]
fn wrong_input() -> Result<()> {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, [0.0; 3], [40.0, 30.0, 20.0])?;
    let fault = |view: View| hidden_lines(&shapes, &[&one], &view).expect_err("wrong input").fault;
    assert_eq!(fault(View { eye: Some(10.0), ..View::top() }), Fault::Refused);
    assert_eq!(fault(View { eye: Some(-10.0), ..View::top() }), Fault::Argument);
    assert_eq!(fault(View::onto(Frame { x: Vec3::Y, ..Frame::WORLD })), Fault::Argument);
    assert!(View::along(Vec3::Z, Vec3::Z).is_err() && View::along(Vec3::ZERO, Vec3::Z).is_err());
    assert_eq!(hidden_lines(&shapes, &[], &View::top())?, Vec::new());
    let gone = cut(&shapes, &one, &[&one])?;
    assert_eq!(hidden_lines(&shapes, &[&gone], &View::top())?, Vec::new());
    Ok(())
}

/// A flange along its axis z, from the front: the rims of two bolt holes and of the bores lie on each other, seen from
/// their sides.
#[test]
fn flange_from_the_side() -> Result<()> {
    let mut shapes = Shapes::default();
    let bar = |shapes: &mut Shapes, x: f64, y: f64, radius, z: [f64; 2]| {
        let [low, high] = z.map(|z| End { centre: Vec3::new(x, y, z), radius });
        cone(shapes, low, high)
    };
    let disc = bar(&mut shapes, 0.0, 0.0, 40.0, [0.0, 10.0])?;
    let hub = bar(&mut shapes, 0.0, 0.0, 22.0, [10.0, 30.0])?;
    let mut tools =
        vec![bar(&mut shapes, 0.0, 0.0, 12.0, [-5.0, 35.0])?, bar(&mut shapes, 0.0, 0.0, 16.0, [22.0, 35.0])?];
    for (x, y) in [(31.0, 0.0), (0.0, 31.0), (-31.0, 0.0), (0.0, -31.0)] {
        tools.push(bar(&mut shapes, x, y, 4.0, [-5.0, 15.0])?);
    }
    let whole = join(&shapes, &[&disc, &hub])?;
    let flange = cut(&shapes, &whole, &tools.iter().collect::<Vec<_>>())?;
    let lines = hidden_lines(&shapes, &[&flange], &View::front())?;
    // The disc 80 x 10 and the hub 44 x 20; hidden: three pairs of bolt hole sides, the two bores and the step between
    near(both(&lines), [180.0 + 84.0, 60.0 + 44.0 + 16.0 + 32.0], 1e-5);
    Ok(())
}

/// Lines of equal u and v: 3 circles and 6 meridians on a ball, 3 circles and 6 rays on a ring.
#[test]
fn grids() -> Result<()> {
    let mut shapes = Shapes::default();
    let grid = |shapes: &Shapes, body: &Body, view: &View, count| -> Result<Vec<Line>> {
        let topology = [body::topology(shapes, body)?];
        let mut lines = drawing::hidden_lines_and_grid(shapes, &[body], &topology, view, count)?;
        lines.retain(|line| line.kind == Kind::Grid);
        Ok(lines)
    };
    let ball = sphere(&mut shapes, Vec3::ZERO, 10.0)?;
    // The circles at 0 and +-45 degrees: each once in front and once behind, there right under itself
    let circles = grid(&shapes, &ball, &View::front(), [0, 3])?;
    let across = 20.0 + 2.0 * 200f64.sqrt();
    assert!((length(&circles, |line| line.visible) - across).abs() < 1e-6);
    assert!(length(&circles, |line| !line.visible) < 1e-6);
    // Aslant, a half of each great circle is in front
    let view = View::along(Vec3::new(1.0, 2.0, -2.0), Vec3::Z)?;
    let round = |shown: bool, lines: &[Line]| -> f64 {
        lines.iter().filter(|line| line.visible == shown).map(|line| line.curve.length()).sum()
    };
    let meridians = grid(&shapes, &ball, &view, [6, 0])?;
    assert!((round(true, &meridians) + round(false, &meridians) - 60.0 * PI).abs() < 1e-6);
    assert!((round(true, &meridians) - 30.0 * PI).abs() < 1e-3, "{}", round(true, &meridians));
    // The ring from above: rays of 12 mm; circles at 0, 120 and 240 degrees around the tube, the last one from below
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 20.0, 6.0)?;
    let lines = grid(&shapes, &ring, &View::top(), [6, 0])?;
    assert!((length(&lines, |line| line.visible) - 72.0).abs() < 1e-6);
    let lines = grid(&shapes, &ring, &View::top(), [0, 3])?;
    let circles = length(&lines, |line| line.visible);
    assert!((circles - 2.0 * PI * 17.0).abs() < 1e-6, "{circles}");
    // Flat faces have none, and there is a largest number
    let block = block(&mut shapes, [0.0; 3], [1.0; 3])?;
    assert!(grid(&shapes, &block, &View::top(), [5, 5])?.is_empty());
    assert_eq!(grid(&shapes, &ball, &View::top(), [1001, 0]).expect_err("too many").fault, Fault::Limit);
    Ok(())
}

/// A tube along y, 60 outside, 36 inside and 40 long, with a hole of 8 mm through its upper wall.
fn tube_with_hole(shapes: &mut Shapes) -> Result<Body> {
    let mut bar = |from: Vec3, to: Vec3, radius| cone(shapes, End { centre: from, radius }, End { centre: to, radius });
    let outer = bar(Vec3::Y * -20.0, Vec3::Y * 20.0, 30.0)?;
    let inner = bar(Vec3::Y * -25.0, Vec3::Y * 25.0, 18.0)?;
    let hole = bar(Vec3::ZERO, Vec3::Z * 40.0, 4.0)?;
    cut(shapes, &outer, &[&inner, &hole])
}

/// Along the bore the two curves of the hole lie right on the two circles, and the sides of the hole are hidden lines
/// between them: each circle is there once, whole.
#[test]
fn hole_across_a_tube() -> Result<()> {
    let mut shapes = Shapes::default();
    let tube = tube_with_hole(&mut shapes)?;
    let side = (900.0f64 - 16.0).sqrt() - (324.0f64 - 16.0).sqrt();
    let lines = hidden_lines(&shapes, &[&tube], &View::front())?;
    near(both(&lines), [96.0 * PI, 2.0 * side], 1e-5);
    // From above: the rectangle and the round hole; hidden the sides of the bore, but where the hole shows them it has none
    let lines = hidden_lines(&shapes, &[&tube], &View::top())?;
    near(both(&lines), [200.0 + 8.0 * PI, 80.0], 1e-5);
    Ok(())
}

/// The time for a plate with rows of holes, the more the longer. Run it with `--release`.
#[test]
#[ignore = "measures the time"]
fn speed() -> Result<()> {
    for rows in [2, 4, 7, 10] {
        let mut shapes = Shapes::default();
        let side = f64::from(rows) * 12.0;
        let plate = block(&mut shapes, [0.0; 3], [side, side, 8.0])?;
        let mut tools = Vec::new();
        for i in 0..rows * rows {
            let end = |z, radius| End {
                centre: Vec3::new(f64::from(i % rows) * 12.0 + 6.0, f64::from(i / rows) * 12.0 + 6.0, z),
                radius,
            };
            tools.push(cone(&mut shapes, end(-1.0, 3.0), end(9.0, 3.0))?);
        }
        let plate = cut(&shapes, &plate, &tools.iter().collect::<Vec<_>>())?;
        for (name, view) in [("top", View::top()), ("isometric", View::isometric())] {
            let clock = std::time::Instant::now();
            let lines = hidden_lines(&shapes, &[&plate], &view)?;
            println!("{} holes, {name}: {} lines in {:?}", rows * rows, lines.len(), clock.elapsed());
        }
    }
    let mut shapes = Shapes::default();
    let tube = tube_with_hole(&mut shapes)?;
    for view in [View::front(), View::right(), View::top(), View::isometric()] {
        let clock = std::time::Instant::now();
        let lines = hidden_lines(&shapes, &[&tube], &view)?;
        println!("a tube with a hole across: {} lines in {:?}", lines.len(), clock.elapsed());
    }
    Ok(())
}
