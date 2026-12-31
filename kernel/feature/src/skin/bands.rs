// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces of a skin side by side and one behind the other. A band is what lies between two edges across the loft: a
//! smooth loft has one, a straight one has a band between any two sections, and a corner in a guide ends a band, too.
//! All bands have the same faces, and these the same cuts along the outline, so that their facets meet.

use super::along::{Pose, across, between, net, passing};
use super::build::finest;
use super::curves::{curves, single};
use super::ends::Ends;
use super::fields::{Field, fields, places as knots};
use super::guide::{Guide, Shares};
use super::matching::{Joint, Track};
use super::ring::Side;
use super::surface::{End, Face, Shape, flat, holds, simple, simple_surface};
use crate::checks::missing;
use geom::{DISTANCE, Frame, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

pub(crate) struct Band {
    /// In the order of the outline.
    pub faces: Vec<Face>,
    /// Where facets begin and end along v, from 0 to 1.
    pub levels: Vec<f64>,
    /// Its part of the way from the first section to the last one.
    pub from: f64,
    pub to: f64,
    /// The sections at its ends, when it ends in one.
    pub stops: [Option<usize>; 2],
}

/// What a skin runs through besides its outlines.
pub(crate) struct Course<'a> {
    pub places: &'a [f64],
    /// The skin leads back to its first section, and every strip to itself.
    pub around: bool,
    pub ruled: bool,
    pub guide: Option<&'a Guide>,
    pub ends: Option<&'a Ends<'a>>,
}

/// The curves of a run in all sections, and the lines of the loft through their control points.
struct Net {
    joint: Joint,
    run: Vec<usize>,
    /// Where its strips begin and end, from 0 to 1.
    ends: Vec<f64>,
    /// The curve through one section, for its degree, knots and weights.
    curve: Spline,
    /// For each control point the points in all sections.
    points: Vec<Vec<Vec3>>,
    fields: Vec<Field>,
    /// For each control point the line through all sections, as the guide sees it.
    lines: Vec<Vec<Pose>>,
    /// What each of them takes of the rails.
    shares: Vec<Shares>,
}

