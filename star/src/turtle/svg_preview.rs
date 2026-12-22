use std::fmt::Write;

use lyon_geom::{Box2D, LineSegment, Point};

use super::{
    ColorLayers, Turtle,
    elements::{DrawCommand, Stroke},
};

/// Builds an SVG preview of the toolpath:
/// - Red solid: tool-on moves (line_to, arc, cubic_bezier, quadratic_bezier),
///   or the layer's pen color when created with [`SvgPreviewTurtle::with_color_layers`]
/// - Green dashed: rapid/tool-off moves (move_to, when position changes)
///
/// Coordinates arrive in GCode space (Y-flipped, mm). The viewBox is derived
/// from the accumulated bounding box, so the image is self-consistent.
#[derive(Debug, Default, Clone)]
pub struct SvgPreviewTurtle {
    tool_on_paths: String,
    rapid_paths: String,
    bounding_box: Option<Box2D<f64>>,
    current_pos: Point<f64>,
    color_layers: Option<ColorLayers>,
}

impl SvgPreviewTurtle {
    /// Draws each stroke in the color of its layer, to preview a split by color.
    pub fn with_color_layers(color_layers: ColorLayers) -> Self {
        Self {
            color_layers: Some(color_layers),
            ..Self::default()
        }
    }

    fn add_box(&mut self, bb: Box2D<f64>) {
        self.bounding_box = Some(
            self.bounding_box
                // Box2D::union discards empty boxes
                .map_or(bb, |existing| {
                    Box2D::from_points([existing.min, existing.max, bb.min, bb.max])
                }),
        );
    }

    fn add_point(&mut self, p: Point<f64>) {
        self.add_box(Box2D { min: p, max: p });
    }

    /// Bounding box of everything drawn, including rapid moves, in mm.
    pub fn bounding_box(&self) -> Option<Box2D<f64>> {
        self.bounding_box
    }

    /// Combines previews of separate layers (see [`crate::turtle::LayerSplittingTurtle`]) into one.
    pub fn combine(previews: impl IntoIterator<Item = Self>) -> Self {
        previews
            .into_iter()
            .fold(Self::default(), |mut combined, preview| {
                combined.tool_on_paths.push_str(&preview.tool_on_paths);
                combined.rapid_paths.push_str(&preview.rapid_paths);
                if let Some(bb) = preview.bounding_box {
                    combined.add_box(bb);
                }
                combined.current_pos = preview.current_pos;
                combined
            })
    }

    pub fn into_preview(self) -> String {
        self.into_preview_within(None, None)
    }

    /// Like [`Self::into_preview`], but showing the area `bounds` (in mm) instead of only what this
    /// preview draws, so previews of separate layers line up. `background` fills the area, e.g. to
    /// make a light pen color visible.
    pub fn into_preview_within(
        self,
        bounds: Option<Box2D<f64>>,
        background: Option<&str>,
    ) -> String {
        const PADDING: f64 = 2.0;
        match bounds.or(self.bounding_box) {
            None => {
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1 1\"></svg>\n".to_string()
            }
            Some(bb) => {
                let vb_x = bb.min.x - PADDING;
                let vb_y = bb.min.y - PADDING;
                let vb_w = (bb.max.x - bb.min.x + 2.0 * PADDING).max(1.0);
                let vb_h = (bb.max.y - bb.min.y + 2.0 * PADDING).max(1.0);
                let flip_ty = -(bb.min.y + bb.max.y);
                let background = background.map_or_else(String::new, |fill| {
                    format!(
                        "<rect x=\"{vb_x}\" y=\"{vb_y}\" width=\"{vb_w}\" height=\"{vb_h}\" fill=\"{fill}\"/>\n"
                    )
                });
                format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{vb_x} {vb_y} {vb_w} {vb_h}\">\n{background}<g transform=\"scale(1,-1) translate(0,{flip_ty})\">\n{}{}</g>\n</svg>\n",
                    self.rapid_paths, self.tool_on_paths,
                )
            }
        }
    }
}

impl Turtle for SvgPreviewTurtle {
    fn begin(&mut self) {}

    fn end(&mut self) {}

    #[cfg(feature = "image")]
    fn image(&mut self, _image: super::elements::RasterImage) {
        // TODO
    }

