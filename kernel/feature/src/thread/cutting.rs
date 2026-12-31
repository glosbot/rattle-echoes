// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Threads as bodies: cut into a body, and as a rod.

use super::profile::Profile;
use super::screw::{ring, screw};
use super::size::{Shape, Side, Size};
use crate::checks::{sized, sound_place};
use crate::outline::SAME;
use crate::primitive::{End, cone};
use body::{Body, Shapes};
use geom::{Curve, Frame, Surface};
use num::{Error, Result, Vec3};

/// A thread at its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Thread {
    /// The z axis is that of the thread and runs into it: from the free end of a bolt to its head, from the opening of a
    /// hole to its ground. The middle of the first ridge of a bolt, or of the first groove of a nut, passes the x axis
    /// in the plane of x and y, where a tapered thread has the diameters of its shape.
    pub axis: Frame,
    /// Pitch, starts, flanks and cone.
    pub size: Size,
    /// Whether it lies on a pin or in a hole.
    pub side: Side,
    /// The diameters that are made: those of the size, or others within its limits (`Size::made`).
    pub shape: Shape,
    /// A gap for printing, in millimetres: this side gives way by so much at its flanks, its crest and its root, at right
    /// angles to them in the plane through the axis. 0 for none.
    pub air: f64,
    /// A left-hand thread.
    pub left: bool,
    /// Where it begins and ends, as heights along the axis.
    pub ends: [f64; 2],
    /// How it begins and ends.
    pub finish: [Finish; 2],
}

/// How a thread ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finish {
    /// It runs out of the body there: the end of a pin, the opening of a hole. The cut goes on for one more pitch.
    Through,
    /// The groove stops at a wall across the axis.
    Wall,
    /// The groove gets shallower over this length in millimetres and vanishes at the end, as a die or a tap with a
    /// tapered lead leaves it: its ground lies on a cone, and the flanks stay as they are.
    RunOut(f64),
}

/// More starts than any screw has.
const MOST_STARTS: u32 = 100;

impl Thread {
    /// A right-hand thread without tolerance and gap that runs out of the body at its beginning and stops at a wall.
    pub fn new(axis: Frame, size: Size, side: Side, length: f64) -> Result<Thread> {
        let shape = size.shape(side)?;
        let finish = [Finish::Through, Finish::Wall];
        Ok(Thread { axis, size, side, shape, air: 0.0, left: false, ends: [0.0, length], finish })
    }

    /// The diameter that a pin or a hole needs so that its wall becomes the crest of this thread, at the height 0.
    pub fn crest_diameter(&self) -> Result<f64> {
        let profile = Profile::new(&self.size, self.side, &self.shape, self.air, 0.0)?;
        Ok(2.0 * profile.radii[if self.side == Side::Outside { 0 } else { 1 }])
    }

    pub(super) fn check(&self) -> Result<()> {
        sound_place("a thread", &self.axis)?;
        let [from, to] = self.ends;
        if !(from.is_finite() && to.is_finite() && to - from > SAME) {
            return Err(Error::refused(format!("a thread from {from} to {to} mm")));
        }
        let outs = self.finish.map(|finish| if let Finish::RunOut(length) = finish { length } else { 0.0 });
        if outs.iter().any(|length| !(length.is_finite() && *length >= 0.0)) || outs[0] + outs[1] > to - from {
            return Err(Error::refused("the run-outs of a thread are longer than the thread"));
        }
        if self.finish.iter().any(|finish| matches!(finish, Finish::RunOut(length) if *length <= SAME)) {
            return Err(Error::refused("a run-out without a length: a wall is meant"));
        }
        sized(
            "a thread",
            &[self.ends[0], self.ends[1], self.air, self.shape.major, self.shape.minor, self.shape.pitch],
        )?;
        sized("a thread", &[self.size.pitch, self.size.ridge, self.size.taper])?;
        if self.size.starts > MOST_STARTS {
            return Err(Error::argument(format!("a thread with {} starts", self.size.starts)));
        }
        Ok(())
    }
}

/// The wall of a body that a thread is cut into: distance from the axis at the height 0, and what it grows by.
#[derive(Clone, Copy)]
pub(super) struct Wall {
    radius: f64,
    grows: f64,
    /// The heights between which the body has it.
    ends: [f64; 2],
}

impl Wall {
    pub fn at(&self, height: f64) -> f64 {
        self.radius + self.grows * height
    }
}

