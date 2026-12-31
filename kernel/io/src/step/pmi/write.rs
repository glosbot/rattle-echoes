// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Writes dimensions, tolerances and datums: the shape aspects to which they belong and the dimensions. Datums and
//! tolerances are in `write_tolerances`, the drawn notes in `write_notes`.

use super::super::extra::{Extra, Spot, Thing};
use super::super::write::{Writer, quoted, references};
use super::read::WHOLE;
use super::{AngleSide, Dimension, DimensionKind, Limits, write_notes, write_tolerances};
use crate::Error;

/// Writes them behind the bodies.
pub(in crate::step) fn write(writer: &mut Writer, extra: &Extra) -> Result<(), Error> {
    let pmi = &extra.pmi;
    // Everything is looked at before the first record is written
    for (number, datum) in pmi.datums.iter().enumerate() {
        write_tolerances::check_datum(datum).map_err(|what| wrong("datum", number, &datum.letter, what))?;
    }
    for (number, dimension) in pmi.dimensions.iter().enumerate() {
        check(dimension).map_err(|what| wrong("dimension", number, &dimension.name, what))?;
    }
    for (number, one) in pmi.tolerances.iter().enumerate() {
        write_tolerances::check(one, pmi.datums.len()).map_err(|what| wrong("tolerance", number, &one.name, what))?;
    }
    for (number, note) in pmi.notes.iter().enumerate() {
        write_notes::check(note, writer.mains.len()).map_err(|what| wrong("note", number, &note.name, what))?;
    }
    // What has been written for which spots, so that a note can be linked to it
    let mut written = Vec::new();
    let datums = write_tolerances::datums(writer, &pmi.datums, &mut written)?;
    for one in &pmi.dimensions {
        let id = dimension(writer, one)?;
        written.push((one.from.clone(), id));
    }
    for one in &pmi.tolerances {
        let id = write_tolerances::tolerance(writer, one, &datums)?;
        written.push((one.on.clone(), id));
    }
    write_notes::notes(writer, &pmi.notes, &written)
}

fn wrong(what: &str, number: usize, name: &str, why: &str) -> Error {
    let name = if name.is_empty() { String::new() } else { format!(" ({name})") };
    Error::new(format!("{what} {}{name}", number + 1), why)
}

/// The PRODUCT_DEFINITION_SHAPE of a product.
pub(super) fn described(writer: &Writer, product: usize) -> Result<u64, Error> {
    let missing = || Error::new(format!("product {product}"), "the model does not have this product");
    writer.described.get(product).copied().ok_or_else(missing)
}

/// A shape aspect for these spots: `kind` is SHAPE_ASPECT or one that is made from it. Several spots make a group of
/// shape aspects. The list is not empty.
pub(super) fn aspect(writer: &mut Writer, kind: &str, spots: &[Spot]) -> Result<u64, Error> {
    let first = spots.first().ok_or_else(|| Error::new("a shape aspect", "it belongs to nothing"))?;
    let shape = described(writer, first.product)?;
    if let [one] = spots {
        return item(writer, kind, one);
    }
    let own = match kind {
        "SHAPE_ASPECT" => writer.add(&format!("COMPOSITE_GROUP_SHAPE_ASPECT('','',#{shape},.T.)")),
        kind => {
            // The parts of a record of several kinds stand in the order of their names
            let mut kinds = ["COMPOSITE_GROUP_SHAPE_ASPECT()", "COMPOSITE_SHAPE_ASPECT()"].map(String::from).to_vec();
            kinds.push(format!("{kind}()"));
            kinds.push(format!("SHAPE_ASPECT('','',#{shape},.T.)"));
            kinds.sort_unstable();
            writer.add(&format!("({})", kinds.concat()))
        }
    };
    for one in spots {
        let member = item(writer, "SHAPE_ASPECT", one)?;
        writer.add(&format!("SHAPE_ASPECT_RELATIONSHIP('','',#{own},#{member})"));
    }
    Ok(own)
}

