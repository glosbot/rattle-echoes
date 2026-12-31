// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Writes a model as STEP text (AP214, automotive design).

use super::chart::is_across;
use super::extra::{Extra, Spot, Thing};
use super::{FACET, Header, attributes, ends, pmi, tree};
use crate::Error;
use crate::exact::{Body, Color, Edge, Face, Loop, Model, Product, Shell};
use crate::json::number_text;
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Matrix, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;

const SCHEMA: &str = "AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }";
/// Of AP242, its first edition: the one that most programs read.
const SCHEMA_242: &str = "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }";

/// The same model and header give the same bytes. There is a time in the file only when `header.time` has one, and the
/// schema is always that of AP214.
///
/// Other programs take `header.accuracy` as the size of the errors that they may make: with 1e-6 in place of the 0.01 of
/// a file from Fusion, OpenCascade's edges came 30 times closer to their faces. But a file that is less exact than it
/// says is read as an open shell. 0 writes 1e-6 for each product, or how far the edges of its bodies are from their faces
/// and corners when that is more; so does an accuracy that a product does not keep. An edge that lies more than 0.02 mm
/// beside its faces or its corners is an error that names the place.
///
/// Faces called `FACET` are flat pieces that stand for a curved face. The header counts them, and the products that have
/// some say so.
///
/// An instance must be moved and turned only: a STEP file has no place that mirrors or enlarges. Curves on surfaces are
/// not written; programs find them from the curves in space.
pub fn write(model: &Model, header: &Header) -> Result<Vec<u8>, Error> {
    write_with(model, header, &Extra::default())
}

/// The same with what stands beside the bodies: single curves and points, layers, materials, properties, dimensions and
/// tolerances. A file with dimensions, tolerances or datums is one of AP242, all others are of AP214. `Extra::traces` are
/// left out: programs find them from the curves in space.
///
/// An error for a `Spot` that the model does not have.
pub fn write_with(model: &Model, header: &Header, extra: &Extra) -> Result<Vec<u8>, Error> {
    check(model)?;
    if !(header.accuracy.is_finite() && header.accuracy >= 0.0) {
        let what = format!("an accuracy of {} mm: it is 0 or more", header.accuracy);
        return Err(Error::new("the header", what));
    }
    let mut writer = Writer::new(!extra.pmi.is_empty());
    let mut shapes = Vec::with_capacity(model.products.len());
    for (number, product) in model.products.iter().enumerate() {
        writer.now = number;
        let least = ends::accuracy(product).map_err(|(gap, p)| Error::new(&product.name, ends::too_far(gap, p)))?;
        // What the header asks for counts as long as it is true
        let is_true = header.accuracy >= least || ends::farthest(&product.bodies).0 <= header.accuracy;
        let accuracy = if header.accuracy > 0.0 && is_true { header.accuracy } else { least };
        shapes.push(writer.shape(product, accuracy)?);
    }
    let mut definitions = Vec::with_capacity(model.products.len());
    let mut names: BTreeMap<&str, usize> = BTreeMap::new();
    for (product, shape) in model.products.iter().zip(&shapes) {
        // Some programs take products with the same identifier for the same product
        let count = names.entry(&product.name).or_default();
        *count += 1;
        let id = if *count == 1 { product.name.clone() } else { format!("{} ({count})", product.name) };
        let own = writer.product(product, &id, shape.main);
        writer.spots.insert(Spot { product: definitions.len(), thing: Thing::Product }, own);
        writer.mains.push(shape.main);
        definitions.push(own);
    }
    let mut count = 0;
    for (i, (product, shape)) in model.products.iter().zip(&shapes).enumerate() {
        for (part, &place) in product.parts.iter().zip(&shape.places) {
            count += 1;
            let ends = [definitions[i], definitions[part.product]];
            writer.instance(count, &part.name, ends, [shape.main, shapes[part.product].main], place);
        }
    }
    attributes::write(&mut writer, extra)?;
    pmi::write(&mut writer, extra)?;
    writer.finish(model, header)
}

