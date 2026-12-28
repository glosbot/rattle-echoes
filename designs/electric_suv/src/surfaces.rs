// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! How smooth the painted surfaces are, measured on the finished solids and not on the formulas they were made with.
//!
//! A panel consists of several spline surfaces. Along every edge between two of them that is not a corner of the panel,
//! this module measures the gap, the angle between their directions, and how much each bends across the edge. Between
//! two neighbouring panels it measures the same in the middle of the gap, as far as both would go on.

use crate::fairness::{self, Run, follow};
use crate::kit::{Car, Tag};
use crate::looks::Look;
use crate::plan::GAP;
use echoes_kernel::{
    Body, Error, Result, Shapes, Vec3,
    curve::Segment,
    surface::{Derivatives, Surface},
    topology,
};
use std::fmt::Write;

/// Two pieces of a panel may lie so far apart, in millimetres.
pub const APART: f64 = 0.01;
/// Their directions may differ by so much inside of a panel, in degrees.
pub const TURN: f64 = 0.1;
/// And so much from one panel to the next.
pub const TURN_OVER_GAP: f64 = 0.3;
/// The bends on both sides may differ by this part of the larger one,
pub const BEND: f64 = 0.1;
/// or by this much, in 1/mm.
pub const BEND_LEAST: f64 = 1.0 / 20_000.0;
/// Where two surfaces meet at more than this angle, the edge is one that the design wants.
const CORNER: f64 = 25.0;

/// The panels that go on in each other over a gap. Along the line around the car the bonnet and the wing meet at an
/// edge that is wanted, so this pair is not among them.
const NEIGHBOURS: [(&str, &str); 9] = [
    ("front wing", "front door skin"),
    ("front door skin", "rear door skin"),
    ("rear door skin", "quarter panel"),
    ("bonnet", "front door skin"),
    ("front bumper", "front wing"),
    ("rear bumper", "quarter panel"),
    ("quarter panel", "tailgate upper skin"),
    ("quarter panel", "tailgate lower skin"),
    ("charge door", "front wing"),
];

/// A surface beside a place: its direction there, how far the place is outside of it, and how it bends.
pub(crate) struct Beside {
    normal: Vec3,
    height: f64,
    at: Derivatives,
}

impl Beside {
    /// How the surface moves along its u and its v for a step in space.
    fn step(&self, way: Vec3) -> (f64, f64) {
        let (u, v) = (self.at.u, self.at.v);
        let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
        let (a, b) = (way.dot(u), way.dot(v));
        let size = uu * vv - uv * uv;
        ((a * vv - b * uv) / size, (b * uu - a * uv) / size)
    }

    /// The bend along a direction of length 1 on the surface, in 1/mm.
    fn bend(&self, way: Vec3) -> f64 {
        let (u, v) = self.step(way);
        self.normal.dot(self.at.uu * (u * u) + self.at.uv * (2.0 * u * v) + self.at.vv * (v * v))
    }

    /// The bend of the line in which a plane cuts the surface, seen in that plane, or nothing where the plane only grazes
    /// the surface. It is negative where the surface is round and positive where it is hollow.
    pub(crate) fn cut_bend(&self, plane: Vec3) -> Option<f64> {
        let along = plane.cross(self.normal);
        // The surface bends as much along the cut, but it leans against the plane, and so the cut bends more
        let upright = along.length();
        (upright > 0.5).then(|| self.bend(along / upright) / upright)
    }

    /// The surface as it would go on as far as a place beside its border.
    pub(crate) fn see(surface: &Surface, reversed: bool, place: Vec3) -> Option<Beside> {
        let foot = surface.nearest(place);
        let at = surface.derivatives(foot.u, foot.v);
        let hand = if reversed { -1.0 } else { 1.0 };
        let across = at.u.cross(at.v);
        let normal = across.unit()? * hand;
        let mut found = Beside { normal, height: 0.0, at };
        let way = place - at.point;
        let aside = way - normal * way.dot(normal);
        let mut bent = 0.0;
        if aside.length() > 1e-9 {
            let (u, v) = found.step(aside);
            let turned = (at.uu * u + at.uv * v).cross(at.v) + at.u.cross(at.uv * u + at.vv * v);
            let turned = turned * (hand / across.length());
            bent = 0.5 * found.bend(aside);
            found.normal = (normal + turned - normal * turned.dot(normal)).unit()?;
        }
        found.height = way.dot(normal) - bent;
        Some(found)
    }
}

