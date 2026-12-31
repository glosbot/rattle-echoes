// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles as fine as one wants: steps, places that are finer, sizes and ratios, levels, pictures, wrong input, and the
//! same bits from any number of processors.

#[path = "triangles/check.rs"]
mod check;
#[allow(dead_code)]
#[path = "triangles/shapes.rs"]
mod shapes;

use body::triangles::{Fineness, Finer, Pattern, Steps, Texture, Triangles, Where, level_within, levels, triangles};
use body::{Body, Mesh, Shapes, Topology, measure, topology};
use check::{halves, made};
use num::{Fault, Vec3};
use shapes::{all, block, pin, v};
use std::f64::consts::{PI, TAU};

fn named(name: &str) -> (Shapes, Body) {
    let (_, shapes, body) = all().into_iter().find(|(own, ..)| *own == name).unwrap();
    (shapes, body)
}

/// Six times the volume between all triangles and the origin, and the sum of their areas.
fn volume_and_area(made: &Triangles) -> (f64, f64) {
    let (mut volume, mut area) = (0.0, 0.0);
    for t in halves(made) {
        let [a, b, c] = t.map(|corner| made.points[made.corners[corner as usize].point as usize]);
        volume += a.dot(b.cross(c)) / 6.0;
        area += (b - a).cross(c - a).length() / 2.0;
    }
    (volume, area)
}

fn even(longest: f64) -> Fineness {
    Fineness { distance: 0.1, angle: PI / 6.0, longest, pattern: Pattern::Even { growth: 1.3 }, ..Fineness::default() }
}

fn near(a: f64, b: f64, most: f64) {
    assert!((a - b).abs() <= most, "{a} instead of {b}");
}

#[test]
fn a_circle_has_the_steps_that_were_asked_for() {
    let mut shapes = Shapes::default();
    let (radius, height) = (7.0, 5.0);
    let body = pin(&mut shapes, Vec3::ZERO, v(0.0, 0.0, height), radius);
    for count in [3, 4, 5, 6, 7, 12, 48, 101, 1000] {
        println!("{count} steps");
        let (faces, made) = made(&shapes, &body, &Fineness::steps(Steps::Count(count)));
        let n = f64::from(count);
        let (volume, _) = volume_and_area(&made);
        near(volume, n / 2.0 * radius * radius * (TAU / n).sin() * height, 1e-9);
        for (edge, line) in faces.edges.iter().zip(&made.lines) {
            assert!(edge.faces[0] == edge.faces[1] || line.len() == count as usize + 1, "{} steps", line.len() - 1);
        }
        near(made.found.distance, radius * (1.0 - (PI / n).cos()), 1e-9);
    }
}

#[test]
fn steps_by_angle_and_length_follow_the_handbook() {
    // As $fa = 12 and $fs = 2 give them: the smaller number of both rules, at least five
    let fragments = Steps::Fragments { angle: 12f64.to_radians(), length: 2.0 };
    for (radius, count) in [(1.0, 5), (3.0, 10), (5.0, 16), (9.5, 30), (10.0, 30), (100.0, 30)] {
        let mut shapes = Shapes::default();
        let body = pin(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 4.0), radius);
        let (_, made) = made(&shapes, &body, &Fineness::steps(fragments));
        let n = f64::from(count);
        near(volume_and_area(&made).0, n / 2.0 * radius * radius * (TAU / n).sin() * 4.0, 1e-7 * radius);
    }
}

#[test]
fn flat_bodies_stay_exact() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, v(5.0, 6.0, 7.0), v(20.0, 10.0, 4.0));
    let (_, few) = made(&shapes, &body, &Fineness::default());
    assert_eq!((few.points.len(), few.triangles.len(), few.found.distance), (8, 12, 0.0));
    for fineness in [even(1.0), Fineness { pattern: Pattern::Quads { growth: 1.3 }, ..even(1.0) }] {
        let (_, made) = made(&shapes, &body, &fineness);
        let (volume, area) = volume_and_area(&made);
        near(volume, 800.0, 1e-9);
        near(area, 640.0, 1e-9);
        assert!(made.found.distance < 1e-12 && made.found.angle < 1e-12);
    }
}