/// Everything that `write` relies on: all numbers of products, faces, edges and corners exist, borders are closed.
fn check(model: &Model) -> Result<(), Error> {
    let wrong = |place: &str, what: &str| Err(Error::new(place, what));
    if model.products.is_empty() {
        return wrong("the model", "there is nothing to write");
    }
    for product in &model.products {
        for part in &product.parts {
            if part.product >= model.products.len() {
                return wrong(&part.name, "this part is not in the list of products");
            }
            let Matrix { x, y, z, .. } = part.place;
            let square = [x.dot(x) - 1.0, y.dot(y) - 1.0, z.dot(z) - 1.0, x.dot(y), y.dot(z), z.dot(x)];
            if !square.iter().all(|error| error.abs() < 1e-9) || part.place.determinant() < 0.0 {
                return wrong(&part.name, "a STEP file has no place that mirrors, enlarges or skews a part");
            }
        }
        for body in &product.bodies {
            if let Err(what) = check_body(body) {
                return wrong(&format!("{}/{}", product.name, body.name), what);
            }
        }
    }
    if tree::has_circle(model) { wrong("the parts", "a product is inside itself") } else { Ok(()) }
}

/// The same for one body.
pub fn check_body(body: &Body) -> Result<(), &'static str> {
    if body.shells.is_empty() || body.shells.iter().any(|shell| shell.faces.is_empty()) {
        return Err("the body has no faces");
    }
    if !body.solid && body.shells.len() > 1 {
        return Err("a surface body has one shell");
    }
    if body.solid && body.shells.iter().any(|shell| !shell.closed) {
        return Err("a shell of this solid is open");
    }
    if body.shells.iter().flat_map(|shell| &shell.faces).any(|&face| face as usize >= body.faces.len()) {
        return Err("a shell names a face that the body does not have");
    }
    if body.shells.iter().any(|shell| shell.faces.iter().collect::<BTreeSet<_>>().len() < shell.faces.len()) {
        return Err("a shell names a face twice");
    }
    if !body.edges.iter().all(|edge| edge.curve.start.is_finite() && edge.curve.end.is_finite()) {
        return Err("an edge does not begin or end at a number");
    }
    let corner = |number: u32| (number as usize) < body.corners.len();
    if !body.edges.iter().all(|edge| corner(edge.start) && corner(edge.end)) {
        return Err("an edge names a corner that the body does not have");
    }
    for border in body.faces.iter().flat_map(|face| &face.loops) {
        let sides = match border {
            Loop::Corner(number) if corner(*number) => continue,
            Loop::Corner(_) => return Err("a border names a corner that the body does not have"),
            Loop::Edges(sides) => sides,
        };
        if sides.is_empty() || sides.iter().any(|side| side.edge as usize >= body.edges.len()) {
            return Err("a border names an edge that the body does not have");
        }
        let ends = |i: usize| {
            let (side, edge) = (sides[i % sides.len()], &body.edges[sides[i % sides.len()].edge as usize]);
            if side.forward { [edge.start, edge.end] } else { [edge.end, edge.start] }
        };
        if (0..sides.len()).any(|i| ends(i)[1] != ends(i + 1)[0]) {
            return Err("the edges of a border do not follow each other");
        }
    }
    Ok(())
}

/// What stands for a product: its representation, and the places of its parts in it.
struct Shape {
    main: u64,
    places: Vec<u64>,
}

pub(super) struct Writer {
    text: String,
    count: u64,
    /// Whether the file is one of AP242.
    newer: bool,
    /// The product whose bodies are being written.
    now: usize,
    /// The record of everything that something else can name; of a product its PRODUCT_DEFINITION.
    pub(super) spots: BTreeMap<Spot, u64>,
    /// The representation of each product.
    pub(super) mains: Vec<u64>,
    /// The PRODUCT_DEFINITION_SHAPE of each product.
    pub(super) described: Vec<u64>,
    /// Those of length, angle and solid angle.
    pub(super) units: [u64; 3],
    /// The units with an accuracy, under the bits of this number.
    contexts: BTreeMap<u64, u64>,
    /// The origin with its axes.
    world: u64,
    product_context: u64,
    definition_context: u64,
    /// Under name, color and opacity.
    styles: BTreeMap<(String, [u64; 4]), u64>,
    /// The STYLED_ITEM records: of all that has a color, and of what is hidden.
    pub(super) styled: Vec<u64>,
    /// The same by the record that they style.
    pub(super) styled_of: BTreeMap<u64, u64>,
    /// A number that a file cannot hold, found on the way.
    broken: bool,
}

