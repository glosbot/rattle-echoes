// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! How a part looks: colour, shine, transparency, light of its own and pictures. The numbers are those of physically based
//! rendering, as glTF and Three.js have them.

use crate::entry::{Entry, Form, Head, Status, Stored};
use crate::fields::Fields;
use crate::layout::{list_of, put, take, text_or_null};
use crate::library::Library;
use crate::shelf::Shelf;
use crate::stated::Stated;
use crate::surface::{Layers, Pattern, PatternKind};
use io::json::Json;

/// Red, green and blue as on a screen (sRGB).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colour(pub [u8; 3]);

impl Colour {
    /// Reads "#rrggbb", in small or capital letters. Nothing when it is anything else.
    pub fn read(text: &str) -> Option<Colour> {
        let digits: Vec<u32> = text.strip_prefix('#')?.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
        if digits.len() != 6 {
            return None;
        }
        Some(Colour([0, 2, 4].map(|i| (digits[i] * 16 + digits[i + 1]) as u8)))
    }

    /// "#rrggbb" in small letters.
    pub fn write(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0[0], self.0[1], self.0[2])
    }

    /// The field `colour`, which has to be there. Black after a fault.
    fn take(fields: &mut Fields<'_>) -> Colour {
        let text = fields.text("colour");
        Colour::understand(&text, fields).unwrap_or(Colour([0; 3]))
    }

    /// A field that may be missing. Nothing after a fault, too.
    pub(crate) fn take_if_there(fields: &mut Fields<'_>, key: &str) -> Option<Colour> {
        match fields.take(key)? {
            Json::Text(text) => Colour::understand(&text, fields),
            _ => {
                fields.fault(&format!("{key:?} is not a text"));
                None
            }
        }
    }

    fn understand(text: &str, fields: &mut Fields<'_>) -> Option<Colour> {
        let colour = Colour::read(text);
        if colour.is_none() {
            fields.fault(&format!("{text:?} is not a colour like \"#1a2b3c\""));
        }
        colour
    }
}

/// How light is taken away inside a part that lets it through.
#[derive(Clone, Debug, PartialEq)]
pub struct Absorption {
    /// What is left of white light after the distance.
    pub colour: Colour,
    /// The path inside the part after which white light has taken on the colour.
    pub distance_mm: f64,
}

impl Absorption {
    fn read(mut fields: Fields<'_>) -> Option<Absorption> {
        let absorption = Absorption { colour: Colour::take(&mut fields), distance_mm: fields.number("distanceMm") };
        fields.close();
        Some(absorption)
    }

    fn write(&self) -> Json {
        Json::object(vec![("colour", Json::Text(self.colour.write())), ("distanceMm", Json::Number(self.distance_mm))])
    }
}

/// Light that the part gives off.
#[derive(Clone, Debug, PartialEq)]
pub struct Emission {
    /// The colour of the light.
    pub colour: Colour,
    /// Multiplies the colour. White with strength 1 is a white sheet in the light of the scene.
    pub strength: f64,
}

/// Pictures on the surface, as file names beside the library.
#[derive(Clone, Debug, PartialEq)]
pub struct Textures {
    /// The colours, instead of the one colour of the look.
    pub colour: Option<String>,
    /// Bumps, as directions of the surface.
    pub normal: Option<String>,
    /// The roughness, instead of the one number.
    pub roughness: Option<String>,
    /// The real width of the pictures. There is one as soon as there is a picture.
    pub width_mm: Option<f64>,
    /// How far the pictures are turned.
    pub rotation_deg: f64,
}

impl Textures {
    /// No pictures.
    pub const NONE: Textures =
        Textures { colour: None, normal: None, roughness: None, width_mm: None, rotation_deg: 0.0 };

    fn pictures(&self) -> impl Iterator<Item = &String> {
        [&self.colour, &self.normal, &self.roughness].into_iter().flatten()
    }

    /// Without a picture there is nothing to measure or turn.
    fn tidy(&mut self) {
        if self.pictures().next().is_none() {
            *self = Textures::NONE;
        }
    }
}