pub(crate) fn bands(track: &Track, course: &Course) -> Result<Vec<Band>> {
    if course.ruled {
        return ruled(track, course.places);
    }
    let &Course { places, around, guide, ends, .. } = course;
    let last = track.stops.len() - 1;
    if (1..last)
        .chain((around && last > 0).then_some(0))
        .any(|section| (0..track.strips.len()).any(|k| track.is_shut(section, k)))
    {
        return Err(missing("a smooth loft in which lines from corner to corner meet between its ends"));
    }
    let breaks = guide.map_or_else(Vec::new, Guide::breaks);
    let count = track.strips.len();
    let begins: Vec<usize> = (0..count).filter(|&k| track.strips[k].joint != Joint::Smooth).collect();
    let runs: Vec<Vec<usize>> = if begins.is_empty() {
        vec![(0..count).collect()]
    } else {
        let end = |i: usize| if i + 1 < begins.len() { begins[i + 1] } else { begins[0] + count };
        (0..begins.len()).map(|i| (begins[i]..end(i)).map(|k| k % count).collect()).collect()
    };
    let of_run = |run: &Vec<usize>| -> Option<Vec<Shape>> {
        let free =
            |k: usize, shape: &Shape| guide.is_none_or(|guide| matches!(shape, Shape::Flat(_)) && guide.leaves(k));
        if last != 1 || !breaks.is_empty() {
            return None;
        }
        run.iter().map(|&k| simple(track, [0, 1], k).filter(|shape| free(k, shape))).collect()
    };
    let mut simples: Vec<Option<Vec<Shape>>> = runs.iter().map(of_run).collect();
    let whole = track.closed && begins.is_empty();
    let mut nets: Vec<Option<Net>> = Vec::new();
    let mut alone = if track.turn.is_some() { Some(single(track)?.into_iter()) } else { None };
    for (run, simple) in runs.iter().zip(&simples) {
        let own = alone.as_mut().and_then(Iterator::next);
        let needed = simple.is_none() || ends.is_some();
        nets.push(if needed { Some(Net::new(track, run, whole, own, course)?) } else { None });
    }
    // The points one section before the first and behind the last, where the strips go on as other ones. The lines are
    // drawn as the guide sees them, so these points have to be seen so, too
    let beside: Vec<Option<[Vec<Vec3>; 2]>> = (0..nets.len())
        .map(|k| {
            let turn = track.turn?;
            let points = |net: usize, stop: usize| -> Option<Vec<Vec3>> {
                let seen = |point: Vec3| course.guide.map_or(point, |guide| guide.seen(stop, point));
                Some(nets[net].as_ref()?.points.iter().map(|line| seen(line[stop])).collect())
            };
            Some([points((k + count - turn) % count, last - 1)?, points((k + turn) % count, 1)?])
        })
        .collect();
    let stops = ends.map_or_else(|| places.to_vec(), |ends| ends.stops(places));
    for (k, beside) in beside.iter().enumerate() {
        let Some(net) = &mut nets[k] else { continue };
        net.run_lines(course, beside.as_ref());
        let is_straight = |line: &Vec<Pose>| {
            let way = line[0].1;
            line.windows(2).zip(stops.windows(2)).all(|(pair, places)| {
                let slope = (pair[1].0 - pair[0].0) / (places[1] - places[0]);
                (slope - way).length() <= 1e-9 && (pair[1].1 - way).length() <= 1e-9
            })
        };
        if ends.is_some() && simples[k].is_some() {
            if guide.is_none() && net.lines.iter().all(is_straight) {
                nets[k] = None;
            } else {
                simples[k] = None;
            }
        }
    }
    let nodes = match guide {
        Some(guide) => {
            let lines: Vec<(&Vec<Pose>, &Shares)> =
                nets.iter().flatten().flat_map(|net| net.lines.iter().zip(&net.shares)).collect();
            guide.nodes(places, &stops, &lines)?
        }
        None => stops.clone(),
    };
    let mut borders = vec![0.0];
    borders.extend(breaks);
    borders.push(1.0);
    let mut result = Vec::new();
    for (i, part) in borders.windows(2).enumerate() {
        let own: Vec<f64> = nodes.iter().copied().filter(|v| (part[0]..=part[1]).contains(v)).collect();
        let even = |v: f64| if v == part[1] { 1.0 } else { (v - part[0]) / (part[1] - part[0]) };
        let mut faces: Vec<Face> = Vec::new();
        for ((run, simples), net) in runs.iter().zip(&mut simples).zip(&nets) {
            if let Some(net) = net {
                let mut spline = net.surface(&stops, &own, course)?;
                spline.knots_v.iter_mut().for_each(|v| *v = even(*v));
                let spline = Arc::new(spline);
                let (cuts, levels) = spline.facets(DISTANCE);
                // Beside a corner of a guide even flat sides are made by it
                let plane = if borders.len() > 2 { flat(&spline.points) } else { None };
                let surface = plane.map_or_else(|| Surface::Spline(spline.clone()), |frame| Surface::Plane { frame });
                faces.push(Face {
                    surface,
                    cuts,
                    levels,
                    joint: net.joint,
                    strip: run[0],
                    is_empty: false,
                    shape: Shape::Spline(spline),
                });
                continue;
            }
            for (shape, &strip) in simples.take().unwrap_or_default().into_iter().zip(run) {
                let joint = if strip == run[0] { track.strips[strip].joint } else { Joint::Touch };
                let (surface, cuts) = simple_surface(&shape, track, [0, 1], strip)?;
                faces.push(Face { surface, cuts, levels: vec![0.0, 1.0], joint, strip, is_empty: false, shape });
            }
        }
        let nodes: Vec<f64> = own.iter().map(|&v| even(v)).collect();
        let levels = finest(faces.iter().map(|face| face.levels.as_slice()), &nodes);
        let stops = [(i == 0).then_some(0), (i + 2 == borders.len()).then_some(last)];
        result.push(Band { faces, levels, from: part[0], to: part[1], stops });
    }
    if result.len() > 1 || track.turn.is_some() {
        let knots: Vec<Vec<f64>> = nets.iter().flatten().map(|net| knots(&net.curve.knots)).collect();
        same_cuts(&mut result, &knots, track.turn);
    }
    join_planes(&mut result);
    Ok(result)
}

