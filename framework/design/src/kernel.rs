// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The functions that compute shapes, in one place where a test can exchange them.

use body::{Body, Measure, Shapes, Topology};
use feature::{Bevel, Beyond, End, Extrude, Knife, Loft, Revolve, Rounding, Shell, Sweep};
use geom::{Frame, Segment};
use num::{Matrix, Result, Vec2, Vec3};
use sketch::{Area, Border, Drawing, Shadow};

/// Everything that computes shapes. [`Rattle`] calls the crates that hold the real functions. A test can put a stand-in
/// in its place, which answers some or all of the questions itself. What only counts with numbers is not here: the
/// matrices of moves and patterns (`feature`), planes, axes and joints (this crate).
pub trait Kernel {
    // Sketches.

    /// See [`Drawing::segment`].
    fn segment(&self, drawing: &Drawing, curve: u32) -> Result<Segment> {
        drawing.segment(curve)
    }

    /// See [`sketch::areas`].
    fn areas(&self, drawing: &Drawing) -> Result<Vec<Area>> {
        sketch::areas(drawing)
    }

    /// See [`sketch::areas_together`].
    fn areas_together(&self, drawing: &Drawing, areas: &[usize]) -> Result<Vec<Area>> {
        sketch::areas_together(drawing, areas)
    }

    /// See [`area2d::join`].
    fn join_areas(&self, borders: &[Border]) -> Result<Vec<Area>> {
        let areas = area2d::join(borders)?.into_iter();
        let place = |centre: Vec2| Vec3::new(centre.x, centre.y, 0.0);
        let area = |area: area2d::Area| Area {
            place: Frame::WORLD,
            borders: area.borders,
            size: area.size,
            centre: place(area.centre),
        };
        Ok(areas.map(area).collect())
    }

    /// See [`sketch::area_of_face`].
    fn area_of_face(&self, shapes: &Shapes, topology: &Topology, face: u32) -> Result<(Frame, Area)> {
        sketch::area_of_face(shapes, topology, face)
    }

    /// See [`sketch::chain`].
    fn chain(&self, drawing: &Drawing, curve: u32, tangent: bool) -> Result<Vec<u32>> {
        sketch::chain(drawing, curve, tangent)
    }

    /// See [`sketch::paths`].
    fn paths(&self, drawing: &Drawing, curves: &[u32]) -> Result<Vec<Border>> {
        sketch::paths(drawing, curves)
    }

    /// See [`sketch::project`].
    fn project(&self, place: &Frame, edge: &Segment) -> Result<Shadow> {
        sketch::project(place, edge)
    }

    /// See [`sketch::offset`].
    fn offset_curves(&self, drawing: &mut Drawing, curves: &[u32], towards: Vec3, distance: f64) -> Result<Vec<u32>> {
        sketch::offset(drawing, curves, towards, distance)
    }

    /// See [`sketch::round_corner`].
    fn round_corner(&self, drawing: &mut Drawing, first: (u32, Vec3), second: (u32, Vec3), radius: f64) -> Result<u32> {
        sketch::round_corner(drawing, first, second, radius)
    }

    // New bodies.

    /// See [`feature::extrude`].
    fn extrude(&self, shapes: &mut Shapes, step: &Extrude) -> Result<Body> {
        feature::extrude(shapes, step)
    }

    /// See [`feature::revolve`].
    fn revolve(&self, shapes: &mut Shapes, step: &Revolve) -> Result<Body> {
        feature::revolve(shapes, step)
    }

    /// See [`feature::loft`].
    fn loft(&self, shapes: &mut Shapes, step: &Loft) -> Result<Body> {
        feature::loft(shapes, step)
    }

    /// See [`feature::sweep`].
    fn sweep(&self, shapes: &mut Shapes, step: &Sweep) -> Result<Body> {
        feature::sweep(shapes, step)
    }

    /// See [`feature::cuboid`].
    fn cuboid(&self, shapes: &mut Shapes, place: &Frame, size: Vec3) -> Result<Body> {
        feature::cuboid(shapes, place, size)
    }

    /// See [`feature::cone`].
    fn cone(&self, shapes: &mut Shapes, bottom: End, top: End) -> Result<Body> {
        feature::cone(shapes, bottom, top)
    }

    /// See [`feature::elliptical_cone`].
    fn elliptical_cone(&self, shapes: &mut Shapes, bottom: End, top: End, major: Vec3, minor: f64) -> Result<Body> {
        feature::elliptical_cone(shapes, bottom, top, major, minor)
    }

    /// See [`feature::sphere`].
    fn sphere(&self, shapes: &mut Shapes, centre: Vec3, radius: f64) -> Result<Body> {
        feature::sphere(shapes, centre, radius)
    }

