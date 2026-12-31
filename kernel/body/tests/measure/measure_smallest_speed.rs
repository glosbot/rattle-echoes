// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How long the smallest ones take on bodies with many triangles.

use super::measure_smallest::{askew, v};
use body::measure::{Least, LeastRound, Reach};
use body::{Body, Shapes};
use feature::{Axis, cuboid, sphere, torus};
use geom::Frame;
use std::time::Instant;

#[test]
fn times() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, v(0.0, 0.0, 0.0), 100.0).unwrap();
    let ring =
        torus(&mut shapes, &Axis { origin: v(0.0, 0.0, 0.0), direction: v(0.0, 0.0, 1.0) }, 100.0, 20.0).unwrap();
    let block =
        cuboid(&mut shapes, &Frame { origin: v(150.0, 0.0, 0.0), ..Frame::WORLD }, v(40.0, 50.0, 60.0)).unwrap();
    for (name, bodies) in [("ball", vec![&ball]), ("ring and block", vec![&ring, &block])] {
        let triangles: usize = bodies.iter().map(|b: &&Body| b.mesh.triangles.len()).sum();
        let placed: Vec<_> = bodies.iter().map(|&b| (b, askew(v(1.0, 2.0, 3.0)))).collect();
        let start = Instant::now();
        let reach = Reach::placed(&shapes, &placed).unwrap();
        println!("{name}: {triangles} triangles, prepared in {:?}", start.elapsed());
        let start = Instant::now();
        reach.box_along(&Frame::WORLD).unwrap();
        println!("  box along {:?}", start.elapsed());
        let start = Instant::now();
        reach.smallest_box(Least::Volume).unwrap();
        println!("  smallest box {:?}", start.elapsed());
        let start = Instant::now();
        reach.smallest_ball().unwrap();
        println!("  smallest ball {:?}", start.elapsed());
        let start = Instant::now();
        reach.smallest_cylinder(LeastRound::Volume).unwrap();
        println!("  smallest cylinder {:?}", start.elapsed());
    }
}
