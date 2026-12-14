//! Styles for every process, and the render entry points the desktop app and the CLI use.
//!
//! A [`Style`] is a black-and-white recipe ([`mono::Style`]: film, developer, development,
//! paper), a colour one ([`colour::Style`]: film stock, push, light, print stock) or a
//! pictorialist one ([`pictorial::Style`]: plate, soft-focus lens, hand-made print process,
//! paper, hand work). Each process keeps its own engine and settings; this layer only
//! dispatches. Serialised, a style carries `"process": "mono"`, `"colour"` or
//! `"pictorial"`; files written by BW Darkroom or Colour Darkroom have no tag and are read
//! with [`Style::from_json`].

pub mod colour;
pub mod mono;
pub mod pictorial;

use fd_core::{Plane, SceneImage};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Film compression of the highlights before the film (design 0003 C10), for either
/// process. Black and white ignores `colour_density`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompressionSpec {
    pub impact: f64,
    pub tonal_range: f64,
    pub white_point: f64,
    pub colour_density: f64,
}

impl Default for CompressionSpec {
    fn default() -> Self {
        let c = fd_core::Compression::default();
        Self {
            impact: c.impact,
            tonal_range: c.tonal_range,
            white_point: c.white_point,
            colour_density: c.colour_density,
        }
    }
}

