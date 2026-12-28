// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tin loaf, sliced: crust and crumb are two bodies, and every slice is one plane through both.

use crate::draw::{arc, at, block, border, line, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut, intersect, measure, moved,
    sketch::Border,
    split::{Knife, split},
    surface::sew,
};

pub(super) const EXAMPLE: Example = Example {
    key: "loaf",
    name: "Sliced loaf of bread",
    about: "A loaf from a tin, cut into slices with flat planes, straight or on the slant. The crust and the soft inside \
            are two bodies, and each plane divides both, so every slice shows its crust as a ring.",
    look_at: "Draw the slices further apart and set the slant of the cut. A slanted cut gives longer slices, and they \
              turn their faces to you.",
    variants: &["as a knife that divides a body"],
    settings: &[
        Setting::count("slices", "Slices cut off", 5, 2, 6),
        Setting::length("thick", "Thickness of a slice", 16.0, 10.0, 18.0),
        Setting::angle("slant", "Slant of the cut", 30.0, 0.0, 40.0),
        Setting::length("apart", "Gap between the slices", 28.0, 12.0, 40.0),
    ],
    build,
};

/// The length of the loaf, and how round its ends are on top.
const LENGTH: f64 = 290.0;
const HEEL: f64 = 34.0;
/// The middle and radius of the round top, seen from the end.
const TOP: (f64, f64) = (43.95, 68.05);
const CRUST: f64 = 4.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let count = values.count("slices")?;
    let (thick, apart) = (values.number("thick")?, values.number("apart")?);
    let slant = values.angle("slant")?;

    stage.step("Loaf", "The outline of a tin loaf, pushed to its length, and its top corners rounded at both ends.");
    let outline = tin(0.0)?;
    let dough = along(&mut stage.shapes, &outline, -LENGTH / 2.0, LENGTH)?;
    let form = ends(&mut stage.shapes, 0.0)?;
    let loaf = intersect(&stage.shapes, &dough, &form)?;
    let inner = along(&mut stage.shapes, &tin(CRUST)?, -LENGTH / 2.0 + CRUST, LENGTH - 2.0 * CRUST)?;
    let form = ends(&mut stage.shapes, CRUST)?;
    let crumb = intersect(&stage.shapes, &inner, &form)?;
    let crust = cut(&stage.shapes, &loaf, &[&crumb])?;
    stage.before("Whole loaf", loaf.clone())?;
    let whole = measure(&stage.shapes, &loaf)?.volume;

    stage.step("Board", "A dark board to slice it on.");
    let reach = LENGTH / 2.0 + f64::from(count) * apart + 20.0;
    let low = Vec3::new(-LENGTH / 2.0 - 20.0, -260.0, -12.0);
    let board = block(&mut stage.shapes, low, Vec3::new(reach, 85.0, 0.0))?;
    stage.show("Board", Look::Black, board)?;

    let normal = Vec3::new(slant.cos(), -slant.sin(), 0.0);
    stage.step(
        "Slices",
        format!(
            "{count} planes, {thick} mm apart along the loaf, turned by {:.0} degrees. What lies in front of a plane is a \
             slice.",
            slant.to_degrees()
        ),
    );
    let mut rest = [crust, crumb];
    let mut knives = Vec::new();
    let mut sum = 0.0;
    // The first plane goes so far from the end that the whole end of the loaf stays in the heel.
    let start = LENGTH / 2.0 - HEEL - 62.0 * slant.tan() + 6.0;
    for number in 0..count {
        let x = start - f64::from(number) * thick;
        let place = Frame::around(Vec3::new(x, 0.0, 0.0), normal).ok_or_else(|| Error::argument("no knife"))?;
        let mut slice = Vec::new();
        for part in &mut rest {
            let parts = split(&mut stage.shapes, part, Knife::Plane(&place))?;
            let [back, front] = <[Body; 2]>::try_from(parts).map_err(|_| Error::broken("a slice did not come off"))?;
            *part = back;
            slice.push(front);
        }
        let mut volume = 0.0;
        for body in &slice {
            volume += measure(&stage.shapes, body)?.volume;
        }
        sum += volume;
        // Behind the rounded end every slice holds as much as the outline times its thickness.
        if number > 0 && x + thick + 62.0 * slant.tan() < LENGTH / 2.0 - HEEL {
            stage.proof(format!("Slice {}", number + 1), volume, "mm³", area() * thick);
        }
        // The second slice is laid down in front of the loaf, so that one sees a whole cut face.
        let laid = number == 1;
        let way = if laid {
            flat(&stage.shapes, &slice[0], normal)?
        } else {
            Matrix { origin: normal * (apart * f64::from(count - number)), ..Matrix::IDENTITY }
        };
        let name = if number == 0 { "Heel".to_string() } else { format!("Slice {}", number + 1) };
        let [outer, soft] = <[Body; 2]>::try_from(slice).map_err(|_| Error::broken("a slice has two parts"))?;
        let outer = moved(&mut stage.shapes, &outer, &way)?;
        stage.show(format!("{name}, crust"), Look::Wood, outer)?;
        let soft = moved(&mut stage.shapes, &soft, &way)?;
        stage.show(format!("{name}, crumb"), Look::Yellow, soft)?;
        knives.push(knife(&mut stage.shapes, &place)?);
    }
    stage.tool("Knife planes", together(&knives)?)?;
    let [crust, crumb] = rest;
    for body in [&crust, &crumb] {
        sum += measure(&stage.shapes, body)?.volume;
    }
    stage.proof("All slices and the rest, together the loaf", sum, "mm³", whole);
    stage.show("Rest of the loaf, crust", Look::Wood, crust)?;
    stage.show("Rest of the loaf, crumb", Look::Yellow, crumb)
}

