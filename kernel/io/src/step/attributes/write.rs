// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Writes what stands beside the bodies, as `read` understands it and as AP214 and AP242 programs write it.

use super::super::extra::{Document, Extra, Property, Shape, Single, Spot, Thing, Value};
use super::super::write::{Writer, flag, quoted, references};
use crate::Error;
use crate::exact::Color;
use geom::Segment;
use std::collections::{BTreeMap, BTreeSet};

/// The property definitions whose names mean something of their own.
const RESERVED: [&str; 3] = ["material property", "document property", "geometric validation property"];

/// Records that several things share.
#[derive(Default)]
struct Shared {
    /// The SHAPE_ASPECT of a detail.
    aspects: BTreeMap<Spot, u64>,
    /// The units of areas and volumes.
    units: BTreeMap<u32, u64>,
    density: Option<u64>,
}

/// Writes them behind the bodies.
pub fn write(writer: &mut Writer, extra: &Extra) -> Result<(), Error> {
    let mut shared = Shared::default();
    singles(writer, &extra.singles)?;
    materials(writer, extra, &mut shared)?;
    for property in &extra.properties {
        write_property(writer, property, &mut shared)?;
    }
    documents(writer, &extra.documents)?;
    let hidden: BTreeSet<Spot> = extra.hidden.iter().copied().collect();
    let layers = layers(writer, extra)?;
    let mut unseen = Vec::new();
    let mut records = Vec::new();
    for spot in &extra.hidden {
        records.extend(items(writer, spot)?);
    }
    let mut done = BTreeSet::new();
    for item in records.into_iter().filter(|&item| done.insert(item)) {
        let styled = match writer.styled_of.get(&item) {
            Some(&styled) => styled,
            None => {
                let none = writer.add("PRESENTATION_STYLE_ASSIGNMENT((NULL_STYLE(.NULL.)))");
                let own = writer.add(&format!("STYLED_ITEM('',(#{none}),#{item})"));
                writer.styled.push(own);
                writer.styled_of.insert(item, own);
                own
            }
        };
        unseen.push(styled);
    }
    for (layer, record) in extra.layers.iter().zip(layers) {
        if !layer.on.is_empty() && layer.on.iter().all(|spot| hidden.contains(spot)) {
            unseen.push(record);
        }
    }
    if !unseen.is_empty() {
        writer.add(&format!("INVISIBILITY({})", references(&unseen)));
    }
    Ok(())
}

/// The records that a layer or a style names for a spot: of a product its representation, and then its bodies and
/// single things, for programs that know no layer of a representation.
fn items(writer: &Writer, spot: &Spot) -> Result<Vec<u64>, Error> {
    let record = writer.spot(spot)?;
    if spot.thing != Thing::Product {
        return Ok(vec![record]);
    }
    let in_it =
        |other: &Spot| other.product == spot.product && matches!(other.thing, Thing::Body(_) | Thing::Single(_));
    let inside = writer.spots.iter().filter(|(other, _)| in_it(other)).map(|(_, &record)| record);
    Ok(std::iter::once(writer.mains[spot.product]).chain(inside).collect())
}

fn layers(writer: &mut Writer, extra: &Extra) -> Result<Vec<u64>, Error> {
    let mut records = Vec::with_capacity(extra.layers.len());
    for layer in &extra.layers {
        let mut items = Vec::with_capacity(layer.on.len());
        for spot in &layer.on {
            for record in self::items(writer, spot)? {
                if !items.contains(&record) {
                    items.push(record);
                }
            }
        }
        let (name, about, items) = (quoted(&layer.name), quoted(&layer.about), references(&items));
        records.push(writer.add(&format!("PRESENTATION_LAYER_ASSIGNMENT({name},{about},{items})")));
    }
    Ok(records)
}

