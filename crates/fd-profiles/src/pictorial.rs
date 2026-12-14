//! Pictorialist styles: a plate, a soft-focus lens, a negative made for the print, a
//! hand-made print process on a chosen paper, and hand work in the darkroom (design 0005).

use fd_core::{CalibrationLevel, FilmGeometry, GeometryError, SceneImage};
use pictorial_print::{HandWork, Lens, Print, Region, Settings};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use pictorial_print::{
    ImageColour, PAPERS, PLATES, PROCESSES, Paper, Plate, PrintProcess, Rendered, Working,
};

#[derive(Debug, Error)]
pub enum StyleError {
    #[error("unknown plate {0:?}")]
    UnknownPlate(String),
    #[error("unknown print process {0:?}")]
    UnknownProcess(String),
    #[error("unknown paper {0:?}")]
    UnknownPaper(String),
    #[error(transparent)]
    Geometry(#[from] GeometryError),
}

/// The soft-focus lens.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LensSpec {
    /// Share of the light in the glow, 0–1.
    pub softness: f64,
    /// Glow spread as a share of the frame width.
    pub halo: f64,
}

impl Default for LensSpec {
    fn default() -> Self {
        let l = Lens::default();
        Self {
            softness: l.softness,
            halo: l.halo,
        }
    }
}

/// Hand work in the darkroom.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandSpec {
    /// Edge burning, stops.
    pub burn: f64,
    /// Print diffusion, 0–1, and its spread as a share of the frame width.
    pub diffusion: f64,
    pub diffusion_size: f64,
    /// Hand-coated border width, share of the frame width (0 = none).
    pub border: f64,
    /// Multiplier on the process's unevenness.
    pub unevenness: f64,
}

impl Default for HandSpec {
    fn default() -> Self {
        let h = HandWork::default();
        Self {
            burn: h.burn,
            diffusion: h.diffusion,
            diffusion_size: h.diffusion_size,
            border: h.border,
            unevenness: h.unevenness,
        }
    }
}

impl HandSpec {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    fn work(&self) -> HandWork {
        HandWork {
            burn: self.burn,
            diffusion: self.diffusion,
            diffusion_size: self.diffusion_size,
            border: self.border,
            unevenness: self.unevenness,
        }
    }
}

/// A complete plate → negative → hand-made print recipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub name: String,
    /// Plate id (its colour sensitivity).
    pub plate: String,
    /// Print process id. (Not `process`: that is the style's own tag.)
    pub print: String,
    /// Image colour id within the process (empty: the process's own).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub colour: String,
    /// How the print was developed and worked by hand (empty: the process's own).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub working: String,
    pub paper: String,
    /// Camera exposure compensation, stops.
    #[serde(default)]
    pub ev_compensation: f64,
    #[serde(default)]
    pub lens: LensSpec,
    /// Multiplier on the negative's contrast (1 = made for the process).
    #[serde(default = "one")]
    pub negative_contrast: f64,
    /// Print exposure relative to the timed print, stops (+ is darker).
    #[serde(default)]
    pub print_exposure: f64,
    /// Gum coats (0 = the process's own).
    #[serde(default)]
    pub coats: u8,
    /// Multiplier on the paper's texture.
    #[serde(default = "one")]
    pub texture: f64,
    #[serde(default, skip_serializing_if = "HandSpec::is_default")]
    pub hand: HandSpec,
    #[serde(default = "one_u64")]
    pub seed: u64,
    /// Plate width in mm (contact printed, so also the print's width).
    #[serde(default = "default_format")]
    pub format_mm: f64,
}

fn one() -> f64 {
    1.0
}

fn one_u64() -> u64 {
    1
}

fn default_format() -> f64 {
    203.0
}

