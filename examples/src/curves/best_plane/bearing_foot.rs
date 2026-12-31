// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cast bearing foot whose rough pads were probed: the best plane through the points gives the cut and the shim.

use crate::draw::{circle, dots, level, polygon, raise, rectangle, rod, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    cut,
    helpers::{best_plane, plane_beside, plane_of_edges},
    hole::{Depth, Hole, hole},
    join, moved,
    solid::half_space,
    surface::Surface,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "bearing_foot",
    name: "Machine foot with probed pads",
    about: "The four pads of a cast foot are rough and stand crooked. Their tops were probed at 64 points, and the \
            plane that lies best between them tells how much to mill away and what wedge shim brings the bearing \
            level again.",
    look_at: "Left: the casting as it came, with the probed points and the clear plane between them. Right: the pads \
              milled along that plane, with the wedge shim and the level bearing drawn apart. Tilt the casting or make it rougher.",
    variants: &["plane that lies best between many points; the plane in which some edges lie"],
    settings: &[
        Setting::angle("tilt", "Tilt of the cast pads", 4.0, 1.0, 5.0),
        Setting::angle("towards", "Direction of the tilt", 30.0, 0.0, 90.0),
        Setting::length("uneven", "Pads higher and lower by", 1.0, 0.5, 1.5),
        Setting::length("stock", "Milled below the lowest point", 0.5, 0.5, 1.5),
    ],
    build,
};

