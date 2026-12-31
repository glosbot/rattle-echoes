// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A teapot seen by one eye through a pane, as painters drew in perspective.

use super::{bars, board, dashed, ink, is_circle, placed, show, sorted, strung, total};
use crate::draw::{arc, at, border, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Vec2, Vec3,
    curve::{Curve, Segment},
    cut,
    drawing::{Kind, View, hidden_lines},
    join,
    solid::{PathCorners, Pipe, PipeSection, Revolve, pipe, revolve, sphere},
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "teapot",
    name: "Teapot seen through a pane",
    about: "One eye looks at a teapot through a clear pane. On the pane lies the picture it sees, in perspective. The \
            operation finds the outlines of the round faces, where the look only just touches them, and cuts them and \
            the edges where the pot itself comes before them. The same outlines lie in orange on the pot.",
    look_at: "The orange lines on the pot are where the eye sees it turn away; they are not edges of the pot. Follow a \
              sight ray from the small ball through the pane to the pot. Move the eye and lines and picture follow.",
    variants: &[
        "outlines of round faces (silhouettes)",
        "visible and hidden edges of a body from any direction, as exact curves",
    ],
    settings: &[
        Setting::angle("around", "Eye to the left or the right", -35.0, -70.0, 10.0),
        Setting::angle("height", "Eye above the table", 22.0, 5.0, 50.0),
        Setting::length("far", "Distance of the eye", 340.0, 280.0, 600.0),
        Setting::switch("hidden", "Hidden lines", false),
    ],
    build,
};

/// The point the eye looks at.
const MIDDLE: Vec3 = Vec3::new(6.0, 0.0, 44.0);
/// The pane stands at this share of the way from the eye to the pot.
const SHARE: f64 = 0.6;
/// The knob on the lid: a ball and its middle.
const KNOB: Vec3 = Vec3::new(0.0, 0.0, 93.0);
const RADIUS: f64 = 8.0;
/// Radius of the stem that carries it, which goes into the ball from below.
const STEM: f64 = 2.4;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (around, height, far) = (values.angle("around")?, values.angle("height")?, values.number("far")?);
    stage.step("Teapot", "A turned belly with its lid and knob, a spout and a handle, all one body.");
    let pot = teapot(&mut stage.shapes)?;
    stage.show("Teapot", Look::Blue, pot.clone())?;

    stage.step("Eye and pane", "The eye as a small ball, and a clear pane at half the way to the pot.");
    let back = Vec3::new(around.sin() * height.cos(), -around.cos() * height.cos(), height.sin());
    let eye = MIDDLE + back * far;
    let view = View::from_eye(eye, MIDDLE, Vec3::Z)?;
    let ball = sphere(&mut stage.shapes, eye, 7.0)?;
    stage.show("Eye", Look::Black, ball)?;
    // The pane is the plane of the view, brought towards the eye; the picture shrinks with the way.
    let pane = Frame { origin: eye + (MIDDLE - eye) * SHARE, ..view.place };
    let lines = hidden_lines(&stage.shapes, &[&pot], &view)?;
    let found = sorted(&lines);
    let small = |curves: &[Segment]| -> Result<Vec<Segment>> {
        curves.iter().map(|c| placed(&Frame { origin: Vec3::ZERO, ..Frame::WORLD }, SHARE, 0.0, c)).collect()
    };
    let (seen, hidden) = (small(&found.seen)?, small(&found.hidden)?);
    let mut drawing = echoes_kernel::drawing::Ink::default();
    seen.iter().for_each(|c| drawing.draw(c.clone(), echoes_kernel::drawing::Pen::Visible));
    let [low, high] = drawing.bounds()?.ok_or_else(|| Error::broken("nothing is seen of the pot"))?;
    let edge = Vec2::new(10.0, 10.0);
    let glass = board(&mut stage.shapes, &pane, low - edge, high + edge)?;
    stage.show("Pane", Look::Clear, glass)?;
    let rim = [[0.0, 0.0, 1.0, 0.0], [1.0, 0.0, 1.0, 1.0], [1.0, 1.0, 0.0, 1.0], [0.0, 1.0, 0.0, 0.0]];
    let (a, size) = (low - edge, high - low + edge * 2.0);
    let corner = |u: f64, v: f64| pane.origin + pane.x * (a.x + size.x * u) + pane.y * (a.y + size.y * v);
    let rim = rim.map(|[u, v, s, t]| [corner(u, v), corner(s, t)]);
    let frame = bars(&mut stage.shapes, &rim, 3.0)?;
    show(stage, "Frame of the pane", Look::Wood, frame)?;

    stage.step("Picture", "The lines of the pot as the eye sees them, on the pane.");
    let drawn = ink(&mut stage.shapes, &pane, &seen, 0.9)?;
    show(stage, "Picture, seen lines", Look::Black, drawn)?;
    let shown = values.is_on("hidden")?;
    if shown {
        let dashes = dashed(&hidden, 4.0, 2.0)?;
        let drawn = ink(&mut stage.shapes, &pane, &dashes, 0.6)?;
        show(stage, "Picture, hidden lines", Look::Blue, drawn)?;
    }

    stage.step("Outlines on the pot", "Where the outlines of the picture lie on the pot itself.");
    let outlines = lines.iter().filter(|l| l.kind == Kind::Outline && !l.under && l.curve.length() > 0.5);
    let (mut near, mut behind) = (Vec::new(), Vec::new());
    for line in outlines {
        if line.visible { near.push(line.curve.clone()) } else { behind.push(line.curve.clone()) }
    }
    if let Some(touched) = strung(&mut stage.shapes, &near, 1.3)? {
        stage.mark("Outlines, seen", touched)?;
    }
    if shown {
        let dashes = dashed(&behind, 7.0, 3.0)?;
        let drawn = strung(&mut stage.shapes, &dashes, 0.8)?;
        show(stage, "Outlines, hidden", Look::Red, drawn)?;
    }
    stage.note("Length of the seen outlines on the pot", total(&near), "mm");
    stage.note("Length of the seen lines on the pane", total(&seen), "mm");
    // From the eye the ball on the lid is a circle on it, a little nearer than its middle and a little smaller.
    let gap = (KNOB - eye).length();
    let radius = RADIUS * (1.0 - (RADIUS / gap).powi(2)).sqrt();
    let whole = lines.iter().filter(|l| l.kind == Kind::Outline && is_circle(&l.curve, radius));
    let length = whole.map(|l| l.curve.length()).sum();
    // The circle leans by the angle at which the eye looks down, and passes its lower pole at `past`. Where it
    // comes within `inner` of that pole it runs inside the stem.
    let out = (eye.x - KNOB.x).hypot(eye.y - KNOB.y);
    let past: f64 = ((eye.z - KNOB.z).atan2(out) + (RADIUS / gap).asin()).abs();
    let inner = (STEM / RADIUS).asin();
    // By the triangle on the ball of the eye's direction, the lower pole and a point of the circle.
    let (lean, small) = ((eye.z - KNOB.z).atan2(out), (RADIUS / gap).asin());
    let half =
        if past < inner { ((inner.cos() + small.sin() * lean.sin()) / (small.cos() * lean.cos())).acos() } else { 0.0 };
    stage.proof("Outline of the knob, seen and hidden together", length, "mm", (TAU - 2.0 * half) * radius);

    stage
        .step("Sight rays", "From the eye to the top of the knob, the tip of the spout and the outside of the handle.");
    let aims = [KNOB + view.place.y * radius, Vec3::new(74.0, 0.0, 66.0), Vec3::new(-70.0, 0.0, 44.0)];
    let rays = aims.map(|aim| [eye, aim]);
    let rays = bars(&mut stage.shapes, &rays, 0.8)?;
    show(stage, "Sight rays", Look::Yellow, rays)
}

