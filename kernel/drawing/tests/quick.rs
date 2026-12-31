// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The quick view on triangles. The expected numbers are worked out by hand from the sizes of the bodies; the second
//! way for visible and hidden is a ray from a place on a line to the eye, against every triangle.

use body::{Body, Coarse, Shapes, cut};
use drawing::{Kind, QUICK_TOLERANCE, QuickBody, QuickLine, Shown, View, quick_ink, quick_lines};
use feature::{Axis, End, cone, cuboid, sphere, torus};
use geom::Frame;
use num::{Fault, Vec2, Vec3};
use std::f64::consts::TAU;

fn block(shapes: &mut Shapes, low: Vec3, size: Vec3) -> Body {
    cuboid(shapes, &Frame { origin: low + size / 2.0, ..Frame::WORLD }, size).expect("a box")
}

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius }).expect("a cylinder")
}

const COARSE: Coarse = Coarse { distance: 0.02, angle: 0.2, normals: 0.3 };

fn quick(shapes: &Shapes, body: &Body, coarse: Option<&Coarse>) -> QuickBody {
    QuickBody::from_body(shapes, body, coarse).expect("triangles")
}

fn view(bodies: &[QuickBody], view: &View) -> Vec<QuickLine> {
    quick_lines(bodies, view, QUICK_TOLERANCE).expect("a view")
}

fn length(line: &QuickLine) -> f64 {
    line.flat.windows(2).map(|two| (two[1] - two[0]).length()).sum()
}

fn total(lines: &[QuickLine], kind: Kind, visible: bool) -> f64 {
    lines.iter().filter(|l| l.kind == kind && l.visible == visible).map(length).sum()
}

fn near(found: f64, wanted: f64, by: f64, what: &str) {
    assert!((found - wanted).abs() <= by, "{what}: {found} and not {wanted}");
}

fn check(lines: &[QuickLine], kind: Kind, visible: f64, hidden: f64, by: f64) {
    near(total(lines, kind, true), visible, by, "visible");
    near(total(lines, kind, false), hidden, by, "hidden");
}

#[test]
fn box_from_the_front_the_top_and_cornerwise() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, Vec3::new(30.0, 20.0, 10.0));
    let bodies = [quick(&shapes, &body, None)];
    // Front: the rectangle of 30 by 10, and the same rectangle behind it
    let lines = view(&bodies, &View::front());
    check(&lines, Kind::Sharp, 80.0, 80.0, 1e-9);
    assert_eq!(total(&lines, Kind::Outline, true), 0.0);
    // Top: 30 by 20, the bottom under the top
    check(&view(&bodies, &View::top()), Kind::Sharp, 100.0, 100.0, 1e-9);
    // Isometric: every edge is shortened by the square root of 2/3, nine are seen and three are not
    let share = (2.0f64 / 3.0).sqrt();
    let lines = view(&bodies, &View::isometric());
    check(&lines, Kind::Sharp, 3.0 * 60.0 * share, 60.0 * share, 1e-9);
    // Two lines that meet in one state are one polyline
    assert!(lines.iter().filter(|l| l.visible).count() < 9);
}

/// An L of 40 by 30 with legs 10 wide, 5 deep in y: looked at along y, from the front.
#[test]
fn an_angle_and_a_u_shaped_block() {
    let mut shapes = Shapes::default();
    let whole = block(&mut shapes, Vec3::ZERO, Vec3::new(40.0, 5.0, 30.0));
    let away = block(&mut shapes, Vec3::new(10.0, -1.0, 10.0), Vec3::new(31.0, 7.0, 21.0));
    let angle = cut(&shapes, &whole, &[&away]).expect("an L");
    let bodies = [quick(&shapes, &angle, None)];
    // The border of the L is 140 long, and its back lies under it
    check(&view(&bodies, &View::front()), Kind::Sharp, 140.0, 140.0, 1e-9);
    // From the left all edges but those seen end-on are 150 long on the paper. Seen is the border of the near rectangle
    // of 5 by 30 alone, 70
    let lines = view(&bodies, &View::left());
    check(&lines, Kind::Sharp, 70.0, 80.0, 1e-9);
    // From the right the step is seen too, but for its lower edge under the upper edge of the end face
    let lines = view(&bodies, &View::right());
    check(&lines, Kind::Sharp, 75.0, 75.0, 1e-9);
}

