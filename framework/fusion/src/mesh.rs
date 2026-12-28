// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::pick;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{BASE, BRepBody, Base, BoundingBox3D, Collection, Give, Item, Object, Point3D, Result};

class!(
    /// The bodies that are only triangles.
    MeshBodies: Base, MESH_BODIES
);

pub static MESH_BODIES: Class = table!(
    fusion,
    "MeshBodies",
    Some(&BASE),
    &[
        get("count", |o| MeshBodies::of(o).count().give()),
        call("item", &["index"], |o, a| MeshBodies::of(o).at(a.at(0)?).give())
    ]
);

impl Collection for MeshBodies {
    type Part = MeshBody;

    /// Nothing here makes one: a file with triangles is refused when it is brought in.
    fn count(&self) -> Result<usize> {
        self.component_id().map(|_| 0)
    }

    fn item(&self, index: usize) -> Result<MeshBody> {
        self.component_id()?;
        pick(&[], index)
    }
}

class!(MeshBody: Base, MESH_BODY);

pub static MESH_BODY: Class = table!(
    fusion,
    "MeshBody",
    Some(&BASE),
    &[get("area", |o| MeshBody::of(o).area().give()), get("boundingBox", |o| MeshBody::of(o).bounding_box().give())]
);

impl MeshBody {
    /// Its area in cm². Missing here: it ends the build.
    pub fn area(&self) -> Result<f64> {
        Err(self.missing("MeshBody.area", "body"))
    }

    /// The box around it, along the axes. Missing here: it ends the build.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        Err(self.missing("MeshBody.boundingBox", "body"))
    }
}

class!(MeshManager: Base, MESH_MANAGER);

pub static MESH_MANAGER: Class = table!(
    fusion,
    "MeshManager",
    Some(&BASE),
    &[call("createMeshCalculator", &[], |o, _| MeshManager::of(o).create_mesh_calculator().give())]
);

impl MeshManager {
    /// What makes triangles as fine as it is told.
    pub fn create_mesh_calculator(&self) -> Result<TriangleMeshCalculator> {
        let calculator: TriangleMeshCalculator = self.other(Item::no_fields())?;
        calculator.set_field("_body", self.same::<BRepBody>()?)?;
        Ok(calculator)
    }
}

class!(
    /// Makes triangles of a body, as fine as it is told.
    TriangleMeshCalculator: Base, TRIANGLE_MESH_CALCULATOR
);

pub static TRIANGLE_MESH_CALCULATOR: Class = table!(
    fusion,
    "TriangleMeshCalculator",
    Some(&BASE),
    &[
        call("calculate", &[], |o, _| TriangleMeshCalculator::of(o).calculate().give()),
        get_set(
            "maxNormalDeviation",
            |o| TriangleMeshCalculator::of(o).max_normal_deviation().give(),
            |o, a| TriangleMeshCalculator::of(o).set_max_normal_deviation(a.at(0)?)
        ),
        get_set(
            "surfaceTolerance",
            |o| TriangleMeshCalculator::of(o).surface_tolerance().give(),
            |o, a| TriangleMeshCalculator::of(o).set_surface_tolerance(a.at(0)?)
        )
    ]
);

impl TriangleMeshCalculator {
    /// In radians.
    pub fn max_normal_deviation(&self) -> Result<f64> {
        self.field("maxNormalDeviation")
    }

    /// Sets how far the direction of a triangle can be off, as an angle.
    pub fn set_max_normal_deviation(&self, max_normal_deviation: f64) -> Result<()> {
        self.set_field("maxNormalDeviation", max_normal_deviation)
    }

    /// How far a triangle can lie from the surface, in centimetres.
    pub fn surface_tolerance(&self) -> Result<f64> {
        self.field("surfaceTolerance")
    }

    /// Sets how far a triangle can lie from the surface, in centimetres.
    pub fn set_surface_tolerance(&self, surface_tolerance: f64) -> Result<()> {
        self.set_field("surfaceTolerance", surface_tolerance)
    }

    /// Makes the triangles. Missing here: it ends the build.
    pub fn calculate(&self) -> Result<TriangleMesh> {
        Err(self.missing("TriangleMeshCalculator.calculate", "body"))
    }
}

class!(TriangleMesh: Base, TRIANGLE_MESH);

pub static TRIANGLE_MESH: Class = table!(
    fusion,
    "TriangleMesh",
    Some(&BASE),
    &[
        get("nodeCoordinates", |o| TriangleMesh::of(o).node_coordinates().give()),
        get("nodeIndices", |o| TriangleMesh::of(o).node_indices().give()),
        get("triangleCount", |o| TriangleMesh::of(o).triangle_count().give())
    ]
);

impl TriangleMesh {
    /// The corners of the triangles, in centimetres.
    pub fn node_coordinates(&self) -> Result<Vec<Point3D>> {
        self.field("nodeCoordinates")
    }

    /// The numbers of the corners, three for each triangle.
    pub fn node_indices(&self) -> Result<Vec<i64>> {
        self.field("nodeIndices")
    }

    /// How many triangles there are.
    pub fn triangle_count(&self) -> Result<i64> {
        Ok(self.node_indices()?.len() as i64 / 3)
    }
}
