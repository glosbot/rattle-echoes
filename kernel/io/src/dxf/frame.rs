// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a file holds around its entities: header, tables, blocks and objects.

use super::document::{Block, Colour, Document, Entity, LayerStyle, LineType, Shape, TextStyle, Width, same_name};
use super::text::escape_name;
use super::writer::{How, Owner, Version, Writer, is_metric};
use crate::Error;
use num::{Vec2, Vec3};

/// The widths of lines that the format knows, in hundredths of a millimetre.
const WIDTHS: [u16; 24] =
    [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

/// The number for the width of lines.
pub fn width(width: Width) -> i64 {
    match width {
        Width::ByLayer => -1,
        Width::ByBlock => -2,
        Width::Usual => -3,
        Width::Of(width) => {
            let apart = |known: &u16| (f64::from(*known) - width * 100.0).abs();
            WIDTHS.iter().min_by(|a, b| apart(a).total_cmp(&apart(b))).map_or(-3, |&width| i64::from(width))
        }
    }
}

/// Red, green and blue in one number.
pub fn rgb([red, green, blue]: [u8; 3]) -> i64 {
    i64::from(red) << 16 | i64::from(green) << 8 | i64::from(blue)
}

/// Refuses what would make a file that others cannot read.
pub fn check(document: &Document, how: &How) -> Result<(), Error> {
    let old = how.version == Version::R12;
    let named = |kind: &str, name: &str| {
        let what = if old {
            let name = name.strip_prefix('*').filter(|_| kind == "block").unwrap_or(name);
            let fits = |c: char| c.is_ascii_alphanumeric() || "_$-".contains(c);
            let good = (1..=31).contains(&name.len()) && name.chars().all(fits);
            (!good).then_some("release 12 of the format needs a name of up to 31 letters, digits, _, $ and -")
        } else {
            let inner = name.strip_prefix('*').filter(|_| kind == "block").unwrap_or(name);
            let bad = inner.is_empty()
                || inner.trim() != inner
                || inner.chars().count() > 255
                || inner.chars().any(|c| c.is_control() || "<>/\\\":;?*|=,`".contains(c));
            bad.then_some("a name has 1 to 255 letters, none of < > / \\ \" : ; ? * | = , ` and no blanks at its ends")
        };
        what.map_or(Ok(()), |what| Err(Error::new(format!("the {kind} {name:?}"), what)))
    };
    let once = |kind: &str, names: Vec<&str>| {
        let mut seen: Vec<String> = Vec::with_capacity(names.len());
        for name in &names {
            named(kind, name)?;
            seen.push(name.to_lowercase());
        }
        seen.sort_unstable();
        match seen.windows(2).find(|two| two[0] == two[1]) {
            Some(two) => Err(Error::new(format!("the {kind} {:?}", two[0]), "two have this name")),
            None => Ok(()),
        }
    };
    once("layer", document.layers.iter().map(|layer| layer.name.as_str()).collect())?;
    once("line type", document.linetypes.iter().map(|kind| kind.name.as_str()).collect())?;
    once("text style", document.styles.iter().map(|style| style.name.as_str()).collect())?;
    once("block", document.blocks.iter().map(|block| block.name.as_str()).collect())?;
    for block in &document.blocks {
        if ["*model_space", "*paper_space"].iter().any(|own| same_name(own, &block.name)) {
            return Err(Error::new(format!("the block {:?}", block.name), "this name belongs to the file itself"));
        }
    }
    let no_rgb = |colour: Colour, what: &str| match colour {
        Colour::Rgb(_) if how.version < Version::R2004 => {
            Err(Error::new(what, "colours of red, green and blue need `Version::R2004`"))
        }
        _ => Ok(()),
    };
    for layer in &document.layers {
        no_rgb(layer.colour, &format!("the layer {:?}", layer.name))?;
        named("line type", &layer.linetype)?;
    }
    if let Some(distance) = how.lines
        && !(distance >= 1e-6 && distance.is_finite())
    {
        return Err(Error::new("`How::lines`", "straight lines need a distance of 0.000001 mm or more"));
    }
    if !(how.words > 0.0 && how.words.is_finite()) || how.digits > 15 {
        return Err(Error::new("`How::words`", "words need a height above 0, and at most 15 digits"));
    }
    let blocks = document.blocks.iter().flat_map(|block| &block.entities);
    for entity in document.entities.iter().chain(&document.paper).chain(blocks) {
        let at = || format!("an entity in the layer {:?}", entity.layer);
        named("layer", &entity.layer)?;
        named("line type", &entity.linetype)?;
        no_rgb(entity.colour, &at())?;
        if let Colour::Index(0) = entity.colour {
            return Err(Error::new(at(), "the colours have the numbers 1 to 255"));
        }
        if !super::check::is_sound(&entity.shape) || !entity.thickness.is_finite() {
            return Err(Error::new(at(), "it has numbers that make no shape: not finite, or a size of 0"));
        }
        match &entity.shape {
            Shape::Insert(insert) => {
                if document.block(&insert.block).is_none() {
                    return Err(Error::new(at(), format!("there is no block {:?}", insert.block)));
                }
                insert.notes.iter().try_for_each(|(_, text)| named("text style", &text.style))?;
            }
            Shape::Text(text) => named("text style", &text.style)?,
            Shape::Dimension(dimension) => named("dimension style", &dimension.style)?,
            _ => {}
        }
    }
    Ok(())
}

/// The handles that tables and objects need to know of each other.
struct Handles {
    model: String,
    paper: String,
    layouts: [String; 2],
    root: String,
    groups: String,
    list: String,
    style: String,
}

/// Every name once, those that are there already left out.
fn missing<'a>(known: &[&str], used: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut known: std::collections::BTreeSet<String> = known.iter().map(|name| name.to_lowercase()).collect();
    used.filter(|name| known.insert(name.to_lowercase())).collect()
}

