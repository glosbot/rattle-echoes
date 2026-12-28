// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Light through a lens: each ray is followed from surface to surface, and bends where it goes through.

use crate::draw::{arc, at, border, circle, dots, line, raise, rod, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Vec3,
    curve::crossing::{Area, Borders, curve_and_curve, curve_and_surface},
    join, measure,
    solid::{Revolve, revolve},
    surface::Surface,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "lens",
    name: "Light rays through a lens",
    about: "A lamp sends parallel rays through a glass lens onto a screen. The operation finds where a ray meets the \
            front of the glass. There the ray bends by the law of refraction and is a new line, which is followed to the \
            back of the glass and from there to the screen. So the three pieces of each ray come from three crossings of \
            a line and a surface.",
    look_at: "Look from the side at the place where the rays come together: the outer rays meet nearer to the lens than \
              the inner ones, as with every round lens. Make the glass flatter and the place moves away.",
    variants: &["all points where two curves, or a curve and a surface meet"],
    settings: &[
        Setting::length("round", "Radius of both glass surfaces", 85.0, 65.0, 140.0),
        Setting::factor("glass", "How strongly the glass bends light", 1.5, 1.3, 1.7),
        Setting::length("beam", "Outermost ray, from the middle", 30.0, 10.0, 34.0),
        Setting::count("rays", "Rays on each side of the middle", 4, 1, 6),
        Setting::length("screen", "Screen, from the middle of the lens", 130.0, 60.0, 180.0),
    ],
    build,
};

/// Where the light goes: away from the lamp, to the screen. Lengths along it count from the middle of the lens.
const WAY: Vec3 = Vec3::new(-1.0, 0.0, 0.0);
/// The radius of the lens, and the thickness of its rim.
const LENS: f64 = 38.0;
const RIM: f64 = 3.0;
/// Where the lamp ends, and how high the axis lies above the table.
const LAMP: f64 = -110.0;
const HIGH: f64 = 70.0;
/// Half the side of the screen.
const SCREEN: f64 = 45.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (round, glass, beam) = (values.number("round")?, values.number("glass")?, values.number("beam")?);
    let screen = values.number("screen")?;
    let middle = Vec3::Z * HIGH;
    // From the rim to the top of one round side, and from the middle of the lens to the centres of the round sides.
    let bulge = round - (round * round - LENS * LENS).sqrt();
    let off = round - bulge - RIM / 2.0;

    stage.step(
        "Lens",
        format!("Glass between two balls with a radius of {round} mm, 76 mm wide and 3 mm thick at the rim."),
    );
    let lens = lens(&mut stage.shapes, round, off)?;
    let volume = 2.0 * PI * bulge * bulge * (3.0 * round - bulge) / 3.0 + PI * LENS * LENS * RIM;
    stage.proof("Volume of the glass", measure(&stage.shapes, &lens)?.volume, "mm³", volume);
    stage.show("Lens", Look::Clear, lens)?;

    stage.step(
        "Follow the rays",
        "Front of the glass, back of the glass, screen: each crossing is where the next piece begins.",
    );
    let ball = |x: f64| Surface::Sphere { frame: Frame { origin: middle + WAY * x, ..Frame::WORLD }, radius: round };
    let (front, back) = (ball(off), ball(-off));
    let place = Frame::new(middle + WAY * screen, WAY, Vec3::Y).ok_or_else(|| Error::broken("no screen"))?;
    let window = Borders::Window([-SCREEN, SCREEN, -SCREEN, SCREEN]);
    let wall = Area { surface: Surface::Plane { frame: place }, borders: window };
    let count = values.count("rays")? as i32;
    let sides =
        (-count..=count).flat_map(|n| [(n, Vec3::Z), (n, Vec3::Y)]).filter(|(n, way)| *n != 0 || *way == Vec3::Z);
    let (mut rays, mut places, mut spots, mut last) = (Vec::new(), Vec::new(), Vec::new(), None);
    for (number, side) in sides {
        let start = middle + WAY * LAMP + side * (beam * f64::from(number) / f64::from(count));
        let one = first(start, WAY, &front)?;
        let inside = bent(WAY, normal(&front, one)?, 1.0 / glass)?;
        // The far side of the ball around the back of the glass.
        let two = farthest(one, inside, &back)?;
        let behind = bent(inside, normal(&back, two)?, glass)?;
        rays.extend([line(start, one)?, line(one, two)?]);
        places.extend([one, two]);
        // A ray that misses the screen goes on a little beside it.
        let way = line(two, two + behind * 300.0)?;
        let found = curve_and_surface(&way, &wall).map_err(Error::refused)?.places;
        match found.first() {
            Some(hit) => {
                spots.push(hit.point);
                rays.push(line(two, hit.point)?);
            }
            None => rays.push(line(two, two + behind * screen)?),
        }
        last = Some(way);
    }
    let wires = wires(&mut stage.shapes, &rays, 0.8)?;
    stage.mark("Rays", wires)?;
    let marks = dots(&mut stage.shapes, &places, 2.4)?;
    stage.tool("Where they meet the glass", marks)?;

    stage.step(
        "Where the outermost ray meets the axis",
        "The same operation for two lines, beside the angles worked out by hand.",
    );
    let axis = line(middle, middle + WAY * 600.0)?;
    let outermost = last.ok_or_else(|| Error::broken("no ray"))?;
    let outermost =
        line(outermost.start_point(), outermost.start_point() + outermost.curve.derivatives(0.0)[1] * 700.0)?;
    let met = curve_and_curve(&outermost, &axis).map_err(Error::refused)?.places;
    let met = met.first().ok_or_else(|| Error::broken("the outermost ray does not come to the axis"))?;
    stage.proof("Focus of the outermost rays, from the middle", met.other_t, "mm", focus(round, off, glass, beam));

    stage.step("Stand", "A holder for the lens, the lamp, and the screen, on one table.");
    furniture(stage, screen)?;
    let marks = dots(&mut stage.shapes, &spots, 1.8)?;
    stage.mark("Spots on the screen", marks)
}

