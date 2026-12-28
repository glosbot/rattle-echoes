// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Threads against closed formulas, and bolts in their nuts.

use body::measure::{Thing, Tree, apart};
use body::{Body, Shapes, measure, topology};
use feature::thread::{Finish, Fit, Shape, Side, Size, Thread, Tip, cut, find, rod, shown};
use feature::{End, cone, cuboid};
use geom::Frame;
use num::{Fault, Matrix, Vec3};
use std::f64::consts::PI;

fn post(shapes: &mut Shapes, from: f64, to: f64, radius: f64) -> Body {
    let end = |height: f64| End { centre: Vec3::Z * height, radius };
    cone(shapes, end(from), end(to)).unwrap()
}

/// The mean of the square of the distance from the axis over one pitch, by Simpson's rule on the pieces of the profile.
/// Times pi it is the area of every cut across a parallel thread. Written down here anew, from the shape alone.
fn mean_square(size: &Size, shape: &Shape) -> f64 {
    let [low, high] = size.flanks.map(f64::tan);
    let (r2, p) = (shape.pitch / 2.0, size.pitch);
    // How far from the middle of the ridge both flanks are at a distance from the axis
    let wide = |r: f64| size.ridge - (r - r2) * (low + high);
    let tip = |kind: Tip, radius: f64, up: bool| -> (f64, Option<(f64, f64)>) {
        let Tip::Full(round) = kind else { return (radius, None) };
        assert_eq!(low, high);
        let angle = low.atan();
        let free = if up { size.ridge } else { p - size.ridge };
        let sign = if up { 1.0 } else { -1.0 };
        let apex = r2 + sign * free / 2.0 / low;
        let middle = apex - sign * round / angle.sin();
        (middle + sign * round * angle.sin(), Some((middle, sign * round)))
    };
    let (crest, over) = tip(shape.at_major, shape.major / 2.0, true);
    let (ground, under) = tip(shape.at_minor, shape.minor / 2.0, false);
    let simpson = |f: &dyn Fn(f64) -> f64, a: f64, b: f64| {
        let n = 2000;
        let h = (b - a) / n as f64;
        (0..=n)
            .map(|i| {
                f(a + h * i as f64)
                    * if i == 0 || i == n {
                        1.0
                    } else if i % 2 == 1 {
                        4.0
                    } else {
                        2.0
                    }
            })
            .sum::<f64>()
            * h
            / 3.0
    };
    // Layers of ridge between ground and crest, then the arcs
    let mut sum = ground * ground * p + simpson(&|r| 2.0 * r * wide(r), ground, crest);
    let cap = |(middle, round): (f64, f64), from: f64| {
        let half = (round * round - (from - middle).powi(2)).sqrt();
        simpson(
            &|t| {
                let z = half * t.sin();
                ((middle + round.signum() * (round * round - z * z).max(0.0).sqrt()).powi(2) - from * from)
                    * half
                    * t.cos()
            },
            -PI / 2.0,
            PI / 2.0,
        )
    };
    if let Some(arc) = over {
        sum += cap(arc, crest);
    }
    if let Some(arc) = under {
        sum += cap(arc, ground);
    }
    sum / p
}

fn close(found: f64, expected: f64, part: f64, what: &str) {
    assert!((found / expected - 1.0).abs() < part, "{what}: {found} and not {expected}");
}

#[test]
fn a_rod_of_each_family_has_the_volume_of_its_profile() {
    for (name, faces) in [
        ("M10", 6),
        ("1/4-20 UNC", 6),
        ("G 1/8", 6),
        ("Tr 20x4", 6),
        ("1/2-10 ACME", 6),
        ("Sq 20x8 P4", 10),
        ("Rd 20x1/8", 6),
        ("S 20x4", 6),
    ] {
        let mut shapes = Shapes::default();
        let size = find(name).unwrap();
        let length = 2.3 * size.pitch;
        let mut thread = Thread::new(Frame::WORLD, size.clone(), Side::Outside, length).unwrap();
        thread.left = name == "G 1/8";
        let body = rod(&mut shapes, &thread, [0.0; 2]).unwrap();
        let found = measure(&shapes, &body).unwrap();
        if !name.starts_with('S') || name.starts_with("Sq") {
            close(found.volume, PI * mean_square(&size, &thread.shape) * length, 2e-7, name);
        }
        let parts = topology(&shapes, &body).unwrap();
        let round =
            [thread.shape.at_major, thread.shape.at_minor].iter().filter(|tip| matches!(tip, Tip::Full(_))).count();
        println!("{name}: {} faces, {} edges, {round} round", parts.faces.len(), parts.edges.len());
        assert_eq!(parts.faces.len(), faces, "{name}");
    }
}