/// Writes the whole file. The entities are those of the model and of the paper, all dimensions with a picture.
pub fn file(
    writer: &mut Writer,
    document: &Document,
    blocks: &[Block],
    model: &[Entity],
    paper: &[Entity],
) -> Result<(), Error> {
    let every = || model.iter().chain(paper).chain(blocks.iter().flat_map(|block| &block.entities));
    let texts = || {
        every().flat_map(|entity| match &entity.shape {
            Shape::Text(text) => vec![text.style.as_str()],
            Shape::Insert(insert) => insert.notes.iter().map(|(_, text)| text.style.as_str()).collect(),
            _ => Vec::new(),
        })
    };
    // What is used but not described gets the usual look
    let own: Vec<&str> = document.layers.iter().map(|layer| layer.name.as_str()).collect();
    let mut layers = document.layers.clone();
    let used = std::iter::once("0").chain(every().map(|entity| entity.layer.as_str()));
    layers.extend(missing(&own, used).into_iter().map(LayerStyle::new));
    let own: Vec<&str> = document.linetypes.iter().map(|kind| kind.name.as_str()).collect();
    let usual = ["ByLayer", "ByBlock", "Continuous"];
    let mut linetypes: Vec<LineType> = document
        .linetypes
        .iter()
        .filter(|kind| !usual.iter().any(|name| same_name(name, &kind.name)))
        .cloned()
        .collect();
    let used = every().map(|entity| entity.linetype.as_str()).chain(layers.iter().map(|layer| layer.linetype.as_str()));
    let whole = |name: &str| LineType { name: name.into(), about: String::new(), dashes: Vec::new() };
    linetypes.extend(missing(&[&usual[..], &own[..]].concat(), used).into_iter().map(whole));
    let own: Vec<&str> = document.styles.iter().map(|style| style.name.as_str()).collect();
    let mut styles = document.styles.clone();
    let plain = |name: &str| TextStyle { name: name.into(), font: "txt".into(), stretch: 1.0, lean: 0.0 };
    styles.extend(missing(&own, std::iter::once("Standard").chain(texts())).into_iter().map(plain));
    let sizes = every().filter_map(|entity| match &entity.shape {
        Shape::Dimension(dimension) => Some(dimension.style.as_str()),
        _ => None,
    });
    let sizes = missing(&[], std::iter::once("Standard").chain(sizes));

    let comment = format!("{} drawing", writer.how.program);
    writer.sink.text(999, &escape_name(&comment));
    header(writer, document, super::check::extent(model));
    if !writer.new_form() {
        old_tables(writer, &layers, &linetypes, &styles, &sizes);
        writer.sink.texts(&[(0, "SECTION"), (2, "BLOCKS")]);
        for block in blocks {
            writer.sink.texts(&[(0, "BLOCK"), (8, "0"), (2, &escape_name(&block.name))]);
            writer.sink.whole(70, i64::from(block.name.starts_with('*')));
            writer.point(10, block.base);
            writer.sink.texts(&[(3, &escape_name(&block.name)), (1, "")]);
            let owner = Owner { record: String::new(), paper: false };
            block.entities.iter().try_for_each(|entity| writer.entity(&owner, entity))?;
            writer.sink.texts(&[(0, "ENDBLK"), (8, "0")]);
        }
        writer.sink.text(0, "ENDSEC");
        return entities(writer, model, paper, String::new(), String::new());
    }
    let mut next = || writer.sink.handle();
    let handles = Handles {
        model: next(),
        paper: next(),
        layouts: [next(), next()],
        root: next(),
        groups: next(),
        list: next(),
        style: next(),
    };
    writer.sink.texts(&[(0, "SECTION"), (2, "CLASSES"), (0, "ENDSEC")]);
    let records: Vec<String> = blocks.iter().map(|_| writer.sink.handle()).collect();
    tables(writer, &handles, &layers, &linetypes, &styles, &sizes, &blocks.iter().zip(&records).collect::<Vec<_>>());
    block_section(writer, &handles, blocks, &records)?;
    entities(writer, model, paper, handles.model.clone(), handles.paper.clone())?;
    // The end mark stands behind the objects
    objects(writer, &handles);
    Ok(())
}

