// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! JSON as the files of a library need it: laid out for people who read and compare them, and objects that change.

use io::json::Json;

/// The text of a file or of an answer: one field on each line, a list of plain values on one line, and every number
/// with all its digits instead of an exponent.
pub(crate) fn lay_out(value: &Json) -> String {
    let mut out = String::new();
    add(value, 0, &mut out);
    out.push('\n');
    out
}

fn add(value: &Json, depth: usize, out: &mut String) {
    match value {
        // Not as `Json::write` does it: 0.00000074 and not 7.4e-7. Both read the same.
        Json::Number(number) if number.is_finite() => out.push_str(&number.to_string()),
        Json::List(values) => {
            out.push('[');
            for (i, value) in values.iter().enumerate() {
                out.push_str(if i > 0 { ", " } else { "" });
                add(value, depth + 1, out);
            }
            out.push(']');
        }
        Json::Object(fields) => {
            out.push('{');
            for (i, (key, value)) in fields.iter().enumerate() {
                out.push_str(if i > 0 { ",\n" } else { "\n" });
                out.push_str(&"  ".repeat(depth + 1));
                out.push_str(&plain(&Json::text(key)));
                out.push_str(": ");
                add(value, depth + 1, out);
            }
            out.push('\n');
            out.push_str(&"  ".repeat(depth));
            out.push('}');
        }
        _ => out.push_str(&plain(value)),
    }
}

fn plain(value: &Json) -> String {
    value.write().expect("every number comes from JSON, was checked by the rules or is a mass, so it is finite")
}

/// A text, or `null` for none.
pub(crate) fn text_or_null(text: &Option<String>) -> Json {
    text.as_deref().map_or(Json::Null, Json::text)
}

/// A list of texts.
pub(crate) fn list_of(texts: &[String]) -> Json {
    Json::list(texts.iter().map(String::as_str))
}

/// Takes a field out of an object. Nothing if there is no such field, or if it is no object.
pub(crate) fn take(object: &mut Json, key: &str) -> Option<Json> {
    let Json::Object(fields) = object else { return None };
    let at = fields.iter().position(|(name, _)| name == key)?;
    Some(fields.remove(at).1)
}

/// Sets a field of an object, in its old place if there is one, otherwise at the end. What is no object stays as it is.
pub(crate) fn put(object: &mut Json, key: &str, value: Json) {
    if let Json::Object(fields) = object {
        match fields.iter_mut().find(|(name, _)| name == key) {
            Some(field) => field.1 = value,
            None => fields.push((key.to_string(), value)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Json {
        Json::read(text.as_bytes()).unwrap()
    }

    /// The lines were written by hand.
    #[test]
    fn one_field_on_each_line() {
        let text = "{\"a\":[1e14,7.4e-7,0.1,-3,true],\"b\\n\\\"\":\"µ°\\\\\",\"c\":{\"d\":null,\"e\":[]}}";
        let lines = "{\n  \"a\": [100000000000000, 0.00000074, 0.1, -3, true],\n  \"b\\n\\\"\": \"µ°\\\\\",\n  \"c\": {\n    \"d\": null,\n    \"e\": []\n  }\n}\n";
        assert_eq!(lay_out(&read(text)), lines);
        assert_eq!(read(lines), read(text));
        assert_eq!(lay_out(&Json::Null), "null\n");
    }

    #[test]
    fn takes_and_puts_fields() {
        let mut object = read("{\"a\":1,\"b\":2}");
        put(&mut object, "a", Json::Null);
        put(&mut object, "c", Json::Bool(true));
        assert_eq!(object, read("{\"a\":null,\"b\":2,\"c\":true}"));
        assert_eq!((take(&mut object, "b"), take(&mut object, "b")), (Some(Json::Number(2.0)), None));
        assert_eq!(object, read("{\"a\":null,\"c\":true}"));

        let mut number = Json::Number(1.0);
        put(&mut number, "a", Json::Null);
        assert_eq!((take(&mut number, "a"), number), (None, Json::Number(1.0)));
    }
}
