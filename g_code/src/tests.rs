use ::g_code::emit::{FormatOptions, Token};
use pretty_assertions::assert_eq;
use roxmltree::ParsingOptions;
use svg2star::{lower::ConversionConfig, turtle::Rgb};
use svgtypes::{Length, LengthUnit};

use super::*;
use crate::config::SupportedFunctionality;

/// The values change between debug and release builds for circular interpolation,
/// so only check within a rough tolerance
const TOLERANCE: f64 = 1E-10;

fn get_actual(
    input: &str,
    circular_interpolation: bool,
    dimensions: [Option<Length>; 2],
) -> Vec<Token<'_>> {
    let gcode_config = GCodeConfig::default();
    let options = ConversionOptions { dimensions };
    let document = roxmltree::Document::parse_with_options(
        input,
        ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .unwrap();

    let machine = Machine::new(
        SupportedFunctionality {
            circular_interpolation,
        },
        None,
        None,
        None,
        None,
    );
    svg_to_gcode(&document, &gcode_config, options, machine)
}

fn assert_close(left: Vec<Token<'_>>, right: Vec<Token<'_>>) {
    let mut code = String::new();
    ::g_code::emit::format_gcode_fmt(left.iter(), FormatOptions::default(), &mut code).unwrap();
    assert_eq!(left.len(), right.len(), "{code}");
    for (i, pair) in left.into_iter().zip(right).enumerate() {
        match pair {
            (Token::Field(l), Token::Field(r)) => {
                assert_eq!(l.letters, r.letters);
                if let (Some(l_value), Some(r_value)) = (l.value.as_f64(), r.value.as_f64()) {
                    assert!(
                        (l_value - r_value).abs() < TOLERANCE,
                        "Values differ significantly at {i}: {l} vs {r} ({})",
                        (l_value - r_value).abs()
                    );
                } else {
                    assert_eq!(l, r);
                }
            }
            (l, r) => {
                assert_eq!(l, r, "Differs at {i}");
            }
        }
    }
}

#[test]
fn square_produces_expected_gcode() {
    let expected = ::g_code::parse::file_parser(include_str!("../tests/square.gcode"))
        .unwrap()
        .iter_emit_tokens()
        .collect::<Vec<_>>();
    let actual = get_actual(include_str!("../tests/square.svg"), false, [None; 2]);

    assert_close(actual, expected);
}

#[test]
fn square_dimension_override_produces_expected_gcode() {
    let side_length = Length {
        number: 10.,
        unit: LengthUnit::Mm,
    };

    let expected = ::g_code::parse::file_parser(include_str!("../tests/square.gcode"))
        .unwrap()
        .iter_emit_tokens()
        .collect::<Vec<_>>();

    for square in [
        include_str!("../tests/square.svg"),
        include_str!("../tests/square_dimensionless.svg"),
    ] {
        assert_close(
            get_actual(square, false, [Some(side_length); 2]),
            expected.clone(),
        );
        assert_close(
            get_actual(square, false, [Some(side_length), None]),
            expected.clone(),
        );
        assert_close(
            get_actual(square, false, [None, Some(side_length)]),
            expected.clone(),
        );
    }
}

#[test]
fn square_transformed_produces_expected_gcode() {
    let square_transformed = include_str!("../tests/square_transformed.svg");
    let expected = ::g_code::parse::file_parser(include_str!("../tests/square_transformed.gcode"))
        .unwrap()
        .iter_emit_tokens()
        .collect::<Vec<_>>();
    let actual = get_actual(square_transformed, false, [None; 2]);

    assert_close(actual, expected);
}

#[test]
fn square_transformed_nested_produces_expected_gcode() {
    let square_transformed = include_str!("../tests/square_transformed_nested.svg");
    let expected =
        ::g_code::parse::file_parser(include_str!("../tests/square_transformed_nested.gcode"))
            .unwrap()
            .iter_emit_tokens()
            .collect::<Vec<_>>();
    let actual = get_actual(square_transformed, false, [None; 2]);

    assert_close(actual, expected);
}

