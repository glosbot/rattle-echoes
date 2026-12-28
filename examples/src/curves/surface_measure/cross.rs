// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The little cross that the designs lay on a surface: two arms along the directions in which it bends most and least.

use echoes_kernel::{
    Body, Error, Result, Shapes, Vec3,
    curve::Segment,
    file::faces::Piece,
    solid::{PathCorners, Pipe, PipeSection, pipe},
    surface::{SplineSurface, patches::Bend, stitch_pieces},
};

/// The two arms along one main direction. Each is an arc that bends as the surface does there, `lift` millimetres
/// above it, from `gap` to `long` millimetres away from the point on both sides.
pub(super) fn arms(
    shapes: &mut Shapes,
    bend: &Bend,
    number: usize,
    lift: f64,
    gap: f64,
    long: f64,
    thick: f64,
) -> Result<[Body; 2]> {
    let (way, curvature) = (bend.ways[number], [bend.least, bend.most][number]);
    let arm = |shapes: &mut Shapes, side: f64| {
        let place = |s: f64| -> Vec3 { bend.point + way * (side * s) + bend.normal * (curvature * s * s / 2.0 + lift) };
        let (from, middle, to) = (place(gap), place((gap + long) / 2.0), place(long));
        // Where the surface is straight in this direction there is no circle through the three places.
        let path = if (middle - (from + to) * 0.5).length() < 1e-4 {
            crate::draw::line(from, to)?
        } else {
            Segment::arc_through([from, middle, to])?
        };
        let wire = Pipe {
            path: std::slice::from_ref(&path),
            section: PipeSection::Round,
            size: thick,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        };
        pipe(shapes, &wire)
    };
    Ok([arm(shapes, 1.0)?, arm(shapes, -1.0)?])
}

/// How long an arm is: long where the circle that fits the surface is large.
pub(super) fn reach(curvature: f64, short: f64, long: f64, usual: f64) -> f64 {
    let radius = 1.0 / curvature.abs().max(1e-9);
    (short * (radius / usual).sqrt()).clamp(short, long)
}

/// A solid under a surface made of one or more patches: the patches on top, below each a face whose pulling points are
/// those of the top at the height that `floor` gives, and walls along the edges that no other patch shares. The edges of
/// a spline surface are pulled by its outer rows of points.
pub(super) fn under(shapes: &mut Shapes, tops: &[SplineSurface], floor: impl Fn(Vec3) -> f64) -> Result<Body> {
    let (mut faces, mut walls) = (Vec::new(), Vec::new());
    for top in tops {
        let lowered = |p: &Vec3| Vec3::new(p.x, p.y, floor(*p));
        let low = SplineSurface { points: top.points.iter().map(lowered).collect(), ..top.clone() };
        let across = top.knots_v.len() - top.degree_v - 1;
        let along = top.points.len() / across;
        let edges = [
            ((0..along).map(|i| i * across).collect::<Vec<_>>(), top.degree_u, &top.knots_u),
            ((0..along).map(|i| i * across + across - 1).collect(), top.degree_u, &top.knots_u),
            ((0..across).collect(), top.degree_v, &top.knots_v),
            ((0..across).map(|j| (along - 1) * across + j).collect(), top.degree_v, &top.knots_v),
        ];
        for (numbers, degree, knots) in edges {
            // Every point of the edge once on top and once below.
            walls.push(SplineSurface {
                degree_u: degree,
                degree_v: 1,
                knots_u: knots.to_vec(),
                knots_v: vec![0.0, 0.0, 1.0, 1.0],
                points: numbers.iter().flat_map(|&n| [top.points[n], low.points[n]]).collect(),
                weights: Vec::new(),
            });
        }
        faces.extend([top.clone(), low]);
    }
    let outer = |one: &&SplineSurface| walls.iter().filter(|two| two.points == one.points).count() == 1;
    faces.extend(walls.iter().filter(outer).cloned());
    let pieces = faces.into_iter().map(Piece::whole).collect::<Result<Vec<_>>>()?;
    let body = stitch_pieces(shapes, &pieces, 1e-6, true)?.bodies.remove(0);
    if !body.solid {
        return Err(Error::broken("the faces under the surface do not close"));
    }
    Ok(body)
}
