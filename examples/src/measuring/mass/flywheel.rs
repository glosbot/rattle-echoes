// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A flywheel with a heavy rim: how much it weighs, where its centre of mass lies and how hard it is to spin.

use crate::draw::{arc, at, block, border, circle, dots, line, raise, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    join, measure,
    measures::inertia,
    moved,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "flywheel",
    name: "Flywheel on its stand",
    about: "A steel flywheel stores energy: the harder it is to spin up, the more it holds. The operation measures its \
            volume, its centre of mass and its moment of inertia about the shaft. The orange circle shows the radius at \
            which all the mass could sit and spin the same way. It lies far out, because the heavy part is the rim.",
    look_at: "The half wheel on the right is cut at the height of the shaft. The orange ball is the centre of mass, in \
              the empty middle of the bore. Make the rim deeper or wider and watch the orange circle and the numbers.",
    variants: &["volume, area, centre of flat and round bodies", "moments and main axes of inertia"],
    settings: &[
        Setting::length("depth", "Depth of the heavy rim", 24.0, 6.0, 45.0),
        Setting::length("width", "Width of the heavy rim", 36.0, 14.0, 50.0),
        Setting::count("spokes", "Spokes", 5, 3, 8),
    ],
    build,
};

/// Outer radius of the wheel, radius of the hub and of the bore, and the length of the hub.
const OUTER: f64 = 110.0;
const HUB: f64 = 30.0;
const BORE: f64 = 17.0;
const LONG: f64 = 44.0;
/// Half the width of a spoke, and its thickness.
const HALF: f64 = 8.0;
const FLAT: f64 = 12.0;
/// The height of the shaft, and how far to the side the half wheel stands.
const HIGH: f64 = 135.0;
const ASIDE: f64 = 265.0;
/// Steel, in kg per mm³.
const DENSITY: f64 = 7.85e-6;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (depth, width, spokes) = (values.number("depth")?, values.number("width")?, values.count("spokes")?);
    let inner = OUTER - depth;

    stage.step("Rim", format!("A heavy ring from {inner} to {OUTER} mm radius, {width} mm wide."));
    let rim = ring(&mut stage.shapes, inner, OUTER, width)?;
    stage.step("Hub and spokes", format!("A hub with a bore of 34 mm and {spokes} flat spokes, 16 mm wide."));
    let mut pieces = vec![ring(&mut stage.shapes, BORE, HUB, LONG)?];
    for number in 0..spokes {
        let angle = TAU * f64::from(number) / f64::from(spokes);
        pieces.push(spoke(&mut stage.shapes, inner, angle)?);
    }
    let star = join(&stage.shapes, &pieces.iter().collect::<Vec<_>>())?;
    let wheel = join(&stage.shapes, &[&rim, &star])?;

    stage.step(
        "Measure",
        "Volume, centre of mass and moment of inertia about the shaft, beside the sum of ring, hub and spoke formulas.",
    );
    let found = measure(&stage.shapes, &wheel)?;
    let spin = inertia(&wheel)?.yy;
    let (area, second) = (strip(inner) - strip(HUB), polar(inner) - polar(HUB));
    let many = f64::from(spokes) * FLAT;
    let volume = PI * ((OUTER * OUTER - inner * inner) * width + (HUB * HUB - BORE * BORE) * LONG) + many * area;
    let formula =
        PI / 2.0 * ((OUTER.powi(4) - inner.powi(4)) * width + (HUB.powi(4) - BORE.powi(4)) * LONG) + many * second;
    stage.proof("Volume", found.volume, "mm³", volume);
    stage.proof("Centre of mass, away from the shaft", found.centre.x.hypot(found.centre.z), "mm", 0.0);
    stage.note("Mass in steel, kg", found.volume * DENSITY, "");
    // The kernel finds inertia from the fine triangles of the surface, so it is right to about 1 part in 10 000.
    stage.note("Inertia about the shaft, kg cm²", spin * DENSITY / 100.0, "");
    stage.note("The same by formula, kg cm²", formula * DENSITY / 100.0, "");
    let off = (spin / formula - 1.0).abs();
    if off > 2e-4 {
        return Err(Error::broken(format!("inertia is {off} away from the formula")));
    }
    let radius = (spin / found.volume).sqrt();
    stage.note("Radius at which the mass could sit", radius, "mm");

    let stood = Matrix { origin: Vec3::Z * HIGH, ..Matrix::IDENTITY };
    for (name, look, body) in [("Rim", Look::Blue, &rim), ("Hub and spokes", Look::Aluminium, &star)] {
        let body = moved(&mut stage.shapes, body, &stood)?;
        stage.show(name, look, body)?;
    }
    // In front of the wheel, so that nothing hides it.
    let ahead = Vec3::new(0.0, -(width / 2.0 + 4.0), HIGH);
    let frame = Frame::new(ahead, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no plane"))?;
    let gyration = Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU };
    let gyration = wires(&mut stage.shapes, [&gyration], 3.5)?;
    stage.mark("Circle of equal spin", gyration)?;

    stage.step("Stand", "A shaft of 34 mm in two bearing blocks on a plate.");
    stand(stage)?;

    stage.step("Cut open", "The lower half of the wheel beside it, with the centre of mass and the axis of spin.");
    let lower = block(&mut stage.shapes, Vec3::new(-200.0, -60.0, -200.0), Vec3::new(200.0, 60.0, 0.0))?;
    let aside = Matrix { origin: Vec3::new(ASIDE, 0.0, HIGH), ..Matrix::IDENTITY };
    for (name, look, body) in [("Rim, lower half", Look::Blue, &rim), ("Spokes, lower half", Look::Aluminium, &star)] {
        let half = echoes_kernel::intersect(&stage.shapes, body, &lower)?;
        let half = moved(&mut stage.shapes, &half, &aside)?;
        stage.show(name, look, half)?;
    }
    let centre = found.centre + aside.origin;
    let ball = dots(&mut stage.shapes, &[centre], 24.0)?;
    stage.mark("Centre of mass", ball)?;
    let axis = crate::draw::arrow(&mut stage.shapes, centre - Vec3::Y * 12.5, centre - Vec3::Y * 80.0, 5.0)?;
    let other = crate::draw::arrow(&mut stage.shapes, centre + Vec3::Y * 12.5, centre + Vec3::Y * 80.0, 5.0)?;
    stage.mark("Axis of spin", crate::draw::together(&[axis, other])?)
}

