// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The file of a design: a zip archive.
//!
//! | In it | What it holds |
//! | --- | --- |
//! | `design.json` | parameters, steps, groups, variants, as they were written |
//! | `kept/6.json` | the last result of step 6: names, values and lists. Only for links, bodies from outside and own steps |
//! | `kept/6/0.body` | a body or sketch of it as `io::store` writes it, every number with all its bits |
//! | `checksum` | the SHA-256 of all the others |
//!
//! Everything else is built again from the steps. The same design gives the same bytes.

use crate::{
    Among, At, Changes, Design, Drawn, EdgeRef, Entry, FaceRef, Fates, Group, Made, Parameter, Quantity, Row, Shown,
    Step, Table, Varied,
};
use body::{Border, Shapes};
use geom::Surface;
use io::json::Json;
use io::{Sha256, sha256, store, zip};
use num::{Error, Result};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The version of the format. A file of a later one is refused.
const FORMAT: f64 = 1.0;
/// No file inside may be larger than this when it is unpacked, in bytes.
const LARGEST: usize = 2_000_000_000;

/// The last result of a step, for a program that cannot build it.
#[derive(Clone, Debug)]
pub struct Kept {
    /// The checksum of everything that it was made from.
    pub key: String,
    /// What was made.
    pub made: Arc<Made>,
}

/// The SHA-256 of a file, by which a link knows it.
pub fn checksum(bytes: &[u8]) -> String {
    sha256(bytes)
}

fn object(entries: Vec<(&str, Json)>) -> Json {
    Json::object(entries)
}

fn texts<'a>(all: impl IntoIterator<Item = &'a String>) -> Json {
    Json::List(all.into_iter().map(Json::text).collect())
}

fn count(number: u32) -> Json {
    Json::Number(f64::from(number))
}

fn optional<T>(value: Option<T>, write: impl FnOnce(T) -> Json) -> Json {
    value.map_or(Json::Null, write)
}

/// The text of a design without what it keeps.
pub(crate) fn text(design: &Design) -> Result<String> {
    let parameter = |one: &Parameter| {
        object(vec![
            ("name", Json::text(&one.name)),
            ("formula", Json::text(&one.formula)),
            ("about", Json::text(&one.about)),
        ])
    };
    let step = |one: &Step| {
        let settings = one.settings.iter().map(|(key, entry)| (key.clone(), entry_out(entry))).collect();
        object(vec![
            ("id", count(one.id)),
            ("name", Json::text(&one.name)),
            ("operation", Json::text(&one.operation)),
            ("settings", Json::Object(settings)),
            ("on", Json::Bool(one.is_on)),
            ("only if", Json::text(&one.only_if)),
            ("group", optional(one.group, count)),
        ])
    };
    let group = |one: &Group| object(vec![("id", count(one.id)), ("name", Json::text(&one.name))]);
    let table = &design.variants;
    let column = |one: &Varied| match one {
        Varied::Parameter(name) => object(vec![("parameter", Json::text(name))]),
        Varied::Setting(step, key) => object(vec![("step", count(*step)), ("setting", Json::text(key))]),
        Varied::IsOn(step) => object(vec![("step", count(*step))]),
    };
    let line = |name: &str| -> Result<Json> {
        let cells = table.line(name)?.iter().map(|cell| Json::text(cell.as_deref().unwrap_or(""))).collect();
        Ok(object(vec![("name", Json::text(name)), ("cells", Json::List(cells))]))
    };
    let variants = object(vec![
        ("columns", Json::List(table.columns().iter().map(column).collect())),
        ("lines", Json::List(table.names().map(line).collect::<Result<_>>()?)),
        ("chosen", optional(table.chosen(), Json::text)),
    ]);
    let all = object(vec![
        ("format", Json::Number(FORMAT)),
        ("name", Json::text(&design.name)),
        ("version", count(design.version)),
        ("parameters", Json::List(design.parameters.iter().map(parameter).collect())),
        ("steps", Json::List(design.steps.iter().map(step).collect())),
        ("groups", Json::List(design.groups.iter().map(group).collect())),
        ("end", optional(design.end, |end| count(end as u32))),
        ("variants", variants),
        ("next", count(design.next)),
    ]);
    Ok(all.write()?)
}

