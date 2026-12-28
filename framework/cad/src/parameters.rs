// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! `parameters!`: one table from which come both the typed parameters of a part and its rows in the schema.

/// The words for the type of a parameter are those of the schema. Here they become Rust's types.
#[allow(non_camel_case_types)]
pub mod kinds {
    /// A number with a point.
    pub type float = f64;
    /// A whole number.
    pub type int = i64;
    /// Yes or no.
    pub type bool = std::primitive::bool;
    /// Any text.
    pub type string = String;
    /// One of several texts.
    pub type select = String;
    /// One of several texts.
    pub type choice = String;
    /// Yes or no, shown as the switch of a layer.
    pub type layer_enable = std::primitive::bool;
}

/// Declares the parameters of one part of a design.
///
/// ```text
/// parameters! {
///     /// The lid.
///     pub struct Lid: "lid", "Lid", enabled true, switch "enable_lid";
///
///     /// Outer width, measured on the box that it closes.
///     width_mm: float = 40.0, "Width", 10.0..=60.0, step 0.5;
///     ["Look"]
///     finish: select = "plain", "Finish", options ["plain", "ribbed"], { tip: "Ribs need 0.4 mm walls." };
///     round: bool = true, "Rounded corners";
/// }
/// ```
///
/// The first line has the part's id and its name in the panel. `switch` is left out when the original has no
/// `param_key_enable`. A row has the key, the schema's word for its type, the default, the label (`_` when the original
/// has none), and then, each only if the original has it and in this order: the range, the step, the options, and other
/// entries in braces. A text in brackets is a header above the next row.
///
/// It makes the struct with one field for each row and `enabled` for the switch, `Lid::read(&settings)`, and
/// `Lid::part()` for the schema.
#[macro_export]
macro_rules! parameters {
    (
        $(#[$doc:meta])*
        pub struct $part:ident: $id:literal, $name:literal, enabled $enabled:literal $(, switch $switch:literal)?;
        $(
            $([$header:literal])*
            $(#[$note:meta])*
            $key:ident: $kind:ident = $default:expr, $label:tt
                $(, $low:literal..=$high:literal)?
                $(, step $step:literal)?
                $(, options [$($option:literal),* $(,)?])?
                $(, { $($entry:ident: $value:expr),* $(,)? })?
            ;
        )*
    ) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $part {
            /// Whether this part is built.
            pub enabled: bool,
            $(
                #[doc = concat!("`", stringify!($key), "` in the panel.")]
                #[doc = ""]
                $(#[$note])*
                pub $key: $crate::parameters::kinds::$kind,
            )*
        }

        impl $part {
            /// Takes the part's values out of the settings of the whole model.
            pub fn read(settings: &$crate::Settings) -> $crate::Result<$part> {
                Ok($part {
                    enabled: settings.get(&$part::part().switch())?,
                    $($key: settings.get(stringify!($key))?,)*
                })
            }

            /// The part of the schema.
            pub fn part() -> $crate::schema::Part {
                #[allow(unused_mut)] // a part may have no rows
                let mut rows = Vec::new();
                $(
                    $(rows.push($crate::schema::Row::Header($header.to_string()));)*
                    let default = <$crate::parameters::kinds::$kind>::from($default);
                    rows.push($crate::schema::Row::Parameter($crate::schema::Parameter {
                        key: stringify!($key).to_string(),
                        kind: stringify!($kind).to_string(),
                        label: $crate::parameters::label!($label),
                        default: $crate::Setting::json(&default),
                        range: $crate::parameters::given!($((f64::from($low), f64::from($high)))?),
                        step: $crate::parameters::given!($(f64::from($step))?),
                        options: vec![$($($crate::schema::Entry::entry($option)),*)?],
                        more: vec![$($((stringify!($entry), $crate::schema::Entry::entry($value))),*)?],
                    }));
                )*
                $crate::schema::Part {
                    id: $id.to_string(),
                    name: $name.to_string(),
                    enabled: $enabled,
                    switch: $crate::parameters::given!($($switch.to_string())?),
                    rows,
                    more: Vec::new(),
                }
            }
        }
    };
}
pub use parameters;

/// `Some` of what is there, or `None`.
#[doc(hidden)]
#[macro_export]
macro_rules! given {
    () => {
        None
    };
    ($value:expr) => {
        Some($value)
    };
}
#[doc(hidden)]
pub use given;

/// A label, or `_` for none.
#[doc(hidden)]
#[macro_export]
macro_rules! label {
    (_) => {
        None
    };
    ($label:literal) => {
        Some($label.to_string())
    };
}
#[doc(hidden)]
pub use label;
