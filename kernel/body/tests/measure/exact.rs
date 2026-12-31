// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Areas, volumes and centres from the surfaces and the edges alone: sums along the borders of the faces (Green). No
//! triangle has a part in them, so they are a check of what `body` makes out of the triangles.

use body::{Edge, Loop, Shapes, Topology};
use geom::{Curve, Finder, Foot, Frame, Segment, SplineSurface, Surface};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, Debug)]
pub struct Exact {
    /// 0 for a face by itself.
    pub volume: f64,
    pub area: f64,
    /// Of the volume; for a face, of the area.
    pub centre: Vec3,
}

/// The area, the place times the area, and what the piece adds to the volume and the place times the volume.
type Sums = [f64; 8];

/// Gauss's rule with eight places between -1 and 1: right for polynomials up to degree 15.
const PLACES: [(f64, f64); 4] = [
    (0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (0.796_666_477_413_626_7, 0.222_381_034_453_374_5),
    (0.960_289_856_497_536_3, 0.101_228_536_290_376_3),
];

/// Places and weights between two parameters, in pieces that do not reach across `stops` and are not too long.
fn places(from: f64, to: f64, stops: &[f64], longest: f64) -> Vec<(f64, f64)> {
    let (low, high) = (from.min(to), from.max(to));
    let mut ends = vec![low];
    ends.extend(stops.iter().copied().filter(|&stop| stop > low && stop < high));
    ends.push(high);
    ends.dedup();
    let mut result = Vec::new();
    for pair in ends.windows(2) {
        let count = ((pair[1] - pair[0]) / longest).ceil().max(1.0);
        let half = (pair[1] - pair[0]) / count / 2.0;
        for i in 0..count as usize {
            let middle = pair[0] + half * (2 * i + 1) as f64;
            result.extend(
                PLACES.iter().flat_map(|&(x, w)| [(middle - half * x, w * half), (middle + half * x, w * half)]),
            );
        }
    }
    if from > to {
        result.iter_mut().for_each(|place| place.1 = -place.1);
    }
    result
}

/// One of the two parameters of a surface.
#[derive(Default)]
struct Way {
    /// From where on the inner sums count.
    start: f64,
    period: Option<f64>,
    stops: Vec<f64>,
    longest: f64,
}

struct Ground<'a> {
    surface: Surface,
    finder: Option<(&'a SplineSurface, Finder<'a>)>,
    ways: [Way; 2],
}

