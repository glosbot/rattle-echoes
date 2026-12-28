// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The page as a browser meets it: over a connection of its own for each question.

use app::App;
use io::json::Json;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

/// The address of a page that runs until the tests end, and the folder for its files.
fn page() -> &'static (String, PathBuf) {
    static PAGE: OnceLock<(String, PathBuf)> = OnceLock::new();
    PAGE.get_or_init(|| {
        let folder = std::env::temp_dir().join(format!("app-test-{}", std::process::id()));
        let app = App::open(0, folder.clone(), Vec::new()).expect("a free port");
        let address = app.address().trim_start_matches("http://").to_string();
        thread::spawn(move || app.run());
        (address, folder)
    })
}

/// The status, the lines of the head and the body.
fn ask(line: &str, more: &str, body: &str) -> (u16, String, Vec<u8>) {
    let host = &page().0;
    let mut stream = TcpStream::connect(host.as_str()).expect("a connection");
    let head = format!("{line} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n{more}\r\n", body.len());
    stream.write_all(format!("{head}{body}").as_bytes()).expect("sent");
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).expect("an answer");
    let end = bytes.windows(4).position(|four| four == b"\r\n\r\n").expect("a head");
    let head = String::from_utf8(bytes[..end].to_vec()).expect("a text");
    let status = head.split(' ').nth(1).and_then(|word| word.parse().ok()).expect("a status");
    (status, head, bytes[end + 4..].to_vec())
}

/// A page of somebody else can open connections and say nothing. Up to the limit in `serve.rs` that stops nobody.
#[test]
fn silent_connections_do_not_block_the_page() {
    let silent: Vec<TcpStream> =
        (0..40).map(|_| TcpStream::connect(page().0.as_str()).expect("a connection")).collect();
    assert_eq!(ask("GET /", "", "").0, 200);
    drop(silent);
    assert_eq!(ask("GET /", "", "").0, 200);
}

fn json(line: &str, more: &str, body: &str) -> Json {
    let (status, _, body) = ask(line, more, body);
    assert_eq!(status, 200, "{line}: {}", String::from_utf8_lossy(&body));
    Json::read(&body).expect("JSON")
}

fn build(order: &str) -> (u16, String) {
    let (status, _, body) = ask("POST /build", "X-Page: yes\r\n", order);
    (status, String::from_utf8(body).expect("a text"))
}

/// The state when nothing is being built any more.
fn ready() -> Json {
    let began = Instant::now();
    loop {
        let state = json("GET /state", "", "");
        if matches!(state.get("running"), Some(Json::Null)) {
            return state;
        }
        assert!(began.elapsed() < Duration::from_secs(300), "a box does not take minutes");
        thread::sleep(Duration::from_millis(50));
    }
}

fn last(state: &Json) -> &Json {
    state.get("built").and_then(Json::as_list).and_then(<[Json]>::first).expect("a build")
}

#[test]
fn the_page_has_all_that_it_names() {
    let mut open = vec!["/".to_string(), "/page.js".to_string()];
    let mut seen: Vec<String> = Vec::new();
    while let Some(path) = open.pop() {
        if seen.contains(&path) {
            continue;
        }
        let (status, head, body) = ask(&format!("GET {path}"), "", "");
        assert_eq!(status, 200, "{path}");
        assert!(head.contains("Content-Security-Policy: default-src 'self'"), "{path}");
        let text = String::from_utf8(body).expect("a text");
        // Every import, also where all of a file stands in one line.
        for after in text.split("from").skip(1).map(str::trim_start) {
            let Some(quote) = after.chars().next().filter(|mark| ['\'', '"'].contains(mark)) else { continue };
            let name = after[1..].split(quote).next().unwrap_or_default();
            if name.starts_with('.') {
                open.push(beside(&path, name));
            }
        }
        seen.push(path);
    }
    assert!(seen.len() > 50, "only {seen:?}");
    assert!(seen.iter().any(|path| path.ends_with("three.core.min.js")));
    let (status, _, licence) = ask("GET /vendor/three/LICENSE", "", "");
    assert_eq!(status, 200);
    assert!(String::from_utf8(licence).expect("a text").contains("Permission is hereby granted, free of charge"));
}