/// Where the pads stand, in the coordinates of their common plane.
const PADS: [[f64; 2]; 4] = [[-48.0, -30.0], [48.0, -30.0], [48.0, 30.0], [-48.0, 30.0]];
/// The roughness of each pad: points this far above and below its top.
const ROUGH: f64 = 0.15;
/// How far the probed casting stands to the left.
const ASIDE: Vec3 = Vec3::new(-215.0, 0.0, 0.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (tilt, towards) = (values.angle("tilt")?, values.angle("towards")?);
    let (uneven, stock) = (values.number("uneven")?, values.number("stock")?);
    let normal = Vec3::new(tilt.sin() * towards.cos(), tilt.sin() * towards.sin(), tilt.cos());
    let cast = Frame::new(Vec3::new(0.0, 0.0, 50.0), normal, Vec3::X).ok_or_else(|| Error::broken("no plane"))?;

    stage.step("Casting", "A foot with four pads, two of them a bit higher than the others, all of them crooked.");
    let rough = casting(&mut stage.shapes, &cast, uneven)?;
    let aside = Matrix { origin: ASIDE, ..Matrix::IDENTITY };
    let left = moved(&mut stage.shapes, &rough, &aside)?;
    stage.show("Casting as it came", Look::Grey, left)?;

    stage.step("Probing", "Sixteen points are measured on every pad.");
    let mut points = Vec::new();
    for (pad, [x, y]) in PADS.iter().enumerate() {
        let lift = if pad % 2 == 0 { uneven } else { -uneven };
        for i in 0..4 {
            for j in 0..4 {
                let noise = if (i + j) % 2 == 0 { ROUGH } else { -ROUGH };
                let at = Vec3::new(x - 7.5 + 5.0 * f64::from(i), y - 7.5 + 5.0 * f64::from(j), lift + noise);
                points.push(cast.point(at));
            }
        }
    }
    let balls = dots(&mut stage.shapes, &points.iter().map(|p| *p + ASIDE).collect::<Vec<_>>(), 1.8)?;
    stage.mark("Probed points", balls)?;

    stage.step("Best plane", "The plane with the smallest sum of squared distances from all 64 points.");
    let (found, far) = best_plane(&points)?;
    stage.proof("Largest distance of a point from the plane", far, "mm", uneven + ROUGH);
    stage.proof("Tilt of the plane", found.z.z.acos().to_degrees(), "deg", tilt.to_degrees());
    stage.proof("Plane beside the true one", cast.local(found.origin).z, "mm", 0.0);
    let plate = rectangle(Vec3::new(-68.0, -48.0, 0.0), Vec3::new(68.0, 48.0, 0.0))?;
    let shifted = Frame { origin: found.origin + ASIDE, ..found };
    let plate = raise(&mut stage.shapes, &shifted, &[plate], 0.3)?;
    stage.show("Best plane", Look::Clear, plate)?;

    stage.step("Mill the pads", format!("All pads are cut along the plane, {stock} mm below the lowest point."));
    let face = plane_beside(&found, -(far + stock))?;
    let above = Frame::new(face.origin, -face.z, face.x).ok_or_else(|| Error::broken("no cutting plane"))?;
    let cutter = half_space(&mut stage.shapes, &above, &[&rough])?;
    let milled = cut(&stage.shapes, &rough, &[&cutter])?;
    stage.tool("Room of the milling cutter", cutter)?;
    let flat = |shapes: &Shapes, body: &Body| plane_of_edges(&rims(shapes, body, cast.z)?, 0.001);
    let before = flat(&stage.shapes, &rough)?.is_some();
    stage.proof("Plane within 0.001 mm through the rough pad rims", f64::from(u8::from(before)), "", 0.0);
    let after = flat(&stage.shapes, &milled)?.ok_or_else(|| Error::broken("the milled rims lie in no plane"))?;
    stage.proof("Tilt of the plane of the milled rims", after.z.z.acos().to_degrees(), "deg", tilt.to_degrees());
    stage.show("Foot, milled", Look::Aluminium, milled)?;

    stage.step("Wedge shim", "A plate that lies on the milled pads and is level on top, shown lifted off them.");
    let top = face.origin.z + 12.0;
    let outline = rounded_rectangle(Vec3::new(-64.0, -43.0, 0.0), Vec3::new(64.0, 43.0, 0.0), 10.0)?;
    let plate = raise(&mut stage.shapes, &level(face.origin.z - 16.0), &[outline], top - face.origin.z + 16.0)?;
    let below = half_space(&mut stage.shapes, &face, &[&plate])?;
    let shim = cut(&stage.shapes, &plate, &[&below])?;
    let lifted = Matrix { origin: Vec3::Z * 14.0, ..Matrix::IDENTITY };
    let up = moved(&mut stage.shapes, &shim, &lifted)?;
    stage.show("Wedge shim", Look::Brass, up)?;

    stage.step("Level bearing", "The bearing housing and its shaft, drawn above the shim, stand level.");
    let seat = top + 28.0;
    let foot = rounded_rectangle(Vec3::new(-55.0, -30.0, 0.0), Vec3::new(55.0, 30.0, 0.0), 6.0)?;
    let base = raise(&mut stage.shapes, &level(seat), &[foot], 10.0)?;
    let front = Frame { origin: Vec3::new(0.0, 22.0, seat), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let shell = [dome()?, round_hole(Vec3::new(0.0, 34.0, 0.0), 15.0)];
    let housing = raise(&mut stage.shapes, &front, &shell, 44.0)?;
    let bearing = join(&stage.shapes, &[&base, &housing])?;
    stage.show("Bearing housing", Look::Blue, bearing)?;
    let axle = seat + 34.0;
    let shaft = rod(&mut stage.shapes, Vec3::new(0.0, -48.0, axle), Vec3::new(0.0, 48.0, axle), 14.8)?;
    let ring = [circle(Vec3::ZERO, 22.0), round_hole(Vec3::ZERO, 14.8)];
    let collar = Frame { origin: Vec3::new(0.0, -34.0, axle), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let collar = raise(&mut stage.shapes, &collar, &ring, 8.0)?;
    stage.show("Shaft", Look::Steel, shaft)?;
    stage.show("Collar", Look::Black, collar)?;
    stage.note("Shim at its thickest", top - lowest(&shim), "mm");
    Ok(())
}

/// Base plate with four holes, a block on it and four pads cut to their tops.
fn casting(shapes: &mut Shapes, cast: &Frame, uneven: f64) -> Result<Body> {
    let outline = |x: f64, y: f64| rounded_rectangle(Vec3::new(-x, -y, 0.0), Vec3::new(x, y, 0.0), 12.0);
    let base = raise(shapes, &level(0.0), &[outline(88.0, 60.0)?], 14.0)?;
    let block = raise(shapes, &level(10.0), &[outline(70.0, 48.0)?], 20.0)?;
    let mut parts = vec![base, block];
    for (pad, [x, y]) in PADS.iter().enumerate() {
        let lift = if pad % 2 == 0 { uneven } else { -uneven };
        let top = plane_beside(cast, lift)?;
        let at = cast.point(Vec3::new(*x, *y, 0.0));
        let post = rod(shapes, Vec3::new(at.x, at.y, 24.0), Vec3::new(at.x, at.y, 70.0), 14.0)?;
        let above = Frame::new(top.origin, -top.z, top.x).ok_or_else(|| Error::broken("no pad plane"))?;
        let room = half_space(shapes, &above, &[&post])?;
        parts.push(cut(shapes, &post, &[&room])?);
    }
    let body = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let faces = topology(shapes, &body)?;
    let corners = [[-78.0, -50.0], [78.0, -50.0], [78.0, 50.0], [-78.0, 50.0]];
    let axes = corners.map(|[x, y]| echoes_kernel::Axis { origin: Vec3::new(x, y, 14.0), direction: -Vec3::Z });
    hole(shapes, &body, &faces, &axes, &Hole::new(9.0, Depth::Through))
}

/// The edges around the tops of the pads: the flat faces that look nearly along the normal and lie high.
fn rims(shapes: &Shapes, body: &Body, normal: Vec3) -> Result<Vec<Segment>> {
    let parts = topology(shapes, body)?;
    let mut edges = Vec::new();
    for face in &parts.faces {
        let Surface::Plane { frame } = &shapes.surfaces[face.surface as usize] else { continue };
        let out = if face.reversed { -frame.z } else { frame.z };
        if out.dot(normal) > 0.999 && face.centre.z > 35.0 {
            for (edge, _) in face.loops.iter().flat_map(|around| &around.edges) {
                edges.push(parts.edges[*edge as usize].curve.clone());
            }
        }
    }
    Ok(edges)
}

/// The front of the bearing housing: straight sides and a half circle around the shaft.
fn dome() -> Result<echoes_kernel::sketch::Border> {
    let flat = polygon(&[Vec3::new(-28.0, 8.0, 0.0), Vec3::new(28.0, 8.0, 0.0), Vec3::new(28.0, 34.0, 0.0)])?;
    let mut pieces: Vec<Segment> = flat.into_iter().take(2).map(|(_, piece)| piece).collect();
    pieces.push(crate::draw::arc(Vec3::new(0.0, 34.0, 0.0), 28.0, 0.0, std::f64::consts::PI));
    pieces.push(crate::draw::line(Vec3::new(-28.0, 34.0, 0.0), Vec3::new(-28.0, 8.0, 0.0))?);
    Ok(crate::draw::border(pieces))
}

fn lowest(body: &Body) -> f64 {
    body.mesh.points.iter().map(|p| p.z).fold(f64::INFINITY, f64::min)
}
