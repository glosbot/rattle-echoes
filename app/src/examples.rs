// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The examples: whole things of thousands of parts, with nothing to choose. Each is built by a crate of its own.

use crate::answer::Answer;
use maker::Ended;
use std::error::Error;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::thread::Builder;

/// Bytes. As much as `maker` gives to a build.
const STACK: usize = 64 << 20;
/// An example writes this file last, so where it is, the others are whole.
const LAST: &str = "parts.txt";

/// Builds into a folder, and says after each piece of the work what is done.
type Make = fn(&Path, &mut dyn FnMut(&str)) -> Result<(), Box<dyn Error>>;

pub(crate) struct Example {
    pub id: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    /// A WebP of it in `page/`, to be seen before it is built.
    pub picture: &'static str,
    make: Make,
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        id: "house",
        title: "House, 2 bed 2 bath",
        about: "119 m² from the footing to the shrubs: 5,962 parts, put together in 22 stages. There is nothing to choose \
            here. The build takes about three minutes.",
        picture: "house.webp",
        make: house::make::make,
    },
    Example {
        id: "electric_suv",
        title: electric_suv::TITLE,
        about: electric_suv::ABOUT,
        picture: "electric_suv.webp",
        make: electric_suv::make::make,
    },
];

/// The picture of an example at this address. It is read from the folder of the page: a program of Rattle's carries texts
/// only.
pub(crate) fn picture(path: &str) -> Option<Answer> {
    let name = path.strip_prefix('/')?;
    let example = EXAMPLES.iter().find(|example| example.picture == name)?;
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("page").join(example.picture);
    Some(match fs::read(&file) {
        Ok(body) => Answer { status: 200, kind: "image/webp", body, name: None },
        Err(error) => Answer::text(500, &format!("{}: {error}", file.display())),
    })
}

impl Example {
    /// The kinds of the files that it writes, in a folder of its name.
    pub const FILES: [&'static str; 2] = ["glb", "step"];

    /// Whether all of it is in this folder, built by this program and not by an older one.
    pub fn is_in(folder: &Path) -> bool {
        let time = |path: PathBuf| fs::metadata(path)?.modified();
        let program = std::env::current_exe().and_then(time);
        matches!((time(folder.join(LAST)), program), (Ok(built), Ok(program)) if built > program)
    }

    /// Builds it. Each line that it says goes to `said` at once, and into what comes back.
    pub fn build(&self, folder: PathBuf, mut said: impl FnMut(&str) + Send + 'static) -> Ended {
        let make = self.make;
        let run = move || {
            let mut printed = String::new();
            let mut say = |line: &str| {
                printed.push_str(line);
                printed.push('\n');
                said(line);
            };
            let made = begin(&folder).and_then(|()| make(&folder, &mut say)).map_err(|error| error.to_string());
            (printed, made)
        };
        let failed = |printed: String, why: String| Ended { code: 1, printed, errors: format!("stop: {why}\n") };
        match Builder::new().stack_size(STACK).spawn(run).map(|thread| thread.join()) {
            Ok(Ok((printed, Ok(())))) => Ended { code: 0, printed, errors: String::new() },
            Ok(Ok((printed, Err(why)))) => failed(printed, why),
            Ok(Err(_)) => failed(String::new(), "the program failed in itself".to_string()),
            Err(error) => failed(String::new(), format!("no thread could be started: {error}")),
        }
    }
}

/// From now on the folder does not count as whole, until the last file is written again.
fn begin(folder: &Path) -> Result<(), Box<dyn Error>> {
    match fs::remove_file(folder.join(LAST)) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}