#[test]
fn a_box_in_front_of_another() {
    let mut shapes = Shapes::default();
    // Seen from the front: A covers x 0..10, z 0..10 and stands before B, which covers x 5..15, z 5..15
    let a = block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 2.0, 10.0));
    let b = block(&mut shapes, Vec3::new(5.0, 10.0, 5.0), Vec3::new(10.0, 2.0, 10.0));
    let bodies = [quick(&shapes, &a, None), quick(&shapes, &b, None)];
    let lines = view(&bodies, &View::front());
    let of = |body: usize, visible: bool| -> f64 {
        lines.iter().filter(|l| l.body == body && l.visible == visible).map(length).sum()
    };
    near(of(0, true), 40.0, 1e-5, "A seen");
    near(of(0, false), 40.0, 1e-5, "the back of A");
    // Of B's square of 40 the two halves of 5 under A are hidden; its back lies under its front
    near(of(1, true), 30.0, 1e-5, "B seen");
    near(of(1, false), 10.0 + 40.0, 1e-5, "B hidden");
}

/// A tube of 10 and 6 mm radius, 30 long, along z.
fn tube(shapes: &mut Shapes) -> Body {
    let outer = rod(shapes, Vec3::ZERO, Vec3::Z * 30.0, 10.0);
    let bore = rod(shapes, -Vec3::Z, Vec3::Z * 31.0, 6.0);
    cut(shapes, &outer, &[&bore]).expect("a tube")
}

#[test]
fn a_tube_along_and_across_its_axis() {
    let mut shapes = Shapes::default();
    let body = tube(&mut shapes);
    for coarse in [None, Some(&COARSE)] {
        let bodies = [quick(&shapes, &body, coarse)];
        // The four circles. Chords are shorter than their arc by less than 0.1 % here.
        let round = TAU * 16.0;
        // The inner circle below lies under the border of the face above: where its chords are not those of the upper
        // circle, it shows a little through the bore.
        let lines = view(&bodies, &View::top());
        let (seen, behind) = (total(&lines, Kind::Sharp, true), total(&lines, Kind::Sharp, false));
        near(seen + behind, 2.0 * round, 0.002 * round, "all four circles");
        assert!(seen >= 0.998 * round && seen <= 1.002 * TAU * 22.0 && behind >= 0.998 * TAU * 10.0, "{seen} {behind}");
        // Across: the rectangle of 20 by 30 (the ends of the circles are straight lines there), the outlines of the
        // round faces are the sides, and the bore is hidden
        let lines = view(&bodies, &View::front());
        let sides = total(&lines, Kind::Outline, true);
        near(sides, 60.0, 0.01, "the sides");
        near(total(&lines, Kind::Outline, false), 60.0, 0.01, "the bore");
        for line in lines.iter().filter(|l| l.kind == Kind::Outline) {
            for p in &line.flat {
                // The sides of the outer face, and of the bore
                let limit = coarse.map_or(0.002, |c| 1.5 * c.distance);
                let on = |radius: f64| p.x.abs() <= radius + 1e-9 && p.x.abs() >= radius - limit;
                assert!(on(10.0) || on(6.0), "{p:?}");
            }
        }
    }
}

#[test]
fn a_ball_and_a_ring_have_outlines_near_their_circles() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::new(1.0, 2.0, 3.0), 5.0).expect("a ball");
    let bodies = [quick(&shapes, &ball, Some(&COARSE))];
    let slanted = View::along(Vec3::new(1.0, 2.0, -0.5), Vec3::Z).expect("a view");
    for way in [View::top(), View::isometric(), slanted] {
        let lines = view(&bodies, &way);
        let middle = way.point(Vec3::new(1.0, 2.0, 3.0));
        let seen = total(&lines, Kind::Outline, true);
        // An outline is made of sides of facets: it can lie a few times the distance of the facets inside of the true one
        // (the normals of a facet are then as far from square to the view), and its zigzag is a little longer
        for line in lines.iter().filter(|l| l.kind == Kind::Outline && l.visible) {
            for p in &line.flat {
                let out = (*p - Vec2::new(middle.x, middle.y)).length();
                assert!(out <= 5.0 + 1e-9 && out >= 5.0 - 6.0 * COARSE.distance, "{out}");
            }
        }
        assert!(seen > 0.98 * TAU * 5.0 && seen < 1.3 * TAU * 5.0, "{seen}");
    }
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let ring = torus(&mut shapes, &axis, 20.0, 4.0).expect("a ring");
    let lines = view(&[quick(&shapes, &ring, Some(&COARSE))], &View::top());
    // Along the axis: the outer and the inner circle, and under them their ends below
    let seen = total(&lines, Kind::Outline, true);
    assert!(seen > 0.98 * TAU * 40.0 && seen < 1.3 * TAU * 40.0, "{seen}");
    for line in lines.iter().filter(|l| l.kind == Kind::Outline && l.visible) {
        for p in &line.flat {
            let out = p.length();
            assert!(
                (out - 24.0).abs() <= 6.0 * COARSE.distance || (out - 16.0).abs() <= 6.0 * COARSE.distance,
                "{out}"
            );
        }
    }
}

