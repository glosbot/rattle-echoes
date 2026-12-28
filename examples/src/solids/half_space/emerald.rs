// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gem in the step cut of an emerald: a block, and one plane after the other.

use super::emerald_shape::{expected, girdle, rows};
use crate::draw::{circle, level, raise, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    solid::{End, cone, cuboid},
    split::{Knife, split},
    surface::sew,
};

pub(super) const EXAMPLE: Example = Example {
    key: "emerald",
    name: "Emerald in step cut",
    about: "A raw block becomes a gem by nothing but flat cuts, as on a cutter's wheel. Every facet is one plane: what \
            lies in front of it falls away. The rows of long, narrow facets are the step cut of an emerald.",
    look_at: "In front the finished gem, large. Behind it the block after the first eight cuts, with the pieces drawn \
              away. Switch on the raw block and the knife planes to see where it began.",
    variants: &["as a knife that divides a body"],
    settings: &[
        Setting::length("half", "Half the length of the gem", 40.0, 34.0, 52.0),
        Setting::count("crown", "Rows of facets above the middle", 2, 1, 3),
        Setting::count("base", "Rows of facets below the middle", 3, 2, 4),
        Setting::length("away", "How far the first pieces are drawn away", 16.0, 6.0, 30.0),
    ],
    build,
};

/// Half the width of the gem, the leg of its cut corners, half the height of its middle band, and the table inset.
pub(super) const WIDE: f64 = 30.0;
pub(super) const CORNER: f64 = 14.0;
pub(super) const BAND: f64 = 2.0;
const TABLE: f64 = 15.0;

/// A plane by the way it looks and its distance from the middle of the gem. What is in front of it falls away.
pub(super) type Facet = (Vec3, f64);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (half, away) = (values.number("half")?, values.number("away")?);
    let (crown, base) = (values.count("crown")?, values.count("base")?);
    // Every row is the inset where it ends, and how high it reaches there.
    let upper = rows(crown, TABLE, 48.0, 28.0);
    let lower = rows(base, WIDE, 56.0, 34.0);
    let (high, deep) = (upper[upper.len() - 1].1, lower[lower.len() - 1].1);
    // The sides of the girdle, and the sloped planes above and below them.
    let sides = girdle(half);
    let mut fine = facets(&sides, &upper, &lower);

    let size = Vec3::new(2.0 * half + 18.0, 2.0 * WIDE + 18.0, high + deep + 2.0 * BAND + 10.0);
    let lift = Vec3::Z * ((high - deep) / 2.0);
    let rough = cuboid(&mut stage.shapes, &Frame { origin: lift, ..Frame::WORLD }, size)?;
    let whole = measure(&stage.shapes, &rough)?.volume;
    // The stage of the first cuts stands at the back, the finished gem large in front of it.
    let back = Vec3::new(half + 45.0, 110.0, 0.0);
    stage.step("Raw block", format!("A block of {} x {} x {:.0} mm.", size.x, size.y, size.z));
    let shown = shift(&mut stage.shapes, &rough, back)?;
    stage.before("Raw block", shown)?;

    stage.step(
        "Eight cuts around",
        "Two ends, two long sides and four corners, each with one upright plane. The pieces are drawn away to show them.",
    );
    let mut stone = rough.clone();
    let mut fallen = Vec::new();
    let mut knives = Vec::new();
    for (number, (side, at)) in sides.iter().enumerate() {
        let (keep, off) = one_cut(&mut stage.shapes, &stone, (*side, *at))?;
        stone = keep;
        for piece in off {
            fallen.push((number, shift(&mut stage.shapes, &piece, *side * away + back)?));
        }
        knives.push(knife(&mut stage.shapes, (*side, *at), size.z / 2.0 + 3.0, lift + back)?);
    }
    let prism = measure(&stage.shapes, &stone)?.volume;
    stage.proof("Block after eight cuts", prism, "mm³", (4.0 * half * WIDE - 2.0 * CORNER * CORNER) * size.z);
    let eight = shift(&mut stage.shapes, &stone, back)?;
    stage.show("Block after eight cuts", Look::Green, eight)?;
    for (number, piece) in fallen {
        stage.show(format!("Piece of cut {}", number + 1), Look::Clear, piece)?;
    }
    stage.tool("Knife planes of the eight cuts", together(&knives)?)?;

    stage.step(
        "Facets",
        format!(
            "{} more planes: {crown} rows above the middle, {base} below, and the flat table on top.",
            fine.len() + 1
        ),
    );
    fine.push((Vec3::Z, BAND + high));
    let mut offcuts = 0.0;
    for facet in &fine {
        let (keep, off) = one_cut(&mut stage.shapes, &stone, *facet)?;
        stone = keep;
        for piece in off {
            offcuts += measure(&stage.shapes, &piece)?.volume;
        }
    }
    let gem = measure(&stage.shapes, &stone)?.volume;
    stage.proof("Gem", gem, "mm³", expected(half, &upper, &lower));
    stage.proof("Gem and every piece that fell, together the block", gem + whole - prism + offcuts, "mm³", whole);

    stage.step("Shown", "The gem, two and a half times as large, tipped towards the viewer on a small stand.");
    let (sin, cos) = TIP.to_radians().sin_cos();
    let front = Vec3::new(-20.0, -90.0, 65.0);
    let large = Matrix {
        x: Vec3::X * LARGE,
        y: Vec3::new(0.0, cos, sin) * LARGE,
        z: Vec3::new(0.0, -sin, cos) * LARGE,
        origin: front,
    };
    let seen = moved(&mut stage.shapes, &stone, &large)?;
    // The gem itself takes its seat out of the post.
    let foot = End { centre: Vec3::new(front.x, front.y, -55.0), radius: 34.0 };
    let top = End { centre: front, radius: 24.0 };
    let post = cone(&mut stage.shapes, foot, top)?;
    let base = raise(&mut stage.shapes, &level(-65.0), &[circle(Vec3::new(front.x, front.y, 0.0), 75.0)], 10.0)?;
    let post = join(&stage.shapes, &[&base, &post])?;
    let seat = cut(&stage.shapes, &post, &[&seen])?;
    stage.show("Finished gem", Look::Green, seen)?;
    stage.show("Stand", Look::Brass, seat)
}