/// The pot: belly, foot, lid with a ball as knob, spout and handle, standing on z = 0.
fn teapot(shapes: &mut Shapes) -> Result<Body> {
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    // A round belly between a flat foot and a flat neck, and a low dome as lid.
    let (middle, round) = (at(0.0, 36.0), 44.0);
    let angle = |y: f64| ((y - middle.y) / round).asin();
    let foot = at(round * angle(6.0).cos(), 6.0);
    let neck = at(round * angle(68.0).cos(), 68.0);
    // The lid is a piece of a ball whose top lies under the knob.
    let (top, rim) = (84.0, neck.x - 3.0);
    let lid = (rim * rim + (top - neck.y - 4.0).powi(2)) / (2.0 * (top - neck.y - 4.0));
    let lid_middle = at(0.0, top - lid);
    let lid_from = ((neck.y + 4.0 - lid_middle.y) / lid).asin();
    let outline = border([
        line(at(0.0, 0.0), at(foot.x - 4.0, 0.0))?,
        line(at(foot.x - 4.0, 0.0), foot)?,
        arc(middle, round, angle(6.0), angle(68.0)),
        line(neck, at(neck.x, 72.0))?,
        line(at(neck.x, 72.0), at(rim, 72.0))?,
        arc(lid_middle, lid, lid_from, FRAC_PI_2),
        line(at(0.0, top), at(0.0, 0.0))?,
    ]);
    let turn = Revolve { place: upright, borders: &[outline], axis, start: 0.0, end: TAU, solid: true };
    let belly = revolve(shapes, &turn)?;
    let stem = rod(shapes, Vec3::new(0.0, 0.0, 80.0), KNOB, STEM)?;
    let knob = sphere(shapes, KNOB, RADIUS)?;
    // The handle: most of a circle whose ends go into the belly.
    let handle = tube(shapes, Vec3::new(-44.0, 0.0, 44.0), 22.0, (58.0, 302.0), 9.0)?;
    // The spout: an arc that leaves the belly low and ends upright, with its bore.
    let centre = Vec3::new(78.0, 0.0, 26.0);
    let spout = tube(shapes, centre, 42.0, (95.0, 180.0), 14.0)?;
    let all = join(shapes, &[&belly, &stem, &knob, &handle, &spout])?;
    let bore = tube(shapes, centre, 42.0, (88.0, 130.0), 8.0)?;
    cut(shapes, &all, &[&bore])
}

/// A round rod bent along a part of a circle in the upright plane y = 0, with angles in degrees from x towards z.
fn tube(shapes: &mut Shapes, centre: Vec3, radius: f64, angles: (f64, f64), size: f64) -> Result<Body> {
    let frame = Frame { origin: centre, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let way =
        Segment { curve: Curve::Circle { frame, radius }, start: angles.0.to_radians(), end: angles.1.to_radians() };
    let section = PipeSection::Round;
    let bent =
        Pipe { path: std::slice::from_ref(&way), section, size, wall: None, corners: PathCorners::Cut, part: 1.0 };
    pipe(shapes, &bent)
}