#[test]
fn square_viewport_produces_expected_gcode() {
    let square_viewport = include_str!("../tests/square_viewport.svg");
    let expected = ::g_code::parse::file_parser(include_str!("../tests/square_viewport.gcode"))
        .unwrap()
        .iter_emit_tokens()
        .collect::<Vec<_>>();
    let actual = get_actual(square_viewport, false, [None; 2]);

    assert_close(actual, expected);
}

#[test]
fn circular_interpolation_produces_expected_gcode() {
    let circular_interpolation = include_str!("../tests/circular_interpolation.svg");
    let expected =
        ::g_code::parse::file_parser(include_str!("../tests/circular_interpolation.gcode"))
            .unwrap()
            .iter_emit_tokens()
            .collect::<Vec<_>>();
    let actual = get_actual(circular_interpolation, true, [None; 2]);

    assert_close(actual, expected);
}

#[test]
fn svg_with_smooth_curves_produces_expected_gcode() {
    let svg = include_str!("../tests/smooth_curves.svg");

    let expected = ::g_code::parse::file_parser(include_str!("../tests/smooth_curves.gcode"))
        .unwrap()
        .iter_emit_tokens()
        .collect::<Vec<_>>();

    let file = if cfg!(debug_assertions) {
        include_str!("../tests/smooth_curves_circular_interpolation.gcode")
    } else {
        include_str!("../tests/smooth_curves_circular_interpolation_release.gcode")
    };
    let expected_circular_interpolation = ::g_code::parse::file_parser(file)
        .unwrap()
        .iter_emit_tokens()
        .collect::<Vec<_>>();
    assert_close(get_actual(svg, false, [None; 2]), expected);

    assert_close(
        get_actual(svg, true, [None; 2]),
        expected_circular_interpolation,
    );
}

#[test]
fn shapes_produces_expected_gcode() {
    let shapes = include_str!("../tests/shapes.svg");
    let expected = ::g_code::parse::file_parser(include_str!("../tests/shapes.gcode"))
        .unwrap()
        .iter_emit_tokens()
        .collect::<Vec<_>>();
    let actual = get_actual(shapes, false, [None; 2]);

    assert_close(actual, expected);
}

#[test]
fn use_defs_produces_expected_gcode() {
    let svg = include_str!("../tests/use_defs.svg");
    let expected = ::g_code::parse::file_parser(include_str!("../tests/use_defs.gcode"))
        .unwrap()
        .iter_emit_tokens()
        .collect::<Vec<_>>();
    let actual = get_actual(svg, false, [None; 2]);

    assert_close(actual, expected);
}

#[test]
fn use_xlink_href_produces_expected_gcode() {
    let svg = include_str!("../tests/use_xlink_href.svg");
    let expected = ::g_code::parse::file_parser(include_str!("../tests/use_xlink_href.gcode"))
        .unwrap()
        .iter_emit_tokens()
        .collect::<Vec<_>>();
    let actual = get_actual(svg, false, [None; 2]);

    assert_close(actual, expected);
}

#[test]
fn use_symbol_produces_expected_gcode() {
    let svg = include_str!("../tests/use_symbol.svg");
    let expected = ::g_code::parse::file_parser(include_str!("../tests/use_symbol.gcode"))
        .unwrap()
        .iter_emit_tokens()
        .collect::<Vec<_>>();
    let actual = get_actual(svg, false, [None; 2]);

    assert_close(actual, expected);
}

/// `x` and `y` on a `<use>` are a translation inside of its `transform`
///
/// <https://www.w3.org/TR/SVG2/struct.html#UseLayout>
#[test]
fn use_position_is_applied_before_its_transform() {
    let with_position = get_actual(include_str!("../tests/use_transform.svg"), false, [None; 2]);
    let manual = get_actual(
        include_str!("../tests/use_transform_equivalent.svg"),
        false,
        [None; 2],
    );
    assert_close(with_position, manual);
}

#[test]
fn transform_origin_produces_expected_gcode() {
    let svg = include_str!("../tests/transform_origin.svg");
    let expected = ::g_code::parse::file_parser(include_str!("../tests/transform_origin.gcode"))
        .unwrap()
        .iter_emit_tokens()
        .collect::<Vec<_>>();
    let actual = get_actual(svg, false, [None; 2]);
    assert_close(actual, expected);
}