/// How a part appears. Shares go from 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// Id, names and category.
    pub head: Head,
    /// The colour of the surface; of a metal, that of its reflections.
    pub colour: Colour,
    /// From 0, a mirror, to 1, chalk.
    pub roughness: f64,
    /// 0 for plastic, wood or glass, 1 for bare metal. Between them lie paints and fillings with metal in them.
    pub metalness: f64,
    /// The refractive index, from 1 to 4.
    pub ior: f64,
    /// The share of the light that goes through.
    pub transmission: f64,
    /// What becomes of the light on its way through. Open and nothing are the same for an opaque look.
    pub absorption: Stated<Absorption>,
    /// The strength of a clear glossy coat on top.
    pub coat: f64,
    /// The soft shine of cloth, seen at a flat angle.
    pub sheen: f64,
    /// How much fine lines draw out a reflection. With a pattern of grain or strokes the lines run along its direction,
    /// otherwise on each wall across the direction of the layers. Above 0 there has to be one of the two.
    pub anisotropy: f64,
    /// Light of its own.
    pub emission: Option<Emission>,
    /// Pictures on the surface.
    pub textures: Textures,
    /// The layers of a print.
    pub layers: Stated<Layers>,
    /// Fibres, threads, strokes or plies.
    pub pattern: Stated<Pattern>,
    /// How sure all its numbers are.
    pub status: Status,
    /// What the colour rests on.
    pub source: Option<String>,
    /// Words that designs search for and that are in none of the names.
    pub search_words: Vec<String>,
}

/// What designs do with Fusion's looks: they copy one and set a property of the copy.
impl Look {
    /// Fusion's `opaque_albedo`, or `metal_f0` for a metal: a plain colour, which takes the place of a picture.
    pub fn set_colour(&mut self, colour: Colour) {
        self.colour = colour;
        self.textures.colour = None;
        self.textures.tidy();
    }

    /// Fusion's `surface_roughness`, from 0 to 1. It takes the place of a picture, too.
    pub fn set_roughness(&mut self, roughness: f64) {
        self.roughness = roughness;
        self.textures.roughness = None;
        self.textures.tidy();
    }

    /// The opacity of a design's colour, from 0 for clear to 255 for opaque. It says nothing about the way through the
    /// part, so the absorption of a look that was opaque is open then.
    pub fn set_alpha(&mut self, alpha: u8) {
        let was_opaque = self.transmission == 0.0;
        self.transmission = 1.0 - f64::from(alpha) / 255.0;
        if was_opaque && self.transmission > 0.0 && self.absorption == Stated::Nothing {
            self.absorption = Stated::Open;
        }
    }
}

impl Look {
    /// The fields that a viewer needs and that nobody has stated yet. The library of the program has no such look.
    pub fn unfinished(&self) -> Vec<&'static str> {
        [
            ("absorption", self.transmission > 0.0 && self.absorption.is_open()),
            ("layers", self.layers.is_open()),
            ("pattern", self.pattern.is_open()),
        ]
        .into_iter()
        .filter_map(|(field, is_open)| is_open.then_some(field))
        .collect()
    }

    /// Whether anything says where the lines of an anisotropy run.
    fn has_lines(&self) -> bool {
        let has_strokes = |pattern: &Pattern| matches!(pattern.kind, PatternKind::Grain | PatternKind::Brushed);
        self.layers.get().is_some() || self.pattern.get().is_some_and(has_strokes)
    }
}

