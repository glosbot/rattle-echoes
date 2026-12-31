// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Find constraints by itself.

mod bell_crank;
mod motor_mount;
mod strike_plate;

use crate::draw::{circle, line, wires};
use crate::{Example, Look, Stage};
use echoes_kernel::{
    Error, Matrix, Result, Vec3,
    curve::Segment,
    sketch::{self, Area, Curve, CurveKind, Drawing, auto, shapes, solver},
};

pub(super) const ABOUT: &str = "Takes a sketch that was drawn a little inaccurately and proposes constraints and \
                                dimensions with round numbers, until nothing in it is free.";

pub(super) const EXAMPLES: &[Example] = &[strike_plate::EXAMPLE, bell_crank::EXAMPLE, motor_mount::EXAMPLE];

const AUTO: &str = "proposes constraints and dimensions that fix a drawn sketch";

/// How many times the errors of the drawing are enlarged, so that one sees them.
const ENLARGED: f64 = 20.0;

/// Numbers from -1 to 1 by which a hand misses.
const MISSES: [f64; 17] =
    [0.62, -0.95, 0.18, 0.77, -0.41, -0.68, 0.99, 0.05, -0.23, 0.51, -0.84, 0.36, -0.07, 0.91, -0.55, 0.28, -1.0];

/// Adds a curve between points and gives nothing back: the outline of a design is built from these.
fn add(drawing: &mut Drawing, kind: CurveKind) {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
}

/// The drawing as a hand makes it: every point and every radius off by up to `off` millimetres.
fn by_hand(meant: &Drawing, off: f64) -> Drawing {
    let mut misses = MISSES.iter().cycle().map(|number| number * off * 0.5_f64.sqrt());
    let mut next = || misses.next().unwrap_or(0.0);
    let mut drawn = meant.clone();
    for point in &mut drawn.points {
        (point.x, point.y) = (point.x + next(), point.y + next());
    }
    for curve in &mut drawn.curves {
        if let CurveKind::Circle { radius, .. } = &mut curve.kind {
            *radius += next();
        }
    }
    drawn
}

/// Draws by hand, lets the kernel propose, adds the proposal to the drawing and solves it. Writes down what came out
/// and shows beside the part, from `beside`, the hand drawing with its errors enlarged and the solved sketch over it.
fn solved(stage: &mut Stage, meant: &Drawing, off: f64, beside: Vec3) -> Result<Drawing> {
    stage.step(
        "Draw by hand",
        format!("The outline is drawn carelessly: points and radii are off by up to {off} mm, no line is level."),
    );
    let drawn = by_hand(meant, off);

    stage.step(
        "Find the constraints",
        "The kernel finds what the drawing nearly keeps (level, equal, touching, one centre, in line) and then round \
         sizes for the rest.",
    );
    let limits = auto::Limits::default();
    let found = auto::propose_for(&drawn, &solver::Links::default(), &limits)?;
    let mut links = solver::Links::default();
    found.add_to(&mut links);
    let mut exact = drawn.clone();
    let state = solver::solve(&mut exact, &links)?;
    stage.proof("Directions in which the sketch can still move", state.free as f64, "", 0.0);
    stage.proof("Constraints or dimensions that say something twice", state.repeated.len() as f64, "", 0.0);
    counts(stage, &links);
    let farthest = exact.points.iter().zip(&meant.points).map(|(a, b)| (*a - *b).length()).fold(0.0, f64::max);
    stage.note("Farthest point from where it was meant, after solving", farthest, "mm");
    stage.note("Farthest that any point moved", found.moved, "mm");

    compare(stage, &drawn, &exact, beside)?;
    Ok(exact)
}

