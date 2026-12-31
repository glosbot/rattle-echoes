// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lofts: what a caller says about them. The module `skin` makes the faces.

mod section;

pub use section::{FaceSection, face_section};

use crate::checks::{drawn, in_reach};
use crate::skin::{Course, Guides, Outline, Role, skin};
use body::{Body, Shapes};
use geom::{Frame, Segment};
use num::{Error, Result, Vec3};
use sketch::Border;

/// An outline that a loft passes through.
#[derive(Clone, Debug, PartialEq)]
pub struct Section<'a> {
    /// The plane of the outline, in the coordinates of the component.
    pub place: Frame,
    /// The borders of one area, or open outlines when `Loft::solid` is false. Without borders the section is a point,
    /// the origin of `place`; only the first and the last one can be that. When the first or the last section of a
    /// loft through closed outlines is one open outline, the loft ends in that edge.
    pub borders: &'a [Border],
}

/// A smooth body through sections in their order: straight between two of them, bent between more. The module `skin`
/// says how, and how close it is to what Fusion 360 makes.
///
/// Where the skin begins on an outline without corners: **so that it twists least**. The middles of two neighbouring
/// outlines are put on each other, and the start is the one from which the points that belong together are closest, by
/// the sum of the squares of their distances. Where the outlines happen to begin decides nothing. In a closed loft the
/// twist that is missing at the end is shared out evenly. On outlines with as many pieces as each other the pieces belong
/// together in their order. The first one of an outline goes to the piece from which all ends of pieces are closest, but
/// where straight sides can go to straight sides and bent ones to bent ones, only such places count. One line in `LoftWays::joined` names another start.
#[derive(Clone, Debug, PartialEq)]
pub struct Loft<'a> {
    /// At least two, or three when the loft is closed.
    pub sections: &'a [Section<'a>],
    /// Curves in the coordinates of the component that the skin follows; each touches every section. In a closed loft
    /// they are closed, too.
    pub rails: &'a [Vec<Segment>],
    /// A curve that the middle of the sections follows. Fusion allows it only without rails.
    pub centre_line: Option<&'a [Segment]>,
    /// Goes on from the last section to the first.
    pub closed: bool,
    /// Closes the ends with flat faces. Otherwise the result is a surface body.
    pub solid: bool,
}

/// What can be asked of a loft beyond its sections and guides. The default asks nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoftWays<'a> {
    /// How the loft leaves its first section and reaches its last one. A closed loft has no ends.
    pub ends: [LoftEnd<'a>; 2],
    /// Straight lines lead from each section to the next one, with an edge at every section between them. Each curve of
    /// an outline gets faces of its own.
    pub ruled: bool,
    /// Lines that say by hand what belongs together: each has one point on the outline of every section, in the
    /// coordinates of the component. Corners between two such lines are matched in their order. Two lines may meet in
    /// a point of the first or the last section, in a ruled loft in any section. On outlines without corners one line is
    /// enough to say where the skin begins, when it shall not be where it twists least.
    pub joined: &'a [Vec<Vec3>],
    /// Curves of the outlines that go on into each other smoothly still get faces of their own.
    pub divided: bool,
}

/// How a loft goes on from its first section, or into its last one. A `weight` of 1 begins as fast as the loft runs on
/// average; a larger one holds the direction longer. It is above 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum LoftEnd<'a> {
    /// As the other sections say: straight between two, along a parabola through the last three.
    #[default]
    Free,
    /// All lines of the skin pass the section in one direction, given along the way from the first section to the last.
    Along {
        /// Any length but 0.
        direction: Vec3,
        /// See `LoftEnd`.
        weight: f64,
    },
    /// The skin leans away from the normal of the section by this angle, on all sides. Above 0 the body becomes wider
    /// on its way from the section into the loft.
    Leaning {
        /// In radians, between -π/2 and π/2.
        angle: f64,
        /// See `LoftEnd`.
        weight: f64,
    },
    /// The skin goes on smoothly from the faces of another body that end in the outline of the section.
    Beside {
        /// It counts on the same table of surfaces as the new body. A face in the plane of the section, such as the end
        /// of a solid from which the loft starts, does not count.
        body: &'a Body,
        /// With equal curvature (G2), not only in the same direction (G1).
        bends: bool,
        /// See `LoftEnd`.
        weight: f64,
    },
    /// At a point: a round tip that touches the plane of the section. Without it the tip is pointed. With a weight of 1
    /// and two sections the tip of a round loft is a paraboloid.
    Round {
        /// See `LoftEnd`.
        weight: f64,
    },
}

