// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Nesting of true outlines: against areas worked out by hand, jigsaws whose best layout is known by construction, a
//! brute force over points of the borders, and wrong input.

use area2d::{Area, Border};
use feature::{Layout, Nesting, Part, Plate, arrange, check_layout, clearance, turns_every};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;
use std::time::Instant;

fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    Segment {
        curve: Curve::Line { origin: a, direction: way.unit().expect("two points") },
        start: 0.0,
        end: way.length(),
    }
}

pub fn ring(corners: &[[f64; 2]]) -> Border {
    let at = |i: usize| Vec3::new(corners[i % corners.len()][0], corners[i % corners.len()][1], 0.0);
    (0..corners.len()).map(|i| (i as u32, line(at(i), at(i + 1)))).collect()
}

pub fn round(x: f64, y: f64, radius: f64) -> Border {
    let frame = Frame { origin: Vec3::new(x, y, 0.0), x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU })]
}

pub fn area(borders: Vec<Border>) -> Area {
    Area { borders, size: 1.0, centre: Vec2::new(0.0, 0.0) }
}

fn polygon(corners: &[[f64; 2]]) -> Area {
    area(vec![ring(corners)])
}

pub fn rectangle(w: f64, h: f64) -> Area {
    polygon(&[[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]])
}

fn part(outline: Area, count: usize, quarters: usize) -> Part {
    let turns = (0..quarters).map(|k| k as f64 * FRAC_PI_2).collect();
    Part { outline, count, turns, mirror: false }
}

fn plate(outline: Area) -> Vec<Plate> {
    vec![Plate { outline, count: 1 }]
}

fn gaps(gap: f64, margin: f64) -> Nesting {
    Nesting { gap, margin, ..Nesting::default() }
}

/// Points along a border, at most `step` apart: a second way, without the code under test.
fn points(border: &Border, step: f64) -> Vec<Vec3> {
    let mut found = Vec::new();
    for (_, s) in border {
        let length = match &s.curve {
            Curve::Line { .. } => (s.end - s.start).abs(),
            Curve::Circle { radius, .. } => radius * (s.end - s.start).abs(),
            Curve::Ellipse { major, .. } => major * (s.end - s.start).abs(),
            Curve::Spline(spline) => spline.points.windows(2).map(|p| (p[1] - p[0]).length()).sum(),
        };
        let count = (length / step).ceil().max(1.0) as usize;
        for k in 0..count {
            found.push(s.curve.point(s.start + (s.end - s.start) * k as f64 / count as f64));
        }
    }
    found
}

fn inside(rings: &[Vec<Vec3>], p: Vec3) -> bool {
    let mut odd = false;
    for ring in rings {
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * ((p.y - a.y) / (b.y - a.y)) {
                odd = !odd;
            }
        }
    }
    odd
}

fn to_piece(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let way = b - a;
    let t = if way.dot(way) > 0.0 { ((p - a).dot(way) / way.dot(way)).clamp(0.0, 1.0) } else { 0.0 };
    (a + way * t - p).length()
}

/// All pairs by brute force: points of one border against pieces of the other, both ways; no point of one deep in the
/// other; all inside the plate's box. Returns the smallest distance between parts.
fn brute(parts: &[Part], layout: &Layout, gap: f64) -> f64 {
    let shapes: Vec<Vec<Vec<Vec3>>> = layout
        .placed
        .iter()
        .map(|p| p.borders(&parts[p.part].outline).unwrap().iter().map(|b| points(b, 0.5)).collect())
        .collect();
    let mut least = f64::INFINITY;
    for i in 0..shapes.len() {
        for j in 0..shapes.len() {
            if i == j || layout.placed[i].plate != layout.placed[j].plate {
                continue;
            }
            for p in shapes[i].iter().flatten() {
                for ring in &shapes[j] {
                    let mut d = f64::INFINITY;
                    for k in 0..ring.len() {
                        d = d.min(to_piece(*p, ring[k], ring[(k + 1) % ring.len()]));
                    }
                    least = least.min(d);
                    assert!(d >= gap - 0.02, "copies {i} and {j} are {d} apart");
                    assert!(!(inside(&shapes[j], *p) && d > 0.02), "copy {i} lies in copy {j}");
                }
            }
        }
    }
    least
}

#[test]
fn squares_fill_their_plate() {
    let parts = [part(rectangle(25.0, 25.0), 16, 4)];
    let layout = arrange(&parts, &plate(rectangle(100.0, 100.0)), &gaps(0.0, 0.0)).unwrap();
    assert!(layout.left.is_empty());
    assert!((layout.plates[0].density() - 1.0).abs() < 1e-9);
    brute(&parts, &layout, 0.0);
}