impl Writer {
    fn new(newer: bool) -> Writer {
        let mut writer = Writer {
            text: String::new(),
            count: 0,
            newer,
            now: 0,
            spots: BTreeMap::new(),
            mains: Vec::new(),
            described: Vec::new(),
            units: [0; 3],
            contexts: BTreeMap::new(),
            world: 0,
            product_context: 0,
            definition_context: 0,
            styles: BTreeMap::new(),
            styled: Vec::new(),
            styled_of: BTreeMap::new(),
            broken: false,
        };
        let w = &mut writer;
        let (about, name, year) = if newer {
            ("managed model based 3d engineering", "ap242_managed_model_based_3d_engineering", 2014)
        } else {
            ("core data for automotive mechanical design processes", "automotive_design", 2000)
        };
        let app = w.add(&format!("APPLICATION_CONTEXT('{about}')"));
        w.add(&format!("APPLICATION_PROTOCOL_DEFINITION('international standard','{name}',{year},#{app})"));
        let length = w.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))");
        let angle = w.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))");
        let solid_angle = w.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())");
        w.units = [length, angle, solid_angle];
        w.product_context = w.add(&format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
        w.definition_context = w.add(&format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"));
        w.world = w.frame(&Frame::WORLD);
        writer
    }

    fn context(&mut self, accuracy: f64) -> u64 {
        if let Some(&known) = self.contexts.get(&accuracy.to_bits()) {
            return known;
        }
        let [length, angle, solid_angle] = self.units;
        let number = self.real(accuracy);
        let number = self.add(&format!(
            "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE({number}),#{length},'distance_accuracy_value','')"
        ));
        let own = self.add(&format!(
            "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{number}))\
             GLOBAL_UNIT_ASSIGNED_CONTEXT((#{length},#{angle},#{solid_angle}))REPRESENTATION_CONTEXT('3D',''))"
        ));
        self.contexts.insert(accuracy.to_bits(), own);
        own
    }

    /// Returns the number of the record.
    pub(super) fn add(&mut self, record: &str) -> u64 {
        self.count += 1;
        self.text.push_str(&format!("#{}={record};\n", self.count));
        self.count
    }

    /// The fewest digits that give the same number back, always with a point.
    pub(super) fn real(&mut self, number: f64) -> String {
        self.broken |= !number.is_finite();
        let text = number_text(number);
        let (digits, power) = text.split_once('e').unwrap_or((&text, ""));
        let point = if digits.contains('.') { "" } else { "." };
        if power.is_empty() { format!("{digits}{point}") } else { format!("{digits}{point}E{power}") }
    }

    pub(super) fn reals(&mut self, numbers: impl IntoIterator<Item = f64>) -> String {
        let texts: Vec<String> = numbers.into_iter().map(|number| self.real(number)).collect();
        format!("({})", texts.join(","))
    }

    pub(super) fn point(&mut self, p: Vec3) -> u64 {
        let numbers = self.reals([p.x, p.y, p.z]);
        self.add(&format!("CARTESIAN_POINT('',{numbers})"))
    }

    pub(super) fn direction(&mut self, v: Vec3) -> u64 {
        let numbers = self.reals([v.x, v.y, v.z]);
        self.add(&format!("DIRECTION('',{numbers})"))
    }

    pub(super) fn frame(&mut self, frame: &Frame) -> u64 {
        let (origin, z, x) = (self.point(frame.origin), self.direction(frame.z), self.direction(frame.x));
        self.add(&format!("AXIS2_PLACEMENT_3D('',#{origin},#{z},#{x})"))
    }

    /// Bodies and places of a product.
    fn shape(&mut self, product: &Product, accuracy: f64) -> Result<Shape, Error> {
        let context = self.context(accuracy);
        let (mut solids, mut sheets) = (Vec::new(), Vec::new());
        for (number, body) in product.bodies.iter().enumerate() {
            let id =
                self.body(body, number).map_err(|what| Error::new(format!("{}/{}", product.name, body.name), what))?;
            if body.solid { solids.push(id) } else { sheets.push(id) }
        }
        let mut places = Vec::with_capacity(product.parts.len());
        for part in &product.parts {
            let Matrix { x, y, z, origin } = part.place;
            places.push(self.frame(&Frame { origin, x, y, z }));
        }
        let mut kinds = Vec::new();
        if !solids.is_empty() {
            kinds.push(("ADVANCED_BREP_SHAPE_REPRESENTATION", solids));
        }
        if !sheets.is_empty() {
            kinds.push(("MANIFOLD_SURFACE_SHAPE_REPRESENTATION", sheets));
        }
        let (name, world) = (quoted(&product.name), self.world);
        let mut represent = |kind: &str, items: &[u64]| {
            let items: Vec<u64> = std::iter::once(world).chain(items.iter().copied()).collect();
            self.add(&format!("{kind}({name},{},#{context})", references(&items)))
        };
        if let ([(kind, items)], true) = (&kinds[..], places.is_empty()) {
            return Ok(Shape { main: represent(kind, items), places });
        }
        let main = represent("SHAPE_REPRESENTATION", &places);
        let others: Vec<u64> = kinds.iter().map(|(kind, items)| represent(kind, items)).collect();
        for other in others {
            self.add(&format!("SHAPE_REPRESENTATION_RELATIONSHIP('','',#{main},#{other})"));
        }
        Ok(Shape { main, places })
    }

    /// Returns the product's PRODUCT_DEFINITION.
    fn product(&mut self, product: &Product, id: &str, shape: u64) -> u64 {
        let (context, name) = (self.product_context, quoted(&product.name));
        let marked = if product.bodies.iter().any(|body| facets(body) > 0) { FACETED } else { "" };
        let id = quoted(id);
        let own = self.add(&format!("PRODUCT({id},{name},'{marked}',(#{context}))"));
        self.add(&format!("PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,(#{own}))"));
        let formation = self.add(&format!("PRODUCT_DEFINITION_FORMATION('','',#{own})"));
        let context = self.definition_context;
        let definition = self.add(&format!("PRODUCT_DEFINITION('design','',#{formation},#{context})"));
        let own = self.add(&format!("PRODUCT_DEFINITION_SHAPE('','',#{definition})"));
        self.described.push(own);
        self.add(&format!("SHAPE_DEFINITION_REPRESENTATION(#{own},#{shape})"));
        definition
    }

    /// One product inside another; the outer one comes first in `definitions` and `shapes`.
    fn instance(&mut self, number: usize, name: &str, definitions: [u64; 2], shapes: [u64; 2], place: u64) {
        let ([outer, inner], world) = (definitions, self.world);
        let name = quoted(name);
        let own = self.add(&format!("NEXT_ASSEMBLY_USAGE_OCCURRENCE('{number}',{name},'',#{outer},#{inner},$)"));
        let own = self.add(&format!("PRODUCT_DEFINITION_SHAPE('','',#{own})"));
        let change = self.add(&format!("ITEM_DEFINED_TRANSFORMATION('','',#{world},#{place})"));
        let relation = self.add(&format!(
            "(REPRESENTATION_RELATIONSHIP('','',#{},#{})REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{change})\
             SHAPE_REPRESENTATION_RELATIONSHIP())",
            shapes[1], shapes[0]
        ));
        self.add(&format!("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{relation},#{own})"));
    }

    fn body(&mut self, body: &Body, number: usize) -> Result<u64, &'static str> {
        let corners: Vec<u64> = body.corners.iter().map(|&corner| self.vertex(corner)).collect();
        let edges: Vec<u64> = body.edges.iter().map(|edge| self.edge(edge, &corners)).collect();
        let mut faces = Vec::with_capacity(body.faces.len());
        for face in &body.faces {
            faces.push(self.face(face, body, &corners, &edges)?);
        }
        let mut shell = |shell: &Shell| {
            let faces: Vec<u64> = shell.faces.iter().map(|&face| faces[face as usize]).collect();
            let kind = if shell.closed { "CLOSED_SHELL" } else { "OPEN_SHELL" };
            self.add(&format!("{kind}('',{})", references(&faces)))
        };
        let shells: Vec<u64> = body.shells.iter().map(&mut shell).collect();
        let name = quoted(&body.name);
        let own = if !body.solid {
            self.add(&format!("SHELL_BASED_SURFACE_MODEL({name},(#{}))", shells[0]))
        } else if shells.len() == 1 {
            self.add(&format!("MANIFOLD_SOLID_BREP({name},#{})", shells[0]))
        } else {
            let mut hollows = Vec::with_capacity(shells.len() - 1);
            for shell in &shells[1..] {
                hollows.push(self.add(&format!("ORIENTED_CLOSED_SHELL('',*,#{shell},.T.)")));
            }
            self.add(&format!("BREP_WITH_VOIDS({name},#{},{})", shells[0], references(&hollows)))
        };
        self.style(own, body.color.as_ref());
        let product = self.now;
        let mut note = |thing: Thing, id: u64| self.spots.insert(Spot { product, thing }, id);
        note(Thing::Body(number), own);
        faces.iter().enumerate().for_each(|(i, id)| _ = note(Thing::Face(number, i as u32), *id));
        edges.iter().enumerate().for_each(|(i, id)| _ = note(Thing::Edge(number, i as u32), *id));
        corners.iter().enumerate().for_each(|(i, id)| _ = note(Thing::Corner(number, i as u32), *id));
        Ok(own)
    }

    /// The record of something that is written already.
    pub(super) fn spot(&self, spot: &Spot) -> Result<u64, Error> {
        let missing = || Error::new(format!("{spot:?}"), "the model does not have this, so nothing can belong to it");
        self.spots.get(spot).copied().ok_or_else(missing)
    }

    /// The record of the origin with its axes.
    pub(super) fn world(&self) -> u64 {
        self.world
    }

    /// The context of the representations that are written already.
    pub(super) fn any_context(&self) -> u64 {
        self.contexts.values().next().copied().unwrap_or(0)
    }

    fn vertex(&mut self, corner: Vec3) -> u64 {
        let point = self.point(corner);
        self.add(&format!("VERTEX_POINT('',#{point})"))
    }

    fn edge(&mut self, edge: &Edge, corners: &[u64]) -> u64 {
        let forward = edge.curve.start < edge.curve.end;
        let curve = self.curve(&edge.curve);
        let (from, to) = (corners[edge.start as usize], corners[edge.end as usize]);
        self.add(&format!("EDGE_CURVE('',#{from},#{to},#{curve},{})", flag(forward)))
    }

    /// The curve of a segment; of a spline only the piece that is used.
    pub(super) fn curve(&mut self, segment: &Segment) -> u64 {
        let Segment { curve, start, end } = segment;
        let forward = start < end;
        match curve {
            Curve::Line { origin, direction } => {
                let (origin, direction) = (self.point(*origin), self.direction(*direction));
                let vector = self.add(&format!("VECTOR('',#{direction},1.)"));
                self.add(&format!("LINE('',#{origin},#{vector})"))
            }
            Curve::Circle { frame, radius } => {
                let (frame, radius) = (self.frame(frame), self.real(*radius));
                self.add(&format!("CIRCLE('',#{frame},{radius})"))
            }
            Curve::Ellipse { frame, major, minor } => {
                let (frame, major, minor) = (self.frame(frame), self.real(*major), self.real(*minor));
                self.add(&format!("ELLIPSE('',#{frame},{major},{minor})"))
            }
            Curve::Spline(spline) => {
                let (low, high) = if forward { (*start, *end) } else { (*end, *start) };
                // Only the piece that is used, so that nobody has to search for its ends
                let whole = spline.domain();
                let small = 1e-12 * (whole.1 - whole.0);
                if low - whole.0 < small && whole.1 - high < small {
                    self.spline(spline)
                } else {
                    self.spline(&spline.piece(low, high))
                }
            }
        }
    }

    fn face(&mut self, face: &Face, body: &Body, corners: &[u64], edges: &[u64]) -> Result<u64, &'static str> {
        let outer = outer(face, body);
        let mut bounds = Vec::with_capacity(face.loops.len());
        for (i, border) in face.loops.iter().enumerate() {
            let own = match border {
                Loop::Corner(corner) => self.add(&format!("VERTEX_LOOP('',#{})", corners[*corner as usize])),
                Loop::Edges(sides) => {
                    let mut own = Vec::with_capacity(sides.len());
                    for side in sides {
                        let (edge, forward) = (edges[side.edge as usize], flag(side.forward));
                        own.push(self.add(&format!("ORIENTED_EDGE('',*,*,#{edge},{forward})")));
                    }
                    self.add(&format!("EDGE_LOOP('',{})", references(&own)))
                }
            };
            let kind = if outer == Some(i) { "FACE_OUTER_BOUND" } else { "FACE_BOUND" };
            bounds.push(self.add(&format!("{kind}('',#{own},.T.)")));
        }
        if bounds.is_empty() {
            // A face needs a border, so a whole ball gets one of its points
            let point = match &face.surface {
                Surface::Sphere { .. } => face.surface.point(0.0, FRAC_PI_2),
                Surface::Torus { .. } => face.surface.point(0.0, 0.0),
                Surface::Spline(spline) => spline.point(spline.domain_u().0, spline.domain_v().0),
                _ => return Err("a face without a border on a surface without end"),
            };
            let vertex = self.vertex(point);
            let own = self.add(&format!("VERTEX_LOOP('',#{vertex})"));
            bounds.push(self.add(&format!("FACE_BOUND('',#{own},.T.)")));
        }
        let surface = self.surface(&face.surface, face, body);
        let (name, bounds) = (quoted(&face.name), references(&bounds));
        let sense = flag(face.flipped == is_across(face, &body.edges));
        let own = self.add(&format!("ADVANCED_FACE({name},{bounds},#{surface},{sense})"));
        self.style(own, face.color.as_ref());
        Ok(own)
    }

    fn surface(&mut self, surface: &Surface, face: &Face, body: &Body) -> u64 {
        match surface {
            Surface::Plane { frame } => {
                let frame = self.frame(frame);
                self.add(&format!("PLANE('',#{frame})"))
            }
            Surface::Cylinder { frame, radius } => {
                let (frame, radius) = (self.frame(frame), self.real(*radius));
                self.add(&format!("CYLINDRICAL_SURFACE('',#{frame},{radius})"))
            }
            Surface::Cone { frame, radius, half_angle } => {
                let (frame, radius, half_angle) = upright(frame, *radius, *half_angle, face, body);
                let (frame, radius, half_angle) = (self.frame(&frame), self.real(radius), self.real(half_angle));
                self.add(&format!("CONICAL_SURFACE('',#{frame},{radius},{half_angle})"))
            }
            Surface::Sphere { frame, radius } => {
                let (frame, radius) = (self.frame(frame), self.real(*radius));
                self.add(&format!("SPHERICAL_SURFACE('',#{frame},{radius})"))
            }
            Surface::Torus { frame, major, minor } => {
                let (frame, major, minor) = (self.frame(frame), self.real(*major), self.real(*minor));
                self.add(&format!("TOROIDAL_SURFACE('',#{frame},{major},{minor})"))
            }
            Surface::Spline(spline) => self.spline_surface(spline),
        }
    }

    pub(super) fn spline(&mut self, spline: &Spline) -> u64 {
        let points: Vec<u64> = spline.points.iter().map(|&p| self.point(p)).collect();
        let closed = flag(spline.points.first() == spline.points.last());
        let base = format!("{},{},.UNSPECIFIED.,{closed},.F.", spline.degree, references(&points));
        let (counts, values) = self.knots(&spline.knots);
        let knots = format!("{counts},{values},.UNSPECIFIED.");
        if spline.weights.is_empty() {
            return self.add(&format!("B_SPLINE_CURVE_WITH_KNOTS('',{base},{knots})"));
        }
        let weights = self.reals(spline.weights.iter().copied());
        self.add(&format!(
            "(BOUNDED_CURVE()B_SPLINE_CURVE({base})B_SPLINE_CURVE_WITH_KNOTS({knots})CURVE()\
             GEOMETRIC_REPRESENTATION_ITEM()RATIONAL_B_SPLINE_CURVE({weights})REPRESENTATION_ITEM(''))"
        ))
    }

    fn spline_surface(&mut self, spline: &SplineSurface) -> u64 {
        let (count_u, count_v) = (spline.count_u(), spline.count_v());
        let points: Vec<u64> = spline.points.iter().map(|&p| self.point(p)).collect();
        let rows: Vec<String> = points.chunks(count_v).map(references).collect();
        let row = |i: usize| &spline.points[i * count_v..(i + 1) * count_v];
        let closed_u = flag(row(0) == row(count_u - 1));
        let closed_v = flag((0..count_u).all(|i| row(i)[0] == row(i)[count_v - 1]));
        let base = format!(
            "{},{},({}),.UNSPECIFIED.,{closed_u},{closed_v},.F.",
            spline.degree_u,
            spline.degree_v,
            rows.join(",")
        );
        let ((counts_u, values_u), (counts_v, values_v)) = (self.knots(&spline.knots_u), self.knots(&spline.knots_v));
        let knots = format!("{counts_u},{counts_v},{values_u},{values_v},.UNSPECIFIED.");
        if spline.weights.is_empty() {
            return self.add(&format!("B_SPLINE_SURFACE_WITH_KNOTS('',{base},{knots})"));
        }
        let weights: Vec<String> = spline.weights.chunks(count_v).map(|row| self.reals(row.iter().copied())).collect();
        self.add(&format!(
            "(BOUNDED_SURFACE()B_SPLINE_SURFACE({base})B_SPLINE_SURFACE_WITH_KNOTS({knots})\
             GEOMETRIC_REPRESENTATION_ITEM()RATIONAL_B_SPLINE_SURFACE(({}))REPRESENTATION_ITEM('')SURFACE())",
            weights.join(",")
        ))
    }

    /// Each knot once: how often it counts, and its value.
    fn knots(&mut self, knots: &[f64]) -> (String, String) {
        let mut each: Vec<(usize, f64)> = Vec::new();
        for &knot in knots {
            match each.last_mut() {
                Some((count, last)) if *last == knot => *count += 1,
                _ => each.push((1, knot)),
            }
        }
        let counts: Vec<String> = each.iter().map(|(count, _)| count.to_string()).collect();
        (format!("({})", counts.join(",")), self.reals(each.into_iter().map(|(_, knot)| knot)))
    }

    fn style(&mut self, item: u64, color: Option<&Color>) {
        let Some(color) = color else {
            return;
        };
        let [r, g, b] = color.rgb;
        let key = (color.name.clone(), [r, g, b, color.opacity].map(f64::to_bits));
        let style = if let Some(&style) = self.styles.get(&key) {
            style
        } else {
            let numbers = [self.real(r), self.real(g), self.real(b)].join(",");
            let own = self.add(&format!("COLOUR_RGB({},{numbers})", quoted(&color.name)));
            let mut sides = Vec::new();
            if color.opacity < 1.0 {
                let clear = self.real(1.0 - color.opacity);
                let clear = self.add(&format!("SURFACE_STYLE_TRANSPARENT({clear})"));
                sides.push(
                    self.add(&format!("SURFACE_STYLE_RENDERING_WITH_PROPERTIES(.NORMAL_SHADING.,#{own},(#{clear}))")),
                );
            }
            let own = self.add(&format!("FILL_AREA_STYLE_COLOUR('',#{own})"));
            let own = self.add(&format!("FILL_AREA_STYLE('',(#{own}))"));
            sides.insert(0, self.add(&format!("SURFACE_STYLE_FILL_AREA(#{own})")));
            let own = self.add(&format!("SURFACE_SIDE_STYLE('',{})", references(&sides)));
            let own = self.add(&format!("SURFACE_STYLE_USAGE(.BOTH.,#{own})"));
            let own = self.add(&format!("PRESENTATION_STYLE_ASSIGNMENT((#{own}))"));
            self.styles.insert(key, own);
            own
        };
        let own = self.add(&format!("STYLED_ITEM('',(#{style}),#{item})"));
        self.styled.push(own);
        self.styled_of.insert(item, own);
    }

    fn finish(mut self, model: &Model, header: &Header) -> Result<Vec<u8>, Error> {
        // Colors belong to no product; each file has one with a context
        if let (false, Some(context)) = (self.styled.is_empty(), self.contexts.values().next().copied()) {
            let items = references(&self.styled);
            self.add(&format!("MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',{items},#{context})"));
        }
        if self.broken {
            return Err(Error::new("the model", "a number in it is not a number or infinite"));
        }
        let bodies = || model.products.iter().flat_map(|product| &product.bodies);
        let all: usize = bodies().map(|body| body.faces.len()).sum();
        let about = match bodies().map(facets).sum::<usize>() {
            0 => "exact faces".to_string(),
            flat => format!("{flat} of {all} faces are {FACETED}"),
        };
        let (name, time, program) = (quoted(&header.name), quoted(&header.time), quoted(&header.system));
        let schema = if self.newer { SCHEMA_242 } else { SCHEMA };
        let mut text = format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(({},'length unit millimetre'),'2;1');\n\
             FILE_NAME({name},{time},(''),(''),{program},{program},'');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;\n",
            quoted(&about)
        );
        text.push_str(&self.text);
        text.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
        Ok(text.into_bytes())
    }
}