/// The curves and points of each product, in a representation of their own beside that of its bodies.
fn singles(writer: &mut Writer, singles: &[Single]) -> Result<(), Error> {
    let mut styles: BTreeMap<(bool, String, [u64; 3]), u64> = BTreeMap::new();
    let mut sets: BTreeMap<usize, Vec<u64>> = BTreeMap::new();
    for (number, single) in singles.iter().enumerate() {
        if single.product >= writer.mains.len() {
            return Err(Error::new(format!("single curve or point {number}"), "its product is not in the model"));
        }
        let name = quoted(&single.name);
        let mut of_it = Vec::new();
        let (own, point) = match &single.shape {
            Shape::Point(p) => {
                let numbers = writer.reals([p.x, p.y, p.z]);
                (writer.add(&format!("CARTESIAN_POINT({name},{numbers})")), true)
            }
            Shape::Curve(pieces) => (curve(writer, &name, pieces, number, &mut of_it)?, false),
        };
        if let Some(color) = &single.color {
            line_style(writer, &mut styles, own, point, color);
            // Some programs look for the color of a chain at its pieces
            for &piece in &of_it {
                line_style(writer, &mut styles, piece, point, color);
            }
        }
        let product = single.product;
        writer.spots.insert(Spot { product, thing: Thing::Single(number) }, own);
        sets.entry(product).or_default().push(own);
    }
    for (product, items) in sets {
        let (context, world) = (writer.any_context(), writer.world());
        let set = writer.add(&format!("GEOMETRIC_CURVE_SET('',{})", references(&items)));
        let own = writer
            .add(&format!("GEOMETRICALLY_BOUNDED_WIREFRAME_SHAPE_REPRESENTATION('',(#{world},#{set}),#{context})"));
        let main = writer.mains[product];
        writer.add(&format!("SHAPE_REPRESENTATION_RELATIONSHIP('','',#{main},#{own})"));
    }
    Ok(())
}

/// One TRIMMED_CURVE, or a COMPOSITE_CURVE of several, whose numbers go into `chained`.
fn curve(
    writer: &mut Writer,
    name: &str,
    pieces: &[Segment],
    number: usize,
    chained: &mut Vec<u64>,
) -> Result<u64, Error> {
    let wrong = |what: &str| Error::new(format!("single curve {number}"), what);
    if pieces.is_empty() {
        return Err(wrong("it has no pieces"));
    }
    let own_name = if pieces.len() == 1 { name } else { "''" };
    let mut trimmed = Vec::with_capacity(pieces.len());
    for piece in pieces {
        let (from, to) = (piece.start, piece.end);
        if from == to {
            return Err(wrong("a piece of it has no length"));
        }
        let basis = writer.curve(piece);
        let (a, b) = (writer.point(piece.curve.point(from)), writer.point(piece.curve.point(to)));
        let (from_text, to_text) = (writer.real(from), writer.real(to));
        trimmed.push(writer.add(&format!(
            "TRIMMED_CURVE({own_name},#{basis},(#{a},PARAMETER_VALUE({from_text})),(#{b},PARAMETER_VALUE({to_text})),\
             {},.PARAMETER.)",
            flag(from < to)
        )));
    }
    if let [one] = trimmed[..] {
        return Ok(one);
    }
    chained.extend(&trimmed);
    let segments: Vec<u64> = trimmed
        .iter()
        .map(|piece| writer.add(&format!("COMPOSITE_CURVE_SEGMENT(.CONTINUOUS.,.T.,#{piece})")))
        .collect();
    Ok(writer.add(&format!("COMPOSITE_CURVE({name},{},.F.)", references(&segments))))
}

fn line_style(
    writer: &mut Writer,
    styles: &mut BTreeMap<(bool, String, [u64; 3]), u64>,
    item: u64,
    point: bool,
    color: &Color,
) {
    let key = (point, color.name.clone(), color.rgb.map(f64::to_bits));
    let style = match styles.get(&key) {
        Some(&style) => style,
        None => {
            let [r, g, b] = color.rgb;
            let numbers = [writer.real(r), writer.real(g), writer.real(b)].join(",");
            let own = writer.add(&format!("COLOUR_RGB({},{numbers})", quoted(&color.name)));
            let own = if point {
                writer.add(&format!("POINT_STYLE('',MARKER_TYPE(.DOT.),POSITIVE_LENGTH_MEASURE(1.),#{own})"))
            } else {
                let font = writer.add("DRAUGHTING_PRE_DEFINED_CURVE_FONT('continuous')");
                writer.add(&format!("CURVE_STYLE('',#{font},POSITIVE_LENGTH_MEASURE(0.1),#{own})"))
            };
            let own = writer.add(&format!("PRESENTATION_STYLE_ASSIGNMENT((#{own}))"));
            styles.insert(key, own);
            own
        }
    };
    let own = writer.add(&format!("STYLED_ITEM('',(#{style}),#{item})"));
    writer.styled.push(own);
    writer.styled_of.insert(item, own);
}

