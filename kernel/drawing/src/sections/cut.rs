// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The tools that cut bodies for a section, and the faces that the cut leaves.

use super::Cut;
use crate::cropped::Along;
use crate::hatch;
use crate::ink::line;
use crate::view::View;
use area2d::Area;
use body::{Body, Shapes, cut, join, section};
use feature::{Axis, Extrude, extrude, moved, turn};
use geom::{Frame, Segment, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::FRAC_PI_2;

/// The faces that a cut leaves on one body at one depth.
#[derive(Clone, Debug, PartialEq)]
pub struct CutFace {
    /// The number of the body in the list that was given.
    pub body: usize,
    /// Which plane of a stepped cut, counted from 0 along x or y; 0 for other cuts.
    pub step: usize,
    /// The areas with their holes, in the x and y of the view. Each piece of a border carries the number of its surface.
    pub areas: Vec<Area>,
}

/// Where lines of a cut lie that are no edges of the view.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Where {
    /// On the line at this x (`Along::X`) or y: a jog of a stepped cut.
    Straight(Along, f64),
    /// On the outline of a broken-out place.
    Outline(Vec<Segment>),
}

/// A face of the tool that stands square to the view: its edges leave no line there.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub(super) at: Where,
    pub(super) surfaces: Vec<u32>,
}

/// What is left of the bodies after a cut.
#[derive(Clone, Debug)]
pub struct Cutting {
    /// The bodies after the cut, in the order given. Those that stay whole are unchanged.
    pub bodies: Vec<Body>,
    /// The cut faces, by body and step.
    pub faces: Vec<CutFace>,
    pub(super) steps: Vec<Step>,
}

/// The bodies of a cut as the view sees them: how far their points reach from the origin of the view.
struct Space {
    place: Frame,
    /// Larger than any coordinate of a point in the view.
    far: f64,
}

impl Space {
    fn new(bodies: &[&Body], view: &View) -> Space {
        let points = bodies.iter().flat_map(|b| b.mesh.points.iter());
        let reach = points.map(|&p| {
            let q = view.place.local(p);
            q.x.abs().max(q.y.abs()).max(q.z.abs())
        });
        Space { place: view.place, far: 2.0 * reach.fold(0.0, f64::max) + 100.0 }
    }

    /// The highest z of a body in the view.
    fn top(&self, body: &Body) -> f64 {
        body.mesh.points.iter().map(|&p| self.place.local(p).z).fold(f64::NEG_INFINITY, f64::max)
    }

    /// The frame for a section at a depth: its x and y are those of the view.
    fn at(&self, depth: f64) -> Frame {
        Frame { origin: self.place.point(Vec3::Z * depth), ..self.place }
    }

    /// A tool: the polygon of places (u, z) pushed far along the other axis of the view.
    fn prism(&self, shapes: &mut Shapes, along: Along, profile: &[Vec2]) -> Result<Body> {
        let Frame { origin, x, y, z } = self.place;
        let place = match along {
            // u is the x of the view, the frame pushes along -y
            Along::X => Frame { origin, x, y: z, z: -y },
            // u is the y of the view, the frame pushes along x
            Along::Y => Frame { origin, x: y, y: z, z: x },
        };
        let points = profile;
        let border: Vec<(u32, Segment)> = (0..points.len())
            .filter_map(|i| line(points[i], points[(i + 1) % points.len()]).map(|s| (i as u32, s)))
            .collect();
        let step =
            Extrude { place, borders: &[border], start: -self.far, end: self.far, taper: [0.0, 0.0], solid: true };
        extrude(shapes, &step)
    }

    /// The numbers of the faces of a tool that stand square to the u axis at `at`.
    fn jogs(&self, shapes: &Shapes, tool: &Body, along: Along, at: f64) -> Vec<u32> {
        let axis = match along {
            Along::X => self.place.x,
            Along::Y => self.place.y,
        };
        let mut found: Vec<u32> = tool.mesh.surfaces.clone();
        found.sort_unstable();
        found.dedup();
        found.retain(|&n| match &shapes.surfaces[n as usize] {
            Surface::Plane { frame } => {
                frame.z.cross(axis).length() < 1e-9 && ((frame.origin - self.place.origin).dot(axis) - at).abs() < 1e-6
            }
            _ => false,
        });
        found
    }