impl Ground<'_> {
    fn new(surface: &Surface) -> Ground<'_> {
        let open = |start: f64| Way { start, longest: f64::INFINITY, ..Way::default() };
        let round = |start: f64| Way { start, longest: 0.6, period: Some(TAU), ..Way::default() };
        let ways = match surface {
            Surface::Plane { .. } => [open(0.0), open(0.0)],
            Surface::Cylinder { .. } => [round(0.0), open(0.0)],
            Surface::Cone { radius, half_angle, .. } => [round(0.0), open(-radius / half_angle.tan())],
            Surface::Sphere { .. } => [round(0.0), Way { period: None, ..round(-FRAC_PI_2) }],
            Surface::Torus { .. } => [round(0.0), round(0.0)],
            Surface::Spline(spline) => {
                let way = |(first, last): (f64, f64), closed: bool, knots: &[f64]| Way {
                    start: first,
                    period: closed.then_some(last - first),
                    stops: knots.to_vec(),
                    longest: (last - first) / 8.0,
                };
                [
                    way(spline.domain_u(), spline.is_closed_u(), &spline.knots_u),
                    way(spline.domain_v(), spline.is_closed_v(), &spline.knots_v),
                ]
            }
        };
        let finder = if let Surface::Spline(spline) = surface { Some((&**spline, spline.finder())) } else { None };
        Ground { surface: surface.clone(), finder, ways }
    }

    /// Turns a sphere so that its poles are far from these places on the edges. It stays the same surface.
    fn turn_from(&mut self, places: &[Vec3]) {
        let Surface::Sphere { frame, .. } = &mut self.surface else { return };
        let middle = frame.origin;
        let near = |axis: Vec3| places.iter().map(|&p| (p - middle).dot(axis).abs()).fold(0.0, f64::max);
        let steps = (0..200).map(|i| (1.0 - (f64::from(i) + 0.5) / 200.0, f64::from(i) * 2.4));
        let axes = steps.map(|(z, a)| Vec3::new(a.cos() * (1.0 - z * z).sqrt(), a.sin() * (1.0 - z * z).sqrt(), z));
        let best = axes.min_by(|&a, &b| near(a).total_cmp(&near(b))).unwrap();
        *frame = Frame::around(middle, best).unwrap();
    }

    fn nearest(&self, p: Vec3, last: Option<[f64; 2]>) -> Foot {
        let Some((spline, finder)) = &self.finder else { return self.surface.nearest(p) };
        let near = last.map(|[u, v]| spline.nearest_from(p, u, v)).filter(|foot| foot.distance.abs() < 1e-5);
        near.unwrap_or_else(|| finder.nearest(p))
    }

    /// What a piece of the surface adds, for each unit of u and v.
    fn density(&self, u: f64, v: f64, base: Vec3) -> Sums {
        let d = self.surface.derivatives(u, v);
        let (n, p) = (d.u.cross(d.v), d.point - base);
        let size = n.length();
        let part = |p: f64, n: f64| p * p * n / 2.0;
        [size, p.x * size, p.y * size, p.z * size, p.dot(n) / 3.0, part(p.x, n.x), part(p.y, n.y), part(p.z, n.z)]
    }

    /// The whole surface, if it has no border. A face without loops covers it to its ends, which are poles then.
    fn whole(&self, base: Vec3, bare: bool) -> Option<Sums> {
        let ends = match &self.surface {
            Surface::Sphere { .. } => [(0.0, TAU), (-FRAC_PI_2, FRAC_PI_2)],
            Surface::Spline(spline) if bare => [spline.domain_u(), spline.domain_v()],
            _ => [&self.ways[0], &self.ways[1]].map(|way| (way.start, way.start + way.period.unwrap_or(f64::NAN))),
        };
        if ends.iter().any(|end| end.1.is_nan()) {
            return None;
        }
        let [us, vs] = [0, 1].map(|i| places(ends[i].0, ends[i].1, &self.ways[i].stops, self.ways[i].longest));
        let mut sums = [0.0; 8];
        for &(u, part) in &us {
            for &(v, own) in &vs {
                add(&mut sums, self.density(u, v, base), part * own);
            }
        }
        Some(sums)
    }

    /// The sums over a face, along its loops: the inner ones across the border, from a fixed parameter on. `None` when
    /// a loop leads around that way.
    fn face(&self, loops: &[Loop], edges: &[Edge], base: Vec3, inner: usize) -> Option<Sums> {
        let across = &self.ways[inner];
        let mut sums = [0.0; 8];
        for own in loops {
            let (mut last, mut height, mut turn) = (None, None, 0.0);
            for (segment, back) in closed(own, edges) {
                let (stops, longest) = match &segment.curve {
                    // A line of a surface can be one long piece
                    Curve::Spline(spline) => (&spline.knots[..], (segment.end - segment.start).abs() / 16.0),
                    Curve::Line { .. } => (&[][..], f64::INFINITY),
                    _ => (&[][..], 0.5),
                };
                let (from, to) = if back { (segment.end, segment.start) } else { (segment.start, segment.end) };
                let mut along = places(from, to, stops, longest);
                // In walking order.
                along.sort_by(|a, b| if back { b.0.total_cmp(&a.0) } else { a.0.total_cmp(&b.0) });
                for (t, weight) in along {
                    let [p, way, ..] = segment.curve.derivatives(t);
                    let foot = self.nearest(p, last);
                    last = Some([foot.u, foot.v]);
                    let d = self.surface.derivatives(foot.u, foot.v);
                    let (uu, uv, vv) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v));
                    let (a, b, square) = (way.dot(d.u), way.dot(d.v), uu * vv - uv * uv);
                    let steps = [(a * vv - b * uv) / square * weight, (b * uu - a * uv) / square * weight];
                    turn += steps[inner];
                    let mut place = [foot.u, foot.v];
                    if let (Some(period), Some(height)) = (across.period, height) {
                        let far: f64 = place[inner] - height;
                        place[inner] -= (far / period).round() * period;
                    }
                    height = Some(place[inner]);
                    // Around the left side of the border u grows forwards while v grows upwards.
                    let step = if inner == 1 { -steps[0] } else { steps[1] };
                    for (s, part) in
                        places(across.start, place[inner], &self.repeated(inner, place[inner]), across.longest)
                    {
                        place[inner] = s;
                        add(&mut sums, self.density(place[0], place[1], base), part * step);
                    }
                }
            }
            if across.period.is_some_and(|period| turn.abs() > 0.5 * period) {
                return None;
            }
        }
        Some(sums)
    }

    /// The stops of a way, also behind the seam of a closed surface.
    fn repeated(&self, inner: usize, height: f64) -> Vec<f64> {
        let way = &self.ways[inner];
        let Some(period) = way.period else { return way.stops.clone() };
        let first = ((height.min(way.start) - way.start) / period).floor() as i32;
        let last = ((height.max(way.start) - way.start) / period).floor() as i32;
        (first..=last).flat_map(|k| way.stops.iter().map(move |stop| stop + f64::from(k) * period)).collect()
    }
}