/// The end view of the loaf, set in by `by`: a tin's narrow sides, a lip where the dough ran over, a round top.
fn tin(by: f64) -> Result<Border> {
    let (middle, radius) = (TOP.0, TOP.1 - by);
    let lip = at(62.0 - by, 72.0 - by * 0.6);
    let angle = ((lip.y - middle) / radius).asin();
    let lip = at(radius * angle.cos(), lip.y);
    let corner = |x: f64, y: f64| at(x, y);
    Ok(border([
        line(corner(-52.0 + by, by), corner(52.0 - by, by))?,
        line(corner(52.0 - by, by), corner(55.0 - by, 65.0 - by * 0.4))?,
        line(corner(55.0 - by, 65.0 - by * 0.4), lip)?,
        arc(at(0.0, middle), radius, angle, std::f64::consts::PI - angle),
        line(at(-lip.x, lip.y), corner(-55.0 + by, 65.0 - by * 0.4))?,
        line(corner(-55.0 + by, 65.0 - by * 0.4), corner(-52.0 + by, by))?,
    ]))
}

/// The area of the outline: the straight part by its corners, and the round top as a piece of a circle.
fn area() -> f64 {
    let half_angle = std::f64::consts::FRAC_PI_2 - ((72.0 - TOP.0) / TOP.1).asin();
    let lip = TOP.1 * half_angle.sin();
    let corners = [(-52.0, 0.0), (52.0, 0.0), (55.0, 65.0), (lip, 72.0), (-lip, 72.0), (-55.0, 65.0)];
    let twice: f64 =
        corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f64>();
    let angle = 2.0 * half_angle;
    twice / 2.0 + TOP.1 * TOP.1 * (angle - angle.sin()) / 2.0
}

/// An outline in the y-z plane pushed along x.
fn along(shapes: &mut Shapes, outline: &Border, from: f64, length: f64) -> Result<Body> {
    let place = Frame { origin: Vec3::new(from, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    crate::draw::raise(shapes, &place, std::slice::from_ref(outline), length)
}

/// The side view of the loaf: a long rectangle with round upper corners, set in by `by`, pushed across the loaf.
fn ends(shapes: &mut Shapes, by: f64) -> Result<Body> {
    // The corners end just above the top of the loaf, so they round its ends and leave its middle alone.
    let (x, top, r) = (LENGTH / 2.0 - by, 113.0 - by, HEEL);
    let outline = rounded_rectangle(at(-x, -40.0), at(x, top), r)?;
    let place = Frame { origin: Vec3::new(0.0, 100.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    crate::draw::raise(shapes, &place, &[outline], 200.0)
}

/// The knife as a sheet one can see.
fn knife(shapes: &mut Shapes, place: &Frame) -> Result<Body> {
    let across = Vec3::Z.cross(place.z) * 80.0;
    let (low, high) = (place.origin - Vec3::Z * 2.0, place.origin + Vec3::Z * 135.0);
    sew(shapes, &[vec![vec![low - across, low + across, high + across, high - across]]])
}

/// The move that lays a slice on the board with a cut face up, the top of the bread to the back, in front of the loaf.
fn flat(shapes: &Shapes, crust: &Body, normal: Vec3) -> Result<Matrix> {
    let (c, s) = (normal.x, -normal.y);
    let turn = Matrix { x: Vec3::new(s, 0.0, c), y: Vec3::new(c, 0.0, -s), z: Vec3::Y, origin: Vec3::ZERO };
    let was = measure(shapes, crust)?;
    let centre = turn.point(was.centre);
    // The lowest point lies on the board: the slice is as thick as the planes are apart along their normal.
    let mut low = f64::INFINITY;
    for point in &crust.mesh.points {
        low = low.min(turn.point(*point).z);
    }
    Ok(Matrix { origin: Vec3::new(40.0 - centre.x, -190.0 - centre.y, -low), ..turn })
}