/// What was measured at one place between two surfaces.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    /// Where on the car.
    pub at: Vec3,
    /// From one surface to the other, in millimetres.
    pub apart: f64,
    /// Between their directions, in degrees.
    pub turn: f64,
    /// How much each of them bends across the seam, in 1/mm.
    pub bends: (f64, f64),
    /// How far apart their bends along the seam are, in 1/mm.
    pub along: f64,
}

impl Spot {
    /// How far the two bends are apart, as a part of what is allowed: up to 1 they agree.
    pub fn bend_share(&self) -> f64 {
        let (a, b) = self.bends;
        (a - b).abs() / BEND_LEAST.max(BEND * a.abs().max(b.abs()))
    }
}

/// Where one of two neighbours bends so much more than the other, in 1/mm, its own round edge begins: there it ends, and
/// the other one goes on alone.
const ROUND_EDGE: f64 = 1.0 / 150.0;

/// All places of one panel, or of one pair of neighbours.
#[derive(Clone, Debug)]
pub struct Seams {
    /// The panel, or both.
    pub name: String,
    /// The places.
    pub spots: Vec<Spot>,
    /// Between two panels: the places on the round edge of one of them, where the other goes on alone. They are named
    /// in the report, but no aim holds for them.
    pub edges: Vec<Spot>,
    /// Between two panels, and not inside of one.
    pub over_gap: bool,
}

impl Seams {
    /// The place where a number is largest.
    pub fn worst(&self, of: impl Fn(&Spot) -> f64) -> Option<&Spot> {
        self.spots.iter().max_by(|a, b| of(a).total_cmp(&of(b)))
    }

    /// The largest value of a number.
    pub fn most(&self, of: impl Fn(&Spot) -> f64) -> f64 {
        self.spots.iter().map(of).fold(0.0, f64::max)
    }
}

/// A face on the outside of a panel.
pub(crate) struct Face {
    pub(crate) surface: Surface,
    pub(crate) reversed: bool,
    /// The points of its triangles, where they are on the car.
    points: Vec<Vec3>,
}

/// A triangle on the outside of a panel: its corners, their numbers, and the number of its face.
pub(crate) struct Piece {
    pub(crate) points: [Vec3; 3],
    pub(crate) corners: [u32; 3],
    pub(crate) face: usize,
}

/// A painted panel: its outer faces, and the places along their edges.
pub(crate) struct Panel {
    pub(crate) name: &'static str,
    left: bool,
    painted: bool,
    pub(crate) faces: Vec<Face>,
    seams: Vec<Spot>,
    /// Places on its border, each with the number of the face that ends there.
    border: Vec<(Vec3, usize)>,
    /// The border itself, in short straight pieces.
    rim: Vec<(Vec3, Vec3)>,
    /// The triangles of the outer faces.
    pub(crate) skin: Vec<Piece>,
}

/// So many places along each edge are measured, and on a long one at least one every `STEP` millimetres.
const PLACES: usize = 5;
const STEP: f64 = 25.0;
/// Into how many straight pieces such a step is divided where the width of a gap is measured: with one, the gap around a
/// tight corner would seem a millimetre too narrow.
const FINER: usize = 5;

