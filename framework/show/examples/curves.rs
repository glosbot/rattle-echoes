// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Conics, helices and the tools for curves: `cargo run --release -p show --example curves FOLDER`.
//!
//! Curves are drawn as thin rods, places on them as balls.

use body::{Body, Shapes};
use feature::{Extrude, Sweep};
use geom::crossing::{Area, curve_and_curve, curve_and_surface};
use geom::curve_tools::{Extend, Shape, Special, near};
use geom::{Conic, Curve, Frame, Helix, Hyperbola, Parabola, Segment, Spline, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec3};
use show::Show;
use std::f64::consts::TAU;
use std::sync::Arc;

const FLAT: Vec3 = Vec3::new(0.0, -0.9, 1.6);

/// The bodies of one picture. Bodies of one group get one colour as far as there are four groups.
#[derive(Default)]
struct Picture {
    shapes: Shapes,
    groups: [Vec<Body>; 4],
}

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn line(a: Vec3, b: Vec3) -> Result<Segment> {
    let direction = (b - a).unit().ok_or_else(|| Error::refused("a line without a length"))?;
    Ok(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
}

fn whole(spline: &Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline.clone())), start, end }
}

fn at(origin: Vec3) -> Frame {
    Frame { origin, ..Frame::WORLD }
}

fn moved(by: Vec3) -> Matrix {
    Matrix { origin: by, ..Matrix::IDENTITY }
}

impl Picture {
    /// Rods along curves.
    fn rod(&mut self, group: usize, path: &Segment, radius: f64) -> Result<()> {
        let along = path.curve.derivatives(path.start)[1] * (path.end - path.start).signum();
        let place = Frame::around(path.start_point(), along).ok_or_else(|| Error::refused("a rod without a way"))?;
        let circle = Curve::Circle { frame: Frame::WORLD, radius };
        let borders = [vec![(0, Segment { curve: circle, start: 0.0, end: TAU })]];
        let path = std::slice::from_ref(path);
        let step =
            Sweep { place, borders: &borders, path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true };
        let body = feature::sweep(&mut self.shapes, &step)?;
        self.groups[group].push(body);
        Ok(())
    }

    fn ball(&mut self, group: usize, centre: Vec3, radius: f64) -> Result<()> {
        let body = feature::sphere(&mut self.shapes, centre, radius)?;
        self.groups[group].push(body);
        Ok(())
    }

    fn balls(&mut self, group: usize, points: &[Vec3], radius: f64) -> Result<()> {
        points.iter().try_for_each(|&p| self.ball(group, p, radius))
    }

    /// A plate 4 mm thick between closed borders.
    fn plate(&mut self, group: usize, border: Vec<Segment>) -> Result<()> {
        let borders = [border.into_iter().map(|piece| (0, piece)).collect()];
        let place = Frame::WORLD;
        let step = Extrude { place, borders: &borders, start: 0.0, end: 4.0, taper: [0.0; 2], solid: true };
        let body = feature::extrude(&mut self.shapes, &step)?;
        self.groups[group].push(body);
        Ok(())
    }

    fn show(self, show: &mut Show, from: Vec3, operation: &str, variant: &str) -> Result<()> {
        println!("{operation} | {variant}");
        let groups = self.groups.iter().filter(|group| !group.is_empty());
        show.from(from).add_groups(
            operation,
            variant,
            &self.shapes,
            &groups.map(|group| group.iter().collect()).collect::<Vec<_>>(),
        )
    }
}

fn main() -> Result<()> {
    let mut show = Show::new()?;
    conics(&mut show)?;
    helices(&mut show)?;
    through_points(&mut show)?;
    knots_and_pieces(&mut show)?;
    simpler(&mut show)?;
    measures(&mut show)?;
    places(&mut show)?;
    changes(&mut show)
}

