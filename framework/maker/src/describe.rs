// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The designs and their settings as text, and a text as the value of a setting.

use cad::Model;
use cad::schema::{Parameter, Row, Schema};
use io::json::Json;
use std::fmt::Write;

/// One line of the list: the name of the design in the program, its title, and how many settings it has.
pub fn line(model: &Model) -> String {
    match model.schema.map(|schema| schema()) {
        Some(schema) => format!("{:<16} {}, {} settings", model.id, schema.name, schema.parameters().count()),
        None => format!("{:<16} no settings", model.id),
    }
}

/// All settings of a design by its parts, each with its default and what it may be.
pub fn page(model: &Model) -> String {
    let Some(schema) = model.schema.map(|schema| schema()) else {
        return format!("{} has no settings\n", model.id);
    };
    let mut page = format!("{}\n", schema.name);
    for part in &schema.parts {
        // A text always takes what is written into it.
        let _ = writeln!(page, "\n{} ({}={})", part.name, part.switch(), part.enabled);
        for row in &part.rows {
            let _ = match row {
                Row::Header(title) => writeln!(page, "  {title}"),
                Row::Parameter(parameter) => writeln!(page, "{}", setting(&schema, parameter)),
            };
        }
    }
    page
}

fn setting(schema: &Schema, parameter: &Parameter) -> String {
    let mut limits = parameter.options.iter().map(plain).collect::<Vec<_>>().join(" | ");
    if let Some((low, high)) = parameter.range {
        limits = format!("{low} to {high}");
    }
    let label = parameter.label.as_deref().unwrap_or_default();
    // The switch of a part can have the name of a setting. A build takes the switch then.
    let switch = schema.parts.iter().find(|part| part.switch() == parameter.key);
    let usual = switch.map_or_else(|| plain(&parameter.default), |part| part.enabled.to_string());
    let line = format!("  {:<28} {usual:<14} {limits:<16} {label}", parameter.key);
    line.trim_end().to_string()
}

/// A text without its quotes, everything else as JSON has it.
fn plain(value: &Json) -> String {
    match value.as_text() {
        Some(text) => text.to_string(),
        None => value.write().unwrap_or_default(),
    }
}

/// A word of the command line as the value of this setting. What the setting does not take is refused, and so is a value
/// outside of its range or its options, where the design has not been tried.
pub fn value(model: &Model, name: &str, word: &str) -> Result<Json, String> {
    let schema = model.schema.map(|schema| schema());
    let Some(schema) = schema.filter(|schema| is_there(schema, name)) else {
        return Err(format!("{} has no setting {name}: maker describe {0}", model.id));
    };
    let parameter = schema.parameters().find(|parameter| parameter.key == name);
    let kind = parameter.map_or("bool", |parameter| parameter.kind.as_str());
    let read = match kind {
        "float" => word.parse().ok().filter(|number: &f64| number.is_finite()).map(Json::Number),
        "int" => word.parse::<i32>().ok().map(|number| Json::Number(f64::from(number))),
        "bool" | "layer_enable" => word.parse().ok().map(Json::Bool),
        _ => Some(Json::text(word)),
    };
    let value = read.ok_or_else(|| format!("{name} has to be {}, not {word}", kind_in_words(kind)))?;
    let Some(parameter) = parameter else { return Ok(value) };
    if let (Some((low, high)), Some(number)) = (parameter.range, value.as_number())
        && !(low..=high).contains(&number)
    {
        return Err(format!("{name}={word} is not from {low} to {high}"));
    }
    if !parameter.options.is_empty() && !parameter.options.contains(&value) {
        let options: Vec<String> = parameter.options.iter().map(plain).collect();
        return Err(format!("{name}={word} is none of {}", options.join(", ")));
    }
    Ok(value)
}

/// Whether it is a setting, or the switch of a part.
fn is_there(schema: &Schema, name: &str) -> bool {
    schema.parameters().any(|parameter| parameter.key == name) || schema.parts.iter().any(|part| part.switch() == name)
}

fn kind_in_words(kind: &str) -> &'static str {
    match kind {
        "float" => "a number",
        "int" => "a whole number",
        _ => "true or false",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hello_box::HELLO_BOX;

    #[test]
    fn a_page_has_every_setting() {
        assert_eq!(line(&HELLO_BOX), "hello_box        Hello Box, 6 settings");
        let page = page(&HELLO_BOX);
        let lines: Vec<&str> = page.lines().collect();
        assert_eq!(lines[..3], ["Hello Box", "", "Box and lid (enable_hello_box=true)"]);
        assert_eq!(lines[3], "  width                        60             20 to 200        Width / mm");
        assert_eq!(lines[7], "  lid_enabled                  true                            Build the lid");
        assert_eq!(lines.len(), 9);
        // It is `false` as a setting, and the switch of a part has the same name and is on.
        let page = super::page(&te_sign_v3::TE_SIGN_V3);
        let line = page.lines().find(|line| line.starts_with("  enable_build_book "));
        assert_eq!(
            line.map(|line| line[31..].trim_end()),
            Some("true                            Build Book Layer (IDs, dims, sheet)")
        );
    }

    #[test]
    fn a_word_becomes_the_value_that_the_setting_takes() {
        let value = |name, word| value(&HELLO_BOX, name, word);
        assert_eq!(value("width", "80"), Ok(Json::Number(80.0)));
        assert_eq!(value("enable_hello_box", "false"), Ok(Json::Bool(false)));
        for (name, word, reason) in [
            ("radius", "1", "hello_box has no setting radius: maker describe hello_box"),
            ("width", "wide", "width has to be a number, not wide"),
            ("width", "NaN", "width has to be a number, not NaN"),
            ("width", "201", "width=201 is not from 20 to 200"),
            ("lid_enabled", "1", "lid_enabled has to be true or false, not 1"),
        ] {
            assert_eq!(value(name, word), Err(reason.to_string()));
        }
    }
}
