// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What every layer of the sign is drawn and cut with.
//!
//! Points are given as they lie on the sign, in millimetres, with z beside them. The sketch is asked where that is in its
//! own axes, because they do not have to run like those of the component.

use crate::plane::Point;
use cad::python::text;
use cad::shared::Sketcher;
use cad::*;

/// The plane XY, or a new plane above it.
#[track_caller]
pub fn plane_at(component: &Component, name: &str, z: f64) -> Result<ConstructionPlane> {
    let ground = component.x_y_construction_plane()?;
    if z.abs() <= 1e-9 {
        return Ok(ground);
    }
    let planes = component.construction_planes()?;
    let input = planes.create_input()?;
    input.set_by_offset(&ground, &real(mm(z))?)?;
    let plane = planes.add(&input)?;
    plane.set_name(&format!("{name}_plane"))?;
    Ok(plane)
}

/// A new sketch at a height.
#[track_caller]
pub fn sketch_at(component: &Component, name: &str, z: f64) -> Result<Sketch> {
    let plane = plane_at(component, name, z)?;
    sketch_on(component, &plane, name)
}

/// A new sketch on a plane that is there.
#[track_caller]
pub fn sketch_on(component: &Component, plane: &ConstructionPlane, name: &str) -> Result<Sketch> {
    Sketcher::new(component)?.on(plane, name)
}

/// Draws while Fusion does not work out the areas after each curve.
#[track_caller]
pub fn draw<T>(sketch: &Sketch, drawing: impl FnOnce() -> Result<T>) -> Result<T> {
    sketch.set_is_compute_deferred(true)?;
    let drawn = drawing()?;
    sketch.set_is_compute_deferred(false)?;
    Ok(drawn)
}

/// Where a point of the sign lies in a sketch.
#[track_caller]
fn in_sketch(sketch: &Sketch, at: Point, z: f64) -> Result<Point3D> {
    sketch.model_to_sketch_space(&point(mm(at.0), mm(at.1), mm(z)))
}

/// The same for several points.
fn all_in_sketch(sketch: &Sketch, points: &[Point], z: f64) -> Result<Vec<Point3D>> {
    points.iter().map(|at| in_sketch(sketch, *at, z)).collect()
}

/// Draws a closed polygon. Neighbours share their corner exactly, so that it is closed for Fusion too.
#[track_caller]
pub fn polygon(sketch: &Sketch, corners: &[Point], z: f64) -> Result<Vec<SketchLine>> {
    if corners.len() < 3 {
        return Err(Stop::value(format!("Polygon needs >= 3 points, got {}", corners.len())));
    }
    let corners = all_in_sketch(sketch, corners, z)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(from, to)| lines.add_by_two_points(from, to)).collect()
}

/// Draws a line with corners that is not closed.
#[track_caller]
pub fn open_line(sketch: &Sketch, points: &[Point], z: f64) -> Result<Vec<SketchLine>> {
    if points.len() < 2 {
        return Err(Stop::value(format!("Open polyline needs >= 2 points, got {}", points.len())));
    }
    let points = all_in_sketch(sketch, points, z)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    points.windows(2).map(|pair| lines.add_by_two_points(&pair[0], &pair[1])).collect()
}

/// Draws a circle.
#[track_caller]
pub fn circle(sketch: &Sketch, middle: Point, z: f64, radius: f64) -> Result<SketchCircle> {
    if radius <= 0.0 {
        return Err(Stop::value(format!("Circle radius must be positive, got {} mm", text(radius))));
    }
    let middle = in_sketch(sketch, middle, z)?;
    sketch.sketch_curves()?.sketch_circles()?.add_by_center_radius(&middle, mm(radius))
}

/// Draws a second loop inside of a closed one, everywhere `distance` away from it. `inside` is a point within the loop.
///
/// Which way `Sketch.offset` goes is not left to its rules: the new loop must be smaller. If it is not, it is deleted and
/// made once more to the other side.
#[track_caller]
pub fn inward(sketch: &Sketch, outer: &[SketchLine], inside: Point, z: f64, distance: f64) -> Result<ObjectCollection> {
    let written = text(distance);
    if distance <= 0.0 {
        return Err(Stop::value(format!("Inward offset must be positive, got {written} mm")));
    }
    let curves = collection(sketch, outer)?;
    let inside = in_sketch(sketch, inside, z)?;
    let room = box_area(outer.iter().map(|line| &**line))?;

    let (made, list) = offset(sketch, &curves, &inside, distance)?;
    if box_area(list.iter())? < room {
        return Ok(made);
    }
    let log = format!("TE Sign layers: Sketch.offset(+{written} mm) landed outward; retrying with negative offset");
    Application::get(sketch)?.log(&log)?;
    for curve in &list {
        curve.delete_me()?;
    }
    let (made, list) = offset(sketch, &curves, &inside, -distance)?;
    if box_area(list.iter())? >= room {
        let text = format!("Sketch.offset would not offset inward by {written} mm in either direction");
        return Err(Stop::runtime(text));
    }
    Ok(made)
}