/// A round ring about the shaft, which lies along y through the origin.
fn ring(shapes: &mut Shapes, inner: f64, outer: f64, width: f64) -> Result<Body> {
    let borders = [circle(Vec3::ZERO, outer), round_hole(Vec3::ZERO, inner)];
    raise(shapes, &upright(width / 2.0)?, &borders, width)
}

/// The plane of the wheel at this y. Lengths pushed from it go towards the front.
fn upright(y: f64) -> Result<Frame> {
    Frame::new(Vec3::Y * y, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no plane"))
}

/// A flat bar from the hub to the rim, whose ends fit both round faces.
fn spoke(shapes: &mut Shapes, inner: f64, angle: f64) -> Result<Body> {
    let (near, far) = ((HALF / HUB).asin(), (HALF / inner).asin());
    let turned = |radius: f64, a: f64| at((angle + a).cos(), (angle + a).sin()) * radius;
    let outline = border([
        line(turned(HUB, -near), turned(inner, -far))?,
        arc(Vec3::ZERO, inner, angle - far, angle + far),
        line(turned(inner, far), turned(HUB, near))?,
        arc(Vec3::ZERO, HUB, angle + near, angle - near),
    ]);
    raise(shapes, &upright(FLAT / 2.0)?, &[outline], FLAT)
}

/// The area of a strip as wide as a spoke, from the middle to the circle of this radius.
fn strip(radius: f64) -> f64 {
    HALF * (radius * radius - HALF * HALF).sqrt() + radius * radius * (HALF / radius).asin()
}

/// The area of that strip times the mean square of the distance from the middle, by Simpson's rule.
fn polar(radius: f64) -> f64 {
    let steps = 200;
    let value = |i: i32| {
        let y = HALF * (2.0 * f64::from(i) / f64::from(steps) - 1.0);
        let end = (radius * radius - y * y).sqrt();
        end.powi(3) / 3.0 + y * y * end
    };
    let weight = |i: i32| if i == 0 || i == steps { 1.0 } else { f64::from(2 + 2 * (i % 2)) };
    (0..=steps).map(|i| weight(i) * value(i)).sum::<f64>() * 2.0 * HALF / f64::from(steps) / 3.0
}

fn stand(stage: &mut Stage) -> Result<()> {
    let shapes = &mut stage.shapes;
    let shaft = crate::draw::rod(shapes, Vec3::new(0.0, -56.0, HIGH), Vec3::new(0.0, 56.0, HIGH), BORE)?;
    let mut blocks = Vec::new();
    for y in [-37.0, 49.0] {
        // A narrow upright with a round top around the shaft.
        let top = at(0.0, HIGH);
        let outline = border([
            line(at(-40.0, 8.0), at(40.0, 8.0))?,
            line(at(40.0, 8.0), at(28.0, HIGH))?,
            arc(top, 28.0, 0.0, PI),
            line(at(-28.0, HIGH), at(-40.0, 8.0))?,
        ]);
        blocks.push(raise(shapes, &upright(y)?, &[outline, round_hole(top, BORE + 0.1)], 12.0)?);
    }
    let plate = block(shapes, Vec3::new(-70.0, -60.0, 0.0), Vec3::new(70.0, 60.0, 8.0))?;
    let parts = [&plate, &blocks[0], &blocks[1]];
    let frame = join(shapes, &parts)?;
    stage.show("Stand", Look::Black, frame)?;
    stage.show("Shaft", Look::Steel, shaft)
}