/// Straight from section to section: a band between any two of them. All sections share the curves along u, so the
/// facets of neighbours have the same corners.
fn ruled(track: &Track, places: &[f64]) -> Result<Vec<Band>> {
    let (count, stops) = (track.strips.len(), track.stops.len());
    let curves = single(track)?;
    let end = |section: usize, strip: usize| match &curves[strip][section] {
        Some(curve) => End::Curve(Arc::new(curve.clone())),
        None => End::Point(track.at(section, strip, 0.0).0),
    };
    let mut result = Vec::new();
    for i in 0..places.len() - 1 {
        let sections = [i, (i + 1) % stops];
        let mut faces = Vec::new();
        for k in 0..count {
            let ends = sections.map(|section| end(section, k));
            let joint = track.strips[k].joint;
            let joint = if joint == Joint::Corner { joint } else { Joint::Touch };
            let first =
                ends.iter().find_map(|end| if let End::Curve(curve) = end { Some(curve.clone()) } else { None });
            let Some(first) = first else {
                let surface = Surface::Plane { frame: Frame::WORLD };
                let (cuts, levels) = (vec![0.0, 1.0], vec![0.0, 1.0]);
                faces.push(Face {
                    surface,
                    cuts,
                    levels,
                    joint,
                    strip: k,
                    is_empty: true,
                    shape: Shape::Between(ends),
                });
                continue;
            };
            let mut points = Vec::new();
            let mut weights = Vec::new();
            for n in 0..first.points.len() {
                points.extend(ends.iter().map(|end| match end {
                    End::Point(point) => *point,
                    End::Curve(curve) => curve.points[n],
                }));
                if !first.weights.is_empty() {
                    weights.extend([first.weights[n]; 2]);
                }
            }
            let spline = SplineSurface {
                degree_u: first.degree,
                degree_v: 1,
                knots_u: first.knots.clone(),
                knots_v: vec![0.0, 0.0, 1.0, 1.0],
                points,
                weights,
            };
            spline.check().map_err(|why| Error::broken(format!("the skin: {why}")))?;
            let (cuts, levels) = spline.facets(DISTANCE);
            let simple = simple(track, sections, k);
            let (surface, cuts, levels) = match &simple {
                Some(Shape::Flat(_)) if first.degree == 1 => (
                    simple_surface(&Shape::Flat(corners(&ends)), track, sections, k)?.0,
                    vec![0.0, 1.0],
                    vec![0.0, 1.0],
                ),
                Some(shape) => (simple_surface(shape, track, sections, k)?.0, cuts, vec![0.0, 1.0]),
                None => (Surface::Spline(Arc::new(spline)), cuts, levels),
            };
            faces.push(Face { surface, cuts, levels, joint, strip: k, is_empty: false, shape: Shape::Between(ends) });
        }
        let levels = finest(faces.iter().map(|face| face.levels.as_slice()), &[0.0, 1.0]);
        result.push(Band { faces, levels, from: places[i], to: places[i + 1], stops: sections.map(Some) });
    }
    let knots: Vec<Vec<f64>> = curves
        .iter()
        .map(|own| own.iter().flatten().next().map_or(vec![0.0, 1.0], |curve| knots(&curve.knots)))
        .collect();
    same_cuts(&mut result, &knots, track.turn);
    join_planes(&mut result);
    Ok(result)
}

