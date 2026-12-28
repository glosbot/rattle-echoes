// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A moulding around an arched mirror: its path has corners where straight runs meet an arc, or where two arcs meet.

use crate::draw::{arc, at, block, border, line, polygon, raise, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3, common,
    curve::Segment,
    cut, measure, moved,
    solid::{Sweep, sweep},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "mirror",
    name: "Table mirror with an arched frame",
    about: "One moulding, carried around the mirror along a single closed path. The straight sides meet the arch in a \
            corner. There the moulding of the side and that of the arc both go on straight ahead until they meet, so that \
            every edge of the profile runs through, and nothing has to be sawn or filled.",
    look_at: "Look at the two shoulders, and at the one that is cut out beside the mirror: the profile turns along the \
              orange line. Raise the arch: above 70 mm the shoulders become smooth, and two arcs meet in a point at the top.",
    variants: &["path with a corner beside a curve"],
    settings: &[
        Setting::length("rise", "Rise of the arch", 32.0, 20.0, 100.0),
        Setting::length("wide", "Width of the moulding", 18.0, 12.0, 26.0),
        Setting::length("side", "Height of the straight sides", 120.0, 80.0, 160.0),
    ],
    build,
};

/// Half the width of the glass.
const HALF: f64 = 70.0;
/// The steps of the moulding from the back to the front: how thick each is, and between which distances from the edge of
/// the glass it lies, as parts of the width.
const STEPS: [(f64, [f64; 2]); 3] = [(8.0, [0.0, 1.0]), (6.0, [0.15, 0.85]), (4.0, [0.35, 0.65])];

/// The arch above the glass: one arc over both sides, or two that meet in a point when it is higher than half its width.
struct Arch {
    /// How far the centre of the arc on the one side lies across the middle, and how high.
    across: f64,
    centre: f64,
    radius: f64,
    /// Where the arc begins and ends, as angles.
    ends: [f64; 2],
    /// Where the arch begins.
    side: f64,
}

impl Arch {
    fn new(rise: f64, side: f64) -> Arch {
        if rise > HALF {
            let across = (rise * rise - HALF * HALF) / (2.0 * HALF);
            return Arch { across, centre: side, radius: HALF + across, ends: [0.0, rise.atan2(across)], side };
        }
        let radius = (rise * rise + HALF * HALF) / (2.0 * rise);
        let end = (radius - rise).atan2(HALF);
        Arch { across: 0.0, centre: side + rise - radius, radius, ends: [end, PI - end], side }
    }

    /// The edge of the glass, counter-clockwise from the lower corner.
    fn edge(&self) -> Result<Vec<Segment>> {
        let (left, right) = (at(-HALF, self.side), at(HALF, self.side));
        let [from, to] = self.ends;
        let mut edge = vec![line(at(-HALF, 0.0), at(HALF, 0.0))?, line(at(HALF, 0.0), right)?];
        edge.push(arc(at(-self.across, self.centre), self.radius, from, to));
        if self.across > 0.0 {
            edge.push(arc(at(self.across, self.centre), self.radius, PI - to, PI - from));
        }
        edge.push(line(left, at(-HALF, 0.0))?);
        Ok(edge)
    }

    /// How far the path turns in a corner beside a curve.
    fn turn(&self) -> f64 {
        if self.across > 0.0 { PI - 2.0 * self.ends[1] } else { self.ends[0] }
    }

    /// Where both runs meet beside the last arc, at this distance outside of the edge. Both go on straight, so that lies
    /// half way between their directions.
    fn meet(&self, out: f64) -> Vec3 {
        let (corner, half) = if self.across > 0.0 {
            (at(0.0, self.centre + (self.radius.powi(2) - self.across.powi(2)).sqrt()), PI / 2.0)
        } else {
            (at(-HALF, self.side), PI - self.turn() / 2.0)
        };
        corner + at(half.cos(), half.sin()) * (out / (self.turn() / 2.0).cos())
    }