    fn fill(&mut self, _shape: super::elements::Shape) {
        // TODO
    }

    fn stroke(&mut self, stroke: Stroke) {
        let tool_color = self
            .color_layers
            .as_ref()
            .and_then(|layers| layers.assign(stroke.color()))
            .and_then(|key| key.color())
            .map_or_else(|| "red".to_owned(), |color| color.to_string());
        let start = stroke.start_point();
        if start != self.current_pos {
            writeln!(
                self.rapid_paths,
                "<path d=\"M {},{} L {},{}\" stroke=\"green\" fill=\"none\" stroke-width=\"1\" stroke-dasharray=\"4 3\" vector-effect=\"non-scaling-stroke\"/>",
                self.current_pos.x, self.current_pos.y, start.x, start.y,
            )
            .unwrap();
            self.add_point(self.current_pos);
        }
        self.add_point(start);
        self.current_pos = start;

        write!(self.tool_on_paths, "<path d=\"M {},{} ", start.x, start.y).unwrap();
        for command in stroke.into_commands() {
            match command {
                DrawCommand::LineTo(LineSegment { from: _, to }) => {
                    write!(self.tool_on_paths, "L {},{} ", to.x, to.y).unwrap();
                    self.add_point(to);
                    self.current_pos = to;
                }
                DrawCommand::Arc(svg_arc) => {
                    write!(
                        self.tool_on_paths,
                        "A {},{} {} {} {} {},{} ",
                        svg_arc.radii.x,
                        svg_arc.radii.y,
                        svg_arc.x_rotation.to_degrees(),
                        i32::from(svg_arc.flags.large_arc),
                        i32::from(svg_arc.flags.sweep),
                        svg_arc.to.x,
                        svg_arc.to.y,
                    )
                    .unwrap();
                    self.add_box(DrawCommand::Arc(svg_arc).bounding_box());
                    self.current_pos = svg_arc.to;
                }
                DrawCommand::CubicBezier(cbs) => {
                    write!(
                        self.tool_on_paths,
                        "C {},{} {},{} {},{} ",
                        cbs.ctrl1.x, cbs.ctrl1.y, cbs.ctrl2.x, cbs.ctrl2.y, cbs.to.x, cbs.to.y,
                    )
                    .unwrap();
                    self.add_box(DrawCommand::CubicBezier(cbs).bounding_box());
                    self.current_pos = cbs.to;
                }
                DrawCommand::QuadraticBezier(qbs) => {
                    write!(
                        self.tool_on_paths,
                        "Q {},{} {},{} ",
                        qbs.ctrl.x, qbs.ctrl.y, qbs.to.x, qbs.to.y,
                    )
                    .unwrap();
                    self.add_box(qbs.bounding_box());
                    self.current_pos = qbs.to;
                }
            }
        }
        writeln!(
            self.tool_on_paths,
            "\" stroke=\"{tool_color}\" fill=\"none\" stroke-width=\"1\" vector-effect=\"non-scaling-stroke\"/>"
        ).unwrap();
    }
}

/// Background behind a layer preview whose pen is too light to see on white.
const DARK_BACKGROUND: &str = "#3b4351";
/// Pen colors lighter than this (CIE L*) get [`DARK_BACKGROUND`].
const LIGHT_PEN: f64 = 85.;

/// Toolpath preview of one color layer, from [`svg_to_layer_previews`].
#[derive(Debug, Clone)]
pub struct LayerPreview {
    pub key: super::LayerKey,
    /// SVG document, showing the same area as the other layers so they line up.
    pub svg: String,
    /// The source colors drawn on this layer.
    pub source_colors: Vec<super::Rgb>,
    /// Number of paths drawn on this layer.
    pub paths: usize,
}