/// The largest weight of an end. Far less makes the skin run out of any sensible body.
const HEAVIEST: f64 = 1e3;

/// Refuses an end that is so heavy that the loft does not come to an end. All else about it `skin` checks.
fn sound_end(end: &LoftEnd) -> Result<()> {
    let weight = match end {
        LoftEnd::Free => return Ok(()),
        LoftEnd::Along { weight, .. }
        | LoftEnd::Leaning { weight, .. }
        | LoftEnd::Beside { weight, .. }
        | LoftEnd::Round { weight } => *weight,
    };
    if weight > HEAVIEST && weight.is_finite() {
        return Err(Error::refused(format!("an end of a loft has a weight of at most {HEAVIEST}, here {weight}")));
    }
    Ok(())
}

/// The lofted body. Sections that cross themselves are refused; for a surface body they may not even touch themselves.
/// A skin that crosses itself or another one between the sections is refused with the place.
pub fn loft(shapes: &mut Shapes, step: &Loft) -> Result<Body> {
    loft_with(shapes, step, &LoftWays::default())
}

/// A loft with conditions at its ends, with straight sides, or with corners joined by hand.
pub fn loft_with(shapes: &mut Shapes, step: &Loft, ways: &LoftWays) -> Result<Body> {
    if !step.rails.is_empty() && step.centre_line.is_some() {
        return Err(Error::refused("a loft has either rails or a centre line"));
    }
    let count = step.sections.len();
    let least = if step.closed { 3 } else { 2 };
    if count < least {
        return Err(Error::refused(format!("a loft needs {least} sections, here are {count}")));
    }
    if let Some(i) = step.sections.iter().position(|section| !drawn(&section.place, section.borders)) {
        return Err(Error::argument(format!(
            "section {} of the loft has numbers that are not finite or beyond 1e9 mm",
            i + 1
        )));
    }
    if !step.rails.iter().flatten().chain(step.centre_line.into_iter().flatten()).all(in_reach) {
        return Err(Error::argument("a guide of a loft has numbers that are not finite or beyond 1e9 mm"));
    }
    let has_ends = ways.ends.iter().any(|end| *end != LoftEnd::Free);
    ways.ends.iter().try_for_each(sound_end)?;
    if step.closed && has_ends {
        return Err(Error::refused("a closed loft has no ends that could begin in a direction"));
    }
    if ways.ruled && (has_ends || !step.rails.is_empty() || step.centre_line.is_some()) {
        return Err(Error::refused("a straight loft follows neither guides nor directions at its ends"));
    }
    if let Some(line) = ways.joined.iter().position(|line| line.len() != count) {
        let text = format!("joining line {} has {} points for {count} sections", line + 1, ways.joined[line].len());
        return Err(Error::refused(text));
    }
    let is_open = |section: &Section| section.borders.len() == 1 && Outline::is_open(section.borders);
    let some_closed = step.sections.iter().any(|s| !s.borders.is_empty() && !is_open(s));
    let outline = |(i, section): (usize, &Section)| {
        let end = !step.closed && (i == 0 || i + 1 == count);
        if end && some_closed && is_open(section) {
            Outline::edge(&section.place, &section.borders[0])
        } else {
            Outline::new(&section.place, section.borders, step.solid)
        }
    };
    let mut outlines = step.sections.iter().enumerate().map(outline).collect::<Result<Vec<Outline>>>()?;
    if outlines.iter().all(|outline| outline.rings.is_empty()) {
        return Err(Error::refused("a loft needs an outline"));
    }
    let mut joined = ways.joined.to_vec();
    // A closed loft can begin anywhere. Where outlines have corners it begins with one of them, so that it is seen
    // whether they come back turned.
    let mut first = 0;
    if step.closed && !outlines[0].has_corners() {
        first = outlines.iter().position(Outline::has_corners).unwrap_or(0);
        outlines.rotate_left(first);
        joined.iter_mut().for_each(|line| line.rotate_left(first));
    }

    let course = |curves: &[Segment], role, name: &str| Course::new(curves, &outlines, role, name, step.closed);
    let rail = |(i, rail): (usize, &Vec<Segment>)| course(rail, Role::Rail, &format!("rail {}", i + 1));
    let rails = step.rails.iter().enumerate().map(rail).collect::<Result<Vec<Course>>>()?;
    let centre_line = match step.centre_line {
        Some(line) => Some(course(line, Role::CentreLine, "the centre line")?),
        None => None,
    };
    let ways = LoftWays { joined: &joined, ..ways.clone() };
    skin(shapes, &outlines, Guides { rails, centre_line }, step, &ways, first)
}
