// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A feed hopper with a slanted mouth: the plane in which the edges of its rim lie carries the seal and the lid.

use crate::draw::{polygon, raise, rectangle, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Vec3,
    curve::Segment,
    cut,
    face::{Corners, Shell, shell},
    helpers::{axis_through, plane_beside, plane_of_edges},
    hole::{Depth, Hole, hole},
    join, moved,
    solid::{Extrude, extrude, half_space},
    topology, turn,
};

pub(super) const EXAMPLE: Example = Example {
    key: "hopper",
    name: "Feed hopper with a hinged lid",
    about: "A hopper with flaring walls whose mouth was sawn off at a slant. The plane in which the eight edges of its \
            rim lie is found, and on it the seal and the lid are built. The lid turns on a hinge along the lowest edge.",
    look_at: "Open and close the lid, and change the slant and its direction: rim, seal, lid, hinge and handle follow \
              the plane that was found.",
    variants: &["plane that lies best between many points; the plane in which some edges lie"],
    settings: &[
        Setting::angle("slant", "Slant of the mouth", 22.0, 5.0, 30.0),
        Setting::angle("towards", "Direction of the slant", 20.0, 0.0, 80.0),
        Setting::length("wall", "Thickness of the wall", 3.0, 2.0, 4.0),
        Setting::angle("open", "Lid opened by", 65.0, 0.0, 100.0),
    ],
    build,
};

/// How far the hinge line lies outside of the rim.
const HINGE: f64 = 10.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (slant, towards) = (values.angle("slant")?, values.angle("towards")?);
    let (wall, open) = (values.number("wall")?, values.angle("open")?);

    stage.step("Hopper", "Square walls that flare from 70 mm, hollowed, with both ends open.");
    let sides = rectangle(Vec3::new(-35.0, -35.0, 0.0), Vec3::new(35.0, 35.0, 0.0))?;
    let flare = 12.0_f64.to_radians();
    let tall =
        Extrude { place: Frame::WORLD, borders: &[sides], start: 0.0, end: 212.0, taper: [0.0, flare], solid: true };
    let solid = extrude(&mut stage.shapes, &tall)?;
    let parts = topology(&stage.shapes, &solid)?;
    let ends: Vec<u32> = (0..)
        .zip(&parts.faces)
        .filter(|(_, face)| face.centre.z < 1.0 || face.centre.z > 211.0)
        .map(|(number, _)| number)
        .collect();
    let step = Shell { open: &ends, inside: wall, outside: 0.0, others: &[], corners: Corners::Sharp };
    let hollow = shell(&mut stage.shapes, &solid, &parts, &step)?;

    stage.step("Slanted mouth", "The top is sawn off at a slant.");
    let lean = Vec3::new(slant.sin() * towards.cos(), slant.sin() * towards.sin(), slant.cos());
    let saw = Frame::new(Vec3::Z * 148.0, -lean, Vec3::X).ok_or_else(|| Error::broken("no saw plane"))?;
    let off = half_space(&mut stage.shapes, &saw, &[&hollow])?;
    let body = cut(&stage.shapes, &hollow, &[&off])?;

    stage.step("Plane of the rim", "The plane that holds the edges around the mouth, within 0.001 mm.");
    let parts = topology(&stage.shapes, &body)?;
    let rim = parts.faces.iter().max_by(|a, b| a.centre.z.total_cmp(&b.centre.z));
    let rim = rim.ok_or_else(|| Error::broken("no rim"))?;
    let loops: Vec<Vec<Segment>> = rim
        .loops
        .iter()
        .map(|around| {
            let walked = around.edges.iter().map(|(edge, back)| {
                let curve = parts.edges[*edge as usize].curve.clone();
                if *back { curve.reversed() } else { curve }
            });
            walked.collect()
        })
        .collect();
    let edges: Vec<Segment> = loops.concat();
    let plane = plane_of_edges(&edges, 0.001)?.ok_or_else(|| Error::refused("the rim lies in no plane"))?;
    stage.proof("Slant of the plane found", plane.z.z.acos().to_degrees(), "deg", slant.to_degrees());
    stage.proof("Edges of the rim", edges.len() as f64, "", 8.0);
    let mut more = edges.clone();
    let low = parts.edges.iter().map(|edge| &edge.curve).find(|c| c.start_point().z < 1.0 && c.end_point().z < 1.0);
    more.extend(low.cloned());
    let flat = plane_of_edges(&more, 0.001)?.is_some();
    stage.proof("A plane holds a bottom edge too", f64::from(u8::from(flat)), "", 0.0);
    let flange = bottom(stage)?;
    let body = join(&stage.shapes, &[&body, &flange])?;

    stage.step("Seal and lid", "Both are raised from the plane that was found.");
    let flat: Vec<Vec<Vec3>> =
        loops.iter().map(|around| around.iter().map(|edge| plane.local(edge.start_point())).collect()).collect();
    let [outer, inner] = &flat[..] else { return Err(Error::broken("a rim without two borders")) };
    let level = |points: &[Vec3]| points.iter().map(|p| Vec3::new(p.x, p.y, 0.0)).collect::<Vec<_>>();
    let (outer, inner) = (level(outer), level(inner));
    let ring = [polygon(&outer)?, polygon(&inner)?];
    let seal = raise(&mut stage.shapes, &plane, &ring, 2.0)?;
    let over = grown(&outer, 6.0);
    let lid = raise(&mut stage.shapes, &plane_beside(&plane, 2.0)?, &[polygon(&over)?], 4.0)?;

    stage.step("Hinge and handle", "The hinge runs outside the lowest edge; the lid turns around it.");
    let world = |p: Vec3, up: f64| plane.point(Vec3::new(p.x, p.y, up));
    let count = over.len();
    let height = |k: usize| world(over[k], 0.0).z + world(over[(k + 1) % count], 0.0).z;
    let low = (0..count).min_by(|a, b| height(*a).total_cmp(&height(*b))).unwrap_or(0);
    let (from, to) = (over[low], over[(low + 1) % count]);
    let along = (to - from).unit().ok_or_else(|| Error::broken("an edge without length"))?;
    let middle = (from + to) * 0.5;
    let long = (to - from).length();
    let out = Vec3::new(along.y, -along.x, 0.0);
    // The hinge line lies beside the lid, 10.5 mm outside of the rim
    let axis: Axis = axis_through(world(from + out * HINGE, 3.0), world(to + out * HINGE, 3.0))?;
    let on = |s: f64| world(middle + along * s + out * HINGE, 3.0);
    let mut fixed = vec![body];
    let mut moving = vec![lid];
    for (a, b, inner) in [(-0.4, -0.19, -2.5), (0.19, 0.4, -2.5), (-0.18, 0.18, 4.0)] {
        let knuckle = rod(&mut stage.shapes, on(a * long), on(b * long), 4.0)?;
        // A little narrower than its knuckle, so that no two faces lie in one plane
        let (one, two) = (middle + along * (a * long + 0.6), middle + along * (b * long - 0.6));
        let tab = ccw(vec![one + out * inner, two + out * inner, two + out * HINGE, one + out * HINGE]);
        // The leaves of the hopper lie under the seal, that of the lid on the height of the lid
        let fixes = inner < 0.0;
        let under = plane_beside(&plane, if fixes { -4.0 } else { 2.0 })?;
        let leaf = raise(&mut stage.shapes, &under, &[polygon(&tab)?], if fixes { 4.0 } else { 3.0 })?;
        let part = join(&stage.shapes, &[&knuckle, &leaf])?;
        if fixes { fixed.push(part) } else { moving.push(part) }
    }
    let far = |p: &Vec3| (*p - middle).dot(-out);
    let reach = over.iter().map(far).fold(0.0, f64::max);
    let grip = middle - out * (reach - 14.0);
    let ends = [grip - along * 20.0, grip + along * 20.0];
    for end in ends {
        moving.push(rod(&mut stage.shapes, world(end, 4.0), world(end, 14.0), 3.0)?);
    }
    moving.push(rod(&mut stage.shapes, world(ends[0] - along * 5.0, 15.0), world(ends[1] + along * 5.0, 15.0), 4.0)?);

    let hopper = join(&stage.shapes, &fixed.iter().collect::<Vec<_>>())?;
    stage.show("Hopper", Look::Aluminium, hopper)?;
    stage.show("Seal", Look::Red, seal)?;
    let lid = join(&stage.shapes, &moving.iter().collect::<Vec<_>>())?;
    let turned = turn(&axis, open)?;
    let lid = moved(&mut stage.shapes, &lid, &turned)?;
    stage.show("Lid", Look::Blue, lid)?;
    let plate = raise(&mut stage.shapes, &plane, &[polygon(&grown(&outer, 16.0))?], 0.3)?;
    stage.tool("Plane of the rim", plate)
}