/// A shape aspect of one spot, with the link to its record.
fn item(writer: &mut Writer, kind: &str, spot: &Spot) -> Result<u64, Error> {
    let shape = described(writer, spot.product)?;
    if spot.thing == Thing::Product {
        return Ok(writer.add(&format!("{kind}('','{WHOLE}',#{shape},.T.)")));
    }
    let record = writer.spot(spot)?;
    let own = writer.add(&format!("{kind}('','',#{shape},.T.)"));
    let representation = writer.mains[spot.product];
    writer.add(&format!("GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#{own},#{representation},#{record})"));
    Ok(own)
}

/// A length with its unit, as a record of its own.
pub(super) fn length(writer: &mut Writer, value: f64) -> u64 {
    let (value, unit) = (writer.real(value), writer.units[0]);
    writer.add(&format!("LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE({value}),#{unit})"))
}

/// A length or an angle with its unit.
fn quantity(writer: &mut Writer, value: f64, angle: bool) -> u64 {
    if !angle {
        return length(writer, value);
    }
    let (value, unit) = (writer.real(value), writer.units[1]);
    writer.add(&format!("PLANE_ANGLE_MEASURE_WITH_UNIT(PLANE_ANGLE_MEASURE({value}),#{unit})"))
}

/// A length or an angle that is an item of a representation, with a name and perhaps qualifiers.
pub(super) fn named(writer: &mut Writer, name: &str, value: f64, angle: bool, qualifiers: &[u64]) -> u64 {
    let measure = match (angle, value > 0.0) {
        (false, true) => "POSITIVE_LENGTH_MEASURE",
        (false, false) => "LENGTH_MEASURE",
        (true, true) => "POSITIVE_PLANE_ANGLE_MEASURE",
        (true, false) => "PLANE_ANGLE_MEASURE",
    };
    let (value, unit) = (writer.real(value), writer.units[usize::from(angle)]);
    let value = format!("MEASURE_WITH_UNIT({measure}({value}),#{unit})");
    let qualified = if qualifiers.is_empty() {
        String::new()
    } else {
        format!("QUALIFIED_REPRESENTATION_ITEM({})", references(qualifiers))
    };
    let name = quoted(name);
    writer.add(&if angle {
        format!(
            "(MEASURE_REPRESENTATION_ITEM(){value}PLANE_ANGLE_MEASURE_WITH_UNIT(){qualified}REPRESENTATION_ITEM({name}))"
        )
    } else {
        format!(
            "(LENGTH_MEASURE_WITH_UNIT()MEASURE_REPRESENTATION_ITEM(){value}{qualified}REPRESENTATION_ITEM({name}))"
        )
    })
}

fn check(dimension: &Dimension) -> Result<(), &'static str> {
    let kind = dimension.kind;
    if dimension.from.is_empty() {
        return Err("it belongs to nothing: `from` is empty");
    }
    if kind.is_distance() == dimension.to.is_empty() {
        return Err(if kind.is_distance() { "a distance needs `to`" } else { "a size has no `to`" });
    }
    let finite = |values: &[f64]| values.iter().all(|x| x.is_finite());
    if !dimension.value.is_none_or(f64::is_finite) {
        return Err("its value is not a finite number");
    }
    match &dimension.limits {
        Limits::Around { below, above } if !finite(&[*below, *above]) || below > above => {
            return Err("the deviation below is above the one above, or no finite number");
        }
        Limits::Between { low, high } if !finite(&[*low, *high]) || low > high => {
            return Err("the lower limit is above the upper one, or no finite number");
        }
        Limits::Fit { letters, grade, .. } if letters.is_empty() || grade.is_empty() => {
            return Err("a fit needs its letters and its grade");
        }
        Limits::Least | Limits::Most if dimension.value.is_none() => {
            return Err("a least or largest size needs its value");
        }
        _ => {}
    }
    if dimension.digits.is_some() && dimension.value.is_none() {
        return Err("a number of digits needs a value");
    }
    if dimension.angle != AngleSide::Equal && !kind.is_angle() {
        return Err("only an angle has a small and a large side");
    }
    Ok(())
}