fn entities(writer: &mut Writer, model: &[Entity], paper: &[Entity], own: String, sheet: String) -> Result<(), Error> {
    writer.sink.texts(&[(0, "SECTION"), (2, "ENTITIES")]);
    let (own, sheet) = (Owner { record: own, paper: false }, Owner { record: sheet, paper: true });
    model.iter().try_for_each(|entity| writer.entity(&own, entity))?;
    paper.iter().try_for_each(|entity| writer.entity(&sheet, entity))?;
    writer.sink.text(0, "ENDSEC");
    if !writer.new_form() {
        writer.sink.text(0, "EOF");
    }
    Ok(())
}

fn header(writer: &mut Writer, document: &Document, extent: Option<(Vec3, Vec3)>) {
    writer.sink.texts(&[(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER")]);
    let version = match writer.how.version {
        Version::R12 => "AC1009",
        Version::R2000 => "AC1015",
        Version::R2004 => "AC1018",
    };
    writer.sink.text(1, version);
    if writer.new_form() {
        writer.sink.texts(&[(9, "$DWGCODEPAGE"), (3, "ANSI_1252"), (9, "$HANDSEED"), (5, "FFFF0000")]);
    }
    writer.sink.text(9, "$INSBASE");
    writer.sink.point(10, Vec3::ZERO);
    if let Some((low, high)) = extent {
        writer.sink.text(9, "$EXTMIN");
        writer.point(10, low);
        writer.sink.text(9, "$EXTMAX");
        writer.point(10, high);
    }
    writer.sink.text(9, "$INSUNITS");
    writer.sink.whole(70, i64::from(document.units.number()));
    writer.sink.text(9, "$MEASUREMENT");
    writer.sink.whole(70, i64::from(is_metric(document.units)));
    writer.sink.text(9, "$LTSCALE");
    writer.sink.real(40, 1.0);
    writer.sink.text(0, "ENDSEC");
}

/// The number of a layer's colour, below 0 when it is not shown.
fn layer_colour(layer: &LayerStyle) -> i64 {
    let number = if let Colour::Index(number) = layer.colour { i64::from(number.max(1)) } else { 7 };
    if layer.shown { number } else { -number }
}

fn old_tables(
    writer: &mut Writer,
    layers: &[LayerStyle],
    linetypes: &[LineType],
    styles: &[TextStyle],
    sizes: &[&str],
) {
    let head = |writer: &mut Writer, name: &str, count: usize| {
        writer.sink.texts(&[(0, "TABLE"), (2, name)]);
        writer.sink.whole(70, count as i64);
    };
    writer.sink.texts(&[(0, "SECTION"), (2, "TABLES")]);
    head(writer, "LTYPE", linetypes.len() + 1);
    writer.sink.texts(&[(0, "LTYPE"), (2, "CONTINUOUS")]);
    writer.sink.whole(70, 0);
    writer.sink.text(3, "Solid line");
    dashes(writer, &[]);
    for kind in linetypes {
        writer.sink.texts(&[(0, "LTYPE"), (2, &kind.name)]);
        writer.sink.whole(70, 0);
        writer.sink.text(3, &escape_name(&kind.about));
        dashes(writer, &kind.dashes);
    }
    writer.sink.text(0, "ENDTAB");
    head(writer, "LAYER", layers.len());
    for layer in layers {
        writer.sink.texts(&[(0, "LAYER"), (2, &layer.name)]);
        writer.sink.wholes(&[(70, 4 * i64::from(layer.locked)), (62, layer_colour(layer))]);
        writer.sink.text(6, &layer.linetype);
    }
    writer.sink.text(0, "ENDTAB");
    head(writer, "STYLE", styles.len());
    for style in styles {
        writer.sink.texts(&[(0, "STYLE"), (2, &style.name)]);
        style_rest(writer, style);
    }
    writer.sink.text(0, "ENDTAB");
    head(writer, "DIMSTYLE", sizes.len());
    for name in sizes {
        writer.sink.texts(&[(0, "DIMSTYLE"), (2, name)]);
        size_style(writer);
    }
    writer.sink.texts(&[(0, "ENDTAB"), (0, "ENDSEC")]);
}

/// The dashes of a line type.
fn dashes(writer: &mut Writer, dashes: &[f64]) {
    writer.sink.wholes(&[(72, 65), (73, dashes.len() as i64)]);
    writer.length(40, dashes.iter().map(|dash| dash.abs()).sum());
    for &dash in dashes {
        writer.length(49, dash);
        if writer.new_form() {
            writer.sink.whole(74, 0);
        }
    }
}

fn style_rest(writer: &mut Writer, style: &TextStyle) {
    writer.sink.whole(70, 0);
    writer.sink.real(40, 0.0);
    writer.sink.real(41, style.stretch);
    writer.sink.real(50, style.lean.to_degrees());
    writer.sink.whole(71, 0);
    writer.length(42, writer.how.words);
    writer.sink.texts(&[(3, &escape_name(&style.font)), (4, "")]);
}

/// The sizes that the pictures of dimensions have, so that a program that draws them again draws nearly the same.
fn size_style(writer: &mut Writer) {
    let height = writer.how.words;
    writer.sink.whole(70, 0);
    for (code, times) in [(41, 1.0), (42, 0.25), (44, 0.5), (140, 1.0), (147, 0.25)] {
        writer.length(code, height * times);
    }
    writer.sink.wholes(&[(73, 0), (74, 0), (77, 1), (78, 8)]);
    if writer.new_form() {
        writer.sink.wholes(&[(179, 0), (271, writer.how.digits as i64), (278, i64::from(b'.'))]);
    }
}

fn tables(
    writer: &mut Writer,
    handles: &Handles,
    layers: &[LayerStyle],
    linetypes: &[LineType],
    styles: &[TextStyle],
    sizes: &[&str],
    blocks: &[(&Block, &String)],
) {
    writer.sink.texts(&[(0, "SECTION"), (2, "TABLES")]);
    let owner = table(writer, "VPORT", 1);
    entry(writer, "VPORT", "AcDbViewportTableRecord", &owner, "*Active");
    let sink = &mut writer.sink;
    sink.whole(70, 0);
    for (code, x, y) in
        [(10, 0.0, 0.0), (11, 1.0, 1.0), (12, 0.0, 0.0), (13, 0.0, 0.0), (14, 10.0, 10.0), (15, 10.0, 10.0)]
    {
        sink.flat(code, Vec2::new(x, y));
    }
    sink.point(16, Vec3::Z);
    sink.point(17, Vec3::ZERO);
    for (code, value) in [(40, 500.0), (41, 1.5), (42, 50.0), (43, 0.0), (44, 0.0), (50, 0.0), (51, 0.0)] {
        sink.real(code, value);
    }
    sink.wholes(&[(71, 0), (72, 1000), (73, 1), (74, 3), (75, 0), (76, 0), (77, 0), (78, 0)]);
    sink.text(0, "ENDTAB");

    let owner = table(writer, "LTYPE", 3 + linetypes.len());
    let usual = ["ByBlock", "ByLayer", "Continuous"].map(|name| (name, "", &[][..]));
    let own = linetypes.iter().map(|kind| (kind.name.as_str(), kind.about.as_str(), &kind.dashes[..]));
    for (name, about, lengths) in usual.into_iter().chain(own) {
        entry(writer, "LTYPE", "AcDbLinetypeTableRecord", &owner, name);
        writer.sink.whole(70, 0);
        writer.sink.text(3, &escape_name(about));
        dashes(writer, lengths);
    }
    writer.sink.text(0, "ENDTAB");

    let owner = table(writer, "LAYER", layers.len());
    for layer in layers {
        entry(writer, "LAYER", "AcDbLayerTableRecord", &owner, &layer.name);
        writer.sink.wholes(&[(70, 4 * i64::from(layer.locked)), (62, layer_colour(layer))]);
        if let Colour::Rgb(colour) = layer.colour {
            writer.sink.whole(420, rgb(colour));
        }
        writer.sink.text(6, &escape_name(&layer.linetype));
        if !layer.printed {
            writer.sink.whole(290, 0);
        }
        let own = if let Width::Of(_) = layer.width { layer.width } else { Width::Usual };
        writer.sink.whole(370, width(own));
        writer.sink.text(390, &handles.style);
    }
    writer.sink.text(0, "ENDTAB");

    let owner = table(writer, "STYLE", styles.len());
    for style in styles {
        entry(writer, "STYLE", "AcDbTextStyleTableRecord", &owner, &style.name);
        style_rest(writer, style);
    }
    writer.sink.text(0, "ENDTAB");
    for name in ["VIEW", "UCS"] {
        table(writer, name, 0);
        writer.sink.text(0, "ENDTAB");
    }
    let owner = table(writer, "APPID", 1);
    entry(writer, "APPID", "AcDbRegAppTableRecord", &owner, "ACAD");
    writer.sink.whole(70, 0);
    writer.sink.text(0, "ENDTAB");

    let owner = table(writer, "DIMSTYLE", sizes.len());
    writer.sink.text(100, "AcDbDimStyleTable");
    writer.sink.whole(71, 0);
    for name in sizes {
        entry(writer, "DIMSTYLE", "AcDbDimStyleTableRecord", &owner, name);
        size_style(writer);
    }
    writer.sink.text(0, "ENDTAB");

    let owner = table(writer, "BLOCK_RECORD", 2 + blocks.len());
    let spaces =
        [("*Model_Space", &handles.model, &handles.layouts[0]), ("*Paper_Space", &handles.paper, &handles.layouts[1])];
    let nothing = "0".to_string();
    let own = blocks.iter().map(|(block, record)| (block.name.as_str(), *record, &nothing));
    for (name, record, layout) in spaces.into_iter().chain(own) {
        writer.sink.texts(&[(0, "BLOCK_RECORD"), (5, record), (330, &owner), (100, "AcDbSymbolTableRecord")]);
        writer.sink.texts(&[(100, "AcDbBlockTableRecord"), (2, &escape_name(name)), (340, layout)]);
    }
    writer.sink.texts(&[(0, "ENDTAB"), (0, "ENDSEC")]);
}

/// Begins a table and gives its handle.
fn table(writer: &mut Writer, name: &str, count: usize) -> String {
    let handle = writer.sink.handle();
    writer.sink.texts(&[(0, "TABLE"), (2, name), (5, &handle), (330, "0"), (100, "AcDbSymbolTable")]);
    writer.sink.whole(70, count as i64);
    handle
}

/// Begins an entry of a table, up to its name.
fn entry(writer: &mut Writer, kind: &str, class: &str, owner: &str, name: &str) {
    let handle = writer.sink.handle();
    let code = if kind == "DIMSTYLE" { 105 } else { 5 };
    writer.sink.texts(&[(0, kind), (code, &handle), (330, owner), (100, "AcDbSymbolTableRecord"), (100, class)]);
    writer.sink.text(2, &escape_name(name));
}

fn block_section(writer: &mut Writer, handles: &Handles, blocks: &[Block], records: &[String]) -> Result<(), Error> {
    writer.sink.texts(&[(0, "SECTION"), (2, "BLOCKS")]);
    let empty = |name: &str| Block { name: name.into(), base: Vec3::ZERO, entities: Vec::new() };
    let (model, paper) = (empty("*Model_Space"), empty("*Paper_Space"));
    let spaces = [(&model, &handles.model, false), (&paper, &handles.paper, true)];
    let own = blocks.iter().zip(records).map(|(block, record)| (block, record, false));
    for (block, record, on_paper) in spaces.into_iter().chain(own) {
        let part = |writer: &mut Writer, kind: &str, class: &str| {
            let handle = writer.sink.handle();
            writer.sink.texts(&[(0, kind), (5, &handle), (330, record), (100, "AcDbEntity")]);
            if on_paper {
                writer.sink.whole(67, 1);
            }
            writer.sink.texts(&[(8, "0"), (100, class)]);
        };
        let name = escape_name(&block.name);
        part(writer, "BLOCK", "AcDbBlockBegin");
        writer.sink.text(2, &name);
        // 1 for a picture that a program made
        writer.sink.whole(70, i64::from(block.name.starts_with("*D")));
        writer.point(10, block.base);
        writer.sink.texts(&[(3, &name), (1, "")]);
        let owner = Owner { record: record.clone(), paper: false };
        block.entities.iter().try_for_each(|entity| writer.entity(&owner, entity))?;
        part(writer, "ENDBLK", "AcDbBlockEnd");
    }
    writer.sink.text(0, "ENDSEC");
    Ok(())
}

/// The dictionaries, the usual plot style and the two layouts, and the end of the file.
fn objects(writer: &mut Writer, handles: &Handles) {
    let styles = writer.sink.handle();
    let sink = &mut writer.sink;
    sink.texts(&[(0, "SECTION"), (2, "OBJECTS")]);
    let Handles { model, paper, layouts, root, groups, list, style } = handles;
    // The handle of a dictionary, that of its owner, and its entries: names with their handles
    type List<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);
    let lists: [List; 3] = [
        (root, "0", &[("ACAD_GROUP", groups), ("ACAD_LAYOUT", list), ("ACAD_PLOTSTYLENAME", &styles)]),
        (groups, root, &[]),
        (list, root, &[("Layout1", &layouts[1]), ("Model", &layouts[0])]),
    ];
    for (handle, owner, entries) in lists {
        sink.texts(&[(0, "DICTIONARY"), (5, handle), (330, owner), (100, "AcDbDictionary")]);
        sink.whole(281, 1);
        for &(name, target) in entries {
            sink.texts(&[(3, name), (350, target)]);
        }
    }
    sink.texts(&[(0, "ACDBDICTIONARYWDFLT"), (5, &styles), (330, root), (100, "AcDbDictionary")]);
    sink.whole(281, 1);
    sink.texts(&[(3, "Normal"), (350, style), (100, "AcDbDictionaryWithDefault"), (340, style)]);
    sink.texts(&[(0, "ACDBPLACEHOLDER"), (5, style), (330, &styles)]);
    for (order, (name, record)) in [("Model", model), ("Layout1", paper)].into_iter().enumerate() {
        sink.texts(&[(0, "LAYOUT"), (5, &layouts[order]), (330, list), (100, "AcDbPlotSettings")]);
        sink.texts(&[(1, ""), (2, ""), (4, ""), (6, "")]);
        // An A3 sheet without margins at 1:1
        for (code, value) in
            [(40, 0.0), (41, 0.0), (42, 0.0), (43, 0.0), (44, 420.0), (45, 297.0), (46, 0.0), (47, 0.0)]
        {
            sink.real(code, value);
        }
        for (code, value) in [(48, 0.0), (49, 0.0), (140, 0.0), (141, 0.0), (142, 1.0), (143, 1.0)] {
            sink.real(code, value);
        }
        sink.wholes(&[(70, if order == 0 { 1712 } else { 688 }), (72, 1), (73, 0), (74, 5)]);
        sink.text(7, "");
        sink.whole(75, 16);
        for (code, value) in [(147, 1.0), (148, 0.0), (149, 0.0)] {
            sink.real(code, value);
        }
        sink.texts(&[(100, "AcDbLayout"), (1, name)]);
        sink.wholes(&[(70, 1), (71, order as i64)]);
        sink.flat(10, Vec2::ZERO);
        sink.flat(11, Vec2::new(420.0, 297.0));
        sink.point(12, Vec3::ZERO);
        sink.point(14, Vec3::ZERO);
        sink.point(15, Vec3::new(420.0, 297.0, 0.0));
        sink.real(146, 0.0);
        sink.point(13, Vec3::ZERO);
        sink.point(16, Vec3::X);
        sink.point(17, Vec3::Y);
        sink.whole(76, 0);
        sink.text(330, record);
    }
    sink.texts(&[(0, "ENDSEC"), (0, "EOF")]);
}

#[cfg(test)]
mod tests {
    use super::super::Units;
    use super::*;

    #[test]
    fn widths_are_the_nearest_ones() {
        assert_eq!([0.0, 0.26, 0.5, 9.0].map(|w| width(Width::Of(w))), [0, 25, 50, 211]);
        assert_eq!([Width::ByLayer, Width::ByBlock, Width::Usual].map(width), [-1, -2, -3]);
        assert_eq!(rgb([1, 2, 3]), 0x0001_0203);
        assert!(is_metric(Units::Metres) && !is_metric(Units::Inches));
    }
}