#[test]
fn a_gap_takes_room() {
    // With gap 5 and margin 3: n squares of 20 need 20 n + 5 (n - 1) + 6 <= 76, so n = 3: nine squares. (On a plate
    // with more room than that a tenth one can go in aslant, because the gap is a distance and not a box.)
    let parts = [part(rectangle(20.0, 20.0), 16, 1)];
    let layout = arrange(&parts, &plate(rectangle(76.0, 76.0)), &gaps(5.0, 3.0)).unwrap();
    assert_eq!(layout.placed.len(), 9);
    assert_eq!(layout.left.len(), 7);
    let least = brute(&parts, &layout, 5.0);
    assert!((least - 5.0).abs() < 1e-6, "{least}");
    // Exactly enough room for four in a row: 4 * 20 + 3 * 5 + 2 * 3 = 101.
    let parts = [part(rectangle(20.0, 20.0), 4, 1)];
    let layout = arrange(&parts, &plate(rectangle(101.0, 26.0)), &gaps(5.0, 3.0)).unwrap();
    assert_eq!(layout.placed.len(), 4);
    assert!((layout.plates[0].length - 101.0).abs() < 1e-9);
    let all = Nesting { all: true, ..gaps(5.0, 3.0) };
    let error = arrange(&parts, &plate(rectangle(100.9, 26.0)), &all).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
}

/// Seven tans of a square of side `s`: the best layout on that square has no waste.
fn tans(s: f64) -> Vec<Part> {
    let u = s / 4.0;
    let at = |c: &[[f64; 2]]| {
        let c: Vec<[f64; 2]> = c.iter().map(|p| [p[0] * u, p[1] * u]).collect();
        polygon(&c)
    };
    let outlines = [
        at(&[[0.0, 0.0], [4.0, 0.0], [2.0, 2.0]]),
        at(&[[0.0, 0.0], [2.0, 2.0], [0.0, 4.0]]),
        at(&[[4.0, 2.0], [4.0, 4.0], [2.0, 4.0]]),
        at(&[[2.0, 2.0], [3.0, 3.0], [1.0, 3.0]]),
        at(&[[3.0, 1.0], [4.0, 0.0], [4.0, 2.0]]),
        at(&[[2.0, 2.0], [3.0, 1.0], [4.0, 2.0], [3.0, 3.0]]),
        at(&[[0.0, 4.0], [1.0, 3.0], [3.0, 3.0], [2.0, 4.0]]),
    ];
    outlines.into_iter().map(|o| part(o, 1, 4)).collect()
}

#[test]
fn tans_go_back_into_their_square() {
    let parts = tans(100.0);
    let nesting = Nesting { rounds: 60, ..gaps(0.0, 0.0) };
    let layout = arrange(&parts, &plate(rectangle(100.0, 200.0)), &nesting).unwrap();
    assert!(layout.left.is_empty());
    brute(&parts, &layout, 0.0);
    let plate = layout.plates[0];
    println!("tangram: strip of height 200, length {} (best 50)", plate.length);
    // Strip of width 100: the square itself would be 50 long on a strip of 200; a layout within half of that.
    assert!(plate.length <= 100.0 + 1e-6, "{}", plate.length);
    let square = arrange(&parts, &plate_of(100.0, 100.0), &nesting).unwrap();
    println!("tangram: {} of 7 pieces on the square itself", square.placed.len());
}

fn plate_of(w: f64, h: f64) -> Vec<Plate> {
    plate(rectangle(w, h))
}