/// What the Develop panel shows about the model.
pub struct ModelSummary {
    pub plate_name: String,
    pub process_name: &'static str,
    pub paper_name: &'static str,
    pub colour_name: &'static str,
    pub working_name: &'static str,
    pub level: CalibrationLevel,
    /// Density range of the negative (zone I to VIII) and the exposure scale it is made for.
    pub negative_range: f64,
    pub print_range: f64,
    pub coats: u8,
    /// Print density (green) against scene stops from metered grey.
    pub curve: Vec<(f64, f64)>,
    /// Untextured print colours from deep shadow to highlight (display-linear), for swatches.
    pub swatches: Vec<[f64; 3]>,
}

impl Style {
    pub fn frame_width_mm(&self) -> f64 {
        self.format_mm
    }

    pub fn plate_spec(&self) -> Result<Plate, StyleError> {
        pictorial_print::plate(&self.plate)
            .ok_or_else(|| StyleError::UnknownPlate(self.plate.clone()))
    }

    pub fn process_spec(&self) -> Result<PrintProcess, StyleError> {
        pictorial_print::process(&self.print)
            .ok_or_else(|| StyleError::UnknownProcess(self.print.clone()))
    }

    pub fn paper_spec(&self) -> Result<Paper, StyleError> {
        pictorial_print::paper(&self.paper)
            .ok_or_else(|| StyleError::UnknownPaper(self.paper.clone()))
    }

    pub fn is_available(&self) -> bool {
        self.plate_spec().is_ok() && self.process_spec().is_ok() && self.paper_spec().is_ok()
    }

    /// Change the process, moving to its own paper, colour and coats.
    pub fn set_process(&mut self, id: &str) {
        if let Some(p) = pictorial_print::process(id) {
            self.print = p.id.to_string();
            self.paper = p.default_paper.to_string();
            self.colour.clear();
            self.working.clear();
            self.coats = 0;
        }
    }

    fn settings(&self, geometry: FilmGeometry, region: Option<Region>) -> Settings {
        Settings {
            seed: self.seed,
            geometry,
            ev_compensation: self.ev_compensation,
            lens: Lens {
                softness: self.lens.softness,
                halo: self.lens.halo,
            },
            negative_contrast: self.negative_contrast,
            print_exposure: self.print_exposure,
            coats: self.coats,
            texture: self.texture,
            hand: self.hand.work(),
            region,
        }
    }

    fn print_for(&self, settings: &Settings) -> Result<Print, StyleError> {
        let process = self.process_spec()?;
        Ok(Print::new(
            process,
            process.colour(&self.colour),
            process.working(&self.working),
            self.paper_spec()?,
            self.plate_spec()?,
            settings,
        ))
    }

    pub fn model_summary(&self) -> Result<ModelSummary, StyleError> {
        let geometry = FilmGeometry::from_frame_width(self.format_mm.max(1.0), 1000, 800)?;
        let print = self.print_for(&self.settings(geometry, None))?;
        let swatches = (0..9)
            .map(|i| print.colour_at((-4.0 + i as f64) * std::f64::consts::LOG10_2))
            .collect();
        Ok(ModelSummary {
            plate_name: print.plate.name.to_string(),
            process_name: print.process.name,
            paper_name: print.paper.name,
            colour_name: print.colour.name,
            working_name: print.working.name,
            level: print.process.level,
            negative_range: print.negative_range(),
            print_range: print.print_range(),
            coats: print.coats,
            curve: print.tone_curve(-6.0, 5.0, 111),
            swatches,
        })
    }
}

/// Render a whole frame. `frame_width_mm` is the width of plate the image spans.
pub fn render(
    scene: &SceneImage,
    style: &Style,
    frame_width_mm: f64,
) -> Result<Rendered, StyleError> {
    let (w, h) = scene.dimensions();
    let geometry = FilmGeometry::from_frame_width(frame_width_mm, w, h)?;
    let settings = style.settings(geometry, None);
    Ok(pictorial_print::render(
        scene,
        &style.print_for(&settings)?,
        &settings,
    ))
}

