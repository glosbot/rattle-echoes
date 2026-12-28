// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two equal elliptic wheels that turn on shafts in one focus each and roll on each other.

use crate::draw::{at, block, dots, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3, join, measure, moved,
    sketch::{
        Drawing, areas,
        shapes::{circle, ellipse, ellipse_between, ellipse_swept, line},
    },
};
use std::f64::consts::{FRAC_PI_6, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "rolling_wheels",
    name: "Elliptic rolling wheels",
    about: "Two equal ellipses, each on a shaft in one of its focal points, roll on each other without slipping. The \
            first turns evenly, the second now slowly and now fast. A rod of fixed length joins the two other focal \
            points, so the wheels stay in touch.",
    look_at: "Turn the crank: the wheels touch in every position, at a point on the line between the shafts. The orange \
              lines beside them are the two bare ellipses with their focal points. The windows are pieces of smaller ellipses.",
    variants: &["whole", "a piece by angles, a piece by its ends"],
    settings: &[
        Setting::angle("turn", "Turn of the crank", 55.0, -115.0, 115.0),
        Setting::factor("round", "Short axis as part of the long one", 0.68, 0.65, 0.9),
        Setting::length("thick", "Thickness of the wheels", 9.0, 6.0, 14.0),
    ],
    build,
};