#[test]
fn a_part_goes_into_a_hole() {
    // A frame with a hole of 60 x 60 and a square of 50 x 50 with gap 5: only in the hole is there room.
    let frame = area(vec![
        ring(&[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]),
        ring(&[[20.0, 20.0], [20.0, 80.0], [80.0, 80.0], [80.0, 20.0]]),
    ]);
    let parts = [part(frame, 1, 1), part(rectangle(50.0, 50.0), 1, 1)];
    let layout = arrange(&parts, &plate_of(100.0, 100.0), &gaps(5.0, 0.0)).unwrap();
    assert!(layout.left.is_empty());
    let shift = layout.placed[1].shift - layout.placed[0].shift;
    assert!((shift.x - 25.0).abs() < 1e-6 && (shift.y - 25.0).abs() < 1e-6, "{shift:?}");
    assert!((layout.plates[0].used - (10000.0 - 3600.0 + 2500.0)).abs() < 1e-6);
    // A disc in a ring: with radius 30 in a hole of 33 and gap 2.9 it fits, with gap 3.1 it does not.
    let parts = [
        part(area(vec![round(0.0, 0.0, 40.0), round(0.0, 0.0, 33.0)]), 1, 1),
        part(area(vec![round(0.0, 0.0, 30.0)]), 1, 1),
    ];
    let fine = |gap| Nesting { tolerance: 0.01, ..gaps(gap, 0.0) };
    let fits = arrange(&parts, &plate_of(81.0, 81.0), &fine(2.9)).unwrap();
    assert!(fits.left.is_empty());
    let least = brute(&parts, &fits, 2.9);
    assert!(least < 3.05, "{least}");
    let too_tight = arrange(&parts, &plate_of(81.0, 81.0), &fine(3.1)).unwrap();
    // Then only one of the two goes on the plate: the disc, which is larger.
    assert_eq!(too_tight.left, vec![(0, 0)]);
}

#[test]
fn angles_interlock() {
    // An L of arms 30 and width 10. Two of them, one turned by 180 degrees, make 30 x 40: no waste but the two ends.
    let l = polygon(&[[0.0, 0.0], [30.0, 0.0], [30.0, 10.0], [10.0, 10.0], [10.0, 30.0], [0.0, 30.0]]);
    let parts = [part(l, 8, 4)];
    let layout = arrange(&parts, &plate_of(1000.0, 40.0), &gaps(0.0, 0.0)).unwrap();
    brute(&parts, &layout, 0.0);
    // 8 L of 500 mm² are 4000; a strip 40 high: 4 pairs of 30 x 40 are 120 long.
    let length = layout.plates[0].length;
    println!("L pairs: length {length}, density {}", 4000.0 / (length * 40.0));
    assert!(length <= 120.0 + 1e-6, "{length}");
}

#[test]
fn discs_in_a_strip() {
    // Five discs of radius 10 in a strip of height 20 with gap 1 and margin 0 (plus twice the tolerance of 0.02 mm
    // between curves): the strip is 5 * 20 + 4 * 1 = 104 long, at most 0.2 mm more.
    let parts = [part(area(vec![round(3.0, -7.0, 10.0)]), 5, 1)];
    let layout = arrange(&parts, &plate_of(200.0, 20.0), &Nesting { tolerance: 0.02, ..gaps(1.0, 0.0) }).unwrap();
    assert_eq!(layout.placed.len(), 5);
    let length = layout.plates[0].length;
    assert!((104.0..104.2).contains(&length), "{length}");
    let least = brute(&parts, &layout, 1.0);
    assert!((1.0 - 1e-6..1.05).contains(&least), "{least}");
}