/// A cube of 2 mm around the origin, the eye 10 above the middle: the near face is scaled by 10/9, the far one by 10/11.
#[test]
fn a_cube_in_perspective() {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
    let way = View { eye: Some(10.0), ..View::top() };
    let lines = view(&[quick(&shapes, &cube, None)], &way);
    // The near square has sides of 20/9. The far square of 20/11 and the four edges to it lie inside of it.
    let near_side = 20.0 / 9.0;
    let far_side = 20.0 / 11.0;
    let slant = 2f64.sqrt() * (near_side - far_side) / 2.0;
    check(&lines, Kind::Sharp, 4.0 * near_side, 4.0 * far_side + 4.0 * slant, 1e-9);
    // Places in space go back exactly
    for line in &lines {
        for p in &line.points {
            assert!((p.x.abs() - 1.0).abs() < 1e-12 && (p.y.abs() - 1.0).abs() < 1e-12 && p.z.abs() <= 1.0 + 1e-12);
        }
    }
    let inside = View { eye: Some(0.5), ..View::top() };
    let error = quick_lines(&[quick(&shapes, &cube, None)], &inside, QUICK_TOLERANCE).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
}

/// Turns about a skew axis and moves.
fn carried(p: Vec3) -> Vec3 {
    let axis = Vec3::new(1.0, 2.0, 3.0) / 14f64.sqrt();
    let (sin, cos) = 0.7f64.sin_cos();
    p * cos + axis.cross(p) * sin + axis * (axis.dot(p) * (1.0 - cos)) + Vec3::new(3.0, -4.0, 5.0)
}

fn moved(body: &QuickBody) -> QuickBody {
    QuickBody { points: body.points.iter().map(|&p| carried(p)).collect(), ..body.clone() }
}

/// A plate with a hole, a ring across it and a ball: enough to hide each other in many ways.
fn assembly() -> Vec<QuickBody> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::new(-20.0, -15.0, 0.0), Vec3::new(40.0, 30.0, 4.0));
    let hole = rod(&mut shapes, Vec3::new(5.0, 0.0, -1.0), Vec3::new(5.0, 0.0, 5.0), 6.0);
    let plate = cut(&shapes, &plate, &[&hole]).expect("a plate");
    let axis = Axis { origin: Vec3::new(-4.0, 0.0, 8.0), direction: Vec3::new(0.3, 1.0, 0.2) };
    let ring = torus(&mut shapes, &axis, 10.0, 2.0).expect("a ring");
    let ball = sphere(&mut shapes, Vec3::new(8.0, 3.0, 10.0), 4.0).expect("a ball");
    let coarse = Coarse { distance: 0.1, angle: 0.3, normals: 0.4 };
    [plate, ring, ball].iter().map(|body| quick(&shapes, body, Some(&coarse))).collect()
}

/// Whether a triangle lies before the place, on the way to the eye: Möller and Trumbore's test of a ray.
fn covered(bodies: &[QuickBody], from: Vec3, way: &View) -> bool {
    let (toward, most) = match way.eye {
        None => (way.place.z, f64::MAX),
        Some(far) => (way.place.origin + way.place.z * far - from, 1.0),
    };
    bodies.iter().any(|body| {
        body.triangles.iter().any(|t| {
            let [a, b, c] = t.map(|i| body.points[i as usize]);
            let (e1, e2) = (b - a, c - a);
            let h = toward.cross(e2);
            let det = e1.dot(h);
            if det.abs() <= 1e-9 * e1.length() * e2.length() * toward.length() {
                return false;
            }
            let s = from - a;
            let u = s.dot(h) / det;
            let q = s.cross(e1);
            let v = toward.dot(q) / det;
            let along = e2.dot(q) / det;
            u >= -1e-9 && v >= -1e-9 && u + v <= 1.0 + 1e-9 && along * toward.length() > 2e-6 && along < most
        })
    })
}