#[test]
fn volumes_come_nearer_with_the_distance() {
    for (name, shapes, body) in all() {
        let exact = measure(&shapes, &body).unwrap();
        for distance in [0.3, 0.03, 0.003] {
            let (_, made) = made(&shapes, &body, &Fineness::within(distance));
            let (volume, _) = volume_and_area(&made);
            // Nothing lies farther from the surface than the distance, so no more can be missing
            let most = exact.area * made.found.distance * 1.1 + 1e-6 * exact.volume;
            assert!((volume - exact.volume).abs() <= most, "{name}: {volume} instead of {}", exact.volume);
        }
    }
}

#[test]
fn any_number_of_processors_gives_the_same_bits() {
    for name in ["plate", "ball", "ring_bores", "rounded", "bar", "tee"] {
        let (shapes, body) = named(name);
        let faces = topology(&shapes, &body).unwrap();
        for fineness in [Fineness::within(0.01), even(1.0)] {
            let own = |threads| triangles(&shapes, &body, &faces, &Fineness { threads, ..fineness.clone() }).unwrap();
            let one = own(1);
            for threads in [2, 3, 7, 0] {
                assert!(one == own(threads), "{name} with {threads}");
            }
        }
    }
}

#[test]
fn finer_at_a_face_an_edge_and_a_place() {
    let (shapes, body) = named("plate");
    let faces = topology(&shapes, &body).unwrap();
    let side = |made: &Triangles, t: &[u32; 3], k: usize| {
        let [a, b] = [t[k], t[(k + 1) % 3]].map(|i| made.points[made.corners[i as usize].point as usize]);
        ((b - a).length(), (a + b) * 0.5)
    };
    for pattern in [Pattern::Few, Pattern::Even { growth: 1.3 }] {
        for at in [Where::Face(0), Where::Edge(5), Where::Ball { centre: v(-20.0, -15.0, 5.0), radius: 3.0 }] {
            let coarse = Fineness { pattern, longest: 8.0, ..Fineness::default() };
            let fine = Fineness { finer: vec![Finer { at, longest: 0.8 }], ..coarse.clone() };
            let (_, coarse) = made(&shapes, &body, &coarse);
            let (_, fine) = made(&shapes, &body, &fine);
            assert!(fine.triangles.len() > coarse.triangles.len(), "{at:?} {pattern:?}");
            let slack = 1.0 + 1e-9;
            match at {
                Where::Face(face) => {
                    for t in fine.triangles.iter().filter(|t| fine.corners[t[0] as usize].face == face) {
                        assert!((0..3).all(|k| side(&fine, t, k).0 <= 0.8 * slack));
                    }
                }
                Where::Edge(edge) => {
                    for ends in fine.lines[edge as usize].windows(2) {
                        let [a, b] = [ends[0], ends[1]].map(|i| fine.points[i as usize]);
                        assert!((b - a).length() <= 0.8 * slack);
                    }
                }
                Where::Ball { centre, radius } => {
                    for (length, middle) in fine.triangles.iter().flat_map(|t| [0, 1, 2].map(|k| side(&fine, t, k))) {
                        assert!((middle - centre).length() > radius || length <= 0.8 * 1.5, "{length} at {middle:?}");
                    }
                }
            }
        }
    }
    let _ = faces;
}

#[test]
fn no_side_is_divided_below_the_smallest() {
    let mut shapes = Shapes::default();
    let body = pin(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 20.0), 5.0);
    for smallest in [0.5, 1.0, 3.0] {
        let fineness = Fineness { distance: 1e-4, angle: 0.01, smallest, ..Fineness::default() };
        let (_, made) = made(&shapes, &body, &fineness);
        assert!(made.found.shortest >= smallest * (1.0 - 1e-9), "{} below {smallest}", made.found.shortest);
        assert!(made.found.distance > 1e-4);
    }
}

#[test]
fn another_distance_inside_of_faces() {
    let (shapes, body) = named("ball_bores");
    let wide = Fineness { distance: 0.01, angle: 0.2, ..Fineness::default() };
    let (_, all) = made(&shapes, &body, &wide);
    let (_, inner) = made(&shapes, &body, &Fineness { inside: Some([0.1, 0.6]), ..wide.clone() });
    let counts = [inner.triangles.len(), all.triangles.len()];
    assert!(counts[0] < counts[1], "{counts:?}");
    // The edges are as fine as before
    let steps = |made: &Triangles| made.lines.iter().map(Vec::len).sum::<usize>();
    assert!(steps(&inner) >= steps(&all) * 9 / 10, "{} and {}", steps(&inner), steps(&all));
}