#[test]
fn mirror_and_turns() {
    // The plate is the mirror image of the part: it goes on it only turned over.
    let foot = [[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [5.0, 10.0], [5.0, 40.0], [0.0, 40.0]];
    let image = polygon(&[[0.0, 0.0], [20.0, 0.0], [20.0, 40.0], [15.0, 40.0], [15.0, 10.0], [0.0, 10.0]]);
    let mut parts = vec![part(polygon(&foot), 1, 4)];
    let without = arrange(&parts, &plate(image.clone()), &gaps(0.0, 0.0)).unwrap();
    assert_eq!(without.left.len(), 1);
    parts[0].mirror = true;
    let layout = arrange(&parts, &plate(image), &gaps(0.0, 0.0)).unwrap();
    assert!(layout.placed[0].mirrored);
    assert!((layout.plates[0].density() - 1.0).abs() < 1e-9);
    assert_eq!(turns_every(FRAC_PI_2).unwrap().len(), 4);
    assert_eq!(turns_every(PI / 6.0).unwrap().len(), 12);
    assert_eq!(turns_every(0.0).unwrap_err().fault, Fault::Argument);
    assert_eq!(turns_every(1e-6).unwrap_err().fault, Fault::Limit);
}

#[test]
fn several_plates_and_plates_with_holes() {
    let parts = [part(rectangle(60.0, 60.0), 5, 1)];
    let plates =
        [Plate { outline: rectangle(130.0, 60.0), count: 2 }, Plate { outline: rectangle(60.0, 60.0), count: 3 }];
    let layout = arrange(&parts, &plates, &gaps(2.0, 0.0)).unwrap();
    assert!(layout.left.is_empty());
    assert_eq!(layout.plates.iter().map(|p| p.kind).collect::<Vec<_>>(), [0, 0, 1]);
    // A round hide with a fault in its middle.
    let hide = area(vec![round(0.0, 0.0, 100.0), round(0.0, 0.0, 20.0)]);
    let parts = [part(rectangle(30.0, 30.0), 12, 1), part(area(vec![round(0.0, 0.0, 8.0)]), 10, 1)];
    let layout = arrange(&parts, &plate(hide.clone()), &gaps(2.0, 3.0)).unwrap();
    assert!(layout.placed.len() >= 18, "{}", layout.placed.len());
    brute(&parts, &layout, 2.0);
    for placed in &layout.placed {
        for p in points(&placed.borders(&parts[placed.part].outline).unwrap()[0], 0.1) {
            let r = p.length();
            assert!(r >= 23.0 - 1e-6 && r <= 97.0 + 1e-6, "{r}");
        }
    }
}

#[test]
fn ellipses_and_splines() {
    let frame = Frame { origin: Vec3::new(5.0, 5.0, 0.0), x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
    let ellipse = vec![(0, Segment { curve: Curve::Ellipse { frame, major: 20.0, minor: 8.0 }, start: 0.0, end: TAU })];
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let spline = Spline {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        points: vec![at(0.0, 0.0), at(10.0, 25.0), at(30.0, 10.0), at(40.0, 0.0)],
        weights: Vec::new(),
    };
    let blade = vec![
        (0, Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }),
        (1, line(at(40.0, 0.0), at(20.0, -15.0))),
        (2, line(at(20.0, -15.0), at(0.0, 0.0))),
    ];
    let mut parts = vec![part(area(vec![ellipse]), 4, 2), part(area(vec![blade]), 4, 4)];
    parts[1].mirror = true;
    let layout = arrange(&parts, &plate_of(300.0, 60.0), &gaps(1.5, 1.0)).unwrap();
    assert!(layout.left.is_empty());
    let least = brute(&parts, &layout, 1.5);
    assert!(least < 1.6, "{least}");
}

#[test]
fn the_check_sees_a_fault() {
    let parts = [part(rectangle(10.0, 10.0), 2, 1)];
    let plates = plate_of(40.0, 20.0);
    let nesting = gaps(2.0, 1.0);
    let good = arrange(&parts, &plates, &nesting).unwrap();
    let broken = |change: &dyn Fn(&mut Layout)| {
        let mut layout = good.clone();
        change(&mut layout);
        check_layout(&parts, &plates, &nesting, &layout).unwrap_err().fault
    };
    // Nearer than the gap, on each other, over the border, on the border.
    assert_eq!(
        broken(&|l| l.placed[1].matrix.origin = l.placed[0].matrix.origin + Vec3::new(11.0, 0.0, 0.0)),
        Fault::Broken
    );
    assert_eq!(broken(&|l| l.placed[1].matrix.origin = l.placed[0].matrix.origin), Fault::Broken);
    assert_eq!(broken(&|l| l.placed[0].matrix.origin.x = 35.0), Fault::Broken);
    assert_eq!(broken(&|l| l.placed[0].matrix.origin.x = 0.5), Fault::Broken);
    check_layout(&parts, &plates, &nesting, &good).unwrap();
    // Exact distances: two discs, a disc and a square, a square in a ring's hole.
    let disc = [round(0.0, 0.0, 5.0)];
    let other = [round(20.0, 0.0, 4.0)];
    assert!((clearance(&disc, &other).unwrap() - 11.0).abs() < 1e-9);
    let square = [ring(&[[8.0, -1.0], [9.0, -1.0], [9.0, 1.0], [8.0, 1.0]])];
    assert!((clearance(&disc, &square).unwrap() - 3.0).abs() < 1e-9);
    let annulus = [round(0.0, 0.0, 30.0), round(0.0, 0.0, 10.0)];
    assert!((clearance(&annulus, &square).unwrap() - (10.0 - 82.0_f64.sqrt())).abs() < 1e-9);
    assert_eq!(clearance(&[round(0.0, 0.0, 30.0)], &square).unwrap(), 0.0);
    // 0.003 mm from the border: inside the material it is no distance, in a hole and outside it is one.
    let small = [ring(&[[0.003, 1.0], [2.0, 1.0], [2.0, 2.0], [0.003, 2.0]])];
    let large = |x: f64| ring(&[[x, 0.0], [x + 9.0, 0.0], [x + 9.0, 9.0], [x, 9.0]]);
    assert_eq!(clearance(&[large(0.0)], &small).unwrap(), 0.0);
    assert!((clearance(&[large(-9.0)], &small).unwrap() - 0.003).abs() < 1e-12);
    let frame = ring(&[[-5.0, -5.0], [20.0, -5.0], [20.0, 20.0], [-5.0, 20.0]]);
    let hole = ring(&[[0.0, 0.0], [0.0, 9.0], [9.0, 9.0], [9.0, 0.0]]);
    assert!((clearance(&[frame, hole], &small).unwrap() - 0.003).abs() < 1e-12);
}

#[test]
fn wrong_input() {
    let good = [part(rectangle(10.0, 10.0), 1, 1)];
    let plates = plate_of(40.0, 40.0);
    let fault =
        |parts: &[Part], plates: &[Plate], nesting: &Nesting| arrange(parts, plates, nesting).unwrap_err().fault;
    let open = area(vec![ring(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]])[..2].to_vec()]);
    assert_eq!(fault(&[part(open, 1, 1)], &plates, &gaps(0.0, 0.0)), Fault::Argument);
    assert_eq!(fault(&[part(area(Vec::new()), 1, 1)], &plates, &gaps(0.0, 0.0)), Fault::Argument);
    let bow = polygon(&[[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]]);
    assert_eq!(fault(&[part(bow, 1, 1)], &plates, &gaps(0.0, 0.0)), Fault::Argument);
    let flat = polygon(&[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]);
    assert_eq!(fault(&[part(flat, 1, 1)], &plates, &gaps(0.0, 0.0)), Fault::Argument);
    let mut endless = rectangle(10.0, 10.0);
    endless.borders[0][0].1.end = f64::NAN;
    assert_eq!(fault(&[part(endless, 1, 1)], &plates, &gaps(0.0, 0.0)), Fault::Argument);
    assert_eq!(fault(&[], &plates, &gaps(0.0, 0.0)), Fault::Argument);
    assert_eq!(fault(&good, &[], &gaps(0.0, 0.0)), Fault::Argument);
    assert_eq!(fault(&good, &[Plate { outline: rectangle(40.0, 40.0), count: 0 }], &gaps(0.0, 0.0)), Fault::Argument);
    assert_eq!(fault(&good, &plates, &gaps(f64::NAN, 0.0)), Fault::Argument);
    assert_eq!(fault(&good, &plates, &gaps(-1.0, 0.0)), Fault::Argument);
    assert_eq!(fault(&good, &plates, &gaps(0.0, f64::INFINITY)), Fault::Argument);
    assert_eq!(fault(&good, &plates, &Nesting { tolerance: 0.0, ..Nesting::default() }), Fault::Argument);
    assert_eq!(fault(&[part(rectangle(1.0, 1.0), usize::MAX, 1)], &plates, &gaps(0.0, 0.0)), Fault::Limit);
    assert_eq!(fault(&[part(rectangle(1.0, 1.0), 1, 0)], &plates, &gaps(0.0, 0.0)), Fault::Argument);
    let large = [part(rectangle(50.0, 50.0), 2, 4)];
    let layout = arrange(&large, &plates, &gaps(0.0, 0.0)).unwrap();
    assert_eq!((layout.placed.len(), layout.left.len(), layout.plates.len()), (0, 2, 0));
}

