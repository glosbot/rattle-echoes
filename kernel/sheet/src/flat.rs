// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Small helpers in the plane of the flat pattern: borders from corners, lines, bands, and areas cut and joined.

use area2d::{Border, common, cut, join};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2, Vec3};

/// Places nearer to each other than this are one, in millimetres: what `area2d` and `body` count as touching.
pub(crate) const NEAR: f64 = 1e-5;

/// The farthest a place of a sheet may lie from the origin along an axis, in millimetres: 1000 km. Farther out sums and
/// products of places lose all accuracy.
pub(crate) const FAR: f64 = 1e9;

/// Refused: a border with an end or a radius that is no number or lies farther than [`FAR`].
pub(crate) fn in_reach<'a>(borders: impl IntoIterator<Item = &'a Border>) -> Result<()> {
    for (_, piece) in borders.into_iter().flatten() {
        piece_in_reach(piece)?;
    }
    Ok(())
}

pub(crate) fn piece_in_reach(piece: &Segment) -> Result<()> {
    let near = |x: f64| x.abs() <= FAR;
    let ends = [piece.start_point(), piece.end_point()];
    let size = match &piece.curve {
        Curve::Circle { radius, .. } => *radius,
        Curve::Ellipse { major, minor, .. } => major.max(*minor),
        _ => 0.0,
    };
    if ends.iter().all(|p| near(p.x) && near(p.y) && near(p.z)) && near(size) {
        Ok(())
    } else {
        Err(Error::refused("an outline is not made of numbers, or goes too far: more than 1e9 mm"))
    }
}

/// An area: its outer border counter-clockwise, then its holes clockwise.
pub(crate) type Borders = Vec<Border>;

pub(crate) fn up(p: Vec2) -> Vec3 {
    Vec3::new(p.x, p.y, 0.0)
}

pub(crate) fn down(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.y)
}

/// A quarter turn to the left.
pub(crate) fn left(p: Vec2) -> Vec2 {
    Vec2::new(-p.y, p.x)
}

pub(crate) fn line(from: Vec3, to: Vec3) -> Result<Segment> {
    let direction = (to - from).unit().ok_or_else(|| Error::refused("a side of the sheet without a length"))?;
    Ok(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() })
}

/// The border through these corners. Corners that repeat the one before are left out.
pub(crate) fn polygon(corners: &[Vec2]) -> Result<Border> {
    let mut own: Vec<Vec2> = Vec::with_capacity(corners.len());
    for &p in corners {
        if own.last().is_none_or(|last| (*last - p).length() > NEAR) {
            own.push(p);
        }
    }
    while own.len() > 1 && (own[0] - own[own.len() - 1]).length() <= NEAR {
        own.pop();
    }
    if own.len() < 3 {
        return Err(Error::refused("a part of the sheet has no area"));
    }
    let area: f64 = (1..own.len() - 1).map(|i| (own[i] - own[0]).cross(own[i + 1] - own[0])).sum();
    if area < 0.0 {
        own.reverse();
    }
    let sides = own.iter().zip(own.iter().cycle().skip(1));
    sides.map(|(a, b)| Ok((0, line(up(*a), up(*b))?))).collect()
}

/// A whole circle, counter-clockwise.
pub(crate) fn circle(centre: Vec2, radius: f64) -> Border {
    let frame = Frame { origin: up(centre), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: std::f64::consts::TAU })]
}

/// Axes in the flat pattern: a point, a direction, and what lies to its left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Axes {
    pub at: Vec2,
    /// Of length 1.
    pub along: Vec2,
}

impl Axes {
    pub fn new(at: Vec2, along: Vec2) -> Result<Axes> {
        if !(at.x.abs() <= FAR && at.y.abs() <= FAR) {
            return Err(Error::refused("a place that is no number, or too far: more than 1e9 mm"));
        }
        let along = along.unit().ok_or_else(|| Error::refused("a line without a direction"))?;
        Ok(Axes { at, along })
    }

    pub fn point(&self, u: f64, v: f64) -> Vec2 {
        self.at + self.along * u + left(self.along) * v
    }

