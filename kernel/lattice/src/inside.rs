// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A solid as a function in space.

use body::measure::{Place, Tree};
use body::{Body, Coarse, Mesh, Shapes};
use geom::Surface;
use num::{Error, Result, Vec3};

/// So far the facets of a body lie beside its curved surfaces at most, in millimetres, and a little more.
pub const FACETS: f64 = 0.003;

/// A solid that is asked for many places.
struct Solid {
    tree: Tree,
    /// The surfaces, without planes and those that take long to ask, and whether the outside lies against the normal.
    faces: Vec<Option<(Surface, bool)>>,
    /// The number of the face of each triangle.
    face: Vec<u32>,
    /// How far the triangles may lie beside the surfaces.
    beside: f64,
}

impl Solid {
    fn new(shapes: &Shapes, body: &Body, limit: Option<f64>) -> Result<Solid> {
        let wrong = |text: &str| Error::argument(format!("a body as a function in space: {text}"));
        if !body.solid || body.mesh.triangles.is_empty() {
            return Err(wrong("it has to be a solid"));
        }
        body.mesh.check().map_err(|text| wrong(&text))?;
        let parts = body::topology(shapes, body)?;
        let mut solid = Solid {
            tree: Tree::new(&body.mesh)?,
            faces: Vec::with_capacity(parts.faces.len()),
            face: vec![0; body.mesh.triangles.len()],
            beside: FACETS,
        };
        for (number, face) in (0u32..).zip(&parts.faces) {
            let surface = &shapes.surfaces[face.surface as usize];
            // The triangles of a plane are exact already.
            let helps = !matches!(surface, Surface::Spline(_) | Surface::Plane { .. });
            solid.faces.push(helps.then(|| (surface.clone(), face.reversed)));
            face.triangles.iter().for_each(|&t| solid.face[t as usize] = number);
        }
        // Among fewer triangles the nearest is found much sooner.
        let Some(limit) = limit.filter(|limit| *limit > FACETS) else { return Ok(solid) };
        // `light` allows itself 1.5 times as much as it is asked for.
        let coarse = Coarse { distance: limit / 1.5, angle: 0.5, normals: 0.5 };
        let Some(light) = body::light(shapes, body, &parts, &coarse)? else { return Ok(solid) };
        let corner = |corner: u32| &light.points[corner as usize];
        let triangles: Vec<[u32; 3]> = light.triangles.iter().map(|t| t.map(|k| corner(k).point)).collect();
        let mesh = Mesh { points: body.mesh.points.clone(), surfaces: vec![0; triangles.len()], triangles };
        if mesh.check().is_ok() {
            solid.tree = Tree::new(&mesh)?;
            solid.face = light.triangles.iter().map(|t| corner(t[0]).face).collect();
            solid.beside = limit;
        }
        Ok(solid)
    }

    fn distance(&self, p: Vec3) -> f64 {
        let near = self.tree.nearest(p);
        // The triangle tells which surface is the nearest, and the distance to that one is the exact one.
        let face = self.faces[self.face[near.triangle as usize] as usize].as_ref();
        let exact = face.map(|(surface, reversed)| {
            let far = surface.nearest(p).distance;
            if *reversed { -far } else { far }
        });
        // Only as long as it is the same place: beyond an edge the surface may go on where the body has none.
        match exact {
            Some(far) if near.distance > 2.0 * self.beside && (far.abs() - near.distance).abs() <= self.beside => far,
            _ => {
                let own = match self.tree.place(p, 0.0) {
                    Some(Place::Inside) => -near.distance,
                    Some(Place::On) => 0.0,
                    Some(Place::Outside) => near.distance,
                    None => return f64::NAN,
                };
                // Fades out, so that there is no step where one way of measuring passes into the other.
                let fade = |more: f64| more.signum() * more.abs().min(2.0 * self.beside - more.abs()).max(0.0);
                exact.map_or(own, |far| own + fade(far - own))
            }
        }
    }
}

/// How far a point is from the surface of a solid, below 0 inside, as a function for [`mesh`](crate::mesh()). To planes,
/// cylinders, cones, balls and rings it is exact, but for some 0.003 mm beside the edges of round ones. A spline surface is measured by
/// its facets, which are up to 0.002 mm beside it.
///
/// `Argument` for a surface body and one that is empty or open.
pub fn inside(shapes: &Shapes, body: &Body) -> Result<impl Fn(Vec3) -> f64 + Sync + use<>> {
    let solid = Solid::new(shapes, body, None)?;
    Ok(move |p: Vec3| solid.distance(p))
}

/// As `inside`, but near edges and splines only right to a limit, and quicker for that.
pub fn roughly_inside(shapes: &Shapes, body: &Body, limit: f64) -> Result<impl Fn(Vec3) -> f64 + Sync + use<>> {
    let solid = Solid::new(shapes, body, Some(limit))?;
    Ok(move |p: Vec3| solid.distance(p))
}