/// Half of the long axis. The shafts are twice this apart.
const A: f64 = 60.0;
/// The radius of the shafts, of the pins of the rod, and of the holes that they go through.
const SHAFT: f64 = 4.0;
const PIN: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turn, thick) = (values.angle("turn")?, values.number("thick")?);
    let b = A * values.number("round")?;
    let c = (A * A - b * b).sqrt();
    // The wheels stand upright: x of the sketch runs to the right, y up, and z to the one who looks.
    let front = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let way = |angle: f64| at(angle.cos(), angle.sin());

    // The fixed shafts f1 and f2, and the free focal points g1 and g2. The second free point lies 2a from the first
    // and 2c from its own shaft, on the side where the bars of the linkage cross.
    let (f1, f2) = (Vec3::ZERO, at(2.0 * A, 0.0));
    let g1 = way(turn) * (2.0 * c);
    let across = (f2 - g1).unit().unwrap_or(Vec3::X);
    let parallel = f2 + g1 - f1;
    let v = parallel - g1;
    let g2 = g1 + across * (2.0 * v.dot(across)) - v;
    let psi = (g2 - f2).y.atan2((g2 - f2).x);
    let centres = [way(turn) * c, f2 + way(psi) * c];
    let lean = [turn, psi];
    let foci = [[f1, g1], [f2, g2]];

    stage.step(
        "Ellipses",
        format!(
            "Two ellipses of {} x {b:.1} mm. Each turns about one focal point; the two points are 120 mm apart.",
            2.0 * A
        ),
    );
    let mut bare = Drawing::default();
    let mut outlines = Vec::new();
    for i in 0..2 {
        let n = ellipse(&mut bare, centres[i], way(lean[i]) * A, b)?;
        outlines.push(bare.segment(n)?);
    }

    stage.step(
        "Windows",
        "Two windows in each wheel: the outer edge is a piece by angles, the inner one a piece by its ends.",
    );
    let (from, to) = (FRAC_PI_6, 5.0 * FRAC_PI_6);
    // The parameter of the ellipse in the direction of an angle.
    let parameter = |angle: f64| (A * angle.sin()).atan2(b * angle.cos());
    let sector = (0.75 * 0.75 - 0.4 * 0.4) * A * b * (parameter(to) - parameter(from)) / 2.0;
    let mut faces = Vec::new();
    for i in 0..2 {
        let (middle, major) = (centres[i], way(lean[i]) * A);
        let mut sketch = Drawing::default();
        ellipse(&mut sketch, middle, major, b)?;
        circle(&mut sketch, foci[i][0], SHAFT + 0.05)?;
        circle(&mut sketch, foci[i][1], PIN + 0.05)?;
        for half_turn in [0.0, PI] {
            let outer = ellipse_swept(&mut sketch, middle, major * 0.75, b * 0.75, from + half_turn, to - from)?;
            let ends = [from, to].map(|angle| middle + way(lean[i] + half_turn + angle) * 10.0);
            let inner = ellipse_between(&mut sketch, middle, major * 0.4, b * 0.4, ends)?;
            let (outer, inner) = (sketch.segment(outer)?, sketch.segment(inner)?);
            line(&mut sketch, outer.start_point(), inner.start_point())?;
            line(&mut sketch, outer.end_point(), inner.end_point())?;
        }
        let face = areas(&sketch)?.into_iter().max_by_key(|area| area.borders.len());
        faces.push(face.ok_or_else(|| Error::broken("the wheel has no face"))?);
    }

    stage.step("Wheels", format!("Both faces are pushed out to {thick} mm. They touch at one point."));
    let holes = PI * ((SHAFT + 0.05).powi(2) + (PIN + 0.05).powi(2));
    let exact = (PI * A * b - 2.0 * sector - holes) * thick;
    for (i, (name, look)) in [("Driving wheel", Look::Brass), ("Driven wheel", Look::Steel)].into_iter().enumerate() {
        let wheel = raise(&mut stage.shapes, &front, &faces[i].borders, thick)?;
        stage.proof(
            format!("Volume of the {}", name.to_lowercase()),
            measure(&stage.shapes, &wheel)?.volume,
            "mm³",
            exact,
        );
        stage.show(name, look, wheel)?;
    }
    // Where the wheels touch: on the line between the shafts, as far from the first one as its ellipse reaches there.
    let e = c / A;
    let reach = b * b / A / (1.0 - e * turn.cos());
    let touch = at(reach, 0.0);
    let gap = (outlines[1].curve.point(outlines[1].curve.nearest(touch)) - touch).length();
    stage.proof("Gap between the wheels where they touch", gap, "mm", 0.0);
    stage.proof("Distance of the two free focal points", (g2 - g1).length(), "mm", 2.0 * A);
    stage.note("Turn of the second wheel", (PI - psi.abs()).to_degrees(), "deg");

    stage.step("Rod and pins", "A flat rod of 120 mm joins the free focal points, in front of the wheels.");
    let layer = |z: f64| Frame { origin: front.z * z, ..front };
    let dir = (g2 - g1) / (2.0 * A);
    let side = at(-dir.y, dir.x) * 5.0;
    let angle = dir.y.atan2(dir.x);
    let outline = crate::draw::border([
        crate::draw::line(g1 - side, g2 - side)?,
        crate::draw::arc(g2, 5.0, angle - PI / 2.0, angle + PI / 2.0),
        crate::draw::line(g2 + side, g1 + side)?,
        crate::draw::arc(g1, 5.0, angle + PI / 2.0, angle + 1.5 * PI),
    ]);
    let bores = [outline, crate::draw::round_hole(g1, PIN + 0.05), crate::draw::round_hole(g2, PIN + 0.05)];
    let bar = raise(&mut stage.shapes, &layer(thick + 2.0), &bores, 5.0)?;
    stage.show("Coupling rod", Look::Red, bar)?;
    let mut pins = Vec::new();
    for g in [g1, g2] {
        let shank = rod(&mut stage.shapes, front.point(g), front.point(g + Vec3::Z * (thick + 7.0)), PIN)?;
        let low = front.point(g + Vec3::Z * (thick + 7.0));
        let head = rod(&mut stage.shapes, low, low + front.z * 2.0, 5.0)?;
        pins.push(join(&stage.shapes, &[&shank, &head])?);
    }
    stage.show("Pins of the rod", Look::Black, together(&pins)?)?;

    stage
        .step("Shafts and crank", "The first shaft comes forward and carries the crank. The second ends at its wheel.");
    let mut shafts = Vec::new();
    for (f, out) in [(f1, thick + 12.0), (f2, thick)] {
        let shank = rod(&mut stage.shapes, front.point(f - Vec3::Z * 13.0), front.point(f + Vec3::Z * out), SHAFT)?;
        let low = front.point(f + Vec3::Z * out);
        let cap = rod(&mut stage.shapes, low, low + front.z * 1.5, 7.0)?;
        shafts.push(join(&stage.shapes, &[&shank, &cap])?);
    }
    stage.show("Shafts", Look::Black, together(&shafts)?)?;
    let knob = way(turn - PI / 2.0) * 32.0;
    let arm = crate::draw::border([
        crate::draw::line(way(turn) * -6.0, knob + way(turn) * -6.0)?,
        crate::draw::arc(knob, 6.0, turn - PI, turn),
        crate::draw::line(knob + way(turn) * 6.0, way(turn) * 6.0)?,
        crate::draw::arc(f1, 6.0, turn, turn + PI),
    ]);
    let out = thick + 13.6;
    let arm = raise(&mut stage.shapes, &layer(out), &[arm], 4.0)?;
    let grip = rod(
        &mut stage.shapes,
        front.point(knob + Vec3::Z * (out + 4.0)),
        front.point(knob + Vec3::Z * (out + 20.0)),
        4.5,
    )?;
    stage.show("Crank arm", Look::Aluminium, arm)?;
    stage.show("Crank grip", Look::Wood, grip)?;

    stage.step("Stand", "A bar holds the two shafts, on two posts and a foot, behind the wheels.");
    let back = layer(-12.0);
    let bar = crate::draw::rounded_rectangle(at(-13.0, -13.0), at(2.0 * A + 13.0, 13.0), 12.0)?;
    let bores = [bar, crate::draw::round_hole(f1, SHAFT + 0.05), crate::draw::round_hole(f2, SHAFT + 0.05)];
    let mut stand = raise(&mut stage.shapes, &back, &bores, 8.0)?;
    let low = -(A * (1.0 + e) + 14.0);
    for x in [0.35 * A, 1.65 * A] {
        let post = block(&mut stage.shapes, Vec3::new(x - 7.0, 4.0, low), Vec3::new(x + 7.0, 12.0, -12.5))?;
        stand = join(&stage.shapes, &[&stand, &post])?;
    }
    let foot = block(&mut stage.shapes, Vec3::new(-15.0, -22.0, low - 10.0), Vec3::new(2.0 * A + 15.0, 24.0, low))?;
    stand = join(&stage.shapes, &[&stand, &foot])?;
    stage.show("Stand", Look::Wood, stand)?;

    stage.step("The sketch", "The bare ellipses with their four focal points, beside the wheels.");
    let above = Matrix { x: front.x, y: front.y, z: front.z, origin: Vec3::new(-195.0, 0.0, -35.0) };
    let body = wires(&mut stage.shapes, &outlines, 2.2)?;
    let body = moved(&mut stage.shapes, &body, &above)?;
    stage.mark("Ellipses of the sketch", body)?;
    let points = dots(&mut stage.shapes, &[f1, g1, f2, g2], 7.0)?;
    let points = moved(&mut stage.shapes, &points, &above)?;
    stage.mark("Focal points", points)
}