/// The corners in the order that goes counter-clockwise.
fn ccw(mut corners: Vec<Vec3>) -> Vec<Vec3> {
    let twice: f64 = corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| a.x * b.y - b.x * a.y).sum();
    if twice < 0.0 {
        corners.reverse();
    }
    corners
}

/// The flange at the outlet, with a hole in every corner.
fn bottom(stage: &mut Stage) -> Result<Body> {
    let square = rectangle(Vec3::new(-55.0, -55.0, 0.0), Vec3::new(55.0, 55.0, 0.0))?;
    let mouth = round_hole(Vec3::ZERO, 30.0);
    let plate = raise(&mut stage.shapes, &crate::draw::level(-8.0), &[square, mouth], 8.0)?;
    let faces = topology(&stage.shapes, &plate)?;
    let axes = [[-45.0, -45.0], [45.0, -45.0], [45.0, 45.0], [-45.0, 45.0]]
        .map(|[x, y]| Axis { origin: Vec3::new(x, y, 0.0), direction: -Vec3::Z });
    hole(&mut stage.shapes, &plate, &faces, &axes, &Hole::new(9.0, Depth::Through))
}

/// A convex outline that goes counter-clockwise, with every side moved outwards.
fn grown(corners: &[Vec3], by: f64) -> Vec<Vec3> {
    let count = corners.len();
    let out = |k: usize| {
        let way = corners[(k + 1) % count] - corners[k % count];
        Vec3::new(way.y, -way.x, 0.0) * (1.0 / way.length())
    };
    (0..count)
        .map(|k| {
            let (one, two) = (out(k + count - 1), out(k));
            corners[k] + (one + two) * (by / (1.0 + one.dot(two)))
        })
        .collect()
}