/// `transform-origin="5 5"` with `rotate(90)` should be identical to the
/// manual SVG equivalent `translate(5,5) rotate(90) translate(-5,-5)`
#[test]
fn transform_origin_matches_manual_equivalent() {
    let with_origin = get_actual(
        include_str!("../tests/transform_origin.svg"),
        false,
        [None; 2],
    );
    let manual = get_actual(
        include_str!("../tests/transform_origin_equivalent.svg"),
        false,
        [None; 2],
    );
    assert_close(with_origin, manual);
}

/// Regression test for <https://github.com/sameer/svg2gcode/issues/105>
#[test]
fn issue_105_optimize_path_order_does_not_shrink_output() {
    let svg = include_str!("../tests/square.svg");
    let document = roxmltree::Document::parse_with_options(
        svg,
        ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .unwrap();
    let machine = Machine::new(
        SupportedFunctionality {
            circular_interpolation: false,
        },
        None,
        None,
        None,
        None,
    );
    let normal = svg_to_gcode(
        &document,
        &GCodeConfig::default(),
        ConversionOptions::default(),
        machine.clone(),
    );
    let optimized = svg_to_gcode(
        &document,
        &GCodeConfig {
            inner: ConversionConfig {
                optimize_path_order: true,
                ..Default::default()
            },
            ..Default::default()
        },
        ConversionOptions::default(),
        machine,
    );

    // Collect and sort all numeric coordinate values from each output.
    // Path reordering changes token order but not the set of coordinate values.
    // The bug caused optimized values to be ~0.265x smaller than normal.
    let mut normal_values: Vec<f64> = normal
        .iter()
        .filter_map(|t| {
            if let Token::Field(f) = t {
                f.value.as_f64()
            } else {
                None
            }
        })
        .collect();
    let mut optimized_values: Vec<f64> = optimized
        .iter()
        .filter_map(|t| {
            if let Token::Field(f) = t {
                f.value.as_f64()
            } else {
                None
            }
        })
        .collect();

    normal_values.sort_by(f64::total_cmp);
    optimized_values.sort_by(f64::total_cmp);
    assert_eq!(normal_values, optimized_values);
}

fn convert_with(input: &str, inner: ConversionConfig) -> Vec<Token<'_>> {
    let gcode_config = GCodeConfig {
        inner,
        ..GCodeConfig::default()
    };
    let document = roxmltree::Document::parse(input).unwrap();
    let machine = Machine::new(SupportedFunctionality::default(), None, None, None, None);
    svg_to_gcode(
        &document,
        &gcode_config,
        ConversionOptions::default(),
        machine,
    )
}

/// [`ConversionConfig::fill_as_outline`] draws filled shapes as if they were stroked.
#[test]
fn fill_as_outline_matches_stroked_equivalent() {
    let filled = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20">
        <path d="M 2,2 H 18 V 18 H 2 Z M 6,6 V 14 H 14 V 6 Z" fill="#123456" fill-rule="evenodd"/>
        <rect x="1" y="1" width="3" height="3"/>
        <circle cx="10" cy="10" r="2" fill="none" stroke="red"/>
        <circle cx="15" cy="15" r="1" fill="none"/>
    </svg>"##;
    let stroked = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20">
        <path d="M 2,2 H 18 V 18 H 2 Z M 6,6 V 14 H 14 V 6 Z" fill="none" stroke="black"/>
        <rect x="1" y="1" width="3" height="3" fill="none" stroke="black"/>
        <circle cx="10" cy="10" r="2" fill="none" stroke="red"/>
        <circle cx="15" cy="15" r="1" fill="none"/>
    </svg>"#;

    let outlined = convert_with(
        filled,
        ConversionConfig {
            fill_as_outline: true,
            ..ConversionConfig::default()
        },
    );
    assert_close(outlined, convert_with(stroked, ConversionConfig::default()));

    // Off by default: only the explicitly stroked circle is drawn.
    let default = convert_with(filled, ConversionConfig::default());
    let only_circle = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20">
        <path d="M 2,2 H 18 V 18 H 2 Z M 6,6 V 14 H 14 V 6 Z" fill="none"/>
        <rect x="1" y="1" width="3" height="3" fill="none"/>
        <circle cx="10" cy="10" r="2" fill="none" stroke="red"/>
        <circle cx="15" cy="15" r="1" fill="none"/>
    </svg>"#;
    assert_close(
        default,
        convert_with(only_circle, ConversionConfig::default()),
    );
}