/// Render a crop whose top-left pixel sits at `origin` in a frame of `frame` pixels (at
/// the crop's resolution), spanning `crop_width_mm`. Textures, edge burning and the
/// coated border are the frame's; the lens glow and diffusion see only the crop.
pub fn render_region(
    scene: &SceneImage,
    style: &Style,
    crop_width_mm: f64,
    origin: [u32; 2],
    frame: [usize; 2],
) -> Result<Rendered, StyleError> {
    let (w, h) = scene.dimensions();
    let geometry = FilmGeometry::from_frame_width(crop_width_mm, w, h)?;
    let settings = style.settings(geometry, Some(Region { origin, frame }));
    Ok(pictorial_print::render(
        scene,
        &style.print_for(&settings)?,
        &settings,
    ))
}

pub fn plate_label(id: &str) -> String {
    pictorial_print::plate(id).map_or_else(|| id.to_string(), |p| p.name.to_string())
}

pub fn process_label(id: &str) -> String {
    pictorial_print::process(id).map_or_else(|| id.to_string(), |p| p.name.to_string())
}

pub fn paper_label(id: &str) -> String {
    pictorial_print::paper(id).map_or_else(|| id.to_string(), |p| p.name.to_string())
}

fn base(name: &str, print: &str) -> Style {
    let process = pictorial_print::process(print).expect("built-in process");
    Style {
        name: name.into(),
        plate: "orthochromatic".into(),
        print: print.into(),
        colour: String::new(),
        working: String::new(),
        paper: process.default_paper.into(),
        ev_compensation: 0.0,
        lens: LensSpec::default(),
        negative_contrast: 1.0,
        print_exposure: 0.0,
        coats: 0,
        texture: 1.0,
        hand: HandSpec::default(),
        seed: 1,
        format_mm: 203.0,
    }
}

/// The shipped styles: each process on its own paper, then "inspired by" interpretations
/// of Pictorialist photographers (docs/research/pictorialist-presets.md).
pub fn builtin_styles() -> Vec<Style> {
    let mut styles: Vec<Style> = [
        ("Platinum", "platinum"),
        ("Palladium", "palladium"),
        ("Salt print", "salt"),
        ("Cyanotype", "cyanotype"),
        ("Van Dyke brown", "vandyke"),
        ("Gum bichromate · three coats", "gum"),
        ("Gum over platinum", "gum-platinum"),
        ("Carbon", "carbon"),
        ("Bromoil", "bromoil"),
        ("Photogravure", "gravure"),
    ]
    .into_iter()
    .map(|(name, id)| base(name, id))
    .collect();

    let mut soft = base("Platinum · soft-focus lens", "platinum");
    soft.lens = LensSpec {
        softness: 0.45,
        halo: 0.008,
    };
    styles.insert(1, soft);

    let mut cyan = base("Cyanotype · brushed border", "cyanotype");
    cyan.hand.border = 0.05;
    styles.insert(5, cyan);

    // Photographers: interpretations of the look, not their materials (see the research
    // note for what is documented and what is guesswork).
    let mut steichen = base("Inspired by Edward Steichen", "gum-platinum");
    steichen.lens = LensSpec {
        softness: 0.55,
        halo: 0.012,
    };
    steichen.colour = "prussian".into();
    steichen.print_exposure = 0.3;
    steichen.hand.burn = 1.0;
    steichen.hand.diffusion = 0.2;
    // Recorded as brushing during processing over a platinum base.
    steichen.working = "brushed".into();
    styles.push(steichen);

    let mut kasebier = base("Inspired by Gertrude Käsebier", "platinum");
    kasebier.colour = "warm".into();
    kasebier.lens = LensSpec {
        softness: 0.35,
        halo: 0.007,
    };
    kasebier.hand.burn = 0.6;
    styles.push(kasebier);

    let mut white = base("Inspired by Clarence H. White", "platinum");
    white.negative_contrast = 0.85;
    white.print_exposure = -0.3;
    white.lens = LensSpec {
        softness: 0.25,
        halo: 0.006,
    };
    styles.push(white);

    let mut demachy = base("Inspired by Robert Demachy", "gum");
    demachy.lens = LensSpec {
        softness: 0.3,
        halo: 0.01,
    };
    demachy.hand = HandSpec {
        burn: 1.2,
        border: 0.06,
        unevenness: 1.2,
        ..HandSpec::default()
    };
    styles.push(demachy);

    let mut kuhn = base("Inspired by Heinrich Kühn", "gum");
    kuhn.coats = 4;
    kuhn.colour = "umber".into();
    kuhn.lens = LensSpec {
        softness: 0.5,
        halo: 0.01,
    };
    kuhn.hand.diffusion = 0.15;
    styles.push(kuhn);

    let mut emerson = base("Inspired by Peter Henry Emerson", "platinum");
    emerson.colour = "neutral".into();
    emerson.lens = LensSpec {
        softness: 0.15,
        halo: 0.004,
    };
    emerson.negative_contrast = 0.9;
    styles.push(emerson);

    // Recorded as the master of the unmanipulated platinum print: sharp, tray developed,
    // no hand work.
    let mut evans = base("Inspired by Frederick H. Evans", "platinum");
    evans.colour = "neutral".into();
    evans.working = "tray".into();
    styles.push(evans);

    // Keiley developed the glycerine method with Stieglitz (Camera Notes, April 1900).
    let mut keiley = base("Inspired by Joseph T. Keiley", "platinum");
    keiley.working = "glycerine".into();
    keiley.colour = "warm".into();
    keiley.lens = LensSpec {
        softness: 0.3,
        halo: 0.008,
    };
    keiley.print_exposure = 0.2;
    styles.push(keiley);

    styles
}

