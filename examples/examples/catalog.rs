// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Writes the catalog as a page to read: `cargo run --release -p examples --example catalog FOLDER_OF_THIS_CRATE`.
//!
//! It makes `CATALOG.md` in that folder: every operation with what is built and what is missing, and for each design what it
//! is for, what it shows, its settings, its file, and the functions of the kernel that the file calls. Agents look an
//! operation up there and then read the source.

use examples::{Example, Group, Kind, Operation, Setting, groups};
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

/// What stands at the root of the kernel and is no operation.
const NO_OPERATION: [&str; 2] = ["echoes_kernel::functions", "echoes_kernel::sketch"];

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args().nth(1).ok_or("the folder of this crate is missing")?;
    let folder = Path::new(&folder);
    let all = || groups().iter().flat_map(|group| group.operations);
    let designs: usize = all().map(|operation| operation.examples.len()).sum();
    let mut page = String::from("# Catalog: what the kernel can do, shown by designs\n\n");
    let _ = writeln!(
        page,
        "Written by `examples/catalog.rs`, never by hand. {designs} designs for {} of {} operations.\n",
        all().filter(|operation| !operation.examples.is_empty()).count(),
        all().count()
    );
    page.push_str("To learn an operation: read its paragraph, then the source of the design that is nearest to your task. *Calls* \
        names the functions of the kernel in that file; `cargo doc` and the README of their crate tell the rest. What stands \
        under *Not built yet* is refused by the kernel with an error, so do not plan with it.\n\n");
    for group in groups() {
        let _ = writeln!(
            page,
            "- [{}](#{}): {}",
            group.name,
            anchor(group.name),
            group.operations.iter().map(|operation| format!("`{}`", operation.id)).collect::<Vec<_>>().join(" ")
        );
    }
    for group in groups() {
        let _ = writeln!(page, "\n## {}", group.name);
        for operation in group.operations {
            describe(&mut page, folder, group, operation)?;
        }
    }
    std::fs::write(folder.join("CATALOG.md"), page)?;
    println!("CATALOG.md: {designs} designs");
    Ok(())
}

/// How a link inside the page names a heading.
fn anchor(heading: &str) -> String {
    let kept = heading.chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-');
    kept.collect::<String>().to_lowercase().replace(' ', "-")
}

/// The paragraph of one operation.
fn describe(page: &mut String, folder: &Path, group: &Group, operation: &Operation) -> std::io::Result<()> {
    let _ = writeln!(page, "\n### {} (`{}`)\n", operation.name, operation.id);
    if !operation.about.is_empty() {
        let _ = writeln!(page, "{}\n", operation.about);
    }
    if !operation.built.is_empty() {
        let _ = writeln!(page, "- Built: {}", operation.built.join("; "));
    }
    if !operation.missing.is_empty() {
        let _ = writeln!(page, "- Not built yet: {}", operation.missing.join("; "));
    }
    for example in operation.examples {
        let file = group.file_of(operation, example);
        let source = std::fs::read_to_string(folder.join(&file))?;
        let _ =
            writeln!(page, "\n**[{}]({file})** (`{}`). {}\n", example.name, operation.id_of(example), example.about);
        let _ = writeln!(page, "- Shows: {}", example.variants.join("; "));
        let _ = writeln!(page, "- Settings: {}", settings(example));
        let _ = writeln!(
            page,
            "- Calls: {}",
            calls(&source).iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(" ")
        );
    }
    Ok(())
}

/// The settings of a design with their limits.
fn settings(example: &Example) -> String {
    let one = |setting: &Setting| match setting.kind {
        Kind::Number { low, high, unit, .. } => {
            format!("{} {low} to {high} {unit}", setting.name).trim_end().to_string()
        }
        Kind::Count { low, high, .. } => format!("{} {low} to {high}", setting.name),
        Kind::Switch { .. } => format!("{} on or off", setting.name),
        Kind::Choice { options } => format!("{} ({})", setting.name, options.join(", ")),
    };
    example.settings.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// The functions of the kernel that a source takes in with `use`.
fn calls(source: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut rest = source;
    while let Some(start) = rest.find("\nuse ") {
        rest = &rest[start + 5..];
        let end = rest.find(';').unwrap_or(rest.len());
        spread("", &rest[..end], &mut names);
    }
    let function = |name: &String| {
        let (first, last) = (name.split("::").next().unwrap_or(""), name.rsplit("::").next().unwrap_or(""));
        first == "echoes_kernel"
            && !NO_OPERATION.contains(&name.as_str())
            && last != "self"
            && last.starts_with(|c: char| c.is_ascii_lowercase())
    };
    names.into_iter().filter(function).collect()
}

/// Takes `a::{b, c::d}` apart into `a::b` and `a::c::d`.
fn spread(before: &str, tree: &str, names: &mut BTreeSet<String>) {
    let tree = tree.trim();
    let Some(open) = tree.find('{') else {
        if !tree.is_empty() {
            names.insert(format!("{before}{tree}"));
        }
        return;
    };
    let before = format!("{before}{}", &tree[..open]);
    let inside = tree[open + 1..].trim_end().trim_end_matches('}');
    let (mut depth, mut start) = (0, 0);
    // The last brace is gone already, so an inner group at the end may miss its own; nothing else changes by that.
    for (place, letter) in inside.char_indices() {
        match letter {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                spread(&before, &inside[start..place], names);
                start = place + 1;
            }
            _ => {}
        }
    }
    spread(&before, &inside[start..], names);
}