/// Toolpath previews for [`crate::lower::ConversionConfig::split_by_color`]: the whole drawing in
/// pen colors, and each layer on its own, in plotting order. Converts the drawing only once.
pub fn svg_to_layer_previews(
    doc: &roxmltree::Document,
    config: &crate::lower::ConversionConfig,
    options: crate::lower::ConversionOptions,
) -> (String, Vec<LayerPreview>) {
    let color_layers = ColorLayers {
        split: true,
        ..ColorLayers::from_config(config)
    };
    let config = crate::lower::ConversionConfig {
        split_by_color: true,
        ..config.clone()
    };
    let splitter = super::LayerSplittingTurtle::new(color_layers.clone(), |_: &super::LayerKey| {
        SvgPreviewTurtle::with_color_layers(color_layers.clone())
    });
    let layers = crate::lower::svg_to_turtle(
        doc,
        &config,
        options,
        splitter,
        super::CoordinateSystem::YUp,
    )
    .into_layers();

    let combined = SvgPreviewTurtle::combine(layers.iter().map(|layer| layer.turtle.clone()));
    let bounds = combined.bounding_box();
    let previews = layers
        .into_iter()
        .map(|layer| {
            let background = layer
                .key
                .color()
                .filter(|color| color.lightness() > LIGHT_PEN)
                .map(|_| DARK_BACKGROUND);
            LayerPreview {
                key: layer.key,
                svg: layer.turtle.into_preview_within(bounds, background),
                source_colors: layer.source_colors.into_iter().collect(),
                paths: layer.strokes,
            }
        })
        .collect();
    (combined.into_preview(), previews)
}

#[cfg(test)]
mod tests {
    use lyon_geom::{LineSegment, point};

    use super::*;
    use crate::turtle::{BLACK, Rgb};

    fn line(color: Option<Rgb>) -> Stroke {
        Stroke::new(
            point(0., 0.),
            vec![DrawCommand::LineTo(LineSegment {
                from: point(0., 0.),
                to: point(1., 1.),
            })],
            None,
        )
        .with_color(color)
    }

    #[test]
    fn color_layers_draw_strokes_in_pen_colors() {
        let mut turtle = SvgPreviewTurtle::with_color_layers(ColorLayers {
            split: true,
            pens: vec![BLACK, Rgb(200, 0, 0)],
            skip: vec![],
        });
        turtle.stroke(line(Some(Rgb(220, 30, 10))));
        turtle.stroke(line(Some(Rgb(20, 20, 30))));
        turtle.stroke(line(None));
        let preview = turtle.into_preview();
        assert!(preview.contains("stroke=\"#c80000\""), "{preview}");
        assert!(preview.contains("stroke=\"#000000\""), "{preview}");
        // No plain color: the usual tool-on color.
        assert!(preview.contains("stroke=\"red\""), "{preview}");

        let mut plain = SvgPreviewTurtle::default();
        plain.stroke(line(Some(Rgb(220, 30, 10))));
        assert!(plain.into_preview().contains("stroke=\"red\""));
    }

    #[test]
    fn layer_previews_share_one_area_in_plot_order() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
            <path d="M 10,10 H 30" stroke="black"/>
            <path d="M 50,50 H 90" stroke="#ffff00"/>
            <path d="M 10,90 H 20" stroke="white"/>
        </svg>"##;
        let doc = roxmltree::Document::parse(svg).unwrap();
        let config = crate::lower::ConversionConfig {
            skip_colors: vec![Rgb(255, 255, 255)],
            ..Default::default()
        };
        let (combined, layers) =
            svg_to_layer_previews(&doc, &config, crate::lower::ConversionOptions::default());

        // White is skipped; yellow (lighter) comes before black.
        let keys: Vec<_> = layers.iter().map(|layer| layer.key.name()).collect();
        assert_eq!(keys, ["ffff00", "000000"]);
        assert!(layers.iter().all(|layer| layer.paths == 1));
        let [light, dark] = layers.as_slice() else {
            panic!("expected 2 layers");
        };

        // Every layer shows the whole drawing's area, so they line up.
        let view_box = |svg: &str| svg.split('"').nth(3).unwrap().to_owned();
        assert_eq!(view_box(&light.svg), view_box(&combined));
        assert_eq!(view_box(&dark.svg), view_box(&combined));

        // The light pen gets a dark background, and each layer draws only its own color.
        assert!(light.svg.contains(DARK_BACKGROUND));
        assert!(!dark.svg.contains(DARK_BACKGROUND));
        assert!(light.svg.contains("#ffff00") && !light.svg.contains("#000000\" fill"));
        assert!(combined.contains("#ffff00") && combined.contains("#000000"));
    }
}
