// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Writes datums with their targets, datum systems, geometric tolerances and their zones.

use super::super::extra::Spot;
use super::super::extra::Thing;
use super::super::write::{Writer, quoted, references};
use super::write::{aspect, described, length, named};
use super::{Datum, DatumReference, Target, TargetShape, Tolerance, ToleranceModifier, Unit, Zone};
use crate::Error;

/// The kinds of datum target and their sizes, in millimetres.
fn shape_of(target: &Target) -> (&'static str, Vec<(&'static str, f64)>) {
    match target.shape {
        TargetShape::Point => ("point", Vec::new()),
        TargetShape::Line(length) => ("line", vec![("target length", length)]),
        TargetShape::Rectangle(x, y) => ("rectangle", vec![("target length", x), ("target width", y)]),
        TargetShape::Circle(diameter) => ("circle", vec![("target diameter", diameter)]),
        TargetShape::Area => ("area", Vec::new()),
    }
}

/// Whether a number is a size: finite and more than 0.
fn is_size(x: f64) -> bool {
    x > 0.0 && x.is_finite()
}

/// Refuses a datum that a file cannot hold.
pub(super) fn check_datum(datum: &Datum) -> Result<(), &'static str> {
    if datum.letter.is_empty() {
        return Err("a datum needs its letter");
    }
    if datum.on.is_empty() && datum.targets.is_empty() {
        return Err("it belongs to nothing: `on` is empty and there are no targets");
    }
    for target in &datum.targets {
        if !shape_of(target).1.iter().all(|(_, size)| is_size(*size)) {
            return Err("the sizes of a datum target have to be more than 0");
        }
        if target.shape == TargetShape::Area && target.on.is_empty() {
            return Err("an area as a datum target needs its face: `on` is empty");
        }
    }
    Ok(())
}

/// Refuses a tolerance that a file cannot hold. `datums` is how many there are.
pub(super) fn check(tolerance: &Tolerance, datums: usize) -> Result<(), &'static str> {
    if !is_size(tolerance.value) {
        return Err("its value has to be more than 0");
    }
    if tolerance.on.is_empty() {
        return Err("it belongs to nothing: `on` is empty");
    }
    if tolerance.kind.needs_datum() && tolerance.datums.is_empty() {
        return Err("this kind of tolerance needs a datum");
    }
    for reference in &tolerance.datums {
        if reference.datums.is_empty() {
            return Err("a compartment without a datum");
        }
        if reference.datums.iter().any(|&number| number >= datums) {
            return Err("it names a datum that is not there");
        }
        if !reference.valued.iter().all(|(_, value)| value.is_finite()) {
            return Err("the value of a datum modifier is not a finite number");
        }
    }
    if !tolerance.projected.is_none_or(is_size) || !tolerance.most.is_none_or(is_size) {
        return Err("a projected length and a largest value have to be more than 0");
    }
    let material = [ToleranceModifier::MaximumMaterial, ToleranceModifier::LeastMaterial];
    if tolerance.most.is_some() && !tolerance.modifiers.iter().any(|one| material.contains(one)) {
        return Err("a largest value needs a material condition");
    }
    if !tolerance.unequal.is_none_or(f64::is_finite) {
        return Err("its shift is not a finite number");
    }
    let sizes = match tolerance.per {
        None => true,
        Some(Unit::Length(x) | Unit::Square(x) | Unit::Circle(x)) => is_size(x),
        Some(Unit::Rectangle(x, y)) => is_size(x) && is_size(y),
    };
    if sizes { Ok(()) } else { Err("the sizes of its piece have to be more than 0") }
}

/// DATUM records with their features and targets. The answer holds the record of each.
pub(super) fn datums(
    writer: &mut Writer,
    datums: &[Datum],
    written: &mut Vec<(Vec<Spot>, u64)>,
) -> Result<Vec<u64>, Error> {
    let mut records = Vec::with_capacity(datums.len());
    for datum in datums {
        let spots = datum.on.iter().chain(datum.targets.iter().flat_map(|target| &target.on));
        let product = spots.map(|spot| spot.product).next().unwrap_or(0);
        let shape = described(writer, product)?;
        let letter = quoted(&datum.letter);
        let own = writer.add(&format!("DATUM('','',#{shape},.F.,{letter})"));
        records.push(own);
        if !datum.on.is_empty() {
            let feature = aspect(writer, "DATUM_FEATURE", &datum.on)?;
            writer.add(&format!("SHAPE_ASPECT_RELATIONSHIP('','',#{feature},#{own})"));
            written.push((datum.on.clone(), feature));
        }
        for target in &datum.targets {
            let target = self::target(writer, target, shape)?;
            writer.add(&format!("SHAPE_ASPECT_RELATIONSHIP('','',#{target},#{own})"));
        }
    }
    Ok(records)
}

