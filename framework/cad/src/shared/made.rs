// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Solids that a design computes itself, face by face, on their way into the document. The originals make them with
//! OpenCascade and import a STEP file; here they go through Fusion's own interface, `BRepBodyDefinition`.

use crate::calls::*;
use crate::{Result, Stop};
use body::exact::{Body, Edge, Loop};
use geom::{Curve, Segment, Spline, SplineSurface};
use num::{Error, Vec3};

/// Puts a solid into the component, on the very curves and surfaces that it has. They are in millimetres and in the
/// coordinates of the component. In a design with a history the solid stands in a base feature.
///
/// It stops when the parts do not close one solid, or leave a gap that Fusion does not take: nothing is healed. The
/// report of the build then says where and how wide. Lines, circles and splines can be edges, and planes, cylinders and
/// spline surfaces faces; other kinds, weights and several shells are missing.
#[track_caller]
pub fn add_solid(component: &Component, solid: &Body, name: &str) -> Result<BRepBody> {
    let Some(made) = definition(component, solid)?.try_create_body()? else {
        return Err(Stop::runtime(format!("Fusion makes no body of the {} faces of {name}.", solid.faces.len())));
    };
    let with_history = component.parent_design()?.design_type()? == DesignTypes::ParametricDesignType;
    let step = if with_history { Some(component.features()?.base_features()?.add()?) } else { None };
    if let Some(step) = &step {
        step.start_edit()?;
    }
    let added = component.b_rep_bodies()?.add(&made, step.as_ref())?;
    added.set_name(name)?;
    if let Some(step) = &step {
        step.finish_edit()?;
    }
    if !added.is_solid()? || added.lumps()?.count()? != 1 {
        return Err(Stop::runtime(format!("{name} is not one closed solid.")));
    }
    Ok(added)
}

fn definition(near: &Component, solid: &Body) -> Result<BRepBodyDefinition> {
    let [shell] = &solid.shells[..] else {
        return Err(missing("several shells"));
    };
    let whole = BRepBodyDefinition::create(near)?;
    let faces = whole.lump_definitions()?.add()?.shell_definitions()?.add()?.face_definitions()?;
    let corners = solid.corners.iter().map(|p| whole.create_vertex_definition(&at(*p)));
    let corners: Vec<BRepVertexDefinition> = corners.collect::<Result<_>>()?;
    let mut edges = Vec::with_capacity(solid.edges.len());
    for edge in &solid.edges {
        let (from, to) = if is_backwards(edge) { (edge.end, edge.start) } else { (edge.start, edge.end) };
        let (from, to) = (&corners[from as usize], &corners[to as usize]);
        edges.push(whole.create_edge_definition_by_curve(from, to, &curve(edge)?)?);
    }
    for number in &shell.faces {
        let face = &solid.faces[*number as usize];
        let loops = faces.add(&surface(&face.surface)?, face.flipped)?.loop_definitions()?;
        for border in &face.loops {
            let Loop::Edges(sides) = border else {
                return Err(missing("a border that is only a point"));
            };
            let sides_of_face = loops.add()?.b_rep_co_edge_definitions()?;
            for side in sides {
                let number = side.edge as usize;
                sides_of_face.add(&edges[number], side.forward == is_backwards(&solid.edges[number]))?;
            }
        }
    }
    Ok(whole)
}

/// The kernel can walk a curve against its parameter, a curve of Fusion runs with it. The edge is turned instead.
fn is_backwards(edge: &Edge) -> bool {
    edge.curve.end < edge.curve.start
}

fn curve(edge: &Edge) -> Result<Curve3D> {
    let segment = if is_backwards(edge) { edge.curve.reversed() } else { edge.curve.clone() };
    let Segment { start, end, .. } = segment;
    Ok(match &segment.curve {
        Curve::Line { .. } => (*Line3D::create(&at(segment.start_point()), &at(segment.end_point()))?).clone(),
        Curve::Circle { frame, radius } if edge.start == edge.end => {
            (*Circle3D::create_by_center(&at(frame.origin), &way(frame.z), mm(*radius))?).clone()
        }
        Curve::Circle { frame, radius } => {
            let (center, normal, zero) = (at(frame.origin), way(frame.z), way(frame.x));
            (*Arc3D::create_by_center(&center, &normal, &zero, mm(*radius), start, end)?).clone()
        }
        Curve::Spline(spline) if spline.domain() == (start, end) => nurbs(spline)?,
        Curve::Spline(spline) => nurbs(&spline.piece(start, end))?,
        Curve::Ellipse { .. } => return Err(missing("an ellipse as an edge")),
    })
}

fn nurbs(spline: &Spline) -> Result<Curve3D> {
    if !spline.weights.is_empty() {
        return Err(missing("a curve with weights as an edge"));
    }
    let points: Vec<Point3D> = spline.points.iter().map(|p| at(*p)).collect();
    Ok((*NurbsCurve3D::create_non_rational(&points, spline.degree as i64, &spline.knots, false)?).clone())
}

fn surface(surface: &geom::Surface) -> Result<Surface> {
    Ok(match surface {
        geom::Surface::Plane { frame } => (*Plane::create(&at(frame.origin), &way(frame.z))?).clone(),
        geom::Surface::Cylinder { frame, radius } => {
            (*Cylinder::create(&at(frame.origin), &way(frame.z), mm(*radius))?).clone()
        }
        geom::Surface::Spline(spline) => nurbs_surface(spline)?,
        _ => return Err(missing("a cone, a sphere or a torus as a face")),
    })
}

fn nurbs_surface(spline: &SplineSurface) -> Result<Surface> {
    if !spline.weights.is_empty() {
        return Err(missing("a surface with weights as a face"));
    }
    let kind = |closed| {
        if closed { NurbsSurfaceProperties::ClosedNurbsSurface } else { NurbsSurfaceProperties::OpenNurbsSurface }
    };
    let points: Vec<Point3D> = spline.points.iter().map(|p| at(*p)).collect();
    let made = NurbsSurface::create(
        spline.degree_u as i64,
        spline.degree_v as i64,
        spline.count_u() as i64,
        spline.count_v() as i64,
        &points,
        &spline.knots_u,
        &spline.knots_v,
        &[],
        kind(spline.is_closed_u()),
        kind(spline.is_closed_v()),
    )?;
    Ok((*made).clone())
}

fn missing(what: &str) -> Stop {
    Error::missing(&format!("{what} of a body made by hand"), "body").into()
}

/// A place of the kernel, in Fusion's centimetres.
fn at(p: Vec3) -> Point3D {
    point(mm(p.x), mm(p.y), mm(p.z))
}

/// A direction, without a unit.
fn way(d: Vec3) -> Vector3D {
    vector(d.x, d.y, d.z)
}
