// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Webs: a net of ribs across a hollow.

use super::bands::{bands, checked, heading};
use super::fill::{Fill, ON, added, filled, lean, raised, size, solid};
use crate::extrude::straight;
use body::measure::bounds;
use body::{Body, Shapes};
use geom::{Frame, Segment};
use num::{Error, Result, Vec3};

/// How far the tool reaches beyond the body, in millimetres.
const BEYOND: f64 = 1.0;

/// A net of ribs that stand square to the plane of their lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Web<'a> {
    /// The plane of the upper edges. The ribs go against its normal.
    pub place: Frame,
    /// The middles of the ribs: lines and arcs in the coordinates of `place`, in any order. They may cross and end on
    /// each other.
    pub lines: &'a [(u32, Segment)],
    /// Of each rib in the plane of the lines, in millimetres.
    pub thickness: f64,
    /// How high the ribs are, in millimetres; they end sooner where they meet the body. None goes down to the body
    /// everywhere.
    pub depth: Option<f64>,
    /// How far each side of a rib leans, as an angle in radians: the ribs become thicker on the way down.
    pub draft: f64,
    /// Ends that meet no other line go on straight until they are inside the body.
    pub extend: bool,
}

/// The body with a web in one of its hollows.
///
/// Material fills everything between the lines and the body below, but only where it begins at one of the given lines:
/// outside of a wall at which the lines end nothing appears. Where ribs meet, their outer sides go on to a sharp corner.
/// Refused: ribs that miss the body below or beside them or do not touch it, and lines that meet at an angle of less
/// than about 12 degrees and leave the rest of the turn empty. Missing: ellipses and splines, and a corner
/// beside an arc.
pub fn web(shapes: &mut Shapes, body: &Body, web: &Web) -> Result<Body> {
    solid("web", body)?;
    let (half, draft) = (size("the thickness of a web", web.thickness)? / 2.0, lean("the draft of a web", web.draft)?);
    let depth = web.depth.map(|depth| size("the depth of a web", depth)).transpose()?;
    let net = checked(web.lines)?;
    let own = bounds(&body.mesh, &web.place)?;
    let far = net.iter().map(|piece| piece.length() + (piece.start_point() - own.middle()).length());
    let room = own.size().length() + BEYOND + web.thickness + far.fold(0.0, f64::max);
    if !room.is_finite() {
        return Err(Error::argument("a web without numbers"));
    }
    if depth.is_none() && own.min.z >= -crate::outline::SAME {
        return Err(Error::refused("the web lies below the body"));
    }

    // The ends that meet nothing, with their way out
    let mut free = Vec::new();
    if web.extend {
        for (i, piece) in net.iter().enumerate() {
            for (at_end, p) in [(false, piece.start_point()), (true, piece.end_point())] {
                let meets = |other: &Segment| (other.curve.point(other.nearest(p)) - p).length() <= 1e-5;
                let closed = (piece.start_point() - piece.end_point()).length() <= 1e-5;
                if !closed && !net.iter().enumerate().any(|(j, other)| j != i && meets(other)) {
                    free.push((p, heading(piece, at_end)? * if at_end { 1.0 } else { -1.0 }));
                }
            }
        }
    }
    let mut longer = net.clone();
    for (p, way) in &free {
        longer.push(straight([*p, *p + *way * room])?);
    }
    let low = -depth.unwrap_or(BEYOND - own.min.z);
    let mut push = |net: &[Segment]| -> Result<Vec<Body>> {
        let areas = area2d::join(&bands(net, half)?)?;
        areas.iter().map(|area| raised(shapes, &web.place, &area.borders, [low, 0.0], [draft, 0.0])).collect()
    };
    let (whole, given) = (push(&longer)?, push(&net)?);
    let local = |p: Vec3| web.place.local(p);
    let open = |p: Vec3| {
        let p = local(p);
        if free.iter().any(|(end, way)| (Vec3 { z: 0.0, ..p } - *end).dot(*way) >= room - ON) {
            Some("beside the ends of its lines")
        } else if depth.is_none() && p.z <= low + ON {
            Some("below")
        } else {
            None
        }
    };
    let fill = Fill { what: "web", whole, given, begins: &|p| local(p).z >= -ON, open: &open };
    let parts = filled(shapes, body, &fill)?;
    added(shapes, body, "web", &parts)
}