/// How much larger the finished gem is shown, and how far it is tipped, in degrees.
const LARGE: f64 = 2.4;
const TIP: f64 = 24.0;

/// The sloped planes, row by row, above and below the band around the middle.
fn facets(sides: &[Facet], upper: &[(f64, f64)], lower: &[(f64, f64)]) -> Vec<Facet> {
    let mut all = Vec::new();
    for (side, at) in sides {
        for (rows, sign) in [(upper, 1.0), (lower, -1.0)] {
            let mut from = (0.0, 0.0);
            for &(inset, rise) in rows {
                let slope = ((rise - from.1) / (inset - from.0)).atan();
                let normal = *side * slope.sin() + Vec3::Z * (sign * slope.cos());
                let point = *side * (at - from.0) + Vec3::Z * (sign * (BAND + from.1));
                all.push((normal, normal.dot(point)));
                from = (inset, rise);
            }
        }
    }
    all
}

/// The knife of a facet: its plane, looking the way of what falls.
fn plane((normal, at): Facet) -> Result<Frame> {
    Frame::around(normal * at, normal).ok_or_else(|| Error::argument("a facet without direction"))
}

/// What stays behind the plane, and what falls in front of it.
fn one_cut(shapes: &mut Shapes, stone: &Body, facet: Facet) -> Result<(Body, Vec<Body>)> {
    let parts = split(shapes, stone, Knife::Plane(&plane(facet)?))?;
    let mut keep = None;
    let mut off = Vec::new();
    for part in parts {
        if keep.is_none() && measure(shapes, &part)?.centre.dot(facet.0) < facet.1 {
            keep = Some(part);
        } else {
            off.push(part);
        }
    }
    Ok((keep.ok_or_else(|| Error::broken("nothing stays behind the plane"))?, off))
}

/// An upright knife as a sheet one can see.
fn knife(shapes: &mut Shapes, (normal, at): Facet, tall: f64, lift: Vec3) -> Result<Body> {
    let along = Vec3::Z.cross(normal) * 22.0;
    let foot = normal * (at + 0.1) + lift;
    let up = Vec3::Z * tall;
    let corners = vec![foot - along - up, foot + along - up, foot + along + up, foot - along + up];
    sew(shapes, &[vec![corners]])
}

fn shift(shapes: &mut Shapes, body: &Body, way: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: way, ..Matrix::IDENTITY })
}