fn conics(show: &mut Show) -> Result<()> {
    // A plate behind each curve, with a pin in its focus and a rod for the directrix
    let mut picture = Picture::default();
    let parabola = Parabola::new(at(v(-62.0, 0.0, 0.0)), 6.0)?;
    let piece = parabola.piece(-26.0, 26.0)?;
    picture.plate(0, vec![piece.reversed(), line(piece.start_point(), piece.end_point())?])?;
    let hyperbola = Hyperbola::new(at(v(5.0, 0.0, 0.0)), 10.0, 9.0)?;
    for (group, curve) in [(1, hyperbola), (1, hyperbola.other_branch())] {
        let piece = curve.piece(-1.6, 1.6)?;
        picture.plate(group, vec![piece.reversed(), line(piece.start_point(), piece.end_point())?])?;
    }
    for focus in [parabola.focus(), hyperbola.foci()[0], hyperbola.foci()[1]] {
        picture.ball(2, focus + Vec3::Z * 4.0, 1.6)?;
    }
    picture.show(show, FLAT, "conic", "parabola and hyperbola as curves of their own")?;

    let mut picture = Picture::default();
    let [start, apex, end] = [v(0.0, 0.0, 0.0), v(35.0, 45.0, 0.0), v(70.0, 0.0, 0.0)];
    picture.rod(3, &line(start, apex)?, 0.35)?;
    picture.rod(3, &line(end, apex)?, 0.35)?;
    for (group, rho) in [(0, 0.25), (1, 0.5), (2, 0.8)] {
        let conic = Conic::new(start, apex, end, rho)?;
        picture.rod(group, &conic.segment(), 0.9)?;
        picture.ball(group, conic.shoulder(), 1.8)?;
    }
    picture.show(show, FLAT, "conic", "by its fullness: ellipse, parabola, hyperbola")
}

fn helices(show: &mut Show) -> Result<()> {
    let mut picture = Picture::default();
    let right = Helix::cylinder(at(v(-20.0, 0.0, 0.0)), 12.0, 8.0, 5.0)?;
    let left = Helix { frame: at(v(20.0, 0.0, 0.0)), ..right }.other_hand();
    picture.rod(0, &right.segment(1e-4)?, 1.5)?;
    picture.rod(1, &left.segment(1e-4)?, 1.5)?;
    let side = v(0.2, -1.0, 0.35);
    picture.show(show, side, "helix", "helix on a cylinder: pitch and turns, left and right handed")?;

    let mut picture = Picture::default();
    let cone = Helix::cone(Frame::WORLD, 22.0, -0.3, [14.0, 5.0], 5.5)?;
    picture.rod(0, &cone.segment(1e-4)?, 1.3)?;
    picture.show(show, side, "helix", "helix on a cone, with a pitch that changes")?;

    let mut picture = Picture::default();
    let even = Helix::spiral(at(v(-32.0, 0.0, 0.0)), 3.0, [5.0, 5.0], 5.0)?;
    let growing = Helix::spiral(at(v(32.0, 0.0, 0.0)), 3.0, [2.5, 9.0], 4.5)?;
    picture.rod(0, &even.segment(1e-4)?, 0.9)?;
    picture.rod(1, &growing.segment(1e-4)?, 0.9)?;
    picture.show(show, FLAT, "helix", "flat spiral")
}

