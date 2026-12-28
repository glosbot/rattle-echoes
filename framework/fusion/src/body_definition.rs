// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::table::table;
use crate::table::{Class, call, call_class, get, get_set};
use crate::{App, BASE, BRepBody, Base, Curve3D, Fault, Give, Item, Object, Point3D, Result, Surface, made_by_hand};

class!(
    /// A body that is put together by hand from surfaces, curves and corners.
    BRepBodyDefinition: Base, BREP_BODY_DEFINITION
);

pub static BREP_BODY_DEFINITION: Class = table!(
    fusion,
    "BRepBodyDefinition",
    Some(&BASE),
    &[
        call_class("create", &[], |_, app, _| BRepBodyDefinition::create(app).give()),
        call("createBody", &[], |o, _| BRepBodyDefinition::of(o).create_body().give()),
        call("createEdgeDefinitionByCurve", &["startVertex", "endVertex", "modelSpaceCurve"], |o, a| {
            BRepBodyDefinition::of(o).create_edge_definition_by_curve(&a.at(0)?, &a.at(1)?, &a.at(2)?).give()
        }),
        call("createVertexDefinition", &["position"], |o, a| BRepBodyDefinition::of(o)
            .create_vertex_definition(&a.at(0)?)
            .give()),
        get_set(
            "doFullHealing",
            |o| BRepBodyDefinition::of(o).do_full_healing().give(),
            |o, a| BRepBodyDefinition::of(o).set_do_full_healing(a.at(0)?)
        ),
        get("lumpDefinitions", |o| BRepBodyDefinition::of(o).lump_definitions().give())
    ]
);

impl BRepBodyDefinition {
    /// A description of a body, still without faces.
    pub fn create(app: &App) -> Result<BRepBodyDefinition> {
        let definition = BRepBodyDefinition::of(&Base::new::<BRepBodyDefinition>(app, Item::no_fields()));
        definition.set_field("lumpDefinitions", definition.other::<BRepLumpDefinitions>(Item::list(Vec::new()))?)?;
        Ok(definition)
    }

