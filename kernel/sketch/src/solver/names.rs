// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Words for the rules and sizes of a sketch, so that a message can say which ones it is about.

use std::fmt::Write;

use super::sketch::{Along, Constraint, Entity, Size, Sketch};
use super::{Link, State, Trouble};

fn of(entity: &Entity) -> String {
    match entity {
        Entity::Point(id) => format!("point {id}"),
        Entity::Curve(id) => format!("curve {id}"),
    }
}

fn list(ids: impl Iterator<Item = String>) -> String {
    ids.collect::<Vec<_>>().join(", ")
}

/// What stands first in the sets of a pattern.
fn originals(sets: &[Vec<Option<Entity>>]) -> String {
    list(sets.iter().filter_map(|set| set.iter().flatten().next()).map(of))
}

impl Constraint {
    /// What it says, with the numbers of its points and curves: `curves 1 and 2 are tangent`.
    pub fn describe(&self) -> String {
        match self {
            Constraint::Coincident(point, on) => format!("point {point} lies on {}", of(on)),
            Constraint::Place(point, at) => format!("point {point} is held at {}, {}", at.x, at.y),
            Constraint::Horizontal(curve) => format!("curve {curve} is horizontal"),
            Constraint::Vertical(curve) => format!("curve {curve} is vertical"),
            Constraint::HorizontalPoints(a, b) => format!("points {a} and {b} have the same y"),
            Constraint::VerticalPoints(a, b) => format!("points {a} and {b} have the same x"),
            Constraint::Parallel(a, b) => format!("curves {a} and {b} are parallel"),
            Constraint::Perpendicular(a, b) => format!("curves {a} and {b} are perpendicular"),
            Constraint::Collinear(a, b) => format!("curves {a} and {b} are collinear"),
            Constraint::Concentric(a, b) => format!("curves {a} and {b} are concentric"),
            Constraint::MidPoint(point, curve) => format!("point {point} is the middle of curve {curve}"),
            Constraint::Equal(a, b) => format!("curves {a} and {b} are equal"),
            Constraint::SameLength(a, b) => format!("curves {a} and {b} are equally long"),
            Constraint::Tangent(a, b) => format!("curves {a} and {b} are tangent"),
            Constraint::Smooth(a, b) => format!("curves {a} and {b} are smooth"),
            Constraint::Symmetric(a, b, axis) => format!("{} and {} are symmetric about curve {axis}", of(a), of(b)),
            Constraint::Polygon { centre, corners } => {
                format!("points {} are a polygon around point {centre}", list(corners.iter().map(usize::to_string)))
            }
            Constraint::Offset(pairs) => {
                let pairs = pairs.iter().map(|(a, b)| format!("curve {b} of curve {a}"));
                format!("offset: {}", list(pairs))
            }
            Constraint::Aside { curve, points } => {
                format!("points {} are equally far from curve {curve}", list(points.iter().map(usize::to_string)))
            }
            Constraint::Turned { centre, copies, .. } => {
                let copies = copies.iter().map(|(a, b)| format!("point {b} of point {a}"));
                format!("turned around point {centre}: {}", list(copies))
            }
            Constraint::Shifted { copies, .. } => {
                format!("shifted: {}", list(copies.iter().map(|(a, b)| format!("point {b} of point {a}"))))
            }
            Constraint::Row { sets, .. } => format!("copies in a row of {}", originals(sets)),
            Constraint::Ring { centre, sets } => format!("copies around point {centre} of {}", originals(sets)),
        }
    }
}

impl Size {
    /// What it measures, with the numbers of its points and curves: `the radius of curve 3`.
    pub fn describe(&self) -> String {
        match self {
            Size::Distance { from, to, along } => {
                let along = match along {
                    Along::Aligned => String::new(),
                    Along::Horizontal => " along x".to_string(),
                    Along::Vertical => " along y".to_string(),
                    Along::Direction(angle) => format!(" along {} degrees", angle.to_degrees()),
                    Along::Line(line) => format!(" along curve {line}"),
                };
                format!("the distance from point {from} to point {to}{along}")
            }
            Size::Offset { line, to } => format!("the distance from curve {line} to {}", of(to)),
            Size::Angle { one, two, turned } => {
                format!("the {}angle between curves {one} and {two}", if *turned { "other " } else { "" })
            }
            Size::Slope(curve) => format!("the angle of curve {curve} to the x axis"),
            Size::AngleAt { corner, from, to } => {
                format!("the angle at point {corner} from point {from} to point {to}")
            }
            Size::Sweep(curve) => format!("the angle that curve {curve} covers"),
            Size::Length(curve) => format!("the length of curve {curve}"),
            Size::Radius(curve) => format!("the radius of curve {curve}"),
            Size::Diameter(curve) => format!("the diameter of curve {curve}"),
            Size::FirstRadius(curve) => format!("the first radius of curve {curve}"),
            Size::SecondRadius(curve) => format!("the second radius of curve {curve}"),
            Size::Gap(a, b) => format!("the gap between curves {a} and {b}"),
            Size::Reach { from, from_far, to, far } => {
                let side = |far: bool| if far { "the far side of " } else { "" };
                format!("the distance from {}{} to {}curve {to}", side(*from_far), of(from), side(*far))
            }
            Size::AcrossAxis { axis, to } => format!("twice the distance from curve {axis} to {}", of(to)),
            Size::OffsetOf(constraint) => format!("the distance of constraint {constraint}"),
            Size::StepOf(constraint) => format!("the step of constraint {constraint}"),
            Size::SpanOf(constraint) => format!("the whole length of constraint {constraint}"),
        }
    }
}

/// By how much a contradiction is missed, in words.
pub fn missing(gap: f64) -> String {
    if gap.is_finite() { format!("{gap:.3e} mm are missing") } else { "one has no meaning there".to_string() }
}

impl Sketch {
    /// A constraint or a dimension in words, `constraint 4 (curves 1 and 2 are tangent)`.
    pub fn name(&self, link: Link) -> String {
        let words = match link {
            Link::Constraint(id) => self.constraints.get(id).map(Constraint::describe),
            Link::Dimension(id) => self.dimensions.get(id).map(|dimension| dimension.size.describe()),
        };
        match words {
            Some(words) => format!("{link} ({words})"),
            None => format!("{link}, which does not exist"),
        }
    }

    /// Why the sketch cannot be solved, with every constraint and dimension in words.
    pub fn explain(&self, trouble: &Trouble) -> String {
        match trouble {
            Trouble::Contradiction { links, gap } => {
                let links = list(links.iter().map(|&link| self.name(link)));
                format!("these contradict each other, {}: {links}", missing(*gap))
            }
            Trouble::Unsuitable { link, why, .. } => format!("{} cannot be used: {why}", self.name(*link)),
            Trouble::BadPoint(_) | Trouble::BadCurve(_) => trouble.to_string(),
        }
    }

    /// How well the sketch is defined, in words, one line for each thing to know.
    pub fn report(&self, state: &State) -> String {
        let mut text = match state.free {
            0 => "fully defined".to_string(),
            1 => "1 direction is free".to_string(),
            free => format!("{free} directions are free"),
        };
        if !state.loose.is_empty() {
            let _ = write!(text, "\ncan move: {}", list(state.loose.iter().map(of)));
        }
        for &link in &state.repeated {
            let _ = write!(text, "\nsays nothing new: {}", self.name(link));
        }
        if !state.vanished.is_empty() {
            let _ = write!(
                text,
                "\nhas no size any more: {}",
                list(state.vanished.iter().map(|&id| of(&Entity::Curve(id))))
            );
        }
        text
    }
}