fn through_points(show: &mut Show) -> Result<()> {
    // Each curve with the points that make it
    let mut picture = Picture::default();
    let three = [v(-52.0, -8.0, 0.0), v(-40.0, 14.0, 0.0), v(-20.0, -4.0, 0.0)];
    let circle = Segment { curve: Curve::circle_through(three)?, start: 0.0, end: TAU };
    picture.rod(0, &circle, 0.7)?;
    picture.balls(1, &three, 1.6)?;
    let three = [v(0.0, -12.0, 0.0), v(4.0, 10.0, 0.0), v(26.0, 8.0, 0.0)];
    picture.rod(0, &Segment::arc_through(three)?, 0.7)?;
    picture.balls(1, &three, 1.6)?;
    let three = [v(62.0, 0.0, 0.0), v(84.0, 6.0, 0.0), v(66.0, 12.0, 0.0)];
    let ellipse = Curve::ellipse_through(three[0], three[1], three[2])?;
    picture.rod(0, &Segment { curve: ellipse, start: 0.0, end: TAU }, 0.7)?;
    picture.balls(1, &three, 1.6)?;
    picture.show(show, FLAT, "circle", "circle, arc and ellipse through points")?;

    // The thin curve has only the points, the thick one also the directions of the green rods
    let mut picture = Picture::default();
    let points = [v(0.0, 0.0, 0.0), v(25.0, 16.0, 0.0), v(50.0, 0.0, 0.0), v(75.0, 14.0, 0.0)];
    let directions = [Some(v(0.0, 1.0, 0.0)), None, Some(v(1.0, 0.0, 0.0)), Some(v(0.0, 1.0, 0.0))];
    picture.rod(3, &whole(&Spline::through_with(&points, false, &[None; 4])?), 0.35)?;
    // Where an inner point has a direction the bend jumps, so the rod is made in parts
    let led = Spline::through_with(&points, false, &directions)?;
    for piece in led.beziers()? {
        picture.rod(0, &whole(&piece), 0.8)?;
    }
    picture.balls(1, &points, 1.7)?;
    for (point, direction) in points.iter().zip(directions) {
        if let Some(way) = direction {
            picture.rod(2, &line(*point - way * 9.0, *point + way * 9.0)?, 0.5)?;
        }
    }
    picture.show(show, FLAT, "fitted_spline", "open with directions at any point")?;

    let mut picture = Picture::default();
    let points = [v(0.0, 0.0, 0.0), v(30.0, -6.0, 0.0), v(42.0, 18.0, 0.0), v(20.0, 34.0, 0.0), v(-8.0, 22.0, 0.0)];
    let mut directions = [None; 5];
    let free = Spline::through_with(&points, true, &directions)?;
    directions[0] = Some(v(-1.0, -1.0, 0.0));
    let led = Spline::through_with(&points, true, &directions)?;
    picture.rod(3, &whole(&free), 0.35)?;
    picture.rod(0, &whole(&led), 0.8)?;
    picture.balls(1, &points, 1.7)?;
    picture.rod(2, &line(v(8.0, 8.0, 0.0), v(-12.0, -12.0, 0.0))?, 0.5)?;
    picture.show(show, FLAT, "fitted_spline", "closed with a given direction")?;

    let mut picture = Picture::default();
    // The points of a drawn wave, each a little beside it by a fixed rule
    let points: Vec<Vec3> = (0..=90)
        .map(|i| {
            let x = i as f64;
            v(x, 14.0 * (x / 13.0).sin() + 1.1 * (x * 2.4).sin(), 0.0)
        })
        .collect();
    let fit = Spline::near_points(&points, false, [None, None], 1.3)?;
    println!(
        "{} points, a curve with {} points {:.3} mm beside them",
        points.len(),
        fit.curve.points.len(),
        fit.distance
    );
    picture.rod(0, &whole(&fit.curve), 0.5)?;
    picture.balls(1, &points, 0.8)?;
    picture.show(show, FLAT, "approximate", "curve near many points, within a tolerance")
}

fn wave(across: f64) -> Result<Spline> {
    let points: Vec<Vec3> = (0..=8)
        .map(|i| v(10.0 * i as f64, across + 9.0 * (i as f64 * 1.1).sin(), 4.0 * (i as f64 * 0.7).cos()))
        .collect();
    Spline::through_with(&points, false, &[None; 9])
}

/// The curve with its control points and the lines between them.
fn net(picture: &mut Picture, spline: &Spline) -> Result<()> {
    picture.rod(0, &whole(spline), 0.6)?;
    picture.balls(1, &spline.points, 1.1)?;
    for pair in spline.points.windows(2) {
        picture.rod(1, &line(pair[0], pair[1])?, 0.2)?;
    }
    Ok(())
}