/// Cuts the thread into a pin or into a hole of the body, which lies around the axis. Where the wall of the pin has the
/// diameter of the crest it stays as it is; a thicker pin is turned down to it, and a narrower hole is bored up. Without a
/// hole one is made. Refused: a pin that is thinner than the crest or a hole that is wider, because the thread would not
/// be whole.
pub fn cut(shapes: &mut Shapes, body: &Body, thread: &Thread) -> Result<Body> {
    thread.check()?;
    let outside = thread.side == Side::Outside;
    let plain = Profile::new(&thread.size, thread.side, &thread.shape, thread.air, 0.0)?;
    let tip = Wall { radius: plain.radii[usize::from(!outside)], grows: plain.grows, ends: thread.ends };
    let wall = wall(shapes, body, thread)?;
    if outside && wall.is_none() {
        return Err(Error::refused(format!("{}: the body has no round pin around this axis there", thread.size.name)));
    }
    let hole_or_pin = wall.is_some();
    let wall = wall.unwrap_or(tip);
    for height in thread.ends {
        let over = (wall.at(height) - tip.at(height)) * if outside { 1.0 } else { -1.0 };
        if over < -SAME {
            let what = if outside { "a pin" } else { "a hole" };
            let (has, needs) = (2.0 * wall.at(height), 2.0 * tip.at(height));
            let text =
                format!("{}: {what} with a diameter of {has} mm, and the thread needs {needs} mm", thread.size.name);
            return Err(Error::refused(text));
        }
    }
    // Where the wall is the crest, the flanks go on beyond it and the crest is not touched
    let flush = thread.ends.iter().all(|height| (wall.at(*height) - tip.at(*height)).abs() <= SAME);
    let beyond = plain.beyond(outside, thread.size.pitch, thread.size.flanks);
    let kept = hole_or_pin && flush && beyond > 0.0;
    let profile =
        if kept { Profile::new(&thread.size, thread.side, &thread.shape, thread.air, beyond)? } else { plain.clone() };
    // A round crest touches the wall along a line, and one that lies just below it would leave a skin as thin as the facets
    // are exact. So the body gets a sleeve on its wall there first, and the tool goes through that
    let near = thread.ends.iter().any(|height| (wall.at(*height) - tip.at(*height)).abs() < thread.size.pitch / 4.0);
    let ends = reach(thread, outside || hole_or_pin && flush);
    let (solid, rows) = screw(shapes, &thread.axis, &profile, thread.left, ends)?;
    let sleeved = if hole_or_pin && !kept && near { sleeve(shapes, body, thread, &wall, rows)? } else { None };
    let body = sleeved.as_ref().unwrap_or(body);
    let tool = tool(
        shapes,
        thread,
        (&profile, &solid, rows),
        ends,
        [wall, tip],
        if kept { beyond / 2.0 } else { thread.size.pitch / 4.0 },
    )?;
    body::cut(shapes, body, &[&tool])
}

/// The body with a sleeve an eighth of a pitch thick on its wall, between the ends of the thread. `None` when the wall has
/// no length there.
fn sleeve(shapes: &mut Shapes, body: &Body, thread: &Thread, wall: &Wall, rows: usize) -> Result<Option<Body>> {
    let heights = [wall.ends[0].max(thread.ends[0]), wall.ends[1].min(thread.ends[1])];
    if heights[1] - heights[0] <= SAME {
        return Ok(None);
    }
    let thick = thread.size.pitch / 8.0 * if thread.side == Side::Outside { 1.0 } else { -1.0 };
    let radii = [thick.min(0.0), thick.max(0.0)].map(|by| heights.map(|height| wall.at(height) + by));
    // Where the round crest comes to the wall, both have to be cut into facets at the same places: otherwise one would
    // stand out of the other by what the facets are beside their surfaces
    let ring = ring(shapes, &thread.axis, heights, radii, rows)?;
    Ok(Some(body::join(shapes, &[body, &ring])?))
}

/// Between which heights the tool goes. `past_wall` says that the cone of a run-out leaves the body at the wall: there the
/// tool goes on a little, or its end, the cone and the wall would all meet in one circle.
fn reach(thread: &Thread, past_wall: bool) -> [f64; 2] {
    let past = |end: usize| match thread.finish[end] {
        Finish::Through => thread.size.pitch,
        Finish::RunOut(length) if past_wall => 0.04 * length,
        _ => 0.0,
    };
    [thread.ends[0] - past(0), thread.ends[1] + past(1)]
}