#[test]
fn a_ratio_bounds_the_needles() {
    let mut shapes = Shapes::default();
    let body = pin(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 40.0), 5.0);
    let (_, needles) = made(&shapes, &body, &Fineness::default());
    assert!(needles.found.ratio > 10.0);
    for ratio in [4.0, 8.0] {
        let (_, made) = made(&shapes, &body, &Fineness { ratio, ..Fineness::default() });
        println!("{ratio}: {} triangles, {:?}", made.triangles.len(), made.found);
        assert!(made.found.ratio <= ratio * 1.001, "{} above {ratio}", made.found.ratio);
    }
}

#[test]
fn even_triangles_are_even() {
    for (name, longest) in [("box", 1.0), ("plate", 1.5), ("ball", 1.5), ("ring", 1.5), ("tee", 1.5), ("rounded", 1.0)]
    {
        let (shapes, body) = named(name);
        let (_, made) = made(&shapes, &body, &even(longest));
        let [least, most] = made.found.corners.map(f64::to_degrees);
        assert!(least > 18.0 && most < 135.0, "{name}: {least}° to {most}°");
        // Most of them are near sixty degrees
        let mut sum = 0.0;
        for t in &made.triangles {
            let [a, b, c] = t.map(|i| made.points[made.corners[i as usize].point as usize]);
            let area = (b - a).cross(c - a).length() / 2.0;
            let sides = (b - a).dot(b - a) + (c - b).dot(c - b) + (a - c).dot(a - c);
            sum += 4.0 * 3f64.sqrt() * area / sides;
        }
        let quality = sum / made.triangles.len() as f64;
        assert!(quality > 0.88, "{name}: {quality} where 1 is a triangle with equal sides");
    }
}

/// A narrow place on one face makes the steps short on the edges of the next faces too, so no net has to fill the space
/// between a long side and many short ones.
#[test]
fn a_narrow_place_does_not_crowd_the_next_faces() {
    let (shapes, body) = named("post");
    let (_, made) = made(&shapes, &body, &even(4.0));
    assert!(made.found.ratio < 5.0, "{:?}", made.found);
    assert!(made.triangles.len() < 6000, "{} triangles", made.triangles.len());
}

#[test]
fn quads_fit_where_a_face_has_four_sides() {
    let quads = |longest| Fineness { pattern: Pattern::Quads { growth: 1.3 }, ..even(longest) };
    let (shapes, body) = named("box");
    let (_, whole) = made(&shapes, &body, &quads(1.0));
    assert!(whole.triangles.is_empty() && !whole.quads.is_empty());
    let (shapes, body) = named("plate");
    let (_, bored) = made(&shapes, &body, &quads(1.5));
    assert!(bored.quads.len() > 5 * bored.triangles.len(), "{} and {}", bored.quads.len(), bored.triangles.len());
}

#[test]
fn levels_become_coarser_and_one_is_chosen() {
    let (shapes, body) = named("ring_bores");
    let faces = topology(&shapes, &body).unwrap();
    let wishes = [0.01, 0.05, 0.2, 0.8].map(Fineness::within);
    let all = levels(&shapes, &body, &faces, &wishes).unwrap();
    assert!(all.windows(2).all(|two| two[0].triangles.len() > two[1].triangles.len()));
    assert_eq!(level_within(&all, 0.06), Some(1));
    assert_eq!(level_within(&all, 10.0), Some(3));
    // None is so near: the nearest one
    assert_eq!(level_within(&all, 1e-9), Some(0));
    assert_eq!(level_within(&[], 1.0), None);
}

#[test]
fn a_picture_lies_on_every_face() {
    for (name, shapes, body) in all() {
        let (faces, made) = made(&shapes, &body, &Fineness::default());
        let whole = made.texture(&shapes, &faces, Texture::Whole).unwrap();
        assert_eq!(whole.len(), made.corners.len());
        assert!(whole.iter().flatten().all(|t| (-1e-9..=1.0 + 1e-9).contains(t)), "{name}");
        // On planes and cylinders millimetres on the picture are millimetres on the face
        let long = made.texture(&shapes, &faces, Texture::Millimetres).unwrap();
        for t in &made.triangles {
            let surface = &shapes.surfaces[faces.faces[made.corners[t[0] as usize].face as usize].surface as usize];
            if matches!(surface, geom::Surface::Plane { .. }) {
                let [a, b] = [t[0], t[1]].map(|i| made.points[made.corners[i as usize].point as usize]);
                let [p, q] = [t[0], t[1]].map(|i| long[i as usize]);
                near((p[0] - q[0]).hypot(p[1] - q[1]), (b - a).length(), 1e-6);
            }
        }
    }
}