fn knots_and_pieces(show: &mut Show) -> Result<()> {
    let mut picture = Picture::default();
    let less = wave(-22.0)?;
    let mut more = wave(22.0)?.raised(4);
    for i in 1..12 {
        more = more.with_knot(more.domain().1 * i as f64 / 12.3, 1);
    }
    let back = more.lowered(3, 1e-6)?.without_knots(1e-6)?;
    println!("{} points, then {}", more.points.len(), back.points.len());
    net(&mut picture, &more)?;
    let by = less.points[0] - back.points[0];
    let beside = Spline { points: back.points.iter().map(|&p| p + by).collect(), ..back };
    net(&mut picture, &beside)?;
    picture.show(show, FLAT, "nurbs_edit", "take knots out, lower the degree, within a tolerance")?;

    // Four curves of different kinds behind, the one spline in front
    let mut picture = Picture::default();
    let conic = Conic::new(v(40.0, 0.0, 0.0), v(55.0, 0.0, 0.0), v(55.0, 20.0, 0.0), 0.6)?.segment();
    let pieces = [
        line(v(-20.0, 0.0, 0.0), v(0.0, 0.0, 0.0))?,
        Segment::arc_through([v(0.0, 0.0, 0.0), v(20.0, 20.0, 0.0), v(40.0, 0.0, 0.0)])?,
        conic,
        line(v(55.0, 20.0, 0.0), v(80.0, 20.0, 12.0))?,
    ];
    for (group, piece) in pieces.iter().enumerate() {
        picture.rod(group % 3, piece, 1.2)?;
    }
    let joined = Spline::joined(&pieces, 1e-6)?;
    let front = joined.moved(&moved(v(0.0, -28.0, 0.0)));
    picture.balls(3, &front.points, 1.0)?;
    for smooth in front.smooth_pieces(0.01)? {
        picture.rod(3, &whole(&smooth), 0.7)?;
    }
    picture.show(show, FLAT, "nurbs_edit", "several curves into one")?;

    let mut picture = Picture::default();
    for (i, piece) in wave(0.0)?.beziers()?.iter().enumerate() {
        let lift = v(0.0, 24.0, 0.0);
        picture.rod(i % 3, &whole(piece), 0.9)?;
        for p in &piece.points {
            picture.ball(i % 3, *p + lift * (1 + i % 2) as f64, 0.9)?;
        }
        for pair in piece.points.windows(2) {
            let up = lift * (1 + i % 2) as f64;
            picture.rod(i % 3, &line(pair[0] + up, pair[1] + up)?, 0.25)?;
        }
    }
    let back = Spline::from_beziers(&wave(-24.0)?.beziers()?)?;
    picture.rod(3, &whole(&back), 0.9)?;
    picture.show(show, FLAT, "nurbs_edit", "into Bezier pieces and back")
}

fn simpler(show: &mut Show) -> Result<()> {
    // A bent sheet through many curves, and the same with fewer points. The balls are the control points.
    let mut picture = Picture::default();
    let curves: Result<Vec<Spline>> = (0..=4)
        .map(|k| {
            let y = 12.0 * k as f64;
            let height = |x: f64| 5.0 * (x / 14.0).sin() * (y / 16.0).cos();
            let points: Vec<Vec3> = (0..=6).map(|i| v(10.0 * i as f64, y, height(10.0 * i as f64))).collect();
            Ok(Spline::through_with(&points, false, &[None; 7])?)
        })
        .collect();
    let curves: Vec<Spline> = curves?;
    let old = SplineSurface::through(&curves, false, None, None).map_err(Error::refused)?;
    let new = old.simpler(0.2)?;
    println!("a surface with {} points, then {}", old.points.len(), new.points.len());
    for (surface, by) in [(old, -36.0), (new, 36.0)] {
        for p in &surface.points {
            picture.ball(1, *p + v(by, 0.0, 0.0), 0.7)?;
        }
        // Rods across the surface in one direction only: crossing ones would be hundreds of joints
        let ends = |knots: &[f64]| (knots[0], knots[knots.len() - 1]);
        let ((u0, u1), (w0, w1)) = (ends(&surface.knots_u), ends(&surface.knots_v));
        for i in 0..=8 {
            let w = w0 + (w1 - w0) * i as f64 / 8.0;
            let place = |k: usize| surface.point(u0 + (u1 - u0) * k as f64 / 14.0, w) + v(by, 0.0, 0.0);
            let points: Vec<Vec3> = (0..=14).map(place).collect();
            picture.rod(0, &whole(&Spline::through_with(&points, false, &[None; 15])?), 0.35)?;
        }
    }
    picture.show(show, FLAT, "approximate", "curve or surface with fewer points, within a tolerance")
}