/// The body is somewhere else and lies on its side, and the thread is a left-hand one: the same volume, and its mirror
/// image is the right-hand one.
#[test]
fn left_is_the_mirror_image_of_right() {
    let mut shapes = Shapes::default();
    let axis = Frame::new(Vec3::new(300.0, -200.0, 50.0), Vec3::new(1.0, 2.0, 0.5), Vec3::new(0.0, 1.0, 0.0)).unwrap();
    let mut thread = Thread::new(axis, find("M10").unwrap(), Side::Outside, 3.0).unwrap();
    let right = rod(&mut shapes, &thread, [0.0; 2]).unwrap();
    thread.left = true;
    let left = rod(&mut shapes, &thread, [0.0; 2]).unwrap();
    // The mirror through the axis and its x leaves the first ridge in its place
    let plane = Frame::around(axis.origin, axis.y).unwrap();
    let other = feature::moved(&mut shapes, &right, &feature::mirror(&plane).unwrap()).unwrap();
    let all = [&right, &left, &other].map(|body| measure(&shapes, body).unwrap());
    close(all[1].volume, all[0].volume, 1e-9, "volume");
    assert!((all[1].centre - all[2].centre).length() < 1e-6);
    let common = body::intersect(&shapes, &left, &other).unwrap();
    close(measure(&shapes, &common).unwrap().volume, all[0].volume, 1e-5, "what both have");
}

/// The mesh of a pair in place: nothing in common, and the gap that the profile has.
fn pair(shapes: &mut Shapes, name: &str, classes: Option<[&str; 2]>, air: f64) -> f64 {
    let size = find(name).unwrap();
    let length = 2.0 * size.pitch;
    let mut bolt = Thread::new(Frame::WORLD, size.clone(), Side::Outside, length).unwrap();
    let mut nut = Thread { side: Side::Inside, shape: size.inside.unwrap(), ..bolt.clone() };
    (bolt.air, nut.air) = (air, air);
    if let Some([outside, inside]) = classes {
        bolt.shape = size.made(Side::Outside, outside, Fit::Tight).unwrap();
        nut.shape = size.made(Side::Inside, inside, Fit::Tight).unwrap();
    }
    nut.finish[1] = Finish::Through;
    let place = Frame { origin: Vec3::Z * (length / 2.0), ..Frame::WORLD };
    let block = cuboid(shapes, &place, Vec3::new(1.5 * size.diameter, 1.5 * size.diameter, length)).unwrap();
    let nut = cut(shapes, &block, &nut).unwrap();
    bolt.ends = [-0.4 * size.pitch, length + 0.3 * size.pitch];
    let bolt = rod(shapes, &bolt, [0.0; 2]).unwrap();
    let parts = [&bolt, &nut].map(|body| (topology(shapes, body).unwrap(), Tree::new(&body.mesh).unwrap()));
    assert!(body::intersect(shapes, &bolt, &nut).unwrap().mesh.triangles.is_empty(), "{name}: they share room");
    let one = Thing::Body { shapes, mesh: &bolt.mesh, topology: &parts[0].0, tree: &parts[0].1 };
    let two = Thing::Body { shapes, mesh: &nut.mesh, topology: &parts[1].0, tree: &parts[1].1 };
    apart(&one, &two, &Matrix::IDENTITY).unwrap().distance
}

