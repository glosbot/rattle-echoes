// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pipes that pass each other are braced where they come closest.

use crate::draw::{block, circle, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{
        Curve, Segment, Spline,
        curve_tools::{Shape, near},
    },
    solid::{PathCorners, Pipe, PipeSection, pipe},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "pipe_spacers",
    name: "Spacers between pipes that pass each other",
    about: "Three pipes pass each other without meeting. To keep them from shaking, a spacer with two clamps goes \
            where two of them come closest. There the spacer is shortest, and it stands square on both pipes.",
    look_at: "Turn the upper pipe or raise it: every clamp slides to the new closest place. Between the two straight \
              pipes the length is also worked out by the formula for two skew lines.",
    variants: &["two curves, curve and surface, two surfaces: all places, exactly"],
    settings: &[
        Setting::angle("angle", "Angle of the upper pipe", 75.0, 65.0, 115.0),
        Setting::length("height", "Height of the upper pipe", 135.0, 110.0, 160.0),
        Setting::length("riser", "Place of the bent pipe", 75.0, 55.0, 100.0),
    ],
    build,
};

/// The radius of a pipe and of a clamp around it, and the width of a clamp.
const PIPE: f64 = 9.0;
const CLAMP: f64 = 14.5;
const WIDE: f64 = 16.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, height) = (values.angle("angle")?, values.number("height")?);
    let riser = values.number("riser")?;
    let straight = |from: Vec3, to: Vec3| crate::draw::line(from, to);

    stage.step("Floor", "A plate on which the posts stand.");
    let body = block(&mut stage.shapes, Vec3::new(-180.0, -110.0, -10.0), Vec3::new(180.0, 110.0, 0.0))?;
    stage.show("Floor", Look::Grey, body)?;

    stage.step("Pipes", "A long low pipe, a high one across it, and one that rises from the floor in a bend.");
    let low = straight(Vec3::new(-165.0, -35.0, 55.0), Vec3::new(165.0, -35.0, 55.0))?;
    let way = Vec3::new(angle.cos(), angle.sin(), 0.0);
    let middle = Vec3::new(-55.0, 0.0, height);
    let high = straight(middle - way * 105.0, middle + way * 105.0)?;
    let points = [
        (0.0, 90.0, 0.0),
        (-2.0, 88.0, 60.0),
        (-10.0, 76.0, 128.0),
        (-36.0, 52.0, 176.0),
        (-80.0, 24.0, 198.0),
        (-135.0, 0.0, 202.0),
        (-190.0, -14.0, 202.0),
    ];
    let points: Vec<Vec3> = points.iter().map(|&(x, y, z)| Vec3::new(riser + x, y, z)).collect();
    let spline = Spline::through(&points, Some(Vec3::Z), None).map_err(Error::refused)?;
    let (start, end) = spline.domain();
    let bent = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
    let pipes = [("Low pipe", Look::Steel, &low), ("High pipe", Look::Copper, &high), ("Bent pipe", Look::Blue, &bent)];
    for (name, look, path) in pipes {
        let step = Pipe {
            path: std::slice::from_ref(path),
            section: PipeSection::Round,
            size: 2.0 * PIPE,
            wall: Some(2.0),
            corners: PathCorners::Cut,
            part: 1.0,
        };
        let body = pipe(&mut stage.shapes, &step)?;
        stage.show(name, look, body)?;
    }

    stage.step("Posts", "Under both ends of the straight pipes.");
    let mut posts = Vec::new();
    for end in [low.start_point(), low.end_point(), high.start_point(), high.end_point()] {
        // A little inside the end of the pipe.
        let at = Vec3::new(end.x * 0.97, end.y * 0.97, 0.0);
        posts.push(rod(&mut stage.shapes, at, at + Vec3::Z * (end.z - PIPE), 5.0)?);
    }
    stage.show("Posts", Look::Grey, together(&posts)?)?;

    stage.step("Spacers", "For each pair of pipes the two nearest places; a clamp around each and a bar between them.");
    let names = ["low and high", "low and bent", "high and bent"];
    for (name, (one, two)) in names.into_iter().zip([(&low, &high), (&low, &bent), (&high, &bent)]) {
        let found = near(Shape::Curve(one), Shape::Curve(two))?;
        let spot = *found.nearest().ok_or_else(|| Error::broken("two pipes have no nearest places"))?;
        let [p, q] = spot.points;
        let across = (q - p).unit().ok_or_else(|| Error::refused("two pipes run into each other"))?;
        let mut clamps = Vec::new();
        for (curve, at, place) in [(one, spot.at[0][0], p), (two, spot.at[1][0], q)] {
            let along = curve.curve.derivatives(at)[1].unit().ok_or_else(|| Error::broken("no direction"))?;
            stage.proof(
                format!("Bar square to a pipe, {name} (sine) {}", clamps.len() + 1),
                across.cross(along).length(),
                "",
                1.0,
            );
            let frame = Frame::new(place - along * (WIDE / 2.0), along, across)
                .ok_or_else(|| Error::broken("a clamp without a plane"))?;
            let ring = [circle(Vec3::ZERO, CLAMP), round_hole(Vec3::ZERO, PIPE)];
            clamps.push(raise(&mut stage.shapes, &frame, &ring, WIDE)?);
        }
        stage.show(format!("Clamps, {name}"), Look::Brass, together(&clamps)?)?;
        let bar = rod(&mut stage.shapes, p + across * (CLAMP - 0.3), q - across * (CLAMP - 0.3), 4.5)?;
        stage.mark(format!("Shortest way, {name}"), bar)?;
        stage.note(format!("Distance of the middles, {name}"), spot.distance, "mm");
        if name == "low and high" {
            // Two skew lines: the part of the way between any two of their points that is square to both.
            let normal = Vec3::X.cross(way);
            let formula = (middle - low.start_point()).dot(normal).abs() / normal.length();
            stage.proof("The same by the formula for skew lines", spot.distance, "mm", formula);
        }
    }
    Ok(())
}