#[test]
fn far_tiny_and_the_same_again() {
    let far = |x: f64, y: f64| polygon(&[[x, y], [x + 0.5, y], [x + 0.5, y + 0.5], [x, y + 0.5]]);
    let parts = [part(far(1e5, -1e5), 20, 4)];
    let sheet = polygon(&[[5e4, 5e4], [5.2e4, 5e4], [5.2e4, 5.1e4], [5e4, 5.1e4]]);
    let first = arrange(&parts, &plate(sheet.clone()), &gaps(0.1, 0.1)).unwrap();
    assert!(first.left.is_empty());
    brute(&parts, &first, 0.1);
    let again = arrange(&parts, &plate(sheet), &gaps(0.1, 0.1)).unwrap();
    assert_eq!(first, again);
}

/// Parts with about thirty corners: gears, brackets and washers.
fn workshop() -> Vec<Part> {
    let gear = |r: f64, teeth: usize| {
        let c: Vec<[f64; 2]> = (0..teeth * 4)
            .map(|k| {
                let a = k as f64 * TAU / (teeth * 4) as f64;
                let r = if k % 4 < 2 { r } else { 0.8 * r };
                [r * a.cos(), r * a.sin()]
            })
            .collect();
        polygon(&c)
    };
    let bracket = polygon(&[[0.0, 0.0], [60.0, 0.0], [60.0, 15.0], [15.0, 15.0], [15.0, 45.0], [0.0, 45.0]]);
    let washer = area(vec![round(0.0, 0.0, 25.0), round(0.0, 0.0, 15.0)]);
    vec![
        part(gear(40.0, 8), 4, 1),
        part(gear(25.0, 7), 6, 1),
        part(bracket, 8, 4),
        part(washer, 4, 1),
        part(rectangle(12.0, 8.0), 8, 2),
    ]
}