/// The address that `name` means in the file at `path`.
fn beside(path: &str, name: &str) -> String {
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop();
    for part in name.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

#[test]
fn a_design_is_built_and_its_files_are_there() {
    let designs = json("GET /designs", "", "");
    let ids: Vec<&str> = designs.as_list().expect("a list").iter().filter_map(|it| it.get("id")?.as_text()).collect();
    assert!(ids.contains(&"hello_box"));

    assert_eq!(build(r#"{"design":"hello_box","values":{"width":80,"lid_enabled":false}}"#).0, 200);
    let second = build(r#"{"design":"hello_box","values":{}}"#);
    assert_eq!((second.0, second.1.as_str()), (409, "hello_box is still being built"));
    let state = ready();
    let built = last(&state);
    assert!(matches!(built.get("good"), Some(Json::Bool(true))), "{built:?}");
    let said = built.get("text").and_then(Json::as_text).expect("its words");
    assert!(said.contains("80.00 x 40.00 x 30.00 mm") && !said.contains("hello_box_lid"), "{said}");
    let files: Vec<&str> =
        built.get("files").and_then(Json::as_list).expect("files").iter().filter_map(Json::as_text).collect();
    assert_eq!(files, ["glb", "step", "stl", "3mf"]);

    let number = built.get("number").and_then(Json::as_number).expect("a number");
    let (status, head, step) = ask(&format!("GET /files/{number}/hello_box.step"), "", "");
    assert!(status == 200 && head.contains("filename=\"hello_box.step\"") && step.starts_with(b"ISO-10303-21;"));
    assert_eq!(std::fs::read(page().1.join("hello_box/hello_box.step")).expect("the file"), step);
    for path in ["hello_box.txt", "../hello_box/hello_box.step", "te_sign_v3.step"] {
        assert_eq!(ask(&format!("GET /files/{number}/{path}"), "", "").0, 404, "{path}");
    }

    // What cannot be built is said in the words of `maker`, and the older files are not offered as if they were new.
    assert_eq!(build(r#"{"design":"hello_box","values":{"width":5}}"#).0, 200);
    let state = ready();
    let built = last(&state);
    assert!(matches!(built.get("good"), Some(Json::Bool(false))));
    assert!(
        built.get("text").and_then(Json::as_text).is_some_and(|text| text.contains("width=5 is not from 20 to 200"))
    );
    assert_eq!(built.get("files").and_then(Json::as_list).map(<[Json]>::len), Some(0));
    std::fs::remove_dir_all(&page().1).expect("our own folder");
}

#[test]
fn the_examples_stand_behind_the_designs() {
    let designs = json("GET /designs", "", "");
    let all = designs.as_list().expect("a list");
    let text = |it: &Json, name: &str| it.get(name).and_then(Json::as_text).unwrap_or_default().to_string();
    let groups: Vec<String> = all.iter().map(|it| text(it, "group")).collect();
    assert!(groups.is_sorted() && groups.contains(&"Designs".to_string()), "{groups:?}");
    for (name, words) in [("house", "5,962 parts"), ("electric_suv", "own design and a study")] {
        let one = all.iter().find(|it| text(it, "id") == name).expect(name);
        assert_eq!(text(one, "group"), "Examples");
        assert!(text(one, "about").contains(words), "{name}");
        let (status, head, picture) = ask(&format!("GET /{}", text(one, "picture")), "", "");
        assert!(status == 200 && head.contains("Content-Type: image/webp") && picture.starts_with(b"RIFF"), "{head}");
    }
}

#[test]
fn nobody_else_can_use_it() {
    let order = r#"{"design":"hello_box","values":{}}"#;
    assert_eq!(ask("POST /build", "", order).0, 403);
    assert_eq!(ask("POST /build", "X-Page: yes\r\nOrigin: http://elsewhere.example\r\n", order).0, 403);
    assert_eq!(ask("DELETE /state", "X-Page: yes\r\n", "").0, 405);
    assert_eq!(ask("GET /elsewhere", "", "").0, 404);
    assert_eq!(build(r#"{"design":"../../x","values":{}}"#), (409, "there is no design ../../x".to_string()));
    assert_eq!(build("nonsense").0, 409);
}
