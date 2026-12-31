// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Section views (ISO 128-40, 128-44, 128-50): what is left of bodies after a cut, seen square onto the cut faces, with
//! those faces hatched.
//!
//! A cut is told in the coordinates of the view in which it is shown: x to the right, y up, z towards the viewer, from
//! the origin of the view. Everything in front of the cut (at a larger z) is taken away.

mod cut;
mod sign;

use cut::Where;
pub use cut::{CutFace, Cutting, cut_faces};
pub use sign::{cut_sign, removed_section, title};

use crate::cropped::{Along, clipped};
use crate::hatch::{Hatching, hatch, neighbours};
use crate::ink::{Ink, Pen};
use crate::view::View;
use crate::{Line, Shown, hidden_lines};
use body::{Body, Shapes, topology};
use geom::Segment;
use num::{Result, Vec2, Vec3};

/// How the bodies are cut.
#[derive(Clone, Debug, PartialEq)]
pub enum Cut {
    /// By one plane at this z: a whole section.
    Whole {
        /// The z of the plane in the view.
        depth: f64,
    },
    /// One quarter is taken away: a half section. The other half stays whole, and the middle line between the halves is a
    /// centre line.
    Half {
        /// Whether the line between the halves is a line of one x (`X`) or of one y (`Y`).
        along: Along,
        /// That x or y.
        middle: f64,
        /// The z of the cut.
        depth: f64,
        /// The half that is cut is that with the larger x or y.
        upper: bool,
    },
    /// By planes at several depths, which jog at right angles from one to the next: a stepped section.
    Stepped {
        /// Whether the jogs are at x (`X`) or at y (`Y`).
        along: Along,
        /// Where the planes jog, rising. One fewer than `depths`.
        jogs: Vec<f64>,
        /// The z of each plane, in the order of rising x or y.
        depths: Vec<f64>,
    },
    /// By a plane up to an axis, and by a half plane at an angle from there on, which is turned into the plane of the view:
    /// an aligned section. The axis runs along y of the view.
    Turned {
        /// The x of the axis.
        axis: f64,
        /// The z of the axis and of the first plane.
        depth: f64,
        /// How far the half plane leans towards the viewer, in radians, below a quarter turn either way.
        angle: f64,
    },
    /// Only what a closed outline on the view encloses is taken away, down to a depth: a broken-out section.
    BrokenOut {
        /// The outline, in the plane z = 0: lines, arcs, splines, in any order.
        outline: Vec<Segment>,
        /// The z down to which it is cut.
        depth: f64,
    },
}

/// What a section view shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// The cut.
    pub cut: Cut,
    /// The bodies that are not cut, by their place in the list: screws, shafts, ribs (ISO 128-44).
    pub whole: Vec<usize>,
    /// How cut faces are filled. Each body gets an angle of its own, see [`neighbours`].
    pub hatching: Hatching,
    /// Boxes on the view that stay free of hatching, for words.
    pub free: Vec<[Vec2; 2]>,
    /// Which lines are drawn. Section views usually leave hidden edges out.
    pub shown: Shown,
    /// The letter of the cut, for the title "A-A" over the view; none when empty.
    pub letter: String,
}

impl Section {
    /// A section with the usual settings: 45° hatching, no hidden edges, no title.
    pub fn new(cut: Cut) -> Section {
        Section {
            cut,
            whole: Vec::new(),
            hatching: Hatching::default(),
            free: Vec::new(),
            shown: Shown { hidden: false, smooth: false },
            letter: String::new(),
        }
    }
}

/// A section view.
#[derive(Clone, Debug)]
pub struct Sectioned {
    /// Everything that is drawn.
    pub ink: Ink,
    /// The cut faces, in the coordinates of the view.
    pub faces: Vec<CutFace>,
    /// The bodies as they are left, in the order given. A body that was cut away as a whole has no triangles.
    pub bodies: Vec<Body>,
}

/// Cuts the bodies and draws what is left, seen along the view, with the cut faces hatched. The view must be from far
/// away. Where the plane of the cut lies in a face of a body, that face is hatched; a plane that only touches a body from
/// above cuts nothing.
pub fn section_view(shapes: &mut Shapes, bodies: &[&Body], view: &View, section: &Section) -> Result<Sectioned> {
    let cutting = cut_faces(shapes, bodies, view, &section.cut, &section.whole)?;
    let present: Vec<usize> = (0..bodies.len()).filter(|&i| !cutting.bodies[i].mesh.triangles.is_empty()).collect();
    let left: Vec<&Body> = present.iter().map(|&i| &cutting.bodies[i]).collect();
    let mut lines = if left.is_empty() { Vec::new() } else { hidden_lines(shapes, &left, view)? };
    lines.iter_mut().for_each(|line| line.body = present[line.body]);
    drop_step_lines(shapes, &cutting, &mut lines)?;

    let mut ink = hatch_faces(&cutting.faces, &section.hatching, &section.free)?;
    ink.add(crate::ink(&lines, section.shown));
    if let Cut::Half { along, middle, .. } = &section.cut {
        centre_line(&mut ink, *along, *middle)?;
    }
    if let Cut::BrokenOut { outline, .. } = &section.cut {
        ink.add(break_border(shapes, bodies, view, outline, &section.whole)?);
    }
    if !section.letter.is_empty() {
        title(&mut ink, &section.letter)?;
    }
    Ok(Sectioned { ink, faces: cutting.faces, bodies: cutting.bodies })
}