fn panel(shapes: &Shapes, body: &Body, tag: Tag, at: Vec3, left: bool) -> Result<Panel> {
    let (name, painted) = (tag.name, is_painted(tag));
    let all = topology(shapes, body)?;
    let mut numbers = vec![None; all.faces.len()];
    let (faces, seams, border, rim, skin) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut found = Panel { name, left, painted, faces, seams, border, rim, skin };
    for (i, face) in all.faces.iter().enumerate() {
        let surface = &shapes.surfaces[face.surface as usize];
        if !matches!(surface, Surface::Spline(_)) {
            continue;
        }
        let corners = face.triangles.iter().flat_map(|t| body.mesh.triangles[*t as usize]);
        let mut corners: Vec<u32> = corners.collect();
        corners.sort_unstable();
        corners.dedup();
        let points: Vec<Vec3> = corners.iter().map(|corner| body.mesh.points[*corner as usize]).collect();
        // The outer faces look away from the middle of the car
        let Some(seen) = Beside::see(surface, face.reversed, points[points.len() / 2]) else { continue };
        let place = points[points.len() / 2] + at;
        let inside = Vec3::new(place.x.clamp(300.0, 3_300.0), 0.0, place.z.clamp(700.0, 1_000.0));
        if seen.normal.dot((place - inside).unit().unwrap_or(Vec3::Z)) < 0.15 {
            continue;
        }
        numbers[i] = Some(found.faces.len());
        let triangles = face.triangles.iter().map(|t| body.mesh.triangles[*t as usize]);
        let points_of = |corners: [u32; 3]| corners.map(|corner| body.mesh.points[corner as usize] + at);
        let face_number = found.faces.len();
        found.skin.extend(triangles.map(|corners| Piece { points: points_of(corners), corners, face: face_number }));
        found.faces.push(Face { surface: surface.clone(), reversed: face.reversed, points });
    }
    for edge in &all.edges {
        let sides: Vec<usize> = edge.faces.iter().filter_map(|face| numbers[*face as usize]).collect();
        let count = PLACES.max((edge.length / STEP) as usize);
        let point = |i: usize| {
            let Segment { curve, start, end } = &edge.curve;
            curve.point(start + (end - start) * i as f64 / (count * FINER) as f64)
        };
        let pieces = |k: usize| (k * FINER..(k + 1) * FINER).map(|i| (point(i), point(i + 1)));
        for k in 0..count {
            let t = edge.curve.start + (edge.curve.end - edge.curve.start) * (k as f64 + 0.5) / count as f64;
            let place = edge.curve.curve.point(t);
            let along = edge.curve.curve.derivatives(t)[1].unit();
            let pair = if sides.len() == 2 { Some((sides[0], sides[1])) } else { None };
            let (Some(along), Some((one, two))) = (along, pair) else {
                found.border.extend(sides.iter().map(|face| (place, *face)));
                if !sides.is_empty() {
                    found.rim.extend(pieces(k));
                }
                continue;
            };
            let see = |face: usize| Beside::see(&found.faces[face].surface, found.faces[face].reversed, place);
            let (Some(a), Some(b)) = (see(one), see(two)) else { continue };
            let spot = spot(&a, &b, place + at, along);
            if spot.turn < CORNER {
                found.seams.push(spot);
            } else {
                found.border.extend([(place, one), (place, two)]);
                found.rim.extend(pieces(k));
            }
        }
    }
    for face in &mut found.faces {
        face.points.iter_mut().for_each(|p| *p = *p + at);
    }
    found.border.iter_mut().for_each(|(p, _)| *p = *p + at);
    found.rim.iter_mut().for_each(|(p, q)| (*p, *q) = (*p + at, *q + at));
    // The surfaces stay where the body is, so the places on the border are brought back to it later
    found.faces.iter_mut().for_each(|face| face.surface = shifted(&face.surface, at));
    Ok(found)
}

/// A spline surface at another place.
fn shifted(surface: &Surface, by: Vec3) -> Surface {
    match surface {
        Surface::Spline(spline) => {
            let mut spline = spline.as_ref().clone();
            spline.points.iter_mut().for_each(|p| *p = *p + by);
            Surface::Spline(std::sync::Arc::new(spline))
        }
        other => other.clone(),
    }
}

/// Two surfaces compared at a place, across a seam that runs `along`.
fn spot(a: &Beside, b: &Beside, at: Vec3, along: Vec3) -> Spot {
    let turn = a.normal.cross(b.normal).length().atan2(a.normal.dot(b.normal)).to_degrees();
    let across = |side: &Beside| side.normal.cross(along).unit().map_or(0.0, |way| side.bend(way));
    let along = (a.bend(along) - b.bend(along)).abs();
    Spot { at, apart: (a.height - b.height).abs(), turn, bends: (across(a), across(b)), along }
}

/// What lies between two panels: for each place on the border of the first one, the nearest one of the second.
fn between(one: &Panel, two: &Panel) -> Vec<Spot> {
    let mut found = Vec::new();
    for (place, number) in &one.border {
        let near = two.faces.iter().enumerate().flat_map(|(i, face)| face.points.iter().map(move |p| (i, *p)));
        let Some((other, point)) = near.min_by(|a, b| (a.1 - *place).length().total_cmp(&(b.1 - *place).length()))
        else {
            continue;
        };
        let way = point - *place;
        if way.length() > 1.6 * GAP || way.length() < 0.5 * GAP {
            continue;
        }
        let middle = (*place + point) / 2.0;
        let see = |face: &Face| Beside::see(&face.surface, face.reversed, middle);
        let (Some(a), Some(b)) = (see(&one.faces[*number]), see(&two.faces[other])) else { continue };
        // A place on an edge that is turned in is not one where the panels go on in each other
        if a.normal.dot(way).abs() > 0.5 * way.length() {
            continue;
        }
        let along = way.cross(a.normal).unit().unwrap_or(Vec3::Z);
        found.push(spot(&a, &b, middle, along));
    }
    found
}

