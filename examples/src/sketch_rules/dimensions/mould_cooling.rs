// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A mould insert with a sloping cavity wall: the cooling channel and a sensor bore keep their distance from that face.

use super::{dimension_line, flat};
use crate::draw::{at, block, dots, level, line, polygon, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Vec3, cut,
    sketch::{
        face_trace,
        solver::{Constraint, Entity, Size, Sketch},
    },
    surface::Surface,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "mould_cooling",
    name: "Cooling channel in a mould",
    about: "An insert of an injection mould. Its cooling channel and the bore of a temperature sensor are drawn on a \
            level plane and sized from the sloping wall of the cavity itself: a line and a point, each at its true \
            distance from that face, measured square to it.",
    look_at: "In the cut, the slanted lines are the true distances and the level ones what the sketch measures, which \
              is longer. Change the lean of the wall or the distance: the channel moves with them.",
    variants: &["from a point or a line to a face"],
    settings: &[
        Setting::angle("lean", "Angle of the cavity wall", 58.0, 45.0, 75.0),
        Setting::length("wall", "Steel between channel and cavity", 7.0, 4.0, 10.0),
        Setting::length("channel", "Diameter of the channel", 8.0, 6.0, 10.0),
        Setting::length("depth", "Height of the plane of the drawing", 36.0, 30.0, 42.0),
    ],
    build,
};

/// Length, width and height of the insert.
const SIZE: Vec3 = Vec3::new(110.0, 80.0, 60.0);
/// The floor of the cavity and where its wall leaves the floor.
const FLOOR: f64 = 20.0;
const FOOT: f64 = 30.0;
/// The plane of the cut.
const CUT: f64 = 40.0;
/// The radius of the sensor bore.
const SENSOR: f64 = 1.5;

