// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A set square with engraved marks: every mark is one line of the sketch, most of them drawn from their middle.

use crate::draw::{self, at, block, polygon, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Vec3,
    curve::Segment,
    cut,
    edge::{Bevel, BevelSize, chamfer},
    measure,
    sketch::{
        Drawing, areas,
        shapes::{line, line_by_middle, outline},
    },
    solid::{Extrude, extrude},
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "set_square",
    name: "Set square",
    about: "A set square with a ruler along its long edge and a protractor around its middle. A short line makes each \
            mark: a ruler mark is drawn from its middle and its end on the edge, a protractor ray between two points. \
            The marks are cut into the face and filled black.",
    look_at: "The orange wires above are the sketch: the triangle, its window and one line for each mark. Change the space \
              between the marks or the angle of the triangle.",
    variants: &["between two points", "by its middle and one end"],
    settings: &[
        Setting::angle("angle", "Angle at the left corner", 45.0, 30.0, 60.0),
        Setting::length("space", "Space between ruler marks", 3.0, 2.0, 5.0),
        Setting::count("rays", "Degrees between protractor rays", 10, 5, 15),
        Setting::length("thick", "Thickness", 4.0, 3.0, 6.0),
    ],
    build,
};

/// Length of the long edge, width of a mark and depth of its groove.
const LENGTH: f64 = 200.0;
const WIDE: f64 = 0.7;
const DEEP: f64 = 0.8;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, space) = (values.angle("angle")?, values.number("space")?);
    let (step, thick) = (values.count("rays")?, values.number("thick")?);
    let half = LENGTH / 2.0;
    // The set square stands upright: x of the sketch is x, y of the sketch is up, and its front looks to the viewer.
    let frame = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no frame"))?;

    stage.step("Sketch of the triangle", "Lines between two points: the three sides, and three more for the window.");
    let apex = at(-half + LENGTH * angle.cos() * angle.cos(), LENGTH * angle.sin() * angle.cos());
    let corners = [at(-half, 0.0), at(half, 0.0), apex];
    // The protractor lies on a half circle that stays inside of the legs, and the window inside of that.
    let radius = half * angle.sin().min(angle.cos()) - 6.0;
    let top = radius - 16.0;
    let window = [at(-0.75 * top, 13.0), at(0.75 * top, 13.0), at(0.0, top)];
    let mut shape = Drawing::default();
    outline(&mut shape, &corners, true)?;
    outline(&mut shape, &window, true)?;
    let found = areas(&shape)?;
    let plate = found.iter().max_by_key(|a| a.borders.len()).ok_or_else(|| Error::broken("no area"))?;
    let slab = Extrude {
        place: frame,
        borders: &plate.borders,
        start: -thick / 2.0,
        end: thick / 2.0,
        taper: [0.0; 2],
        solid: true,
    };
    let blank = extrude(&mut stage.shapes, &slab)?;
    let size = |c: &[Vec3; 3]| (c[1] - c[0]).cross(c[2] - c[0]).length() / 2.0;
    let area = size(&corners) - size(&window);
    stage.proof("Volume of the blank", measure(&stage.shapes, &blank)?.volume, "mm³", area * thick);
    stage.before("Blank", blank.clone())?;

    stage.step(
        "Ruler marks",
        format!("A line for each mark, every {space} mm. Each is drawn from its middle and its end on the long edge."),
    );
    let mut marks = Drawing::default();
    let mut total = 0.0;
    let count = (half / space) as i32;
    for i in -count..=count {
        let x = f64::from(i) * space;
        let long = match i.rem_euclid(5) {
            0 => 9.0,
            _ => 5.0,
        };
        // Only where the triangle is high enough for the mark.
        if ((x + half) * angle.tan()).min((half - x) / angle.tan()) < long + 2.5 {
            continue;
        }
        line_by_middle(&mut marks, at(x, long / 2.0), at(x, 0.0))?;
        total += long;
    }

    stage.step("Protractor rays", format!("A line between two points for every {step} degrees, from 20 to 160."));
    for number in 0..=(140 / step) {
        let turn = f64::from(20 + number * step).to_radians();
        let ray = at(turn.cos(), turn.sin());
        let long = match number % 3 {
            0 => 10.0,
            _ => 6.0,
        };
        line(&mut marks, ray * (radius - long), ray * radius)?;
        total += long;
    }

    stage.step("Engrave", format!("Around each line a groove, {WIDE} mm wide and {DEEP} mm deep, filled with black."));
    let front = draw::level(thick / 2.0 - DEEP);
    let mut tools = Vec::new();
    for number in 0..marks.curves.len() as u32 {
        let piece = marks.segment(number)?;
        let (from, to) = (piece.start_point(), piece.end_point());
        let side = (to - from).cross(Vec3::Z) * (WIDE / 2.0 / (to - from).length());
        let outline = polygon(&[from + side, to + side, to - side, from - side])?;
        // The groove in the coordinates of the sketch, then stood up with the frame.
        let place = Frame { origin: frame.point(front.origin), ..frame };
        tools.push(raise(&mut stage.shapes, &place, &[outline], DEEP)?);
    }
    let engraved = cut(&stage.shapes, &blank, &tools.iter().collect::<Vec<_>>())?;
    let taken = measure(&stage.shapes, &blank)?.volume - measure(&stage.shapes, &engraved)?.volume;
    stage.proof("Volume of the grooves", taken, "mm³", total * WIDE * DEEP);
    stage.show("Black marks", Look::Black, together(&tools)?)?;

    stage.step("Bevel the legs", "A small bevel along both short sides, on the front.");
    let bevelled = bevel(stage, &engraved, &frame, thick, [angle, apex.x])?;
    stage.show("Set square", Look::Yellow, bevelled)?;

    stage.step("Stand", "A board with a rail behind and two brass pins in front holds the set square upright.");
    let board = block(&mut stage.shapes, Vec3::new(-half - 12.0, -20.0, -12.0), Vec3::new(half + 12.0, 26.0, 0.0))?;
    let rail = block(&mut stage.shapes, Vec3::new(-half - 2.0, thick / 2.0, 0.0), Vec3::new(half + 2.0, 12.0, 9.0))?;
    stage.show("Board", Look::Wood, echoes_kernel::join(&stage.shapes, &[&board, &rail])?)?;
    let mut pins = Vec::new();
    for x in [-half + 9.0, half - 9.0] {
        let low = Vec3::new(x, -thick / 2.0 - 2.5, 0.0);
        pins.push(rod(&mut stage.shapes, low, low + Vec3::Z * 6.0, 2.5)?);
    }
    stage.show("Pins", Look::Brass, together(&pins)?)?;

    stage.step("The sketch", "The same lines, above the finished part.");
    let above = Vec3::Z * (apex.y + 25.0);
    let mut seen: Vec<Segment> = Vec::new();
    for drawing in [&shape, &marks] {
        for number in 0..drawing.curves.len() as u32 {
            let piece = drawing.segment(number)?;
            let lift = |p: Vec3| frame.point(p) + above;
            seen.push(draw::line(lift(piece.start_point()), lift(piece.end_point()))?);
        }
    }
    let seen = wires(&mut stage.shapes, &seen, 0.8)?;
    stage.mark("Lines of the sketch", seen)
}

/// Bevels the two front edges that run along the legs.
fn bevel(stage: &mut Stage, body: &Body, frame: &Frame, thick: f64, [angle, apex]: [f64; 2]) -> Result<Body> {
    let faces = topology(&stage.shapes, body)?;
    let on_leg = |p: Vec3| {
        let p = frame.local(p);
        let off = match p.x < apex {
            true => (p.x + LENGTH / 2.0) * angle.sin() - p.y * angle.cos(),
            false => (LENGTH / 2.0 - p.x) * angle.cos() - p.y * angle.sin(),
        };
        off.abs() < 0.01 && (p.z - thick / 2.0).abs() < 0.01
    };
    let edges: Vec<u32> = (0..faces.edges.len() as u32)
        .filter(|number| {
            let piece = &faces.edges[*number as usize].curve;
            let (a, b) = (piece.start_point(), piece.end_point());
            on_leg(a) && on_leg(b) && on_leg((a + b) / 2.0) && (b - a).length() > 1.0
        })
        .collect();
    chamfer(&mut stage.shapes, body, &faces, &[Bevel { edges, size: BevelSize::Equal(1.4) }])
}