const FACETED: &str = "flat facets that stand for curved ones";

fn facets(body: &Body) -> usize {
    body.faces.iter().filter(|face| face.name == FACET).count()
}

/// The border around a face, where there is one: the only one, the one with a seam, or on a plane the one that encloses
/// the most.
pub fn outer(face: &Face, body: &Body) -> Option<usize> {
    if let [Loop::Edges(_)] = &face.loops[..] {
        return Some(0);
    }
    let has_seam = |border: &Loop| {
        let Loop::Edges(sides) = border else { return false };
        let mut edges: Vec<u32> = sides.iter().map(|side| side.edge).collect();
        edges.sort_unstable();
        edges.windows(2).any(|two| two[0] == two[1])
    };
    if let Some(number) = face.loops.iter().position(has_seam) {
        return Some(number);
    }
    let Surface::Plane { frame } = &face.surface else {
        return None;
    };
    let mut best = (0.0, None);
    for (i, border) in face.loops.iter().enumerate() {
        let Loop::Edges(sides) = border else { continue };
        let mut points = Vec::new();
        for side in sides {
            let Segment { curve, start, end } = &body.edges[side.edge as usize].curve;
            let steps = if matches!(curve, Curve::Line { .. }) { 1 } else { 16 };
            let (from, to) = if side.forward { (start, end) } else { (end, start) };
            points.extend((0..steps).map(|k| frame.local(curve.point(from + (to - from) * k as f64 / steps as f64))));
        }
        let twice = |i: usize| {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            a.x * b.y - a.y * b.x
        };
        let area = (0..points.len()).map(twice).sum::<f64>().abs();
        if area > best.0 {
            best = (area, Some(i));
        }
    }
    best.1
}

