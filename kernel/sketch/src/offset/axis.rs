// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The middle line of an area: all places that are equally far from two parts of its border (Blum, 1967).
//!
//! The largest ball inside the area that touches the border at a place is followed along the whole border. Its centres
//! are the middle line. A line of it is found twice, once from each of its sides, and both have to agree.

mod bend;
mod site;
mod trace;

use crate::Area;
use crate::plane::given_plane;
use geom::{Frame, Segment};
use num::{Error, Result, Vec3};
use site::{Shape, Site, sites};
use trace::{Link, Roll, Trace, trace};

/// The middle line of an area, also called medial axis or skeleton.
#[derive(Clone, Debug, PartialEq)]
pub struct MedialAxis {
    /// The plane of the area. Everything else is in its coordinates, with z = 0.
    pub place: Frame,
    /// Where lines meet or end.
    pub nodes: Vec<AxisNode>,
    /// The lines. None when a ball fills the whole area; then there is one node.
    pub edges: Vec<AxisEdge>,
}

/// A place where lines of the middle meet or end. An end lies in a corner of the area, or in the middle of the arc in
/// which a side bends most.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisNode {
    /// The centre of the ball.
    pub place: Vec3,
    /// How far away the border is, in millimetres. 0 in a corner.
    pub radius: f64,
}

/// A line of the middle.
#[derive(Clone, Debug, PartialEq)]
pub struct AxisEdge {
    /// A line, or a spline of degree 2. Where both sides are lines, arcs or corners it is the true curve; beside an
    /// ellipse or a spline it lies within 0.0000001 mm of it.
    pub curve: Segment,
    /// The nodes where it starts and ends. A line around a hole can start and end in one.
    pub nodes: [u32; 2],
    /// What lies equally far away to its left and to its right.
    pub sides: [Side; 2],
}

/// A part of the border of an area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The curve with this number in the borders of the area.
    Curve(u32),
    /// The corner at the end of the curve with this number, which points into the area.
    Corner(u32),
}

/// The middle line of an area: every place whose nearest places on the border are two or more. It has a line into every
/// corner that points outwards, and as many rounds as the area has holes.
///
/// Every curve can be a side. Refused: sides that come straight back on each other in a corner, and an area whose borders
/// touch each other or themselves, because its middle falls apart there.
pub fn medial_axis(area: &Area) -> Result<MedialAxis> {
    given_plane(&area.place)?;
    // Where a border touches another one or itself, a ball has no size, and what follows from it has no sense.
    area2d::check_lines(&area.borders)
        .map_err(|error| Error::refused(format!("an area whose borders touch has no single middle: {}", error.text)))?;
    let borders = area.borders.iter().map(|border| {
        let border = area2d::closed(border)?;
        Ok(border.into_iter().map(|(_, segment)| segment).collect::<Vec<_>>())
    });
    let borders = borders.collect::<Result<Vec<_>>>()?;
    let numbers: Vec<u32> = area.borders.iter().flatten().map(|(number, _)| *number).collect();
    if numbers.is_empty() || borders.iter().map(Vec::len).sum::<usize>() != numbers.len() {
        return Err(Error::refused("an area without a border has no middle"));
    }
    let sites = sites(&borders)?;
    let most = widest(&borders);
    let Trace { nodes, links } = trace(&sites, borders.len(), most)?;
    let side = |site: usize| {
        let Site { shape, piece, .. } = &sites[site];
        match shape {
            Shape::Piece(_) => Side::Curve(numbers[*piece]),
            Shape::Corner { .. } => Side::Corner(numbers[*piece]),
        }
    };
    // The same piece, whatever parts it was cut into.
    let given = |roll: Roll| (sites[roll.site].piece, matches!(sites[roll.site].shape, Shape::Corner { .. }));
    let lines = chained(links, nodes.len(), |views| [given(views[0]), given(views[1])]);
    let mut places: Vec<Option<u32>> = vec![None; nodes.len()];
    let mut axis = MedialAxis { place: area.place, nodes: Vec::new(), edges: Vec::new() };
    let mut node = |i: usize, axis: &mut MedialAxis| {
        *places[i].get_or_insert_with(|| {
            axis.nodes.push(AxisNode { place: nodes[i].0, radius: nodes[i].1 });
            axis.nodes.len() as u32 - 1
        })
    };
    for (rolls, ends) in &lines {
        let curve = bend::curve(&sites, rolls, ends.map(|end| nodes[end].0), most)?;
        let ends = ends.map(|end| node(end, &mut axis));
        // The area lies to the left of its border, so the side along which the ball rolls forwards lies to the right.
        axis.edges.push(AxisEdge { curve, nodes: ends, sides: [side(rolls[0][1].site), side(rolls[0][0].site)] });
    }
    if lines.is_empty() {
        node(0, &mut axis);
    }
    Ok(axis)
}

/// More than the widest way across the borders.
fn widest(borders: &[Vec<Segment>]) -> f64 {
    let points: Vec<Vec3> = borders.iter().flatten().flat_map(|segment| segment.to_spline().points).collect();
    2.0 * points.iter().map(|p| (*p - points[0]).length()).fold(0.0, f64::max)
}

/// The two views of a line, link after link, and its nodes.
type Line = (Vec<[Roll; 2]>, [usize; 2]);

/// Joins links that follow each other between the same two pieces.
fn chained<T: PartialEq + Copy>(links: Vec<Link>, nodes: usize, pieces: impl Fn(&[Roll; 2]) -> [T; 2]) -> Vec<Line> {
    let mut lines: Vec<Option<Line>> = links.into_iter().map(|link| Some((vec![link.views], link.nodes))).collect();
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); nodes];
    for (i, line) in lines.iter().enumerate() {
        line.iter().flat_map(|line| line.1).for_each(|node| at[node].push(i));
    }
    for node in 0..nodes {
        let [one, other] = at[node][..] else { continue };
        if one == other {
            continue;
        }
        let (Some(first), Some(second)) = (lines[one].take(), lines[other].take()) else { continue };
        let first = if first.1[1] == node { first } else { turned(first) };
        let second = if second.1[0] == node { second } else { turned(second) };
        if pieces(&first.0[0]) == pieces(&second.0[0]) && first.1[1] == node && second.1[0] == node {
            let ends = [first.1[0], second.1[1]];
            lines[one] = Some(([first.0, second.0].concat(), ends));
            // The other end of the second line belongs to the first one now.
            at[ends[1]].iter_mut().filter(|line| **line == other).for_each(|line| *line = one);
        } else {
            (lines[one], lines[other]) = (Some(first), Some(second));
        }
    }
    lines.into_iter().flatten().collect()
}

/// The same line walked the other way.
fn turned((views, [first, last]): Line) -> Line {
    let turn = |roll: Roll| Roll { from: roll.to, to: roll.from, ..roll };
    (views.into_iter().rev().map(|[one, other]| [turn(other), turn(one)]).collect(), [last, first])
}
