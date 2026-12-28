// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::{class, numbers};
use crate::sketch_curve::SKETCH_ENTITY;
use crate::table::table;
use crate::table::{Class, call, get, get_set, number};
use crate::{BASE, Base, Error, Give, Object, Result, SketchEntity, Take, Value};

class!(SketchTexts: Base, SKETCH_TEXTS);

pub static SKETCH_TEXTS: Class = table!(
    fusion,
    "SketchTexts",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| SketchTexts::of(o).add(&a.at(0)?).give()),
        call("createInput2", &["formattedText", "height"], |o, a| SketchTexts::of(o)
            .create_input2(&a.at::<String>(0)?, a.at(1)?)
            .give()),
        call("createInput3", &["expression", "height"], |o, a| SketchTexts::of(o)
            .create_input3(&a.at::<String>(0)?, &a.at(1)?)
            .give())
    ],
);

class!(SketchText: SketchEntity, SKETCH_TEXT);

pub static SKETCH_TEXT: Class = table!(
    fusion,
    "SketchText",
    Some(&SKETCH_ENTITY),
    &[
        get("definition", |o| SketchText::of(o).definition().give()),
        get("fontName", |o| SketchText::of(o).font_name().give()),
        get("textStyle", |o| SketchText::of(o).text_style().give())
    ]
);

class!(SketchTextInput: Base, SKETCH_TEXT_INPUT);

pub static SKETCH_TEXT_INPUT: Class = table!(
    fusion,
    "SketchTextInput",
    Some(&BASE),
    &[
        get_set(
            "fontName",
            |o| SketchTextInput::of(o).font_name().give(),
            |o, a| SketchTextInput::of(o).set_font_name(&a.at::<String>(0)?),
        ),
        call("setAsAlongPath", &["path", "isAbovePath", "horizontalAlignment", "characterSpacing"], |o, a| {
            SketchTextInput::of(o).set_as_along_path(&a.at::<Base>(0)?, a.at(1)?, a.at(2)?, a.at(3)?).give()
        }),
        call(
            "setAsMultiLine",
            &["cornerPoint", "diagonalPoint", "horizontalAlignment", "verticalAlignment", "characterSpacing"],
            |o, a| {
                SketchTextInput::of(o)
                    .set_as_multi_line(&a.at::<Base>(0)?, &a.at::<Base>(1)?, a.at(2)?, a.at(3)?, a.at(4)?)
                    .give()
            },
        ),
        get_set(
            "textStyle",
            |o| SketchTextInput::of(o).text_style().give(),
            |o, a| SketchTextInput::of(o).set_text_style(a.at(0)?),
        )
    ],
);

impl SketchTextInput {
    /// Arial as long as nobody sets it.
    pub fn font_name(&self) -> Result<String> {
        self.field("fontName")
    }

    /// Sets the font, by its name.
    pub fn set_font_name(&self, font_name: &str) -> Result<()> {
        self.set_field("fontName", font_name)
    }

    /// The sum of its `TextStyles`, 0 as long as nobody sets it.
    pub fn text_style(&self) -> Result<i64> {
        self.field("textStyle")
    }

    /// Sets bold, slanted and underlined, as a sum of `TextStyles`.
    pub fn set_text_style(&self, text_style: i64) -> Result<()> {
        self.set_field("textStyle", text_style)
    }

    /// Written into the box between two corners.
    pub fn set_as_multi_line(
        &self,
        corner_point: &impl Object,
        diagonal_point: &impl Object,
        horizontal_alignment: HorizontalAlignments,
        vertical_alignment: VerticalAlignments,
        character_spacing: f64,
    ) -> Result<bool> {
        self.choose(
            "setAsMultiLine",
            vec![
                corner_point.as_value(),
                diagonal_point.as_value(),
                horizontal_alignment.give()?,
                vertical_alignment.give()?,
                Value::Number(character_spacing),
            ],
        )
    }
}

numbers!(
    HorizontalAlignments, HORIZONTAL_ALIGNMENTS, core {
        LeftHorizontalAlignment = 0,
        CenterHorizontalAlignment = 1,
        RightHorizontalAlignment = 2,
    }
);

numbers!(
    VerticalAlignments, VERTICAL_ALIGNMENTS, core {
        TopVerticalAlignment = 0,
        MiddleVerticalAlignment = 1,
        BottomVerticalAlignment = 2,
    }
);

numbers!(
    /// They can be added: 3 is bold and italic.
    TextStyles, TEXT_STYLES, fusion {
        TextStyleBold = 1,
        TextStyleItalic = 2,
        TextStyleUnderline = 4,
    }
);