fn target(writer: &mut Writer, target: &Target, shape: u64) -> Result<u64, Error> {
    let (kind, sizes) = shape_of(target);
    let number = target.number;
    if target.shape == TargetShape::Area {
        let own = writer.add(&format!("DATUM_TARGET('','{kind}',#{shape},.T.,'{number}')"));
        for spot in &target.on {
            if spot.thing != Thing::Product {
                let record = writer.spot(spot)?;
                let representation = writer.mains[spot.product];
                writer.add(&format!("GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#{own},#{representation},#{record})"));
            }
        }
        return Ok(own);
    }
    let own = writer.add(&format!("PLACED_DATUM_TARGET_FEATURE('','{kind}',#{shape},.T.,'{number}')"));
    if !target.on.is_empty() {
        let faces = aspect(writer, "SHAPE_ASPECT", &target.on)?;
        writer.add(&format!("FEATURE_FOR_DATUM_TARGET_RELATIONSHIP('','',#{faces},#{own})"));
    }
    let property = writer.add(&format!("PROPERTY_DEFINITION('','',#{own})"));
    let mut items: Vec<u64> = sizes.iter().map(|(name, size)| named(writer, name, *size, false, &[])).collect();
    let (origin, z, x) = (target.frame.origin, target.frame.z, target.frame.x);
    let (origin, z, x) = (writer.point(origin), writer.direction(z), writer.direction(x));
    items.push(writer.add(&format!("AXIS2_PLACEMENT_3D('orientation',#{origin},#{z},#{x})")));
    let (items, context) = (references(&items), writer.any_context());
    let placed = writer.add(&format!("SHAPE_REPRESENTATION_WITH_PARAMETERS('',{items},#{context})"));
    writer.add(&format!("SHAPE_DEFINITION_REPRESENTATION(#{property},#{placed})"));
    Ok(own)
}

/// The modifiers of a compartment, or `$`.
fn modifiers(writer: &mut Writer, reference: &DatumReference) -> String {
    let mut list: Vec<String> = reference
        .modifiers
        .iter()
        .map(|modifier| format!("SIMPLE_DATUM_REFERENCE_MODIFIER(.{}.)", modifier.word().to_ascii_uppercase()))
        .collect();
    for (kind, value) in &reference.valued {
        let value = length(writer, *value);
        let kind = kind.word().to_ascii_uppercase();
        list.push(format!("#{}", writer.add(&format!("DATUM_REFERENCE_MODIFIER_WITH_VALUE(.{kind}.,#{value})"))));
    }
    if list.is_empty() { "$".into() } else { format!("({})", list.join(",")) }
}

/// The DATUM_SYSTEM of a tolerance.
fn system(writer: &mut Writer, tolerance: &Tolerance, datums: &[u64], shape: u64) -> u64 {
    let mut compartments = Vec::new();
    for reference in &tolerance.datums {
        let modifiers = modifiers(writer, reference);
        let base = match reference.datums[..] {
            [one] => format!("#{}", datums[one]),
            ref several => {
                let element = |&number: &usize| {
                    let datum = datums[number];
                    writer.add(&format!("DATUM_REFERENCE_ELEMENT('','',#{shape},.F.,#{datum},$)"))
                };
                let elements: Vec<u64> = several.iter().map(element).collect();
                format!("COMMON_DATUM_LIST({})", references(&elements))
            }
        };
        let own = format!("DATUM_REFERENCE_COMPARTMENT('','',#{shape},.F.,{base},{modifiers})");
        compartments.push(writer.add(&own));
    }
    let compartments = references(&compartments);
    writer.add(&format!("DATUM_SYSTEM('','',#{shape},.F.,{compartments})"))
}