#[test]
fn a_ray_says_the_same_as_the_view() {
    let bodies = assembly();
    let slanted = View::along(Vec3::new(-1.0, 0.7, -0.9), Vec3::Z).expect("a view");
    let eye = View::from_eye(Vec3::new(60.0, -80.0, 70.0), Vec3::ZERO, Vec3::Z).expect("a view");
    for way in [View::front(), View::top(), View::isometric(), slanted, eye] {
        let lines = view(&bodies, &way);
        let (mut count, mut wrong, mut hidden) = (0, 0, 0);
        // Numbers that look random, the same every time
        let mut at = 0.618f64;
        for line in &lines {
            for (two, on) in line.points.windows(2).zip(line.flat.windows(2)) {
                // Shorter pieces may be taken into their neighbours
                if (on[1] - on[0]).length() < 0.002 {
                    continue;
                }
                at = (at * 97.31 + 0.1234).fract();
                let share = 0.1 + 0.8 * at;
                let place = two[0] + (two[1] - two[0]) * share;
                count += 1;
                hidden += usize::from(!line.visible);
                // A part shorter than 0.001 mm may be taken into its neighbours, and what is within twice the tolerance
                // of a side of a triangle may count either way: wrong is only what stays wrong that far around
                let along = (two[1] - two[0]) * (0.001 / (on[1] - on[0]).length());
                let (x, y) = (way.place.x * 2e-6, way.place.y * 2e-6);
                let differs = |step: &Vec3| covered(&bodies, place + *step, &way) == line.visible;
                if [Vec3::ZERO, along, -along, x, -x, y, -y].iter().all(differs) {
                    println!("{:?} {} {} {:?}", line.kind, line.visible, line.body, place);
                    wrong += 1;
                }
            }
        }
        assert!(count > 100 && hidden > 10, "{count} {hidden}");
        assert_eq!(wrong, 0, "of {count} places");
    }
}

#[test]
fn turning_bodies_and_view_together_changes_nothing() {
    let bodies = assembly();
    let way = View::isometric();
    let turned: Vec<QuickBody> = bodies.iter().map(moved).collect();
    let place = way.place;
    let axis = |v: Vec3| carried(v) - carried(Vec3::ZERO);
    let other =
        View::onto(Frame { origin: carried(place.origin), x: axis(place.x), y: axis(place.y), z: axis(place.z) });
    let (a, b) = (view(&bodies, &way), view(&turned, &other));
    for kind in [Kind::Sharp, Kind::Smooth, Kind::Outline] {
        for visible in [true, false] {
            near(total(&b, kind, visible), total(&a, kind, visible), 1e-6, "turned");
        }
    }
}

#[test]
fn any_triangles_with_an_angle() {
    // A square pyramid on a base of 10 with a height of 5
    let points = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(10.0, 0.0, 0.0),
        Vec3::new(10.0, 10.0, 0.0),
        Vec3::new(0.0, 10.0, 0.0),
        Vec3::new(5.0, 5.0, 5.0),
    ];
    let triangles = [[0, 2, 1], [0, 3, 2], [0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]];
    let body = QuickBody::from_triangles(&points, &triangles, 0.2).expect("a pyramid");
    // The diagonal of the base is flat and no edge
    assert_eq!(body.edges.len(), 8);
    check(&view(std::slice::from_ref(&body), &View::top()), Kind::Sharp, 40.0 + 4.0 * 50f64.sqrt(), 0.0, 1e-9);
    // The normals of two sides are 60 degrees apart, of a side and the base 135: above 70 only the base stays
    let body = QuickBody::from_triangles(&points, &triangles, 70f64.to_radians()).expect("a pyramid");
    assert_eq!(body.edges.len(), 4);
    // The same from single triangles, as an STL file has them
    let soup: Vec<Vec3> = triangles.iter().flatten().map(|&i: &u32| points[i as usize]).collect();
    let numbers: Vec<[u32; 3]> = (0..6).map(|t| [3 * t, 3 * t + 1, 3 * t + 2]).collect();
    let again = QuickBody::from_triangles(&soup, &numbers, 0.2).expect("a pyramid");
    assert_eq!((again.points.len(), again.edges.len()), (5, 8));
    // Without its base it is open: the four sides of the base are borders, and sharp
    let open = QuickBody::from_triangles(&points, &triangles[2..], 1.2).expect("open");
    assert_eq!(open.edges.len(), 4);
    check(&view(&[open], &View::top()), Kind::Sharp, 40.0, 0.0, 1e-9);
}

