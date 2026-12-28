// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the service does with the lists of materials, of looks and of the stock. All stock here is made up.

use crate::common::{Folder, SMALL, json, library, without};
use crate::has_the_form;
use io::json::Json;
use material::{Answer, Error, List, Store};

const NOTHING_YET: &str = r#"{ "format": "materials-1", "materials": [] }"#;

struct Service {
    folder: Folder,
    store: Store,
}

fn open(folder: &Folder) -> Result<Store, Error> {
    Store::open(&folder.0.join("library"), &folder.0.join("documents"), &folder.0.join("Exports"))
}

fn key(list: List) -> &'static str {
    match list {
        List::Materials => "materials",
        List::Looks => "looks",
        List::Stock => "stock",
    }
}

fn text<'a>(entry: &'a Json, field: &str) -> &'a str {
    match entry.get(field) {
        Some(Json::Text(text)) => text,
        other => panic!("{field} is {other:?}"),
    }
}

impl Service {
    /// The small library and these files of the user.
    fn new(test: &str, files: &[(&str, &str)]) -> Service {
        let folder = Folder::new(test);
        folder.write("library/small.json", SMALL);
        for (file, text) in files {
            folder.write(&format!("documents/{file}"), text);
        }
        let store = open(&folder).unwrap();
        Service { folder, store }
    }

    /// A user who has nothing yet.
    fn empty(test: &str) -> Service {
        Service::new(test, &[("materials.json", NOTHING_YET)])
    }

    /// Closes the program and opens it again.
    fn reopen(&mut self) {
        self.store = open(&self.folder).unwrap();
    }

    fn check(&self, list: List, answer: &Answer) -> Json {
        let body = json(&answer.body);
        let form = if answer.status == 200 { format!("{}#list", key(list)) } else { "error".to_string() };
        has_the_form(&form, &body);
        body
    }

    /// The whole list.
    fn get(&self, list: List) -> Json {
        self.check(list, &self.store.get(list))
    }

    fn entries(&self, list: List) -> Vec<Json> {
        match self.get(list).get(key(list)) {
            Some(Json::List(entries)) => entries.clone(),
            other => panic!("{other:?}"),
        }
    }

    fn ids(&self, list: List) -> Vec<String> {
        self.entries(list).iter().map(|entry| text(entry, "id").to_string()).collect()
    }

    fn entry(&self, list: List, id: &str) -> Json {
        let found = self.entries(list).into_iter().find(|entry| text(entry, "id") == id);
        found.unwrap_or_else(|| panic!("there is no {id}"))
    }

    fn revision(&self, list: List) -> f64 {
        match self.get(list).get("revision") {
            Some(Json::Number(revision)) => *revision,
            other => panic!("{other:?}"),
        }
    }

    /// Does a change that has to work.
    fn does(&mut self, list: List, request: &str) -> Answer {
        has_the_form(&format!("{}#change", key(list)), &json(request));
        let answer = self.store.post(list, request, &[]);
        assert_eq!(answer.status, 200, "{request} gave {}", answer.body);
        let body = without(self.check(list, &answer), "exported");
        assert_eq!(body, self.get(list));
        answer
    }

    /// Exports, and returns the file that the answer names.
    fn exports(&mut self, list: List, request: &str) -> String {
        let answer = self.does(list, request);
        text(&json(&answer.body), "exported").to_string()
    }

    /// Asks for a change that has to be refused, and nothing may have changed. Returns the message.
    fn refuses(&mut self, list: List, request: &str, status: u16, code: &str) -> String {
        self.refuses_in_use(list, request, &[], status, code)
    }

    fn refuses_in_use(&mut self, list: List, request: &str, in_use: &[&str], status: u16, code: &str) -> String {
        let before = self.get(list);
        let answer = self.store.post(list, request, in_use);
        let error = self.check(list, &answer).get("error").unwrap_or_else(|| panic!("{request} was done")).clone();
        assert_eq!((answer.status, text(&error, "code")), (status, code), "{request} gave {}", answer.body);
        assert_eq!(self.get(list), before);
        text(&error, "message").to_string()
    }
}

