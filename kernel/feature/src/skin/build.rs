// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::bands::{self, Band, bands};
use super::centre::Centre;
use super::course::Course;
use super::crossing::{Crossing, Facets};
use super::ends::Ends;
use super::guide::Guide;
use super::matching::{Along, Given, borders, owners, tracks};
use super::rails::Rails;
use super::ring::Outline;
use super::surface::{Face, places};
use super::wall::Wall;
use crate::checks::missing;
use crate::loft::{Loft, LoftEnd, LoftWays};
use crate::moved;
use crate::outline::SAME;
use area2d::{area_of, triangulate};
use body::{Body, Border, Mesh, Shapes};
use geom::{Frame, Segment, Surface};
use num::{Error, Result, Vec2, Vec3};

/// What a loft follows besides its outlines.
pub(crate) struct Guides {
    pub rails: Vec<Course>,
    pub centre_line: Option<Course>,
}

/// The body whose skin runs through the outlines in their order. `first` is the number of the section with which they
/// begin, for errors: a closed loft may begin with a later one.
pub(crate) fn skin(
    shapes: &mut Shapes,
    outlines: &[Outline],
    guides: Guides,
    step: &Loft,
    ways: &LoftWays,
    first: usize,
) -> Result<Body> {
    let Guides { rails, centre_line } = guides;
    let around = step.closed;
    let borders = borders(outlines, around)?;
    let points: Vec<Vec<Vec3>> = rails.iter().map(Course::points).collect();
    let has_rails = !rails.is_empty();
    let along = Along {
        ways: centre_line.as_ref().or(rails.first()).map_or(Vec::new(), Course::ways),
        axes: centre_line.as_ref().map_or(Ok(Vec::new()), |line| Centre::axes(line, outlines))?,
    };
    let mut own_rails: Vec<Vec<Course>> = (0..borders).map(|_| Vec::new()).collect();
    let mut rail_points = vec![Vec::new(); borders];
    for ((owner, rail), points) in owners(outlines, &points, &along, "rail")?.into_iter().zip(rails).zip(points) {
        own_rails[owner].push(rail);
        rail_points[owner].push(points);
    }
    let mut joined = vec![Vec::new(); borders];
    for (owner, line) in owners(outlines, ways.joined, &along, "joining line")?.into_iter().zip(ways.joined) {
        joined[owner].push(line.clone());
    }
    let given = Given { rails: &rail_points, joined: &joined, divided: ways.divided || ways.ruled, along: &along };
    let bends = ways.ends.iter().any(|end| matches!(end, LoftEnd::Beside { bends: true, .. }));
    if bends && (has_rails || centre_line.is_some()) {
        return Err(missing("a loft along rails or a centre line that goes on with the curvature of its neighbours"));
    }
    let planes = [&outlines[0], &outlines[outlines.len() - 1]].map(|outline| outline.place.z);

    let mut mesh = Mesh::default();
    // The points at both ends of each border, in the order in which the skin runs around it
    let mut rims: Vec<[Vec<u32>; 2]> = Vec::new();
    // Where each triangle lies along the loft: behind which section
    let mut spans: Vec<Option<usize>> = Vec::new();
    // What the rails of the outer border do to the others
    let mut outer: Option<(Guide, Vec<f64>)> = None;
    for (number, track) in tracks(outlines, around, &given)?.iter().enumerate() {
        let looped = around && track.turn.is_none();
        let (mut places, long) = places(track, looped)?;
        let mut bands = {
            let ends = Ends::new(&ways.ends, track, number, shapes, long, planes)?;
            let own = std::mem::take(&mut own_rails[number]);
            let guide = match (&centre_line, &outer) {
                (Some(line), _) => Centre::new(line, outlines, &places)?.map(Guide::Centre),
                (None, Some((Guide::Rails(rails), own_places))) if own.is_empty() => {
                    places.clone_from(own_places);
                    Some(Guide::Rails(rails.followed()))
                }
                _ => Rails::new(track, own, &places, looped, ends.as_ref())?.map(Guide::Rails),
            };
            let course = bands::Course {
                places: &places,
                around: looped,
                ruled: ways.ruled,
                guide: guide.as_ref(),
                ends: ends.as_ref(),
            };
            let bands = bands(track, &course)?;
            if let (0, Some(guide @ Guide::Rails(_))) = (number, guide) {
                outer = Some((guide, places.clone()));
            }
            bands
        };
        let number = |face: &Face| if face.is_empty { 0 } else { shapes.number(face.surface.clone()) };
        let numbers = numbered(&bands, number);
        let edges = [&outlines[0], &outlines[outlines.len() - 1]].map(|outline| outline.is_edge);
        let mut wall = Wall { track, bands: &mut bands, numbers, around, edges };
        let raised = wall.raise(&mut mesh);
        wall.store_borders(shapes);
        spans.extend(raised.places.iter().map(|&v| Some(places.partition_point(|&place| place <= v).max(1) - 1)));
        rims.push(raised.rims);
    }
    if step.solid && !around {
        for (end, outline) in [(0, &outlines[0]), (1, &outlines[outlines.len() - 1])] {
            if !outline.rings.is_empty() && !outline.is_edge {
                let surface = shapes.number(Surface::Plane { frame: outline.place });
                close(&mut mesh, &outline.place, rims.iter().map(|rim| &rim[end]), end == 0, surface)?;
            }
        }
    }
    let body = finished(mesh, step.solid)?;
    spans.resize(body.mesh.triangles.len(), None);
    check(&body.mesh, &spans, |section| (section + first) % outlines.len() + 1)?;
    Ok(body)
}

