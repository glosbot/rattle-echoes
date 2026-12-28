// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The builds: one at a time, by `maker` or by the crate of an example, and what came out of the last one of each.

use crate::answer::Answer;
use crate::examples::{EXAMPLES, Example};
use io::json::Json;
use maker::{DESIGNS, Ended};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Instant;

/// The files that `maker` writes, by their endings, with their media types. The first one is what the page shows.
const KINDS: [(&str, &str); 4] =
    [("glb", "model/gltf-binary"), ("step", "model/step"), ("stl", "model/stl"), ("3mf", "model/3mf")];

pub(crate) struct Work {
    folder: PathBuf,
    fonts: Vec<String>,
    now: Mutex<Now>,
}

#[derive(Default)]
struct Now {
    /// How many builds were begun.
    count: usize,
    running: Option<Running>,
    /// The last build of each design.
    built: Vec<Built>,
}

struct Running {
    design: String,
    began: Instant,
    /// The last line that the build said.
    said: Option<String>,
}

struct Built {
    design: String,
    number: usize,
    /// As words for `maker`.
    values: Vec<String>,
    ended: Ended,
    /// How long it took, or nothing when this program built it before it was started again.
    seconds: Option<f64>,
    /// The endings of the files that this build wrote. Older files can lie beside them.
    files: Vec<&'static str>,
}

impl Work {
    pub fn new(folder: PathBuf, fonts: Vec<String>) -> Work {
        let mut now = Now::default();
        for example in EXAMPLES.iter().filter(|example| Example::is_in(&folder.join(example.id))) {
            now.count += 1;
            now.built.push(Built {
                design: example.id.to_string(),
                number: now.count,
                values: Vec::new(),
                ended: Ended { code: 0, printed: String::new(), errors: String::new() },
                seconds: None,
                files: Example::FILES.to_vec(),
            });
        }
        Work { folder, fonts, now: Mutex::new(now) }
    }

    /// Every change of it is a single one, so it is whole even when somebody failed while holding it.
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|held| held.into_inner())
    }

    fn folder(&self, design: &str) -> String {
        self.folder.join(design).display().to_string()
    }

    /// Each design with its title and its settings, as `maker describe NAME --json` gives them, then the examples.
    pub fn designs(&self) -> Json {
        let designs = DESIGNS.iter().map(|design| {
            let id = design.model.id;
            let ended = maker::start(&["describe", id, "--json"]);
            let schema = Json::read(ended.printed.as_bytes()).unwrap_or(Json::Null);
            let title = schema.get("model_name").and_then(Json::as_text).unwrap_or(id).to_string();
            Json::object([
                ("id", Json::text(id)),
                ("title", Json::text(title)),
                ("group", Json::text("Designs")),
                ("schema", schema),
            ])
        });
        let examples = EXAMPLES.iter().map(|example| {
            Json::object([
                ("id", Json::text(example.id)),
                ("title", Json::text(example.title)),
                ("group", Json::text("Examples")),
                ("about", Json::text(example.about)),
                ("picture", Json::text(example.picture)),
            ])
        });
        Json::list(designs.chain(examples))
    }

    /// Begins to build a design with these words. Refused while another build runs.
    pub fn start(work: &Arc<Work>, design: &str, values: Vec<String>) -> Result<(), String> {
        let example = EXAMPLES.iter().find(|known| known.id == design);
        if example.is_none() && !DESIGNS.iter().any(|known| known.model.id == design) {
            return Err(format!("there is no design {design}"));
        }
        let mut now = work.now();
        if let Some(other) = &now.running {
            return Err(format!("{} is still being built", other.design));
        }
        let (here, design) = (Arc::clone(work), design.to_string());
        let number = now.count + 1;
        now.running = Some(Running { design: design.clone(), began: Instant::now(), said: None });
        let build = move || {
            let began = Instant::now();
            let (values, ended, files) = match example {
                Some(example) => Work::example(&here, example),
                None => here.design(&design, values),
            };
            here.finish(Built { design, number, values, ended, seconds: Some(began.elapsed().as_secs_f64()), files });
        };
        if let Err(error) = thread::Builder::new().spawn(build) {
            now.running = None;
            return Err(error.to_string());
        }
        now.count = number;
        Ok(())
    }

    fn example(work: &Arc<Work>, example: &'static Example) -> (Vec<String>, Ended, Vec<&'static str>) {
        let here = Arc::clone(work);
        let ended = example.build(work.folder.join(example.id), move |line| {
            if let Some(running) = &mut here.now().running {
                running.said = Some(line.to_string());
            }
        });
        let files = if ended.code == 0 { Example::FILES.to_vec() } else { Vec::new() };
        (Vec::new(), ended, files)
    }

    fn design(&self, design: &str, values: Vec<String>) -> (Vec<String>, Ended, Vec<&'static str>) {
        let folder = self.folder(design);
        let mut words = vec!["build", design, "--out", &folder];
        for font in &self.fonts {
            words.extend(["--fonts", font]);
        }
        words.extend(values.iter().map(String::as_str));
        let ended = maker::start(&words);
        let wrote = |kind: &str| {
            let file = Path::new(&folder).join(format!("{design}.{kind}")).display().to_string();
            ended.printed.lines().any(|line| line.starts_with(&format!("{file} (")))
        };
        let files = KINDS.iter().map(|(kind, _)| *kind).filter(|kind| wrote(kind)).collect();
        (values, ended, files)
    }

    fn finish(&self, built: Built) {
        let mut now = self.now();
        now.built.retain(|other| other.design != built.design);
        now.built.push(built);
        now.running = None;
    }

    /// What is being built, and the last build of each design.
    pub fn state(&self) -> Json {
        let now = self.now();
        let running = now.running.as_ref().map_or(Json::Null, |running| {
            Json::object([
                ("design", Json::text(running.design.as_str())),
                ("seconds", Json::Number(running.began.elapsed().as_secs_f64())),
                ("now", running.said.as_deref().map_or(Json::Null, Json::text)),
            ])
        });
        let built = now.built.iter().map(|built| {
            Json::object([
                ("design", Json::text(built.design.as_str())),
                ("number", Json::Number(built.number as f64)),
                ("values", Json::list(built.values.iter().map(|value| Json::text(value.as_str())))),
                ("good", Json::Bool(built.ended.code == 0)),
                ("text", Json::text(format!("{}{}", built.ended.printed, built.ended.errors))),
                ("seconds", built.seconds.map_or(Json::Null, Json::Number)),
                ("folder", Json::text(self.folder(&built.design))),
                ("files", Json::list(built.files.iter().map(|kind| Json::text(*kind)))),
            ])
        });
        Json::object([("running", running), ("built", Json::list(built))])
    }

    /// The file at `/files/NUMBER/NAME`, when that is still the last build of its design.
    pub fn file(&self, path: &str) -> Option<Answer> {
        let (number, name) = path.strip_prefix("/files/")?.split_once('/')?;
        let now = self.now();
        let built = now.built.iter().find(|built| built.number.to_string() == number)?;
        let kind = built.files.iter().find(|kind| name == format!("{}.{kind}", built.design))?;
        let media = KINDS.iter().find(|(known, _)| known == kind).map(|(_, media)| *media)?;
        Some(match fs::read(Path::new(&self.folder(&built.design)).join(name)) {
            Ok(body) => Answer { status: 200, kind: media, body, name: Some(name.to_string()) },
            Err(error) => Answer::text(500, &format!("{name}: {error}")),
        })
    }
}