/// What is taken away.
fn tool(
    shapes: &mut Shapes,
    thread: &Thread,
    (profile, solid, rows): (&Profile, &Body, usize),
    ends: [f64; 2],
    [wall, tip]: [Wall; 2],
    margin: f64,
) -> Result<Body> {
    let outside = thread.side == Side::Outside;
    let pitch = thread.size.pitch;
    // The ground of the grooves
    let ground = Wall { radius: profile.radii[usize::from(outside)], grows: profile.grows, ends };
    let round = |shapes: &mut Shapes, heights: [f64; 2], radii: [f64; 2]| -> Result<Body> {
        if radii.iter().any(|radius| *radius <= SAME) {
            return Err(Error::refused(format!("{}: the thread reaches its axis", thread.size.name)));
        }
        let end = |i: usize| End { centre: thread.axis.point(Vec3::Z * heights[i]), radius: radii[i] };
        cone(shapes, end(0), end(1))
    };
    // What the cone of a run-out gives back to the body: on it the ground leaves the depth at one height and meets the wall
    // at another. The edges of the grooves climb hardly steeper than its circles run. With other facets than the screw it
    // would meet them several times instead of once, and leave shreds of a face there
    let lead = |shapes: &mut Shapes, end: usize, length: f64| -> Result<Body> {
        let last = thread.ends[end];
        let inner = last + if end == 0 { length } else { -length };
        let (deep, flush) = (ground.at(inner), if outside { wall.at(last) } else { tip.at(last) });
        let slope = (flush - deep) / (last - inner);
        let past = |height: f64| deep + slope * (height - inner);
        let mut heights = [inner - 0.05 * (last - inner), last + 0.05 * (last - inner)];
        if end == 0 {
            heights.reverse();
        }
        let beside = if outside {
            heights.map(|height| (ground.at(height) / 2.0).min(past(height) / 2.0))
        } else {
            heights.map(|height| ground.at(height) + 2.0 * pitch)
        };
        let cone = heights.map(past);
        ring(shapes, &thread.axis, heights, if outside { [beside, cone] } else { [cone, beside] }, rows)
    };
    if outside {
        let out = ends.map(|height| wall.at(height).max(tip.at(height)) + margin);
        let blank = round(shapes, ends, out)?;
        let tool = body::cut(shapes, &blank, &[solid])?;
        return run_out(shapes, thread, tool, lead);
    }
    let out = ends.map(|height| ground.at(height) + pitch);
    let blank = round(shapes, ends, out)?;
    let tool = body::intersect(shapes, solid, &blank)?;
    run_out(shapes, thread, tool, lead)
}

/// The tool without what the cones of the run-outs give back.
fn run_out(
    shapes: &mut Shapes,
    thread: &Thread,
    mut tool: Body,
    lead: impl Fn(&mut Shapes, usize, f64) -> Result<Body>,
) -> Result<Body> {
    for (end, finish) in thread.finish.iter().enumerate() {
        if let Finish::RunOut(length) = *finish {
            let lead = lead(shapes, end, length)?;
            tool = body::cut(shapes, &tool, &[&lead])?;
        }
    }
    Ok(tool)
}

/// The round wall of the body around the axis of the thread, between its ends: the outermost one of a pin, the
/// innermost one of a hole.
pub(super) fn wall(shapes: &Shapes, body: &Body, thread: &Thread) -> Result<Option<Wall>> {
    let outside = thread.side == Side::Outside;
    let axis = &thread.axis;
    let middle = (thread.ends[0] + thread.ends[1]) / 2.0;
    let mut best: Option<Wall> = None;
    let mut known: Vec<Option<Option<Wall>>> = vec![None; shapes.surfaces.len()];
    for (triangle, surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        let place = known.get_mut(*surface as usize);
        let place = place.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?;
        let Some(wall) = *place.get_or_insert_with(|| around(&shapes.surfaces[*surface as usize], axis)) else {
            continue;
        };
        let corners = triangle.map(|corner| axis.local(body.mesh.points[corner as usize]));
        let heights = corners.map(|p| p.z);
        let low = heights.iter().copied().fold(f64::INFINITY, f64::min);
        let high = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if low.max(thread.ends[0]) + SAME >= high.min(thread.ends[1]) {
            continue;
        }
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        let out = Vec3::new(corners[0].x, corners[0].y, 0.0);
        if (normal.dot(out) > 0.0) != outside {
            continue;
        }
        let better = |old: &Wall| {
            let over = wall.at(middle) - old.at(middle);
            if over.abs() <= SAME { None } else { Some((over > 0.0) == outside) }
        };
        match best.as_mut().map(|old| (better(old), old)) {
            Some((None, old)) => old.ends = [old.ends[0].min(low), old.ends[1].max(high)],
            Some((Some(false), _)) => (),
            _ => best = Some(Wall { ends: [low, high], ..wall }),
        }
    }
    Ok(best)
}