fn measures(show: &mut Show) -> Result<()> {
    // Every place where the way between two ellipses is square to both, the nearest one thick
    let mut picture = Picture::default();
    let ellipse = |origin, x, major, minor| -> Result<Segment> {
        let frame = Frame::new(origin, Vec3::Z, x).ok_or_else(|| Error::refused("the axes"))?;
        Ok(Segment { curve: Curve::Ellipse { frame, major, minor }, start: 0.0, end: TAU })
    };
    let one = ellipse(v(-28.0, 0.0, 0.0), v(1.0, 0.4, 0.0), 24.0, 11.0)?;
    let two = ellipse(v(26.0, 4.0, 0.0), v(-0.5, 1.0, 0.0), 22.0, 12.0)?;
    picture.rod(0, &one, 0.7)?;
    picture.rod(1, &two, 0.7)?;
    for (i, spot) in near(Shape::Curve(&one), Shape::Curve(&two))?.spots.iter().enumerate() {
        println!("{:.6} mm, lowest: {}", spot.distance, spot.lowest);
        let up = Vec3::Z * (i as f64 * 1e-3);
        picture.rod(
            if i == 0 { 2 } else { 3 },
            &line(spot.points[0] + up, spot.points[1] + up)?,
            if i == 0 { 0.8 } else { 0.3 },
        )?;
    }
    picture.show(show, FLAT, "nearest", "two curves, curve and surface, two surfaces: all places, exactly")?;

    // Combs as long as the curve is bent, and both main directions of a ring
    let mut picture = Picture::default();
    let curve = ellipse(v(-34.0, 0.0, 0.0), Vec3::X, 26.0, 14.0)?;
    picture.rod(0, &curve, 0.7)?;
    for t in curve.evenly(49)?.into_iter().take(48) {
        let bend = curve.curve.bend(t)?;
        let normal = bend.normal.ok_or_else(|| Error::refused("no bend"))?;
        picture.rod(1, &line(bend.point, bend.point - normal * (bend.curvature * 90.0))?, 0.25)?;
    }
    let axis = feature::Axis { origin: v(34.0, 0.0, 0.0), direction: Vec3::Z };
    let ring = feature::torus(&mut picture.shapes, &axis, 18.0, 7.0)?;
    picture.groups[3].push(ring);
    let ring = Surface::Torus { frame: at(axis.origin), major: 18.0, minor: 7.0 };
    for (u, w) in [(-1.6, 0.9), (-2.6, 1.3), (-0.4, 1.2), (1.6, 1.8)] {
        let bend = ring.bend(u, w)?;
        for (group, k) in [(1, 0), (2, 1)] {
            let half = bend.directions[k] * 6.0;
            let up = bend.normal * 0.6;
            picture.rod(group, &line(bend.point - half + up, bend.point + half + up)?, 0.5)?;
        }
    }
    picture.show(
        show,
        FLAT,
        "curve_properties",
        "bend of a curve and of a surface (curvature, both main directions)",
    )?;

    let mut picture = Picture::default();
    let points = [v(0.0, 0.0, 0.0), v(4.0, 9.0, 0.0), v(34.0, 20.0, 6.0), v(60.0, -8.0, 0.0), v(66.0, 14.0, 0.0)];
    let curve = whole(&Spline::through_with(&points, false, &[None; 5])?);
    picture.rod(0, &curve, 0.6)?;
    for t in curve.evenly(13)? {
        picture.ball(1, curve.curve.point(t), 1.6)?;
    }
    picture.show(show, FLAT, "curve_properties", "place at a length along a curve, evenly spaced places")
}