    /// A temporary body: a solid when the faces close it, otherwise a surface body. None when the parts do not fit; the
    /// report of the `App` says why.
    pub fn create_body(&self) -> Result<Option<BRepBody>> {
        let made = self.app()?.change(|session| {
            let shape = made_by_hand::body(&mut session.shapes, self)?;
            Ok(session.add_temporary_body(shape))
        });
        match made {
            Ok(body) => Ok(Some(self.other(Item::Body(body))?)),
            Err(error) if error.fault == Fault::Refused => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// A corner that edges can share.
    pub fn create_vertex_definition(&self, position: &Point3D) -> Result<BRepVertexDefinition> {
        let corner: BRepVertexDefinition = self.other(Item::no_fields())?;
        corner.set_position(position)?;
        Ok(corner)
    }

    /// An edge between two corners, along a curve.
    pub fn create_edge_definition_by_curve(
        &self,
        start_vertex: &BRepVertexDefinition,
        end_vertex: &BRepVertexDefinition,
        model_space_curve: &Curve3D,
    ) -> Result<BRepEdgeDefinition> {
        let edge: BRepEdgeDefinition = self.other(Item::no_fields())?;
        edge.set_field("_startVertex", start_vertex.clone())?;
        edge.set_field("_endVertex", end_vertex.clone())?;
        edge.set_field("_modelSpaceCurve", model_space_curve.clone())?;
        Ok(edge)
    }

    /// Whether small gaps are closed when the body is made.
    pub fn do_full_healing(&self) -> Result<bool> {
        self.field("doFullHealing")
    }

    /// Sets whether small gaps are closed when the body is made.
    pub fn set_do_full_healing(&self, do_full_healing: bool) -> Result<()> {
        self.set_field("doFullHealing", do_full_healing)
    }

    /// The pieces that the body will have.
    pub fn lump_definitions(&self) -> Result<BRepLumpDefinitions> {
        self.field("lumpDefinitions")
    }
}

class!(BRepLumpDefinitions: Base, BREP_LUMP_DEFINITIONS);

pub static BREP_LUMP_DEFINITIONS: Class = table!(
    fusion,
    "BRepLumpDefinitions",
    Some(&BASE),
    &[call("add", &[], |o, _| BRepLumpDefinitions::of(o).add().give())]
);

impl BRepLumpDefinitions {
    /// One more piece, still empty.
    pub fn add(&self) -> Result<BRepLumpDefinition> {
        let part: BRepLumpDefinition = self.other(Item::no_fields())?;
        part.set_field("shellDefinitions", self.other::<BRepShellDefinitions>(Item::list(Vec::new()))?)?;
        self.list()?.borrow_mut().push(part.as_value());
        Ok(part)
    }
}

class!(BRepLumpDefinition: Base, BREP_LUMP_DEFINITION);

pub static BREP_LUMP_DEFINITION: Class = table!(
    fusion,
    "BRepLumpDefinition",
    Some(&BASE),
    &[get("shellDefinitions", |o| BRepLumpDefinition::of(o).shell_definitions().give())]
);

impl BRepLumpDefinition {
    /// The skins that the piece will have.
    pub fn shell_definitions(&self) -> Result<BRepShellDefinitions> {
        self.field("shellDefinitions")
    }
}

class!(BRepShellDefinitions: Base, BREP_SHELL_DEFINITIONS);

pub static BREP_SHELL_DEFINITIONS: Class = table!(
    fusion,
    "BRepShellDefinitions",
    Some(&BASE),
    &[call("add", &[], |o, _| BRepShellDefinitions::of(o).add().give())]
);

impl BRepShellDefinitions {
    /// One more skin, still empty.
    pub fn add(&self) -> Result<BRepShellDefinition> {
        let part: BRepShellDefinition = self.other(Item::no_fields())?;
        part.set_field("faceDefinitions", self.other::<BRepFaceDefinitions>(Item::list(Vec::new()))?)?;
        self.list()?.borrow_mut().push(part.as_value());
        Ok(part)
    }
}

class!(BRepShellDefinition: Base, BREP_SHELL_DEFINITION);

pub static BREP_SHELL_DEFINITION: Class = table!(
    fusion,
    "BRepShellDefinition",
    Some(&BASE),
    &[get("faceDefinitions", |o| BRepShellDefinition::of(o).face_definitions().give())]
);

impl BRepShellDefinition {
    /// The faces that the skin will have.
    pub fn face_definitions(&self) -> Result<BRepFaceDefinitions> {
        self.field("faceDefinitions")
    }
}

class!(BRepFaceDefinitions: Base, BREP_FACE_DEFINITIONS);

pub static BREP_FACE_DEFINITIONS: Class = table!(
    fusion,
    "BRepFaceDefinitions",
    Some(&BASE),
    &[call("add", &["surfaceGeometry", "isParamReversed"], |o, a| BRepFaceDefinitions::of(o)
        .add(&a.at(0)?, a.at(1)?)
        .give())]
);

impl BRepFaceDefinitions {
    /// One more face on a surface. `is_param_reversed` turns its outside around.
    pub fn add(&self, surface_geometry: &Surface, is_param_reversed: bool) -> Result<BRepFaceDefinition> {
        let part: BRepFaceDefinition = self.other(Item::no_fields())?;
        part.set_field("_surfaceGeometry", surface_geometry.clone())?;
        part.set_field("_isParamReversed", is_param_reversed)?;
        part.set_field("loopDefinitions", self.other::<BRepLoopDefinitions>(Item::list(Vec::new()))?)?;
        self.list()?.borrow_mut().push(part.as_value());
        Ok(part)
    }
}

class!(BRepFaceDefinition: Base, BREP_FACE_DEFINITION);

pub static BREP_FACE_DEFINITION: Class = table!(
    fusion,
    "BRepFaceDefinition",
    Some(&BASE),
    &[get("loopDefinitions", |o| BRepFaceDefinition::of(o).loop_definitions().give())]
);

impl BRepFaceDefinition {
    /// The borders that the face will have.
    pub fn loop_definitions(&self) -> Result<BRepLoopDefinitions> {
        self.field("loopDefinitions")
    }
}

class!(BRepLoopDefinitions: Base, BREP_LOOP_DEFINITIONS);

pub static BREP_LOOP_DEFINITIONS: Class = table!(
    fusion,
    "BRepLoopDefinitions",
    Some(&BASE),
    &[call("add", &[], |o, _| BRepLoopDefinitions::of(o).add().give())]
);

impl BRepLoopDefinitions {
    /// One more border, still empty.
    pub fn add(&self) -> Result<BRepLoopDefinition> {
        let part: BRepLoopDefinition = self.other(Item::no_fields())?;
        part.set_field("bRepCoEdgeDefinitions", self.other::<BRepCoEdgeDefinitions>(Item::list(Vec::new()))?)?;
        self.list()?.borrow_mut().push(part.as_value());
        Ok(part)
    }
}

class!(BRepLoopDefinition: Base, BREP_LOOP_DEFINITION);

pub static BREP_LOOP_DEFINITION: Class = table!(
    fusion,
    "BRepLoopDefinition",
    Some(&BASE),
    &[get("bRepCoEdgeDefinitions", |o| BRepLoopDefinition::of(o).b_rep_co_edge_definitions().give())]
);

impl BRepLoopDefinition {
    /// The edges of the border, in their order.
    pub fn b_rep_co_edge_definitions(&self) -> Result<BRepCoEdgeDefinitions> {
        self.field("bRepCoEdgeDefinitions")
    }
}

class!(BRepCoEdgeDefinitions: Base, BREP_CO_EDGE_DEFINITIONS);

pub static BREP_CO_EDGE_DEFINITIONS: Class = table!(
    fusion,
    "BRepCoEdgeDefinitions",
    Some(&BASE),
    &[call("add", &["edgeDefinition", "isOpposedToEdge"], |o, a| BRepCoEdgeDefinitions::of(o)
        .add(&a.at(0)?, a.at(1)?)
        .give())]
);

impl BRepCoEdgeDefinitions {
    /// The next edge of the border. `is_opposed_to_edge` walks it from its end.
    pub fn add(&self, edge_definition: &BRepEdgeDefinition, is_opposed_to_edge: bool) -> Result<BRepCoEdgeDefinition> {
        let part: BRepCoEdgeDefinition = self.other(Item::no_fields())?;
        part.set_field("_edgeDefinition", edge_definition.clone())?;
        part.set_field("_isOpposedToEdge", is_opposed_to_edge)?;
        self.list()?.borrow_mut().push(part.as_value());
        Ok(part)
    }
}

class!(BRepCoEdgeDefinition: Base, BREP_CO_EDGE_DEFINITION);

pub static BREP_CO_EDGE_DEFINITION: Class = table!(fusion, "BRepCoEdgeDefinition", Some(&BASE), &[]);

class!(BRepEdgeDefinition: Base, BREP_EDGE_DEFINITION);

pub static BREP_EDGE_DEFINITION: Class = table!(fusion, "BRepEdgeDefinition", Some(&BASE), &[]);

class!(BRepVertexDefinition: Base, BREP_VERTEX_DEFINITION);

pub static BREP_VERTEX_DEFINITION: Class = table!(
    fusion,
    "BRepVertexDefinition",
    Some(&BASE),
    &[get_set(
        "position",
        |o| BRepVertexDefinition::of(o).position().give(),
        |o, a| BRepVertexDefinition::of(o).set_position(&a.at(0)?)
    )]
);

impl BRepVertexDefinition {
    /// Where it is, in centimetres.
    pub fn position(&self) -> Result<Point3D> {
        self.field("position")
    }

    /// Sets where it is, in centimetres.
    pub fn set_position(&self, position: &Point3D) -> Result<()> {
        self.set_field("position", position.clone())
    }
}