impl CompressionSpec {
    pub fn compression(&self) -> fd_core::Compression {
        fd_core::Compression {
            impact: self.impact,
            tonal_range: self.tonal_range,
            white_point: self.white_point,
            colour_density: self.colour_density,
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Which photographic process a style uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Process {
    Mono,
    Colour,
    Pictorial,
}

impl Process {
    /// Every process, in the order the app's switch shows them.
    pub const ALL: [Process; 3] = [Process::Colour, Process::Mono, Process::Pictorial];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "Black and white",
            Self::Colour => "Colour",
            Self::Pictorial => "Pictorial",
        }
    }

    /// The tag styles of this process carry, and the name settings use.
    pub fn key(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Colour => "colour",
            Self::Pictorial => "pictorial",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }
}

#[derive(Debug, Error)]
pub enum StyleError {
    #[error(transparent)]
    Mono(#[from] mono::StyleError),
    #[error(transparent)]
    Colour(#[from] colour::StyleError),
    #[error(transparent)]
    Pictorial(#[from] pictorial::StyleError),
}

/// A complete recipe for one process.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "process", rename_all = "lowercase")]
pub enum Style {
    Mono(mono::Style),
    Colour(colour::Style),
    Pictorial(pictorial::Style),
}

impl From<pictorial::Style> for Style {
    fn from(s: pictorial::Style) -> Self {
        Self::Pictorial(s)
    }
}

impl From<mono::Style> for Style {
    fn from(s: mono::Style) -> Self {
        Self::Mono(s)
    }
}

impl From<colour::Style> for Style {
    fn from(s: colour::Style) -> Self {
        Self::Colour(s)
    }
}

impl Style {
    /// Read a style, tagged or not. Untagged styles come from BW Darkroom (they name a
    /// developer) or Colour Darkroom.
    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        let value: serde_json::Value = serde_json::from_str(json)?;
        Self::from_value(value)
    }

    /// [`Style::from_json`] for an already parsed value.
    pub fn from_value(value: serde_json::Value) -> serde_json::Result<Self> {
        if value.get("process").is_some() {
            return serde_json::from_value(value);
        }
        if value.get("developer").is_some() {
            serde_json::from_value(value).map(Self::Mono)
        } else {
            serde_json::from_value(value).map(Self::Colour)
        }
    }

    pub fn process(&self) -> Process {
        match self {
            Self::Mono(_) => Process::Mono,
            Self::Colour(_) => Process::Colour,
            Self::Pictorial(_) => Process::Pictorial,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Mono(s) => &s.name,
            Self::Colour(s) => &s.name,
            Self::Pictorial(s) => &s.name,
        }
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        match self {
            Self::Mono(s) => s.name = name.into(),
            Self::Colour(s) => s.name = name.into(),
            Self::Pictorial(s) => s.name = name.into(),
        }
    }

    /// Film stock id (the plate, for pictorial styles).
    pub fn film(&self) -> &str {
        match self {
            Self::Mono(s) => &s.film,
            Self::Colour(s) => &s.film,
            Self::Pictorial(s) => &s.plate,
        }
    }

    /// The film's (or plate's) display name.
    pub fn film_label(&self) -> String {
        match self {
            Self::Mono(s) => mono::film_label(&s.film),
            Self::Colour(s) => colour::film_label(&s.film),
            Self::Pictorial(s) => pictorial::plate_label(&s.plate),
        }
    }

    /// Width of film the image spans, in mm.
    pub fn frame_width_mm(&self) -> f64 {
        match self {
            Self::Mono(s) => s.frame_width_mm(),
            Self::Colour(s) => s.frame_width_mm(),
            Self::Pictorial(s) => s.frame_width_mm(),
        }
    }

    /// Whether the style can be rendered (known film, developer and print).
    pub fn is_available(&self) -> bool {
        match self {
            Self::Mono(s) => s.is_available(),
            Self::Colour(s) => s.film_stock().is_ok() && s.print_stock().is_ok(),
            Self::Pictorial(s) => s.is_available(),
        }
    }

    pub fn as_mono(&self) -> Option<&mono::Style> {
        match self {
            Self::Mono(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_colour(&self) -> Option<&colour::Style> {
        match self {
            Self::Colour(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_pictorial(&self) -> Option<&pictorial::Style> {
        match self {
            Self::Pictorial(s) => Some(s),
            _ => None,
        }
    }

    pub fn model_summary(&self) -> Result<ModelSummary, StyleError> {
        Ok(match self {
            Self::Mono(s) => ModelSummary::Mono(s.model_summary()?),
            Self::Colour(s) => ModelSummary::Colour(s.model_summary()?),
            Self::Pictorial(s) => ModelSummary::Pictorial(s.model_summary()?),
        })
    }
}

/// Display values describing a style's process, for export file names and labels.
#[derive(Clone, Debug, PartialEq)]
pub struct NameParts {
    pub film: String,
    /// Developer and dilution; for colour, the chemistry (C-41, ECN-2, E-6); for
    /// pictorial, the print process.
    pub developer: String,
    /// Exposure index the film was developed for (box speed × push); a plate's rough speed.
    pub ei: f64,
    /// Paper (black and white, pictorial), print stock or scan, or "slide".
    pub print: String,
    /// What an edited style is called in file names: its film and process.
    pub edited: String,
}

impl Style {
    pub fn name_parts(&self) -> NameParts {
        match self {
            Self::Mono(s) => {
                let film = mono::film_label(&s.film);
                let developer = mono::developer_label(&s.developer);
                let ei = s.exposure_index;
                NameParts {
                    edited: format!("{film} {developer} EI{ei:.0}"),
                    print: mono::paper_label(&s.print.paper).to_string(),
                    film,
                    developer,
                    ei,
                }
            }
            Self::Colour(s) => {
                let film = colour::film_label(&s.film);
                let stock = s.film_stock().ok();
                let slide = stock
                    .as_ref()
                    .is_some_and(|f| f.kind == colour::FilmKind::Reversal);
                let developer = if slide {
                    "E-6"
                } else if s.film.starts_with("vision3") {
                    "ECN-2"
                } else {
                    "C-41"
                };
                let ei = stock.map_or(0.0, |f| (f.iso * 2f64.powf(s.push)).round());
                let print = if slide {
                    "slide".to_string()
                } else {
                    colour::print_label(&s.print)
                };
                NameParts {
                    edited: format!("{film} {print}"),
                    film,
                    developer: developer.to_string(),
                    ei,
                    print,
                }
            }
            Self::Pictorial(s) => {
                let process = pictorial::process_label(&s.print);
                NameParts {
                    edited: format!("{process} {}", pictorial::paper_label(&s.paper)),
                    film: pictorial::plate_label(&s.plate),
                    ei: s.plate_spec().map_or(0.0, |p| p.ei),
                    print: pictorial::paper_label(&s.paper),
                    developer: process,
                }
            }
        }
    }
}

/// What the Develop panel shows about the model, per process.
pub enum ModelSummary {
    Mono(mono::ModelSummary),
    Colour(colour::ModelSummary),
    Pictorial(pictorial::ModelSummary),
}

impl ModelSummary {
    pub fn film_name(&self) -> &str {
        match self {
            Self::Mono(m) => &m.film_name,
            Self::Colour(m) => m.film_name,
            Self::Pictorial(m) => &m.plate_name,
        }
    }

    pub fn calibration_label(&self) -> &'static str {
        match self {
            Self::Mono(m) => m.calibration_level.label(),
            Self::Colour(m) => m.level.label(),
            Self::Pictorial(m) => m.level.label(),
        }
    }

    pub fn as_mono(&self) -> Option<&mono::ModelSummary> {
        match self {
            Self::Mono(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_colour(&self) -> Option<&colour::ModelSummary> {
        match self {
            Self::Colour(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_pictorial(&self) -> Option<&pictorial::ModelSummary> {
        match self {
            Self::Pictorial(m) => Some(m),
            _ => None,
        }
    }
}

/// A rendered image: a black-and-white print, a colour print or slide, or a pictorial print.
pub enum Rendered {
    Mono(mono::Rendered),
    Colour(colour::Rendered),
    Pictorial(pictorial::Rendered),
}

/// Display-linear output, 1.0 = paper (or screen) white.
pub enum Output {
    Grey(Plane),
    Rgb([Plane; 3]),
}

impl Rendered {
    /// The print, dropping the negative.
    pub fn into_output(self) -> Output {
        match self {
            Self::Mono(r) => Output::Grey(r.print),
            Self::Colour(r) => Output::Rgb(r.image),
            Self::Pictorial(r) => Output::Rgb(r.image),
        }
    }

    /// Warnings from development (mono only).
    pub fn warnings(&self) -> Vec<String> {
        match self {
            Self::Mono(r) => r.negative.warnings.clone(),
            Self::Colour(_) | Self::Pictorial(_) => Vec::new(),
        }
    }
}

/// Render a whole frame. `frame_width_mm` is the width of film the image spans.
pub fn render(
    scene: &SceneImage,
    style: &Style,
    frame_width_mm: f64,
) -> Result<Rendered, StyleError> {
    Ok(match style {
        Style::Mono(s) => Rendered::Mono(mono::render(scene, s, frame_width_mm)?),
        Style::Colour(s) => Rendered::Colour(colour::render(scene, s, frame_width_mm)?),
        Style::Pictorial(s) => Rendered::Pictorial(pictorial::render(scene, s, frame_width_mm)?),
    })
}

/// Render a crop whose top-left pixel sits at `origin` in a frame of `frame` pixels (at
/// the crop's resolution), spanning `crop_width_mm` of film, so a 1:1 detail view has
/// exactly the export's grain.
pub fn render_region(
    scene: &SceneImage,
    style: &Style,
    crop_width_mm: f64,
    origin: [u32; 2],
    frame: [usize; 2],
) -> Result<Rendered, StyleError> {
    Ok(match style {
        Style::Mono(s) => Rendered::Mono(mono::render_region(scene, s, crop_width_mm, origin)?),
        Style::Colour(s) => Rendered::Colour(colour::render_region(
            scene,
            s,
            crop_width_mm,
            origin,
            frame,
        )?),
        Style::Pictorial(s) => Rendered::Pictorial(pictorial::render_region(
            scene,
            s,
            crop_width_mm,
            origin,
            frame,
        )?),
    })
}

/// Everything needed to reproduce an export, written next to it as JSON.
#[derive(Serialize)]
pub struct ExportRecord<'a> {
    pub engine_version: &'static str,
    pub source: String,
    pub style: &'a Style,
    /// Development time actually used, minutes (black and white).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved_time_min: Option<f64>,
    pub frame_width_mm: f64,
    pub calibration_level: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    pub note: &'static str,
    /// Per-image adjustments made before the film (raw exposure, white balance, …).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_adjustments: Option<serde_json::Value>,
    /// Camera and capture settings, for raw sources.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
}

impl<'a> ExportRecord<'a> {
    pub fn new(source: String, style: &'a Style, frame_width_mm: f64, rendered: &Rendered) -> Self {
        let calibration_level = style
            .model_summary()
            .map(|m| m.calibration_label())
            .unwrap_or("unknown");
        let (resolved_time_min, note) = match style {
            Style::Mono(s) => (
                Some(s.processing().time_min),
                "Film and developer parameters are emulations of published data or illustrative, \
                 not measurements of the named products.",
            ),
            Style::Colour(_) => (
                None,
                "Film and print stock parameters are illustrative, not fitted to manufacturer data.",
            ),
            Style::Pictorial(_) => (
                None,
                "Plate, print process and paper parameters are illustrative interpretations of \
                 historical processes, not measurements.",
            ),
        };
        Self {
            engine_version: env!("CARGO_PKG_VERSION"),
            source,
            style,
            resolved_time_min,
            frame_width_mm,
            calibration_level,
            warnings: rendered.warnings(),
            note,
            image_adjustments: None,
            camera: None,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("record is serialisable")
    }
}

/// Every built-in style: black and white first, then colour, then pictorial.
pub fn builtin_styles() -> Vec<Style> {
    mono::builtin_styles()
        .into_iter()
        .map(Style::Mono)
        .chain(colour::builtin_styles().into_iter().map(Style::Colour))
        .chain(
            pictorial::builtin_styles()
                .into_iter()
                .map(Style::Pictorial),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_names_are_unique_across_processes() {
        let styles = builtin_styles();
        let mut names: Vec<&str> = styles.iter().map(Style::name).collect();
        names.sort_unstable();
        let n = names.len();
        names.dedup();
        assert_eq!(names.len(), n, "duplicate built-in style names");
        assert!(styles.iter().any(|s| s.process() == Process::Mono));
        assert!(styles.iter().any(|s| s.process() == Process::Colour));
        assert!(styles.iter().any(|s| s.process() == Process::Pictorial));
    }

    #[test]
    fn styles_round_trip_with_their_process() {
        for style in builtin_styles() {
            let json = serde_json::to_string(&style).unwrap();
            let tag = format!("\"process\":\"{}\"", style.process().key());
            assert!(json.contains(&tag), "{json}");
            assert_eq!(Style::from_json(&json).unwrap(), style);
        }
    }

    #[test]
    fn reads_untagged_styles_from_the_single_process_apps() {
        let bw = serde_json::to_string(&mono::builtin_styles()[0]).unwrap();
        assert!(!bw.contains("process"));
        assert_eq!(Style::from_json(&bw).unwrap().process(), Process::Mono);
        let colour = serde_json::to_string(&colour::builtin_styles()[0]).unwrap();
        assert!(!colour.contains("process"));
        assert_eq!(
            Style::from_json(&colour).unwrap().process(),
            Process::Colour
        );
    }

    #[test]
    fn name_parts_describe_each_process() {
        let mono = Style::Mono(mono::builtin_styles().remove(0)).name_parts();
        assert!(mono.edited.contains("EI"), "{mono:?}");
        assert!(!mono.print.is_empty());
        let colour = builtin_styles()
            .into_iter()
            .find(|s| s.film() == "portra-400")
            .unwrap()
            .name_parts();
        assert_eq!((colour.developer.as_str(), colour.ei), ("C-41", 400.0));
        let slide = builtin_styles()
            .into_iter()
            .find(|s| s.film() == "velvia-50")
            .unwrap()
            .name_parts();
        assert_eq!(
            (slide.developer.as_str(), slide.print.as_str()),
            ("E-6", "slide")
        );
    }

    #[test]
    fn compression_recovers_black_and_white_highlights_and_keeps_grey() {
        // Mid-grey on the left half, a highlight 4½ stops brighter on the right.
        let plane = Plane::from_fn(64, 32, |x, _| if x < 32 { 0.18 } else { 4.0 }).unwrap();
        let scene = SceneImage::Rgb {
            r: plane.clone(),
            g: plane.clone(),
            b: plane,
        };
        let print = |impact: f64| {
            let mut s = mono::builtin_styles().remove(0);
            s.compression.impact = impact;
            // Knee 2½ stops above grey, so grey itself is clear of the soft knee.
            s.compression.tonal_range = 20.0;
            let Output::Grey(p) = render(&scene, &Style::Mono(s), 36.0).unwrap().into_output()
            else {
                unreachable!()
            };
            let mean = |x0: usize| {
                (x0 + 8..x0 + 24)
                    .flat_map(|x| (8..24).map(move |y| (x, y)))
                    .map(|(x, y)| f64::from(p.get(x, y)))
                    .sum::<f64>()
                    / 256.0
            };
            (mean(0), mean(32))
        };
        let (grey, white) = print(0.0);
        let (grey_c, white_c) = print(80.0);
        assert!(
            (grey_c / grey - 1.0).abs() < 0.03,
            "grey {grey} -> {grey_c}"
        );
        assert!(white_c < white * 0.97, "highlight {white} -> {white_c}");
    }

    #[test]
    fn renders_every_process() {
        let scene = SceneImage::Rgb {
            r: Plane::filled(64, 48, 0.18).unwrap(),
            g: Plane::filled(64, 48, 0.18).unwrap(),
            b: Plane::filled(64, 48, 0.18).unwrap(),
        };
        for style in [
            Style::Mono(mono::builtin_styles().remove(0)),
            Style::Colour(colour::builtin_styles().remove(0)),
            Style::Pictorial(pictorial::builtin_styles().remove(0)),
        ] {
            let out = render(&scene, &style, 36.0).unwrap().into_output();
            match (style.process(), out) {
                (Process::Mono, Output::Grey(p)) => assert_eq!(p.width(), 64),
                (Process::Colour | Process::Pictorial, Output::Rgb(rgb)) => {
                    assert_eq!(rgb[0].height(), 48)
                }
                _ => panic!("wrong output kind"),
            }
        }
    }
}