#[test]
fn a_bolt_goes_into_its_nut_without_touching() {
    let mut shapes = Shapes::default();
    // Between the flanks, across them: the pitch diameters are apart by the 32 um of position g
    let gap = pair(&mut shapes, "M10", Some(["6g", "6H"]), 0.0);
    let size = find("M10").unwrap();
    let lead = size.pitch / (PI * size.outside.unwrap().pitch);
    println!("M10 6g in 6H: {gap}");
    // In the plane through the axis the flanks are 0.016 sin 30 apart; in space the climb makes it a little less
    let plane: f64 = 0.016 * 0.5;
    assert!(gap <= plane + 1e-6 && gap > plane * (1.0 - lead * lead) - 1e-6, "{gap}");
    // A gap of 0.1 mm on each side of two threads without tolerance
    let gap = pair(&mut shapes, "Tr 20x4", None, 0.1);
    println!("Tr 20x4 with air: {gap}");
    assert!(gap <= 0.2 + 1e-6 && gap > 0.198, "{gap}");
}

#[test]
fn cut_into_a_pin_and_a_hole() {
    let mut shapes = Shapes::default();
    let size = find("M10").unwrap();
    let mut thread = Thread::new(Frame::WORLD, size.clone(), Side::Outside, 6.0).unwrap();
    let across = PI * mean_square(&size, &thread.shape);
    let pin = post(&mut shapes, 0.0, 10.0, 5.0);
    let body = cut(&mut shapes, &pin, &thread).unwrap();
    close(measure(&shapes, &body).unwrap().volume, across * 6.0 + PI * 25.0 * 4.0, 2e-7, "pin");
    // The crest is the wall of the pin itself: ends, wall and crest, ground, two flanks, the wall at the end of the groove
    assert_eq!(topology(&shapes, &body).unwrap().faces.len(), 7);
    // A thicker pin is turned down
    let thick = post(&mut shapes, 0.0, 10.0, 5.5);
    let body = cut(&mut shapes, &thick, &thread).unwrap();
    close(measure(&shapes, &body).unwrap().volume, across * 6.0 + PI * 5.5 * 5.5 * 4.0, 2e-7, "thick pin");
    // A thinner one cannot have it
    let thin = post(&mut shapes, 0.0, 10.0, 4.9);
    assert_eq!(cut(&mut shapes, &thin, &thread).unwrap_err().fault, Fault::Refused);
    let words = shown(&shapes, &pin, &thread, "6g").unwrap();
    assert_eq!((words.text.as_str(), words.wall, words.whole), ("M10x1.5-6g", 10.0, [0.0, 6.0]));
    assert_eq!(shown(&shapes, &pin, &thread, "6H").unwrap_err().fault, Fault::Refused);

    thread = Thread::new(Frame::WORLD, size.clone(), Side::Inside, 6.0).unwrap();
    let taken = PI * mean_square(&size, &thread.shape) * 6.0;
    let place = Frame { origin: Vec3::Z * 5.0, ..Frame::WORLD };
    let block = cuboid(&mut shapes, &place, Vec3::new(20.0, 20.0, 10.0)).unwrap();
    let body = cut(&mut shapes, &block, &thread).unwrap();
    close(measure(&shapes, &body).unwrap().volume, 4000.0 - taken, 2e-7, "without a hole");
    let radius = thread.crest_diameter().unwrap() / 2.0;
    let drill = post(&mut shapes, -1.0, 11.0, radius);
    let bored = body::cut(&shapes, &block, &[&drill]).unwrap();
    let body = cut(&mut shapes, &bored, &thread).unwrap();
    close(measure(&shapes, &body).unwrap().volume, 4000.0 - taken - PI * radius * radius * 4.0, 2e-7, "hole");
}

