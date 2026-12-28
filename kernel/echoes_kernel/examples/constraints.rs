// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A triangle and a circle, drawn by a loose hand and put right by constraints: `cargo run --example constraints`.

use echoes_kernel::{
    Result, Vec3,
    sketch::{
        self, Curve, CurveKind, Drawing,
        solver::{Along, Constraint, Dimension, Entity, Links, Size, State, solve},
    },
};

/// How long the sides shall be, in millimetres.
pub const SIDE: f64 = 60.0;

/// The solved drawing, and what is left to move in it. Points 0 to 2 are the corners and 3 the centre of the circle;
/// curves 0 to 2 are the sides, the base first, and 3 is the circle.
pub fn triangle() -> Result<(Drawing, State)> {
    let points = vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(55.0, 3.0, 0.0),
        Vec3::new(20.0, 41.0, 0.0),
        Vec3::new(28.0, 15.0, 0.0),
    ];
    let side = |start: u32, end: u32| CurveKind::Line { start, end };
    let kinds = [side(0, 1), side(1, 2), side(2, 0), CurveKind::Circle { centre: 3, radius: 12.0 }];
    let curves = kinds.map(|kind| Curve { kind, construction: false, reference: false });
    let mut drawing = Drawing { points, curves: curves.into(), ..Drawing::default() };

    let links = Links {
        fixed: vec![Entity::Point(0)],
        constraints: vec![
            Constraint::Horizontal(0),
            Constraint::Equal(0, 1),
            Constraint::Equal(0, 2),
            Constraint::Tangent(0, 3),
            Constraint::Tangent(1, 3),
            Constraint::Tangent(2, 3),
        ],
        dimensions: vec![Dimension {
            size: Size::Distance { from: 0, to: 1, along: Along::Aligned },
            value: SIDE,
            driving: true,
        }],
    };
    let state = solve(&mut drawing, &links)?;
    Ok((drawing, state))
}

fn main() -> Result<()> {
    let (drawing, state) = triangle()?;
    for (number, point) in drawing.points.iter().enumerate() {
        println!("point {number}: {:.6}, {:.6}", point.x, point.y);
    }
    if let CurveKind::Circle { radius, .. } = drawing.curves[3].kind {
        println!("radius {radius:.6} mm");
    }
    println!("fully defined: {}", state.is_fully_defined());
    for area in sketch::areas(&drawing)? {
        println!("an area of {:.6} mm² with {} borders", area.size, area.borders.len());
    }
    Ok(())
}