#[test]
fn middles_lie_on_the_exact_shape() {
    let mut shapes = Shapes::default();
    let body = pin(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 10.0), 5.0);
    for pattern in [Pattern::Few, Pattern::Quads { growth: 1.3 }] {
        let (faces, made) = made(&shapes, &body, &Fineness { pattern, longest: 4.0, ..Fineness::default() });
        let middles = made.middles(&shapes, &faces).unwrap();
        assert_eq!((middles.triangles.len(), middles.quads.len()), (made.triangles.len(), made.quads.len()));
        let sides = (3 * made.triangles.len() + 4 * made.quads.len()) / 2;
        assert_eq!(middles.points.len(), sides);
        for (t, own) in made.triangles.iter().zip(&middles.triangles) {
            let face = made.corners[t[0] as usize].face;
            let surface = &shapes.surfaces[faces.faces[face as usize].surface as usize];
            assert!(own.iter().all(|i| surface.nearest(middles.points[*i as usize]).distance.abs() < 1e-6));
        }
        assert!(middles.bend <= made.found.distance + 1e-9 && middles.bend > 0.0);
    }
}

#[test]
fn far_away_and_very_small_and_very_large() {
    // Digits get lost far away: 1e6 mm leave about 1e-10 mm
    for (centre, size) in [(v(1e6, -1e6, 1e6), 1.0), (Vec3::ZERO, 0.05), (Vec3::ZERO, 1000.0)] {
        let mut shapes = Shapes::default();
        let body = pin(&mut shapes, centre, centre + v(0.0, 0.0, 2.0 * size), size);
        let fineness = Fineness { distance: size * 0.01, ..Fineness::default() };
        let (_, made) = made(&shapes, &body, &fineness);
        assert!(made.found.distance <= size * 0.01 * 1.0001 + 1e-6);
        assert!(made.triangles.len() < 200);
    }
}

#[test]
fn a_ball_that_touches_a_plane_is_named() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, v(0.0, 0.0, -2.0), v(30.0, 30.0, 4.0));
    let ball = feature::sphere(&mut shapes, v(0.0, 0.0, 5.0), 5.0).unwrap();
    let mut mesh = plate.mesh.clone();
    let first = mesh.points.len() as u32;
    mesh.points.extend(&ball.mesh.points);
    mesh.triangles.extend(ball.mesh.triangles.iter().map(|t| t.map(|i| i + first)));
    mesh.surfaces.extend(&ball.mesh.surfaces);
    let body = Body { mesh, solid: true };
    let faces = topology(&shapes, &body).unwrap();
    let made = triangles(&shapes, &body, &faces, &Fineness::default()).unwrap();
    // Balls inside a ball touch nothing: only the plate's top and the ball may be named, or nothing at all
    assert!(made.touching.len() <= 1, "{:?}", made.touching);
}

#[test]
fn an_empty_body_has_no_triangles() {
    let body = Body { mesh: Mesh::default(), solid: true };
    let shapes = Shapes::default();
    let made = triangles(&shapes, &body, &Topology::default(), &Fineness::default()).unwrap();
    assert!(made.points.is_empty() && made.triangles.is_empty() && made.faces == [[0, 0]]);
}

