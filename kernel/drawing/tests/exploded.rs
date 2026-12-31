// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parts moved apart: ways and trails worked out by hand.

use body::{Body, Shapes, cut};
use drawing::{Explosion, Pen, View, exploded};
use feature::{Axis, End, cone, cuboid, torus};
use geom::Frame;
use num::{Fault, Result, Vec3};

fn block(shapes: &mut Shapes, at: Vec3, size: Vec3) -> Body {
    cuboid(shapes, &Frame { origin: at, ..Frame::WORLD }, size).unwrap()
}

fn close(a: Vec3, b: Vec3) {
    assert!((a - b).length() < 1e-9, "{a:?} instead of {b:?}");
}

#[test]
fn along_an_axis() {
    let mut shapes = Shapes::default();
    // Three plates of 10 x 10 x 2 on each other, given from the top
    let size = Vec3::new(10.0, 10.0, 2.0);
    let bodies: Vec<Body> = [5.0, 1.0, 3.0].iter().map(|z| block(&mut shapes, Vec3::new(0.0, 0.0, *z), size)).collect();
    let refs: Vec<&Body> = bodies.iter().collect();
    let made = exploded(&mut shapes, &refs, &Explosion::Along { axis: Vec3::Z * 3.0, gap: 5.0 }).unwrap();
    // The lowest stays, the middle goes up 5, the top one 10
    close(made.moves[0], Vec3::Z * 10.0);
    close(made.moves[1], Vec3::ZERO);
    close(made.moves[2], Vec3::Z * 5.0);
    assert_eq!(made.trails.len(), 2);
    close(made.trails[0].start_point(), Vec3::new(0.0, 0.0, 5.0));
    close(made.trails[0].end_point(), Vec3::new(0.0, 0.0, 15.0));
    // Seen from the front a trail is hidden inside of the plates and shows in the gaps alone. The plates then stand at
    // z = 0..2, 7..9 and 14..16; the trail 3..8 shows from 3 to 7, the trail 5..15 from 5 to 7 and from 9 to 14
    let ink = made.trail_ink(&View::front()).unwrap();
    assert!(ink.strokes.len() == 3 && ink.strokes.iter().all(|s| s.pen == Pen::Phantom));
    let length: f64 = ink.strokes.iter().map(|s| s.curve.length()).sum();
    assert!((length - 11.0).abs() < 1e-6, "{length}");
    // Seen from above a trail is a point
    assert!(made.trail_ink(&View::top()).unwrap().is_empty());
    // Along a slanted axis the boxes still do not overlap along it
    let slanted = exploded(&mut shapes, &refs, &Explosion::Along { axis: Vec3::new(1.0, 0.0, 1.0), gap: 0.0 }).unwrap();
    let span = |b: &Body| {
        let d = b.mesh.points.iter().map(|p| (p.x + p.z) / 2f64.sqrt());
        d.fold((f64::MAX, f64::MIN), |(a, c), v| (a.min(v), c.max(v)))
    };
    let mut spans: Vec<(f64, f64)> = slanted.bodies.iter().map(span).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(spans.windows(2).all(|w| w[0].1 <= w[1].0 + 1e-9));
}

#[test]
fn outwards_from_the_middle() {
    let mut shapes = Shapes::default();
    let size = Vec3::new(10.0, 4.0, 4.0);
    let one = block(&mut shapes, Vec3::new(-5.0, 0.0, 0.0), size);
    let two = block(&mut shapes, Vec3::new(5.0, 0.0, 0.0), size);
    // Middles 10 apart, boxes 10 wide and 2 between: 1.2 times as far
    let made = exploded(&mut shapes, &[&one, &two], &Explosion::Outwards { gap: 2.0 }).unwrap();
    close(made.moves[0], Vec3::new(-1.0, 0.0, 0.0));
    close(made.moves[1], Vec3::new(1.0, 0.0, 0.0));
    // Already apart: nothing moves and no trail
    let far = block(&mut shapes, Vec3::new(50.0, 0.0, 0.0), size);
    let made = exploded(&mut shapes, &[&one, &far], &Explosion::Outwards { gap: 0.0 }).unwrap();
    assert!(made.trails.is_empty());
}

#[test]
fn given_ways_and_wrong_input() {
    let mut shapes = Shapes::default();
    let a = block(&mut shapes, Vec3::ZERO, Vec3::new(2.0, 2.0, 2.0));
    let b = block(&mut shapes, Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
    let ways = Explosion::Given(vec![Vec3::ZERO, Vec3::X * 7.0]);
    let made = exploded(&mut shapes, &[&a, &b], &ways).unwrap();
    assert_eq!(made.trails.len(), 1);
    close(made.trails[0].end_point(), Vec3::X * 7.0);
    let fault =
        |shapes: &mut Shapes, bodies: &[&Body], how: &Explosion| exploded(shapes, bodies, how).unwrap_err().fault;
    let concentric = Explosion::Outwards { gap: 1.0 };
    assert_eq!(fault(&mut shapes, &[&a, &b], &concentric), Fault::Refused);
    assert_eq!(fault(&mut shapes, &[&a], &ways), Fault::Argument);
    assert_eq!(fault(&mut shapes, &[], &concentric), Fault::Argument);
    let bad = Explosion::Along { axis: Vec3::ZERO, gap: 1.0 };
    assert_eq!(fault(&mut shapes, &[&a], &bad), Fault::Argument);
    let bad = Explosion::Along { axis: Vec3::X, gap: -1.0 };
    assert_eq!(fault(&mut shapes, &[&a], &bad), Fault::Argument);
}

/// The time for the trails of a finely meshed part among others: a wheel with a round groove. Run it with `--release`.
#[test]
#[ignore = "measures the time"]
fn speed() -> Result<()> {
    let mut shapes = Shapes::default();
    let bar = |shapes: &mut Shapes, from: f64, to: f64, radius: f64| {
        let end = |y: f64| End { centre: Vec3::new(0.0, y, 0.0), radius };
        cone(shapes, end(from), end(to))
    };
    let wheel = bar(&mut shapes, -7.0, 7.0, 25.0)?;
    let groove = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Y }, 22.0, 4.5)?;
    let mut bodies = vec![cut(&shapes, &wheel, &[&groove])?];
    for i in 0..12 {
        let y = 8.0 + 2.0 * f64::from(i);
        bodies.push(bar(&mut shapes, y, y + 1.5, 9.0)?);
    }
    let ways = (0..13).map(|i| Vec3::Y * (f64::from(i) * 12.0)).collect();
    let apart = exploded(&mut shapes, &bodies.iter().collect::<Vec<_>>(), &Explosion::Given(ways))?;
    let view = View::along(Vec3::new(-1.0, 0.62, -0.32), Vec3::Z)?;
    let clock = std::time::Instant::now();
    let ink = apart.trail_ink(&view)?;
    println!("{} triangles, {} lines in {:?}", bodies[0].mesh.triangles.len(), ink.strokes.len(), clock.elapsed());
    Ok(())
}