/// The place where a line from here enters the ball.
fn first(from: Vec3, way: Vec3, ball: &Surface) -> Result<Vec3> {
    met(from, way, ball)?.first().copied().ok_or_else(|| Error::broken("a ray misses the glass"))
}

/// The place where it leaves the ball again.
fn farthest(from: Vec3, way: Vec3, ball: &Surface) -> Result<Vec3> {
    met(from, way, ball)?.last().copied().ok_or_else(|| Error::broken("a ray stays in the glass"))
}

/// All places where a line meets the ball, in their order along the line.
fn met(from: Vec3, way: Vec3, ball: &Surface) -> Result<Vec<Vec3>> {
    let ray = line(from, from + way * 500.0)?;
    let mut found = curve_and_surface(&ray, &Area::whole(ball.clone())).map_err(Error::refused)?.places;
    found.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(found.iter().map(|hit| hit.point).collect())
}

fn normal(ball: &Surface, p: Vec3) -> Result<Vec3> {
    let foot = ball.nearest(p);
    ball.normal(foot.u, foot.v).ok_or_else(|| Error::broken("a ball without a normal"))
}

/// The law of refraction. `ratio` is how strongly the light bends before the surface, compared to behind it.
fn bent(way: Vec3, normal: Vec3, ratio: f64) -> Result<Vec3> {
    let normal = if way.dot(normal) > 0.0 { -normal } else { normal };
    let straight = -way.dot(normal);
    let rest = 1.0 - ratio * ratio * (1.0 - straight * straight);
    if rest < 0.0 {
        return Err(Error::refused("the ray does not leave the glass"));
    }
    (way * ratio + normal * (ratio * straight - rest.sqrt())).unit().ok_or_else(|| Error::broken("a ray without a way"))
}

/// The same way with angles in the plane of the ray: where one that comes in at this height crosses the axis.
fn focus(round: f64, off: f64, glass: f64, high: f64) -> f64 {
    let enters = (high / round).asin();
    let down = enters - (high / round / glass).asin();
    let x = off - round * enters.cos();
    let past = (high + down.tan() * (x + off)) * down.cos();
    let meets = (past / round).asin();
    let around = meets - down;
    let out = (glass * meets.sin()).asin() - around;
    round * around.cos() - off + round * around.sin() / out.tan()
}

fn lens(shapes: &mut Shapes, round: f64, off: f64) -> Result<Body> {
    let (origin, tip, open) = (Vec3::Z * HIGH, round - off, (LENS / round).asin());
    let outline = border([
        line(at(-tip, 0.0), at(tip, 0.0))?,
        arc(at(-off, 0.0), round, 0.0, open),
        line(at(RIM / 2.0, LENS), at(-RIM / 2.0, LENS))?,
        arc(at(off, 0.0), round, PI - open, PI),
    ]);
    let place = Frame::new(origin, Vec3::Y, WAY).ok_or_else(|| Error::broken("no plane"))?;
    let axis = Axis { origin, direction: WAY };
    revolve(shapes, &Revolve { place, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
}

fn furniture(stage: &mut Stage, screen: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    let across = |x: f64| Frame::new(WAY * x + Vec3::Z * HIGH, WAY, Vec3::Y).ok_or_else(|| Error::broken("no plane"));
    let foot = |shapes: &mut Shapes, x: f64, top: f64| -> Result<Body> {
        let foot = rod(shapes, WAY * x, WAY * x + Vec3::Z * 5.0, 22.0)?;
        let post = rod(shapes, WAY * x + Vec3::Z * 2.0, WAY * x + Vec3::Z * top, 3.0)?;
        join(shapes, &[&foot, &post])
    };
    let ring = [circle(Vec3::ZERO, LENS + 5.0), round_hole(Vec3::ZERO, LENS + 0.1)];
    let ring = raise(shapes, &across(-5.0)?, &ring, 10.0)?;
    let stand = foot(shapes, 0.0, HIGH - LENS - 2.5)?;
    let holder = join(shapes, &[&ring, &stand])?;
    let lamp = raise(shapes, &across(LAMP - 45.0)?, &[circle(Vec3::ZERO, LENS + 2.0)], 45.0)?;
    let stand = foot(shapes, LAMP - 22.0, HIGH - 20.0)?;
    let lamp = join(shapes, &[&lamp, &stand])?;
    let edge = at(SCREEN, SCREEN);
    let sheet = raise(shapes, &across(screen)?, &[crate::draw::rectangle(-edge, edge)?], 3.0)?;
    let stand = foot(shapes, screen + 1.5 + 3.0, HIGH)?;
    let sheet = join(shapes, &[&sheet, &stand])?;
    stage.show("Holder", Look::Black, holder)?;
    stage.show("Lamp", Look::Steel, lamp)?;
    stage.show("Screen", Look::White, sheet)
}