    /// See [`feature::sew`].
    fn sew(&self, shapes: &mut Shapes, faces: &[Vec<Vec<Vec3>>]) -> Result<Body> {
        feature::sew(shapes, faces)
    }

    /// See [`feature::offset`].
    fn offset_faces(
        &self,
        shapes: &mut Shapes,
        body: &Body,
        topology: &Topology,
        faces: &[u32],
        distance: f64,
    ) -> Result<Body> {
        feature::offset(shapes, body, topology, faces, distance)
    }

    /// See [`feature::thicken`].
    fn thicken(&self, shapes: &mut Shapes, sheet: &Body, thickness: f64, symmetric: bool) -> Result<Body> {
        feature::thicken(shapes, sheet, thickness, symmetric)
    }

    // One body changed.

    /// See [`feature::moved`].
    fn moved(&self, shapes: &mut Shapes, body: &Body, matrix: &Matrix) -> Result<Body> {
        feature::moved(shapes, body, matrix)
    }

    /// See [`feature::split`].
    fn split(&self, shapes: &mut Shapes, body: &Body, knife: Knife) -> Result<Vec<Body>> {
        feature::split(shapes, body, knife)
    }

    /// See [`feature::fillet_and_rules`].
    fn fillet(
        &self,
        shapes: &mut Shapes,
        body: &Body,
        topology: &Topology,
        roundings: &[Rounding],
        ball: bool,
    ) -> (Result<Body>, Vec<&'static str>) {
        feature::fillet_and_rules(shapes, body, topology, roundings, ball)
    }

    /// See [`feature::tangent_chain`].
    fn tangent_chain(&self, shapes: &Shapes, topology: &Topology, edges: &[u32]) -> Result<Vec<u32>> {
        feature::tangent_chain(shapes, topology, edges)
    }

    /// See [`feature::tangent_run`].
    fn tangent_run(&self, shapes: &Shapes, topology: &Topology, edge: u32) -> Result<Vec<u32>> {
        feature::tangent_run(shapes, topology, edge)
    }

    /// See [`feature::chamfer`].
    fn chamfer(&self, shapes: &mut Shapes, body: &Body, topology: &Topology, bevels: &[Bevel]) -> Result<Body> {
        feature::chamfer(shapes, body, topology, bevels)
    }

    /// See [`feature::shell`].
    fn shell(
        &self,
        shapes: &mut Shapes,
        body: &Body,
        topology: &Topology,
        open: &[u32],
        inside: f64,
        outside: f64,
    ) -> Result<Body> {
        let step = Shell { open, inside, outside, ..Shell::default() };
        feature::shell(shapes, body, topology, &step)
    }

    /// See [`feature::extend`]. Each face goes on on its own surface.
    fn extend(
        &self,
        shapes: &mut Shapes,
        sheet: &Body,
        topology: &Topology,
        edges: &[u32],
        distance: f64,
    ) -> Result<Body> {
        feature::extend(shapes, sheet, topology, edges, distance, Beyond::Surface)
    }

    // Bodies with each other.

    /// See [`body::cut`].
    fn cut(&self, shapes: &Shapes, target: &Body, tools: &[&Body]) -> Result<Body> {
        body::cut(shapes, target, tools)
    }

    /// See [`body::join`].
    fn join(&self, shapes: &Shapes, bodies: &[&Body]) -> Result<Body> {
        body::join(shapes, bodies)
    }

    /// See [`body::intersect`].
    fn intersect(&self, shapes: &Shapes, a: &Body, b: &Body) -> Result<Body> {
        body::intersect(shapes, a, b)
    }

    /// See [`body::rough`].
    fn rough(&self, shapes: &Shapes, parts: &[&Body], made: &Body) -> Option<Vec3> {
        body::rough(shapes, parts, made)
    }

    /// See [`body::pieces`].
    fn pieces(&self, body: &Body) -> Result<Vec<Body>> {
        body::pieces(body)
    }

    // Questions.

    /// See [`body::measure`].
    fn measure(&self, shapes: &Shapes, body: &Body) -> Result<Measure> {
        body::measure(shapes, body)
    }

    /// See [`body::topology`].
    fn topology(&self, shapes: &Shapes, body: &Body) -> Result<Topology> {
        body::topology(shapes, body)
    }

    /// See [`body::examine`]. A kernel with its own `measure` or `topology` needs nothing here.
    fn examine(&self, shapes: &Shapes, body: &Body) -> Result<(Topology, Result<Measure>)> {
        Ok((self.topology(shapes, body)?, self.measure(shapes, body)))
    }
}

/// The real functions, all of them.
pub struct Rattle;

impl Kernel for Rattle {
    fn examine(&self, shapes: &Shapes, body: &Body) -> Result<(Topology, Result<Measure>)> {
        body::examine(shapes, body)
    }
}