fn among_out(among: &Among) -> Json {
    object(vec![
        ("with", texts(&among.with)),
        ("without", texts(&among.without)),
        ("unlike", count(among.unlike)),
        ("place", optional(among.place, |(place, of)| Json::List(vec![count(place), count(of)]))),
    ])
}

fn entry_out(entry: &Entry) -> Json {
    match entry {
        Entry::Written(text) => Json::text(text),
        Entry::Names(names) => object(vec![("names", texts(names))]),
        Entry::Faces(faces) => {
            let one = |face: &FaceRef| {
                object(vec![
                    ("body", Json::text(&face.body)),
                    ("names", texts(&face.names)),
                    ("among", among_out(&face.among)),
                ])
            };
            object(vec![("faces", Json::List(faces.iter().map(one).collect()))])
        }
        Entry::Edges(edges) => {
            let one = |edge: &EdgeRef| {
                object(vec![
                    ("body", Json::text(&edge.body)),
                    ("between", Json::List(edge.between.iter().map(texts).collect())),
                    ("among", among_out(&edge.among)),
                ])
            };
            object(vec![("edges", Json::List(edges.iter().map(one).collect()))])
        }
        Entry::Rows(rows) => {
            let one = |row: &Row| object(vec![("key", count(row.key)), ("cells", texts(&row.cells))]);
            object(vec![("rows", Json::List(rows.iter().map(one).collect()))])
        }
    }
}

/// The file of a design, with what it keeps.
pub fn write(design: &Design) -> Result<Vec<u8>> {
    let mut files: Vec<(String, Vec<u8>)> = vec![("design.json".into(), text(design)?.into_bytes())];
    for (step, kept) in &design.kept {
        let made = &kept.made;
        for (i, (name, body)) in made.bodies.iter().enumerate() {
            files.push((format!("kept/{step}/{i}.body"), body.file(name)?));
        }
        for (i, (_, sketch)) in made.sketches.iter().enumerate() {
            files.push((format!("kept/{step}/{i}.sketch"), sketch_out(sketch)?));
        }
        files.push((format!("kept/{step}.json"), kept_out(kept)?.write()?.into_bytes()));
    }
    let sum = sum_of(files.iter().map(|(name, data)| (name.as_str(), &data[..])));
    files.push(("checksum".into(), sum.into_bytes()));
    let list: Vec<zip::File> = files.iter().map(|(name, data)| zip::File { name, data, compressed: true }).collect();
    Ok(zip::write(&list)?)
}

/// The checksum of files, whatever their order.
fn sum_of<'a>(files: impl Iterator<Item = (&'a str, &'a [u8])>) -> String {
    let sums: BTreeMap<&str, String> = files.map(|(name, data)| (name, sha256(data))).collect();
    let mut hash = Sha256::new();
    sums.iter().for_each(|(name, sum)| hash.update(format!("{sum} {name}\n").as_bytes()));
    hash.hex()
}

fn sketch_out(sketch: &Drawn) -> Result<Vec<u8>> {
    let curve = |(_, segment): &(String, geom::Segment)| Border { surfaces: [0, 0], curve: segment.clone() };
    let shapes = Shapes {
        surfaces: vec![Surface::Plane { frame: sketch.place }],
        borders: sketch.borders.iter().flatten().map(curve).collect(),
    };
    let scene =
        io::Scene { name: "", program: "", shapes: &shapes, looks: Vec::new(), parts: Vec::new(), items: Vec::new() };
    Ok(store::write(&scene, &[], None)?)
}