    /// Cuts a body by planes at depths that jog along `along`. `None` is a stretch that is not cut.
    fn stepped(
        &self,
        shapes: &mut Shapes,
        body: &Body,
        along: Along,
        jogs: &[f64],
        depths: &[Option<f64>],
    ) -> Result<(Body, Vec<Step>)> {
        let mut tools = Vec::new();
        let mut start = 0;
        while start < depths.len() {
            if depths[start].is_none() {
                start += 1;
                continue;
            }
            let end = (start..depths.len()).find(|&i| depths[i].is_none()).unwrap_or(depths.len());
            let edge = |i: usize| if i == 0 { -self.far } else { jogs.get(i - 1).copied().unwrap_or(self.far) };
            let mut profile = Vec::new();
            for i in start..end {
                let depth = depths[i].expect("this run is cut");
                profile.extend([Vec2::new(edge(i), depth), Vec2::new(edge(i + 1), depth)]);
            }
            profile.extend([Vec2::new(edge(end), self.far), Vec2::new(edge(start), self.far)]);
            tools.push(self.prism(shapes, along, &profile)?);
            start = end;
        }
        let steps = jogs
            .iter()
            .map(|&at| {
                let surfaces = tools.iter().flat_map(|t| self.jogs(shapes, t, along, at)).collect();
                Step { at: Where::Straight(along, at), surfaces }
            })
            .collect();
        let refs: Vec<&Body> = tools.iter().collect();
        let left = if refs.is_empty() { body.clone() } else { cut(shapes, body, &refs)? };
        Ok((left, steps))
    }

    /// The areas that the plane at `depth` cuts out of a body, kept inside of a box of the view (x and y from, to).
    fn areas(&self, shapes: &Shapes, body: &Body, depth: f64, keep: Option<&[(u32, Segment)]>) -> Result<Vec<Area>> {
        // A plane above the body, or only touching its top, cuts nothing
        if self.top(body) <= depth + 1e-9 {
            return Ok(Vec::new());
        }
        let areas = section(shapes, body, &self.at(depth))?;
        match keep {
            None => Ok(areas),
            Some(keep) => {
                let loops: Vec<_> = areas.into_iter().flat_map(|a| a.borders).collect();
                if loops.is_empty() { Ok(Vec::new()) } else { area2d::common(&loops, &[keep.to_vec()]) }
            }
        }
    }

    /// The box of the view in which u lies from `from` to `to`.
    fn strip(&self, along: Along, from: f64, to: f64) -> Vec<(u32, Segment)> {
        let far = self.far;
        let corner = |u: f64, v: f64| match along {
            Along::X => Vec2::new(u, v),
            Along::Y => Vec2::new(v, u),
        };
        let mut c = [corner(from, -far), corner(to, -far), corner(to, far), corner(from, far)];
        if along == Along::Y {
            c.reverse();
        }
        (0..4).filter_map(|i| line(c[i], c[(i + 1) % 4]).map(|s| (0, s))).collect()
    }
}

fn check(view: &View, cut: &Cut, bodies: &[&Body], whole: &[usize]) -> Result<()> {
    view.check()?;
    if view.eye.is_some() {
        return Err(Error::argument("a section view is seen from far away"));
    }
    if bodies.is_empty() || whole.iter().any(|&i| i >= bodies.len()) {
        return Err(Error::argument("a section needs bodies, and whole ones are numbers of them"));
    }
    let good = match cut {
        Cut::Whole { depth } => depth.is_finite(),
        Cut::Half { middle, depth, .. } => middle.is_finite() && depth.is_finite(),
        Cut::Stepped { jogs, depths, .. } => {
            jogs.len() + 1 == depths.len()
                && !jogs.is_empty()
                && jogs.iter().chain(depths).all(|v| v.is_finite())
                && jogs.windows(2).all(|j| j[0] < j[1])
        }
        Cut::Turned { axis, depth, angle } => axis.is_finite() && depth.is_finite() && angle.abs() < FRAC_PI_2 - 1e-6,
        Cut::BrokenOut { outline, depth } => !outline.is_empty() && depth.is_finite(),
    };
    if good { Ok(()) } else { Err(Error::argument("the numbers of the cut do not make one")) }
}

