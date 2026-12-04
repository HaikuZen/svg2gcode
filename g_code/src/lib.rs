//! Implementation of SVG to G-code conversion.

#![cfg_attr(not(test), deny(unused_crate_dependencies))]

use g_code::emit::Token;
use lyon_geom::Box2D;
use roxmltree::Document;
use rust_decimal::{Decimal, prelude::FromPrimitive};
pub use svg2star::turtle::{LayerKey, Rgb, parse_color_list};
use svg2star::{
    lower::{ConversionOptions, svg_to_turtle},
    turtle::{ColorLayers, CoordinateSystem, LayerSplittingTurtle},
};

pub use self::{
    bounds::{OutOfBounds, check_bed_bounds},
    machine::Machine,
    turtle::GCodeTurtle,
};
use crate::config::GCodeConfig;

/// Checks that generated paths stay within the machine's bed.
mod bounds;
pub mod config;
/// Emulates the generic state of an arbitrary machine that runs G-Code.
pub mod machine;
/// Drives G-Code generation.
mod turtle;

#[cfg(test)]
mod tests;

/// Top-level function for converting an SVG [`Document`] into g-code
pub fn svg_to_gcode<'a, 'input: 'a>(
    doc: &'a Document,
    config: &GCodeConfig,
    options: ConversionOptions,
    machine: Machine<'input>,
) -> Vec<Token<'input>> {
    svg_to_gcode_with_bounds(doc, config, options, machine).0
}

/// Like [`svg_to_gcode`], but also returns the bounding box (in mm) of everything drawn with the tool on.
///
/// Pass the bounding box to [`check_bed_bounds`] to verify it fits on the machine's bed.
/// It is `None` when nothing was drawn.
pub fn svg_to_gcode_with_bounds<'a, 'input: 'a>(
    doc: &'a Document,
    config: &GCodeConfig,
    options: ConversionOptions,
    machine: Machine<'input>,
) -> (Vec<Token<'input>>, Option<Box2D<f64>>) {
    let turtle = svg_to_turtle(
        doc,
        &config.inner,
        options,
        new_turtle(config, machine),
        CoordinateSystem::YUp,
    );
    (turtle.program, turtle.bounds)
}

fn new_turtle<'input>(config: &GCodeConfig, machine: Machine<'input>) -> GCodeTurtle<'input> {
    GCodeTurtle {
        machine,
        tolerance: Decimal::from_f64(config.tolerance)
            .unwrap_or_default()
            .normalize(),
        feedrate: Decimal::from_f64(config.feedrate)
            .unwrap_or_default()
            .normalize(),
        program: vec![],
        bounds: None,
    }
}

/// G-code for one color layer, from [`svg_to_gcode_layers`].
#[derive(Debug)]
pub struct GCodeLayer<'input> {
    /// The pen or color of this layer.
    pub key: LayerKey,
    /// A complete program, with the begin and end sequences.
    pub program: Vec<Token<'input>>,
    /// Bounding box (in mm) of everything drawn on this layer.
    pub bounds: Option<Box2D<f64>>,
    /// The source colors drawn on this layer.
    pub source_colors: Vec<Rgb>,
    /// Number of paths drawn on this layer.
    pub paths: usize,
}

/// Converts an SVG into one g-code program per color layer, in plotting order (lightest first).
///
/// Layers are decided by [`ConversionConfig::split_by_color`](crate::config::ConversionConfig::split_by_color),
/// [`pen_palette`](crate::config::ConversionConfig::pen_palette) and
/// [`skip_colors`](crate::config::ConversionConfig::skip_colors).
/// The drawing is converted once, so the layers line up exactly.
/// Pass the combined bounds ([`layers_bounds`]) to [`check_bed_bounds`].
// Takes the machine by value like `svg_to_gcode`, although each layer gets a clone.
#[allow(clippy::needless_pass_by_value)]
pub fn svg_to_gcode_layers<'a, 'input: 'a>(
    doc: &'a Document,
    config: &GCodeConfig,
    options: ConversionOptions,
    machine: Machine<'input>,
) -> Vec<GCodeLayer<'input>> {
    let color_layers = ColorLayers {
        split: true,
        ..ColorLayers::from_config(&config.inner)
    };
    let inner = svg2star::lower::ConversionConfig {
        split_by_color: true,
        ..config.inner.clone()
    };
    let splitter = LayerSplittingTurtle::new(color_layers, |_: &LayerKey| {
        new_turtle(config, machine.clone())
    });
    let splitter = svg_to_turtle(doc, &inner, options, splitter, CoordinateSystem::YUp);
    splitter
        .into_layers()
        .into_iter()
        .map(|layer| GCodeLayer {
            key: layer.key,
            program: layer.turtle.program,
            bounds: layer.turtle.bounds,
            source_colors: layer.source_colors.into_iter().collect(),
            paths: layer.strokes,
        })
        .collect()
}

/// Combined bounding box of all layers, for [`check_bed_bounds`].
pub fn layers_bounds(layers: &[GCodeLayer<'_>]) -> Option<Box2D<f64>> {
    layers
        .iter()
        .filter_map(|layer| layer.bounds)
        .reduce(|a, b| Box2D::from_points([a.min, a.max, b.min, b.max]))
}