/// The sloping wall among the faces of the insert.
fn wall_face(stage: &Stage, body: &Body, out: Vec3) -> Result<Surface> {
    for face in topology(&stage.shapes, body)?.faces {
        let Some(Surface::Plane { frame }) = stage.shapes.surfaces.get(face.surface as usize) else { continue };
        if (if face.reversed { -frame.z } else { frame.z }).dot(out) > 0.999 {
            return Ok(Surface::Plane { frame: *frame });
        }
    }
    Err(Error::broken("the sloping wall is missing"))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lean, wall) = (values.angle("lean")?, values.number("wall")?);
    let (radius, depth) = (values.number("channel")? / 2.0, values.number("depth")?);
    let (sine, cosine) = lean.sin_cos();

    stage.step("Insert", format!("A steel block with a cavity whose wall stands at {:.0} degrees.", lean.to_degrees()));
    let raw = block(&mut stage.shapes, Vec3::ZERO, SIZE)?;
    let top = FOOT + (SIZE.z - FLOOR + 1.0) * cosine / sine;
    let profile = [at(-1.0, FLOOR), at(FOOT, FLOOR), at(top, SIZE.z + 1.0), at(-1.0, SIZE.z + 1.0)];
    let across = Frame { origin: Vec3::Y * (SIZE.y + 1.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let room = raise(&mut stage.shapes, &across, &[polygon(&profile)?], SIZE.y + 2.0)?;
    let mut tools = vec![room];
    for y in [9.0, SIZE.y - 9.0] {
        let p = Vec3::new(SIZE.x - 9.0, y, 40.0);
        tools.push(rod(&mut stage.shapes, p, p + Vec3::Z * 21.0, 5.0)?);
    }
    let insert = cut(&stage.shapes, &raw, &tools.iter().collect::<Vec<_>>())?;
    stage.before("Insert without its bores", insert.clone())?;

    stage.step("Trace of the wall", "A level plane at the height of the channel crosses the sloping face in a line.");
    let face = wall_face(stage, &insert, Vec3::new(-sine, 0.0, cosine))?;
    let plane = level(depth);
    let mut sketch = Sketch::default();
    let corners = [(0.0, 0.0), (SIZE.x, 0.0), (SIZE.x, SIZE.y), (0.0, SIZE.y)].map(|(x, y)| sketch.fixed_point(x, y));
    let [front, back] = [(0, 1), (3, 2)].map(|(a, b)| sketch.line(corners[a], corners[b]));
    let start = FOOT + 22.0;
    let (low, high) = (sketch.point(start, 3.0), sketch.point(start + 5.0, SIZE.y - 4.0));
    let channel = sketch.line(low, high);
    let tip = sketch.point(start + 24.0, CUT + 5.0);
    let trace = face_trace(&mut sketch, &plane, &face, 150.0)?;

    stage.step(
        "Sizes to the face",
        format!("The channel line parallel to the wall and {} mm from it, the sensor point further in.", wall + radius),
    );
    let sensor = wall + 2.0 * radius + 3.0;
    sketch.constrain(Constraint::Coincident(low, Entity::Curve(front)));
    sketch.constrain(Constraint::Coincident(high, Entity::Curve(back)));
    trace.line_parallel(&mut sketch, channel)?;
    trace.distance(&mut sketch, Entity::Curve(channel), wall + radius)?;
    trace.distance(&mut sketch, Entity::Point(tip), sensor)?;
    sketch.dimension(Size::Offset { line: front, to: Entity::Point(tip) }, CUT);
    let state = sketch.solve().map_err(Error::from)?;

    let [axis, probe] = [low, tip].map(|point| sketch.points[point].at);
    let [axis, probe] = [plane.point(flat(axis)), plane.point(flat(probe))];
    let edge = FOOT + (depth - FLOOR) * cosine / sine;
    stage.proof("Channel axis from the wall, square to it", face.nearest(axis).distance.abs(), "mm", wall + radius);
    stage.proof("The same in the sketch", axis.x - edge, "mm", (wall + radius) / sine);
    stage.proof("Sensor point from the wall, square to it", face.nearest(probe).distance.abs(), "mm", sensor);
    stage.proof("The same in the sketch", probe.x - edge, "mm", sensor / sine);
    stage.proof("Directions that can still move", state.free as f64, "", 0.0);

    stage.step(
        "Bores",
        "The channel goes through along the solved line, the sensor bore comes from below to its point.",
    );
    let way = |y: f64| Vec3::new(axis.x, y, depth);
    let water = rod(&mut stage.shapes, way(-1.0), way(SIZE.y + 1.0), radius)?;
    let below = Vec3::new(probe.x, probe.y, -1.0);
    let bore = rod(&mut stage.shapes, below, probe, SENSOR)?;
    let insert = cut(&stage.shapes, &insert, &[&water, &bore])?;

    stage.step("Cut and dimensions", "The front half is taken away; the drawing stands above the insert.");
    let half = block(&mut stage.shapes, Vec3::new(-10.0, -10.0, -10.0), Vec3::new(130.0, CUT, 90.0))?;
    let open = cut(&stage.shapes, &insert, &[&half])?;
    stage.show("Insert, cut open", Look::Steel, open)?;
    let pipe = rod(&mut stage.shapes, way(CUT + 0.5), way(SIZE.y - 0.5), radius - 0.8)?;
    stage.show("Water", Look::Blue, pipe)?;
    let sensing = rod(&mut stage.shapes, below + Vec3::Z * -3.0, probe - Vec3::Z * 0.3, SENSOR - 0.3)?;
    stage.show("Temperature sensor", Look::Brass, sensing)?;

    // On the cut face: each true distance slanted to the wall, each sketch distance level.
    let before = Vec3::Y * -0.9;
    let normal = Vec3::new(-sine, 0.0, cosine);
    let trace_point = Vec3::new(edge, CUT, depth);
    let mut dims = Vec::new();
    for (point, distance) in [(axis, wall + radius), (probe, sensor)] {
        let point = Vec3::new(point.x, CUT, depth);
        let drop = if distance > wall + radius { Vec3::Z * -9.0 } else { Vec3::ZERO };
        dims.push(dimension_line(stage, point + before, point + normal * distance + before)?);
        dims.push(dimension_line(stage, trace_point + drop + before, point + drop + before)?);
    }
    stage.mark("Distances", together(&dims)?)?;
    // Thin helping lines: down to the lower dimension, and from the drawing above to the cut.
    let lift = Vec3::Z * (SIZE.z + 26.0 - depth);
    let below_sensor = Vec3::Z * -10.0;
    let helps = [
        line(trace_point + before, trace_point + below_sensor + before)?,
        line(Vec3::new(probe.x, CUT, depth) + before, Vec3::new(probe.x, CUT, depth) + below_sensor + before)?,
        line(trace_point + before, trace_point + lift + before)?,
        line(Vec3::new(axis.x, CUT, depth) + before, Vec3::new(axis.x, CUT, depth) + lift + before)?,
    ];
    let helps = wires(&mut stage.shapes, &helps, 0.3)?;
    stage.mark("Helping lines", helps)?;
    let marks = dots(&mut stage.shapes, &[Vec3::new(axis.x, CUT, depth) + before, probe + before], 2.4)?;
    stage.mark("Sketch points", marks)?;

    // The drawing itself, lifted above the insert.
    let up = |x: f64, y: f64| Vec3::new(x, y, depth) + lift;
    let ends = [low, high].map(|point| sketch.points[point].at);
    let tip = sketch.points[tip].at;
    let lines = [
        line(up(edge, CUT), up(edge, SIZE.y))?,
        line(up(ends[0].x, CUT), up(ends[1].x, SIZE.y))?,
        line(up(0.0, SIZE.y), up(SIZE.x, SIZE.y))?,
        line(up(SIZE.x, SIZE.y), up(SIZE.x, CUT))?,
        line(up(0.0, CUT), up(SIZE.x, CUT))?,
    ];
    let shown = wires(&mut stage.shapes, &lines, 0.8)?;
    stage.mark("Drawing: trace of the wall, channel line and edges", shown)?;
    let sizes = [
        dimension_line(stage, up(edge, 68.0), up(ends[0].x, 68.0))?,
        dimension_line(stage, up(edge, 52.0), up(tip.x, 52.0))?,
    ];
    let point = dots(&mut stage.shapes, &[up(tip.x, tip.y)], 3.2)?;
    stage.mark("Drawing: sizes in the sketch", together(&sizes)?)?;
    stage.mark("Drawing: sensor point", point)
}