    /// How far along, and how far to the left.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let way = p - self.at;
        Vec2::new(self.along.dot(way), self.along.cross(way))
    }

    pub fn rectangle(&self, u: [f64; 2], v: [f64; 2]) -> Result<Border> {
        let corner = |u: f64, v: f64| self.point(u, v);
        polygon(&[corner(u[0], v[0]), corner(u[1], v[0]), corner(u[1], v[1]), corner(u[0], v[1])])
    }

    /// The smallest and the largest u and v of these borders: `[u, v]`. Arcs count with their whole circle.
    pub fn span<'a>(&self, borders: impl IntoIterator<Item = &'a Border>) -> [[f64; 2]; 2] {
        let mut span = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
        let mut add = |p: Vec2, by: f64| {
            for (range, x) in span.iter_mut().zip([p.x, p.y]) {
                *range = [range[0].min(x - by), range[1].max(x + by)];
            }
        };
        for (_, piece) in borders.into_iter().flatten() {
            match &piece.curve {
                Curve::Circle { frame, radius } => add(self.local(down(frame.origin)), *radius),
                Curve::Ellipse { frame, major, .. } => add(self.local(down(frame.origin)), *major),
                Curve::Line { .. } => {}
                Curve::Spline(spline) => spline.points.iter().for_each(|p| add(self.local(down(*p)), 0.0)),
            }
            add(self.local(down(piece.start_point())), 0.0);
            add(self.local(down(piece.end_point())), 0.0);
        }
        span
    }
}

/// A move in the plane that keeps lengths, perhaps with a mirror.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Move {
    pub x: Vec2,
    pub y: Vec2,
    pub by: Vec2,
}

impl Move {
    pub fn point(&self, p: Vec2) -> Vec2 {
        self.x * p.x + self.y * p.y + self.by
    }

    pub fn way(&self, p: Vec2) -> Vec2 {
        self.x * p.x + self.y * p.y
    }

    fn matrix(&self) -> num::Matrix {
        let mirrored = self.x.cross(self.y) < 0.0;
        let z = if mirrored { -Vec3::Z } else { Vec3::Z };
        num::Matrix { x: up(self.x), y: up(self.y), z, origin: up(self.by) }
    }

    /// Borders keep the area on their left, also after a mirror.
    pub fn border(&self, border: &Border) -> Result<Border> {
        let matrix = self.matrix();
        let moved = border.iter().map(|(number, piece)| {
            let piece = piece.moved(&matrix).ok_or_else(|| Error::broken("a border does not follow its sheet"))?;
            Ok((*number, upright(piece)))
        });
        let mut moved = moved.collect::<Result<Border>>()?;
        if self.x.cross(self.y) < 0.0 {
            moved.reverse();
            moved.iter_mut().for_each(|(_, piece)| *piece = piece.reversed());
        }
        Ok(moved)
    }
}

/// The same piece with the axis of its circle or ellipse along +z.
pub(crate) fn upright(piece: Segment) -> Segment {
    let turn = |frame: &Frame| Frame { y: -frame.y, z: -frame.z, ..*frame };
    let curve = match &piece.curve {
        Curve::Circle { frame, radius } if frame.z.z < 0.0 => Curve::Circle { frame: turn(frame), radius: *radius },
        Curve::Ellipse { frame, major, minor } if frame.z.z < 0.0 => {
            Curve::Ellipse { frame: turn(frame), major: *major, minor: *minor }
        }
        _ => return piece,
    };
    Segment { curve, start: -piece.start, end: -piece.end }
}

fn loops(areas: &[Borders]) -> Vec<Border> {
    areas.iter().flatten().cloned().collect()
}

fn plain(areas: Vec<area2d::Area>) -> Vec<Borders> {
    areas.into_iter().map(|area| area.borders).collect()
}

/// What is left of the areas without what the loops enclose.
pub(crate) fn less(areas: &[Borders], by: &[Border]) -> Result<Vec<Borders>> {
    if by.is_empty() || areas.is_empty() { Ok(areas.to_vec()) } else { cut(&loops(areas), by).map(plain) }
}

pub(crate) fn both(areas: &[Borders], other: &[Border]) -> Result<Vec<Borders>> {
    if other.is_empty() || areas.is_empty() { Ok(Vec::new()) } else { common(&loops(areas), other).map(plain) }
}

pub(crate) fn more(areas: &[Borders], other: &[Border]) -> Result<Vec<Borders>> {
    let mut all = loops(areas);
    all.extend_from_slice(other);
    join(&all).map(plain)
}

/// In square millimetres.
pub(crate) fn size(areas: &[Borders]) -> Result<f64> {
    if areas.is_empty() { Ok(0.0) } else { Ok(join(&loops(areas))?.iter().map(|area| area.size).sum()) }
}