/// A cylinder or cone around an axis.
fn around(surface: &Surface, axis: &Frame) -> Option<Wall> {
    let (frame, radius, slope) = match surface {
        Surface::Cylinder { frame, radius } => (frame, *radius, 0.0),
        Surface::Cone { frame, radius, half_angle } => (frame, *radius, half_angle.tan()),
        _ => return None,
    };
    let (origin, along) = (axis.local(frame.origin), frame.z.dot(axis.z));
    if frame.z.cross(axis.z).length() > 1e-9 || origin.x.hypot(origin.y) > SAME {
        return None;
    }
    let grows = slope * along.signum();
    Some(Wall { radius: radius - grows * origin.z, grows, ends: [f64::INFINITY, f64::NEG_INFINITY] })
}

/// A rod that is thread from end to end, with both ends cut flat, or the same shape as a tool for a hole. `chamfers`
/// are how far both ends are cut at 45 degrees below the crest, in millimetres; 0 for none. `Thread::finish` plays no
/// part.
pub fn rod(shapes: &mut Shapes, thread: &Thread, chamfers: [f64; 2]) -> Result<Body> {
    thread.check()?;
    let profile = Profile::new(&thread.size, thread.side, &thread.shape, thread.air, 0.0)?;
    let (solid, rows) = screw(shapes, &thread.axis, &profile, thread.left, thread.ends)?;
    let [from, to] = thread.ends;
    let crest = |height: f64| profile.radii[0] + profile.grows * height;
    let wide = crest(from).max(crest(to)) + thread.size.pitch;
    let end = |height: f64, radius: f64| End { centre: thread.axis.point(Vec3::Z * height), radius };
    let mut body = {
        let blank = cone(shapes, end(from, wide), end(to, wide))?;
        body::intersect(shapes, &solid, &blank)?
    };
    for (height, into, chamfer) in [(from, 1.0, chamfers[0]), (to, -1.0, chamfers[1])] {
        if !(chamfer.is_finite() && chamfer >= 0.0 && chamfer < crest(height) - SAME) {
            return Err(Error::refused(format!("a chamfer of {chamfer} mm at the end of a thread")));
        }
        if chamfer > 0.0 {
            // With the facets of the screw, as the cone of a run-out has them
            let mut stops = [-chamfer.min(crest(height) - chamfer) / 8.0, chamfer + thread.size.pitch / 2.0];
            if into < 0.0 {
                stops.reverse();
            }
            let cone = stops.map(|stop| crest(height) - chamfer + stop);
            let outer = [wide + chamfer + thread.size.pitch; 2];
            let ring = ring(shapes, &thread.axis, stops.map(|stop| height + into * stop), [cone, outer], rows)?;
            body = body::cut(shapes, &body, &[&ring])?;
        }
    }
    Ok(body)
}

impl Profile {
    /// How far the flanks can go on beyond a flat crest before two of them meet: half of that, and at most a quarter of
    /// the pitch. 0 when the crest is not flat.
    fn beyond(&self, outside: bool, pitch: f64, flanks: [f64; 2]) -> f64 {
        let tip = self.radii[usize::from(!outside)];
        let level = |p: Vec3| (p.x - self.grows * p.y - tip).abs() <= SAME;
        let flat = self.pieces.iter().enumerate().find(|(i, piece)| {
            let round = |i: usize| matches!(self.pieces[i % self.pieces.len()].curve, Curve::Circle { .. });
            matches!(piece.curve, Curve::Line { .. })
                && level(piece.start_point())
                && level(piece.end_point())
                && !round(i + 1)
                && !round(i + self.pieces.len() - 1)
        });
        let wide = flat.map_or(0.0, |(_, piece)| piece.end);
        let closing = flanks[0].tan() + flanks[1].tan();
        if wide < 0.01 * pitch { 0.0 } else { (0.5 * wide / closing.max(1e-9)).min(0.25 * pitch) }
    }
}
