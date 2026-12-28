// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Starts the page: `app [--port NUMBER] [--out FOLDER] [--fonts FOLDER]`.

use app::App;
use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "\
app [--port NUMBER] [--out FOLDER] [--fonts FOLDER]
The page is at http://127.0.0.1:4180 unless --port says otherwise, and files go to out/app.";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let ended = chosen(&words).and_then(|(port, folder, fonts)| {
        let app = App::open(port, folder, fonts).map_err(|error| format!("port {port} cannot be opened: {error}"))?;
        println!("{}   (Ctrl+C ends it)", app.address());
        app.run().map_err(|error| error.to_string())
    });
    match ended {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

/// The port, the folder for the files, and those with fonts.
fn chosen(words: &[String]) -> Result<(u16, PathBuf, Vec<String>), String> {
    let (mut port, mut folder, mut fonts) = (4180, PathBuf::from("out/app"), Vec::new());
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let value = words.next().ok_or(HELP)?;
        match word.as_str() {
            "--port" => port = value.parse().map_err(|_| format!("{value} is not a port"))?,
            "--out" => folder = PathBuf::from(value),
            "--fonts" => fonts.push(value.clone()),
            _ => return Err(HELP.to_string()),
        }
    }
    Ok((port, folder, fonts))
}