impl Stored for Look {
    fn list() -> &'static str {
        "looks"
    }

    fn shelf(library: &Library) -> &Shelf<Look> {
        &library.looks
    }

    fn shelf_mut(library: &mut Library) -> &mut Shelf<Look> {
        &mut library.looks
    }

    fn read(value: Json, faults: &mut Vec<String>) -> Look {
        let mut fields = Fields::open("look".to_string(), value, faults);
        let head = Head::read("look", &mut fields);
        let look = Look {
            head,
            colour: Colour::take(&mut fields),
            roughness: fields.number("roughness"),
            metalness: fields.number("metalness"),
            ior: fields.number("ior"),
            transmission: fields.number("transmission"),
            absorption: fields.stated("absorption", Absorption::read),
            coat: fields.number("coat"),
            sheen: fields.number("sheen"),
            anisotropy: fields.number("anisotropy"),
            emission: fields.need_inner("emission").map(|mut inner| {
                let emission = Emission { colour: Colour::take(&mut inner), strength: inner.number("strength") };
                inner.close();
                emission
            }),
            textures: match fields.need_inner("textures") {
                Some(mut inner) => {
                    let textures = Textures {
                        colour: inner.maybe_text("colour"),
                        normal: inner.maybe_text("normal"),
                        roughness: inner.maybe_text("roughness"),
                        width_mm: inner.maybe_number("widthMm"),
                        rotation_deg: inner.number("rotationDeg"),
                    };
                    inner.close();
                    textures
                }
                None => Textures::NONE,
            },
            layers: fields.stated("layers", Layers::read),
            pattern: fields.stated("pattern", Pattern::read),
            status: Status::read(&mut fields),
            source: fields.maybe_text("source"),
            search_words: fields.texts("searchWords"),
        };
        fields.close_entry();
        look
    }

    fn write(&self, form: Form) -> Json {
        let number = Json::Number;
        let colour = |colour: Colour| Json::Text(colour.write());
        let mut fields = self.head.start();
        let emission = self
            .emission
            .as_ref()
            .map_or(Json::Null, |e| Json::object(vec![("colour", colour(e.colour)), ("strength", number(e.strength))]));
        let textures = Json::object(vec![
            ("colour", text_or_null(&self.textures.colour)),
            ("normal", text_or_null(&self.textures.normal)),
            ("roughness", text_or_null(&self.textures.roughness)),
            ("widthMm", self.textures.width_mm.map_or(Json::Null, Json::Number)),
            ("rotationDeg", number(self.textures.rotation_deg)),
        ]);
        fields.extend([
            ("colour", colour(self.colour)),
            ("roughness", number(self.roughness)),
            ("metalness", number(self.metalness)),
            ("ior", number(self.ior)),
            ("transmission", number(self.transmission)),
        ]);
        self.absorption.write("absorption", &mut fields, Absorption::write);
        fields.extend([
            ("coat", number(self.coat)),
            ("sheen", number(self.sheen)),
            ("anisotropy", number(self.anisotropy)),
            ("emission", emission),
            ("textures", textures),
        ]);
        self.layers.write("layers", &mut fields, Layers::write);
        self.pattern.write("pattern", &mut fields, Pattern::write);
        fields.extend([("status", Json::text(self.status.key())), ("source", text_or_null(&self.source))]);
        self.head.finish(&mut fields, form);
        if form == Form::File || !self.search_words.is_empty() {
            fields.push(("searchWords", list_of(&self.search_words)));
        }
        Json::object(fields)
    }

    /// Opaque matt grey. All of it is chosen for the screen, like every look. What nobody has said yet stays open.
    fn blank() -> Json {
        let look = Look {
            head: Head::blank("other"),
            colour: Colour([0xb8, 0xbc, 0xc2]),
            roughness: 0.7,
            metalness: 0.0,
            ior: 1.5,
            transmission: 0.0,
            absorption: Stated::Open,
            coat: 0.0,
            sheen: 0.0,
            anisotropy: 0.0,
            emission: None,
            textures: Textures::NONE,
            layers: Stated::Open,
            pattern: Stated::Open,
            status: Status::Provisional,
            source: None,
            search_words: Vec::new(),
        };
        look.write(Form::File)
    }

    /// An absorption, an emission, textures, layers and a pattern come whole. The `null` in the absorption of an opaque
    /// look says nothing. When the look begins to let light through, it goes, unless the request has an absorption.
    fn merge(mut old: Json, new: Json) -> Result<Json, String> {
        let Json::Object(fields) = new else { return Ok(new) };
        let is_opaque = |look: &Json| look.get("transmission") == Some(&Json::Number(0.0));
        let was_opaque = is_opaque(&old);
        let mut is_stated = false;
        for (key, value) in fields {
            is_stated |= key == "absorption";
            put(&mut old, &key, value);
        }
        if was_opaque && !is_opaque(&old) && !is_stated && old.get("absorption") == Some(&Json::Null) {
            take(&mut old, "absorption");
        }
        Ok(old)
    }

    fn needed(library: &Library, id: &str) -> Option<String> {
        let user = library.materials.own().find(|material| material.look.as_deref() == Some(id))?;
        Some(format!("the material {:?} has this look", user.head.name))
    }
}

