//! Splitting a drawing into layers by color, e.g. one per pen of a pen plotter.

use std::{collections::BTreeSet, fmt, str::FromStr};

use super::{
    Turtle,
    elements::{Shape, Stroke},
};

/// An opaque sRGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rgb(pub u8, pub u8, pub u8);

pub const BLACK: Rgb = Rgb(0, 0, 0);

impl Rgb {
    /// Hex notation without the leading `#`, e.g. `ff8800`.
    pub fn hex(self) -> String {
        format!("{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// CIE L*a*b* coordinates (D65), so distances roughly match how different colors look.
    fn lab(self) -> [f64; 3] {
        fn linear(channel: u8) -> f64 {
            let c = f64::from(channel) / 255.;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        fn f(t: f64) -> f64 {
            if t > 216. / 24389. {
                t.cbrt()
            } else {
                (24389. / 27. * t + 16.) / 116.
            }
        }
        let [red, green, blue] = [linear(self.0), linear(self.1), linear(self.2)];
        // XYZ relative to the D65 white point
        let cie_x = (0.412_456_4 * red + 0.357_576_1 * green + 0.180_437_5 * blue) / 0.950_47;
        let cie_y = 0.212_672_9 * red + 0.715_152_2 * green + 0.072_175 * blue;
        let cie_z = (0.019_333_9 * red + 0.119_192 * green + 0.950_304_1 * blue) / 1.088_83;
        let [fx, fy, fz] = [f(cie_x), f(cie_y), f(cie_z)];
        [116. * fy - 16., 500. * (fx - fy), 200. * (fy - fz)]
    }

    /// Perceptual lightness (CIE L*), from 0 (black) to 100 (white).
    pub fn lightness(self) -> f64 {
        self.lab()[0]
    }

    /// Perceptual difference between two colors (CIE76 ΔE). Around 2.3 is barely noticeable.
    pub fn distance(self, other: Self) -> f64 {
        let [l1, a1, b1] = self.lab();
        let [l2, a2, b2] = other.lab();
        ((l1 - l2).powi(2) + (a1 - a2).powi(2) + (b1 - b2).powi(2)).sqrt()
    }
}

impl From<svgtypes::Color> for Rgb {
    fn from(color: svgtypes::Color) -> Self {
        Self(color.red, color.green, color.blue)
    }
}

impl FromStr for Rgb {
    type Err = String;

    /// Parses any CSS color, such as `#f80`, `#ff8800`, `rgb(255, 136, 0)` or `orange`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        svgtypes::Color::from_str(s.trim())
            .map(Self::from)
            .map_err(|_| format!("`{}` is not a color", s.trim()))
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.hex())
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Rgb {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Rgb {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Parses a list of CSS colors separated by commas or whitespace, e.g. `#000, #c00 orange`.
///
/// Commas inside `rgb(...)` are kept together.
pub fn parse_color_list(s: &str) -> Result<Vec<Rgb>, String> {
    let mut colors = vec![];
    let mut current = String::new();
    let mut depth = 0_u32;
    for c in s.chars().chain(std::iter::once(',')) {
        match c {
            '(' => {
                depth += 1;
                current.push(c);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            ',' | ' ' | '\t' | '\n' if depth == 0 => {
                if !current.trim().is_empty() {
                    colors.push(current.parse()?);
                }
                current.clear();
            }
            _ => current.push(c),
        }
    }
    Ok(colors)
}

/// The layer a stroke belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayerKey {
    /// One pen of [`crate::lower::ConversionConfig::pen_palette`], numbered from 1.
    Pen { number: usize, color: Rgb },
    /// An exact source color, when there is no palette.
    Color(Rgb),
    /// Strokes without a plain color, such as gradients and patterns.
    Other,
}

impl LayerKey {
    /// A short name usable in file names, e.g. `pen1-000000`, `ff8800` or `other`.
    pub fn name(&self) -> String {
        match self {
            Self::Pen { number, color } => format!("pen{number}-{}", color.hex()),
            Self::Color(color) => color.hex(),
            Self::Other => "other".to_owned(),
        }
    }

    pub fn color(&self) -> Option<Rgb> {
        match self {
            Self::Pen { color, .. } | Self::Color(color) => Some(*color),
            Self::Other => None,
        }
    }

    /// Plotting order: lightest color first, then darker ones, with [`Self::Other`] last.
    pub fn plot_order(a: &Self, b: &Self) -> std::cmp::Ordering {
        match (a.color(), b.color()) {
            (Some(ca), Some(cb)) => cb
                .lightness()
                .total_cmp(&ca.lightness())
                .then_with(|| ca.cmp(&cb)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        }
    }
}

impl fmt::Display for LayerKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pen { number, color } => write!(f, "pen {number} ({color})"),
            Self::Color(color) => write!(f, "{color}"),
            Self::Other => f.write_str("other (no plain color)"),
        }
    }
}

/// Decides which layer each stroke color goes to, and which colors are skipped.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColorLayers {
    pub split: bool,
    pub pens: Vec<Rgb>,
    pub skip: Vec<Rgb>,
}

impl ColorLayers {
    pub fn from_config(config: &crate::lower::ConversionConfig) -> Self {
        Self {
            split: config.split_by_color,
            pens: config.pen_palette.clone(),
            skip: config.skip_colors.clone(),
        }
    }

    /// The layer for a stroke of the given source color, or `None` if it is skipped.
    ///
    /// With a palette, a color goes to the nearest pen, or is skipped if a skip color is nearer still.
    /// Without one, each color is its own layer, and only exact skip colors are skipped.
    pub fn assign(&self, color: Option<Rgb>) -> Option<LayerKey> {
        let Some(color) = color else {
            return Some(LayerKey::Other);
        };
        if self.pens.is_empty() {
            return (!self.skip.contains(&color)).then_some(LayerKey::Color(color));
        }
        let nearest_pen = self
            .pens
            .iter()
            .enumerate()
            .map(|(i, pen)| (i, color.distance(*pen)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .expect("pens is not empty");
        let nearest_skip = self
            .skip
            .iter()
            .map(|skip| color.distance(*skip))
            .min_by(f64::total_cmp);
        if nearest_skip.is_some_and(|skip| skip < nearest_pen.1) {
            None
        } else {
            Some(LayerKey::Pen {
                number: nearest_pen.0 + 1,
                color: self.pens[nearest_pen.0],
            })
        }
    }
}

/// One layer produced by [`LayerSplittingTurtle`].
#[derive(Debug)]
pub struct Layer<T> {
    pub key: LayerKey,
    pub turtle: T,
    /// The source colors that were drawn on this layer.
    pub source_colors: BTreeSet<Rgb>,
    /// Number of strokes drawn on this layer.
    pub strokes: usize,
}

/// Routes each stroke to a separate turtle per [`LayerKey`], created on first use by `make`.
///
/// Fills and images are not routed, since they carry no color here; backends that plot
/// ignore them anyway.
pub struct LayerSplittingTurtle<T: Turtle, F: FnMut(&LayerKey) -> T> {
    color_layers: ColorLayers,
    make: F,
    layers: Vec<Layer<T>>,
}

impl<T: Turtle, F: FnMut(&LayerKey) -> T> fmt::Debug for LayerSplittingTurtle<T, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LayerSplittingTurtle")
            .field("color_layers", &self.color_layers)
            .field("layers", &self.layers.len())
            .finish_non_exhaustive()
    }
}

impl<T: Turtle, F: FnMut(&LayerKey) -> T> LayerSplittingTurtle<T, F> {
    pub fn new(color_layers: ColorLayers, make: F) -> Self {
        Self {
            color_layers,
            make,
            layers: vec![],
        }
    }

    /// The layers in plotting order (see [`LayerKey::plot_order`]).
    pub fn into_layers(self) -> Vec<Layer<T>> {
        let mut layers = self.layers;
        layers.sort_by(|a, b| LayerKey::plot_order(&a.key, &b.key));
        layers
    }
}

impl<T: Turtle, F: FnMut(&LayerKey) -> T> Turtle for LayerSplittingTurtle<T, F> {
    fn begin(&mut self) {}

    fn end(&mut self) {
        for layer in &mut self.layers {
            layer.turtle.end();
        }
    }

    #[cfg(feature = "image")]
    fn image(&mut self, _image: super::elements::RasterImage) {}

    fn fill(&mut self, _shape: Shape) {}

    fn stroke(&mut self, stroke: Stroke) {
        let Some(key) = self.color_layers.assign(stroke.color()) else {
            return;
        };
        let index = if let Some(index) = self.layers.iter().position(|l| l.key == key) {
            index
        } else {
            let mut turtle = (self.make)(&key);
            turtle.begin();
            self.layers.push(Layer {
                key,
                turtle,
                source_colors: BTreeSet::new(),
                strokes: 0,
            });
            self.layers.len() - 1
        };
        let layer = &mut self.layers[index];
        if let Some(color) = stroke.color() {
            layer.source_colors.insert(color);
        }
        layer.strokes += 1;
        layer.turtle.stroke(stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_css_colors() {
        assert_eq!("#f80".parse(), Ok(Rgb(255, 136, 0)));
        assert_eq!("#FF8800".parse(), Ok(Rgb(255, 136, 0)));
        assert_eq!("rgb(255, 136, 0)".parse(), Ok(Rgb(255, 136, 0)));
        assert_eq!("orange".parse(), Ok(Rgb(255, 165, 0)));
        assert!("url(#gradient)".parse::<Rgb>().is_err());
        assert_eq!(Rgb(255, 136, 0).to_string(), "#ff8800");
    }

    #[test]
    fn parses_color_lists() {
        assert_eq!(
            parse_color_list("#000, rgb(255, 0, 0)  blue,").unwrap(),
            vec![BLACK, Rgb(255, 0, 0), Rgb(0, 0, 255)]
        );
        assert_eq!(parse_color_list(" ").unwrap(), vec![]);
        assert!(parse_color_list("#000, nope").is_err());
    }

    #[test]
    fn lab_distance_is_perceptual() {
        assert!(BLACK.distance(BLACK) < 1e-9);
        assert!((Rgb(255, 255, 255).lightness() - 100.).abs() < 0.01);
        // Two oranges from a traced image are closer than orange and red.
        let (a, b) = (Rgb(0xf4, 0x34, 0x03), Rgb(0xf1, 0x40, 0x03));
        assert!(a.distance(b) < a.distance(Rgb(0x92, 0x23, 0x09)));
    }

    #[test]
    fn assigns_nearest_pen_or_skips() {
        let layers = ColorLayers {
            split: true,
            pens: vec![BLACK, Rgb(200, 0, 0), Rgb(0, 50, 200)],
            skip: vec![Rgb(255, 255, 255)],
        };
        let pen = |number, color| Some(LayerKey::Pen { number, color });
        assert_eq!(layers.assign(Some(Rgb(0x28, 0x19, 0x1a))), pen(1, BLACK));
        assert_eq!(
            layers.assign(Some(Rgb(0xf4, 0x34, 0x03))),
            pen(2, Rgb(200, 0, 0))
        );
        assert_eq!(
            layers.assign(Some(Rgb(0x30, 0x51, 0xcd))),
            pen(3, Rgb(0, 50, 200))
        );
        assert_eq!(layers.assign(Some(Rgb(0xfa, 0xfa, 0xfc))), None);
        assert_eq!(layers.assign(None), Some(LayerKey::Other));
    }

    #[test]
    fn without_palette_colors_are_exact() {
        let layers = ColorLayers {
            split: true,
            pens: vec![],
            skip: vec![Rgb(255, 255, 255)],
        };
        assert_eq!(
            layers.assign(Some(Rgb(1, 2, 3))),
            Some(LayerKey::Color(Rgb(1, 2, 3)))
        );
        assert_eq!(layers.assign(Some(Rgb(255, 255, 255))), None);
        // Near-white is only skipped with a palette, where "nearest" is meaningful.
        assert!(layers.assign(Some(Rgb(250, 250, 252))).is_some());
    }

    #[test]
    fn plot_order_is_light_to_dark_then_other() {
        let mut keys = vec![
            LayerKey::Other,
            LayerKey::Color(BLACK),
            LayerKey::Color(Rgb(255, 230, 0)),
            LayerKey::Color(Rgb(200, 0, 0)),
        ];
        keys.sort_by(LayerKey::plot_order);
        assert_eq!(
            keys,
            vec![
                LayerKey::Color(Rgb(255, 230, 0)),
                LayerKey::Color(Rgb(200, 0, 0)),
                LayerKey::Color(BLACK),
                LayerKey::Other
            ]
        );
    }
}