#[test]
fn adds() {
    let mut service = Service::empty("adds");
    let request = r##"{ "op": "add", "material": { "name": "My Alloy", "category": "metal/light", "look": "shiny",
        "properties": { "density": { "value": 4.4, "unit": "g/cm3", "status": "measured", "source": "own scale" } } } }"##;
    service.does(List::Materials, request);
    let alloy = service.entry(List::Materials, "my-alloy");
    let density = alloy.get("properties").unwrap().get("density").unwrap();
    assert_eq!((density.get("value"), text(density, "source")), (Some(&Json::Number(4.4)), "own scale"));
    // What nobody said is unknown, and is not made up.
    assert_eq!(text(alloy.get("processes").unwrap(), "status"), "unknown");
    assert_eq!(text(alloy.get("properties").unwrap().get("haze").unwrap(), "status"), "unknown");
    assert_eq!((alloy.get("builtIn"), alloy.get("note")), (Some(&Json::Bool(false)), Some(&Json::Null)));

    service.does(List::Looks, r##"{ "op": "add", "look": { "name": "Red", "colour": "#C00000" } }"##);
    let red = service.entry(List::Looks, "red");
    assert_eq!((text(&red, "colour"), text(&red, "status")), ("#c00000", "provisional"));

    for (list, request, status, code) in [
        (List::Materials, r#"{ "op": "add", "material": { "name": "METAL A" } }"#, 409, "api/material-exists"),
        // The name of one may not be the id of another, because the older documents have either.
        (List::Materials, r#"{ "op": "add", "material": { "name": "metal-a" } }"#, 409, "api/material-exists"),
        (List::Materials, r#"{ "op": "add", "material": { "category": "metal" } }"#, 422, "api/material"),
        (List::Materials, r#"{ "op": "add", "material": { "id": "x", "name": "X" } }"#, 422, "api/material"),
        (List::Materials, r#"{ "op": "add", "material": { "name": "X", "look": "gone" } }"#, 422, "api/material"),
        (List::Materials, r#"{ "op": "add", "material": { "name": "X", "place": "left" } }"#, 422, "api/material"),
        (List::Materials, r#"{ "op": "add", "material": { "name": "X", "builtIn": true } }"#, 400, "api/args"),
        (List::Materials, r#"{ "op": "add" }"#, 400, "api/args"),
        (List::Looks, r#"{ "op": "add", "look": { "name": "X", "roughness": 3 } }"#, 422, "api/look"),
        (List::Looks, r#"{ "op": "add", "look": { "name": "Shiny" } }"#, 409, "api/look-exists"),
    ] {
        service.refuses(list, request, status, code);
    }
}

/// What nobody has stated about a look is absent, and `null` is what somebody has stated.
#[test]
fn says_what_is_not_stated_about_a_look() {
    let mut service = Service::empty("stated");
    service.does(List::Looks, r#"{ "op": "add", "look": { "name": "New" } }"#);
    let fields = |service: &Service| {
        let look = service.entry(List::Looks, "new");
        ["absorption", "layers", "pattern"].map(|field| look.get(field).map(|value| *value != Json::Null))
    };
    assert_eq!(fields(&service), [None, None, None]);
    let edit = |change: &str| format!(r#"{{ "op": "edit", "id": "new", "look": {{ {change} }} }}"#);
    service.does(List::Looks, &edit(r#""pattern": null, "layers": null, "absorption": null"#));
    assert_eq!(fields(&service), [Some(false), Some(false), Some(false)]);
    // The null of an opaque look does not say that the clear one has no colour.
    service.does(List::Looks, &edit(r#""transmission": 0.5"#));
    assert_eq!(fields(&service), [None, Some(false), Some(false)]);
    service.does(List::Looks, &edit(r#""absorption": null"#));
    service.does(List::Looks, &edit(r#""transmission": 0.6"#));
    assert_eq!(fields(&service)[0], Some(false));
    service.does(List::Looks, &edit(r#""transmission": 0"#));
    service.does(List::Looks, &edit(r#""transmission": 0.5, "absorption": null"#));
    assert_eq!(fields(&service)[0], Some(false));

    let message = service.refuses(List::Looks, &edit(r#""anisotropy": 0.5"#), 422, "api/look");
    assert!(message.contains("needs layers, or a pattern"), "{message}");
    let layers = r#""anisotropy": 0.5, "layers": { "heightMm": 0.2, "strength": 0.4 }"#;
    let message = service.refuses(List::Looks, &edit(layers), 422, "api/look");
    assert!(message.contains("\"direction\" is missing"), "{message}");
    service.does(List::Looks, &edit(&layers.replace("0.4 }", "0.4, \"direction\": \"x\" }")));
    service.reopen();
    assert_eq!(fields(&service), [Some(false), Some(true), Some(false)]);
}

#[test]
fn makes_ids_from_names() {
    let mut service = Service::empty("ids");
    for name in ["Größe 1", "PLA", "PLA+", "PLA*", "銅"] {
        service.does(List::Materials, &format!(r#"{{ "op": "add", "material": {{ "name": "{name}" }} }}"#));
    }
    assert_eq!(service.ids(List::Materials)[2..], ["grosse-1", "pla", "pla-2", "pla-3", "material"]);
    service.does(List::Materials, r#"{ "op": "edit", "id": "pla", "material": { "name": "pla-4" } }"#);
    service.does(List::Materials, r#"{ "op": "add", "material": { "name": "PLA?" } }"#);
    assert_eq!(service.ids(List::Materials)[7..], ["pla-5"]);
}

/// Nothing that the user had is lost: each own entry goes into the archive as it was before a change.
#[test]
fn keeps_an_entry_before_it_changes_or_goes() {
    let mut service = Service::empty("archive");
    service.does(List::Looks, r##"{ "op": "add", "look": { "name": "Red", "colour": "#c00000" } }"##);
    service.does(List::Looks, r#"{ "op": "favourite", "id": "red", "favourite": true }"#);
    service.does(List::Looks, r#"{ "op": "duplicate", "id": "red" }"#);
    assert_eq!(service.folder.files("documents"), ["looks.json", "materials.json"]);
    let before = service.entry(List::Looks, "red");
    service.does(List::Looks, r##"{ "op": "edit", "id": "red", "look": { "colour": "#d00000" } }"##);
    service.does(List::Looks, r#"{ "op": "remove", "id": "red" }"#);
    assert_eq!(service.folder.files("documents/archive"), ["look-red-4.json", "look-red-5.json"]);
    // What is in the archive can be imported again.
    let kept = json(&service.folder.read("documents/archive/look-red-4.json"));
    let import = Json::object(vec![("op", Json::text("import")), ("looks", kept.get("looks").unwrap().clone())]);
    service.does(List::Looks, &import.write().unwrap());
    assert_eq!(text(&service.entry(List::Looks, "red"), "colour"), text(&before, "colour"));
}

#[test]
fn edits_own_entries_only() {
    let mut service = Service::empty("edits");
    service.does(List::Materials, r#"{ "op": "duplicate", "id": "metal-a" }"#);
    let before = service.entry(List::Materials, "metal-a-copy");
    let request = r#"{ "op": "edit", "id": "metal-a-copy", "material": { "name": "Mine", "look": null,
        "processes": { "value": ["cnc"], "status": "owner", "source": "chosen" } } }"#;
    service.does(List::Materials, request);
    // The id stays, because documents name it. So does what the request does not name.
    let after = service.entry(List::Materials, "metal-a-copy");
    assert_eq!((text(&after, "name"), after.get("look")), ("Mine", Some(&Json::Null)));
    assert_eq!(text(after.get("processes").unwrap(), "status"), "owner");
    assert_eq!(after.get("properties"), before.get("properties"));
    let density = |material: &Json| material.get("properties").unwrap().get("density").unwrap().clone();
    assert_eq!(text(&density(&after), "note"), "bar");

    let fault = service.refuses(
        List::Materials,
        r#"{ "op": "edit", "id": "metal-a", "material": { "name": "X" } }"#,
        409,
        "api/built-in",
    );
    assert_eq!(fault, "the material \"metal-a\" is built in and cannot be changed; duplicate it first");
    for (request, status, code) in [
        (r#"{ "op": "edit", "id": "gone", "material": { "name": "X" } }"#, 404, "api/material"),
        (r#"{ "op": "edit", "material": { "name": "X" } }"#, 400, "api/args"),
        (r#"{ "op": "edit", "id": "metal-a-copy", "material": { "id": "x" } }"#, 400, "api/args"),
        (r#"{ "op": "edit", "id": "metal-a-copy", "material": { "favourite": true } }"#, 400, "api/args"),
        (r#"{ "op": "edit", "id": "metal-a-copy", "material": { "name": "Plastic B" } }"#, 409, "api/material-exists"),
        (r#"{ "op": "edit", "id": "metal-a-copy", "material": { "look": "gone" } }"#, 422, "api/material"),
        (r#"{ "op": "edit", "id": "metal-a-copy", "material": { "processes": ["cnc"] } }"#, 422, "api/material"),
        (r#"{ "op": "edit", "id": "metal-a-copy", "material": 7 }"#, 422, "api/material"),
    ] {
        service.refuses(List::Materials, request, status, code);
    }
}

/// The page can send an entry back as it got it. Then nothing changes but the revision, not even in the file.
#[test]
fn an_entry_that_comes_back_unchanged_stays_as_it_is() {
    let folder = Folder::new("unchanged");
    let documents = folder.0.join("documents");
    let mut store = Store::open(&library(), &documents, &folder.0.join("Exports")).unwrap();
    let revision = |line: &&str| !line.contains("\"revision\"");
    for (list, kind) in [(List::Materials, "material"), (List::Looks, "look")] {
        let entries = |answer: Answer| match json(&answer.body).get(key(list)) {
            Some(Json::List(entries)) => entries.clone(),
            other => panic!("{other:?}"),
        };
        // Copies of the built-in entries, of all materials and of some looks.
        for entry in entries(store.get(list)).iter().step_by(if kind == "look" { 3 } else { 1 }) {
            let request = Json::object(vec![("op", Json::text("duplicate")), ("id", entry.get("id").unwrap().clone())]);
            assert_eq!(store.post(list, &request.write().unwrap(), &[]).status, 200);
        }
        let file = format!("documents/{}.json", key(list));
        let before = folder.read(&file);
        for entry in entries(store.get(list)) {
            if entry.get("builtIn") == Some(&Json::Bool(true)) {
                continue;
            }
            let answer =
                store.post(list, &Json::object(vec![("op", Json::text("edit")), (kind, entry)]).write().unwrap(), &[]);
            assert_eq!(answer.status, 200, "{}", answer.body);
        }
        let after = folder.read(&file);
        assert!(before != after && before.lines().filter(revision).eq(after.lines().filter(revision)), "{file}");
    }
}

/// The four fields of the present page go into the new ones.
#[test]
fn understands_the_fields_of_the_former_page() {
    let mut service = Service::empty("former");
    let request = r##"{ "op": "add", "material": { "name": "Reel", "kind": "filament", "note": "new",
        "densityGcm3": { "value": 1.25, "status": "measured", "source": "own scale" },
        "colour": { "value": "#1a2b3c", "status": "measured", "source": "photo" },
        "clarity": { "value": "opaque", "status": "owner", "source": "seen" } } }"##;
    service.does(List::Materials, request);
    let reel = service.entry(List::Materials, "reel");
    assert_eq!((text(&reel, "category"), text(&reel, "kind")), ("plastic/filament", "filament"));
    let density = reel.get("properties").unwrap().get("density").unwrap();
    assert_eq!((density.get("value"), text(density, "unit")), (Some(&Json::Number(1.25)), "g/cm3"));
    assert_eq!(reel.get("densityGcm3").unwrap().get("value"), Some(&Json::Number(1.25)));
    assert_eq!(text(reel.get("colour").unwrap(), "value"), "#1a2b3c");

    let edit = |material: &str| format!(r#"{{ "op": "edit", "id": "reel", "material": {material} }}"#);
    service.does(List::Materials, &edit(r#"{ "kind": "magnet" }"#));
    assert_eq!(text(&service.entry(List::Materials, "reel"), "category"), "metal/magnet");
    // A category says more than the kind that came along with it from the list.
    service.does(List::Materials, &edit(r#"{ "kind": "magnet", "category": "wood/pine" }"#));
    assert_eq!(text(&service.entry(List::Materials, "reel"), "kind"), "wood");
    for wrong in [
        r#"{ "kind": "glue" }"#,
        r#"{ "kind": "metal", "category": "plastic" }"#,
        r#"{ "clarity": { "value": "dim", "status": "owner", "source": "seen" } }"#,
        r#"{ "densityGcm3": { "value": 2, "status": "owner", "source": "a" },
            "properties": { "density": { "value": 3, "unit": "g/cm3", "status": "owner", "source": "a" } } }"#,
    ] {
        service.refuses(List::Materials, &edit(wrong), 422, "api/material");
    }
}

#[test]
fn duplicates_and_sets_favourites() {
    let mut service = Service::empty("duplicates");
    for _ in 0..2 {
        service.does(List::Looks, r#"{ "op": "duplicate", "id": "clear" }"#);
    }
    assert_eq!(service.ids(List::Looks), ["shiny", "clear", "none", "clear-copy", "clear-copy-2"]);
    assert_eq!(text(&service.entry(List::Looks, "clear-copy-2"), "name"), "Clear copy 2");
    service.refuses(List::Looks, r#"{ "op": "duplicate", "id": "gone" }"#, 404, "api/look");

    // A built-in entry can be a favourite, too.
    for id in ["shiny", "clear-copy", "clear"] {
        service.does(List::Looks, &format!(r#"{{ "op": "favourite", "id": "{id}", "favourite": true }}"#));
    }
    service.does(List::Looks, r#"{ "op": "favourite", "id": "clear", "favourite": false }"#);
    service.reopen();
    let favourites = service.entries(List::Looks);
    let favourites = favourites.iter().filter(|look| look.get("favourite") == Some(&Json::Bool(true)));
    assert_eq!(favourites.map(|look| text(look, "id")).collect::<Vec<_>>(), ["shiny", "clear-copy"]);
    service.refuses(List::Looks, r#"{ "op": "favourite", "id": "gone", "favourite": true }"#, 404, "api/look");
    service.refuses(List::Looks, r#"{ "op": "favourite", "id": "clear" }"#, 400, "api/args");
}

#[test]
fn removes_what_nothing_uses() {
    let mut service = Service::empty("removes");
    service.does(List::Looks, r#"{ "op": "duplicate", "id": "clear" }"#);
    service.does(List::Materials, r#"{ "op": "add", "material": { "name": "Mine", "look": "clear-copy" } }"#);
    let remove = |id: &str| format!(r#"{{ "op": "remove", "id": "{id}" }}"#);
    let fault = service.refuses(List::Looks, &remove("clear-copy"), 409, "api/in-use");
    assert_eq!(fault, "the look \"clear-copy\" cannot go: the material \"Mine\" has this look");
    service.refuses_in_use(List::Materials, &remove("mine"), &["other", "mine"], 409, "api/in-use");
    service.does(List::Stock, r#"{ "op": "add", "item": { "material": "mine" } }"#);
    service.refuses(List::Materials, &remove("mine"), 409, "api/in-use");
    service.does(List::Stock, r#"{ "op": "remove", "id": "stock-1", "revision": 1 }"#);

    service.does(List::Materials, &remove("mine"));
    service.does(List::Looks, &remove("clear-copy"));
    assert_eq!(service.ids(List::Looks), ["shiny", "clear", "none"]);
    // Built-in is the reason that is said, even if a document has it.
    service.refuses_in_use(List::Materials, &remove("metal-a"), &["metal-a"], 409, "api/built-in");
    service.refuses(List::Materials, &remove("mine"), 404, "api/material");
}

/// A material goes out with its own look, and comes in to somebody else who takes the look first.
#[test]
fn exports_and_imports() {
    let mut from = Service::empty("export");
    from.does(List::Looks, r#"{ "op": "duplicate", "id": "clear" }"#);
    from.does(List::Materials, r#"{ "op": "add", "material": { "name": "Mine", "look": "clear-copy" } }"#);
    let revision = from.revision(List::Materials);
    let export = r#"{ "op": "export", "materials": ["mine", "metal-a"] }"#;
    for name in ["Exports/materials.json", "Exports/materials-2.json"] {
        assert_eq!(from.exports(List::Materials, export), name);
    }
    assert_eq!(from.exports(List::Looks, r#"{ "op": "export", "looks": ["shiny"] }"#), "Exports/looks.json");
    // An export changes no list.
    assert_eq!(from.revision(List::Materials), revision);
    assert_eq!(from.folder.files("Exports"), ["looks.json", "materials-2.json", "materials.json"]);
    from.refuses(List::Materials, r#"{ "op": "export", "materials": ["gone"] }"#, 404, "api/material");
    from.refuses(List::Materials, r#"{ "op": "export", "materials": [] }"#, 400, "api/args");

    let file = json(&from.folder.read("Exports/materials.json"));
    let import = |key: &str| {
        Json::object(vec![("op", Json::text("import")), (key, file.get(key).unwrap().clone())]).write().unwrap()
    };
    let mut to = Service::empty("import");
    let fault = to.refuses(List::Materials, &import("materials"), 422, "api/material");
    assert_eq!(fault, "material \"mine\": there is no look \"clear-copy\"; import this look first");
    to.does(List::Looks, &import("looks"));
    to.does(List::Materials, &import("materials"));
    // The built-in metal is there already, exactly the same.
    assert_eq!(to.ids(List::Materials), ["metal-a", "plastic-b", "mine"]);
    assert_eq!(to.entry(List::Materials, "mine"), from.entry(List::Materials, "mine"));
    to.refuses(List::Materials, r#"{ "op": "import", "materials": [{ "name": "No id" }] }"#, 422, "api/material");
    to.refuses(List::Materials, r#"{ "op": "import", "materials": {} }"#, 400, "api/args");

    // Both at once.
    let both = Json::object(vec![
        ("op", Json::text("import")),
        ("materials", file.get("materials").unwrap().clone()),
        ("looks", file.get("looks").unwrap().clone()),
    ]);
    let mut to = Service::empty("import-both");
    to.does(List::Materials, &both.write().unwrap());
    assert_eq!((to.ids(List::Materials).len(), to.ids(List::Looks).len()), (3, 4));
    assert_eq!((to.revision(List::Materials), to.revision(List::Looks)), (2.0, 2.0));
    assert_eq!(to.entry(List::Looks, "clear-copy"), from.entry(List::Looks, "clear-copy"));
    to.reopen();
    assert_eq!(to.entry(List::Materials, "mine"), from.entry(List::Materials, "mine"));
    assert_eq!(to.revision(List::Looks), 2.0);
    // A second time nothing new comes, and the looks stay as they are.
    to.does(List::Materials, &both.write().unwrap());
    assert_eq!((to.revision(List::Materials), to.revision(List::Looks)), (3.0, 2.0));
    // Only an import of materials brings looks along.
    let looks = |op: &str| format!(r#"{{ "op": "{op}", "id": "mine", "materials": ["mine"], "looks": [] }}"#);
    for op in ["export", "duplicate", "remove"] {
        to.refuses(List::Materials, &looks(op), 400, "api/args");
    }
    to.refuses(List::Materials, &both.write().unwrap().replace("\"looks\":[", "\"looks\":[7,"), 422, "api/material");
}

/// Nothing comes in when one of the two files cannot be written.
#[test]
fn an_import_that_cannot_be_saved_changes_nothing() {
    let mut from = Service::empty("unsaved-from");
    from.does(List::Looks, r#"{ "op": "duplicate", "id": "clear" }"#);
    from.does(List::Materials, r#"{ "op": "add", "material": { "name": "Mine", "look": "clear-copy" } }"#);
    from.does(List::Materials, r#"{ "op": "export", "materials": ["mine"] }"#);
    let request = from.folder.read("Exports/materials.json").replacen('{', "{ \"op\": \"import\",", 1);
    let request = request.replacen("\"format\": \"materials-1\",", "", 1);
    let mut to = Service::empty("unsaved-to");
    // A folder stands where the new file of the materials is written first.
    std::fs::create_dir(to.folder.0.join("documents/materials.json.tmp")).unwrap();
    let fault = to.refuses(List::Materials, &request, 500, "api/store");
    assert!(fault.starts_with("cannot save materials.json: "), "{fault}");
    assert_eq!((to.ids(List::Materials).len(), to.ids(List::Looks).len()), (2, 3));
    assert!(!to.folder.0.join("documents/looks.json").exists());
}

#[test]
fn says_when_the_list_has_changed() {
    let mut service = Service::empty("changed");
    let request = |revision: f64| format!(r#"{{ "op": "duplicate", "id": "shiny", "revision": {revision} }}"#);
    let first = service.revision(List::Looks);
    service.does(List::Looks, &request(first));
    assert_eq!(service.revision(List::Looks), first + 1.0);
    let fault = service.refuses(List::Looks, &request(first), 409, "api/changed");
    assert_eq!(fault, "the list has changed since it was read");
    let details = json(&service.store.post(List::Looks, &request(first), &[]).body);
    let now = details.get("error").unwrap().get("details").unwrap().get("revision").cloned();
    assert_eq!(now, Some(Json::Number(first + 1.0)));
    // The two lists count for themselves, and go on after the program was closed.
    assert_eq!(service.revision(List::Materials), 1.0);
    service.reopen();
    service.does(List::Looks, &request(first + 1.0));
}

#[test]
fn says_what_is_wrong_with_a_request() {
    let mut service = Service::empty("requests");
    for (list, request, code) in [
        (List::Materials, "", "api/json"),
        (List::Materials, "[]", "api/args"),
        (List::Materials, "{}", "api/args"),
        (List::Materials, r#"{ "op": "paint", "id": "metal-a" }"#, "api/op"),
        (List::Materials, r#"{ "op": "duplicate" }"#, "api/args"),
        (List::Materials, r#"{ "op": "duplicate", "id": "metal-a", "looks": [] }"#, "api/args"),
        (List::Materials, r#"{ "op": "duplicate", "id": "metal-a", "revision": "1" }"#, "api/args"),
        (List::Looks, r#"{ "op": "add", "material": { "name": "X" } }"#, "api/args"),
        (List::Stock, r#"{ "op": "duplicate", "id": "stock-1" }"#, "api/op"),
        (List::Stock, r#"{ "op": "export" }"#, "api/op"),
        (List::Stock, r#"{ "op": "remove", "id": "stock-1", "revision": 1, "item": {} }"#, "api/args"),
    ] {
        service.refuses(list, request, 400, code);
    }
}

/// The file that the program wrote before contract 1.2 is read, kept in the archive, and written in the new form.
#[test]
fn takes_over_the_former_list() {
    let old = r##"{ "materials": [
        { "id": "reel-x", "name": "Reel X", "kind": "filament", "processes": ["fdm"], "note": "",
          "densityGcm3": { "value": 1.3, "status": "measured", "source": "own scale" } },
        { "id": "resin-x", "name": "Resin X", "kind": "resin", "note": "opened",
          "processes": { "value": ["resin"], "status": "owner", "source": "label" },
          "colour": { "value": "#112233", "status": "owner", "source": "seen" } },
        { "id": "block", "name": "Block", "kind": "other", "processes": [] } ] }"##;
    let mut service = Service::new("former-list", &[("materials.json", old)]);
    let reel = service.entry(List::Materials, "reel-x");
    assert_eq!((text(&reel, "category"), reel.get("look")), ("plastic/filament", Some(&Json::Null)));
    let processes = reel.get("processes").unwrap();
    assert_eq!((processes.get("value"), text(processes, "status")), (Some(&Json::list(["fdm"])), "provisional"));
    assert_eq!(reel.get("densityGcm3").unwrap().get("value"), Some(&Json::Number(1.3)));
    let resin = service.entry(List::Materials, "resin-x");
    assert_eq!((text(&resin, "kind"), text(&resin, "note")), ("resin", "opened"));
    assert_eq!(text(resin.get("processes").unwrap(), "source"), "label");
    assert_eq!(text(resin.get("colour").unwrap(), "value"), "#112233");
    // To read is not yet to change.
    assert_eq!(service.folder.files("documents"), ["materials.json"]);
    assert_eq!(service.folder.read("documents/materials.json"), old);

    let before = service.entries(List::Materials);
    service.does(List::Materials, r#"{ "op": "favourite", "id": "block", "favourite": true }"#);
    assert_eq!(service.folder.read("documents/archive/materials-before-1.2.json"), old);
    service.reopen();
    assert_eq!(service.entry(List::Materials, "reel-x"), reel);
    assert_eq!(service.entries(List::Materials).len(), before.len());
}

/// A program may give a new user some materials to begin with. Without the file a new user has none.
#[test]
fn a_new_user_has_the_first_materials() {
    let mut service = Service::new("first", &[]);
    assert_eq!(service.ids(List::Materials).len(), 2);
    let start = r#"{ "format": "materials-1", "materials": [
        { "id": "wood", "name": "wood", "category": "wood", "properties": {} },
        { "id": "magnet", "name": "magnet", "category": "metal/magnet", "properties": {} },
        { "id": "window", "name": "window", "category": "plastic/filament", "properties": {},
          "clarity": { "value": "clear", "status": "provisional", "source": "seen" } } ] }"#;
    service.folder.write("start/materials.json", start);
    service.reopen();
    assert_eq!(service.ids(List::Materials)[2..], ["wood", "magnet", "window"]);
    let window = service.entry(List::Materials, "window");
    assert_eq!((text(window.get("clarity").unwrap(), "value"), text(&window, "kind")), ("clear", "filament"));
    // One that the user removes does not come back.
    service.does(List::Materials, r#"{ "op": "remove", "id": "magnet" }"#);
    service.reopen();
    assert_eq!(service.ids(List::Materials)[2..], ["wood", "window"]);
}

/// A later library brings what the user has already: an id and a name of a material, and the id of a look.
#[test]
fn an_own_entry_and_a_later_library_go_together() {
    let mut service = Service::empty("clash");
    for request in [
        r#"{ "op": "add", "material": { "name": "Metal Z", "note": "own" } }"#,
        r#"{ "op": "add", "material": { "name": "Metal Y", "note": "own" } }"#,
        r#"{ "op": "favourite", "id": "metal-z", "favourite": true }"#,
    ] {
        service.does(List::Materials, request);
    }
    service.does(List::Looks, r##"{ "op": "add", "look": { "name": "Bright", "colour": "#00ff00" } }"##);
    assert_eq!(service.store.library().notices(), [""; 0]);
    let later = SMALL
        .replace("\"metal-a\", \"name\": \"Metal A\"", "\"metal-z\", \"name\": \"Metal Y\"")
        .replace("\"id\": \"shiny\"", "\"id\": \"bright\"")
        .replace("\"look\": \"shiny\"", "\"look\": \"bright\"");
    service.folder.write("library/small.json", &later);
    service.reopen();

    // Each list says what belongs to it, and marks its entries.
    let marked = |list: List| {
        let is_marked = |entry: &Json| entry.get("shared") == Some(&Json::Bool(true));
        service.entries(list).into_iter().filter(is_marked).map(|e| text(&e, "id").to_string()).collect::<Vec<_>>()
    };
    assert_eq!(
        (marked(List::Materials), marked(List::Looks)),
        (["metal-z", "metal-y"].map(String::from).to_vec(), vec!["bright".to_string()])
    );
    let count = |list: List| match service.get(list).get("notices") {
        Some(Json::List(notices)) => notices.len(),
        _ => 0,
    };
    assert_eq!((count(List::Materials), count(List::Looks)), (2, 1));
    let library = service.store.library();
    assert_eq!(
        library.notices(),
        [
            "your own material \"Metal Z\": the library has the id \"metal-z\" too; its entry is found as \"metal-z_library\"",
            "your own material \"Metal Y\": material \"metal-z_library\" already has the name \"Metal Y\"",
            "your own look \"Bright\": the library has the id \"bright\" too; its entry is found as \"bright_library\"",
        ]
    );
    let shared = ["metal-z", "metal-y", "metal-z_library", "plastic-b"].map(|id| library.materials.is_shared(id));
    assert_eq!(shared, [true, true, false, false]);
    // Documents mean the own one. A name leads to it, too.
    assert_eq!(library.materials.find("metal-z").unwrap().head.note.as_deref(), Some("own"));
    assert_eq!(library.materials.by_name("metal y").unwrap().head.id, "metal-y");
    // The built-in material still has its built-in look.
    let built_in = library.materials.find("metal-z_library").unwrap();
    assert_eq!(built_in.look.as_deref(), Some("bright_library"));
    assert_eq!(library.looks.find("bright_library").unwrap().colour.write(), "#a0b0c0");
    let is_favourite = |service: &Service, id: &str| service.entry(List::Materials, id).get("favourite").cloned();
    assert_eq!(is_favourite(&service, "metal-z"), Some(Json::Bool(true)));
    assert_eq!(is_favourite(&service, "metal-z_library"), Some(Json::Bool(false)));

    // The own ones can still be changed, and the library's cannot.
    service.does(List::Materials, r#"{ "op": "edit", "id": "metal-y", "material": { "note": "still own" } }"#);
    let edit = |shared: bool| {
        format!(r#"{{ "op": "edit", "id": "metal-y", "material": {{ "note": "own", "shared": {shared} }} }}"#)
    };
    service.does(List::Materials, &edit(true));
    service.refuses(List::Materials, &edit(false), 400, "api/args");
    let change = r#"{ "op": "remove", "id": "metal-z_library" }"#;
    service.refuses(List::Materials, change, 409, "api/built-in");
    service.does(List::Materials, r#"{ "op": "favourite", "id": "metal-z_library", "favourite": true }"#);
    service.reopen();
    assert_eq!(is_favourite(&service, "metal-z_library"), Some(Json::Bool(true)));

    // Without the own one, the library's gets its id back and stays a favourite.
    service.does(List::Materials, r#"{ "op": "remove", "id": "metal-z" }"#);
    assert_eq!(service.ids(List::Materials), ["metal-z", "plastic-b", "metal-y"]);
    assert_eq!(is_favourite(&service, "metal-z"), Some(Json::Bool(true)));
    service.does(List::Looks, r#"{ "op": "remove", "id": "bright" }"#);
    assert_eq!(text(&service.entry(List::Materials, "metal-z"), "look"), "bright");
}

/// A later library may also lack something. Then the program still opens and says it.
#[test]
fn says_what_a_later_library_no_longer_has() {
    let mut service = Service::empty("lost");
    service.does(List::Materials, r#"{ "op": "add", "material": { "name": "Mine", "look": "shiny" } }"#);
    service.does(List::Looks, r#"{ "op": "favourite", "id": "shiny", "favourite": true }"#);
    let later =
        SMALL.replace("\"id\": \"shiny\"", "\"id\": \"dull\"").replace("\"look\": \"shiny\"", "\"look\": \"dull\"");
    service.folder.write("library/small.json", &later);
    service.reopen();
    let expected =
        ["material \"mine\": there is no look \"shiny\"", "there is no look \"shiny\" any more; it was a favourite"];
    assert_eq!(service.store.library().notices(), expected);
    // Something else can be changed all the same.
    service.does(List::Materials, r#"{ "op": "edit", "id": "mine", "material": { "note": "new" } }"#);
}

#[test]
fn keeps_the_stock() {
    let mut service = Service::empty("stock");
    service.does(List::Stock, r#"{ "op": "add", "item": { "brand": "Brand Q", "colour": "blue", "amount": " " } }"#);
    service.does(
        List::Stock,
        r#"{ "op": "add", "item": { "line": "Line R", "material": "plastic-b", "look": "clear" } }"#,
    );
    let first = service.entry(List::Stock, "stock-1");
    assert_eq!((text(&first, "brand"), first.get("amount")), ("Brand Q", Some(&Json::Null)));
    assert_eq!(first.get("revision"), Some(&Json::Number(1.0)));

    // Every item counts for itself.
    service.does(List::Stock, r#"{ "op": "edit", "id": "stock-1", "revision": 1, "item": { "amount": "half" } }"#);
    let first = service.entry(List::Stock, "stock-1");
    assert_eq!((text(&first, "brand"), text(&first, "amount")), ("Brand Q", "half"));
    let revisions = service.entries(List::Stock).iter().map(|item| item.get("revision").cloned()).collect::<Vec<_>>();
    assert_eq!(revisions, [Some(Json::Number(2.0)), Some(Json::Number(1.0))]);
    service.does(List::Stock, r#"{ "op": "remove", "id": "stock-2", "revision": 1 }"#);
    service.reopen();
    // The id of an item that is gone does not come back.
    service.does(List::Stock, r#"{ "op": "add", "item": { "place": "shelf 9" } }"#);
    assert_eq!(service.ids(List::Stock), ["stock-1", "stock-3"]);

    for (request, status, code) in [
        (r#"{ "op": "edit", "id": "stock-1", "revision": 1, "item": { "amount": "none" } }"#, 409, "api/changed"),
        (r#"{ "op": "remove", "id": "stock-1", "revision": 1 }"#, 409, "api/changed"),
        (r#"{ "op": "remove", "id": "stock-1" }"#, 400, "api/args"),
        (r#"{ "op": "remove", "id": "stock-2", "revision": 1 }"#, 404, "api/stock"),
        (r#"{ "op": "add", "item": {} }"#, 422, "api/stock"),
        (r#"{ "op": "add", "item": { "material": "gone" } }"#, 422, "api/stock"),
        (r#"{ "op": "add", "item": { "price": "9" } }"#, 422, "api/stock"),
        (r#"{ "op": "add", "item": { "amount": 9 } }"#, 422, "api/stock"),
    ] {
        service.refuses(List::Stock, request, status, code);
    }
}

/// Nothing of the stock gets into another list, another file, an export or a sentence about a fault.
#[test]
fn the_stock_stays_private() {
    let mut service = Service::empty("private");
    let secret = "Zanzibar";
    let item = format!(
        r#"{{ "brand": "{secret} 1", "line": "{secret} 2", "colour": "{secret} 3", "place": "{secret} 4",
        "amount": "{secret} 5", "material": "plastic-b", "look": "clear" }}"#
    );
    service.does(List::Stock, &format!(r#"{{ "op": "add", "item": {item} }}"#));
    service.does(List::Materials, r#"{ "op": "duplicate", "id": "plastic-b" }"#);
    service.does(List::Looks, r#"{ "op": "duplicate", "id": "clear" }"#);
    service.does(List::Materials, r#"{ "op": "export", "materials": ["plastic-b", "plastic-b-copy"] }"#);
    service.does(List::Looks, r#"{ "op": "export", "looks": ["clear-copy"] }"#);
    let request = r#"{ "op": "edit", "id": "plastic-b-copy", "material": { "note": "x" } }"#;
    service.does(List::Materials, request);
    service.does(List::Stock, r#"{ "op": "edit", "id": "stock-1", "revision": 1, "item": { "amount": null } }"#);
    // The archive has the material and nothing of the stock.
    assert_eq!(service.folder.files("documents"), ["archive", "looks.json", "materials.json", "stock.json"]);
    assert_eq!(service.folder.files("documents/archive"), ["material-plastic-b-copy-2.json"]);
    assert!(!service.folder.read("documents/archive/material-plastic-b-copy-2.json").contains(secret));
    let files = ["documents/looks.json", "documents/materials.json", "Exports/looks.json", "Exports/materials.json"];
    for text in files.map(|file| service.folder.read(file)) {
        assert!(!text.contains(secret), "{text}");
    }
    assert!(service.folder.read("documents/stock.json").contains(secret));
    for list in [List::Materials, List::Looks] {
        assert!(!service.store.get(list).body.contains(secret));
    }

    for request in [
        format!(r#"{{ "op": "edit", "id": "stock-1", "revision": 7, "item": {item} }}"#),
        format!(r#"{{ "op": "edit", "id": "stock-1", "revision": 2, "item": {{ "material": "{secret}" }} }}"#),
        format!(r#"{{ "op": "edit", "id": "stock-1", "revision": 2, "item": ["{secret}"] }}"#),
        format!(r#"{{ "op": "edit", "id": "stock-1", "revision": 2, "item": {{ "revision": "{secret}" }} }}"#),
        format!(r#"{{ "op": "add", "item": "{secret}" }}"#),
        format!(r#"{{ "op": "add", "item": {{ "brand": 7, "line": "{secret}" }} }}"#),
        format!(r#"{{ "op": "add", "item": {{ "price": "{secret}" }} }}"#),
        format!(r#"{{ "op": "add", "item": {{ "brand": "{secret} }}"#),
    ] {
        let answer = service.store.post(List::Stock, &request, &[]);
        assert!(answer.status >= 400 && !answer.body.contains(secret), "{request} gave {}", answer.body);
    }

    // A broken file is not quoted either, and keeps nobody from the materials.
    let broken = service.folder.read("documents/stock.json");
    for (old, new) in [("\"brand\"", "\"brand\": 1, \"brand\""), ("\"stock-1\"", "\"stock 1\""), ("{", "")] {
        service.folder.write("documents/stock.json", &broken.replacen(old, new, 1));
        service.reopen();
        let answer = service.store.get(List::Stock);
        assert!(answer.status == 500 && !answer.body.contains(secret), "{}", answer.body);
        service.refuses_all_stock();
        service.does(List::Materials, r#"{ "op": "duplicate", "id": "plastic-b" }"#);
    }
}

impl Service {
    /// With a broken file the stock is not changed, so that the file is not written over.
    fn refuses_all_stock(&mut self) {
        let before = self.folder.read("documents/stock.json");
        let answer = self.store.post(List::Stock, r#"{ "op": "add", "item": { "brand": "New" } }"#, &[]);
        assert_eq!(answer.status, 500);
        assert_eq!(self.folder.read("documents/stock.json"), before);
    }
}

/// What cannot be saved is not done.
#[test]
fn a_change_that_cannot_be_saved_is_not_made() {
    let mut service = Service::empty("full");
    std::fs::create_dir(service.folder.0.join("documents/looks.json.tmp")).unwrap();
    let fault = service.refuses(List::Looks, r#"{ "op": "duplicate", "id": "clear" }"#, 500, "api/store");
    // The sentence names the file and no folder of this computer.
    assert!(fault.starts_with("cannot save looks.json: "), "{fault}");
}

#[test]
fn a_broken_file_of_the_user_is_an_error_and_stays() {
    for (file, text) in [("materials.json", "{"), ("looks.json", r#"{ "looks": [] }"#)] {
        let folder = Folder::new(&format!("broken-{file}"));
        folder.write("library/small.json", SMALL);
        folder.write(&format!("documents/{file}"), text);
        let error = open(&folder).err().unwrap();
        assert!(error.to_string().starts_with(&format!("{file}: ")), "{error}");
        assert_eq!(folder.read(&format!("documents/{file}")), text);
    }
}
