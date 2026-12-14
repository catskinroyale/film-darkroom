//! The Develop panel's process sections. Black and white (`mono`): Film, Development,
//! Film compression, Grain and Print. Colour (`colour`): Film, Film compression, Light,
//! Grain and Print. Pictorial (`pictorial`): Camera, Negative, Print and Hand work. Film
//! compression is shared (here), and so is the Image section before the film
//! (`image_panel`).

pub mod colour;
pub mod mono;
pub mod pictorial;

use eframe::egui::{self, Pos2, Sense, Stroke, Vec2};
use fd_profiles::{CompressionSpec, ModelSummary, Style};

use crate::widgets::{self, SliderSpec, inset};

mod help {
    pub const COMPRESSION: &str = "Film compression: rolls the photo's highlights off towards the mid-tones, the way a negative\nkeeps absorbing light where a sensor clips. Gives a softer, more analogue highlight range.";
    pub const IMPACT: &str = "How strongly highlights are pulled towards the mid-tones. 0 is off.";
    pub const TONAL_RANGE: &str = "How far down the tones compression reaches: low values touch only the brightest highlights,\n100 reaches almost to the deep shadows.";
    pub const WHITE_POINT: &str = "Top of the compressed range. Lower: more highlight contrast, clipping sooner.\nHigher: flatter, greyer highlights. 100 is neutral.";
    pub const COLOUR_DENSITY: &str = "Saturation of the compressed highlights. 0 fades them towards neutral, like colour negative;\n100 keeps their colour, like slide film.";
    pub const COMPRESSION_CURVE: &str = "Scene stops in (across) against stops out (up), 0 = mid-grey.\nThe diagonal is no change; the line bends where highlights are compressed.";
}

fn spec<'a>(
    id: &'a str,
    label: &'a str,
    help: &'a str,
    (min, max, default, step): (f64, f64, f64, f64),
    decimals: usize,
    suffix: &'a str,
) -> SliderSpec<'a> {
    SliderSpec {
        id,
        label,
        help,
        min,
        max,
        default,
        step,
        decimals,
        suffix,
        signed: false,
        log: false,
    }
}

/// Section and expandable-row keys of every process (for "Edit…", which opens them all).
pub fn section_keys() -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = mono::SECTION_KEYS.to_vec();
    for k in colour::SECTION_KEYS
        .into_iter()
        .chain(pictorial::SECTION_KEYS)
    {
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    keys
}

/// The sections for the draft's process.
pub fn sections(ui: &mut egui::Ui, draft: &mut Style, summary: Option<&ModelSummary>) {
    match draft {
        Style::Mono(s) => {
            let summary = summary.and_then(ModelSummary::as_mono);
            widgets::section_with_info(ui, "film", "Film", true, |ui, info| {
                mono::film_section(ui, s, info)
            });
            widgets::section_with_info(ui, "development", "Development", true, |ui, info| {
                mono::development_section(ui, s, summary, info)
            });
            widgets::section_with_info(ui, "compression", "Film compression", false, |ui, info| {
                compression_section(ui, &mut s.compression, false, info)
            });
            widgets::section_with_info(ui, "grain", "Grain", false, |ui, info| {
                mono::grain_section(ui, s, summary, info)
            });
            widgets::section_with_info(ui, "print", "Print", false, |ui, info| {
                mono::print_section(ui, s, info)
            });
        }
        Style::Colour(s) => {
            let summary = summary.and_then(ModelSummary::as_colour);
            widgets::section_with_info(ui, "film", "Film", true, |ui, info| {
                colour::film_section(ui, s, summary, info)
            });
            widgets::section_with_info(ui, "compression", "Film compression", false, |ui, info| {
                compression_section(ui, &mut s.compression, true, info)
            });
            widgets::section_with_info(ui, "light", "Light", false, |ui, info| {
                colour::light_section(ui, s, info)
            });
            widgets::section_with_info(ui, "grain", "Grain", false, |ui, info| {
                colour::grain_section(ui, s, summary, info)
            });
            widgets::section_with_info(ui, "print", "Print", true, |ui, info| {
                colour::print_section(ui, s, info)
            });
        }
        Style::Pictorial(s) => {
            let summary = summary.and_then(ModelSummary::as_pictorial);
            widgets::section_with_info(ui, "camera", "Camera", true, |ui, info| {
                pictorial::camera_section(ui, s, summary, info)
            });
            widgets::section_with_info(ui, "negative", "Negative", false, |ui, info| {
                pictorial::negative_section(ui, s, summary, info)
            });
            widgets::section_with_info(ui, "print", "Print", true, |ui, info| {
                pictorial::print_section(ui, s, summary, info)
            });
            widgets::section_with_info(ui, "handwork", "Hand work", true, |ui, info| {
                pictorial::handwork_section(ui, s, info)
            });
        }
    }
}