/// One geometric tolerance with what it needs. Its record.
pub(super) fn tolerance(writer: &mut Writer, tolerance: &Tolerance, datums: &[u64]) -> Result<u64, Error> {
    let product = tolerance.on.first().map_or(0, |spot| spot.product);
    let shape = described(writer, product)?;
    let value = length(writer, tolerance.value);
    // A tolerance for the whole part names its shape itself
    let whole = tolerance.on.len() == 1 && tolerance.on[0].thing == Thing::Product && !tolerance.all_around;
    let target = if whole {
        shape
    } else if tolerance.all_around {
        let own = writer.add(&format!("ALL_AROUND_SHAPE_ASPECT('','',#{shape},.T.)"));
        for spot in &tolerance.on {
            let member = aspect(writer, "SHAPE_ASPECT", std::slice::from_ref(spot))?;
            writer.add(&format!("SHAPE_ASPECT_RELATIONSHIP('','',#{own},#{member})"));
        }
        own
    } else {
        aspect(writer, "SHAPE_ASPECT", &tolerance.on)?
    };
    // The kinds of the record beside the one that says which property it is, each with its values
    let mut kinds: Vec<(String, String)> = Vec::new();
    if !tolerance.datums.is_empty() {
        let system = system(writer, tolerance, datums, shape);
        kinds.push(("GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE".into(), format!("(#{system})")));
    }
    if let Some(per) = tolerance.per {
        let (first, area) = match per {
            Unit::Length(x) => (x, None),
            Unit::Square(x) => (x, Some((".SQUARE.", None))),
            Unit::Rectangle(x, y) => (x, Some((".RECTANGULAR.", Some(y)))),
            Unit::Circle(x) => (x, Some((".CIRCULAR.", None))),
        };
        let first = length(writer, first);
        kinds.push(("GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT".into(), format!("#{first}")));
        if let Some((shape, second)) = area {
            let second = second.map_or("$".into(), |y| format!("#{}", length(writer, y)));
            kinds.push(("GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT".into(), format!("{shape},{second}")));
        }
    }
    if let Some(most) = tolerance.most {
        let most = length(writer, most);
        kinds.push(("GEOMETRIC_TOLERANCE_WITH_MAXIMUM_TOLERANCE".into(), format!("#{most}")));
    }
    if !tolerance.modifiers.is_empty() {
        let words: Vec<String> =
            tolerance.modifiers.iter().map(|one| format!(".{}.", one.word().to_ascii_uppercase())).collect();
        kinds.push(("GEOMETRIC_TOLERANCE_WITH_MODIFIERS".into(), format!("({})", words.join(","))));
    }
    if let Some(unequal) = tolerance.unequal {
        let unequal = length(writer, unequal);
        kinds.push(("UNEQUALLY_DISPOSED_GEOMETRIC_TOLERANCE".into(), format!("#{unequal}")));
    }
    let kind = tolerance.kind.word();
    let name = quoted(&tolerance.name);
    let own = if kinds.is_empty() {
        writer.add(&format!("{kind}({name},'',#{value},#{target})"))
    } else {
        kinds.push(("GEOMETRIC_TOLERANCE".into(), format!("{name},'',#{value},#{target}")));
        kinds.push((kind.into(), String::new()));
        // The parts of a record of several kinds stand in the order of their names
        kinds.sort();
        let parts: String = kinds.iter().map(|(kind, values)| format!("{kind}({values})")).collect();
        writer.add(&format!("({parts})"))
    };
    if tolerance.zone != Zone::Width || tolerance.projected.is_some() {
        let form = match tolerance.zone {
            Zone::Width => "unknown",
            Zone::Diameter => "cylindrical or circular",
            Zone::Sphere => "spherical",
        };
        let form = writer.add(&format!("TOLERANCE_ZONE_FORM('{form}')"));
        let zone = writer.add(&format!("TOLERANCE_ZONE('','',#{shape},.F.,(#{own}),#{form})"));
        if let Some(projected) = tolerance.projected {
            let end = if whole { aspect(writer, "SHAPE_ASPECT", &tolerance.on)? } else { target };
            let projected = length(writer, projected);
            writer.add(&format!("PROJECTED_ZONE_DEFINITION(#{zone},(),#{end},#{projected})"));
        }
    }
    Ok(own)
}
