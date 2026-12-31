// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A welded node of a truss: the gusset plate and the top tie are placed with points and planes found on the bars.

use crate::draw::{block, dots, level, line, polygon, raise, rectangle, rod, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Topology, Vec3,
    curve::{Curve, Segment},
    cut,
    helpers::{
        centre_of_curve, corner_near, middle_plane, plane_beside, plane_of_two_lines, where_edge_meets,
        where_edges_meet, where_planes_meet,
    },
    solid::half_space,
    surface::Surface,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "truss_node",
    name: "Truss node with a gusset plate",
    about: "Two square struts rise from a square chord. A gusset plate sits slotted into them, in the plane in the \
            middle of the chord. Its corners are found where edges and planes meet, and a tie plate rests on the two \
            highest edges of the struts.",
    look_at: "The balls are the found points, the thin lines the edges that were carried on to reach them. Give the \
              struts different angles: the gusset follows, and the tie plate tilts.",
    variants: &[
        "plane in the middle between two faces, through two edges",
        "point at a corner, where two edges, three planes, or an edge and a plane meet; centre of a circle, ball or ring",
    ],
    settings: &[
        Setting::angle("left", "Angle of the left strut", 50.0, 38.0, 65.0),
        Setting::angle("right", "Angle of the right strut", 50.0, 38.0, 65.0),
        Setting::length("height", "Height of the gusset over the chord", 55.0, 40.0, 70.0),
    ],
    build,
};

/// Half the width of a strut and the length of its axis; the node where all three axes meet.
const HALF: f64 = 14.0;
const LONG: f64 = 140.0;
const NODE: Vec3 = Vec3::new(0.0, 0.0, 15.0);

/// A strut with what was taken from it.
struct Strut {
    body: Body,
    parts: Topology,
    /// Along the front face, the edge away from the other strut and the edge towards it.
    outer: Segment,
    inner: Segment,
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let angles = [values.angle("left")?, values.angle("right")?];
    let height = values.number("height")?;

    stage.step("Chord and struts", "A chord of 30 mm and two struts of 28 mm, cut level 4 mm above it.");
    let chord = block(&mut stage.shapes, Vec3::new(-150.0, -15.0, 0.0), Vec3::new(150.0, 15.0, 30.0))?;
    let left = strut(&mut stage.shapes, angles[0], -1.0)?;
    let right = strut(&mut stage.shapes, angles[1], 1.0)?;
    stage.show("Chord", Look::Steel, chord.clone())?;

    stage.step("Middle plane", "Halfway between the front face and the back face of the chord.");
    let faces = topology(&stage.shapes, &chord)?;
    let face = |shapes: &Shapes, out: Vec3| {
        faces
            .faces
            .iter()
            .find_map(|face| {
                let Surface::Plane { frame } = &shapes.surfaces[face.surface as usize] else { return None };
                let normal = if face.reversed { -frame.z } else { frame.z };
                (normal.dot(out) > 0.99).then(|| Frame::around(frame.origin, normal)).flatten()
            })
            .ok_or_else(|| Error::broken("a face of the chord is missing"))
    };
    let (front, back, top) =
        (face(&stage.shapes, -Vec3::Y)?, face(&stage.shapes, Vec3::Y)?, face(&stage.shapes, Vec3::Z)?);
    let middle = middle_plane(&front, &back)?;
    stage.proof("Middle plane beside the middle of the chord", middle.origin.y, "mm", 0.0);

    stage.step("Corners of the gusset", "Where edges and planes meet, at the chord and at the chosen height.");
    let one = where_edge_meets(&right.outer, &top)?;
    let foot = *one.first().ok_or_else(|| Error::broken("the edge misses the chord"))?;
    let below = outer_face(&stage.shapes, &left)?;
    let other = where_planes_meet([&top, &below, &middle])?;
    let high = plane_beside(&top, height)?;
    let up = |edge: &Segment| {
        let met = where_edge_meets(edge, &high)?;
        met.first().copied().ok_or_else(|| Error::broken("the edge misses the plane"))
    };
    let corners = [other, foot, up(&right.outer)?, up(&left.outer)?];
    let throat = where_edges_meet(&left.inner, &right.inner)?;
    stage.proof("The two feet on the chord, mean height", (foot.z + other.z) / 2.0, "mm", 30.0);

    stage
        .step("Gusset", "A plate of 6 mm on the middle plane, with a hole above the point where the inner edges meet.");
    let flat = |p: Vec3| {
        let local = middle.local(p);
        Vec3::new(local.x, local.y, 0.0)
    };
    let mut outline: Vec<Vec3> = corners.iter().map(|p| flat(*p)).collect();
    let turn: f64 = outline.iter().zip(outline.iter().cycle().skip(1)).map(|(a, b)| a.x * b.y - b.x * a.y).sum();
    if turn < 0.0 {
        outline.reverse();
    }
    let eye = Vec3::new(throat.x, 0.0, (throat.z + 30.0 + height) / 2.0);
    let borders = [polygon(&outline)?, round_hole(flat(eye), 6.0)];
    let gusset = raise(&mut stage.shapes, &plane_beside(&middle, -3.0)?, &borders, 6.0)?;
    let parts = topology(&stage.shapes, &gusset)?;
    let ring = parts.edges.iter().find(|edge| matches!(edge.curve.curve, Curve::Circle { .. }));
    let ring = ring.ok_or_else(|| Error::broken("the gusset has no hole"))?;
    let centre = centre_of_curve(&ring.curve.curve)?;
    let off = centre - eye;
    stage.proof("Centre of the hole beside its place", off.x.hypot(off.z), "mm", 0.0);
    stage.show("Gusset plate", Look::Yellow, gusset.clone())?;
    let pin = rod(&mut stage.shapes, eye - Vec3::Y * 12.0, eye + Vec3::Y * 12.0, 5.8)?;
    stage.show("Pin", Look::Brass, pin)?;
    for (name, strut) in [("Left strut", &left), ("Right strut", &right)] {
        let slotted = cut(&stage.shapes, &strut.body, &[&gusset])?;
        stage.show(name, Look::Aluminium, slotted)?;
    }

