// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lattices in bodies, and as bodies.

use body::{Body, Shapes, measure, pieces, topology};
use feature::{Axis, cuboid, sphere, torus};
use geom::{Frame, Surface};
use lattice::{Lattice, Skin, Struts, Wall, bars_everywhere, fill, fill_body, inside, mesh, skin, struts};
use num::{Fault, Vec3};
use std::f64::consts::PI;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn is_close(own: f64, right: f64, part: f64) {
    assert!((own / right - 1.0).abs() <= part, "{own} instead of {right}, off by {} of it", own / right - 1.0);
}

/// A ball, a block and a ring, each with its volume.
fn bodies(shapes: &mut Shapes) -> [(Body, f64); 3] {
    let axis = Axis { origin: v(1.0, 0.0, 0.0), direction: v(0.0, 0.6, 0.8) };
    [
        (sphere(shapes, v(1.0, 2.0, 3.0), 8.0).unwrap(), 4.0 / 3.0 * PI * 512.0),
        (cuboid(shapes, &Frame { origin: v(3.0, -2.0, 1.0), ..Frame::WORLD }, v(12.0, 10.0, 16.0)).unwrap(), 1920.0),
        (torus(shapes, &axis, 9.0, 3.0).unwrap(), 2.0 * PI * PI * 81.0),
    ]
}

#[test]
fn both_halves_together_are_the_body() {
    let mut shapes = Shapes::default();
    let cell = v(6.0, 6.0, 6.0);
    for (body, volume) in bodies(&mut shapes) {
        let own = measure(&shapes, &body).unwrap();
        is_close(own.volume, volume, 1e-6);
        let mut sum = 0.0;
        for wall in [Wall::Below, Wall::Above] {
            let half = fill_body(&mut shapes, &body, &skin(Skin::Gyroid, cell, wall).unwrap(), 0.0, 1.0, 0.05).unwrap();
            half.mesh.check().unwrap();
            let half = measure(&shapes, &half).unwrap();
            assert!(half.volume > 0.35 * volume && half.volume < 0.65 * volume, "{}", half.volume / volume);
            sum += half.volume;
        }
        // Both have the same surface between them, but each mesh is off by its limit at most: some 0.02 of 6 mm.
        is_close(sum, volume, 2e-3);
    }
}

#[test]
fn whole_cells_in_a_block_are_half_of_it() {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, &Frame::WORLD, v(12.0, 12.0, 24.0)).unwrap();
    for kind in [Skin::Gyroid, Skin::Primitive, Skin::Diamond] {
        let function = skin(kind, v(6.0, 6.0, 12.0), Wall::Below).unwrap();
        let half = fill_body(&mut shapes, &block, &function, 0.0, 1.0, 0.03).unwrap();
        is_close(measure(&shapes, &half).unwrap().volume, 1728.0, 1e-3);
        // It ends exactly on the six sides of the block, which keep their planes.
        let sides = topology(&shapes, &block).unwrap().faces.iter().map(|face| face.surface).collect::<Vec<_>>();
        for side in sides {
            let on = half.mesh.surfaces.iter().filter(|own| **own == side).count();
            assert!(on > 10, "{kind:?}: {on} triangles on side {side}");
        }
    }
}

#[test]
fn a_skin_without_a_lattice_is_a_shell() {
    let mut shapes = Shapes::default();
    let thickness = 1.5;
    let nothing = |_: Vec3| 1.0;
    let [ball, block, ring] = bodies(&mut shapes);
    let rooms = [4.0 / 3.0 * PI * 6.5f64.powi(3), 9.0 * 7.0 * 13.0, 2.0 * PI * PI * 9.0 * 1.5 * 1.5];
    for ((body, volume), room) in [ball, block, ring].into_iter().zip(rooms) {
        let shell = fill_body(&mut shapes, &body, &nothing, thickness, 1.0, 0.01).unwrap();
        is_close(measure(&shapes, &shell).unwrap().volume, volume - room, 3e-3);
        // The outside is the same as before: one room inside of one body.
        assert_eq!(pieces(&shell).unwrap().len(), 1);
        assert_eq!(measure(&shapes, &shell).unwrap().low, measure(&shapes, &body).unwrap().low);
    }
    // A skin thicker than the body fills it.
    let (body, volume) = &bodies(&mut shapes)[1];
    let full = fill_body(&mut shapes, body, &nothing, 6.0, 1.0, 0.01).unwrap();
    is_close(measure(&shapes, &full).unwrap().volume, *volume, 1e-9);
}

#[test]
fn bars_and_a_skin_in_a_ball() {
    let mut shapes = Shapes::default();
    let cell = v(5.0, 5.0, 5.0);
    let function = bars_everywhere(&struts(Struts::BodyCentred, cell, 0.5).unwrap(), cell).unwrap();
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap();
    let open = fill_body(&mut shapes, &ball, &function, 0.0, 1.0, 0.03).unwrap();
    let closed = fill_body(&mut shapes, &ball, &function, 1.0, 1.0, 0.03).unwrap();
    let [open, closed] = [open, closed].map(|body| measure(&shapes, &body).unwrap());
    // A second way: the bars in balls with the radii 5 and 4, as functions alone.
    let within = |radius: f64| {
        let far = v(5.5, 5.5, 5.5);
        mesh(&|p| function(p).max(p.length() - radius), far * -1.0, far, 1.0, 0.03).unwrap().volume()
    };
    is_close(open.volume, within(5.0), 5e-3);
    is_close(closed.volume, within(4.0) + 4.0 / 3.0 * PI * (125.0 - 64.0), 3e-3);
}

