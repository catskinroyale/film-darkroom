//! The Image section: per-image adjustments made before the film.
//! Scene-referred only (exposure, white balance, highlight handling, rotation): tone
//! and colour rendering are left to the film and print.

use eframe::egui;
use fd_raw::{Highlights, RawAdjust, WhiteBalance};

use crate::source::Source;
use crate::widgets::{self, Segment, SliderSpec, inset};

mod help {
    pub const EXPOSURE: &str = "Brightens or darkens the scene before it reaches the film, in stops.\nUse it to correct the camera's exposure; film exposure and push are set in the process sections.";
    pub const CONTRAST: &str = "Scene contrast before the film, around mid-grey, like changing the lighting ratio.\nThe film and print still shape the result; choose a paper grade or print stock for print contrast.";
    pub const DEFRINGE: &str = "Removes coloured fringes (yellow, blue, purple or green) along bright, high-contrast edges,\nfrom the lens's chromatic aberration. Brightness is kept; only colour at strong edges is neutralised.";
    pub const TONE: &str = "Scene brightness by range, before the film, like lighting or reflectors: the film and print still\nshape the result. A global curve in stops from mid-grey, which stays put.";
    pub const TONE_HIGHLIGHTS: &str = "Brightens or darkens the bright tones (about 0–5 stops over mid-grey) by up to 1½ stops.\nNegative pulls back bright skies and lit surfaces.";
    pub const TONE_SHADOWS: &str = "Brightens or darkens the dark tones (about 0–5 stops under mid-grey) by up to 1½ stops.\nPositive opens up shadow detail.";
    pub const TONE_WHITES: &str =
        "Moves the brightest tones (from 1½ stops over mid-grey, fully above 4) by up to a stop.";
    pub const TONE_BLACKS: &str =
        "Moves the darkest tones (from 3½ stops under mid-grey, fully below 6) by up to a stop.";
    pub const AUTO_EXPOSURE: &str =
        "Set exposure like an averaging meter: the scene's average brightness becomes mid-grey.";
    pub const WB: &str = "Which light counts as neutral. Colour film is treated as balanced (or filtered) for it;\nblack-and-white film turns colours into greys, so it changes which tones come out lighter or darker.\nTo see tungsten film's blue cast in daylight, choose Daylight here with a T film.";
    pub const TEMP: &str = "Colour temperature of the light in kelvin: lower for warm tungsten light, higher for shade.";
    pub const TEMP_TINT: &str = "Your own colour temperature and tint, instead of a preset.";
    pub const TINT: &str =
        "Green–magenta balance of the light; corrects fluorescent and mixed lighting.";
    pub const HIGHLIGHTS: &str = "What to do where the sensor clipped.";
    pub const RECONSTRUCT: &str =
        "Rebuild partly clipped highlights from the colour channels that still hold detail.";
    pub const CLIP: &str = "Render clipped areas as neutral white, with no reconstruction.";
    pub const ROTATE_LEFT: &str = "Rotate the image 90° anticlockwise.";
    pub const ROTATE_RIGHT: &str = "Rotate the image 90° clockwise.";
    pub const RESET: &str = "Back to the camera's settings: no exposure change, as-shot white balance, no extra rotation.";
    pub const RENDERED: &str = "This is an already-processed image, so white balance and highlight recovery need a raw file.";
}

fn wb_help(wb: &WhiteBalance) -> &'static str {
    match wb {
        WhiteBalance::AsShot => "The white balance the camera recorded.",
        WhiteBalance::Auto => "Estimated from the image, assuming the scene averages to grey.",
        WhiteBalance::Daylight => "Direct sunlight, about 5500 K.",
        WhiteBalance::Cloudy => "Overcast daylight, about 6500 K.",
        WhiteBalance::Shade => "Open shade lit by blue sky, about 7500 K.",
        WhiteBalance::Tungsten => "Household incandescent light, about 2850 K.",
        WhiteBalance::Fluorescent => {
            "Cool-white fluorescent tubes, about 3800 K with a green cast."
        }
        WhiteBalance::Flash => "Electronic flash, about 5500 K.",
        WhiteBalance::Custom { .. } => "Your own temperature and tint.",
    }
}