/// A cone as a STEP file wants it: wider along the axis, and with the face on the side of the tip where the radius
/// grows.
pub fn upright(frame: &Frame, radius: f64, half_angle: f64, face: &Face, body: &Body) -> (Frame, f64, f64) {
    let slope = half_angle.tan();
    let mut out = (0.0f64, 0.0);
    for border in &face.loops {
        let mut see = |p: Vec3| {
            let size = radius + (p - frame.origin).dot(frame.z) * slope;
            if size.abs() > out.0 {
                out = (size.abs(), size);
            }
        };
        match border {
            Loop::Corner(corner) => see(body.corners[*corner as usize]),
            Loop::Edges(sides) => {
                for side in sides {
                    let Segment { curve, start, end } = &body.edges[side.edge as usize].curve;
                    [0.0, 0.5, 1.0].iter().for_each(|part| see(curve.point(start + (end - start) * part)));
                }
            }
        }
    }
    let turned = |frame: &Frame| Frame { y: -frame.y, z: -frame.z, ..*frame };
    let (mut frame, mut radius, mut half_angle) = (*frame, radius, half_angle);
    if out.1 < 0.0 {
        // Behind the tip: seen the other way round, the same cone has a radius there, and u is 0 where it was
        (frame, radius) = (Frame { x: -frame.x, z: -frame.z, ..frame }, -radius);
    }
    if half_angle < 0.0 {
        (frame, half_angle) = (turned(&frame), -half_angle);
    }
    if radius < 0.0 {
        frame.origin = frame.origin - frame.z * (radius / half_angle.tan());
        radius = 0.0;
    }
    (frame, radius, half_angle)
}

pub(super) fn flag(yes: bool) -> &'static str {
    if yes { ".T." } else { ".F." }
}

pub(super) fn references(ids: &[u64]) -> String {
    let ids: Vec<String> = ids.iter().map(|id| format!("#{id}")).collect();
    format!("({})", ids.join(","))
}

/// A text in quotes, with letters beyond ASCII as `\X2\00E9\X0\`.
pub(super) fn quoted(text: &str) -> String {
    let mut out = String::from("'");
    for c in text.chars() {
        match c {
            '\'' => out.push_str("''"),
            '\\' => out.push_str("\\\\"),
            ' '..='~' => out.push(c),
            _ => {
                out.push_str("\\X2\\");
                for unit in c.encode_utf16(&mut [0; 2]) {
                    out.push_str(&format!("{unit:04X}"));
                }
                out.push_str("\\X0\\");
            }
        }
    }
    out.push('\'');
    out
}