/// How wide a seam is, square to it, at its narrowest and at its widest place.
#[derive(Clone, Debug)]
pub struct Width {
    /// Both panels.
    pub name: String,
    /// The least width in millimetres, and where.
    pub least: (f64, Vec3),
    /// The largest one.
    pub most: (f64, Vec3),
}

/// The seams whose width is measured.
const SEAMS: [(&str, &str); 15] = [
    ("bonnet", "front wing"),
    ("bonnet", "front door skin"),
    ("bonnet", "windscreen pillar cover"),
    ("front wing", "front door skin"),
    ("front wing", "charge door"),
    ("front bumper", "front wing"),
    ("front door skin", "rear door skin"),
    ("rear door skin", "quarter panel"),
    ("front door skin", "windscreen pillar cover"),
    ("front door window", "windscreen pillar cover"),
    ("roof", "front door window"),
    ("roof", "windscreen pillar cover"),
    ("rear bumper", "quarter panel"),
    ("quarter panel", "tailgate upper skin"),
    ("quarter panel", "tailgate lower skin"),
];

/// The way from a place to the nearest one inside of a triangle, or nothing where that lies beyond its sides.
fn way_to(place: Vec3, [a, b, c]: [Vec3; 3]) -> Option<Vec3> {
    let normal = (b - a).cross(c - a).unit()?;
    let foot = place - normal * (place - a).dot(normal);
    let inside = [(a, b), (b, c), (c, a)].iter().all(|(p, q)| (*q - *p).cross(foot - *p).dot(normal) >= 0.0);
    inside.then(|| foot - place)
}

/// The width of the seam between two panels, from the edge of the first to the edge of the second, or to its face where
/// that goes on below the edge of the first. A place counts where the way to the other panel is square to the borders of
/// both: at a corner, where another seam begins, it is not.
fn width(one: &Panel, two: &Panel) -> Option<Width> {
    let square =
        |way: Vec3, (p, q): (Vec3, Vec3)| way.dot((q - p).unit().unwrap_or(Vec3::Z)).abs() < 0.2 * way.length();
    let nearest = |place: Vec3, (p, q): (Vec3, Vec3)| {
        let along = q - p;
        p + along * ((place - p).dot(along) / along.dot(along).max(1e-12)).clamp(0.0, 1.0) - place
    };
    let mut found: Option<Width> = None;
    for piece in &one.rim {
        let place = (piece.0 + piece.1) / 2.0;
        let ways = two.rim.iter().map(|other| (nearest(place, *other), *other));
        let Some((mut way, other)) = ways.min_by(|a, b| a.0.length().total_cmp(&b.0.length())) else { continue };
        let mut fits = square(way, other);
        let near = two.skin.iter().map(|piece| piece.points).filter(|points| (points[0] - place).length() < 60.0);
        for to in near.filter_map(|points| way_to(place, points)) {
            if to.length() < way.length() {
                (way, fits) = (to, true);
            }
        }
        if way.length() > 5.0 * GAP || !fits || !square(way, *piece) {
            continue;
        }
        let here = (way.length(), place);
        let known = found.get_or_insert_with(|| Width {
            name: format!("{} - {}", one.name, two.name),
            least: here,
            most: here,
        });
        if here.0 < known.least.0 {
            known.least = here;
        }
        if here.0 > known.most.0 {
            known.most = here;
        }
    }
    found
}

/// Everything that was measured.
#[derive(Clone, Debug)]
pub struct Measured {
    /// The surfaces inside of the panels and from one to the next.
    pub seams: Vec<Seams>,
    /// The width of the gaps between them.
    pub widths: Vec<Width>,
    /// How the panels bend along cuts.
    pub runs: Vec<Run>,
}

/// Whether a part belongs to the painted skin.
fn is_painted(tag: Tag) -> bool {
    matches!(tag.look, Look::Paint | Look::Roof) && tag.name != "door handle"
}