/// What a property is defined on: of a product `whole`, of anything else a SHAPE_ASPECT that names it.
fn definition(writer: &mut Writer, shared: &mut Shared, spot: &Spot, of_shape: bool) -> Result<u64, Error> {
    let record = writer.spot(spot)?;
    if spot.thing == Thing::Product {
        return Ok(if of_shape { writer.described[spot.product] } else { record });
    }
    if let Some(&aspect) = shared.aspects.get(spot) {
        return Ok(aspect);
    }
    let shape = writer.described[spot.product];
    let aspect = writer.add(&format!("SHAPE_ASPECT('','',#{shape},.F.)"));
    let property = writer
        .add(&format!("PROPERTY_DEFINITION('shape with specific properties','properties for subshape',#{aspect})"));
    let context = writer.any_context();
    let representation = writer.add(&format!("SHAPE_REPRESENTATION('',(#{record}),#{context})"));
    writer.add(&format!("SHAPE_DEFINITION_REPRESENTATION(#{property},#{representation})"));
    shared.aspects.insert(*spot, aspect);
    Ok(aspect)
}

/// A representation of one item, joined to a property definition.
fn represent(writer: &mut Writer, property: u64, name: &str, item: u64) {
    let context = writer.any_context();
    let own = writer.add(&format!("REPRESENTATION({name},(#{item}),#{context})"));
    writer.add(&format!("PROPERTY_DEFINITION_REPRESENTATION(#{property},#{own})"));
}

/// Grams per cubic centimetre.
fn density_unit(writer: &mut Writer, shared: &mut Shared) -> u64 {
    if let Some(unit) = shared.density {
        return unit;
    }
    let gram = writer.add("(MASS_UNIT()NAMED_UNIT(*)SI_UNIT($,.GRAM.))");
    let centimetre = writer.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.CENTI.,.METRE.))");
    let mass = writer.add(&format!("DERIVED_UNIT_ELEMENT(#{gram},1.)"));
    let length = writer.add(&format!("DERIVED_UNIT_ELEMENT(#{centimetre},-3.)"));
    let unit = writer.add(&format!("DERIVED_UNIT((#{mass},#{length}))"));
    shared.density = Some(unit);
    unit
}

fn materials(writer: &mut Writer, extra: &Extra, shared: &mut Shared) -> Result<(), Error> {
    for material in &extra.materials {
        if material.on.is_empty() {
            return Err(Error::new(format!("the material {}", material.name), "nothing is made of it"));
        }
        for spot in &material.on {
            let target = definition(writer, shared, spot, false)?;
            let (name, about) = (quoted(&material.name), quoted(&material.about));
            let item = writer.add(&format!("DESCRIPTIVE_REPRESENTATION_ITEM({name},{about})"));
            let own = writer.add(&format!("PROPERTY_DEFINITION('material property','material name',#{target})"));
            represent(writer, own, "'material name'", item);
            if let Some(density) = material.density {
                let unit = density_unit(writer, shared);
                let number = writer.real(density);
                let item = writer
                    .add(&format!("MEASURE_REPRESENTATION_ITEM('DENSITY',POSITIVE_RATIO_MEASURE({number}),#{unit})"));
                let own = writer.add(&format!("PROPERTY_DEFINITION('material property','density',#{target})"));
                represent(writer, own, "'density'", item);
            }
        }
    }
    Ok(())
}

/// A length to the power 1, 2 or 3 in millimetres.
fn length_unit(writer: &mut Writer, shared: &mut Shared, power: u32) -> u64 {
    let millimetre = writer.units[0];
    if power == 1 {
        return millimetre;
    }
    if let Some(&unit) = shared.units.get(&power) {
        return unit;
    }
    let element = writer.add(&format!("DERIVED_UNIT_ELEMENT(#{millimetre},{power}.)"));
    let unit = writer.add(&format!("DERIVED_UNIT((#{element}))"));
    shared.units.insert(power, unit);
    unit
}

/// A MEASURE_REPRESENTATION_ITEM of a length to a power.
fn measured(writer: &mut Writer, shared: &mut Shared, name: &str, kind: &str, x: f64, power: u32) -> u64 {
    let unit = length_unit(writer, shared, power);
    let number = writer.real(x);
    writer.add(&format!("MEASURE_REPRESENTATION_ITEM({name},{kind}({number}),#{unit})"))
}

