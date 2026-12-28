// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a loft cannot do is said, not guessed.

use crate::shapes::*;
use body::Shapes;
use feature::{Loft, LoftEnd, LoftWays, Section, loft, loft_with};
use geom::{Frame, Segment};
use num::{Fault, Vec3};

#[test]
fn wrong_sections_are_refused() {
    let round = || vec![circle(Vec3::ZERO, 3.0)];
    let ring = || vec![circle(Vec3::ZERO, 3.0), reversed(&circle(Vec3::ZERO, 1.0))];
    let open = || vec![border(vec![line(v(0.0, 0.0), v(3.0, 0.0))])];
    let gap = || vec![border(vec![line(v(0.0, 0.0), v(3.0, 0.0)), line(v(3.1, 0.0), v(3.0, 3.0))])];
    for (sections, solid, words) in [
        (vec![(at(0.0), round())], true, "needs 2 sections"),
        (vec![(at(0.0), round()), (at(0.0), round())], true, "are the same"),
        (vec![(at(0.0), round()), (at(4.0), ring())], true, "1 borders and another one 2"),
        (vec![(at(0.0), ring()), (at(4.0), vec![])], true, "holes cannot shrink"),
        (vec![(at(0.0), round()), (at(2.0), vec![]), (at(4.0), round())], true, "only at its ends"),
        (vec![(at(0.0), vec![]), (at(2.0), vec![])], true, "needs an outline"),
        (vec![(at(0.0), open()), (at(2.0), open())], true, "needs closed outlines"),
        (vec![(at(0.0), round()), (at(2.0), open()), (at(4.0), round())], false, "another one is open"),
        (vec![(at(0.0), gap()), (at(2.0), gap())], false, "outline is open"),
    ] {
        let mut shapes = Shapes::default();
        let error = through(&mut shapes, &sections, false, solid).unwrap_err();
        assert!(error.to_string().contains(words), "{error}");
    }
}

#[test]
fn what_is_not_there_yet_is_missing_and_not_refused() {
    let borders = [vec![square(3.0)], vec![circle(Vec3::ZERO, 3.0)]];
    let place = |angle: f64| {
        let way = Vec3::new(angle.cos(), angle.sin(), 0.0);
        Frame::new(way * 10.0, Vec3::new(-angle.sin(), angle.cos(), 0.0), way).expect("a frame")
    };
    // Two rails, one with a corner and one with two of them
    let up = |x: f64, ways: &[f64]| -> Vec<Segment> {
        let count = ways.len() as f64 + 1.0;
        let mut points = vec![v(x, 3.0)];
        points.extend(ways.iter().enumerate().map(|(i, off)| Vec3::new(x, 3.0 + off, 8.0 * (i as f64 + 1.0) / count)));
        points.push(Vec3::new(x, 3.0, 8.0));
        points.windows(2).map(|pair| line(pair[0], pair[1])).collect()
    };
    let rails = [up(3.0, &[1.0]), up(-3.0, &[1.0, 1.0])];
    // Lines that meet between the ends of a smooth loft
    let three: Vec<Section> = (0..3).map(|i| Section { place: at(4.0 * i as f64), borders: &borders[0] }).collect();
    let corners = [v(3.0, 3.0), v(-3.0, 3.0), v(-3.0, -3.0), v(3.0, -3.0)];
    let meet = |i: usize| -> Vec<Vec3> {
        (0..3).map(|k| corners[if k == 1 && i == 1 { 0 } else { i }] + Vec3::Z * (4.0 * k as f64)).collect()
    };
    let joined: Vec<Vec<Vec3>> = (0..4).map(meet).collect();
    let ends = [three[0].clone(), three[2].clone()];
    let plain = Loft { sections: &three, rails: &[], centre_line: None, closed: false, solid: true };
    for (step, ways, words) in [
        (Loft { sections: &ends, rails: &rails, ..plain.clone() }, LoftWays::default(), "different numbers of corners"),
        (plain.clone(), LoftWays { joined: &joined, ..LoftWays::default() }, "meet between its ends"),
    ] {
        let error = loft_with(&mut Shapes::default(), &step, &ways).unwrap_err();
        assert_eq!(error.fault, Fault::Missing, "{error:?}");
        assert!(error.to_string().contains(words), "{error}");
    }
    assert!(loft(&mut Shapes::default(), &plain).is_ok());
    let open = [Section { place: place(0.0), borders: &borders[0] }, three[1].clone(), three[2].clone()];
    let rail = [vec![line(Vec3::ZERO, Vec3::X)]];
    let error =
        loft(&mut Shapes::default(), &Loft { sections: &open, rails: &rail, closed: true, ..plain }).unwrap_err();
    assert!(error.to_string().contains("rail 1 of a closed loft is open by"), "{error}");
}

#[test]
fn ways_that_make_no_sense_are_refused() {
    let borders = [vec![square(3.0)], vec![circle(Vec3::ZERO, 3.0)], vec![]];
    let section = |i: usize, z: f64| Section { place: at(z), borders: &borders[i] };
    let (two, tip) = ([section(0, 0.0), section(0, 4.0)], [section(1, 0.0), section(2, 4.0)]);
    let along = |weight: f64, direction: Vec3| LoftEnd::Along { direction, weight };
    let ends = |one: LoftEnd<'static>, two: LoftEnd<'static>| LoftWays { ends: [one, two], ..LoftWays::default() };
    let line = [vec![v(3.0, 3.0)]];
    let beside = [vec![v(3.0, 3.0), Vec3::new(4.0, 3.0, 4.0)]];
    let crossed = [
        vec![v(3.0, 3.0), Vec3::new(3.0, 3.0, 4.0)],
        vec![v(-3.0, 3.0), Vec3::new(3.0, -3.0, 4.0)],
        vec![v(-3.0, -3.0), Vec3::new(-3.0, 3.0, 4.0)],
    ];
    let free = LoftEnd::Free;
    for (sections, ways, words) in [
        (&two, ends(along(0.0, Vec3::Z), free.clone()), "has to be above 0"),
        (&two, ends(along(1.0, Vec3::ZERO), free.clone()), "without length"),
        (&two, ends(LoftEnd::Round { weight: 1.0 }, free.clone()), "only a point can become round"),
        (&tip, ends(free.clone(), LoftEnd::Leaning { angle: 0.0, weight: 1.0 }), "has no side"),
        (&two, ends(LoftEnd::Leaning { angle: 1.6, weight: 1.0 }, free.clone()), "leave the plane"),
        (&two, LoftWays { ruled: true, ..ends(along(1.0, Vec3::Z), free) }, "neither guides nor directions"),
        (&two, LoftWays { joined: &line, ..LoftWays::default() }, "has 1 points for 2 sections"),
        (&two, LoftWays { joined: &beside, ..LoftWays::default() }, "joining line 1 misses section 2 by 1.0"),
        (&two, LoftWays { joined: &crossed, ..LoftWays::default() }, "cross each other"),
    ] {
        let step = Loft { sections, rails: &[], centre_line: None, closed: false, solid: true };
        let error = loft_with(&mut Shapes::default(), &step, &ways).unwrap_err();
        assert!(error.fault == Fault::Refused && error.to_string().contains(words), "{error} instead of {words}");
    }
}
