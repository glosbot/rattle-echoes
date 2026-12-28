// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Splines cut into pieces and joined again, against `cases/judged/curves_bezier.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, points, told};
use geom::{Curve, Segment, Spline, SplineSurface};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};
use std::sync::Arc;

fn curve(case: &Case) -> Result<Spline> {
    let spline = Spline {
        degree: case.number("degree") as usize,
        knots: case.list("knots"),
        points: points(case, "points"),
        weights: case.list("weights"),
    };
    spline.check().map_err(Error::refused)?;
    Ok(spline)
}

fn surface(case: &Case) -> Result<SplineSurface> {
    let surface = SplineSurface {
        degree_u: case.number("degree_u") as usize,
        degree_v: case.number("degree_v") as usize,
        knots_u: case.list("knots_u"),
        knots_v: case.list("knots_v"),
        points: points(case, "points"),
        weights: case.list("weights"),
    };
    surface.check().map_err(Error::refused)?;
    Ok(surface)
}

fn flat(points: &[Vec3]) -> Vec<f64> {
    points.iter().flat_map(|&p| list(p)).collect()
}

/// Weights as parts of the first one, which is all that they say.
fn parts(weights: &[f64]) -> Vec<f64> {
    weights.iter().map(|w| w / weights[0]).collect()
}

fn segment(spline: &Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline.clone())), start, end }
}

/// The length and centre of pieces together.
fn together(pieces: &[Spline]) -> Result<Vec<(String, Vec<f64>)>> {
    let (mut length, mut sum) = (0.0, Vec3::ZERO);
    for piece in pieces {
        piece.check().map_err(Error::refused)?;
        let ours = told(&segment(piece), 2)?;
        let [long, middle] = [0, 1].map(|i| &ours.values[i].1);
        length += long[0];
        sum = sum + Vec3::new(middle[0], middle[1], middle[2]) * long[0];
    }
    Ok(vec![("length".into(), vec![length]), ("centre".into(), list(sum / length))])
}

fn cut(case: &Case) -> Result<Ours> {
    let pieces = curve(case)?.beziers()?;
    let mut values = together(&pieces)?;
    let (mut poles, mut weights, mut breaks) = (Vec::new(), Vec::new(), vec![pieces[0].domain().0]);
    for piece in &pieces {
        assert_eq!(piece.points.len(), piece.degree + 1, "{}: a piece is no Bezier piece", case.name);
        poles.extend(flat(&piece.points));
        if !piece.weights.is_empty() {
            weights.extend(parts(&piece.weights));
        }
        breaks.push(piece.domain().1);
    }
    values.push(("count".into(), vec![pieces.len() as f64]));
    values.push(("poles".into(), poles));
    values.push(("breaks".into(), breaks));
    if !weights.is_empty() {
        values.push(("weights".into(), weights));
    }
    Ok(Ours { values, ..Ours::default() })
}

fn round(case: &Case) -> Result<Ours> {
    let back = Spline::from_beziers(&curve(case)?.beziers()?)?;
    let mut values = together(std::slice::from_ref(&back))?;
    values.push(("poles".into(), flat(&back.points)));
    values.push(("knots".into(), back.knots.clone()));
    if !back.weights.is_empty() {
        values.push(("weights".into(), parts(&back.weights)));
    }
    Ok(Ours { values, ..Ours::default() })
}

/// A row of the file: degree, first and last parameter, and x, y, z and the weight of each point.
fn piece(row: &[f64]) -> Result<Spline> {
    let (degree, fours) = (row[0] as usize, &row[3..]);
    let mut knots = vec![row[1]; degree + 1];
    knots.extend(vec![row[2]; degree + 1]);
    let points = fours.chunks(4).map(|c| Vec3::new(c[0], c[1], c[2])).collect();
    let mut weights: Vec<f64> = fours.chunks(4).map(|c| c[3]).collect();
    if weights.iter().all(|w| *w == 1.0) {
        weights.clear();
    }
    let spline = Spline { degree, knots, points, weights };
    spline.check().map_err(Error::refused)?;
    Ok(spline)
}