/// Film compression: the highlights rolled off before the film (both processes; colour
/// density only for colour).
pub fn compression_section(ui: &mut egui::Ui, c: &mut CompressionSpec, colour: bool, info: bool) {
    if info {
        widgets::info_pane(ui, |ui| {
            let state = if c.impact > 0.0 {
                format!("On · impact {:.0}", c.impact)
            } else {
                "Off".into()
            };
            widgets::info_row(ui, "Compression", state);
            if c.impact > 0.0 {
                widgets::info_row(ui, "Tonal range", format!("{:.0}", c.tonal_range));
                widgets::info_row(ui, "White point", format!("{:.0}", c.white_point));
                if colour {
                    widgets::info_row(ui, "Colour density", format!("{:.0}", c.colour_density));
                }
            }
            widgets::info_text(ui, help::COMPRESSION.replace('\n', " "));
        });
    }
    let on = c.impact > 0.0;
    let impact = spec(
        "compression.impact",
        "Impact",
        help::IMPACT,
        (0.0, 100.0, 0.0, 1.0),
        0,
        "",
    );
    let tonal_range = spec(
        "compression.tonal_range",
        "Tonal range",
        help::TONAL_RANGE,
        (0.0, 100.0, 50.0, 1.0),
        0,
        "",
    );
    let white_point = spec(
        "compression.white_point",
        "White point",
        help::WHITE_POINT,
        (50.0, 120.0, 100.0, 1.0),
        0,
        "",
    );
    let colour_density = spec(
        "compression.colour_density",
        "Colour density",
        help::COLOUR_DENSITY,
        (0.0, 100.0, 100.0, 1.0),
        0,
        "",
    );
    let mut controls = vec![
        (&impact, &mut c.impact, true),
        (&tonal_range, &mut c.tonal_range, on),
        (&white_point, &mut c.white_point, on),
    ];
    if colour {
        controls.push((&colour_density, &mut c.colour_density, on));
    }
    let n = controls.len();
    widgets::controls(ui, &mut controls, n);
    inset(ui, |ui| compression_plot(ui, &c.compression()));
}

/// Stops in against stops out, with the identity diagonal.
fn compression_plot(ui: &mut egui::Ui, c: &fd_core::Compression) {
    let width = ui.available_width().min(320.0);
    let (response, painter) = ui.allocate_painter(Vec2::new(width, 110.0), Sense::hover());
    let rect = response.rect.shrink(4.0);
    let (lo, hi) = (-6.0, 8.0);
    let to_screen = |u: f64, v: f64| {
        Pos2::new(
            rect.min.x + ((u - lo) / (hi - lo)) as f32 * rect.width(),
            rect.max.y - ((v.clamp(lo, hi) - lo) / (hi - lo)) as f32 * rect.height(),
        )
    };
    let grid = Stroke::new(0.5, ui.visuals().weak_text_color().gamma_multiply(0.5));
    for k in [-4.0, -2.0, 0.0, 2.0, 4.0, 6.0] {
        painter.line_segment([to_screen(k, lo), to_screen(k, hi)], grid);
        painter.line_segment([to_screen(lo, k), to_screen(hi, k)], grid);
    }
    painter.line_segment(
        [to_screen(lo, lo), to_screen(hi, hi)],
        Stroke::new(1.0, ui.visuals().weak_text_color()),
    );
    let points: Vec<Pos2> = c
        .curve(lo, hi, 113)
        .into_iter()
        .map(|(u, v)| to_screen(u, v))
        .collect();
    painter.add(egui::Shape::line(
        points,
        Stroke::new(1.8, ui.visuals().strong_text_color()),
    ));
    response.on_hover_text(help::COMPRESSION_CURVE);
}