fn numbered(bands: &[Band], mut number: impl FnMut(&Face) -> u32) -> Vec<Vec<u32>> {
    let mut result = Vec::new();
    for band in bands {
        result.push(band.faces.iter().map(&mut number).collect());
    }
    result
}

/// Refuses a skin that crosses itself. `spans` say behind which section each triangle lies, none for the ends, and
/// `name` gives the number of a section for people.
fn check(mesh: &Mesh, spans: &[Option<usize>], name: impl Fn(usize) -> usize) -> Result<()> {
    let facets = Facets { points: &mesh.points, triangles: &mesh.triangles, surfaces: &mesh.surfaces };
    let Some(Crossing { facets, place }) = facets.crossing() else { return Ok(()) };
    let part = |facet: usize| match spans[facet] {
        Some(section) => format!("between section {} and {}", name(section), name(section + 1)),
        None => "in a flat end".to_owned(),
    };
    let (one, two) = (part(facets[0]), part(facets[1]));
    let parts = if one == two { one } else { format!("{one} and {two}") };
    let Vec3 { x, y, z } = place;
    Err(Error::refused(format!("the skin crosses itself near {x:.3} {y:.3} {z:.3}, {parts}")))
}

/// The body, when its mesh is sound. A solid is turned the right way out.
pub(crate) fn finished(mut mesh: Mesh, solid: bool) -> Result<Body> {
    if mesh.points.iter().any(|p| !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite())) {
        return Err(Error::broken("a point of the skin is not a finite number"));
    }
    if solid {
        mesh.check().map_err(|why| Error::broken(format!("the skin: {why}")))?;
        let volume = volume(&mesh);
        if volume.abs() <= SAME * SAME * SAME {
            return Err(Error::refused("the sections enclose nothing"));
        }
        if volume < 0.0 {
            mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
        }
    }
    Ok(Body { mesh, solid })
}

/// The places where facets end when several faces share them: between two `ends` those of the face that needs most.
/// Each face has even steps there.
pub(crate) fn finest<'a>(faces: impl Iterator<Item = &'a [f64]> + Clone, ends: &[f64]) -> Vec<f64> {
    let mut result = vec![ends[0]];
    for ends in ends.windows(2) {
        let own = |face: &[f64]| -> Vec<f64> {
            face.iter().copied().filter(|place| ends[0] < *place && *place <= ends[1]).collect()
        };
        let most =
            faces.clone().map(own).fold(vec![ends[1]], |most, own| if own.len() > most.len() { own } else { most });
        result.extend(most);
    }
    result
}

/// The triangles between two columns of points. A step where both have the same point gets one triangle.
pub(crate) fn weave(mesh: &mut Mesh, [one, two]: [&[u32]; 2], surface: impl Fn(usize) -> u32) {
    for level in 0..one.len() - 1 {
        let (a, b, c, d) = (one[level], two[level], two[level + 1], one[level + 1]);
        for triangle in [[a, b, c], [a, c, d]] {
            if triangle[0] != triangle[1] && triangle[1] != triangle[2] && triangle[2] != triangle[0] {
                mesh.triangles.push(triangle);
                mesh.surfaces.push(surface(level));
            }
        }
    }
}

/// Fills a flat end in the plane of `place`. `rims` are the points of its borders, the outer one first.
pub(crate) fn close<'a>(
    mesh: &mut Mesh,
    place: &Frame,
    rims: impl Iterator<Item = &'a Vec<u32>>,
    first: bool,
    surface: u32,
) -> Result<()> {
    let mut points: Vec<Vec2> = Vec::new();
    let mut names: Vec<u32> = Vec::new();
    let mut loops: Vec<Vec<u32>> = Vec::new();
    for rim in rims {
        loops.push((0..rim.len()).map(|i| (names.len() + i) as u32).collect());
        for &point in rim {
            let local = place.local(mesh.points[point as usize]);
            points.push(Vec2::new(local.x, local.y));
            names.push(point);
        }
    }
    let outer: Vec<Vec2> = loops[0].iter().map(|&i| points[i as usize]).collect();
    let backwards = area_of(&outer) < 0.0;
    if backwards {
        loops.iter_mut().for_each(|ring| ring.reverse());
    }
    let filled = triangulate(&points, &loops)?;
    if filled.fault > SAME {
        return Err(Error::refused(format!("a section crosses itself by {} mm", filled.fault)));
    }
    // The sides run along the first section in the order of the outline, so there the end must run against it
    for [a, b, c] in filled.triangles {
        let triangle = if first == backwards { [a, b, c] } else { [a, c, b] };
        mesh.triangles.push(triangle.map(|i| names[i as usize]));
        mesh.surfaces.push(surface);
    }
    Ok(())
}

/// Two pieces of one surface have no border.
pub(crate) fn store(shapes: &mut Shapes, [a, b]: [u32; 2], curve: Segment) {
    if a != b {
        moved::store(shapes, Border { surfaces: [a.min(b), a.max(b)], curve });
    }
}

fn volume(mesh: &Mesh) -> f64 {
    let first = mesh.points[0];
    let corner = |i: u32| mesh.points[i as usize] - first;
    let part = |t: &[u32; 3]| -> f64 {
        let (a, b, c): (Vec3, Vec3, Vec3) = (corner(t[0]), corner(t[1]), corner(t[2]));
        a.dot(b.cross(c)) / 6.0
    };
    mesh.triangles.iter().map(part).sum()
}
