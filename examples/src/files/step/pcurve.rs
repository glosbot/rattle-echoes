// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The curve on a surface of the coped branch: added to a file that we have written, because our writer leaves these
//! out (programs find them from the curves in space), and shown after it has been read.

use crate::draw::{border, line, raise, wires};
use crate::{Look, Stage};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    file::{
        exact,
        step::{Step, Thing, Trace},
    },
    surface::Surface,
};
use std::f64::consts::TAU;
use std::fmt::Write;
use std::sync::Arc;

/// The record with this number in a file that we wrote, and the numbers of the records that it names.
fn record(text: &str, id: u64) -> (&str, Vec<u64>) {
    let start = format!("#{id}=");
    let found = text.lines().find_map(|l| l.strip_prefix(&start)).unwrap_or("");
    let ids = found.split('#').skip(1).map(|rest| rest.split(|c: char| !c.is_ascii_digit()).next());
    (found, ids.filter_map(|n| n?.parse().ok()).collect())
}

/// Adds to the file what our writer leaves out: the cut of the branch as a curve on its outer cylinder, a PCURVE with u
/// around in radians and v along the axis. The height of the cut over the axis of the header is sqrt(R² - y²). The answer is the file
/// and how many curves went in.
pub(super) fn with_curve_on_surface(
    data: &[u8],
    model: &exact::Model,
    header: f64,
    branch: f64,
) -> Result<(Vec<u8>, usize)> {
    let lost = || Error::broken("the file is not as we wrote it");
    let mut text = String::from_utf8(data.to_vec()).map_err(|_| lost())?;
    let frame = model
        .products
        .iter()
        .flat_map(|product| &product.bodies)
        .flat_map(|body| &body.faces)
        .find_map(|face| match face.surface {
            Surface::Cylinder { frame, radius } if (radius - branch).abs() < 1e-9 && frame.z.z.abs() > 0.5 => {
                Some(frame)
            }
            _ => None,
        })
        .ok_or_else(lost)?;
    let numbered = |line: &str| line.split_once('=').and_then(|(id, _)| id[1..].parse::<u64>().ok());
    // The header has a bore that may be as wide as the branch: the axis of the branch points up or down.
    let is_upright = |id: u64| {
        let placement = record(&text, id).1.first().copied().unwrap_or(0);
        let axis = record(&text, record(&text, placement).1.get(1).copied().unwrap_or(0)).0;
        axis.contains("(0.,0.,")
    };
    let is_outer = |line: &&str| line.contains("=CYLINDRICAL_SURFACE(") && line.ends_with(&format!(",{branch}.);"));
    let surface = text.lines().filter(is_outer).filter_map(numbered).find(|&id| is_upright(id)).ok_or_else(lost)?;
    let face = |line: &&str| line.contains("=ADVANCED_FACE(") && line.contains(&format!(",#{surface},"));
    let face = text.lines().find(face).and_then(numbered).ok_or_else(lost)?;
    // Face, borders, loops, oriented edges, edges: the cut is the edge on a spline curve.
    let mut edges = Vec::new();
    for bound in record(&text, face).1.into_iter().filter(|&id| id != surface) {
        for ring in record(&text, bound).1 {
            for side in record(&text, ring).1 {
                for edge in record(&text, side).1 {
                    let curve = record(&text, edge).1.get(2).copied().ok_or_else(lost)?;
                    if record(&text, curve).0.contains("B_SPLINE") && !edges.contains(&(edge, curve)) {
                        edges.push((edge, curve));
                    }
                }
            }
        }
    }
    let angle = |id: u64| {
        let point = record(&text, record(&text, id).1[0]).0;
        let numbers: Vec<f64> = point.split(['(', ',', ')']).filter_map(|n| n.parse().ok()).collect();
        let p = Vec3::new(numbers[0], numbers[1], numbers[2]) - frame.origin;
        p.dot(frame.y).atan2(p.dot(frame.x))
    };
    let at = |u: f64| {
        let side = frame.x.y * u.cos() + frame.y.y * u.sin();
        let high = (header * header - branch * branch * side * side).sqrt();
        let slope = -branch * branch * side * (frame.y.y * u.cos() - frame.x.y * u.sin()) / high;
        [(high - frame.origin.z) / frame.z.z, slope / frame.z.z]
    };
    let (mut added, mut next, mut changed) = (String::new(), 900_000, Vec::new());
    for (edge, curve) in edges {
        let ends = record(&text, edge).1;
        let (from, mut to) = (angle(ends[0]), angle(ends[1]));
        if to <= from + 1e-9 {
            to += TAU;
        }
        // A cubic spline that has the height and the slope of the cut at each of its knots.
        let pieces = 48;
        let step = (to - from) / f64::from(pieces);
        let mut points = Vec::new();
        for k in 0..=pieces {
            let u = from + step * f64::from(k);
            let [v, slope] = at(u);
            for (third, wanted) in [(-1.0, k > 0), (0.0, true), (1.0, k < pieces)] {
                if wanted {
                    points.push((u + third * step / 3.0, v + third * slope * step / 3.0));
                }
            }
        }
        let mut names = Vec::new();
        for (u, v) in points {
            next += 1;
            let _ = writeln!(added, "#{next}=CARTESIAN_POINT('',({u:.12},{v:.12}));");
            names.push(format!("#{next}"));
        }
        let counts: Vec<String> = (0..=pieces).map(|k| if k % pieces == 0 { "4" } else { "3" }.into()).collect();
        let knots: Vec<String> = (0..=pieces).map(|k| format!("{k}.")).collect();
        let [spline, context, shown, flat, both] = [1, 2, 3, 4, 5].map(|k| next + k);
        next = both;
        let _ = writeln!(
            added,
            "#{spline}=B_SPLINE_CURVE_WITH_KNOTS('',3,({}),.UNSPECIFIED.,.F.,.F.,({}),({}),.UNSPECIFIED.);\n\
             #{context}=(GEOMETRIC_REPRESENTATION_CONTEXT(2)PARAMETRIC_REPRESENTATION_CONTEXT()\
             REPRESENTATION_CONTEXT('2D SPACE',''));\n\
             #{shown}=DEFINITIONAL_REPRESENTATION('',(#{spline}),#{context});\n\
             #{flat}=PCURVE('',#{surface},#{shown});\n#{both}=SURFACE_CURVE('',#{curve},(#{flat}),.PCURVE_S1.);",
            names.join(","),
            counts.join(","),
            knots.join(",")
        );
        changed.push((edge, curve, both));
    }
    let put = changed.len();
    for (edge, curve, both) in changed {
        let old = format!("#{edge}={}", record(&text, edge).0);
        let new = old.replace(&format!(",#{curve},"), &format!(",#{both},"));
        text = text.replace(&old, &new);
    }
    let end = text.rfind("ENDSEC;").ok_or_else(lost)?;
    text.insert_str(end, &added);
    Ok((text.into_bytes(), put))
}

