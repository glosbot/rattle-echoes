// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rests: flat places on a wall of any shape.

use super::bands::grown;
use super::fill::{Fill, ON, added, filled, pieces_at, raised, size, solid};
use body::measure::bounds;
use body::{Body, Shapes, contact, cut, intersect};
use geom::Frame;
use num::{Error, Result, Vec3};
use sketch::Border;

/// How far the tools reach beyond the body, in millimetres.
const BEYOND: f64 = 1.0;

/// A flat place with an outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Rest<'a> {
    /// The plane of the flat place; its normal leads out of the body.
    pub place: Frame,
    /// The borders of one area in the coordinates of `place`, the outer one counter-clockwise and holes clockwise.
    pub borders: &'a [Border],
    /// None fills everything below the plane down to the body. For a hollow housing it is the thickness of the wall in
    /// millimetres: the flat place becomes a plate, and walls of the same thickness join it to the wall of the housing, outwards
    /// where it lies above that wall and inwards where it is sunk into it.
    pub wall: Option<f64>,
}

/// The body with a rest. What stands above the plane within the outline is cleared, as far as it hangs together with
/// the plane.
///
/// With a wall, the old wall is taken away above and below the plate, so that everything stays equally thick; what stands
/// inside of the housing below the rest goes with it as far as it hangs together. The body has to be hollow there: in a full
/// one the rest would dig a hole to its other side.
///
/// Refused: a rest that reaches beyond the body, or changes nothing, or below which a rib or a post joins the wall to the one
/// across. Missing with a wall: borders with ellipses and splines, and an arc at a sharp corner.
pub fn rest(shapes: &mut Shapes, body: &Body, rest: &Rest) -> Result<Body> {
    solid("rest", body)?;
    let place = rest.place;
    if rest.wall.is_some_and(|wall| !wall.is_finite()) {
        return Err(Error::argument("the wall of a rest has no thickness"));
    }
    let own = bounds(&body.mesh, &place)?;
    let (low, high) = (own.min.z.min(-rest.wall.unwrap_or(0.0)) - BEYOND, own.max.z.max(0.0) + BEYOND);
    let height = |p: Vec3| place.local(p).z;
    let level = |z: f64| move |p: Vec3| (place.local(p).z - z).abs() <= ON;

    let column = raised(shapes, &place, rest.borders, [0.0, high], [0.0; 2])?;
    let cleared = pieces_at(&intersect(shapes, body, &column)?, level(0.0))?;
    let Some(wall) = rest.wall else {
        let whole = raised(shapes, &place, rest.borders, [low, 0.0], [0.0; 2])?;
        let open = |p: Vec3| (height(p) <= low + ON).then_some("everywhere below it");
        let fill =
            Fill { what: "rest", given: vec![whole.clone()], whole: vec![whole], begins: &level(0.0), open: &open };
        let parts = filled(shapes, body, &fill)?;
        return finished(shapes, body, &cleared, &parts);
    };

    size("the wall of a rest", wall)?;
    let inner = grown(rest.borders, -wall)?;
    if inner.is_empty() {
        return Err(Error::refused(format!("a rest with walls of {wall} mm has no room inside them")));
    }
    let wider = grown(rest.borders, wall)?;
    let all = |areas: &[area2d::Area]| areas.iter().flat_map(|area| area.borders.clone()).collect::<Vec<Border>>();
    let mut tools = |areas: &[area2d::Area], levels: [f64; 2]| -> Result<Vec<Body>> {
        areas.iter().map(|area| raised(shapes, &place, &area.borders, levels, [0.0; 2])).collect()
    };
    let ring = area2d::cut(rest.borders, &all(&inner))?;
    let around = area2d::cut(&all(&wider), rest.borders)?;
    let (through, skirts) = (tools(&ring, [low, high])?, tools(&ring, [low, 0.0])?);
    let (collars, below) = (tools(&around, [-wall, high])?, tools(&inner, [low, -wall])?);
    let columns = tools(&inner, [low, high])?;
    let plate = raised(shapes, &place, rest.borders, [-wall, 0.0], [0.0; 2])?;
    let reaches = |piece: &Body, end: f64| piece.mesh.points.iter().any(|p| (height(*p) - end).abs() <= ON);
    let empty = |body: &Body| body.mesh.triangles.is_empty();
    // The air outside: what leads up and away from the body
    let outside = |tools: &[Body]| -> Result<Vec<Body>> {
        let mut found = Vec::new();
        for tool in tools {
            found.extend(pieces_at(&cut(shapes, tool, &[body])?, level(high))?);
        }
        Ok(found)
    };
    let is_in = |piece: &Body, all: &[Body]| -> Result<bool> {
        for one in all {
            if !empty(&intersect(shapes, piece, one)?) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    let touches = |piece: &Body, all: &[&Body]| -> Result<bool> {
        for one in all {
            if !empty(&contact(shapes, piece, one)?) {
                return Ok(true);
            }
        }
        Ok(false)
    };

    let mut open = outside(&through)?;
    if open.iter().any(|gap| reaches(gap, low)) {
        return Err(Error::refused("the rest reaches beyond the body"));
    }
    // Walls from the plate to the housing: out of it, and into it
    let mut parts = vec![plate];
    for tool in &skirts {
        for piece in pieces_at(&cut(shapes, tool, &[body])?, level(0.0))? {
            if is_in(&piece, &open)? {
                parts.push(piece);
            }
        }
    }
    for tool in &collars {
        let free = pieces_at(&cut(shapes, tool, &[body])?, level(-wall))?;
        parts.extend(free.into_iter().filter(|piece| !reaches(piece, high)));
    }
    // The wall that covers the rest, with the air between them
    let mut gone = cleared;
    let air = pieces_at(&cut(shapes, &column, &[body])?, level(0.0))?;
    let closed: Vec<&Body> = air.iter().filter(|piece| !reaches(piece, high)).collect();
    for piece in pieces_at(&intersect(shapes, body, &column)?, |_| true)? {
        if !reaches(&piece, 0.0) && touches(&piece, &closed)? {
            gone.push(piece);
        }
    }
    // The old wall below the plate, whether it touches the plate or there is outside air between them
    open = outside(&columns)?;
    for tool in &below {
        let mut air: [Vec<Body>; 3] = Default::default();
        for piece in pieces_at(&cut(shapes, tool, &[body])?, |_| true)? {
            let kind = if is_in(&piece, &open)? { 0 } else { 1 + usize::from(reaches(&piece, low)) };
            air[kind].push(piece);
        }
        let [above, inside, under] = air.each_ref().map(|air| air.iter().collect::<Vec<_>>());
        for piece in pieces_at(&intersect(shapes, body, tool)?, |_| true)? {
            if !reaches(&piece, -wall) && !touches(&piece, &above)? {
                continue;
            }
            if touches(&piece, &inside)? && touches(&piece, &under)? {
                let text =
                    "below the rest something joins the wall of the housing to the one across, and would go with it";
                return Err(Error::refused(text));
            }
            gone.push(piece);
        }
    }
    finished(shapes, body, &gone, &parts)
}

fn finished(shapes: &Shapes, body: &Body, gone: &[Body], parts: &[Body]) -> Result<Body> {
    if gone.is_empty() && parts.is_empty() {
        return Err(Error::refused("the rest changes nothing"));
    }
    let left = if gone.is_empty() { body.clone() } else { cut(shapes, body, &gone.iter().collect::<Vec<_>>())? };
    if left.mesh.triangles.is_empty() {
        return Err(Error::refused("the rest leaves nothing of the body"));
    }
    if parts.is_empty() { Ok(left) } else { added(shapes, &left, "rest", parts) }
}