/// The capture line for the panel's top (camera and exposure, or "Rendered image") and
/// its hover text, plus any warning about the camera's colour data.
pub fn capture_summary(source: &Source) -> (String, String, Option<&'static str>) {
    match source.capture() {
        Some(info) => {
            let mut line = info.summary();
            if info.monochrome {
                line.push_str(" · monochrome sensor");
            }
            let mut hover = format!("Raw file, {} × {} px", info.width, info.height);
            if info.spectral_matrix {
                hover.push_str(
                    "\nColour from this camera's measured spectral sensitivities \
                     (rawtoaces-data, Academy Software Foundation).",
                );
            }
            let warning = info.matrix_is_fallback.then_some(
                "No colour data for this camera: colours, and their grey values, are approximate.",
            );
            (line, hover, warning)
        }
        None => (
            "Rendered image (TIFF/JPEG/PNG)".into(),
            help::RENDERED.into(),
            None,
        ),
    }
}

const EXPOSURE: SliderSpec = SliderSpec {
    id: "image.exposure",
    label: "Exposure",
    help: help::EXPOSURE,
    min: -4.0,
    max: 4.0,
    default: 0.0,
    step: 0.05,
    decimals: 2,
    suffix: " EV",
    signed: true,
    log: false,
};

const DEFRINGE: SliderSpec = SliderSpec {
    id: "image.defringe",
    label: "Defringe",
    help: help::DEFRINGE,
    min: 0.0,
    max: 100.0,
    default: 0.0,
    step: 1.0,
    decimals: 0,
    suffix: "",
    signed: false,
    log: false,
};

const CONTRAST: SliderSpec = SliderSpec {
    id: "image.contrast",
    label: "Contrast",
    help: help::CONTRAST,
    min: -100.0,
    max: 100.0,
    default: 0.0,
    step: 1.0,
    decimals: 0,
    suffix: "",
    signed: true,
    log: false,
};

