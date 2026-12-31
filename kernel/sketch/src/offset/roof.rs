// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A roof over an outline of lines, every side of which rises equally steeply: the straight skeleton (Aichholzer and
//! others, A novel type of skeleton for polygons, 1995).
//!
//! The front moves inwards from all sides at once. Its corners draw the hips, valleys and ridges. Whenever sides of it
//! have shrunk to nothing or two parts of it meet, it is put together anew in the places where that happens.

mod front;

use super::left;
use crate::Area;
use crate::plane::given_plane;
use front::{Front, Lines};
use geom::{Curve, Frame};
use num::{Error, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

/// The lines of a roof, seen from above.
#[derive(Clone, Debug, PartialEq)]
pub struct Roof {
    /// The plane of the outline. Everything else is in its coordinates, with z = 0.
    pub place: Frame,
    /// First the corners of the outline, border after border, then the places where lines of the roof meet.
    pub nodes: Vec<RoofNode>,
    /// The hips, valleys and ridges.
    pub edges: Vec<RoofEdge>,
    /// What rises from each side of the outline, in the order of its borders.
    pub faces: Vec<RoofFace>,
}

/// A corner of a roof.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoofNode {
    /// Seen from above.
    pub place: Vec3,
    /// How far the front has moved until here, in millimetres: the height of a roof of 45 degrees.
    pub distance: f64,
}

/// A straight line where two faces of a roof meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoofEdge {
    /// Where it starts and ends. It never falls from start to end.
    pub nodes: [u32; 2],
    /// The places of its two faces in the list.
    pub faces: [u32; 2],
}

/// One flat side of a roof.
#[derive(Clone, Debug, PartialEq)]
pub struct RoofFace {
    /// The number of its curve in the borders of the area.
    pub curve: u32,
    /// The nodes around it, counter-clockwise from above. The first two are the ends of its side.
    pub corners: Vec<u32>,
}

/// The straight roof over an area whose borders are lines: all sides rise equally steeply, and `nodes` say how far from
/// its sides each corner of the roof lies. Holes have sides too, which rise away from the hole.
///
/// It differs from [`medial_axis`](crate::medial_axis) at corners that point into the area: there two faces meet in a
/// straight valley, where the middle line goes around in a parabola.
///
/// Missing: sides that are not straight. Refused: sides that come straight back on each other in a corner, and
/// borders that touch each other or themselves.
pub fn roof(area: &Area) -> Result<Roof> {
    given_plane(&area.place)?;
    area2d::check_lines(&area.borders)?;
    let mut lines = Lines::default();
    let mut nodes = Vec::new();
    let mut loops = Vec::new();
    let mut curves = Vec::new();
    for border in &area.borders {
        let border = area2d::closed(border)?;
        let count = border.len();
        let first = nodes.len();
        for (number, piece) in &border {
            let Curve::Line { .. } = piece.curve else {
                return Err(Error::missing("sketch::roof over a side that is not straight", "sketch"));
            };
            let (a, b) = (piece.start_point(), piece.end_point());
            let way = (b - a).unit().ok_or_else(|| Error::refused("a side of a roof without a length"))?;
            lines.ways.push(way);
            lines.normals.push(left(way));
            nodes.push(RoofNode { place: a, distance: 0.0 });
            curves.push(*number);
        }
        for i in 0..count {
            let (before, after) = (lines.ways[first + (i + count - 1) % count], lines.ways[first + i]);
            if before.cross(after).z.atan2(before.dot(after)).abs() > PI - 1e-6 {
                return Err(Error::refused("two sides come straight back on each other, so no roof rises there"));
            }
        }
        loops.push((first..first + count).collect::<Vec<_>>());
    }
    if loops.is_empty() {
        return Err(Error::refused("an area without a border has no roof"));
    }
    let edges = Front::new(&lines, &mut nodes, &loops).run()?;
    let mut faces = Vec::new();
    for around in &loops {
        for (i, &side) in around.iter().enumerate() {
            let corners = face(side, [side, around[(i + 1) % around.len()]], &edges, &nodes, &lines)?;
            faces.push(RoofFace { curve: curves[side], corners });
        }
    }
    Ok(Roof { place: area.place, nodes, edges, faces })
}

/// Puts the lines around a face behind each other.
fn face(side: usize, ends: [usize; 2], edges: &[RoofEdge], nodes: &[RoofNode], lines: &Lines) -> Result<Vec<u32>> {
    let mut open: Vec<[u32; 2]> =
        edges.iter().filter(|edge| edge.faces.contains(&(side as u32))).map(|edge| edge.nodes).collect();
    let mut corners = vec![ends[0] as u32, ends[1] as u32];
    let place = |node: u32| nodes[node as usize].place;
    let mut way = lines.ways[side];
    while corners[corners.len() - 1] != corners[0] {
        let here = corners[corners.len() - 1];
        // Where the face touches itself, the sharpest turn to the left stays on its border.
        let turn = |to: u32| {
            let next = place(to) - place(here);
            (way.cross(next).z.atan2(way.dot(next)) + PI - 1e-9).rem_euclid(2.0 * PI)
        };
        let next = (0..open.len())
            .filter_map(|i| {
                let [a, b] = open[i];
                let to = if a == here {
                    b
                } else if b == here {
                    a
                } else {
                    return None;
                };
                Some((i, to, turn(to)))
            })
            .max_by(|a, b| a.2.total_cmp(&b.2));
        let Some((i, to, _)) = next else { return Err(Error::broken("a face of a roof does not close")) };
        open.swap_remove(i);
        way = place(to) - place(here);
        corners.push(to);
    }
    corners.pop();
    if !open.is_empty() {
        return Err(Error::broken("a face of a roof falls apart"));
    }
    Ok(corners)
}

impl Roof {
    /// The faces of the solid between the outline and its roof, as loops of points: what `feature::sew` takes. The first
    /// one is the floor with its holes. `slope` is the angle between the floor and the roof, in radians, above 0 and
    /// below a quarter turn.
    pub fn solid(&self, slope: f64) -> Result<Vec<Vec<Vec<Vec3>>>> {
        if !(slope > 0.0 && slope < FRAC_PI_2) {
            return Err(Error::refused(format!("a roof with a slope of {} degrees", slope.to_degrees())));
        }
        let rise = slope.tan();
        let at = |node: &u32| {
            let node = &self.nodes[*node as usize];
            let frame = &self.place;
            frame.origin + frame.x * node.place.x + frame.y * node.place.y + frame.z * (node.distance * rise)
        };
        // The outline seen from below, border after border.
        let mut floor: Vec<Vec<Vec3>> = Vec::new();
        let mut first = 0;
        for (i, face) in self.faces.iter().enumerate() {
            if face.corners[1] == self.faces[first].corners[0] {
                floor.push(self.faces[first..=i].iter().rev().map(|face| at(&face.corners[0])).collect());
                first = i + 1;
            }
        }
        let sides = self.faces.iter().map(|face| vec![face.corners.iter().map(at).collect()]);
        Ok(std::iter::once(floor).chain(sides).collect())
    }
}
