// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Offsets of random outlines with short sides, beside the answers of OpenSCAD, whose `offset(delta)` keeps corners sharp
//! too. `offset_table.py` writes the table.

use num::Vec3;
use sketch::{Corners, Curve, CurveKind, Drawing, areas, offset, offset_areas};

/// How far the answers may lie beside ours, for each millimetre of the outline's reach. OpenSCAD wrote them with 24 bits.
const NEAR: f64 = 1e-6;

/// A point outside of every outline, in millimetres.
const OUTSIDE: Vec3 = Vec3::new(1e5, 1e5, 0.0);

struct Case {
    /// Positive to the outside.
    distance: f64,
    outline: Vec<Vec3>,
    /// The outlines that OpenSCAD made: one, or none where nothing is left, or several. Those of holes go clockwise.
    answer: Vec<Vec<Vec3>>,
}

fn table() -> Vec<Case> {
    let corners = |text: &str| -> Vec<Vec3> {
        let numbers: Vec<f64> = text.split_whitespace().map(|word| word.parse().expect("a number")).collect();
        numbers.chunks(2).map(|pair| Vec3::new(pair[0], pair[1], 0.0)).collect()
    };
    let read = |line: &str| {
        let parts: Vec<&str> = line.split(';').collect();
        let answer = parts[2].split('|').map(corners).filter(|outline| !outline.is_empty()).collect();
        Case { distance: parts[0].parse().expect("a distance"), outline: corners(parts[1]), answer }
    };
    include_str!("data/offsets.txt").lines().filter(|line| !line.starts_with('#')).map(read).collect()
}

fn size(corners: &[Vec3]) -> f64 {
    (0..corners.len()).map(|i| corners[i].cross(corners[(i + 1) % corners.len()]).z).sum::<f64>() / 2.0
}

/// How far the corners of some outlines lie beside the lines of others, at most.
fn far(corners: &[Vec<Vec3>], outlines: &[Vec<Vec3>]) -> f64 {
    let beside = |p: Vec3, a: Vec3, b: Vec3| {
        let t = ((p - a).dot(b - a) / (b - a).dot(b - a)).clamp(0.0, 1.0);
        (a + (b - a) * t - p).length()
    };
    let least = |p: &Vec3| {
        let lines =
            outlines.iter().flat_map(|one| (0..one.len()).map(|i| beside(*p, one[i], one[(i + 1) % one.len()])));
        lines.fold(f64::INFINITY, f64::min)
    };
    corners.iter().flatten().map(least).fold(0.0, f64::max)
}

#[test]
fn offsets_agree_with_openscad() {
    let (mut fewer, mut empty, mut several, mut worst) = (0, 0, 0, 0f64);
    let cases = table();
    for (number, Case { distance, outline, answer }) in cases.iter().enumerate() {
        let count = outline.len() as u32;
        let line = |i: u32| CurveKind::Line { start: i, end: (i + 1) % count };
        let curves = (0..count).map(|i| Curve { kind: line(i), construction: false, reference: false });
        let mut drawing = Drawing { points: outline.clone(), curves: curves.collect(), ..Drawing::default() };
        let old: Vec<u32> = (0..count).collect();
        let whole = areas(&drawing).unwrap();
        let grown =
            offset_areas(&whole, *distance, Corners::Sharp).unwrap_or_else(|e| panic!("case {number}: {}", e.text));
        let new =
            offset(&mut drawing, &old, OUTSIDE, *distance).unwrap_or_else(|e| panic!("case {number}: {}", e.text));
        drawing.curves.drain(..count as usize);
        assert_eq!(new.len(), drawing.curves.len());
        let reach = outline.iter().map(|corner| corner.length()).fold(0.0, f64::max);
        // OpenSCAD leaves out nothing, we what is thinner than 0.00001 mm.
        let expected: f64 = answer.iter().map(|corners| size(corners)).sum();
        // The areas grown by themselves, and those that the new curves make in a drawing. There a hole is one more area.
        let drawn = areas(&drawing).unwrap();
        let drawn: Vec<_> = if grown.iter().all(|area| area.borders.len() == 1) { drawn } else { grown.clone() };
        for areas in [grown, drawn] {
            let borders = areas.iter().flat_map(|area| &area.borders);
            let corners: Vec<Vec<Vec3>> =
                borders.map(|border| border.iter().map(|(_, side)| side.start_point()).collect()).collect();
            let around: f64 =
                corners.iter().flat_map(|c| (0..c.len()).map(|i| (c[i] - c[(i + 1) % c.len()]).length())).sum();
            let off = far(answer, &corners).max(far(&corners, answer));
            let total: f64 = areas.iter().map(|area| area.size).sum();
            assert!(
                off < NEAR * reach && (total - expected).abs() < NEAR * reach * around.max(reach),
                "case {number}: {distance} mm, {off} mm off, {total} mm² instead of {expected}, {} outlines instead of {}",
                corners.len(),
                answer.len()
            );
            worst = worst.max(off / reach);
        }
        fewer += usize::from(new.len() < outline.len());
        empty += usize::from(answer.is_empty());
        several += usize::from(answer.len() > 1);
    }
    println!(
        "{} outlines, {fewer} lose sides, {several} fall apart, of {empty} nothing is left, at most {worst:e} of the \
         reach off",
        cases.len()
    );
}
