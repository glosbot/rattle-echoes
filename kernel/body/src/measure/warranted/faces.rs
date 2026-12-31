// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces and whole bodies: the pieces of their borders are put together, and the results compared with the facets.

use super::cell::{Rule, Shell, base_of};
use super::chart::Chart;
use super::number::Mass;
use super::trail::{Piece, Rail, Walker, straight};
use crate::measure::bounds::Bounds;
use crate::{Body, Edge, Face, Shapes, Topology, topology};
use geom::Surface;
use num::{Error, Result, Vec3};
use std::f64::consts::PI;

/// The error of the integral over one piece of a border, as a part of the area of the whole body.
const GOAL: f64 = 1e-13;

/// Coordinates are wrong by this part of them after a few sums.
const DIGITS: f64 = 2e-15;

/// Two ends of edges in one corner of a loop lie no farther apart than this, in mm: the widest gap that files have.
const CORNER: f64 = 0.05;

/// A face whose area is this far, as a part of it, from that of its facets was not understood.
const ALIKE: f64 = 1e-3;

/// Volume, area, centres and moments of a body with a largest error for each.
#[derive(Clone, Debug, PartialEq)]
pub struct Warranted {
    /// What the solid holds. `None` for a surface body.
    pub solid: Option<Mass>,
    /// All its faces together, as a thin skin: `amount` is the area.
    pub skin: Mass,
    /// Each face, in the order of `Topology::faces`. `None` for one so narrow that it may have no area.
    pub faces: Vec<Option<Mass>>,
}

/// Volume, area, centre and moments of inertia, each with a largest error: the true value lies within it.
///
/// The true body is that of the exact surfaces, which end where they cross. An edge between them that is a spline runs
/// within some 1e-6 mm of that place; how far each edge lies from both of its surfaces is measured, and belongs to the
/// error. A free border, and the border of a single face in `faces`, counts as it is stored.
///
/// The integrals over the faces are brought to their borders with Green's theorem and computed with Gauss's rule. Its
/// error comes from how large the function can be beside the real line, so it is a bound and no guess. On flat faces,
/// cylinders, cones, spheres and rings the result is right to 12 digits, with thousands of edges to 9, on spline
/// surfaces to about 8.
///
/// Refused for an empty body and one so small that it may have no size. `broken` where the faces do not fit their edges.
/// A `Missing` one is a face of a ring whose borders wind around both ways at once.
pub fn warranted(shapes: &Shapes, body: &Body) -> Result<Warranted> {
    if body.mesh.triangles.is_empty() {
        return Err(Error::refused("an empty body has no size"));
    }
    warranted_faces(shapes, body, &topology(shapes, body)?)
}

/// As [`warranted`], for whoever has the faces and edges of the body already.
pub fn warranted_faces(shapes: &Shapes, body: &Body, topology: &Topology) -> Result<Warranted> {
    let foreign = || Error::broken("these are the faces of another body");
    let mut bounds = Bounds::NOTHING;
    for &p in &body.mesh.points {
        bounds.add(p);
    }
    let whole: f64 = topology.faces.iter().map(|face| face.area).sum();
    if !(bounds.size().is_finite() && whole > 0.0) {
        return Err(Error::refused("the body has no size"));
    }
    let base = base_of(bounds.min, bounds.max);
    let far = bounds.size().length() / 2.0;
    let work = Work {
        topology,
        base,
        far,
        goal: GOAL * whole,
        blur: DIGITS * (base.length() + far),
        rails: topology.edges.iter().map(|edge| Rail::new(&edge.curve, base)).collect(),
    };
    let mut strips = vec![0.0; topology.edges.len()];
    let mut sum = Shell::default();
    let mut faces = Vec::with_capacity(topology.faces.len());
    for face in &topology.faces {
        let surface = shapes.surfaces.get(face.surface as usize).ok_or_else(foreign)?;
        let (mut shell, own) = work.face(surface, face)?;
        sum.add(&shell, 1.0);
        let mut strip = 0.0;
        for (edge, width) in own {
            strips[edge as usize] += width;
            strip += width;
        }
        shell.blur(strip, far);
        faces.push(shell.area.mass(base).ok());
    }
    for (edge, strip) in topology.edges.iter().zip(&strips) {
        sum.blur(strip * work.lever(shapes, edge), far);
    }
    let solid = if body.solid { Some(sum.volume.mass(base)?) } else { None };
    Ok(Warranted { solid, skin: sum.area.mass(base)?, faces })
}

struct Work<'a> {
    topology: &'a Topology,
    /// The middle of the body, and how far it reaches from there.
    base: Vec3,
    far: f64,
    goal: f64,
    blur: f64,
    rails: Vec<Rail<'a>>,
}

/// The borders of a face in the parameters of its surface.
struct Borders {
    pieces: Vec<Piece>,
    /// For each edge, as often as it is walked, the area of the strip beside it.
    strips: Vec<(u32, f64)>,
    /// How often each loop goes around in both parameters.
    turns: Vec<[i64; 2]>,
}

