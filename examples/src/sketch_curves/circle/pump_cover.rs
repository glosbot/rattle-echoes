// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gear pump with its gasket and cover, all from one layout of circles.

use super::pump_parts::{blended, drilled, screws, wheels};
use crate::draw::{at, border, level, raise, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, join, measure,
    sketch::{
        self, Border, CurveKind, Drawing,
        shapes::{
            self,
            touch::{Demand, circles},
        },
    },
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "pump_cover",
    name: "Gear pump with gasket and cover",
    about: "Two gear wheels carry oil around their housing, and a thin gasket seals the cover. The outline of all \
            three parts is made of circles: one around each wheel and each screw, joined by circles of a given radius \
            that touch two of them. The sight glass is the largest circle that fits between three curves.",
    look_at: "The orange lines show the circles before anything is cut. Change the radius of the blends and watch the \
              notches between the bosses get shallow or deep. Move the parts apart to look inside.",
    variants: &[
        "by centre and radius",
        "through two points, through three points",
        "touching two curves with a given radius",
        "touching three curves (lines, circles, splines)",
        "circle, arc and ellipse through points",
    ],
    settings: &[
        Setting::length("blend", "Radius of the blends", 10.0, 5.0, 16.0),
        Setting::length("apart", "Distance between the parts", 46.0, 30.0, 60.0),
        Setting::length("screw", "Diameter of the screw holes", 8.0, 6.0, 9.0),
    ],
    build,
};

/// The middles of the two wheels, the radius of the housing around them and of the room for them.
const WHEELS: [f64; 2] = [-20.0, 20.0];
const HOUSING: f64 = 31.0;
const ROOM: f64 = 24.0;
/// The radius around each screw, and the screws.
const BOSS: f64 = 9.0;
const SCREWS: [(f64, f64); 6] = [(46.0, -26.0), (46.0, 26.0), (0.0, 40.0), (-46.0, 26.0), (-46.0, -26.0), (0.0, -40.0)];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (blend, apart, screw) = (values.number("blend")?, values.number("apart")?, values.number("screw")? / 2.0);
    let mut sketch = Drawing::default();

    stage.step(
        "Circles",
        "One circle by its centre and radius around each wheel, and one around each screw. These are all the lines of \
         the layout.",
    );
    let body_circles = [
        shapes::circle(&mut sketch, at(WHEELS[0], 0.0), HOUSING)?,
        shapes::circle(&mut sketch, at(WHEELS[1], 0.0), HOUSING)?,
    ];
    let bosses = SCREWS.map(|(x, y)| shapes::circle(&mut sketch, at(x, y), BOSS));
    let bosses = bosses.into_iter().collect::<Result<Vec<_>>>()?;
    let right = body_circles[1];
    let left = body_circles[0];
    // Counter-clockwise around the pump.
    let order =
        [right, bosses[1], right, bosses[2], left, bosses[3], left, bosses[4], left, bosses[5], right, bosses[0]];

    stage.step("Blends", format!("Between each pair a circle of {blend} mm radius that touches both from outside."));
    let (outline, touched) = blended(&mut sketch, &order, blend)?;
    stage.proof("Distance of a blend from the screw it touches", touched, "mm", BOSS + blend);

    stage.step(
        "Housing",
        "The outline, 18 mm high, with room for two wheels. Each room is a circle, and each screw hole too.",
    );
    let deep = raise(&mut stage.shapes, &level(0.0), std::slice::from_ref(&outline), 18.0)?;
    let mut cutters = vec![];
    let mut rooms = vec![];
    for x in WHEELS {
        rooms.push(shapes::circle(&mut sketch, at(x, 0.0), ROOM)?);
    }
    let rooms = [sketch.segment(rooms[0])?, sketch.segment(rooms[1])?];
    for room in &rooms {
        cutters.push(raise(&mut stage.shapes, &level(4.0), &[border([room.clone()])], 30.0)?);
    }
    let layout_end = sketch.curves.len();
    for hole in drilled(&mut sketch, &SCREWS, screw - 0.4)? {
        cutters.push(raise(&mut stage.shapes, &level(4.0), &[hole], 30.0)?);
    }
    let pump = cut(&stage.shapes, &deep, &cutters.iter().collect::<Vec<_>>())?;
    stage.show("Pump housing", Look::Aluminium, pump)?;

    wheels(stage, WHEELS, apart)?;

    stage.step("Gasket", "The same outline, 1.5 mm thick, with the two rooms and the screw holes.");
    let seal = 18.0 + apart;
    let flat = raise(&mut stage.shapes, &level(seal), std::slice::from_ref(&outline), 1.5)?;
    let mut cutters = vec![];
    for room in &rooms {
        cutters.push(raise(&mut stage.shapes, &level(seal - 1.0), &[border([room.clone()])], 4.0)?);
    }
    for hole in drilled(&mut sketch, &SCREWS, screw)? {
        cutters.push(raise(&mut stage.shapes, &level(seal - 1.0), &[hole], 4.0)?);
    }
    let flat = cut(&stage.shapes, &flat, &cutters.iter().collect::<Vec<_>>())?;
    stage.show("Gasket", Look::Red, flat)?;

    let marks = cover(stage, &mut sketch, &outline, &rooms, seal + 1.5 + apart, screw)?;

    screws(stage, &SCREWS, seal + 1.5 + apart + 10.0 + apart * 0.9, screw)?;

    // The two sketches float beside the pump, each at the height of the part that it made.
    let layout: Result<Vec<Segment>> = (0..layout_end).map(|n| sketch.segment(n as u32)).collect();
    show(stage, "Circles of the layout", &layout?, 0.7, 18.0)?;
    let edges: Vec<Segment> = outline.iter().map(|(_, piece)| piece.clone()).collect();
    show(stage, "Outline", &edges, 1.8, 18.0)?;
    show(stage, "Curves of the cover", &marks, 1.3, seal + 1.5 + apart + 8.0)
}