/// The dimension, the representation of its values and its tolerance.
fn dimension(writer: &mut Writer, dimension: &Dimension) -> Result<u64, Error> {
    let kind = dimension.kind;
    let from = aspect(writer, "SHAPE_ASPECT", &dimension.from)?;
    let side = match dimension.angle {
        AngleSide::Equal => ".EQUAL.",
        AngleSide::Small => ".SMALL.",
        AngleSide::Large => ".LARGE.",
    };
    let word = kind.word();
    let own = match kind {
        DimensionKind::AngularSize => writer.add(&format!("ANGULAR_SIZE(#{from},'',{side})")),
        _ if !kind.is_distance() => writer.add(&format!("DIMENSIONAL_SIZE(#{from},'{word}')")),
        _ => {
            let to = aspect(writer, "SHAPE_ASPECT", &dimension.to)?;
            if kind == DimensionKind::Angle {
                writer.add(&format!("ANGULAR_LOCATION('',$,#{from},#{to},{side})"))
            } else {
                writer.add(&format!("DIMENSIONAL_LOCATION('{word}',$,#{from},#{to})"))
            }
        }
    };
    let angle = kind.is_angle();
    let mut items = Vec::new();
    if let Some(value) = dimension.value {
        let mut qualifiers = Vec::new();
        if let Some((before, behind)) = dimension.digits {
            qualifiers.push(writer.add(&format!("VALUE_FORMAT_TYPE_QUALIFIER('NR2 {before}.{behind}')")));
        }
        let meant = match dimension.limits {
            Limits::Least => Some("minimum"),
            Limits::Most => Some("maximum"),
            _ => None,
        };
        if let Some(meant) = meant {
            qualifiers.push(writer.add(&format!("TYPE_QUALIFIER('{meant}')")));
        }
        items.push(named(writer, "nominal value", value, angle, &qualifiers));
    }
    if let Limits::Between { low, high } = dimension.limits {
        items.push(named(writer, "lower limit", low, angle, &[]));
        items.push(named(writer, "upper limit", high, angle, &[]));
    }
    let mut words: Vec<u64> = dimension
        .modifiers
        .iter()
        .map(|modifier| {
            let word = modifier.word();
            writer.add(&format!("DESCRIPTIVE_REPRESENTATION_ITEM('','{word}')"))
        })
        .collect();
    let meant = match dimension.limits {
        Limits::Exact => Some("theoretical"),
        Limits::Reference => Some("auxiliary"),
        _ => None,
    };
    if let Some(meant) = meant {
        words.push(writer.add(&format!("DESCRIPTIVE_REPRESENTATION_ITEM('dimensional note','{meant}')")));
    }
    if !words.is_empty() {
        items.push(writer.add(&format!("COMPOUND_REPRESENTATION_ITEM('',{})", references(&words))));
    }
    if !dimension.name.is_empty() {
        let name = quoted(&dimension.name);
        items.push(writer.add(&format!("DESCRIPTIVE_REPRESENTATION_ITEM('note',{name})")));
    }
    if !items.is_empty() {
        let context = writer.any_context();
        let items = references(&items);
        let shown = writer.add(&format!("SHAPE_DIMENSION_REPRESENTATION('',{items},#{context})"));
        writer.add(&format!("DIMENSIONAL_CHARACTERISTIC_REPRESENTATION(#{own},#{shown})"));
    }
    let range = match &dimension.limits {
        Limits::Around { below, above } => {
            let (below, above) = (quantity(writer, *below, angle), quantity(writer, *above, angle));
            Some(writer.add(&format!("TOLERANCE_VALUE(#{below},#{above})")))
        }
        Limits::Fit { letters, grade, hole } => {
            let side = if *hole { "hole" } else { "shaft" };
            let (letters, grade) = (quoted(letters), quoted(grade));
            Some(writer.add(&format!("LIMITS_AND_FITS({letters},'{side}',{grade},'')")))
        }
        _ => None,
    };
    if let Some(range) = range {
        writer.add(&format!("PLUS_MINUS_TOLERANCE(#{range},#{own})"));
    }
    Ok(own)
}