fn places(show: &mut Show) -> Result<()> {
    // Orange where it bends most, green where least, violet where it turns over
    let mut picture = Picture::default();
    let points = [v(0.0, 0.0, 0.0), v(10.0, 34.0, 0.0), v(36.0, 34.0, 0.0), v(46.0, 0.0, 0.0), v(84.0, 24.0, 0.0)];
    let curve = whole(&Spline::through_with(&points, false, &[None; 5])?);
    picture.rod(0, &curve, 0.7)?;
    for place in curve.special_places()? {
        let group = match place.kind {
            Special::Most => 1,
            Special::Least => 2,
            Special::Turning => 3,
        };
        picture.ball(group, place.point, 1.8)?;
    }
    picture.show(show, FLAT, "curve_properties", "where a curve bends most and least, and its turning points")?;

    // A wave through an ellipse and through a ball
    let mut picture = Picture::default();
    let curve = whole(&wave(0.0)?);
    let flat = |p: &Vec3| v(p.x, p.y, 0.0);
    let Curve::Spline(spline) = &curve.curve else { return Err(Error::broken("no spline")) };
    let flat = Spline { points: spline.points.iter().map(flat).collect(), ..(**spline).clone() };
    let ellipse = Curve::Ellipse { frame: at(v(24.0, 0.0, 0.0)), major: 22.0, minor: 5.0 };
    let ellipse = Segment { curve: ellipse, start: 0.0, end: TAU };
    picture.rod(0, &whole(&flat), 0.6)?;
    picture.rod(1, &ellipse, 0.6)?;
    let meetings = curve_and_curve(&whole(&flat), &ellipse).map_err(Error::refused)?;
    for place in &meetings.places {
        picture.ball(2, place.point, 1.6)?;
    }
    let ball = Surface::Sphere { frame: at(v(66.0, 0.0, 0.0)), radius: 9.0 };
    let body = feature::sphere(&mut picture.shapes, v(66.0, 0.0, 0.0), 9.0)?;
    picture.groups[3].push(body);
    let hits = curve_and_surface(&whole(&flat), &Area::whole(ball)).map_err(Error::refused)?;
    for hit in &hits.places {
        picture.ball(2, hit.point, 1.6)?;
    }
    println!("{} meetings with the ellipse, {} with the ball", meetings.places.len(), hits.places.len());
    picture.show(show, FLAT, "crossing", "all points where two curves, or a curve and a surface meet")
}

fn changes(show: &mut Show) -> Result<()> {
    let mut picture = Picture::default();
    let curve = whole(&wave(0.0)?);
    picture.rod(0, &curve, 0.8)?;
    for (group, distance) in [(1, 3.0), (2, -3.0)] {
        picture.rod(group, &curve.offset(Vec3::Z, distance, 1e-4)?, 0.5)?;
    }
    picture.show(show, FLAT, "curve_offset", "beside a curve, in a plane and in space")?;

    let mut picture = Picture::default();
    let arc = Conic::new(v(0.0, 0.0, 0.0), v(22.0, 34.0, 0.0), v(50.0, 0.0, 0.0), 0.6)?.segment();
    picture.rod(0, &arc, 1.1)?;
    for (group, how) in [(1, Extend::Straight), (2, Extend::Round), (3, Extend::Natural)] {
        for at_end in [false, true] {
            picture.rod(group, &arc.extension(at_end, 26.0, how)?, 0.7)?;
        }
    }
    // Up to a point, with the same bend at the end
    let point = v(84.0, 8.0, 0.0);
    picture.rod(0, &arc.extension_to(true, point, 2)?, 0.7)?;
    picture.ball(1, point, 1.6)?;
    picture.show(show, FLAT, "curve_extend", "straight, round, as it bends, up to a point")?;

    let mut picture = Picture::default();
    let curve = whole(&wave(0.0)?);
    let places = curve.evenly(5)?;
    for (i, piece) in curve.split(&places[1..4])?.iter().enumerate() {
        let by = moved(v(0.0, if i % 2 == 0 { 0.0 } else { 8.0 }, 0.0));
        let Curve::Spline(spline) = &piece.curve else { return Err(Error::broken("no spline")) };
        let part = spline.piece(piece.start.min(piece.end), piece.start.max(piece.end));
        picture.rod(i % 4, &whole(&part.moved(&by)), 1.0)?;
    }
    picture.show(show, FLAT, "curve_cut", "at places along it, a range, turned around, begun elsewhere")?;
    Ok(())
}