/// `Sketch.offset`, and its curves one by one.
#[track_caller]
fn offset(
    sketch: &Sketch,
    curves: &ObjectCollection,
    side: &Point3D,
    distance: f64,
) -> Result<(ObjectCollection, Vec<SketchCurve>)> {
    let made = sketch.offset(curves, side, mm(distance))?;
    if made.count()? == 0 {
        let distance = text(distance);
        return Err(Stop::runtime(format!("Sketch.offset produced no curves (offset {distance} mm)")));
    }
    let list = (0..made.count()?).map(|i| Ok(SketchCurve::wrap(made.item(i)?))).collect::<Result<_>>()?;
    Ok((made, list))
}

/// The area of the box around some curves.
fn box_area<'a>(curves: impl Iterator<Item = &'a SketchCurve>) -> Result<f64> {
    let (mut low, mut high) = ((f64::INFINITY, f64::INFINITY), (f64::NEG_INFINITY, f64::NEG_INFINITY));
    for curve in curves {
        let bounds = curve.bounding_box()?;
        let (least, most) = (bounds.min_point()?, bounds.max_point()?);
        low = (low.0.min(least.x()?), low.1.min(least.y()?));
        high = (high.0.max(most.x()?), high.1.max(most.y()?));
    }
    Ok((high.0 - low.0) * (high.1 - low.1))
}

/// A list of Fusion's kind.
#[track_caller]
pub fn collection<T: Pass>(near: &Thing, things: &[T]) -> Result<ObjectCollection> {
    let list = ObjectCollection::create(near)?;
    for thing in things {
        list.add(thing)?;
    }
    Ok(list)
}

/// The one area of a sketch. `what` stands in the message when there are more or none.
#[track_caller]
pub fn only_profile(sketch: &Sketch, what: &str) -> Result<Profile> {
    let count = sketch.profiles()?.count()?;
    if count != 1 {
        let name = sketch.name()?;
        return Err(Stop::runtime(format!("Expected exactly 1 profile in sketch '{name}' ({what}), found {count}")));
    }
    sketch.profiles()?.item(0)
}

/// All areas of a sketch together, so that one feature cuts them all.
#[track_caller]
pub fn all_profiles(sketch: &Sketch, what: &str) -> Result<ObjectCollection> {
    let count = sketch.profiles()?.count()?;
    if count == 0 {
        let name = sketch.name()?;
        return Err(Stop::runtime(format!("Expected >= 1 profile in sketch '{name}' ({what}), found 0")));
    }
    let list = ObjectCollection::create(sketch)?;
    for i in 0..count {
        list.add(&sketch.profiles()?.item(i)?)?;
    }
    Ok(list)
}

/// All areas of at most so many square millimetres. Thin strips that run once around something also bound the large area
/// within; a cut that is meant for the strips must leave it out.
#[track_caller]
pub fn small_profiles(sketch: &Sketch, largest: f64, what: &str) -> Result<ObjectCollection> {
    let list = ObjectCollection::create(sketch)?;
    for i in 0..sketch.profiles()?.count()? {
        let profile = sketch.profiles()?.item(i)?;
        if profile.area_properties(None)?.area()? <= largest / 100.0 {
            list.add(&profile)?;
        }
    }
    if list.count()? == 0 {
        let (name, all, largest) = (sketch.name()?, sketch.profiles()?.count()?, text(largest));
        return Err(Stop::runtime(format!(
            "Expected >= 1 profile <= {largest} mm^2 in sketch '{name}' ({what}), found 0 (of {all} total)"
        )));
    }
    Ok(list)
}

/// The one area with a hole: the band between a loop and the one within it.
#[track_caller]
pub fn ring_profile(sketch: &Sketch, what: &str) -> Result<Profile> {
    let mut rings = Vec::new();
    for i in 0..sketch.profiles()?.count()? {
        let profile = sketch.profiles()?.item(i)?;
        if profile.profile_loops()?.count()? >= 2 {
            rings.push(profile);
        }
    }
    let found = rings.len();
    match rings.pop() {
        Some(ring) if found == 1 => Ok(ring),
        _ => {
            let (name, all) = (sketch.name()?, sketch.profiles()?.count()?);
            Err(Stop::runtime(format!(
                "Expected exactly 1 ring profile in sketch '{name}' ({what}), found {found} of {all} profiles"
            )))
        }
    }
}

/// The areas without a hole. After `inward` that is the one within the inner loop.
#[track_caller]
pub fn whole_profiles(sketch: &Sketch) -> Result<Vec<Profile>> {
    let mut whole = Vec::new();
    for i in 0..sketch.profiles()?.count()? {
        if sketch.profiles()?.item(i)?.profile_loops()?.count()? == 1 {
            whole.push(sketch.profiles()?.item(i)?);
        }
    }
    Ok(whole)
}