fn corners(ends: &[End; 2]) -> [[Vec3; 2]; 2] {
    [0, 1].map(|end: usize| [ends[end].point(0.0), ends[end].point(1.0)])
}

/// Gives a face the same cuts in all bands, and with a turn also those faces that go on into each other.
fn same_cuts(bands: &mut [Band], knots: &[Vec<f64>], turn: Option<usize>) {
    let count = bands[0].faces.len();
    let mut done = vec![false; count];
    for first in 0..count {
        if done[first] {
            continue;
        }
        let mut orbit = vec![first];
        while let Some(next) = turn.map(|turn| (orbit[orbit.len() - 1] + turn) % count).filter(|&next| next != first) {
            orbit.push(next);
        }
        let all = bands.iter().flat_map(|band| orbit.iter().map(|&k| band.faces[k].cuts.as_slice()));
        let cuts = finest(all, &knots[first]);
        for &k in &orbit {
            done[k] = true;
            bands.iter_mut().for_each(|band| band.faces[k].cuts = cuts.clone());
        }
    }
}

/// Neighbours in one plane get one surface, so that they are one face.
fn join_planes(bands: &mut [Band]) {
    let mut known: Vec<Frame> = Vec::new();
    for face in bands.iter_mut().flat_map(|band| &mut band.faces).filter(|face| !face.is_empty) {
        let Surface::Plane { frame } = face.surface else { continue };
        let ends = [face.cuts[0], face.cuts[face.cuts.len() - 1]];
        let corners: Vec<Vec3> = ends.iter().flat_map(|&u| [face.point(u, 0.0), face.point(u, 1.0)]).collect();
        let same = |other: &&Frame| other.z.dot(frame.z).abs() > 1.0 - 1e-12 && holds(other, &corners);
        if let Some(other) = known.iter().find(same) {
            face.surface = Surface::Plane { frame: *other };
        } else {
            known.push(frame);
        }
    }
}

impl Net {
    fn new(
        track: &Track,
        run: &[usize],
        whole: bool,
        own: Option<Vec<Option<Spline>>>,
        course: &Course,
    ) -> Result<Net> {
        let guide = course.guide;
        let shares: f64 = run.iter().map(|&k| track.strips[k].share).sum();
        let mut ends = vec![0.0];
        for &strip in run {
            ends.push(ends[ends.len() - 1] + track.strips[strip].share / shares);
        }
        ends[run.len()] = 1.0;
        let mut curves = match own {
            Some(curves) => curves,
            None => curves(track, run, whole, &ends, guide.is_some_and(|guide| guide.needs_even(track, run)))?,
        };
        let degree = run.iter().filter_map(|&k| guide.map(|guide| guide.degree(k))).max().unwrap_or(1);
        for curve in curves.iter_mut().flatten().filter(|curve| curve.degree < degree) {
            *curve = curve.raised(degree);
        }
        let fields = match course.ends {
            Some(conditions) => fields(&mut curves, track, run, &ends, conditions)?,
            None => Vec::new(),
        };
        let Some(first) = curves.iter().flatten().next().cloned() else {
            return Err(Error::broken("a skin without an outline"));
        };
        let way = |i: usize| -> Vec<Vec3> {
            let stops = curves.iter().enumerate();
            let point = |(section, curve): (usize, &Option<Spline>)| {
                curve.as_ref().map_or_else(|| track.at(section, run[0], 0.0).0, |curve| curve.points[i])
            };
            stops.map(point).collect()
        };
        let points: Vec<Vec<Vec3>> = (0..first.points.len()).map(way).collect();
        let joint = track.strips[run[0]].joint;
        Ok(Net { joint, run: run.to_vec(), ends, curve: first, points, fields, lines: Vec::new(), shares: Vec::new() })
    }