/// Cuts the bodies, and finds the faces that the cut leaves. What is in front of the cut, as the view sees it, is taken
/// away; the bodies in `whole` stay as they are. Refused for surface bodies that are to be cut.
pub fn cut_faces(shapes: &mut Shapes, bodies: &[&Body], view: &View, how: &Cut, whole: &[usize]) -> Result<Cutting> {
    check(view, how, bodies, whole)?;
    let space = Space::new(bodies, view);
    let mut result = Cutting { bodies: Vec::new(), faces: Vec::new(), steps: Vec::new() };
    for (i, &body) in bodies.iter().enumerate() {
        if whole.contains(&i) {
            result.bodies.push(body.clone());
            continue;
        }
        if !body.solid {
            return Err(Error::refused("a surface body has no cut faces; give it as a whole one"));
        }
        let (left, faces, steps) = one(shapes, &space, body, how)?;
        result.bodies.push(left);
        result.faces.extend(faces.into_iter().filter(|f| !f.1.is_empty()).map(|(step, areas)| CutFace {
            body: i,
            step,
            areas,
        }));
        for step in steps {
            match result.steps.iter_mut().find(|s| s.at == step.at) {
                Some(known) => known.surfaces.extend(step.surfaces),
                None => result.steps.push(step),
            }
        }
    }
    Ok(result)
}

type Faces = Vec<(usize, Vec<Area>)>;

fn one(shapes: &mut Shapes, space: &Space, body: &Body, how: &Cut) -> Result<(Body, Faces, Vec<Step>)> {
    match how {
        Cut::Whole { depth } => {
            let faces = vec![(0, space.areas(shapes, body, *depth, None)?)];
            let above = Vec2::new(-space.far, *depth);
            let profile = [above, Vec2::new(space.far, *depth), Vec2::new(space.far, space.far)];
            let profile = [profile.as_slice(), &[Vec2::new(-space.far, space.far)]].concat();
            let tool = space.prism(shapes, Along::X, &profile)?;
            let left = cut(shapes, body, &[&tool])?;
            Ok((left, faces, Vec::new()))
        }
        Cut::Half { along, middle, depth, upper } => {
            let depths = if *upper { [None, Some(*depth)] } else { [Some(*depth), None] };
            let (from, to) = if *upper { (*middle, space.far) } else { (-space.far, *middle) };
            let strip = space.strip(*along, from, to);
            let faces = vec![(0, space.areas(shapes, body, *depth, Some(&strip))?)];
            let (left, steps) = space.stepped(shapes, body, *along, &[*middle], &depths)?;
            Ok((left, faces, steps))
        }
        Cut::Stepped { along, jogs, depths } => {
            let mut faces = Vec::new();
            for (k, &depth) in depths.iter().enumerate() {
                let from = if k == 0 { -space.far } else { jogs[k - 1] };
                let to = jogs.get(k).copied().unwrap_or(space.far);
                let strip = space.strip(*along, from, to);
                faces.push((k, space.areas(shapes, body, depth, Some(&strip))?));
            }
            let depths: Vec<Option<f64>> = depths.iter().map(|d| Some(*d)).collect();
            let (left, steps) = space.stepped(shapes, body, *along, jogs, &depths)?;
            Ok((left, faces, steps))
        }
        Cut::Turned { axis, depth, angle } => turned(shapes, space, body, *axis, *depth, *angle),
        Cut::BrokenOut { outline, depth } => broken_out(shapes, space, body, outline, *depth),
    }
}