/// Where the unrolled branch stands, and what is needed to put more onto it.
pub(super) struct Sheet {
    surface: Surface,
    radius: f64,
    /// The u of its left edge, and the place of that edge and of v = 0.
    left: f64,
    corner: Vec3,
    /// The lowest v of the cut and the height of v = 0 over the axis of the header.
    pub(super) low: f64,
    pub(super) top: f64,
}

impl Sheet {
    /// A point of the branch on the unrolled sheet, just in front of it.
    pub(super) fn on_sheet(&self, p: Vec3) -> Vec3 {
        let foot = self.surface.nearest(p);
        self.corner + Vec3::new(self.radius * (foot.u - self.left).rem_euclid(TAU), -0.8, foot.v)
    }
}

/// The cut as it was read: put back onto the branch, and laid out flat as the edge of a template.
pub(super) fn template(stage: &mut Stage, step: &Step, trace: &Trace, radius: f64, place: &Matrix) -> Result<Sheet> {
    let Thing::Face(body, face) = trace.spot.thing else { return Err(Error::broken("a trace without a face")) };
    let surface = step.model.products[trace.spot.product].bodies[body].faces[face as usize].surface.clone();
    let Surface::Cylinder { frame, .. } = surface else { return Err(Error::broken("the branch is a cylinder")) };
    // From left to right, whichever way the edge runs.
    let path = &trace.path;
    let path = if path.start_point().x <= path.end_point().x { path.clone() } else { path.reversed() };
    let Curve::Spline(spline) = &path.curve else { return Err(Error::broken("the cut is a spline")) };
    let (first, last) = (path.start_point(), path.end_point());
    let wrapped = surface.drawn(&path, 1e-4)?.moved(place).ok_or_else(|| Error::broken("a stretched place"))?;
    let cut_line = wires(&mut stage.shapes, [&wrapped], 1.4)?;
    stage.show("Cut, from u and v", Look::Red, cut_line)?;

    // Unrolled, the point (u, v) lies r (u - u0) across and v up. The sheet ends where the branch ends, at v = 0.
    let flat = |p: Vec3| Vec3::new(radius * (p.x - first.x), p.y, 0.0);
    let points = spline.points.iter().copied().map(flat).collect();
    let curve = Curve::Spline(Arc::new(Spline { points, ..(**spline).clone() }));
    let unrolled = Segment { curve, ..path.clone() };
    let (left, right) = (flat(first), flat(last));
    let across = Vec3::new(right.x, 0.0, 0.0);
    let sides = [unrolled.clone(), line(right, across)?, line(across, Vec3::ZERO)?, line(Vec3::ZERO, left)?];
    let corner = Vec3::new(-right.x / 2.0, -75.0, -30.0);
    let upright = Frame { origin: corner, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let sheet = raise(&mut stage.shapes, &upright, &[border(sides)], 0.6)?;
    stage.show("Template: the branch unrolled", Look::White, sheet)?;
    let turn = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: corner - Vec3::Y * 0.8 };
    let Curve::Spline(spline) = &unrolled.curve else { return Err(Error::broken("the cut is a spline")) };
    let edge = Segment { curve: Curve::Spline(Arc::new(spline.moved(&turn))), ..unrolled.clone() };
    let edge = wires(&mut stage.shapes, [&edge], 1.4)?;
    stage.show("Template: the cut", Look::Red, edge)?;

    let at = |i: u32| unrolled.curve.point(path.start + (path.end - path.start) * f64::from(i) / 256.0).y;
    let low = (0..=256).map(at).fold(f64::MAX, f64::min);
    Ok(Sheet { surface, radius, left: first.x, corner, low, top: frame.origin.z })
}