fn sewn_curve(case: &Case) -> Result<Ours> {
    let rows = case.rows("pieces");
    let pieces = rows.iter().map(|row| piece(row)).collect::<Result<Vec<_>>>()?;
    let spline = Spline::from_beziers(&pieces)?;
    spline.check().map_err(Error::refused)?;
    assert_eq!(spline.domain(), (rows[0][1], rows[rows.len() - 1][2]), "{}: other parameters", case.name);
    told(&segment(&spline), 5)
}

fn smooth(case: &Case) -> Result<Ours> {
    let whole = curve(case)?;
    let pieces = whole.smooth_pieces(case.number("angle"))?;
    let mut values = together(&pieces)?;
    let lengths = pieces.iter().map(|p| together(std::slice::from_ref(p)).map(|v| v[0].1[0]));
    values.push(("lengths".into(), lengths.collect::<Result<Vec<_>>>()?));
    let mut ends: Vec<f64> = pieces.iter().flat_map(|p| list(p.point(p.domain().0))).collect();
    ends.extend(list(whole.point(whole.domain().1)));
    values.push(("ends".into(), ends));
    values.push(("count".into(), vec![pieces.len() as f64]));
    Ok(Ours { values, ..Ours::default() })
}

/// The points at 7 x 7 even parameters, and the length and centre of the line through them in this order.
fn grid(u: (f64, f64), v: (f64, f64), at: impl Fn(f64, f64) -> Vec3) -> Vec<(String, Vec<f64>)> {
    let step = |(a, b): (f64, f64), i: usize| if i == 6 { b } else { a + (b - a) * i as f64 / 6.0 };
    let spots: Vec<Vec3> = (0..49).map(|k| at(step(u, k / 7), step(v, k % 7))).collect();
    let (mut length, mut sum) = (0.0, Vec3::ZERO);
    for pair in spots.windows(2) {
        let long = (pair[1] - pair[0]).length();
        length += long;
        sum = sum + (pair[0] + pair[1]) * (long * 0.5);
    }
    vec![("length".into(), vec![length]), ("centre".into(), list(sum / length)), ("grid".into(), flat(&spots))]
}

fn surface_cut(case: &Case) -> Result<Ours> {
    let whole = surface(case)?;
    let patches = whole.beziers()?;
    let all: Vec<&SplineSurface> = patches.iter().flatten().collect();
    // The points come from the patches, each asked over its own parameters
    let mut values = grid(whole.domain_u(), whole.domain_v(), |u, v| {
        let holds = |p: &&&SplineSurface| {
            let ((a, b), (c, d)) = (p.domain_u(), p.domain_v());
            u >= a && u <= b && v >= c && v <= d
        };
        all.iter().rev().find(holds).expect("no patch holds the parameters").point(u, v)
    });
    let (mut poles, mut weights) = (Vec::new(), Vec::new());
    for patch in &all {
        patch.check().map_err(Error::refused)?;
        assert_eq!(patch.points.len(), (patch.degree_u + 1) * (patch.degree_v + 1), "{}: no patch", case.name);
        poles.extend(flat(&patch.points));
        if !patch.weights.is_empty() {
            weights.extend(parts(&patch.weights));
        }
    }
    values.push(("rows".into(), vec![patches.len() as f64]));
    values.push(("columns".into(), vec![patches[0].len() as f64]));
    values.push(("poles".into(), poles));
    if !weights.is_empty() {
        values.push(("weights".into(), weights));
    }
    Ok(Ours { values, ..Ours::default() })
}

fn surface_told(back: &SplineSurface) -> Result<Ours> {
    back.check().map_err(Error::refused)?;
    let mut values = grid(back.domain_u(), back.domain_v(), |u, v| back.point(u, v));
    values.push(("poles".into(), flat(&back.points)));
    values.push(("knots_u".into(), back.knots_u.clone()));
    values.push(("knots_v".into(), back.knots_v.clone()));
    if !back.weights.is_empty() {
        values.push(("weights".into(), parts(&back.weights)));
    }
    Ok(Ours { values, ..Ours::default() })
}