fn write_property(writer: &mut Writer, property: &Property, shared: &mut Shared) -> Result<(), Error> {
    // Volume, area and centroid by which a file is checked have names that all programs know
    let check = match (&property.value, property.name.as_str()) {
        (Value::Volume(_), "volume measure") => Some("volume"),
        (Value::Area(_), "surface area measure") => Some("surface area"),
        (Value::Place(_), "centre point") => Some("centroid"),
        _ => None,
    };
    let target = definition(writer, shared, &property.on, true)?;
    let name = quoted(&property.name);
    let item = match &property.value {
        Value::Length(x) => measured(writer, shared, &name, "LENGTH_MEASURE", *x, 1),
        Value::Area(x) => measured(writer, shared, &name, "AREA_MEASURE", *x, 2),
        Value::Volume(x) => measured(writer, shared, &name, "VOLUME_MEASURE", *x, 3),
        Value::Text(text) => writer.add(&format!("DESCRIPTIVE_REPRESENTATION_ITEM({name},{})", quoted(text))),
        Value::Number(x) => {
            let number = writer.real(*x);
            writer.add(&format!("VALUE_REPRESENTATION_ITEM({name},NUMERIC_MEASURE({number}))"))
        }
        Value::Place(p) => {
            let numbers = writer.reals([p.x, p.y, p.z]);
            writer.add(&format!("CARTESIAN_POINT({name},{numbers})"))
        }
    };
    let (own, representation) = match check {
        Some(what) => {
            let what = quoted(what);
            let own = writer.add(&format!("PROPERTY_DEFINITION('geometric validation property',{what},#{target})"));
            (own, what)
        }
        None => {
            let reserved = RESERVED.iter().any(|one| property.name.eq_ignore_ascii_case(one))
                || property.name.to_lowercase().starts_with("pmi")
                || property.name.contains('_');
            let own_name = if reserved { quoted("user defined attribute") } else { name.clone() };
            let general = writer.add(&format!("GENERAL_PROPERTY('',{name},$)"));
            let own = writer.add(&format!("PROPERTY_DEFINITION({own_name},'user defined attribute',#{target})"));
            writer.add(&format!("GENERAL_PROPERTY_ASSOCIATION('user defined attribute',$,#{general},#{own})"));
            (own, quoted("user defined attribute"))
        }
    };
    represent(writer, own, &representation, item);
    Ok(())
}

fn documents(writer: &mut Writer, documents: &[Document]) -> Result<(), Error> {
    if documents.is_empty() {
        return Ok(());
    }
    let kind = writer.add("DOCUMENT_TYPE('')");
    let role = writer.add("IDENTIFICATION_ROLE('external document id and location',$)");
    let context = writer.add("REPRESENTATION_CONTEXT('','document parameters')");
    for document in documents {
        let name = quoted(&document.name);
        let own = writer.add(&format!("DOCUMENT_FILE({name},'',$,#{kind},'',$)"));
        writer.add(&format!("DOCUMENT_REPRESENTATION_TYPE('digital',#{own})"));
        if !document.about.is_empty() {
            let about = quoted(&document.about);
            let property = writer.add(&format!("PROPERTY_DEFINITION('document property','',#{own})"));
            let item = writer.add(&format!("DESCRIPTIVE_REPRESENTATION_ITEM('data format',{about})"));
            let representation = writer.add(&format!("REPRESENTATION('document format',(#{item}),#{context})"));
            writer.add(&format!("PROPERTY_DEFINITION_REPRESENTATION(#{property},#{representation})"));
        }
        let source = writer.add(&format!("EXTERNAL_SOURCE(IDENTIFIER({name}))"));
        writer.add(&format!("APPLIED_EXTERNAL_IDENTIFICATION_ASSIGNMENT({name},#{role},#{source},(#{own}))"));
        if !document.on.is_empty() {
            let mut items = Vec::with_capacity(document.on.len());
            for spot in &document.on {
                items.push(writer.spot(spot)?);
            }
            writer.add(&format!("APPLIED_DOCUMENT_REFERENCE(#{own},'',{})", references(&items)));
        }
    }
    Ok(())
}