    /// The area between the edge and the line at this distance outside of it: a strip beside every run, a little more
    /// around the arcs, and a kite in each corner.
    fn strip(&self, out: f64) -> f64 {
        let arcs = if self.across > 0.0 { 2.0 } else { 1.0 };
        let around = arcs * (self.ends[1] - self.ends[0]);
        let corners = 2.0 + (3.0 - arcs) * (self.turn() / 2.0).tan();
        out * (2.0 * HALF + 2.0 * self.side + around * self.radius) + out * out * (around / 2.0 + corners)
    }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wide, side) = (values.number("wide")?, values.number("side")?);
    let arch = Arch::new(values.number("rise")?, side);
    // The mirror stands. Its plane is seen from behind, so that the profile grows to the front.
    let front = |ahead: f64| Matrix { x: -Vec3::X, y: Vec3::Z, z: Vec3::Y, origin: Vec3::Y * -ahead };
    let lost = || Error::broken("the axes of the plane do not fit");
    let edge = arch.edge()?;
    let path = edge.iter().map(|piece| piece.moved(&front(0.0)).ok_or_else(lost)).collect::<Result<Vec<_>>>()?;

    stage.step("Path", "The edge of the glass: a line below, two straight sides, and the arch.");
    let wire = wires(&mut stage.shapes, &path, 1.0)?;
    stage.tool("Path", wire)?;

    stage.step(
        "Frame",
        format!("A profile with steps, {wide} mm wide and 18 mm deep, carried around once and back to where it began."),
    );
    // Up the inner side of the steps and down the outer one
    let (mut inner, mut outer, mut ahead) = (Vec::new(), Vec::new(), 0.0);
    for (thick, [from, to]) in STEPS {
        for ahead in [ahead, ahead + thick] {
            inner.push(at(from * wide, ahead));
            outer.push(at(to * wide, ahead));
        }
        ahead += thick;
    }
    inner.reverse();
    let profile = [outer, inner].concat();
    let place = Frame::new(path[0].start_point(), -Vec3::X, -Vec3::Z).ok_or_else(lost)?;
    let borders = [polygon(&profile)?];
    let step =
        Sweep { place, borders: &borders, path: &path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true };
    let frame = sweep(&mut stage.shapes, &step)?;
    let layers = STEPS.map(|(thick, [from, to])| thick * (arch.strip(to * wide) - arch.strip(from * wide)));
    stage.proof("Volume of the frame", measure(&stage.shapes, &frame)?.volume, "mm³", layers.iter().sum());
    stage.note("Turn of the path beside the arc", arch.turn().to_degrees(), "deg");
    stage.show("Frame", Look::Brass, frame.clone())?;

    stage.step("Glass and foot", "The glass is the area inside the path. The frame stands in a slot of the foot.");
    let behind = Frame { x: -Vec3::X, y: Vec3::Z, z: Vec3::Y, origin: Vec3::Y * -6.0 };
    let glass = raise(&mut stage.shapes, &behind, &[border(edge)], 4.0)?;
    stage.show("Glass", Look::Aluminium, glass)?;
    let low = -wide - 14.0;
    let foot = block(&mut stage.shapes, Vec3::new(-62.0, -50.0, low), Vec3::new(62.0, 32.0, 6.0 - wide))?;
    let foot = cut(&stage.shapes, &foot, &[&frame])?;
    stage.show("Foot", Look::Wood, foot)?;

    stage.step("Corner cut out", "A corner beside the arc once more, cut out of the frame and moved to the side.");
    let about = front(0.0).point(arch.meet(0.0));
    let room = Vec3::new(1.6 * wide, 30.0, 1.6 * wide);
    let window = block(&mut stage.shapes, about - room, about + room)?;
    let piece = common(&stage.shapes, &[&frame, &window])?;
    let aside = Vec3::new(150.0, -40.0, low + room.z) - about;
    let piece = moved(&mut stage.shapes, &piece, &Matrix { origin: aside, ..Matrix::IDENTITY })?;
    stage.show("Corner, cut out", Look::Copper, piece)?;
    let turned = profile.iter().map(|point| front(point.y).point(arch.meet(point.x)) + aside).collect::<Vec<_>>();
    let around = polygon(&turned)?;
    let mitre = wires(&mut stage.shapes, around.iter().map(|(_, piece)| piece), 1.0)?;
    stage.mark("Where both runs meet", mitre)
}