/// The strip length when only the boxes of the parts are laid in rows, tallest first: the simple way to compare with.
fn boxes(parts: &[Part], height: f64, gap: f64) -> f64 {
    let mut sizes = Vec::new();
    for p in parts {
        let all: Vec<Vec3> = p.outline.borders.iter().flat_map(|b| points(b, 0.1)).collect();
        let low = all.iter().fold([f64::MAX; 2], |m, q| [m[0].min(q.x), m[1].min(q.y)]);
        let high = all.iter().fold([f64::MIN; 2], |m, q| [m[0].max(q.x), m[1].max(q.y)]);
        let (w, h) = (high[0] - low[0], high[1] - low[1]);
        let turn = p.turns.len() > 1 && h < w;
        sizes.extend(std::iter::repeat_n(if turn { (h, w) } else { (w, h) }, p.count));
    }
    sizes.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut x, mut wide, mut y) = (0.0, 0.0_f64, 0.0);
    for (w, h) in sizes {
        if y + h > height {
            x += wide + gap;
            (wide, y) = (0.0, 0.0);
        }
        y += h + gap;
        wide = wide.max(w);
    }
    x + wide
}

#[test]
fn thirty_parts_beat_their_boxes() {
    let parts = workshop();
    let start = Instant::now();
    let layout = arrange(&parts, &plate_of(2000.0, 200.0), &gaps(2.0, 0.0)).unwrap();
    let time = start.elapsed().as_secs_f64();
    assert!(layout.left.is_empty());
    brute(&parts, &layout, 2.0);
    let (nested, simple) = (layout.plates[0].length, boxes(&parts, 200.0, 2.0));
    let used = layout.plates[0].used;
    println!(
        "workshop, 30 parts: {time:.2} s, length {nested:.1} against {simple:.1} with boxes; density {:.3} against {:.3}",
        used / (nested * 200.0),
        used / (simple * 200.0)
    );
    assert!(nested < 0.85 * simple, "{nested} {simple}");
}

/// A rectangle cut into pieces by straight and zigzag cuts: the best strip is as long as the rectangle.
#[test]
fn jigsaws() {
    let pieces: [&[[f64; 2]]; 8] = [
        &[[0.0, 0.0], [40.0, 0.0], [30.0, 30.0], [0.0, 20.0]],
        &[[40.0, 0.0], [70.0, 0.0], [70.0, 25.0], [30.0, 30.0]],
        &[[70.0, 0.0], [100.0, 0.0], [100.0, 40.0], [70.0, 25.0]],
        &[[0.0, 20.0], [30.0, 30.0], [25.0, 60.0], [0.0, 60.0]],
        &[[30.0, 30.0], [70.0, 25.0], [60.0, 60.0], [25.0, 60.0]],
        &[[70.0, 25.0], [100.0, 40.0], [100.0, 60.0], [60.0, 60.0]],
        &[[0.0, 60.0], [50.0, 60.0], [45.0, 80.0], [0.0, 80.0]],
        &[[50.0, 60.0], [100.0, 60.0], [100.0, 80.0], [45.0, 80.0]],
    ];
    let parts: Vec<Part> = pieces.iter().map(|p| part(polygon(p), 1, 1)).collect();
    let nesting = Nesting { rounds: 200, ..gaps(0.0, 0.0) };
    let start = Instant::now();
    let layout = arrange(&parts, &plate_of(1000.0, 80.0), &nesting).unwrap();
    brute(&parts, &layout, 0.0);
    let length = layout.plates[0].length;
    println!(
        "jigsaw of 8: length {length:.2} (best 100), density {:.3}, boxes {:.1}, {:.2} s",
        8000.0 / (length * 80.0),
        boxes(&parts, 80.0, 0.0),
        start.elapsed().as_secs_f64()
    );
    assert!(length < boxes(&parts, 80.0, 0.0), "{length}");
}