/// A −100…+100 tone control.
const fn tone(id: &'static str, label: &'static str, help: &'static str) -> SliderSpec<'static> {
    SliderSpec {
        id,
        label,
        help,
        min: -100.0,
        max: 100.0,
        default: 0.0,
        step: 1.0,
        decimals: 0,
        suffix: "",
        signed: true,
        log: false,
    }
}

const TONE_HIGHLIGHTS: SliderSpec =
    tone("image.tone_highlights", "Highlights", help::TONE_HIGHLIGHTS);
const TONE_SHADOWS: SliderSpec = tone("image.tone_shadows", "Shadows", help::TONE_SHADOWS);
const TONE_WHITES: SliderSpec = tone("image.tone_whites", "Whites", help::TONE_WHITES);
const TONE_BLACKS: SliderSpec = tone("image.tone_blacks", "Blacks", help::TONE_BLACKS);

const TEMP: SliderSpec = SliderSpec {
    id: "image.temp",
    label: "Temperature",
    help: help::TEMP,
    min: 2000.0,
    max: 12000.0,
    default: 5500.0,
    step: 10.0,
    decimals: 0,
    suffix: " K",
    signed: false,
    log: true,
};

const TINT: SliderSpec = SliderSpec {
    id: "image.tint",
    label: "Tint",
    help: help::TINT,
    min: -100.0,
    max: 100.0,
    default: 0.0,
    step: 1.0,
    decimals: 0,
    suffix: "",
    signed: true,
    log: false,
};

/// The Image section's content. Returns true when `adjust` changed.
pub fn show(
    ui: &mut egui::Ui,
    adjust: &mut RawAdjust,
    source: Option<&Source>,
    info: bool,
) -> bool {
    let before = *adjust;
    let Some(source) = source else {
        widgets::note(ui, "No image open", "");
        return false;
    };
    if info {
        info_pane(ui, adjust, source);
    }

    inset(ui, |ui| {
        ui.horizontal(|ui| {
            if widgets::text_button(ui, "Auto", false, true)
                .on_hover_text(help::AUTO_EXPOSURE)
                .clicked()
            {
                adjust.exposure_ev = auto_exposure(source, adjust);
            }
            if widgets::text_button(ui, "Rotate ←", false, true)
                .on_hover_text(help::ROTATE_LEFT)
                .clicked()
            {
                adjust.rotation = (adjust.rotation + 3) % 4;
            }
            if widgets::text_button(ui, "Rotate →", false, true)
                .on_hover_text(help::ROTATE_RIGHT)
                .clicked()
            {
                adjust.rotation = (adjust.rotation + 1) % 4;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::text_button(ui, "Reset", false, *adjust != RawAdjust::default())
                    .on_hover_text(help::RESET)
                    .clicked()
                {
                    *adjust = RawAdjust::default();
                }
            });
        });
    });
    ui.add_space(4.0);
    widgets::controls(
        ui,
        &mut [
            (&EXPOSURE, &mut adjust.exposure_ev, true),
            (&CONTRAST, &mut adjust.contrast, true),
            (&DEFRINGE, &mut adjust.defringe, true),
        ],
        3,
    );
    widgets::subsection(ui, "Tone", help::TONE, |ui| {
        let t = &mut adjust.tone;
        widgets::controls(
            ui,
            &mut [
                (&TONE_HIGHLIGHTS, &mut t.highlights, true),
                (&TONE_SHADOWS, &mut t.shadows, true),
                (&TONE_WHITES, &mut t.whites, true),
                (&TONE_BLACKS, &mut t.blacks, true),
            ],
            4,
        );
    });

    let raw = source.raw();
    let colour = raw.is_some_and(|p| !p.info.monochrome);
    widgets::subtitle(ui, "White balance", help::WB);
    let Some(photo) = raw.filter(|_| colour) else {
        let why = if raw.is_some() {
            "Monochrome sensor: there is no colour to balance."
        } else {
            help::RENDERED
        };
        widgets::note(ui, why, "");
        return *adjust != before;
    };
    let presets: Vec<Segment> = WhiteBalance::PRESETS
        .iter()
        .map(|wb| Segment {
            label: wb.label(),
            selected: adjust.white_balance == *wb,
            enabled: true,
            help: wb_help(wb),
        })
        .collect();
    if let Some(i) = widgets::choice(ui, &presets, 3) {
        adjust.white_balance = WhiteBalance::PRESETS[i];
    }
    widgets::subsection(ui, "Temperature & tint", help::TEMP_TINT, |ui| {
        temperature_and_highlights(ui, adjust, photo)
    });

    *adjust != before
}

/// Your own temperature and tint, then how clipped highlights are handled.
fn temperature_and_highlights(ui: &mut egui::Ui, adjust: &mut RawAdjust, photo: &fd_raw::RawPhoto) {
    let (shown_temp, shown_tint) = photo.temp_tint_for(adjust.white_balance);
    let (mut temp, mut tint) = (shown_temp, shown_tint);
    let changed = widgets::controls(
        ui,
        &mut [(&TEMP, &mut temp, true), (&TINT, &mut tint, true)],
        2,
    );
    // Only a real move counts: drawing must never turn "As shot" into Custom.
    let moved = (temp - shown_temp).abs() > 0.5 || (tint - shown_tint).abs() > 0.5;
    if changed && moved {
        adjust.white_balance = WhiteBalance::Custom {
            temp: temp.round(),
            tint: tint.round(),
        };
    }
    widgets::subtitle(ui, "Highlights", help::HIGHLIGHTS);
    let options = [
        Segment {
            label: "Reconstruct",
            selected: adjust.highlights == Highlights::Reconstruct,
            enabled: true,
            help: help::RECONSTRUCT,
        },
        Segment {
            label: "Clip",
            selected: adjust.highlights == Highlights::Clip,
            enabled: true,
            help: help::CLIP,
        },
    ];
    match widgets::choice(ui, &options, 2) {
        Some(0) => adjust.highlights = Highlights::Reconstruct,
        Some(_) => adjust.highlights = Highlights::Clip,
        None => {}
    }
}