/// The rows of the file: row and column, degrees, first and last u and v, and x, y, z and the weight of each point.
fn sewn_surface(case: &Case) -> Result<Ours> {
    let mut patches: Vec<Vec<SplineSurface>> = Vec::new();
    for row in case.rows("patches") {
        let (i, p, q) = (row[0] as usize, row[2] as usize, row[3] as usize);
        let knots = |degree: usize, a: f64, b: f64| [vec![a; degree + 1], vec![b; degree + 1]].concat();
        let fours = &row[8..];
        let mut weights: Vec<f64> = fours.chunks(4).map(|c| c[3]).collect();
        if weights.iter().all(|w| *w == 1.0) {
            weights.clear();
        }
        let patch = SplineSurface {
            degree_u: p,
            degree_v: q,
            knots_u: knots(p, row[4], row[5]),
            knots_v: knots(q, row[6], row[7]),
            points: fours.chunks(4).map(|c| Vec3::new(c[0], c[1], c[2])).collect(),
            weights,
        };
        if i == patches.len() {
            patches.push(Vec::new());
        }
        patches[i].push(patch);
    }
    surface_told(&SplineSurface::from_beziers(&patches)?)
}

#[test]
fn curves_bezier() {
    judged::compare("curves_bezier", |case| match case.word("what") {
        "beziers" => cut(case),
        "round" => round(case),
        "pieces" => sewn_curve(case),
        "smooth" => smooth(case),
        "s_beziers" => surface_cut(case),
        "s_round" => surface_told(&SplineSurface::from_beziers(&surface(case)?.beziers()?)?),
        "patches" => sewn_surface(case),
        other => panic!("{other}"),
    });
}

fn line(a: [f64; 2], b: [f64; 2], start: f64, end: f64) -> Spline {
    let points = [a, b].map(|p| Vec3::new(p[0], p[1], 0.0)).to_vec();
    Spline { degree: 1, knots: vec![start, start, end, end], points, weights: Vec::new() }
}

/// OpenCascade joins curves whatever their parameters are; `from_beziers` promises to keep them, so it refuses.
#[test]
fn parameters_that_do_not_go_on_are_refused() {
    let first = line([0.0, 0.0], [3.0, 0.0], 0.0, 1.0);
    assert!(Spline::from_beziers(&[first, line([3.0, 0.0], [6.0, 0.0], 2.0, 3.0)]).is_err());
    assert!(Spline::from_beziers(&[]).is_err());
    assert!(SplineSurface::from_beziers(&[]).is_err());
}

/// Patches that do not have the same border, rows of different lengths and degrees that differ are refused.
#[test]
fn patches_that_do_not_fit_are_refused() {
    let patch = |x: f64, degree: usize, u: f64, lift: f64| {
        let flat = SplineSurface {
            degree_u: 1,
            degree_v: 1,
            knots_u: vec![u, u, u + 1.0, u + 1.0],
            knots_v: vec![0.0, 0.0, 1.0, 1.0],
            points: [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)].map(|(a, b)| Vec3::new(x + a, b, lift)).to_vec(),
            weights: Vec::new(),
        };
        flat.raised(degree, 1)
    };
    let fine = vec![vec![patch(0.0, 1, 0.0, 0.0)], vec![patch(1.0, 1, 1.0, 0.0)]];
    assert_eq!(SplineSurface::from_beziers(&fine).unwrap().points.len(), 4);
    for wrong in [patch(1.0, 1, 1.0, 0.5), patch(1.0, 2, 1.0, 0.0), patch(1.0, 1, 2.0, 0.0)] {
        assert!(SplineSurface::from_beziers(&[vec![patch(0.0, 1, 0.0, 0.0)], vec![wrong]]).is_err());
    }
    let ragged = vec![vec![patch(0.0, 1, 0.0, 0.0)], Vec::new()];
    assert!(SplineSurface::from_beziers(&ragged).is_err());
}

/// A straight line with one point twice has no corner. OpenCascade cuts it in two there all the same, so it is no
/// judge of this.
#[test]
fn a_point_twice_on_a_straight_line_is_no_corner() {
    let points = [0.0, 10.0, 10.0, 20.0].map(|x| Vec3::new(x, 0.0, 0.0)).to_vec();
    let knots = vec![0.0, 0.0, 1.0, 2.0, 3.0, 3.0];
    let straight = Spline { degree: 1, knots, points, weights: Vec::new() };
    assert_eq!(straight.smooth_pieces(0.01).unwrap().len(), 1);
}
