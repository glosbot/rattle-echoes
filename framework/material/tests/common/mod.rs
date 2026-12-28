// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use io::json::Json;
use material::Library;
use std::path::PathBuf;

/// A small file with everything in it. The tests change one thing at a time.
pub const SMALL: &str = r##"{
"format": "materials-1",
"materials": [
  { "id": "metal-a", "name": "Metal A", "category": "metal/light", "look": "shiny",
    "processes": { "value": ["slm", "cnc"], "status": "documented", "source": "page 3" },
    "fusionNames": ["Fusion Metal"], "designNames": ["Part_*"],
    "properties": { "density": { "value": 4, "unit": "g/cm3", "status": "documented", "source": "page 1", "note": "bar" },
      "poissonsRatio": { "value": 0.3, "unit": "1", "status": "documented", "source": "page 2" },
      "youngsModulus": { "value": null, "unit": "GPa", "status": "unknown", "source": null } } },
  { "id": "plastic-b", "name": "Plastic B", "category": "plastic", "look": "clear",
    "processes": { "value": null, "status": "unknown", "source": null }, "properties": {} }
],
"looks": [
  { "id": "shiny", "name": "Shiny", "category": "metal/light", "colour": "#a0B0c0", "roughness": 0.2, "metalness": 1, "ior": 1.5,
    "transmission": 0, "absorption": null, "coat": 0, "sheen": 0, "anisotropy": 0.7, "emission": null,
    "textures": { "colour": null, "normal": null, "roughness": null, "widthMm": null, "rotationDeg": 0 }, "layers": null,
    "pattern": { "kind": "brushed", "scaleMm": 0.3, "direction": "longest" },
    "status": "provisional", "fusionNames": ["Metal - Shiny"], "designNames": ["Part_*", "Part_a_*", "Part_a_face"] },
  { "id": "clear", "name": "Clear", "category": "plastic/clear", "colour": "#e8f0f4", "roughness": 0.12, "metalness": 0, "ior": 1.57,
    "transmission": 0.9, "absorption": { "colour": "#dfeaf0", "distanceMm": 20 }, "coat": 0, "sheen": 0, "anisotropy": 0,
    "emission": { "colour": "#ffffff", "strength": 2 },
    "textures": { "colour": "wood/oak.png", "normal": null, "roughness": null, "widthMm": 200, "rotationDeg": 90 },
    "layers": { "heightMm": 0.2, "strength": 0.4, "direction": "z" }, "pattern": null, "status": "measured", "source": "photo 7", "searchWords": ["see-through"],
    "fusionNames": ["Plastic - Glossy (Clear)"] },
  { "id": "none", "name": "Plain grey", "category": "other", "colour": "#808080", "roughness": 0.6, "metalness": 0,
    "ior": 1.5, "transmission": 0, "absorption": null, "coat": 0, "sheen": 0, "anisotropy": 0, "emission": null,
    "textures": { "colour": null, "normal": null, "roughness": null, "widthMm": null, "rotationDeg": 0 }, "layers": null,
    "pattern": null, "status": "provisional" }
] }"##;

#[allow(dead_code)]
pub fn json(text: &str) -> Json {
    Json::read(text.as_bytes()).unwrap_or_else(|fault| panic!("{fault}: {text}"))
}

/// The object without one of its fields.
#[allow(dead_code)]
pub fn without(object: Json, key: &str) -> Json {
    let Json::Object(fields) = object else { panic!("{object:?} is not an object") };
    Json::Object(fields.into_iter().filter(|(name, _)| name != key).collect())
}

#[allow(dead_code)]
pub fn small() -> Library {
    read(SMALL, None, None).unwrap()
}

/// A library of one built-in file, with the texts of the user's `materials.json` and `looks.json`.
#[allow(dead_code)]
pub fn read(built_in: &str, materials: Option<&str>, looks: Option<&str>) -> Result<Library, material::Error> {
    Library::read(&[("small.json".to_string(), built_in.to_string())], materials, looks)
}

/// The folder of the small library that comes with the crate.
#[allow(dead_code)]
pub fn library() -> PathBuf {
    PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../material/library")
}

/// A new empty folder that goes away after the test.
#[allow(dead_code)]
pub struct Folder(pub PathBuf);

#[allow(dead_code)]
impl Folder {
    pub fn new(test: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("material-{}-{test}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    /// Writes a file and the folders above it.
    pub fn write(&self, file: &str, text: &str) {
        let file = self.0.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    pub fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.0.join(file)).unwrap()
    }

    /// The names of what is in a folder, sorted.
    pub fn files(&self, folder: &str) -> Vec<String> {
        let files = std::fs::read_dir(self.0.join(folder)).unwrap();
        let mut names: Vec<String> = files.map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
