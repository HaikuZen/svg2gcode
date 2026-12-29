use super::{Turtle, elements::Shape};
use crate::geom::primitives::Box2D;

/// Generates a tight bounding box for all draw operations, used to apply [`crate::lower::ConversionConfig::origin`]
/// and SVG features like `clipPathUnits="objectBoundingBox"`.
#[derive(Debug, Default)]
pub struct PreprocessTurtle {
    bounding_box: Option<Box2D>,
    /// Bounding box of strokes only, i.e. what a plotter actually draws.
    stroke_bounding_box: Option<Box2D>,
}

impl PreprocessTurtle {
    pub fn into_inner(self) -> Option<Box2D> {
        self.bounding_box
    }

    /// Bounding box of strokes only, falling back to the bounding box of everything when there are none.
    ///
    /// Used by [`crate::lower::ConversionConfig::fit_to_area`] since fills and images are not plotted.
    pub fn into_stroke_bounding_box(self) -> Option<Box2D> {
        self.stroke_bounding_box.or(self.bounding_box)
    }

    fn union(existing: Option<Box2D>, bbox: Box2D) -> Box2D {
        match existing {
            Some(existing) => existing.union(&bbox),
            None => bbox,
        }
    }

    fn expand(&mut self, bbox: Box2D) {
        self.bounding_box = Some(Self::union(self.bounding_box, bbox));
    }
}

impl Turtle for PreprocessTurtle {
    fn begin(&mut self) {}

    fn end(&mut self) {}

    #[cfg(feature = "image")]
    fn image(&mut self, image: super::elements::RasterImage) {
        self.expand(image.bounding_box());
    }

    fn fill(&mut self, shape: Shape) {
        self.expand(shape.bounding_box());
    }

    fn stroke(&mut self, stroke: super::elements::Stroke) {
        let bbox = stroke.bounding_box();
        self.stroke_bounding_box = Some(Self::union(self.stroke_bounding_box, bbox));
        self.expand(bbox);
    }
}