impl Entry for Look {
    fn kind() -> &'static str {
        "look"
    }

    fn head(&self) -> &Head {
        &self.head
    }

    fn head_mut(&mut self) -> &mut Head {
        &mut self.head
    }

    fn wrong_values(&self) -> Vec<String> {
        let mut faults = Vec::new();
        let layers = self.layers.get().map_or(0.0, |layers| layers.strength);
        let pattern = self.pattern.get().and_then(|pattern| pattern.strength).unwrap_or(1.0);
        for (name, share) in [
            ("roughness", self.roughness),
            ("metalness", self.metalness),
            ("transmission", self.transmission),
            ("coat", self.coat),
            ("sheen", self.sheen),
            ("anisotropy", self.anisotropy),
            ("strength of the layers", layers),
            ("strength of the pattern", pattern),
        ] {
            if !(0.0..=1.0).contains(&share) {
                faults.push(format!("the {name} is {share} and not between 0 and 1"));
            }
        }
        if !(1.0..=4.0).contains(&self.ior) {
            faults.push(format!("the ior is {} and not between 1 and 4", self.ior));
        }
        for (name, length) in [
            ("distance of the absorption", self.absorption.get().map(|absorption| absorption.distance_mm)),
            ("width of the textures", self.textures.width_mm),
            ("height of the layers", self.layers.get().map(|layers| layers.height_mm)),
            ("scale of the pattern", self.pattern.get().map(|pattern| pattern.scale_mm)),
        ] {
            if length.is_some_and(|length| !(length.is_finite() && length > 0.0)) {
                faults.push(format!("the {name} is not above 0"));
            }
        }
        if self.anisotropy > 0.0 && !self.has_lines() {
            let needs = "needs layers, or a pattern \"brushed\" or \"grain\", that say where its lines run";
            faults.push(format!("the anisotropy {needs}"));
        }
        let is_plywood = |pattern: &Pattern| pattern.kind == PatternKind::Plies;
        if self.pattern.get().is_some_and(|pattern| pattern.dark_colour.is_some() && !is_plywood(pattern)) {
            faults.push("only a pattern \"plies\" has a dark colour".to_string());
        }
        if self.emission.as_ref().is_some_and(|emission| !(emission.strength.is_finite() && emission.strength >= 0.0)) {
            faults.push("the strength of the emission is below 0".to_string());
        }
        if !self.textures.rotation_deg.is_finite() {
            faults.push("the rotation of the textures is not a number".to_string());
        }
        for picture in self.textures.pictures() {
            if picture.contains(['\\', ':'])
                || picture.starts_with('~')
                || picture.split('/').any(|part| part.is_empty() || part == "." || part == "..")
            {
                faults.push(format!("the picture {picture:?} is not a file below the library"));
            }
        }
        if self.textures.pictures().next().is_some() && self.textures.width_mm.is_none() {
            faults.push("the textures have no width in millimetres".to_string());
        }
        let has_source = self.source.as_ref().is_some_and(|source| !source.trim().is_empty());
        match self.status {
            Status::Unknown => faults.push("a look has values, so its status is not unknown".to_string()),
            Status::Provisional => {}
            _ if has_source => {}
            status => faults.push(format!("the status is {}, but there is no source", status.key())),
        }
        faults
    }
}
