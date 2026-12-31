// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The visible and the hidden lines of bodies, as exact curves.
//!
//! What can be seen as a line is an edge, or the outline of a round face (`source`). On the drawing such a curve can
//! become visible or hidden only where another one crosses it, where one ends beside it, where it turns back, where a
//! face beside it turns away, or where it goes into another body (`stops`). Between two such places one answer holds for
//! all of the piece, so it is asked in a few of its places (`state`): the angle of the material at the edge tells what
//! the body hides of itself right there, and a line of sight through the triangles what hides it from farther away
//! (`cover`). A line of sight that only runs along a face is told apart on the exact surface. The idea to follow the
//! curves from one crossing to the next is Appel's (1967), and that outlines hide themselves at their cusps is well known.

mod boxes;
mod cover;
mod grid;
mod sight;
mod source;
mod state;
mod stops;
mod table;

use crate::View;
use crate::ink::{Ink, Pen};
use body::{Body, Shapes, Topology, measure::bounds, topology};
use cover::Cover;
use geom::{Curve, Frame, Segment};
use num::{Error, Result};
use sight::Sight;
use source::{Source, sources};
use state::State;
use stops::{Net, stops};

/// What a line of a view is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// An edge where two faces meet at an angle, or the free border of a surface body.
    Sharp,
    /// An edge over which two faces pass smoothly into each other.
    Smooth,
    /// Where a round face turns away from the viewer.
    Outline,
    /// A line of equal u or v on a round or free face. Only [`hidden_lines_and_grid`] gives them.
    Grid,
}

/// A piece of a line that is wholly visible or wholly hidden.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Where it runs on the body, in space.
    pub curve: Segment,
    /// The same on the drawing, in the plane z = 0: one piece, or several lines when it is seen from its side.
    pub flat: Vec<Segment>,
    /// What it is.
    pub kind: Kind,
    /// Nothing lies before it.
    pub visible: bool,
    /// It is hidden, and another line lies exactly before it, as the lower edge of a block under its upper edge when one
    /// looks down. A drawing does not show such a line.
    pub under: bool,
    /// The number of its body among those that were given.
    pub body: usize,
    /// The faces beside it, as numbers in the topology of its body.
    pub faces: Vec<u32>,
}

/// Which lines of a view are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    /// Hidden edges and outlines, dashed.
    pub hidden: bool,
    /// Smooth edges and grids, as narrow lines.
    pub smooth: bool,
}

/// The lines as ink, each with the pen that suits it. Hidden smooth edges are drawn only when both are asked
/// for, and lines right under other ones never.
pub fn ink(lines: &[Line], shown: Shown) -> Ink {
    let mut ink = Ink::default();
    for line in lines {
        let pen = match (line.kind, line.visible) {
            (Kind::Smooth | Kind::Grid, true) => Pen::Smooth,
            (Kind::Smooth | Kind::Grid, false) => Pen::HiddenSmooth,
            (_, true) => Pen::Visible,
            (_, false) => Pen::Hidden,
        };
        if !line.under
            && (line.visible || shown.hidden)
            && (matches!(line.kind, Kind::Sharp | Kind::Outline) || shown.smooth)
        {
            line.flat.iter().for_each(|curve| ink.draw(curve.clone(), pen));
        }
    }
    ink
}

/// The visible and the hidden lines of bodies that hide each other and themselves, seen from any direction or in
/// perspective: sharp and smooth edges, and the outlines of round faces.
///
/// The curves in space are those of the bodies: lines, circles and ellipses are exact, any other one is a spline at most
/// 1e-6 mm beside the true curve. On the drawing they are as exact, see [`Look::throw`](body::Look::throw). They end where
/// the curves before them cross them, not where triangles do. A line that is seen from its end is left out. Of lines at
/// one place in space, as where two bodies touch, only one is there: an edge before an outline, an outline before a smooth
/// edge, and then the one of the first body. Where two bodies go into each other, their edges end at the skin of the
/// other; the curve in which they cross is no edge, so join them or take [`body::crossings`].
///
/// Things less than about 0.006 mm before a line do not hide it. No bodies give no lines. Refused when a body reaches
/// behind the eye. `broken` as [`body::topology`] and [`body::silhouette`] are.
pub fn hidden_lines(shapes: &Shapes, bodies: &[&Body], view: &View) -> Result<Vec<Line>> {
    let topologies = bodies.iter().map(|body| topology(shapes, body)).collect::<Result<Vec<_>>>()?;
    hidden_lines_of(shapes, bodies, &topologies, view)
}