    stage.step("Tie plate", "It rests on the two highest edges of the struts: the plane through two edges.");
    let edges = [top_edge(&left)?, top_edge(&right)?];
    let through = plane_of_two_lines(&edges[0], &edges[1])?;
    let lifted = if through.z.z > 0.0 { through.z } else { -through.z };
    let lay = Frame::new(through.origin, lifted, Vec3::X).ok_or_else(|| Error::broken("no tie plane"))?;
    let mut ends = Vec::new();
    for strut in [&left, &right] {
        let corner = corner_near(&strut.parts, Vec3::new(0.0, -1e4, 1e4))?;
        stage.proof("Highest corner beside the tie plane", lay.local(corner).z, "mm", 0.0);
        ends.push(corner);
    }
    let ([a, b], y) = ([lay.local(ends[0]), lay.local(ends[1])], lay.local(NODE).y);
    let tie = rectangle(Vec3::new(a.x - 18.0, y - HALF, 0.0), Vec3::new(b.x + 18.0, y + HALF, 0.0))?;
    let tie = raise(&mut stage.shapes, &lay, &[tie], 8.0)?;
    stage.show("Tie plate", Look::Blue, tie)?;

    stage.step("Points", "The points that were found, a little in front of the struts.");
    let out = -Vec3::Y * 17.0;
    let mut found = vec![corners[0], corners[1], corners[2], corners[3], throat];
    found.iter_mut().for_each(|p| p.y = out.y);
    found.extend(&ends); // the corners lie on the front face already
    found.push(centre + out * 0.8);
    let balls = dots(&mut stage.shapes, &found, 6.0)?;
    stage.mark("Found points", balls)?;
    let carried = [line(found[1], found[2])?, line(found[0], found[3])?, line(found[0], found[1])?];
    let mut lines = carried.to_vec();
    for strut in [&left, &right] {
        let (a, b) = (strut.inner.start_point(), strut.inner.end_point());
        let end = if a.z < b.z { a } else { b };
        lines.push(line(found[4], Vec3::new(end.x, out.y, end.z))?);
    }
    let lines = wires(&mut stage.shapes, &lines, 1.4)?;
    stage.mark("Edges carried on", lines)
}

/// A square bar from the node upwards, to the right when `side` is 1, with its lower end cut level.
fn strut(shapes: &mut Shapes, angle: f64, side: f64) -> Result<Strut> {
    let way = Vec3::new(side * angle.cos(), 0.0, angle.sin());
    let up = Vec3::new(-side * angle.sin(), 0.0, angle.cos());
    let place = Frame::new(NODE, way, Vec3::Y).ok_or_else(|| Error::broken("no strut"))?;
    let square = rectangle(Vec3::new(-HALF, -HALF, 0.0), Vec3::new(HALF, HALF, 0.0))?;
    let whole = raise(shapes, &place, &[square], LONG)?;
    let below = half_space(shapes, &level(34.0), &[&whole])?;
    let body = cut(shapes, &whole, &[&below])?;
    let parts = topology(shapes, &body)?;
    let along = |toward: f64| {
        let found = parts.edges.iter().map(|edge| &edge.curve).find(|c| {
            let (a, b) = (c.start_point(), c.end_point());
            let middle = (a + b) * 0.5;
            (b - a).cross(way).length() < 1e-6 && middle.y < -1.0 && (middle - NODE).dot(up) * toward > 0.0
        });
        found.cloned().ok_or_else(|| Error::broken("an edge of a strut is missing"))
    };
    Ok(Strut { outer: along(-1.0)?, inner: along(1.0)?, body, parts })
}

/// The plane of the face that holds the outer edge and looks away from the other strut.
fn outer_face(shapes: &Shapes, strut: &Strut) -> Result<Frame> {
    let found = strut.parts.faces.iter().find_map(|face| {
        let Surface::Plane { frame } = &shapes.surfaces[face.surface as usize] else { return None };
        let normal = if face.reversed { -frame.z } else { frame.z };
        let holds = frame.local(strut.outer.start_point()).z.abs() < 1e-6 && normal.y.abs() < 0.5 && normal.z < 0.0;
        (holds && frame.local(strut.outer.end_point()).z.abs() < 1e-6).then(|| Frame::around(frame.origin, normal))
    });
    found.flatten().ok_or_else(|| Error::broken("a strut without an outer face"))
}

/// The edge of the upper end that runs from front to back and lies highest.
fn top_edge(strut: &Strut) -> Result<Segment> {
    let height = |c: &Segment| c.start_point().z + c.end_point().z;
    let across = strut
        .parts
        .edges
        .iter()
        .map(|edge| &edge.curve)
        .filter(|c| (c.end_point() - c.start_point()).cross(Vec3::Y).length() < 1e-6);
    let found = across.max_by(|a, b| height(a).total_cmp(&height(b)));
    found.cloned().ok_or_else(|| Error::broken("a strut without an end"))
}