/// Curves of the sketch as wires, beside the pump at this height.
fn show(stage: &mut Stage, name: &str, curves: &[Segment], thickness: f64, height: f64) -> Result<()> {
    let flat = wires(&mut stage.shapes, curves, thickness)?;
    let aside = Matrix { origin: Vec3::new(-140.0, 0.0, height), ..Matrix::IDENTITY };
    let flat = echoes_kernel::moved(&mut stage.shapes, &flat, &aside)?;
    stage.mark(name, flat)
}

/// The cover with a rib along a spline, a sight glass, a shaft boss, a port and an oval plate.
fn cover(
    stage: &mut Stage,
    sketch: &mut Drawing,
    outline: &Border,
    rooms: &[Segment; 2],
    height: f64,
    screw: f64,
) -> Result<Vec<Segment>> {
    stage.step(
        "Cover",
        "A spline through three points makes a rib. The sight glass is the circle that touches the rib and both \
         rooms. A boss goes through three points, a port through two, and an oval plate is an ellipse through a point.",
    );
    let points = [at(-30.0, 27.0), at(0.0, 33.0), at(30.0, 27.0)].map(|p| sketch.point(p));
    let kind = CurveKind::Fitted { points: points.to_vec(), closed: false, directions: [None, None] };
    sketch.curves.push(sketch::Curve { kind, construction: false, reference: false });
    let rib = sketch.segment(sketch.curves.len() as u32 - 1)?;
    let demands = [Demand::Touches(&rooms[0]), Demand::Touches(&rooms[1]), Demand::Touches(&rib)];
    let fits = circles(&demands)?.into_iter().find(|c| c.centre.y > 13.0 && c.centre.y < 33.0 && c.radius < 15.0);
    let sight = fits.ok_or_else(|| Error::refused("no circle fits under the rib"))?;
    stage.note("Radius of the sight glass", sight.radius, "mm");
    let glass = shapes::circle(sketch, sight.centre, sight.radius)?;
    let glass = sketch.segment(glass)?;
    let mut marks = vec![rooms[0].clone(), rooms[1].clone(), rib.clone(), glass.clone()];
    let glass = border([glass]);

    let plate = raise(&mut stage.shapes, &level(height), std::slice::from_ref(outline), 8.0)?;
    let seat = [at(-31.0, 0.0), at(-20.0, 11.0), at(-9.0, 0.0)];
    let boss = shapes::circle_through(sketch, seat)?;
    let boss = sketch.segment(boss)?;
    marks.push(boss.clone());
    let boss = border([boss]);
    let boss = raise(&mut stage.shapes, &level(height + 8.0), &[boss], 5.0)?;
    let port = shapes::circle_across(sketch, at(14.0, -6.0), at(30.0, 6.0))?;
    let port = sketch.segment(port)?;
    marks.push(port.clone());
    let port = border([port]);
    let stub = raise(&mut stage.shapes, &level(height + 8.0), &[port], 9.0)?;
    let rib = wires(&mut stage.shapes, std::slice::from_ref(&rib), 3.0)?;
    let rib = echoes_kernel::moved(
        &mut stage.shapes,
        &rib,
        &Matrix { origin: Vec3::Z * (height + 8.0), ..Matrix::IDENTITY },
    )?;
    let body = join(&stage.shapes, &[&plate, &boss, &stub, &rib])?;

    let oval = Curve::ellipse_through(at(0.0, -24.0), at(15.0, -24.0), at(9.0, -18.8))?;
    let oval = Segment { curve: oval, start: 0.0, end: TAU };
    marks.push(oval.clone());
    let oval = border([oval]);
    let tag = raise(&mut stage.shapes, &level(height + 6.5), std::slice::from_ref(&oval), 2.0)?;
    let recess = raise(&mut stage.shapes, &level(height + 6.5), &[oval], 3.0)?;
    let through = |shapes: &mut Shapes, x: f64, r: f64| {
        rod(shapes, Vec3::new(x, 0.0, height - 2.0), Vec3::new(x, 0.0, height + 24.0), r)
    };
    let mut cutters = vec![recess, through(&mut stage.shapes, WHEELS[0], 6.05)?];
    cutters.push(through(&mut stage.shapes, 22.0, 4.5)?);
    cutters.push(raise(&mut stage.shapes, &level(height - 1.0), std::slice::from_ref(&glass), 12.0)?);
    for hole in drilled(sketch, &SCREWS, screw)? {
        cutters.push(raise(&mut stage.shapes, &level(height - 1.0), &[hole], 12.0)?);
    }
    let body: Body = cut(&stage.shapes, &body, &cutters.iter().collect::<Vec<_>>())?;
    let volume = measure(&stage.shapes, &body)?.volume;
    stage.note("Volume of the cover", volume, "mm³");
    stage.show("Cover", Look::Blue, body)?;
    let pane = raise(&mut stage.shapes, &level(height + 3.0), &[glass], 4.0)?;
    stage.show("Sight glass", Look::Clear, pane)?;
    stage.show("Name plate", Look::Brass, tag)?;
    Ok(marks)
}
