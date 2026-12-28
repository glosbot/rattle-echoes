// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a part is made of: its physical values, each with its unit and origin.

use crate::entry::{Entry, Form, Head, Sourced, Stored, merge_value, same_value};
use crate::fields::{Fields, texts};
use crate::layout::{list_of, put, take, text_or_null};
use crate::library::Library;
use crate::look::Colour;
use crate::shelf::Shelf;
use io::json::Json;

/// How a part can be made of a material.
const PROCESSES: [&str; 6] = ["fdm", "resin", "cnc", "slm", "laser", "casting"];

/// What the former list of the user knows about light.
const CLARITIES: [&str; 3] = ["opaque", "translucent", "clear"];

/// A physical property. Each has one unit, and a value in another one is refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Property {
    /// In g/cm3.
    Density,
    /// Stiffness against pulling, in GPa.
    YoungsModulus,
    /// Stiffness against shearing, in GPa.
    ShearModulus,
    /// How much a bar gets thinner when it is pulled, as a share of how much it gets longer. Above -1, at most 0.5.
    PoissonsRatio,
    /// The stress from which a part stays bent, in MPa.
    YieldStrength,
    /// The highest stress before it tears, in MPa.
    UltimateTensileStrength,
    /// How much longer it is when it tears, in per cent.
    Elongation,
    /// In W/(m K).
    ThermalConductivity,
    /// How much longer it gets with each kelvin, in millionths. Below 0 when it shrinks.
    LinearExpansion,
    /// In J/(kg K).
    SpecificHeat,
    /// In degrees Celsius. The note says by which test.
    SofteningTemperature,
    /// 1 is empty space.
    RefractiveIndex,
    /// The share of light that is lost on the way, per millimetre.
    Absorption,
    /// The share of the light that goes through and is scattered, in per cent.
    Haze,
    /// Against empty space, which has 1.
    DielectricConstant,
    /// In ohm metres.
    Resistivity,
}

impl Property {
    /// Every property, in the order of the files.
    pub const ALL: [Property; 16] = [
        Property::Density,
        Property::YoungsModulus,
        Property::ShearModulus,
        Property::PoissonsRatio,
        Property::YieldStrength,
        Property::UltimateTensileStrength,
        Property::Elongation,
        Property::ThermalConductivity,
        Property::LinearExpansion,
        Property::SpecificHeat,
        Property::SofteningTemperature,
        Property::RefractiveIndex,
        Property::Absorption,
        Property::Haze,
        Property::DielectricConstant,
        Property::Resistivity,
    ];

    /// The name in the file, the name for people, and the only unit that is accepted.
    fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Property::Density => ("density", "density", "g/cm3"),
            Property::YoungsModulus => ("youngsModulus", "Young's modulus", "GPa"),
            Property::ShearModulus => ("shearModulus", "shear modulus", "GPa"),
            Property::PoissonsRatio => ("poissonsRatio", "Poisson's ratio", "1"),
            Property::YieldStrength => ("yieldStrength", "yield strength", "MPa"),
            Property::UltimateTensileStrength => ("ultimateTensileStrength", "ultimate tensile strength", "MPa"),
            Property::Elongation => ("elongation", "elongation", "%"),
            Property::ThermalConductivity => ("thermalConductivity", "thermal conductivity", "W/(m K)"),
            Property::LinearExpansion => ("linearExpansion", "linear expansion", "1e-6/K"),
            Property::SpecificHeat => ("specificHeat", "specific heat", "J/(kg K)"),
            Property::SofteningTemperature => ("softeningTemperature", "softening temperature", "degC"),
            Property::RefractiveIndex => ("refractiveIndex", "refractive index", "1"),
            Property::Absorption => ("absorption", "absorption", "1/mm"),
            Property::Haze => ("haze", "haze", "%"),
            Property::DielectricConstant => ("dielectricConstant", "dielectric constant", "1"),
            Property::Resistivity => ("resistivity", "resistivity", "ohm m"),
        }
    }

    /// The name of the field in a file.
    pub fn key(self) -> &'static str {
        self.words().0
    }

    /// The name for people.
    pub fn name(self) -> &'static str {
        self.words().1
    }

    /// The only unit that is accepted, "1" for a plain number.
    pub fn unit(self) -> &'static str {
        self.words().2
    }

    /// Whether nature allows the value at all.
    fn is_possible(self, value: f64) -> bool {
        match self {
            Property::PoissonsRatio => value > -1.0 && value <= 0.5,
            Property::Elongation | Property::Absorption => value >= 0.0,
            Property::Haze => (0.0..=100.0).contains(&value),
            Property::LinearExpansion => true,
            Property::SofteningTemperature => value > -273.15,
            Property::RefractiveIndex | Property::DielectricConstant => value >= 1.0,
            _ => value > 0.0,
        }
    }
}

/// One physical value, in the unit of its property.
pub type Quantity = Sourced<f64>;