fn kept_out(kept: &Kept) -> Result<Json> {
    let made = &kept.made;
    let body = |(name, body): &(String, Arc<Shown>)| {
        object(vec![("name", Json::text(name)), ("faces", Json::List(body.names.iter().map(texts).collect()))])
    };
    let sketch = |(name, sketch): &(String, Arc<Drawn>)| {
        let border = |border: &Vec<(String, geom::Segment)>| texts(border.iter().map(|(side, _)| side));
        object(vec![("name", Json::text(name)), ("borders", Json::List(sketch.borders.iter().map(border).collect()))])
    };
    let value = |(name, value): &(String, Quantity)| {
        object(vec![
            ("name", Json::text(name)),
            ("value", Json::Number(value.value)),
            ("length", Json::Number(f64::from(value.length))),
            ("angle", Json::Number(f64::from(value.angle))),
        ])
    };
    let places = |all: &[At]| Json::List(all.iter().flat_map(|at| [count(at.body), count(at.number)]).collect());
    let fates = |fates: &Fates| {
        let same: Vec<At> = fates.same.iter().flat_map(|(old, new)| [*old, *new]).collect();
        let changed = |(old, new): &(At, Vec<At>)| places(&[&[*old], &new[..]].concat());
        object(vec![
            ("same", places(&same)),
            ("changed", Json::List(fates.changed.iter().map(changed).collect())),
            ("lost", places(&fates.lost)),
            ("new", places(&fates.new)),
        ])
    };
    let changes = &made.changes;
    let grown: Vec<At> = changes.grown.iter().flat_map(|(face, edge)| [*face, *edge]).collect();
    Ok(object(vec![
        ("key", Json::text(&kept.key)),
        ("bodies", Json::List(made.bodies.iter().map(body).collect())),
        ("gone", texts(&made.gone)),
        ("sketches", Json::List(made.sketches.iter().map(sketch).collect())),
        ("values", Json::List(made.values.iter().map(value).collect())),
        ("before", texts(&changes.before)),
        ("after", texts(&changes.after)),
        ("changed faces", fates(&changes.faces)),
        ("changed edges", fates(&changes.edges)),
        ("grown", places(&grown)),
    ]))
}

/// A place in a file from which something is read, for the text of an error.
struct Reading<'a> {
    json: &'a Json,
    place: String,
}

impl<'a> Reading<'a> {
    fn wrong<T>(&self, what: &str) -> Result<T> {
        Err(Error::refused(format!("{}: {what}", self.place)))
    }

