// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines in a plane that does not hold the axis.

use super::profile::{Profile, profile};
use crate::checks::drawn;
use crate::outline::SAME;
use crate::skin::build::finest;
use crate::skin::{close, finished, round, store, weave};
use crate::{Axis, Revolve, revolve, turn};
use body::{Body, Mesh, Shapes};
use geom::{Curve, DISTANCE, Frame, Segment, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Lengths and sines below this are nothing.
const NOTHING: f64 = 1e-9;

/// The axis as a line in the plane of a sketch: where it lies, seen square to the sketch. `revolve` takes it. An axis
/// square to the sketch is refused.
pub fn projected_axis(place: &Frame, axis: &Axis) -> Result<Axis> {
    let onto = |v: Vec3| v - place.z * v.dot(place.z);
    let along = axis.direction.unit().and_then(|d| onto(d).unit().filter(|_| onto(d).length() > 1e-9));
    let direction = along.ok_or_else(|| Error::refused("the axis stands square to the plane of the outline"))?;
    Ok(Axis { origin: place.origin + onto(axis.origin - place.origin), direction })
}

/// `revolve` around an axis that lies beside or aslant to the plane of the outline. The outline may not cross the line
/// over which the axis stands, `projected_axis`, because the body would run through itself there. An axis in the plane
/// gives what `revolve` gives.
///
/// Every point of the outline runs along its circle, so the faces are exact. A line leaves a plane, a cylinder or a cone
/// where it lies square to the axis, along it or meets it; otherwise it leaves a hyperboloid. An arc around a point of
/// the axis leaves a sphere. All else is a spline surface that is exact, too.
///
/// Such a body never runs through itself. Two points of the plane are equally far from the axis and equally high along
/// it only when they are mirror images of each other over `projected_axis`, and the outline lies on one side of it.
pub fn revolve_aslant(shapes: &mut Shapes, step: &Revolve) -> Result<Body> {
    if !drawn(&step.place, step.borders) {
        return Err(Error::argument("a revolution needs an outline of numbers below 1e9 mm"));
    }
    let across = projected_axis(&step.place, &step.axis)?;
    let same = step.axis.direction.unit().is_some_and(|d| d.cross(across.direction).length() < 1e-9);
    if same && (across.origin - step.axis.origin).cross(across.direction).length() < SAME {
        return revolve(shapes, step);
    }
    let (low, high) = (step.start.min(step.end), step.start.max(step.end));
    if !(high > low && high - low < TAU + 1e-9) {
        return Err(Error::refused(format!("nothing can be revolved from {} to {} radians", step.start, step.end)));
    }
    // The outline as the projected axis sees it: x is the distance from that line, y the height along it
    let Profile { around, borders, own } = profile(&step.place, step.borders, &across, step.solid)?;
    let up = step.axis.direction.unit().ok_or_else(|| Error::argument("a revolution needs an axis"))?;
    let x = around.x * own.cos() + around.y * own.sin();
    let plane = Frame { origin: around.origin, x, y: around.z, z: x.cross(around.z) };
    let axis = Frame::around(step.axis.origin, up).ok_or_else(|| Error::argument("a revolution needs an axis"))?;
    let full = high - low > TAU - 1e-9;
    let mut sides: Vec<Vec<Side>> = Vec::new();
    for border in &borders {
        let side = |(_, piece): &(_, Segment)| Side::new(piece, &plane, &axis, [low, high]);
        sides.push(border.iter().map(side).collect());
    }
    let Some(first) = sides.iter().flatten().next() else {
        return Err(Error::refused("a revolution needs an outline"));
    };
    if sides.iter().flatten().any(|side| side.rows.len() < 2 || side.columns.len() < 2) {
        return Err(Error::refused("a piece of the outline is too small or too large to be revolved"));
    }
    let mut quarters = first.surface.knots_u.clone();
    quarters.dedup();
    let columns = finest(sides.iter().flatten().map(|side| side.columns.as_slice()), &quarters);

    let mut mesh = Mesh::default();
    let mut rims: Vec<[Vec<u32>; 2]> = Vec::new();
    for border in &sides {
        let numbers: Vec<u32> = border.iter().map(|side| shapes.number(side.exact.clone())).collect();
        let points = |piece: &Segment| [piece.start_point(), piece.end_point()];
        let (begin, end) = (points(&border[0].piece)[0], points(&border[border.len() - 1].piece)[1]);
        let closed = (end - begin).length() <= SAME;
        // The places along the border, and the side on which the step behind each of them lies
        let mut places: Vec<(usize, f64)> = Vec::new();
        for (i, side) in border.iter().enumerate() {
            places.extend(side.rows[..side.rows.len() - 1].iter().map(|&v| (i, v)));
        }
        if !closed {
            let last = border.len() - 1;
            places.push((last, border[last].rows[border[last].rows.len() - 1]));
        }
        let mut grid: Vec<Vec<u32>> = vec![Vec::new(); columns.len()];
        for &(side, v) in &places {
            let on_axis = distance(&axis, border[side].surface.point(columns[0], v)) <= SAME;
            for (k, column) in grid.iter_mut().enumerate() {
                let known = if k == 0 {
                    None
                } else if on_axis || full && k + 1 == columns.len() {
                    Some(mesh.points.len() as u32 - if on_axis { 1 } else { k as u32 })
                } else {
                    None
                };
                column.push(known.unwrap_or_else(|| {
                    mesh.points.push(border[side].surface.point(columns[k], v));
                    mesh.points.len() as u32 - 1
                }));
            }
        }
        rims.push([grid[0].clone(), grid[columns.len() - 1].clone()]);
        if closed {
            grid.iter_mut().for_each(|column| column.push(column[0]));
        }
        for pair in grid.windows(2) {
            weave(&mut mesh, [&pair[0], &pair[1]], |level| numbers[places[level].0]);
        }
        // Between free faces nobody finds a border quickly, and where two faces touch nobody finds it at all
        let count = border.len();
        for (i, side) in border.iter().enumerate().filter(|(i, _)| closed || i + 1 < count) {
            let (corner, next) = (side.end(), (i + 1) % count);
            if let Some(circle) = circle(&axis, corner, [low, high]) {
                store(shapes, [numbers[i], numbers[next]], circle);
            }
        }
    }
    if step.solid && !full {
        for (end, angle) in [low, high].into_iter().enumerate() {
            let place = turned_by(&plane, &step.axis, angle)?;
            let surface = shapes.number(Surface::Plane { frame: place });
            close(&mut mesh, &place, rims.iter().map(|rim| &rim[end]), end == 1, surface)?;
        }
    }
    finished(mesh, step.solid)
}

/// One piece of the outline and what it leaves behind.
struct Side {
    /// In the plane of the outline before it is turned.
    piece: Segment,
    /// v runs along the piece, u is the angle.
    surface: SplineSurface,
    /// The same, or the simple surface that it is.
    exact: Surface,
    columns: Vec<f64>,
    rows: Vec<f64>,
}

impl Side {
    fn new(piece: &Segment, plane: &Frame, axis: &Frame, [low, high]: [f64; 2]) -> Side {
        let mut curve = piece.to_spline();
        curve.points.iter_mut().for_each(|point| *point = plane.point(*point));
        let surface = SplineSurface::revolved(&curve, axis, low, high);
        let (columns, mut rows) = surface.facets(DISTANCE);
        let simple = simple(piece, plane, axis);
        if !matches!(simple, None | Some(Surface::Sphere { .. })) {
            // Its lines along the piece are straight and lie on it
            rows = vec![rows[0], rows[rows.len() - 1]];
        }
        let exact = simple.unwrap_or_else(|| Surface::Spline(Arc::new(surface.clone())));
        Side { piece: piece.clone(), surface, exact, columns, rows }
    }

    /// Where the piece ends, before it is turned to the start.
    fn end(&self) -> Vec3 {
        self.surface.line_at_v(self.rows[self.rows.len() - 1]).points[0]
    }
}

/// The plane, cylinder, cone or sphere that a piece leaves behind.
fn simple(piece: &Segment, plane: &Frame, axis: &Frame) -> Option<Surface> {
    match &piece.curve {
        Curve::Line { .. } => {
            let ends = [piece.start_point(), piece.end_point()].map(|p| plane.point(p));
            let way = (ends[1] - ends[0]).unit()?;
            let middle = |p: Vec3| axis.origin + axis.z * (p - axis.origin).dot(axis.z);
            let middles = ends.map(middle);
            if way.dot(axis.z).abs() <= NOTHING {
                return Some(Surface::Plane { frame: Frame { origin: middles[0], ..*axis } });
            }
            let across = way.cross(axis.z);
            // The line runs along the axis, or it meets it
            let meets = across.length() <= NOTHING
                || across.unit().is_some_and(|across| (ends[0] - axis.origin).dot(across).abs() <= NOTHING);
            let radii = ends.map(|p| distance(axis, p));
            if meets { round(axis, middles, radii) } else { None }
        }
        Curve::Circle { frame, radius } => {
            let origin = plane.point(frame.origin);
            let on_axis = distance(axis, origin) <= NOTHING;
            on_axis.then_some(Surface::Sphere { frame: Frame { origin, ..*axis }, radius: *radius })
        }
        _ => None,
    }
}

fn distance(axis: &Frame, p: Vec3) -> f64 {
    let out = p - axis.origin;
    (out - axis.z * out.dot(axis.z)).length()
}

/// The way of a point that lies at the start of the turn. None on the axis.
fn circle(axis: &Frame, start: Vec3, [low, high]: [f64; 2]) -> Option<Segment> {
    let origin = axis.origin + axis.z * (start - axis.origin).dot(axis.z);
    let radius = distance(axis, start);
    let frame = Frame::new(origin, axis.z, start - origin).filter(|_| radius > SAME)?;
    Some(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: high - low })
}

fn turned_by(place: &Frame, axis: &Axis, angle: f64) -> Result<Frame> {
    let matrix = turn(axis, angle)?;
    Ok(Frame {
        origin: matrix.point(place.origin),
        x: matrix.vector(place.x),
        y: matrix.vector(place.y),
        z: matrix.vector(place.z),
    })
}