fn read_quantity(property: Property, mut fields: Fields<'_>) -> Quantity {
    let quantity = Sourced::read(&mut fields, |value| match value {
        Json::Number(number) => Ok(number),
        _ => Err("the value is not a number".to_string()),
    });
    let unit = fields.maybe_text("unit");
    if unit.is_none() && quantity.value.is_some() && property.unit() != "1" {
        fields.fault(&format!("the unit is missing; it is {:?}", property.unit()));
    } else if unit.as_deref().is_some_and(|unit| unit != property.unit()) {
        fields.fault(&format!("the unit has to be {:?}", property.unit()));
    }
    fields.close();
    quantity
}

/// What a part is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    /// Id, names and category.
    pub head: Head,
    /// The id of the look that a part has if nothing else sets one.
    pub look: Option<String>,
    /// How a part can be made of it: "fdm", "resin", "cnc", "slm", "laser" and "casting".
    pub processes: Sourced<Vec<String>>,
    /// What the user's own list says beside the look, from the time before there were looks.
    pub colour: Sourced<Colour>,
    /// The same for "opaque", "translucent" or "clear".
    pub clarity: Sourced<String>,
    /// In the order of `Property::ALL`.
    quantities: Vec<Quantity>,
}

impl Material {
    /// A value, which may be unknown.
    pub fn get(&self, property: Property) -> &Quantity {
        &self.quantities[property as usize]
    }

    /// Exchanges a value. The library checks it when it takes the material.
    pub fn set(&mut self, property: Property, quantity: Quantity) {
        self.quantities[property as usize] = quantity;
    }
}

/// The kinds of the former list, each with the category that a new entry gets for it.
const KINDS: [(&str, &str); 6] = [
    ("filament", "plastic/filament"),
    ("resin", "plastic/resin"),
    ("wood", "wood"),
    ("metal", "metal"),
    ("magnet", "metal/magnet"),
    ("other", "other"),
];

/// The kind that the former list would have given to an entry in the form of a file.
fn kind_of(material: &Json) -> &'static str {
    let category = match material.get("category") {
        Some(Json::Text(category)) => category.as_str(),
        _ => "",
    };
    let is_printed = match material.get("processes").and_then(|processes| processes.get("value")) {
        Some(Json::List(names)) => names.contains(&Json::text("fdm")),
        _ => false,
    };
    match category {
        "metal/magnet" => "magnet",
        "plastic/resin" => "resin",
        "plastic/filament" => "filament",
        _ if is_printed => "filament",
        _ => match category.split('/').next() {
            Some("metal") => "metal",
            Some("wood") => "wood",
            _ => "other",
        },
    }
}

/// The kind of a request goes into the category, unless that says more already.
fn merge_kind(material: &mut Json, kind: &Json, old_category: Option<Json>) -> Result<(), String> {
    let Some((name, category)) = KINDS.iter().find(|(name, _)| *kind == Json::text(*name)) else {
        return Err("there is no such kind".to_string());
    };
    let is_right = kind_of(material) == *name;
    let now = material.get("category");
    if !is_right && now != old_category.as_ref() {
        return Err(format!("the kind {name:?} and the category contradict each other"));
    }
    if !is_right || now == Some(&Json::text("other")) {
        put(material, "category", Json::text(*category));
    }
    Ok(())
}

fn merge_density(material: &mut Json, density: Json, old_density: Option<Json>) -> Result<(), String> {
    let is_old = |value: Option<&Json>| match (&old_density, value) {
        (Some(old), Some(value)) => same_value(old, value),
        _ => false,
    };
    if is_old(Some(&density)) {
        return Ok(());
    }
    let Some(mut properties) = material.get("properties").cloned() else { return Ok(()) };
    let now = properties.get("density");
    if !is_old(now) && !now.is_some_and(|now| same_value(now, &density)) {
        return Err("\"density\" and \"densityGcm3\" contradict each other".to_string());
    }
    let mut density = density;
    put(&mut density, "unit", Json::text(Property::Density.unit()));
    put(&mut properties, "density", density);
    put(material, "properties", properties);
    Ok(())
}