/// The curves along a loop. Where three surfaces hardly meet in one place, the edges end a little beside each other.
/// Short lines close such gaps.
fn closed(own: &Loop, edges: &[Edge]) -> Vec<(Segment, bool)> {
    let ends = |(edge, back): (u32, bool)| {
        let Segment { curve, start, end } = &edges[edge as usize].curve;
        if back { [end, start].map(|&t| curve.point(t)) } else { [start, end].map(|&t| curve.point(t)) }
    };
    let mut result = Vec::new();
    for (i, &(edge, back)) in own.edges.iter().enumerate() {
        result.push((edges[edge as usize].curve.clone(), back));
        let (from, to) = (ends((edge, back))[1], ends(own.edges[(i + 1) % own.edges.len()])[0]);
        let gap = to - from;
        if gap.length() > 1e-9 {
            let curve = Curve::Line { origin: from, direction: gap / gap.length() };
            result.push((Segment { curve, start: 0.0, end: gap.length() }, false));
        }
    }
    result
}

fn add(sums: &mut Sums, more: Sums, part: f64) {
    sums.iter_mut().zip(more).for_each(|(sum, more)| *sum += more * part);
}

/// The sums over a face; the volume counts as positive when it lies behind the outside.
fn face_sums(shapes: &Shapes, t: &Topology, face: usize, base: Vec3) -> Option<Sums> {
    let face = &t.faces[face];
    let mut ground = Ground::new(&shapes.surfaces[face.surface as usize]);
    let edges = face.loops.iter().flat_map(|own| &own.edges).map(|&(edge, _)| &t.edges[edge as usize].curve);
    let along = |edge: &Segment| (0..32).map(|i| edge.start + (edge.end - edge.start) * f64::from(i) / 32.0).collect();
    let places = edges.flat_map(|edge| {
        let along: Vec<f64> = along(edge);
        along.into_iter().map(|t| edge.curve.point(t))
    });
    ground.turn_from(&places.collect::<Vec<_>>());
    let mut sums =
        ground.face(&face.loops, &t.edges, base, 1).or_else(|| ground.face(&face.loops, &t.edges, base, 0))?;
    // Seen from outside the face lies on the left of its loops. Where that is the back of the surface, u and v turn the
    // other way round.
    if face.reversed {
        sums.iter_mut().for_each(|sum| *sum = -*sum);
    }
    // On a closed surface the loops do not tell what is counted from where: whole surfaces may be missing.
    let bare = face.loops.is_empty();
    if let Some(whole) = ground.whole(base, bare) {
        let missing = if bare { 1.0 } else { (-sums[0] / whole[0] - 1e-9).ceil() };
        add(&mut sums, whole, missing);
    }
    if face.reversed {
        sums[4..].iter_mut().for_each(|sum| *sum = -*sum);
    }
    Some(sums)
}

/// The area and centre of a face. `None` where its loops lead around the surface both ways.
pub fn exact_face(shapes: &Shapes, t: &Topology, face: usize) -> Option<Exact> {
    let base = t.faces[face].centre;
    let sums = face_sums(shapes, t, face, base)?;
    Some(Exact { volume: 0.0, area: sums[0], centre: base + Vec3::new(sums[1], sums[2], sums[3]) / sums[0] })
}

/// The volume, area and centre of a solid.
pub fn exact_solid(shapes: &Shapes, t: &Topology) -> Option<Exact> {
    let base = t.faces[0].centre;
    let mut all = [0.0; 8];
    for face in 0..t.faces.len() {
        add(&mut all, face_sums(shapes, t, face, base)?, 1.0);
    }
    Some(Exact { volume: all[4], area: all[0], centre: base + Vec3::new(all[5], all[6], all[7]) / all[4] })
}