    fn get(&self, key: &str) -> Result<Reading<'a>> {
        let place = format!("{}, {key}", self.place);
        match self.json.get(key) {
            Some(json) => Ok(Reading { json, place }),
            None => self.wrong(&format!("{key} is missing")),
        }
    }

    fn text(&self) -> Result<String> {
        self.json.as_text().map_or_else(|| self.wrong("this is no text"), |text| Ok(text.to_string()))
    }

    fn count(&self) -> Result<u32> {
        match self.json.as_number() {
            Some(number) if number.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&number) => Ok(number as u32),
            _ => self.wrong("this is no whole number"),
        }
    }

    fn list<T>(&self, one: impl Fn(&Reading<'a>) -> Result<T>) -> Result<Vec<T>> {
        let Some(items) = self.json.as_list() else { return self.wrong("this is no list") };
        let item = |(i, json)| one(&Reading { json, place: format!("{} {i}", self.place) });
        items.iter().enumerate().map(item).collect()
    }

    fn texts(&self) -> Result<Vec<String>> {
        self.list(Reading::text)
    }

    fn optional<T>(&self, one: impl FnOnce(&Reading<'a>) -> Result<T>) -> Result<Option<T>> {
        if *self.json == Json::Null { Ok(None) } else { one(self).map(Some) }
    }

    fn places(&self) -> Result<Vec<At>> {
        let numbers = self.list(Reading::count)?;
        if numbers.len() % 2 != 0 {
            return self.wrong("a place has two numbers");
        }
        Ok(numbers.chunks_exact(2).map(|two| At { body: two[0], number: two[1] }).collect())
    }
}

/// Reads the file of a design. Refused, with the place, when it is damaged, comes from a later version or does not hold
/// together. Whether the kinds of steps are known is found out only when it is built.
pub fn read(bytes: &[u8]) -> Result<Design> {
    let archive = zip::Archive::open(bytes)?;
    let names: Vec<String> = archive.names().map(Into::into).collect();
    let mut files = BTreeMap::new();
    for name in names {
        files.insert(name.clone(), archive.read(&name, LARGEST)?);
    }
    let sum =
        files.remove("checksum").ok_or_else(|| Error::refused("this is no file of a design: it has no checksum"))?;
    if sum_of(files.iter().map(|(name, data)| (name.as_str(), &data[..]))).as_bytes() != sum {
        return Err(Error::refused("the file is damaged: its content does not fit its checksum"));
    }
    let main = files.get("design.json").ok_or_else(|| Error::refused("this is no file of a design"))?;
    let json = Json::read(main)?;
    let mut design = design_in(&Reading { json: &json, place: "design".into() })?;
    for (name, data) in &files {
        let Some(step) = name.strip_prefix("kept/").and_then(|name| name.strip_suffix(".json")) else { continue };
        let json = Json::read(data)?;
        let reading = Reading { json: &json, place: name.clone() };
        let Ok(id) = step.parse::<u32>() else { return reading.wrong("this belongs to no step") };
        design.step(id)?;
        design.kept.insert(id, Arc::new(kept_in(&reading, id, &files)?));
    }
    Ok(design)
}

fn design_in(all: &Reading) -> Result<Design> {
    if all.get("format")?.json.as_number() != Some(FORMAT) {
        return all.wrong("it has a format that this program does not know");
    }
    let parameter = |one: &Reading| {
        Ok(Parameter {
            name: one.get("name")?.text()?,
            formula: one.get("formula")?.text()?,
            about: one.get("about")?.text()?,
        })
    };
    let step = |one: &Reading| {
        let settings = one.get("settings")?;
        let Json::Object(entries) = settings.json else { return settings.wrong("these are no settings") };
        let entry = |(key, json): &(String, Json)| {
            Ok((key.clone(), entry_in(&Reading { json, place: format!("{}, {key}", settings.place) })?))
        };
        let on = one.get("on")?;
        let Json::Bool(is_on) = *on.json else { return on.wrong("this is neither true nor false") };
        Ok(Step {
            id: one.get("id")?.count()?,
            name: one.get("name")?.text()?,
            operation: one.get("operation")?.text()?,
            settings: entries.iter().map(entry).collect::<Result<_>>()?,
            is_on,
            only_if: one.get("only if")?.text()?,
            group: one.get("group")?.optional(Reading::count)?,
        })
    };
    let group = |one: &Reading| Ok(Group { id: one.get("id")?.count()?, name: one.get("name")?.text()? });
    let design = Design {
        name: all.get("name")?.text()?,
        path: String::new(),
        version: all.get("version")?.count()?,
        parameters: all.get("parameters")?.list(parameter)?,
        steps: all.get("steps")?.list(step)?,
        groups: all.get("groups")?.list(group)?,
        end: all.get("end")?.optional(|end| Ok(end.count()? as usize))?,
        variants: table_in(&all.get("variants")?)?,
        next: all.get("next")?.count()?,
        kept: BTreeMap::new(),
    };
    check(&design)?;
    Ok(design)
}

/// What the functions of [`Design`] take care of has to hold in a file, too.
fn check(design: &Design) -> Result<()> {
    let wrong = |what: String| Err(Error::refused(format!("design: {what}")));
    let steps = &design.steps;
    for (i, step) in steps.iter().enumerate() {
        if steps[..i].iter().any(|other| other.id == step.id || other.name == step.name) {
            return wrong(format!("two steps have the number {} or the name {}", step.id, step.name));
        }
        if step.group.is_some_and(|group| !design.groups.iter().any(|other| other.id == group)) {
            return wrong(format!("the step {} is in a group that is not there", step.name));
        }
    }
    for group in &design.groups {
        let places: Vec<usize> = (0..steps.len()).filter(|i| steps[*i].group == Some(group.id)).collect();
        if places.is_empty() || places.windows(2).any(|two| two[1] != two[0] + 1) {
            return wrong(format!("the steps of the group {} do not follow each other", group.name));
        }
    }
    let highest = steps.iter().map(|step| step.id).chain(design.groups.iter().map(|group| group.id)).max();
    if highest.is_some_and(|highest| highest >= design.next) {
        return wrong("the next number is taken already".into());
    }
    if design.end.is_some_and(|end| end > steps.len()) {
        return wrong("it ends behind its last step".into());
    }
    for (i, parameter) in design.parameters.iter().enumerate() {
        if design.parameters[..i].iter().any(|other| other.name == parameter.name) {
            return wrong(format!("two parameters are called {}", parameter.name));
        }
    }
    Ok(())
}

fn table_in(all: &Reading) -> Result<Table> {
    let mut table = Table::default();
    let column = |one: &Reading| {
        if let Ok(name) = one.get("parameter") {
            return Ok(Varied::Parameter(name.text()?));
        }
        let step = one.get("step")?.count()?;
        Ok(match one.get("setting") {
            Ok(key) => Varied::Setting(step, key.text()?),
            Err(_) => Varied::IsOn(step),
        })
    };
    for column in all.get("columns")?.list(column)? {
        table.add_column(column)?;
    }
    for (name, cells) in all.get("lines")?.list(|one| Ok((one.get("name")?.text()?, one.get("cells")?.texts()?)))? {
        table.add_line(&name, &cells.iter().map(String::as_str).collect::<Vec<_>>())?;
    }
    table.choose(all.get("chosen")?.optional(Reading::text)?.as_deref())?;
    Ok(table)
}

fn among_in(one: &Reading) -> Result<Among> {
    let place = one.get("place")?;
    let numbers = place.optional(|place| place.list(Reading::count))?;
    Ok(Among {
        with: one.get("with")?.texts()?,
        without: one.get("without")?.texts()?,
        unlike: one.get("unlike")?.count()?,
        place: match numbers.as_deref() {
            None => None,
            Some([at, of]) if at < of => Some((*at, *of)),
            Some(_) => return place.wrong("this is no place among others"),
        },
    })
}

fn entry_in(one: &Reading) -> Result<Entry> {
    if one.json.as_text().is_some() {
        return Ok(Entry::Written(one.text()?));
    }
    if let Ok(names) = one.get("names") {
        return Ok(Entry::Names(names.texts()?));
    }
    if let Ok(faces) = one.get("faces") {
        let face = |one: &Reading| {
            Ok(FaceRef {
                body: one.get("body")?.text()?,
                names: one.get("names")?.texts()?,
                among: among_in(&one.get("among")?)?,
            })
        };
        return Ok(Entry::Faces(faces.list(face)?));
    }
    if let Ok(edges) = one.get("edges") {
        let edge = |one: &Reading| {
            let between = one.get("between")?;
            let Ok(sides) = <[Vec<String>; 2]>::try_from(between.list(Reading::texts)?) else {
                return between.wrong("an edge lies between two faces");
            };
            Ok(EdgeRef { body: one.get("body")?.text()?, between: sides, among: among_in(&one.get("among")?)? })
        };
        return Ok(Entry::Edges(edges.list(edge)?));
    }
    let row = |one: &Reading| Ok(Row { key: one.get("key")?.count()?, cells: one.get("cells")?.texts()? });
    let rows = one.get("rows")?;
    let all = rows.list(row)?;
    if (1..all.len()).any(|i| all[..i].iter().any(|other| other.key == all[i].key)) {
        return rows.wrong("two lines have one key");
    }
    Ok(Entry::Rows(all))
}

fn kept_in(all: &Reading, step: u32, files: &BTreeMap<String, Vec<u8>>) -> Result<Kept> {
    let file = |i: usize, kind: &str| {
        let name = format!("kept/{step}/{i}.{kind}");
        let data = files.get(&name).ok_or_else(|| Error::refused(format!("{name} is missing")))?;
        store::read(data).map_err(|error| Error::refused(format!("{name}: {error}")))
    };
    let mut bodies = Vec::new();
    let named = |one: &Reading| Ok((one.get("name")?.text()?, one.get("faces")?.list(Reading::texts)?));
    for (i, (name, faces)) in all.get("bodies")?.list(named)?.into_iter().enumerate() {
        let mut stored = file(i, "body")?;
        let part = stored.parts.pop().and_then(|part| Some((part.body, part.topology?)));
        let Some((body, topology)) = part.filter(|(_, topology)| topology.faces.len() == faces.len()) else {
            return all.wrong(&format!("the body {name} has other faces than its names"));
        };
        bodies.push((name, Arc::new(Shown::new(stored.shapes, body, topology, faces)?)));
    }
    let mut sketches = Vec::new();
    let named = |one: &Reading| Ok((one.get("name")?.text()?, one.get("borders")?.list(Reading::texts)?));
    for (i, (name, borders)) in all.get("sketches")?.list(named)?.into_iter().enumerate() {
        let shapes = file(i, "sketch")?.shapes;
        let [Surface::Plane { frame }] = shapes.surfaces[..] else { return all.wrong("a sketch lies on one plane") };
        if borders.iter().map(Vec::len).sum::<usize>() != shapes.borders.len() {
            return all.wrong(&format!("the sketch {name} has other sides than names"));
        }
        let mut curves = shapes.borders.into_iter().map(|border| border.curve);
        let borders = borders.into_iter().map(|names| names.into_iter().zip(curves.by_ref()).collect()).collect();
        sketches.push((name, Arc::new(Drawn { place: frame, borders })));
    }
    let value = |one: &Reading| {
        let power = |key: &str| {
            let one = one.get(key)?;
            let number = one.json.as_number().filter(|number| number.fract() == 0.0 && number.abs() < 1000.0);
            number.map_or_else(|| one.wrong("this is no power"), |number| Ok(number as i32))
        };
        let size = one.get("value")?;
        let number = size.json.as_number().map_or_else(|| size.wrong("this is no number"), Ok)?;
        Ok((one.get("name")?.text()?, Quantity { value: number, length: power("length")?, angle: power("angle")? }))
    };
    let (before, after) = (all.get("before")?.texts()?, all.get("after")?.texts()?);
    let grown = pairs(&all.get("grown")?.places()?);
    let changes = Changes {
        before,
        after,
        faces: fates_in(&all.get("changed faces")?)?,
        edges: fates_in(&all.get("changed edges")?)?,
        grown,
    };
    let values = all.get("values")?.list(value)?;
    let made = Made { bodies, gone: all.get("gone")?.texts()?, sketches, values, changes };
    Ok(Kept { key: all.get("key")?.text()?, made: Arc::new(made) })
}

fn pairs(all: &[At]) -> Vec<(At, At)> {
    all.chunks_exact(2).map(|two| (two[0], two[1])).collect()
}

fn fates_in(all: &Reading) -> Result<Fates> {
    let changed = |one: &Reading| match one.places()?.split_first() {
        Some((old, new)) if !new.is_empty() => Ok((*old, new.to_vec())),
        _ => one.wrong("a changed one leads to another"),
    };
    Ok(Fates {
        same: pairs(&all.get("same")?.places()?),
        changed: all.get("changed")?.list(changed)?,
        lost: all.get("lost")?.places()?,
        new: all.get("new")?.places()?,
    })
}