#[test]
fn a_lattice_is_a_body_for_everybody() {
    let mut shapes = Shapes::default();
    let low = v(-5.0, -5.0, -5.0);
    let ball = mesh(&|p| p.length() - 6.0, low, low * -1.0, 1.0, 0.02).unwrap();
    let body = ball.body(&mut shapes).unwrap();
    let own = measure(&shapes, &body).unwrap();
    is_close(own.volume, ball.volume(), 1e-9);
    is_close(own.area, ball.area(), 1e-9);
    // The six flat sides of the box have one plane each.
    let count = shapes.surfaces.len();
    let flat = ball.triangles.iter().filter(|t| {
        let [a, b, c] = t.map(|k| ball.points[k as usize]);
        [[a.x, b.x, c.x], [a.y, b.y, c.y], [a.z, b.z, c.z]].iter().any(|k| k.iter().all(|k| k.abs() == 5.0))
    });
    assert_eq!(count, ball.triangles.len() - flat.count() + 6);
    assert!(shapes.surfaces.iter().all(|surface| matches!(surface, Surface::Plane { .. })));
    // Cut in two halves by a block
    let block = cuboid(&mut shapes, &Frame { origin: v(10.0, 0.0, 0.0), ..Frame::WORLD }, v(20.0, 20.0, 20.0)).unwrap();
    let left = body::cut(&shapes, &body, &[&block]).unwrap();
    is_close(measure(&shapes, &left).unwrap().volume, own.volume / 2.0, 1e-4);
    // There and back
    assert_eq!(Lattice::of(&body).unwrap(), ball);
}

#[test]
fn the_distance_to_a_body() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, v(1.0, 2.0, 3.0), 4.0).unwrap();
    let block = cuboid(&mut shapes, &Frame::WORLD, v(6.0, 8.0, 10.0)).unwrap();
    let [ball, block] = [ball, block].map(|body| inside(&shapes, &body).unwrap());
    for i in 0..500 {
        let p = v(f64::from(i % 7) - 3.1, f64::from(i % 11) - 5.3, f64::from(i % 13) - 6.2);
        assert!((ball(p) - ((p - v(1.0, 2.0, 3.0)).length() - 4.0)).abs() < 1e-9);
        let out = v(p.x.abs() - 3.0, p.y.abs() - 4.0, p.z.abs() - 5.0);
        let right = v(out.x.max(0.0), out.y.max(0.0), out.z.max(0.0)).length() + out.x.max(out.y).max(out.z).min(0.0);
        assert!((block(p) - right).abs() < 1e-9, "{p:?}: {} {right}", block(p));
    }
}

#[test]
fn wrong_input_is_refused() {
    let mut shapes = Shapes::default();
    let (ball, _) = bodies(&mut shapes)[0].clone();
    let half = |p: Vec3| p.x;
    let fault = |body: &Body, skin: f64, step: f64, limit: f64, shapes: &Shapes| {
        fill(shapes, body, &half, skin, step, limit).unwrap_err().fault
    };
    assert_eq!(fault(&ball, -1.0, 1.0, 0.1, &shapes), Fault::Argument);
    assert_eq!(fault(&ball, f64::NAN, 1.0, 0.1, &shapes), Fault::Argument);
    assert_eq!(fault(&ball, 0.0, 0.0, 0.1, &shapes), Fault::Argument);
    assert_eq!(fault(&ball, 0.0, 1.0, -0.1, &shapes), Fault::Argument);
    let open = Body { solid: false, ..ball.clone() };
    assert_eq!(fault(&open, 0.0, 1.0, 0.1, &shapes), Fault::Argument);
    assert_eq!(fill(&shapes, &ball, &|_| 1.0, 0.0, 1.0, 0.1).unwrap_err().fault, Fault::Refused);
    // Material only beside the body, in a corner of its box
    let corner = v(-7.0, -6.0, -5.0);
    let beside = move |p: Vec3| (p - corner).length() - 1.0;
    assert_eq!(fill(&shapes, &ball, &beside, 0.0, 1.0, 0.1).unwrap_err().fault, Fault::Refused);
    // A lattice that is no closed mesh
    let one = Lattice { points: vec![Vec3::ZERO, Vec3::X, Vec3::Y], triangles: vec![[0, 1, 2]] };
    assert_eq!(one.body(&mut shapes).unwrap_err().fault, Fault::Argument);
    assert!(Lattice { points: vec![], triangles: vec![[0, 1, 2]] }.check().is_err());
    assert!(Lattice { points: vec![v(f64::NAN, 0.0, 0.0)], triangles: vec![] }.check().is_err());
}