impl Work<'_> {
    /// The integrals over a face, and the strips beside its edges.
    fn face(&self, surface: &Surface, face: &Face) -> Result<(Shell, Vec<(u32, f64)>)> {
        let poles = self.poles(surface, face);
        let across = Chart::across(surface);
        let mut chart = Chart::new(surface, self.base, across, poles)?;
        let mut borders = self.borders(&chart, face)?;
        if borders.turns.iter().any(|turns| turns[1] != 0) {
            // The borders go around the tube: then the integral is taken across, from one to the other.
            chart = Chart::new(surface, self.base, !across, poles)?;
            borders = self.borders(&chart, face)?;
            if borders.turns.iter().any(|turns| turns[1] != 0) {
                return Err(Error::missing("the size of a face that winds around a ring both ways", "measure"));
            }
        }
        let start = self.start(&chart, &borders);
        let rule = Rule::new(&chart, start, self.goal, self.blur);
        let mut sum = Shell::default();
        for Piece { ways: [first, second] } in &borders.pieces {
            rule.add(first, second, &mut sum);
        }
        // Green's theorem: with the face on the left of its borders, seen from the side to which the normal of the two
        // parameters points, the integral over it is minus that along the borders. The volume is counted along the normal
        // that points out of the body, and turns its sign once more.
        let hand = if face.reversed { -chart.hand() } else { chart.hand() };
        let mut shell = Shell::default();
        shell.area.add(&sum.area, -hand);
        shell.volume.add(&sum.volume, -1.0);
        if let Some([low, high]) = chart.whole() {
            self.fill(&chart, [low, high], hand, face, &mut shell);
        }
        // The facets are a second way to the same area.
        let strip: f64 = borders.strips.iter().map(|strip| strip.1).sum();
        if (shell.area.amount - face.area).abs() > ALIKE * face.area + strip + shell.area.off[0] + 1e-9 {
            return Err(Error::broken(format!(
                "a face has {} mm² by its borders and {} mm² by its facets",
                shell.area.amount, face.area
            )));
        }
        Ok((shell, borders.strips))
    }

    /// On a surface that goes around, borders do not tell whether a face lies on their one side or on the other, or
    /// covers all of it: that is a whole surface more or less, and the facets know.
    fn fill(&self, chart: &Chart, [low, high]: [f64; 2], hand: f64, face: &Face, shell: &mut Shell) {
        let Some(period) = chart.periods()[0] else { return };
        let from = if chart.is_spline() { chart.edges(0, 0)[0] } else { 0.0 };
        let rule = Rule::new(chart, low, self.goal, self.blur);
        let mut whole = Shell::default();
        let missing = face.area - shell.area.amount;
        if missing.abs() <= ALIKE * face.area {
            return;
        }
        for Piece { ways: [first, second] } in straight(chart, [from, high], [from + period, high]) {
            rule.add(&first, &second, &mut whole);
        }
        let count = (missing / whole.area.amount).round();
        if count != 0.0 && count.is_finite() {
            shell.area.add(&whole.area, count);
            shell.volume.add(&whole.volume, count * hand);
        }
    }

    /// Where the second parameter starts.
    fn start(&self, chart: &Chart, borders: &Borders) -> f64 {
        if let Some(start) = chart.start() {
            // Where the borders go around as often one way as the other, any start does. One in their middle leaves
            // less to be counted and taken away again.
            let around: i64 = borders.turns.iter().map(|turns| turns[0]).sum();
            if chart.is_spline() && around == 0 && !borders.pieces.is_empty() {
                let mut steps: Vec<i64> =
                    borders.pieces.iter().map(|piece| chart.step(1, piece.ways[1].middle())).collect();
                steps.sort_unstable();
                return chart.edges(1, steps[steps.len() / 2])[0];
            }
            return start;
        }
        if let Some(tip) = chart.tip() {
            let is_there = |piece: &Piece| {
                let near = |t: f64| (piece.ways[1].at(t) - tip).abs() <= 1e-6 * self.far;
                near(-1.0) || near(1.0)
            };
            let turns: i64 = borders.turns.iter().map(|turns| turns[0]).sum();
            if turns != 0 || borders.pieces.is_empty() || borders.pieces.iter().any(is_there) {
                return tip;
            }
        }
        chart.foot(&chart.ground(), self.base)[1]
    }

    fn borders(&self, chart: &Chart, face: &Face) -> Result<Borders> {
        let mut walker = Walker { chart, ground: chart.ground(), base: self.base, last: None };
        let mut borders = Borders { pieces: Vec::new(), strips: Vec::new(), turns: Vec::new() };
        let periods = chart.periods();
        for border in &face.loops {
            walker.last = None;
            let mut first: Option<[f64; 2]> = None;
            for &(edge, against) in &border.edges {
                let rail = self.rails.get(edge as usize);
                let rail = rail.ok_or_else(|| Error::broken("these are the faces of another body"))?;
                let before = walker.last;
                let trail = walker.walk(rail, against)?;
                let Some(piece) = trail.pieces.first() else { continue };
                let begin = piece.ways.map(|way| way.at(-1.0));
                // Two edges end in one corner. There the parameters differ by the last digits, or by any angle in a pole.
                if let Some(before) = before {
                    self.close(chart, before, begin, &mut borders)?;
                }
                first = first.or(Some(begin));
                borders.strips.push((edge, trail.strip));
                borders.pieces.extend(trail.pieces);
            }
            if let (Some(first), Some(last)) = (first, walker.last) {
                let turns = [0, 1].map(|way| periods[way].map_or(0.0, |p| ((last[way] - first[way]) / p).round()));
                let end = [0, 1].map(|way| first[way] + turns[way] * periods[way].unwrap_or(0.0));
                self.close(chart, last, end, &mut borders)?;
                borders.turns.push(turns.map(|turns| turns as i64));
            }
        }
        Ok(borders)
    }

    /// Joins two ends that belong to one corner.
    fn close(&self, chart: &Chart, from: [f64; 2], to: [f64; 2], borders: &mut Borders) -> Result<()> {
        if from[0] == to[0] {
            return Ok(());
        }
        let place = |[a, b]: [f64; 2]| {
            let cell = super::chart::Cell([chart.step(0, a), chart.step(1, b)]);
            chart.at(cell, a, b).0
        };
        let gap = (place(from) - place(to)).length();
        if gap > CORNER {
            return Err(Error::broken(format!("the edges of a face leave a gap of {gap} mm in a corner")));
        }
        borders.pieces.extend(straight(chart, from, to));
        if let Some(last) = borders.strips.last_mut() {
            last.1 += gap * gap;
        }
        Ok(())
    }

    /// The axis for the poles of a sphere that lies farthest from the borders of the face: beside a pole the angles
    /// around it change without end.
    fn poles(&self, surface: &Surface, face: &Face) -> Option<Vec3> {
        let Surface::Sphere { frame, .. } = surface else { return None };
        let mut places = Vec::new();
        for (edge, _) in face.loops.iter().flat_map(|border| &border.edges) {
            let Some(rail) = self.rails.get(*edge as usize) else { continue };
            for step in rail.steps(false) {
                for i in 0..8 {
                    let t = step[0] + (step[1] - step[0]) * f64::from(i) / 8.0;
                    places.extend((rail.at(step, t) + self.base - frame.origin).unit());
                }
            }
        }
        // The fewer directions are alike, the better: those of a spiral from the pole to the equator (Fibonacci's).
        const WAYS: u32 = 60;
        let golden = PI * (3.0 - 5f64.sqrt());
        let ways = (0..WAYS).map(|i| {
            let z = 1.0 - (f64::from(i) + 0.5) / f64::from(WAYS);
            let (sin, cos) = (golden * f64::from(i)).sin_cos();
            let out = (1.0 - z * z).sqrt();
            Vec3::new(out * cos, out * sin, z)
        });
        // The frame of the surface first, so that a whole sphere keeps its own.
        let nearest = |way: Vec3| places.iter().fold(0.0f64, |most, place| most.max(place.dot(way).abs()));
        [frame.z, frame.x, frame.y].into_iter().chain(ways).min_by(|a, b| nearest(*a).total_cmp(&nearest(*b)))
    }

    /// How much more than its own width a strip beside an edge can count in the whole body.
    ///
    /// When both surfaces are known to a distance g from the edge, they cross within g / sin(angle) of it. What one face
    /// gains there the other loses, but for the angle between them: that leaves g / cos(angle / 2) for the volume, and
    /// g tan(angle / 2) for the area.
    fn lever(&self, shapes: &Shapes, edge: &Edge) -> f64 {
        let [a, b] = edge.faces[..] else { return 1.0 };
        let surface = |face: u32| {
            let face = self.topology.faces.get(face as usize)?;
            let surface = shapes.surfaces.get(face.surface as usize)?;
            Some((crate::measure::ground::Ground::new(surface), if face.reversed { -1.0 } else { 1.0 }))
        };
        let (Some((one, side_one)), Some((two, side_two))) = (surface(a), surface(b)) else { return f64::INFINITY };
        let mut least = 1.0f64;
        for i in 0..=8 {
            let t = edge.curve.start + (edge.curve.end - edge.curve.start) * f64::from(i) / 8.0;
            let p = edge.curve.curve.point(t);
            let normals = (one.normal(&one.nearest(p)), two.normal(&two.nearest(p)));
            if let (Some(m), Some(n)) = normals {
                least = least.min(m.dot(n) * side_one * side_two);
            }
        }
        // The cosine of half the angle.
        let half = ((1.0 + least) / 2.0).max(1e-12).sqrt();
        1.0 + 2.0 / half
    }
}