/// The body up to the axis as it is, and the part behind the half plane turned about the axis into the view.
fn turned(
    shapes: &mut Shapes,
    space: &Space,
    body: &Body,
    axis: f64,
    depth: f64,
    angle: f64,
) -> Result<(Body, Faces, Vec<Step>)> {
    let line = Axis { origin: space.place.point(Vec3::new(axis, 0.0, depth)), direction: space.place.y };
    let matrix = turn(&line, angle)?;
    let swung = moved(shapes, body, &matrix)?;
    let reach = Space { place: space.place, far: 3.0 * space.far };
    let first = reach.areas(shapes, body, depth, Some(&reach.strip(Along::X, -reach.far, axis)))?;
    let second = reach.areas(shapes, &swung, depth, Some(&reach.strip(Along::X, axis, reach.far)))?;
    let loops: Vec<_> = first.into_iter().chain(second).flat_map(|a| a.borders).collect();
    let areas = if loops.is_empty() { Vec::new() } else { area2d::join(&loops)? };

    let low = Some(-reach.far);
    let (one, mut steps) = reach.stepped(shapes, body, Along::X, &[axis], &[Some(depth), low])?;
    let (two, more) = reach.stepped(shapes, &swung, Along::X, &[axis], &[low, Some(depth)])?;
    // Both halves end on the plane through the axis. What stays of it after they are joined draws no lines
    steps.extend(more);
    let empty = |b: &Body| b.mesh.triangles.is_empty();
    let left = match (empty(&one), empty(&two)) {
        (false, false) => join(shapes, &[&one, &two])?,
        (true, _) => two,
        (_, true) => one,
    };
    Ok((left, vec![(0, areas)], steps))
}

/// Takes away what the outline encloses, from the depth towards the viewer.
fn broken_out(
    shapes: &mut Shapes,
    space: &Space,
    body: &Body,
    outline: &[Segment],
    depth: f64,
) -> Result<(Body, Faces, Vec<Step>)> {
    let numbered: Vec<(u32, Segment)> = outline.iter().map(|s| (0, s.clone())).collect();
    let areas = area2d::enclosed(&numbered)?;
    if areas.is_empty() {
        return Err(Error::argument("the outline of a broken-out section encloses nothing"));
    }
    let loops: Vec<area2d::Border> = areas.into_iter().flat_map(|a| a.borders).collect();
    let joined = area2d::join(&loops)?;
    if joined.len() != 1 {
        return Err(Error::refused("a broken-out section has one outline; give the others in a view of their own"));
    }
    let borders: Vec<sketch::Border> = joined[0].borders.clone();
    let (_, _, kept) =
        hatch::measure(&borders.iter().map(|b| b.iter().map(|(_, s)| s.clone()).collect()).collect::<Vec<_>>());
    let borders: Vec<sketch::Border> =
        kept.into_iter().map(|b| b.into_iter().enumerate().map(|(i, s)| (i as u32, s)).collect()).collect();
    let keep: Vec<(u32, Segment)> = borders[0].clone();
    let faces = vec![(0, space.areas(shapes, body, depth, Some(&keep))?)];
    if space.top(body) <= depth + 1e-9 {
        return Ok((body.clone(), faces, Vec::new()));
    }
    let step =
        Extrude { place: space.place, borders: &borders, start: depth, end: space.far, taper: [0.0, 0.0], solid: true };
    let tool = extrude(shapes, &step)?;
    let mut surfaces: Vec<u32> = tool.mesh.surfaces.clone();
    surfaces.sort_unstable();
    surfaces.dedup();
    surfaces.retain(|&n| match &shapes.surfaces[n as usize] {
        Surface::Plane { frame } => frame.z.cross(space.place.z).length() > 1e-9,
        _ => true,
    });
    let left = cut(shapes, body, &[&tool])?;
    // The border of the place is drawn as a break line, not as an edge
    let steps = vec![Step { at: Where::Outline(outline.to_vec()), surfaces }];
    Ok((left, faces, steps))
}