#[test]
fn wrong_input_and_the_limits() {
    let points = [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::X * 2.0];
    let made = |points: &[Vec3], triangles: &[[u32; 3]], angle| QuickBody::from_triangles(points, triangles, angle);
    for wrong in [
        made(&points, &[[0, 1, 9]], 0.1),
        made(&points, &[[0, 1, 3]], 0.1),
        made(&points, &[[0, 1, 2]], -1.0),
        made(&points, &[[0, 1, 2]], f64::NAN),
        made(&[Vec3::new(f64::NAN, 0.0, 0.0)], &[], 0.1),
    ] {
        assert_eq!(wrong.unwrap_err().fault, Fault::Argument);
    }
    // A triangle that names a place twice is nothing
    assert!(made(&points, &[[0, 1, 1]], 0.1).expect("empty").triangles.is_empty());
    let none = QuickBody::default();
    assert!(view(&[], &View::front()).is_empty());
    assert!(view(&[none], &View::front()).is_empty());
    let shapes = Shapes::default();
    let empty = Body { mesh: Default::default(), solid: true };
    assert!(quick(&shapes, &empty, Some(&COARSE)).points.is_empty());
    let bad = QuickBody { points: vec![Vec3::ZERO], triangles: vec![[0, 0, 1]], edges: Vec::new() };
    assert_eq!(quick_lines(&[bad], &View::front(), QUICK_TOLERANCE).unwrap_err().fault, Fault::Argument);
    for tolerance in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(quick_lines(&[], &View::front(), tolerance).unwrap_err().fault, Fault::Argument);
    }
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
    let coarse = Coarse { distance: -1.0, ..COARSE };
    assert_eq!(QuickBody::from_body(&shapes, &body, Some(&coarse)).unwrap_err().fault, Fault::Argument);
}

#[test]
fn touching_tiny_on_huge_and_far_away() {
    let mut shapes = Shapes::default();
    // Two boxes that share a face: from the front the common side is drawn once visible and twice behind
    let a = block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0));
    let b = block(&mut shapes, Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, 10.0, 10.0));
    let pair = [quick(&shapes, &a, None), quick(&shapes, &b, None)];
    check(&view(&pair, &View::front()), Kind::Sharp, 80.0, 80.0, 1e-9);
    // A pin of 0.01 mm on a plate of 10 m, both seen from above: the edges of the pin are seen
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(10_000.0, 10_000.0, 10.0));
    let pin = block(&mut shapes, Vec3::new(5000.0, 5000.0, 10.0), Vec3::new(0.01, 0.01, 0.01));
    let pair = [quick(&shapes, &plate, None), quick(&shapes, &pin, None)];
    let lines = view(&pair, &View::top());
    let pin_seen: f64 = lines.iter().filter(|l| l.body == 1 && l.visible).map(length).sum();
    near(pin_seen, 0.04, 1e-7, "the pin");
    // Far from the origin the same numbers
    let far = Vec3::new(1e6, -2e6, 3e6);
    let body = block(&mut shapes, far, Vec3::new(30.0, 20.0, 10.0));
    let lines = view(&[quick(&shapes, &body, None)], &View::isometric().at(far));
    let share = (2.0f64 / 3.0).sqrt();
    check(&lines, Kind::Sharp, 180.0 * share, 60.0 * share, 1e-6);
}

#[test]
fn ink_has_the_pens() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
    let lines = view(&[quick(&shapes, &body, None)], &View::isometric());
    let both = quick_ink(&lines, Shown { hidden: true, smooth: true });
    let seen = quick_ink(&lines, Shown { hidden: false, smooth: false });
    assert_eq!((both.strokes.len(), seen.strokes.len()), (12, 9));
    let dashed = both.strokes.iter().filter(|s| s.pen == drawing::Pen::Hidden).count();
    assert_eq!(dashed, 3);
}

/// The time for 100,000 triangles and the lines of a view of them. Run it with `--release`.
#[test]
#[ignore = "measures the time"]
fn speed() {
    let mut shapes = Shapes::default();
    let coarse = Coarse { distance: 0.01, angle: 0.15, normals: 0.15 };
    let clock = std::time::Instant::now();
    let mut bodies = Vec::new();
    let mut fine = 0;
    let axis = |x: f64, y: f64| Axis { origin: Vec3::new(x, y, 0.0), direction: Vec3::new(0.2, 0.3, 1.0) };
    for i in 0..5 {
        for j in 0..5 {
            let (x, y) = (f64::from(i) * 18.0, f64::from(j) * 18.0);
            let ring = torus(&mut shapes, &axis(x, y), 10.0, 2.0).expect("a ring");
            fine += ring.mesh.triangles.len();
            bodies.push(quick(&shapes, &ring, Some(&coarse)));
        }
    }
    let triangles: usize = bodies.iter().map(|b| b.triangles.len()).sum();
    println!("{triangles} triangles made of {fine} in {:?}", clock.elapsed());
    let clock = std::time::Instant::now();
    let lines = view(&bodies, &View::isometric());
    println!("{triangles} triangles, {} lines, view in {:?}", lines.len(), clock.elapsed());
}