#[cfg(test)]
mod tests {
    use super::*;
    use fd_core::Plane;

    #[test]
    fn builtins_resolve_and_have_unique_names() {
        let styles = builtin_styles();
        for (i, s) in styles.iter().enumerate() {
            assert!(s.model_summary().is_ok(), "{}", s.name);
            assert!(
                styles[i + 1..].iter().all(|o| o.name != s.name),
                "{}",
                s.name
            );
        }
    }

    #[test]
    fn styles_round_trip_and_minimal_files_get_defaults() {
        let mut s = builtin_styles().remove(0);
        s.hand.border = 0.04;
        s.lens.softness = 0.3;
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Style>(&json).unwrap(), s);
        let minimal: Style = serde_json::from_str(
            r#"{"name":"x","plate":"orthochromatic","print":"platinum","paper":"rag"}"#,
        )
        .unwrap();
        assert_eq!(minimal.format_mm, 203.0);
        assert_eq!(minimal.negative_contrast, 1.0);
        assert!(minimal.hand.is_default());
        assert!(minimal.colour.is_empty());
    }

    #[test]
    fn changing_process_takes_its_paper_and_colour() {
        let mut s = builtin_styles().remove(0);
        s.colour = "warm".into();
        s.working = "glycerine".into();
        s.set_process("gum");
        assert_eq!(
            (s.paper.as_str(), s.colour.as_str(), s.working.as_str()),
            ("watercolour-rough", "", "")
        );
        s.set_process("nonsense");
        assert_eq!(s.print, "gum");
    }

    #[test]
    fn renders_in_colour() {
        let scene = SceneImage::Mono {
            y: Plane::filled(40, 30, 0.18).unwrap(),
        };
        let style = builtin_styles()
            .into_iter()
            .find(|s| s.print == "cyanotype")
            .unwrap();
        let out = render(&scene, &style, 203.0).unwrap();
        let (r, b) = (out.image[0].get(20, 15), out.image[2].get(20, 15));
        assert!(b > r, "cyanotype grey should be blue: r {r} b {b}");
    }
}