/// The Image section's information: the capture and what is set here.
fn info_pane(ui: &mut egui::Ui, adjust: &RawAdjust, source: &Source) {
    let (capture, detail, warning) = capture_summary(source);
    widgets::info_pane(ui, |ui| {
        widgets::info_row(ui, "Capture", capture);
        widgets::info_row(ui, "File", detail.lines().next().unwrap_or(""));
        widgets::info_row(
            ui,
            "Exposure",
            format!(
                "{} · contrast {} · defringe {}",
                EXPOSURE.format(adjust.exposure_ev),
                CONTRAST.format(adjust.contrast),
                DEFRINGE.format(adjust.defringe)
            ),
        );
        let t = &adjust.tone;
        let tone = if t.is_neutral() {
            "As shot".to_string()
        } else {
            format!(
                "highlights {} · shadows {} · whites {} · blacks {}",
                TONE_HIGHLIGHTS.format(t.highlights),
                TONE_SHADOWS.format(t.shadows),
                TONE_WHITES.format(t.whites),
                TONE_BLACKS.format(t.blacks)
            )
        };
        widgets::info_row(ui, "Tone", tone);
        let colour = source.raw().filter(|p| !p.info.monochrome);
        let wb = match colour {
            Some(photo) => {
                let (temp, tint) = photo.temp_tint_for(adjust.white_balance);
                format!(
                    "{} · {} · tint {}",
                    adjust.white_balance.label(),
                    TEMP.format(temp),
                    TINT.format(tint)
                )
            }
            None => "None (no colour to balance)".into(),
        };
        widgets::info_row(ui, "White balance", wb);
        if colour.is_some() {
            let highlights = match adjust.highlights {
                Highlights::Reconstruct => "Reconstructed from unclipped channels",
                Highlights::Clip => "Clipped to white",
            };
            widgets::info_row(ui, "Highlights", highlights);
        }
        widgets::info_row(
            ui,
            "Rotation",
            format!("{}°", u32::from(adjust.rotation) * 90),
        );
        if let Some(w) = warning {
            widgets::info_text(ui, w);
        }
        widgets::info_text(
            ui,
            "Scene adjustments made before the film: tone and colour rendering are left to the film and print.",
        );
    });
}

/// Exposure that puts the scene's log-average luminance at 18 %.
fn auto_exposure(source: &Source, adjust: &RawAdjust) -> f64 {
    match source {
        Source::Raw(photo) => photo.auto_exposure_ev(adjust),
        Source::Raster(_) => {
            let probe = RawAdjust {
                exposure_ev: 0.0,
                ..*adjust
            };
            let scene = source.downscaled(512).develop(&probe);
            let lum: Vec<f32> = match &scene {
                fd_core::SceneImage::Mono { y } => y.data().to_vec(),
                fd_core::SceneImage::Rgb { r, g, b } => r
                    .data()
                    .iter()
                    .zip(g.data())
                    .zip(b.data())
                    .map(|((r, g), b)| 0.2126 * r + 0.7152 * g + 0.0722 * b)
                    .collect(),
            };
            let logs: Vec<f64> = lum
                .iter()
                .filter(|v| **v > 1e-5)
                .map(|v| f64::from(*v).ln())
                .collect();
            if logs.is_empty() {
                return 0.0;
            }
            let mean = (logs.iter().sum::<f64>() / logs.len() as f64).exp();
            ((0.18 / mean).log2() * 3.0).round() / 3.0
        }
    }
}