/// As [`hidden_lines`], for bodies whose faces and edges are known already: several views of one body need them only once.
pub fn hidden_lines_of(shapes: &Shapes, bodies: &[&Body], topologies: &[Topology], view: &View) -> Result<Vec<Line>> {
    hidden_lines_and_grid(shapes, bodies, topologies, view, [0, 0])
}

/// As [`hidden_lines_of`], with lines of equal u and v on each round or free face, [`Kind::Grid`]: `grid` says how many of
/// each. u runs around an axis and v along it (or around the tube of a ring); on a whole turn they stand evenly, elsewhere
/// they divide the face in even parts, and on a spline surface the whole surface under the face. `limit` for more than
/// 1000 of a kind, and where such a line cannot be followed.
pub fn hidden_lines_and_grid(
    shapes: &Shapes,
    bodies: &[&Body],
    topologies: &[Topology],
    view: &View,
    grid: [u32; 2],
) -> Result<Vec<Line>> {
    if grid.iter().any(|&count| count > 1000) {
        return Err(Error::limit("a grid of more than 1000 lines on a face"));
    }
    view.check()?;
    if bodies.len() != topologies.len() {
        return Err(Error::argument("each body needs its topology"));
    }
    let cover = Cover::new(Sight { view: *view }, shapes, bodies, topologies)?;
    let mut all = Vec::new();
    for (number, (body, topology)) in bodies.iter().zip(topologies).enumerate() {
        all.extend(sources(&cover, shapes, (number, body, topology), grid)?);
    }
    let net = Net::new(&all);
    let meets = meeting(bodies)?;
    let mut lines = Vec::new();
    for number in 0..all.len() {
        let stops = stops(&cover, &all, &net, number, &meets);
        let states = stops.windows(2).map(|two| state::state(&cover, &all, &net, number, [two[0], two[1]]));
        let states = states.collect::<Result<Vec<_>>>()?;
        pieces(view, &all[number], &stops, &states, &mut lines)?;
    }
    Ok(lines)
}

/// For each body the others whose boxes it meets.
fn meeting(bodies: &[&Body]) -> Result<Vec<Vec<usize>>> {
    let mut boxes = Vec::with_capacity(bodies.len());
    for body in bodies {
        let is_there = bodies.len() > 1 && !body.mesh.triangles.is_empty();
        boxes.push(if is_there { Some(bounds(&body.mesh, &Frame::WORLD)?) } else { None });
    }
    let meet = |i: usize, j: usize| {
        let (Some(a), Some(b)) = (&boxes[i], &boxes[j]) else { return false };
        let apart = |low: num::Vec3, high: num::Vec3| low.x > high.x || low.y > high.y || low.z > high.z;
        i != j && !apart(a.min, b.max) && !apart(b.min, a.max)
    };
    Ok((0..bodies.len()).map(|i| (0..bodies.len()).filter(|&j| meet(i, j)).collect()).collect())
}

/// The pieces of a curve, neighbours of one state as one.
fn pieces(view: &View, source: &Source, stops: &[f64], states: &[State], lines: &mut Vec<Line>) -> Result<()> {
    let mut runs: Vec<(f64, f64, State)> = Vec::new();
    for (two, &state) in stops.windows(2).zip(states) {
        match runs.last_mut().filter(|run| run.2 == state) {
            Some(run) => run.1 = two[1],
            None => runs.push((two[0], two[1], state)),
        }
    }
    let Segment { curve, start, end } = &source.curve;
    // Around a whole circle the last piece goes on in the first one
    if let Some(period) = curve.period()
        && ((end - start).abs() - period).abs() < 1e-9
        && runs.len() > 1
        && runs[0].2 == runs[runs.len() - 1].2
    {
        let last = runs.remove(runs.len() - 1);
        let turn = if end > start { period } else { -period };
        runs[0].0 = last.0 - turn;
    }
    for (start, end, state) in runs {
        if state == State::Known {
            continue;
        }
        let piece = Segment { curve: curve.clone(), start, end };
        let flat = view.flat(&piece)?;
        if flat.is_empty() {
            continue;
        }
        lines.push(Line {
            flat: if matches!(curve, Curve::Line { .. }) { flat } else { whole(flat) },
            curve: piece,
            kind: source.kind,
            visible: state == State::Visible,
            under: state == State::Under,
            body: source.body,
            faces: source.faces.iter().map(|face| face.0).collect(),
        });
    }
    Ok(())
}

/// Without pieces that are only rounding.
fn whole(mut flat: Vec<Segment>) -> Vec<Segment> {
    if flat.len() > 1 {
        flat.retain(|piece| (piece.end - piece.start).abs() > stops::SHORT);
    }
    flat
}