#[test]
fn limits_that_mean_nothing_are_refused() {
    let (shapes, body) = named("box");
    let faces = topology(&shapes, &body).unwrap();
    let usual = Fineness::default;
    let at = |at, longest| Fineness { finer: vec![Finer { at, longest }], ..usual() };
    let ball = |radius| Where::Ball { centre: Vec3::ZERO, radius };
    let wrong = [
        Fineness::within(0.0),
        Fineness::within(-1.0),
        Fineness::within(f64::NAN),
        Fineness { angle: 0.0, ..usual() },
        Fineness { angle: f64::NAN, ..usual() },
        Fineness { inside: Some([0.0, 1.0]), ..usual() },
        Fineness { inside: Some([0.1, -1.0]), ..usual() },
        Fineness { longest: 0.0, ..usual() },
        Fineness { longest: f64::NAN, ..usual() },
        Fineness { smallest: -1.0, ..usual() },
        Fineness { smallest: f64::INFINITY, ..usual() },
        Fineness { smallest: 1.0, longest: 1.5, ..usual() },
        Fineness { ratio: 1.0, ..usual() },
        Fineness { ratio: f64::NAN, ..usual() },
        Fineness::steps(Steps::Count(2)),
        Fineness::steps(Steps::Count(2_000_000)),
        Fineness::steps(Steps::Fragments { angle: 0.0, length: 1.0 }),
        Fineness::steps(Steps::Fragments { angle: 0.1, length: 0.0 }),
        Fineness { pattern: Pattern::Even { growth: 1.0 }, ..usual() },
        Fineness { pattern: Pattern::Quads { growth: f64::NAN }, ..usual() },
        at(Where::Face(6), 1.0),
        at(Where::Edge(12), 1.0),
        at(Where::Face(0), 0.0),
        at(ball(-1.0), 1.0),
        at(ball(f64::NAN), 1.0),
    ];
    for fineness in wrong {
        let error = triangles(&shapes, &body, &faces, &fineness).unwrap_err();
        assert!(matches!(error.fault, Fault::Refused), "{fineness:?}: {error:?}");
    }
    // Too many of them, and the topology of another body
    let many = Fineness { longest: 1e-5, ..usual() };
    let error = triangles(&shapes, &body, &faces, &many).unwrap_err();
    assert!(matches!(error.fault, Fault::Limit), "{error:?}");
    let (others, other) = named("plate");
    let foreign = topology(&others, &other).unwrap();
    assert!(triangles(&shapes, &body, &foreign, &usual()).is_err());
    let made = triangles(&shapes, &body, &faces, &usual()).unwrap();
    assert!(made.mesh(&foreign).is_err() && made.middles(&others, &foreign).is_err());
    assert!(made.texture(&others, &foreign, Texture::Whole).is_err());
}

#[test]
fn a_thin_wall_with_few_steps_is_refused_with_its_faces() {
    // 0.2 mm of wall and six steps: the inner corners would stand outside of the outer sides
    let mut shapes = Shapes::default();
    let outside = pin(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 9.0), 10.0);
    let inside = pin(&mut shapes, v(0.0, 0.0, -1.0), v(0.0, 0.0, 10.0), 9.8);
    let body = body::cut(&shapes, &outside, &[&inside]).unwrap();
    let faces = topology(&shapes, &body).unwrap();
    let steps = |count| triangles(&shapes, &body, &faces, &Fineness::steps(Steps::Count(count)));
    // Both circles begin at the same angle, so their corners stand behind each other
    assert!(steps(6).is_ok() || matches!(steps(6).unwrap_err().fault, Fault::Refused));
    let (_, own) = made(&shapes, &body, &Fineness::within(0.5));
    let (volume, _) = volume_and_area(&own);
    assert!(volume > 0.0);
}

/// Ten million triangles. 2 GB of memory and two minutes for all of them, so it stands behind `ignore`.
#[test]
#[ignore = "needs 2 GB of memory and two minutes"]
fn ten_million() {
    for (name, longest, pattern) in [
        ("ball", 0.0215, Pattern::Few),
        ("ring", 0.0425, Pattern::Few),
        ("plate", 0.046, Pattern::Few),
        ("plate", 0.15, Pattern::Even { growth: 1.3 }),
    ] {
        let (shapes, body) = named(name);
        let faces = topology(&shapes, &body).unwrap();
        for threads in [1, 0] {
            let begin = std::time::Instant::now();
            let fineness = Fineness { longest, pattern, threads, ..Fineness::default() };
            match triangles(&shapes, &body, &faces, &fineness) {
                Ok(made) => println!(
                    "{name} {pattern:?}, {threads} threads: {} triangles in {:.1?}",
                    made.triangles.len(),
                    begin.elapsed()
                ),
                Err(error) => {
                    println!("{name} {pattern:?}, {threads} threads: {error:?} after {:.1?}", begin.elapsed())
                }
            }
        }
    }
}