const COLOR_LAYERS_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
    <defs><linearGradient id="g"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs>
    <path d="M 10,10 H 30" stroke="red"/>
    <g style="stroke: #0000ff"><path d="M 50,50 H 90"/></g>
    <rect x="60" y="10" width="20" height="20"/>
    <path d="M 10,80 H 40" stroke="url(#g)" fill="none"/>
</svg>"#;

fn layers_with(inner: ConversionConfig) -> Vec<GCodeLayer<'static>> {
    let document = roxmltree::Document::parse(COLOR_LAYERS_SVG).unwrap();
    let machine = Machine::new(SupportedFunctionality::default(), None, None, None, None);
    let gcode_config = GCodeConfig {
        inner,
        ..GCodeConfig::default()
    };
    svg_to_gcode_layers(
        &document,
        &gcode_config,
        ConversionOptions::default(),
        machine,
    )
}

fn layer_summary(layers: &[GCodeLayer<'_>]) -> Vec<(String, usize)> {
    layers
        .iter()
        .map(|layer| (layer.key.name(), layer.paths))
        .collect()
}

#[test]
fn split_by_color_gives_one_layer_per_color_in_plot_order() {
    let layers = layers_with(ConversionConfig {
        fill_as_outline: true,
        ..ConversionConfig::default()
    });
    // Lightest first (red, then blue, then black), paths without a plain color last.
    assert_eq!(
        layer_summary(&layers),
        vec![
            ("ff0000".to_owned(), 1),
            ("0000ff".to_owned(), 1),
            ("000000".to_owned(), 1),
            ("other".to_owned(), 1),
        ]
    );
    // Each layer is a complete program.
    for layer in &layers {
        let mut code = String::new();
        ::g_code::emit::format_gcode_fmt(layer.program.iter(), FormatOptions::default(), &mut code)
            .unwrap();
        assert!(code.starts_with("G21"), "{code}");
    }
}

#[test]
fn split_layers_line_up_with_fit_to_area() {
    let config = ConversionConfig {
        fill_as_outline: true,
        fit_to_area: [Some(200.), None],
        ..ConversionConfig::default()
    };
    let layers = layers_with(config.clone());

    // Same overall placement as converting without splitting.
    let document = roxmltree::Document::parse(COLOR_LAYERS_SVG).unwrap();
    let machine = Machine::new(SupportedFunctionality::default(), None, None, None, None);
    let (_, whole) = svg_to_gcode_with_bounds(
        &document,
        &GCodeConfig {
            inner: config,
            ..GCodeConfig::default()
        },
        ConversionOptions::default(),
        machine,
    );
    let combined = layers_bounds(&layers).unwrap();
    let whole = whole.unwrap();
    assert!(
        (combined.min - whole.min).length() < 1e-9 && (combined.max - whole.max).length() < 1e-9
    );

    // The drawing spans x 10..90 (80 units), scaled 2.5x to 200 mm. Each layer keeps its place
    // in the whole drawing instead of being scaled to fit on its own.
    let x_range = |name: &str| {
        let layer = layers.iter().find(|l| l.key.name() == name).unwrap();
        let b = layer.bounds.unwrap();
        ((b.min.x * 1e6).round() / 1e6, (b.max.x * 1e6).round() / 1e6)
    };
    assert_eq!(x_range("ff0000"), (0., 50.));
    assert_eq!(x_range("0000ff"), (100., 200.));
    assert_eq!(x_range("000000"), (125., 175.));
}

#[test]
fn pen_palette_groups_colors_and_skip_colors_drop_them() {
    let palette = ConversionConfig {
        fill_as_outline: true,
        pen_palette: vec![Rgb(0, 0, 0), Rgb(0xe0, 0, 0)],
        ..ConversionConfig::default()
    };
    // Blue is nearer black than red, so it shares the black pen.
    assert_eq!(
        layer_summary(&layers_with(palette.clone())),
        vec![
            ("pen2-e00000".to_owned(), 1),
            ("pen1-000000".to_owned(), 2),
            ("other".to_owned(), 1),
        ]
    );
    // Path optimization groups by layer too.
    assert_eq!(
        layer_summary(&layers_with(ConversionConfig {
            optimize_path_order: true,
            ..palette.clone()
        })),
        layer_summary(&layers_with(palette.clone()))
    );
    // A skip color nearer than any pen drops the color entirely.
    assert_eq!(
        layer_summary(&layers_with(ConversionConfig {
            skip_colors: vec![Rgb(0, 0, 0xff)],
            ..palette
        })),
        vec![
            ("pen2-e00000".to_owned(), 1),
            ("pen1-000000".to_owned(), 1),
            ("other".to_owned(), 1),
        ]
    );
    // Without a palette, skipping is exact.
    assert_eq!(
        layer_summary(&layers_with(ConversionConfig {
            skip_colors: vec![Rgb(0xff, 0, 0)],
            ..ConversionConfig::default()
        })),
        vec![("0000ff".to_owned(), 1), ("other".to_owned(), 1)]
    );
}

mod hegel_tests {
    use hegel::{TestCase, generators as gs};
    use rust_decimal::Decimal;
    use svg2star::{
        geom::{
            curves::{ArcFlags, CubicBezierSegment, LineSegment, QuadraticBezierSegment, SvgArc},
            primitives::{Angle, Point, point, vector},
        },
        turtle::{
            Turtle,
            elements::{DrawCommand, Stroke},
        },
    };

    use super::*;

    fn draw_point(tc: &TestCase, near: Option<Point>, tol: f64) -> Point {
        if let Some(p) = near
            && tc.draw(gs::booleans())
        {
            let dx =
                f64::from(tc.draw(gs::integers::<i32>().min_value(-4).max_value(4))) * (tol * 0.1);
            let dy =
                f64::from(tc.draw(gs::integers::<i32>().min_value(-4).max_value(4))) * (tol * 0.1);
            return point(p.x + dx, p.y + dy);
        }
        let x = f64::from(tc.draw(gs::integers::<i32>().min_value(0).max_value(500))) * 0.1;
        let y = f64::from(tc.draw(gs::integers::<i32>().min_value(0).max_value(500))) * 0.1;
        point(x, y)
    }

    fn draw_stroke(tc: &TestCase, near: Option<Point>, tol: f64) -> (Stroke, Point) {
        let start = draw_point(tc, near, tol);
        let mut cur = start;
        let n = tc.draw(gs::integers::<usize>().min_value(1).max_value(5));
        let mut cmds = Vec::with_capacity(n);
        for _ in 0..n {
            let to = draw_point(tc, Some(cur), tol);
            let cmd = match tc.draw(gs::integers::<u8>().min_value(0).max_value(3)) {
                0 => DrawCommand::LineTo(LineSegment { from: cur, to }),
                1 => DrawCommand::QuadraticBezier(QuadraticBezierSegment {
                    from: cur,
                    ctrl: draw_point(tc, Some(cur), tol),
                    to,
                }),
                2 => DrawCommand::CubicBezier(CubicBezierSegment {
                    from: cur,
                    ctrl1: draw_point(tc, Some(cur), tol),
                    ctrl2: draw_point(tc, Some(to), tol),
                    to,
                }),
                _ => {
                    let arc = SvgArc {
                        from: cur,
                        to,
                        radii: vector(
                            f64::from(tc.draw(gs::integers::<u16>().min_value(1).max_value(200)))
                                * 0.05,
                            f64::from(tc.draw(gs::integers::<u16>().min_value(1).max_value(200)))
                                * 0.05,
                        ),
                        x_rotation: Angle::zero(),
                        flags: ArcFlags {
                            large_arc: tc.draw(gs::booleans()),
                            sweep: tc.draw(gs::booleans()),
                        },
                    };
                    if arc.is_straight_line() {
                        DrawCommand::LineTo(LineSegment { from: cur, to })
                    } else {
                        DrawCommand::Arc(arc)
                    }
                }
            };
            cmds.push(cmd);
            cur = to;
        }
        (Stroke::new(start, cmds, None), cur)
    }

    fn run_turtle(
        strokes: Vec<Stroke>,
        tolerance: f64,
        circular_interpolation: bool,
        tool_on: Option<&str>,
        tool_off: Option<&str>,
    ) -> String {
        let machine = Machine::new(
            SupportedFunctionality {
                circular_interpolation,
            },
            tool_on.map(|s| ::g_code::parse::snippet_parser(s).unwrap()),
            tool_off.map(|s| ::g_code::parse::snippet_parser(s).unwrap()),
            None,
            None,
        );
        let mut turtle = GCodeTurtle::new(
            machine,
            Decimal::from_f64(tolerance).unwrap().normalize(),
            Decimal::from(300),
        );
        turtle.begin();
        for stroke in strokes {
            turtle.stroke(stroke);
        }
        turtle.end();
        let mut out = String::new();
        ::g_code::emit::format_gcode_fmt(&turtle.program, FormatOptions::default(), &mut out)
            .unwrap();
        out
    }

    /// Any sequence of strokes with arbitrary curves, arcs, and tolerances must never
    /// emit consecutive `G0`/`G1`/`G2`/`G3` moves to the same rounded `(X, Y)` or a `G2`/`G3` with `R0`.
    #[hegel::test]
    fn no_consecutive_duplicate_xy_moves(tc: TestCase) {
        let tolerance = tc.draw(gs::sampled_from(vec![0.1, 0.01, 0.002, 0.0005]));
        let circular_interpolation = tc.draw(gs::booleans());
        let n_strokes = tc.draw(gs::integers::<usize>().min_value(1).max_value(4));

        let mut strokes = Vec::with_capacity(n_strokes);
        let mut last = None;
        for _ in 0..n_strokes {
            let (stroke, end) = draw_stroke(&tc, last, tolerance);
            strokes.push(stroke);
            last = Some(end);
        }

        let gcode = run_turtle(strokes, tolerance, circular_interpolation, None, None);

        let mut prev_xy = None;
        for line in gcode.lines() {
            let mut words = line.split_whitespace();
            let Some(cmd @ ("G0" | "G1" | "G2" | "G3")) = words.next() else {
                continue;
            };
            let rest: Vec<_> = words.collect();
            let x = rest.iter().find_map(|w| w.strip_prefix('X'));
            let y = rest.iter().find_map(|w| w.strip_prefix('Y'));
            if let (Some(x), Some(y)) = (x, y) {
                assert_ne!(prev_xy, Some((x, y)), "duplicate XY move:\n{gcode}");
                prev_xy = Some((x, y));
            }
            if matches!(cmd, "G2" | "G3") {
                let r: f64 = rest
                    .iter()
                    .find_map(|w| w.strip_prefix('R'))
                    .unwrap()
                    .parse()
                    .unwrap();
                assert!(r > 0.0, "zero-radius arc:\n{gcode}");
            }
        }
    }

    /// When `tool_off` is non-empty, we don't assume it left XY unchanged: every `tool_on`
    /// must still be immediately preceded by a `G0 X.. Y..` rapid move.
    #[hegel::test]
    fn non_empty_tool_off_preserves_rapid_move_before_tool_on(tc: TestCase) {
        let tolerance = tc.draw(gs::sampled_from(vec![0.1, 0.01, 0.002]));
        let (s1, end) = draw_stroke(&tc, None, tolerance);
        let (s2, _) = draw_stroke(&tc, Some(end), tolerance);

        let gcode = run_turtle(
            vec![s1, s2],
            tolerance,
            tc.draw(gs::booleans()),
            Some("M3"),
            Some("M5"),
        );

        let lines: Vec<_> = gcode.lines().collect();
        for (i, &line) in lines.iter().enumerate() {
            if line == "M3" {
                let prev = lines.get(i.saturating_sub(1)).copied().unwrap_or("");
                assert!(
                    prev.starts_with("G0 X"),
                    "expected G0 XY before M3 at line {i}:\n{gcode}"
                );
            }
        }
    }
}