/// How many rules of each kind, and how many sizes.
fn counts(stage: &mut Stage, links: &solver::Links) {
    use solver::Constraint as C;
    let count = |is: fn(&C) -> bool| links.constraints.iter().filter(|c| is(c)).count() as f64;
    let kinds: [(&str, f64); 6] = [
        ("Lines found level or upright", count(|c| matches!(c, C::Horizontal(_) | C::Vertical(_)))),
        ("Curves found to touch", count(|c| matches!(c, C::Tangent(..)))),
        ("Radii or lengths found equal", count(|c| matches!(c, C::Equal(..)))),
        ("Circles found to have one centre", count(|c| matches!(c, C::Concentric(..)))),
        (
            "Points found level, above each other or mirrored",
            count(|c| matches!(c, C::HorizontalPoints(..) | C::VerticalPoints(..) | C::Symmetric(..))),
        ),
        ("Sizes given with round numbers", links.dimensions.len() as f64),
    ];
    for (name, number) in kinds {
        stage.note(name, number, "");
    }
}

/// The hand drawing with enlarged errors in red, and the solved sketch in green just above it.
fn compare(stage: &mut Stage, drawn: &Drawing, exact: &Drawing, beside: Vec3) -> Result<()> {
    let mut wrong = drawn.clone();
    // Where the whole drawing lies is no error of its form
    let count = exact.points.len().max(1) as f64;
    let away = wrong.points.iter().zip(&exact.points).fold(Vec3::ZERO, |sum, (a, b)| sum + (*a - *b)) * (1.0 / count);
    for (point, good) in wrong.points.iter_mut().zip(&exact.points) {
        *point = *good + (*point - *good - away) * ENLARGED;
    }
    let (mut red, mut green) = (Vec::new(), Vec::new());
    for (number, curve) in exact.curves.iter().enumerate() {
        green.push(exact.segment(number as u32)?);
        red.push(match curve.kind {
            CurveKind::Arc { centre, start, end } => {
                // Through three places, because a hand-drawn arc does not have one radius.
                let [c, a, b] = [centre, start, end].map(|p| wrong.points[p as usize]);
                let turned = |from: Vec3| (from.y - c.y).atan2(from.x - c.x);
                let middle = turned(a) + (turned(b) - turned(a)).rem_euclid(std::f64::consts::TAU) / 2.0;
                let radius = ((a - c).length() + (b - c).length()) / 2.0;
                let by = c + Vec3::new(middle.cos(), middle.sin(), 0.0) * radius;
                let mut arc = Drawing::default();
                let number = shapes::arc(&mut arc, a, by, b)?;
                arc.segment(number)?
            }
            CurveKind::Circle { centre, radius } => {
                let CurveKind::Circle { radius: was, .. } = drawn.curves[number].kind else {
                    return Err(Error::broken("a circle changed its kind"));
                };
                let enlarged = radius + (was - radius) * ENLARGED;
                circle(wrong.points[centre as usize], enlarged).remove(0).1
            }
            CurveKind::Line { start, end } => line(wrong.points[start as usize], wrong.points[end as usize])?,
            _ => return Err(Error::broken("an outline of lines, arcs and circles")),
        });
    }
    let red = raised(&red, beside)?;
    let red = wires(&mut stage.shapes, &red, 0.5)?;
    stage.show(format!("Hand drawing, errors {ENLARGED} times enlarged"), Look::Red, red)?;
    let green = raised(&green, beside + Vec3::Z * 0.7)?;
    let green = wires(&mut stage.shapes, &green, 0.6)?;
    stage.show("Solved sketch", Look::Green, green)
}

fn raised(curves: &[Segment], to: Vec3) -> Result<Vec<Segment>> {
    let way = Matrix { origin: to, ..Matrix::IDENTITY };
    let moved = curves.iter().map(|curve| curve.moved(&way).ok_or_else(|| Error::broken("a sketch without a plane")));
    moved.collect()
}

/// The areas of a drawing, the largest first.
fn by_size(drawing: &Drawing) -> Result<Vec<Area>> {
    let mut found = sketch::areas(drawing)?;
    found.sort_by(|a, b| b.size.total_cmp(&a.size));
    Ok(found)
}
