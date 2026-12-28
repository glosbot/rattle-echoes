// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A roller coaster model: one closed line in space, cut into pieces of one length that are built one by one.

use crate::draw::{at, rectangle, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    solid::{self, Stand, Sweep, Ways, sweep_by},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "coaster",
    name: "Roller coaster built in pieces",
    about: "The whole track is one closed line with hills. To build it, the operation cuts the line into pieces of one \
            length, so that all rails can be ordered alike and packed flat. A gap between the pieces shows each cut.",
    look_at: "Count the pieces by their two colours. Change their number or the gap, lift every second piece out of \
              the track, or move the place where the first piece begins: it has the brass marker.",
    variants: &["at places along it, a range, turned around, begun elsewhere"],
    settings: &[
        Setting::count("pieces", "Number of rail pieces", 14, 8, 20),
        Setting::length("gap", "Gap between two pieces", 5.0, 1.5, 15.0),
        Setting::length("lift", "Lift every second piece", 0.0, 0.0, 30.0),
        Setting::factor("first", "Where the first piece begins, as a share of the track", 0.0, 0.0, 0.95),
    ],
    build,
};

/// Half the gauge, half the side of a square rail and the distance of the sleepers.
const GAUGE: f64 = 7.0;
const RAIL: f64 = 2.0;
const SLEEPER: f64 = 11.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let count = values.count("pieces")?;
    let (gap, lift, first) = (values.number("gap")?, values.number("lift")?, values.number("first")?);

    stage.step("Ground", "A grey plate under the whole ride.");
    let ground = crate::draw::block(&mut stage.shapes, Vec3::new(-20.0, -30.0, -5.0), Vec3::new(350.0, 200.0, 0.0))?;
    stage.show("Ground", Look::Grey, ground)?;

    stage.step("Line of the ride", "One closed curve with a high hill, a second lower one and a flat station.");
    let drawn = ride()?;
    let line = crate::draw::wires(&mut stage.shapes, [&drawn], 1.0)?;
    stage.tool("Line of the ride", line)?;

    stage.step("Begin elsewhere", "The closed line is made to begin where the first piece is to start.");
    let whole = drawn.length();
    let track = drawn.starting_at(drawn.at_length(first * whole)?)?;
    stage.proof("Length of the track after moving its start", track.length(), "mm", whole);

    let each = whole / f64::from(count);
    stage.step(
        "Cut into pieces",
        format!("Ranges of the line of {:.1} mm each, with {gap} mm left out between two of them.", each - gap),
    );
    let mut all = 0.0;
    for k in 0..count {
        let from = track.at_length(each * f64::from(k) + gap / 2.0)?;
        let to = track.at_length(each * f64::from(k + 1) - gap / 2.0)?;
        let piece = track.cut(from, to)?;
        all += piece.length();
        if k == 0 || k == count / 2 {
            stage.proof(format!("Length of piece {}", k + 1), piece.length(), "mm", each - gap);
        }
        let up = if k % 2 == 1 { lift } else { 0.0 };
        let rails = [-GAUGE, GAUGE].map(|side| rail(&mut stage.shapes, &piece, side, up));
        let rails = rails.into_iter().collect::<Result<Vec<_>>>()?;
        let look = if k % 2 == 0 { Look::Red } else { Look::Yellow };
        stage.show(format!("Rails of piece {}", k + 1), look, together(&rails)?)?;

        let places = piece.every(SLEEPER)?;
        let mut sleepers = Vec::new();
        for &t in &places {
            let point = piece.curve.point(t) + Vec3::Z * (up - RAIL - 1.5);
            let across = direction(&piece, t)?.cross(Vec3::Z).unit().ok_or_else(|| Error::broken("a steep track"))?;
            let ends = [point - across * (GAUGE + 3.0), point + across * (GAUGE + 3.0)];
            sleepers.push(rod(&mut stage.shapes, ends[0], ends[1], 1.3)?);
        }
        stage.show(format!("Sleepers of piece {}", k + 1), Look::Black, together(&sleepers)?)?;
    }
    stage.proof("All pieces and all gaps together", all + gap * f64::from(count), "mm", whole);

    stage.step(
        "Pillars and marker",
        "A pillar under the middle of every piece, and a brass post where the first begins.",
    );
    let mut pillars = Vec::new();
    for k in 0..count {
        let t = track.at_length(each * (f64::from(k) + 0.5))?;
        let point = track.curve.point(t);
        let top = point.z - RAIL - 4.5;
        if top > 3.0 {
            pillars.push(rod(&mut stage.shapes, at(point.x, point.y), Vec3::new(point.x, point.y, top), 3.0)?);
        }
    }
    stage.show("Pillars", Look::White, together(&pillars)?)?;
    let begin = track.start_point();
    let across = direction(&track, track.start)?.cross(Vec3::Z).unit().ok_or_else(|| Error::broken("a steep track"))?;
    let foot = begin + across * 20.0;
    let top = Vec3::new(foot.x, foot.y, begin.z + 22.0);
    let post = rod(&mut stage.shapes, at(foot.x, foot.y), top, 2.5)?;
    let knob = solid::sphere(&mut stage.shapes, top, 6.0)?;
    stage.show("Start marker", Look::Brass, echoes_kernel::join(&stage.shapes, &[&post, &knob])?)?;
    Ok(())
}

/// The closed curve of the ride, a smooth line through points in space.
fn ride() -> Result<Segment> {
    let points = [
        (20.0, 0.0, 25.0),
        (110.0, 0.0, 25.0),
        (210.0, 0.0, 70.0),
        (290.0, 10.0, 115.0),
        (325.0, 85.0, 75.0),
        (285.0, 160.0, 30.0),
        (205.0, 150.0, 65.0),
        (140.0, 120.0, 80.0),
        (80.0, 165.0, 50.0),
        (10.0, 150.0, 30.0),
        (-5.0, 70.0, 45.0),
    ];
    let points = points.map(|(x, y, z)| Vec3::new(x, y, z));
    let spline = Spline::through_closed(&points).map_err(Error::refused)?;
    let (start, end) = spline.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}

fn direction(curve: &Segment, t: f64) -> Result<Vec3> {
    curve.curve.tangent(t).ok_or_else(|| Error::broken("the track stands still"))
}

/// A square rail beside a piece of the line, `side` millimetres from it and `up` millimetres higher.
fn rail(shapes: &mut Shapes, path: &Segment, side: f64, up: f64) -> Result<Body> {
    let way = direction(path, path.start)?;
    let across = way.cross(Vec3::Z).unit().ok_or_else(|| Error::broken("a steep track"))?;
    let place = Frame::new(path.start_point(), way, across).ok_or_else(|| Error::broken("no plane across"))?;
    let (middle, half) = (at(side, up * place.y.z.signum()), at(RAIL, RAIL));
    let borders = [rectangle(middle - half, middle + half)?];
    let sweep = Sweep {
        place,
        borders: &borders,
        path: std::slice::from_ref(path),
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    sweep_by(shapes, &sweep, &Ways { stand: Stand::Upright(Vec3::Z), ..Ways::default() })
}