impl Stored for Material {
    fn list() -> &'static str {
        "materials"
    }

    fn shelf(library: &Library) -> &Shelf<Material> {
        &library.materials
    }

    fn shelf_mut(library: &mut Library) -> &mut Shelf<Material> {
        &mut library.materials
    }

    fn read(value: Json, faults: &mut Vec<String>) -> Material {
        let mut fields = Fields::open("material".to_string(), value, faults);
        let head = Head::read("material", &mut fields);
        let look = fields.maybe_text("look");
        let mut quantities = vec![Sourced::unknown(); Property::ALL.len()];
        if let Some(mut properties) = fields.need_inner("properties") {
            for property in Property::ALL {
                if let Some(inner) = properties.inner(property.key()) {
                    quantities[property as usize] = read_quantity(property, inner);
                }
            }
            properties.close();
        }
        let processes = fields.sourced("processes", |value| match value {
            Json::List(values) => texts(values).ok_or("something in the list is not a text".to_string()),
            _ => Err("the value is not a list".to_string()),
        });
        let colour = fields.sourced("colour", |value| match &value {
            Json::Text(text) => Colour::read(text).ok_or("the value is not a colour like \"#1a2b3c\"".to_string()),
            _ => Err("the value is not a text".to_string()),
        });
        let clarity = fields.sourced("clarity", |value| match value {
            Json::Text(text) => Ok(text),
            _ => Err("the value is not a text".to_string()),
        });
        fields.close_entry();
        Material { head, look, processes, colour, clarity, quantities }
    }

    fn write(&self, form: Form) -> Json {
        let mut fields = self.head.start();
        fields.push(("look", text_or_null(&self.look)));
        fields.push(("processes", self.processes.write(None, |names| list_of(names))));
        let write = |p: Property| self.get(p).write(Some(p.unit()), |value| Json::Number(*value));
        fields.push(("properties", Json::object(Property::ALL.into_iter().map(|p| (p.key(), write(p))))));
        self.head.finish(&mut fields, form);
        let colour = self.colour.write(None, |colour| Json::Text(colour.write()));
        let clarity = self.clarity.write(None, |clarity| Json::text(clarity));
        if form == Form::File {
            if self.colour != Sourced::unknown() {
                fields.push(("colour", colour));
            }
            if self.clarity != Sourced::unknown() {
                fields.push(("clarity", clarity));
            }
        } else {
            if self.head.note.is_none() {
                fields.push(("note", Json::Null));
            }
            // The former fields stay until the page no longer reads them.
            fields.push(("kind", Json::text(kind_of(&self.write(Form::File)))));
            fields.push(("colour", colour));
            fields.push(("clarity", clarity));
            fields.push(("densityGcm3", self.get(Property::Density).write(None, |value| Json::Number(*value))));
        }
        Json::object(fields)
    }

    fn blank() -> Json {
        let head = Head::blank("other");
        let material = Material {
            head,
            look: None,
            processes: Sourced::unknown(),
            colour: Sourced::unknown(),
            clarity: Sourced::unknown(),
            quantities: vec![Sourced::unknown(); Property::ALL.len()],
        };
        material.write(Form::File)
    }

    fn merge(mut old: Json, new: Json) -> Result<Json, String> {
        let Json::Object(fields) = new else { return Ok(new) };
        let (old_kind, old_category) = (Json::text(kind_of(&old)), old.get("category").cloned());
        let old_density = old.get("properties").and_then(|properties| properties.get("density")).cloned();
        let (mut kind, mut density) = (None, None);
        for (key, value) in fields {
            match key.as_str() {
                "kind" => kind = Some(value),
                "densityGcm3" => density = Some(value),
                "processes" | "colour" | "clarity" => {
                    let value = merge_value(old.get(&key), value);
                    put(&mut old, &key, value);
                }
                "properties" => {
                    let Json::Object(values) = value else {
                        put(&mut old, &key, value);
                        continue;
                    };
                    let mut properties = take(&mut old, &key).unwrap_or(Json::Object(Vec::new()));
                    for (name, value) in values {
                        let value = merge_value(properties.get(&name), value);
                        put(&mut properties, &name, value);
                    }
                    put(&mut old, &key, properties);
                }
                _ => put(&mut old, &key, value),
            }
        }
        if let Some(density) = density {
            merge_density(&mut old, density, old_density)?;
        }
        // An entry can turn into another kind through its category or its processes. Then the old kind means nothing.
        if let Some(kind) = kind.filter(|kind| *kind != old_kind) {
            merge_kind(&mut old, &kind, old_category)?;
        }
        Ok(old)
    }

    fn missing(&self, library: &Library) -> Option<String> {
        let look = self.look.as_ref()?;
        let wrong = library.looks.find(look).err()?;
        Some(format!("material {:?}: {wrong}", self.head.id))
    }
}

impl Entry for Material {
    fn kind() -> &'static str {
        "material"
    }

    fn head(&self) -> &Head {
        &self.head
    }

    fn head_mut(&mut self) -> &mut Head {
        &mut self.head
    }

    fn wrong_values(&self) -> Vec<String> {
        let mut faults = Vec::new();
        for property in Property::ALL {
            let quantity = self.get(property);
            faults.extend(quantity.fault(property.name()));
            if let Some(value) = quantity.value
                && !(value.is_finite() && property.is_possible(value))
            {
                faults.push(format!("the {} cannot be {value} {}", property.name(), property.unit()));
            }
        }
        faults.extend(self.processes.fault("list of processes"));
        faults.extend(self.colour.fault("colour"));
        faults.extend(self.clarity.fault("clarity"));
        if self.clarity.value.as_ref().is_some_and(|clarity| !CLARITIES.contains(&clarity.as_str())) {
            faults.push(format!("the clarity is not one of {}", CLARITIES.join(", ")));
        }
        let processes = self.processes.value.as_deref().unwrap_or_default();
        for (i, process) in processes.iter().enumerate() {
            if !PROCESSES.contains(&process.as_str()) {
                faults.push(format!("there is no process {process:?}"));
            }
            if processes[..i].contains(process) {
                faults.push(format!("the process {process:?} comes twice"));
            }
        }
        faults
    }
}