/// The published diameters of M10 are 10, 9.026 and 8.376 mm (ISO 724). The ground of a bolt lies deeper, on its root.
#[test]
fn what_a_drawing_shows() {
    let mut shapes = Shapes::default();
    let size = find("M10").unwrap();
    let pin = post(&mut shapes, 0.0, 20.0, 5.0);
    let mut thread = Thread::new(Frame::WORLD, size.clone(), Side::Outside, 12.0).unwrap();
    (thread.ends[0], thread.left) = (4.0, true);
    thread.finish = [Finish::RunOut(3.0), Finish::RunOut(2.0)];
    let words = shown(&shapes, &pin, &thread, "6g").unwrap();
    assert_eq!((words.text.as_str(), words.wall, words.whole), ("M10x1.5-6g-LH", 10.0, [7.0, 10.0]));
    // Both circles lie on the grooves of the body that `cut` makes
    let body = cut(&mut shapes, &pin, &thread).unwrap();
    let deepest = body.mesh.points.iter().filter(|p| p.z > 7.2 && p.z < 9.8).map(|p| p.x.hypot(p.y));
    let deepest = deepest.fold(f64::INFINITY, f64::min);
    for (circle, height) in words.ground.iter().zip([7.0, 10.0]) {
        let p = circle.start_point();
        close(p.x.hypot(p.y), deepest, 1e-6, "ground");
        assert_eq!(p.z, height);
    }
    // In a hole the grooves go out to the thread's diameter, or a little farther
    let inside = Thread::new(Frame::WORLD, size, Side::Inside, 6.0).unwrap();
    let place = Frame { origin: Vec3::Z * 5.0, ..Frame::WORLD };
    let block = cuboid(&mut shapes, &place, Vec3::new(20.0, 20.0, 10.0)).unwrap();
    assert_eq!(shown(&shapes, &block, &inside, "6H").unwrap_err().fault, Fault::Refused);
    let drill = post(&mut shapes, -1.0, 11.0, 8.5 / 2.0);
    let bored = body::cut(&shapes, &block, &[&drill]).unwrap();
    let words = shown(&shapes, &bored, &inside, "6H").unwrap();
    assert_eq!((words.text.as_str(), words.wall), ("M10x1.5-6H", 8.5));
    let p = words.ground[0].start_point();
    assert!(p.x.hypot(p.y) >= 5.0 && p.x.hypot(p.y) < 5.2, "{p:?}");
    let wide = post(&mut shapes, -1.0, 11.0, 5.3);
    let bored = body::cut(&shapes, &block, &[&wide]).unwrap();
    assert_eq!(shown(&shapes, &bored, &inside, "").unwrap_err().fault, Fault::Refused);
}

/// Crests that are arcs touch the wall along a line. They leave no skin there, and the body stays whole.
#[test]
fn round_crests_on_a_wall_that_they_touch() {
    let mut shapes = Shapes::default();
    let size = find("G 1/8").unwrap();
    let thread = Thread::new(Frame::WORLD, size.clone(), Side::Outside, 3.0).unwrap();
    let radius = thread.crest_diameter().unwrap() / 2.0;
    let pin = post(&mut shapes, 0.0, 5.0, radius);
    let body = cut(&mut shapes, &pin, &thread).unwrap();
    let across = PI * mean_square(&size, &thread.shape);
    close(measure(&shapes, &body).unwrap().volume, across * 3.0 + PI * radius * radius * 2.0, 2e-7, "G 1/8");
    let parts = topology(&shapes, &body).unwrap();
    assert_eq!(parts.faces.len(), 8);
}

#[test]
fn run_out_and_wrong_input() {
    let mut shapes = Shapes::default();
    let size = find("M10").unwrap();
    let pin = post(&mut shapes, 0.0, 20.0, 5.0);
    let mut thread = Thread::new(Frame::WORLD, size, Side::Outside, 12.0).unwrap();
    thread.ends[0] = 4.0;
    thread.finish = [Finish::RunOut(3.0), Finish::RunOut(3.0)];
    let body = cut(&mut shapes, &pin, &thread).unwrap();
    assert_eq!(body::pieces(&body).unwrap().len(), 1);
    // Two ends, the wall with the crest, ground, two flanks and the cones of both run-outs
    assert_eq!(topology(&shapes, &body).unwrap().faces.len(), 8);
    for (ends, finish) in [
        ([4.0, 4.0], [Finish::Wall; 2]),
        ([4.0, 9.0], [Finish::RunOut(3.0); 2]),
        ([4.0, f64::NAN], [Finish::Wall; 2]),
        ([4.0, 9.0], [Finish::RunOut(0.0), Finish::Wall]),
        ([40.0, 49.0], [Finish::Wall; 2]),
    ] {
        let wrong = Thread { ends, finish, ..thread.clone() };
        assert_eq!(cut(&mut shapes, &pin, &wrong).unwrap_err().fault, Fault::Refused, "{ends:?}");
    }
    let wrong = Thread { shape: Shape { minor: 9.5, ..thread.shape }, ..thread.clone() };
    assert_eq!(cut(&mut shapes, &pin, &wrong).unwrap_err().fault, Fault::Refused);
}