    /// Makes the lines. `beside` are the points of the lines that go on into these where the outline comes back turned,
    /// as the guide sees them.
    fn run_lines(&mut self, course: &Course, beside: Option<&[Vec<Vec3>; 2]>) {
        let &Course { places, around, guide, ends, .. } = course;
        let last = places.len() - 1;
        for (i, points) in self.points.iter().enumerate() {
            let seen = |(section, &point): (usize, &Vec3)| guide.map_or(point, |guide| guide.seen(section, point));
            let seen: Vec<Vec3> = points.iter().enumerate().map(seen).collect();
            let free = match beside {
                Some([before, behind]) => passing(&seen, places, before[i], behind[i]),
                None => across(&seen, places, around),
            };
            self.lines.push(match ends {
                None => free,
                Some(ends) => {
                    let way = |end: usize| {
                        let section = if end == 0 { 0 } else { last };
                        let field = self.fields.iter().find(|field| field.section == section);
                        let way = match field {
                            Some(field) => Some((field.ways[i], field.bends[i])),
                            None => ends.fixed(end, points, places),
                        }?;
                        Some(guide.map_or(way, |guide| (guide.local_way(section, seen[section], way.0), way.1)))
                    };
                    ends.line(free, places, [way(0), way(1)])
                }
            });
        }
        let first = &self.curve;
        let shares = |(i, points): (usize, &Vec<Vec3>)| {
            let inner = &first.knots[i + 1..=i + first.degree];
            let middle = inner.iter().sum::<f64>() / inner.len() as f64;
            let k = self.ends[1..self.run.len()].partition_point(|&end| end < middle);
            let (from, to) = (self.ends[k], self.ends[k + 1]);
            let parts: Vec<f64> = inner.iter().map(|knot| (knot - from) / (to - from)).collect();
            guide.map_or_else(Vec::new, |guide| guide.shares(self.run[k], &parts, points))
        };
        self.shares = self.points.iter().enumerate().map(shares).collect();
    }

    /// The surface through the lines between the first and the last node, bent by the guide between the sections.
    /// `stops` are the places at which the lines begin new curves.
    fn surface(&self, stops: &[f64], nodes: &[f64], course: &Course) -> Result<SplineSurface> {
        let &Course { places, guide, ends, .. } = course;
        let last = nodes[nodes.len() - 1];
        let side = |v: f64| if v == last { Side::Behind } else { Side::Ahead };
        let bends: Option<Vec<_>> = guide.map(|guide| nodes.iter().map(|&v| guide.bend(places, v, side(v))).collect());
        let is_line = guide.is_none() && places.len() == 2 && ends.is_none();
        let mut points = Vec::new();
        let mut weights = Vec::new();
        let mut knots_v = Vec::new();
        for (i, line) in self.lines.iter().enumerate() {
            let own = &self.points[i];
            let (controls, knots) = match &bends {
                None if is_line => (own.clone(), vec![0.0, 0.0, 1.0, 1.0]),
                None => net(line, stops),
                Some(bends) => {
                    let mut poses = Vec::new();
                    for (&v, bend) in nodes.iter().zip(bends) {
                        let mut pose = bend.bent(between(line, stops, v), &self.shares[i]);
                        if let Some(section) = places.iter().position(|&place| place == v) {
                            pose.0 = own[section % own.len()];
                        }
                        poses.push(pose);
                    }
                    net(&poses, nodes)
                }
            };
            if !self.curve.weights.is_empty() {
                weights.extend(vec![self.curve.weights[i]; controls.len()]);
            }
            points.extend(controls);
            knots_v = knots;
        }
        let degree_v = if is_line { 1 } else { 3 };
        let (degree_u, knots_u) = (self.curve.degree, self.curve.knots.clone());
        let surface = SplineSurface { degree_u, degree_v, knots_u, knots_v, points, weights };
        surface.check().map_err(|why| Error::broken(format!("the skin: {why}")))?;
        Ok(surface)
    }
}