/// Measures all painted panels of some cars, or of the parts of one car that were built side by side.
pub fn measure(cars: &[&Car]) -> Result<Measured> {
    let wanted = cars.iter().flat_map(|car| {
        let beside = |name: &str| SEAMS.iter().any(|(a, b)| *a == name || *b == name);
        let wanted = move |tag: Tag| is_painted(tag) || beside(tag.name);
        car.parts.iter().filter(move |part| wanted(part.tag)).map(|p| (*car, p))
    });
    let mut panels = Vec::new();
    for (car, part) in wanted {
        // What is on the left is the mirror image of the right side; only the charge door is there alone
        let left = part.at.y < -300.0;
        if left && !["front wing", "charge door"].contains(&part.tag.name) {
            continue;
        }
        panels.push(panel(&car.shapes, &car.bodies[part.body], part.tag, part.at, left)?);
    }
    if panels.is_empty() {
        return Err(Error::argument("there is no painted panel to measure"));
    }
    let mut found: Vec<Seams> = panels
        .iter()
        .map(|panel| Seams {
            name: panel.name.to_string(),
            spots: panel.seams.clone(),
            edges: Vec::new(),
            over_gap: false,
        })
        .collect();
    for (one, two) in NEIGHBOURS {
        let mut spots = Vec::new();
        for a in panels.iter().filter(|panel| panel.name == one) {
            for b in panels.iter().filter(|panel| panel.name == two) {
                // The door over the charge port and its wing are the only pair on the left
                if (one == "charge door") == b.left && (a.left == b.left) {
                    spots.extend(between(a, b));
                }
            }
        }
        if !spots.is_empty() {
            let round = |spot: &Spot| spot.along.max((spot.bends.0 - spot.bends.1).abs()) > ROUND_EDGE;
            let (edges, spots) = spots.into_iter().partition(round);
            found.push(Seams { name: format!("{one} - {two}"), spots, edges, over_gap: true });
        }
    }
    let mut widths = Vec::new();
    for (one, two) in SEAMS {
        for a in panels.iter().filter(|panel| panel.name == one) {
            let left = one == "front wing" && two == "charge door";
            widths.extend(panels.iter().filter(|b| b.name == two && a.left == left).filter_map(|b| width(a, b)));
        }
    }
    let runs = panels.iter().filter(|panel| panel.painted && !panel.left).flat_map(follow).collect();
    Ok(Measured { seams: found, widths, runs })
}

/// The report, one line for each panel and each pair: the largest gap, angle and difference of the bends, and where.
pub fn report(Measured { seams: all, widths, runs }: &Measured) -> String {
    let mut text = format!(
        "Painted surfaces, measured on the finished solids.\nAims inside of a panel: gap up to {APART} mm, direction \
         within {TURN} degrees, bends within {:.0} % or 1/{:.0} mm.\nAim between two panels, in the middle of their gap: \
         direction within {TURN_OVER_GAP} degrees.\n",
        BEND * 100.0,
        1.0 / BEND_LEAST
    );
    let place = |p: Vec3| format!("({:.0}, {:.0}, {:.0})", p.x, p.y, p.z);
    for over_gap in [false, true] {
        text.push_str(if over_gap { "\nFrom panel to panel\n" } else { "\nInside of the panels\n" });
        for seams in all.iter().filter(|seams| seams.over_gap == over_gap) {
            let count = seams.spots.len();
            let _ = write!(text, "{} ({count} places)", seams.name);
            let (Some(apart), Some(turn), Some(bend)) =
                (seams.worst(|s| s.apart), seams.worst(|s| s.turn), seams.worst(Spot::bend_share))
            else {
                text.push_str(": one surface without a seam\n");
                continue;
            };
            let _ = write!(
                text,
                ": {} {:.4} mm at {}; direction {:.3} degrees at {}; bends 1/{:.0} and 1/{:.0} mm at {}",
                if over_gap { "step" } else { "gap" },
                apart.apart,
                place(apart.at),
                turn.turn,
                place(turn.at),
                1.0 / bend.bends.0,
                1.0 / bend.bends.1,
                place(bend.at)
            );
            let limit = if over_gap { TURN_OVER_GAP } else { TURN };
            let missed = |of: &dyn Fn(&Spot) -> bool| seams.spots.iter().filter(|s| of(s)).count();
            let _ = write!(text, "; beyond the aims: {} directions", missed(&|s| s.turn > limit));
            if !over_gap {
                let _ = write!(
                    text,
                    ", {} gaps, {} bends",
                    missed(&|s| s.apart > APART),
                    missed(&|s| s.bend_share() > 1.0)
                );
            }
            if let Some(edge) = seams.edges.iter().max_by(|a, b| a.turn.total_cmp(&b.turn)) {
                let (count, at) = (seams.edges.len(), place(edge.at));
                let _ = write!(
                    text,
                    "; besides, {count} places where the round edge of one of them ends at the other, not counted: \
                     direction up to {:.3} degrees at {at}",
                    edge.turn
                );
            }
            text.push('\n');
        }
    }
    text.push_str("\nHow wide the seams are, square to them\n");
    for Width { name, least, most } in widths {
        let _ =
            writeln!(text, "{name}: {:.2} mm at {} to {:.2} mm at {}", least.0, place(least.1), most.0, place(most.1));
    }
    text.push_str(&fairness::report(runs));
    text
}
