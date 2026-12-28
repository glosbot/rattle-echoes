// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Join, cut and common part in the places where they usually go wrong: `cargo run --release -p show --example
//! boolean_trials FOLDER`.

use body::{Body, Shapes};
use geom::Frame;
use num::{Matrix, Result, Vec3};
use show::Show;

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The middle of a cuboid's lower side stands at `place`.
fn block(shapes: &mut Shapes, place: Vec3, size: Vec3) -> Result<Body> {
    feature::cuboid(shapes, &Frame { origin: place + Vec3::Z * (size.z / 2.0), ..Frame::WORLD }, size)
}

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    let end = |centre: Vec3| feature::End { centre, radius };
    feature::cone(shapes, end(from), end(to))
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    let side = at(-1.0, -1.3, 0.9);

    // Material that only hangs together along a circle comes apart: a ring cuts a plate, a ball cuts its own rod.
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, at(0.0, 0.0, 0.0), at(40.0, 40.0, 5.0))?;
    let axis = feature::Axis { origin: at(0.0, 0.0, 5.0), direction: Vec3::Z };
    let ring = feature::torus(&mut shapes, &axis, 11.0, 5.0)?;
    let parts = body::pieces(&body::cut(&shapes, &plate, &[&ring])?)?;
    let apart: Vec<&Body> = parts.iter().collect();
    show.from(side).add("cut", "a ring as deep as the plate cuts it in two", &shapes, &apart)?;

    let mut shapes = Shapes::default();
    let bar = rod(&mut shapes, at(-30.0, 0.0, 0.0), at(30.0, 0.0, 0.0), 8.0)?;
    let ball = feature::sphere(&mut shapes, Vec3::ZERO, 8.0)?;
    let halves = body::cut(&shapes, &bar, &[&ball])?;
    let mut halves = body::pieces(&halves)?;
    let away = Matrix { origin: at(14.0, 0.0, 0.0), ..Matrix::IDENTITY };
    halves.sort_by(|a, b| a.mesh.points[0].x.total_cmp(&b.mesh.points[0].x));
    halves[1] = feature::moved(&mut shapes, &halves[1], &away)?;
    let halves: Vec<&Body> = halves.iter().collect();
    let half = at(-0.9, -1.0, 0.5);
    show.from(half).add("cut", "a ball cuts a rod of its own radius in two, pulled apart", &shapes, &halves)?;

    // Rods of one size through each other: their edges meet in two points.
    let mut shapes = Shapes::default();
    let upright = rod(&mut shapes, at(0.0, 0.0, -25.0), at(0.0, 0.0, 25.0), 9.0)?;
    let across = rod(&mut shapes, at(-25.0, 0.0, 0.0), at(25.0, 0.0, 0.0), 9.0)?;
    let third = rod(&mut shapes, at(0.0, -25.0, 0.0), at(0.0, 25.0, 0.0), 9.0)?;
    let cross = body::join(&shapes, &[&upright, &across, &third])?;
    show.from(side).add("join", "three rods of one size", &shapes, &[&cross])?;
    let core = body::common(&shapes, &[&upright, &across, &third])?;
    show.from(side).add("common part", "several bodies at once", &shapes, &[&core])?;

    // One hole through three plates that stay bodies of their own.
    let mut shapes = Shapes::default();
    let mut plates = Vec::new();
    for i in 0..3 {
        plates.push(block(&mut shapes, at(6.0 * f64::from(i), 0.0, 12.0 * f64::from(i)), at(40.0, 30.0, 5.0))?);
    }
    let drill = rod(&mut shapes, at(6.0, 0.0, -10.0), at(6.0, 0.0, 50.0), 7.0)?;
    let bored = body::cut_each(&shapes, &plates.iter().collect::<Vec<_>>(), &[&drill])?;
    let bored: Vec<&Body> = bored.iter().collect();
    show.from(side).add("cut", "several bodies at once", &shapes, &bored)?;

    // The gap is a hundredth of what the picture could show; one body comes out all the same.
    let mut shapes = Shapes::default();
    let foot = block(&mut shapes, Vec3::ZERO, at(40.0, 30.0, 6.0))?;
    let column = rod(&mut shapes, at(0.0, 0.0, 6.0009), at(0.0, 0.0, 30.0), 8.0)?;
    let one = body::join_near(&shapes, &[&foot, &column], 0.001)?;
    assert_eq!(body::pieces(&one)?.len(), 1);
    show.from(side).add("join", "over a gap within a given nearness", &shapes, &[&one])?;

    // Which face came from which: those of the second body in the result, thickened to be seen.
    let mut shapes = Shapes::default();
    let whole = block(&mut shapes, Vec3::ZERO, at(40.0, 30.0, 16.0))?;
    let tool = block(&mut shapes, at(14.0, 8.0, 7.0), at(24.0, 20.0, 16.0))?;
    let bore = rod(&mut shapes, at(-10.0, 0.0, -1.0), at(-10.0, 0.0, 20.0), 5.0)?;
    let rest = body::cut(&shapes, &whole, &[&tool, &bore])?;
    let origins = body::origins(&shapes, &[&whole, &tool, &bore], &rest)?;
    let topology = body::topology(&shapes, &rest)?;
    let mut groups: Vec<Body> = vec![Body { mesh: body::Mesh::default(), solid: false }; 3];
    for (face, sources) in topology.faces.iter().zip(&origins.sources) {
        let mesh = &mut groups[sources[0].body as usize].mesh;
        mesh.points.clone_from(&rest.mesh.points);
        mesh.triangles.extend(face.triangles.iter().map(|&t| rest.mesh.triangles[t as usize]));
        mesh.surfaces.extend(face.triangles.iter().map(|&t| rest.mesh.surfaces[t as usize]));
    }
    let groups: Vec<&Body> = groups.iter().collect();
    show.from(at(1.0, 1.2, 1.3)).add("faces", "which body each face came from", &shapes, &groups)?;

    // A pocket leaves a floor of 0.000004 mm, which is there and whole.
    let mut shapes = Shapes::default();
    let tile = block(&mut shapes, Vec3::ZERO, at(40.0, 30.0, 8.0))?;
    let pocket = block(&mut shapes, at(0.0, 0.0, 0.000004), at(26.0, 18.0, 9.0))?;
    let skin = body::cut(&shapes, &tile, &[&pocket])?;
    show.from(side).add("boolean", "slivers thinner than about 0.00001 mm in single places", &shapes, &[&skin])?;
    Ok(())
}