/// Hatches all cut faces, each body in its own way, and the faces of the other planes of a stepped cut beside the first.
fn hatch_faces(faces: &[CutFace], base: &Hatching, free: &[[Vec2; 2]]) -> Result<Ink> {
    let mut parts: Vec<usize> = faces.iter().map(|f| f.body).collect();
    parts.dedup();
    let borders = |face: &CutFace| -> Vec<Vec<Segment>> {
        face.areas
            .iter()
            .flat_map(|area| area.borders.iter().map(|b| b.iter().map(|(_, s)| s.clone()).collect()))
            .collect()
    };
    let of_part: Vec<Vec<Vec<Segment>>> =
        parts.iter().map(|&body| faces.iter().filter(|f| f.body == body).flat_map(borders).collect()).collect();
    let chosen = neighbours(&of_part, base);
    let mut ink = Ink::default();
    for face in faces {
        let k = parts.iter().position(|&p| p == face.body).expect("its body is in the list");
        let mut how = chosen[k];
        // One part has one spacing, chosen by the size of all its cut faces
        let size = faces.iter().filter(|f| f.body == face.body).flat_map(|f| f.areas.iter()).map(|a| a.size).sum();
        let spacing = how.spacing.unwrap_or_else(|| crate::hatch::spacing_for(size));
        how.spacing = Some(spacing);
        // ISO 128-44: at the steps of a stepped section the hatching is moved by half its spacing
        if face.step % 2 == 1 {
            how.offset += spacing / 2.0;
        }
        for area in &face.areas {
            let loops: Vec<Vec<Segment>> =
                area.borders.iter().map(|b| b.iter().map(|(_, s)| s.clone()).collect()).collect();
            ink.add(hatch(&loops, &how, free)?);
        }
    }
    Ok(ink)
}

/// Takes away the lines that the steps of a cut leave in the view (ISO 128-44 draws none): those beside a face of the tool
/// that stands square to the view where the planes jog.
fn drop_step_lines(shapes: &Shapes, cutting: &Cutting, lines: &mut Vec<Line>) -> Result<()> {
    if cutting.steps.is_empty() {
        return Ok(());
    }
    let topologies = cutting
        .bodies
        .iter()
        .map(|body| if body.mesh.triangles.is_empty() { Ok(None) } else { topology(shapes, body).map(Some) })
        .collect::<Result<Vec<_>>>()?;
    lines.retain(|line| {
        let Some(parts) = &topologies[line.body] else { return true };
        !cutting.steps.iter().any(|step| {
            let beside = line.faces.iter().any(|&f| step.surfaces.contains(&parts.faces[f as usize].surface));
            let on = |p: Vec3| match &step.at {
                Where::Straight(Along::X, at) => (p.x - at).abs() < 1e-6,
                Where::Straight(Along::Y, at) => (p.y - at).abs() < 1e-6,
                Where::Outline(curves) => curves.iter().any(|c| (c.curve.point(c.nearest(p)) - p).length() < 1e-5),
            };
            beside
                && line
                    .flat
                    .iter()
                    .all(|c| on(c.start_point()) && on(c.end_point()) && on(c.curve.point((c.start + c.end) / 2.0)))
        })
    });
    Ok(())
}

fn centre_line(ink: &mut Ink, along: Along, middle: f64) -> Result<()> {
    let Some([low, high]) = stroke_box(ink) else { return Ok(()) };
    let (a, b) = match along {
        Along::X => (Vec2::new(middle, low.y - 3.0), Vec2::new(middle, high.y + 3.0)),
        Along::Y => (Vec2::new(low.x - 3.0, middle), Vec2::new(high.x + 3.0, middle)),
    };
    ink.line(a, b, Pen::Centre);
    Ok(())
}

/// The box around the lines of ink, without its words.
fn stroke_box(ink: &Ink) -> Option<[Vec2; 2]> {
    ink.strokes
        .iter()
        .map(|s| crate::flat::bounds(&s.curve))
        .reduce(|[a, b], [c, d]| [Vec2::new(a.x.min(c.x), a.y.min(c.y)), Vec2::new(b.x.max(d.x), b.y.max(d.y))])
}

/// The border of a broken-out place: the outline where the cut bodies are, as a break line.
fn break_border(shapes: &Shapes, bodies: &[&Body], view: &View, outline: &[Segment], whole: &[usize]) -> Result<Ink> {
    let mut covered = Vec::new();
    for (i, body) in bodies.iter().enumerate() {
        if whole.contains(&i) {
            continue;
        }
        let parts = topology(shapes, body)?;
        let areas = body::shadow(shapes, body, &parts, body::Look::Along(-view.place.z), &view.place)?;
        for area in areas {
            covered.extend(area.borders);
        }
    }
    let mut ink = Ink::default();
    if covered.is_empty() {
        return Ok(ink);
    }
    let outlines: Vec<Segment> =
        area2d::join(&covered)?.iter().flat_map(|a| a.borders.iter().flatten().map(|(_, s)| s.clone())).collect();
    outline.iter().for_each(|curve| ink.draw(curve.clone(), Pen::Break));
    clipped(&ink, &outlines, true)
}
