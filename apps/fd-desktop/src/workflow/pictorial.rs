//! The Develop panel's pictorial sections: Camera (plate, format, exposure, soft-focus
//! lens), Negative, Print (process, image colour, coats, paper) and Hand work (burning,
//! diffusion, coated border, brushwork). Every control carries a hover explanation.

use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2};
use fd_profiles::pictorial::{ModelSummary, PAPERS, PLATES, PROCESSES, Style};

use crate::widgets::{self, Segment, SliderSpec, inset};

mod help {
    pub const PLATE: &str = "The plate's colour sensitivity: which colours of the scene it sees as bright.\nMost Pictorialists used orthochromatic plates, blind to red.";
    pub const FORMAT: &str = "Plate size. Pictorialists contact printed: the print is the size of the plate, so a larger plate\nmakes a larger print and the paper's texture looks finer against the picture.";
    pub const EV: &str = "Under- or over-exposes the plate in stops. The print is still timed for mid-grey, so this changes\ncharacter, not brightness: more exposure lifts the shadows off the toe; less makes them empty.";
    pub const SOFTNESS: &str = "Soft-focus lens: how much of the light forms a glow round the sharp image, from deliberately\nuncorrected spherical aberration. Highlights bleed into shadows. Stopping down shrank it; 0 is sharp.";
    pub const HALO: &str = "How far the soft-focus glow spreads, as a share of the frame width.";
    pub const CONTRAST: &str = "Contrast of the negative relative to one made for this print process (1×).\nPrinters developed their plates to suit the process: platinum and salt want dense, contrasty\nnegatives; one gum coat wants a thin one.";
    pub const PROCESS: &str = "The printing process: each has its own tonal scale, maximum black, colour and surface.\nThe print is timed so mid-grey prints as a mid-tone on every process.";
    pub const COLOUR: &str = "The colour of the image: the developer, toner, pigment or ink.";
    pub const COATS: &str = "Gum coats printed one over another in register, each given less exposure than the last.\nOne coat is short and pale; more coats deepen the shadows and lengthen the scale.";
    pub const PRINT_EXPOSURE: &str = "Print exposure relative to the timed print (mid-grey as a mid-tone).\nMore exposure makes the print darker; less makes it lighter.";
    pub const PAPER: &str = "The paper: its colour and its tooth (surface texture).";
    pub const TEXTURE: &str =
        "Strength of the paper's texture relative to its own. 0 is a perfectly smooth sheet.";
    pub const CURVE: &str = "Print density against scene stops from the metered grey (0). The strip below is the print's\ncolour from deep shadow (left) to highlight (right).";
    pub const BURN: &str = "Burning in the edges: extra print exposure towards the edges and corners, in stops,\nleading the eye to the centre. 0 is none.";
    pub const DIFFUSION: &str = "Diffusion while printing: a sheet of gauze or celluloid between negative and paper.\nUnlike the lens, it spreads the shadows into the highlights: a darker, moodier softness.";
    pub const DIFFUSION_SIZE: &str =
        "How far the print diffusion spreads, as a share of the frame width.";
    pub const BORDER: &str = "Hand-coated border: the sensitiser was brushed on and stops short of the edges,\nleaving ragged brush marks and bare paper. Width as a share of the frame. 0: coated to the edge.";
    pub const UNEVENNESS: &str = "Strength of the working's marks, relative to its usual amount: lifted sweeps in brushed gum,\nstipple in bromoil, held-back areas under glycerine, uneven coating elsewhere. 0 is perfectly even.";
    pub const WORKING: &str = "How the print was developed and worked by hand. Gum: floated, run or brushed; platinum:\nleft in the tray or brought out under glycerine; bromoil: hard or soft ink.";
    pub const NEW_PATTERN: &str = "A new random pattern for the paper, brush marks and border: the same amounts, another sheet.";
}

/// Section and expandable-row keys, in panel order (for "Edit…", which opens them all).
pub const SECTION_KEYS: [&str; 5] = ["camera", "negative", "print", "handwork", "image"];

const FORMATS: [(&str, f64, &str); 4] = [
    (
        "4×5",
        120.0,
        "4 × 5 inch plate: a small print, the paper's texture large against the picture.",
    ),
    ("5×7", 178.0, "5 × 7 inch plate."),
    (
        "8×10",
        203.0,
        "8 × 10 inch plate: the usual size for exhibition prints.",
    ),
    (
        "11×14",
        356.0,
        "11 × 14 inch plate: a large print with fine texture.",
    ),
];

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

/// Edit fractions as percentages: `values` are scaled ×100 for the controls and written
/// back only when changed, so untouched values keep their exact stored form.
fn percent_controls(ui: &mut egui::Ui, items: &mut [(&SliderSpec, &mut f64, bool)]) {
    let mut shown: Vec<f64> = items.iter().map(|(_, v, _)| **v * 100.0).collect();
    let before = shown.clone();
    {
        let mut controls: Vec<(&SliderSpec, &mut f64, bool)> = items
            .iter()
            .zip(shown.iter_mut())
            .map(|((s, _, on), v)| (*s, v, *on))
            .collect();
        let n = controls.len();
        widgets::controls(ui, &mut controls, n);
    }
    for (((_, v, _), now), was) in items.iter_mut().zip(&shown).zip(&before) {
        if now != was {
            **v = now / 100.0;
        }
    }
}

/// Camera: plate, format, exposure and the soft-focus lens.
pub fn camera_section(
    ui: &mut egui::Ui,
    s: &mut Style,
    summary: Option<&ModelSummary>,
    info: bool,
) {
    if info {
        widgets::info_pane(ui, |ui| {
            if let Some(m) = summary {
                widgets::info_row(ui, "Plate", m.plate_name.clone());
            }
            let format = FORMATS
                .iter()
                .find(|f| (f.1 - s.format_mm).abs() < 0.5)
                .map_or_else(|| format!("{:.0} mm", s.format_mm), |f| f.0.to_string());
            widgets::info_row(ui, "Format", format!("{format}, contact printed"));
            let lens = if s.lens.softness > 0.0 {
                format!(
                    "Soft focus {:.0}% · glow {:.1}% of the width",
                    s.lens.softness * 100.0,
                    s.lens.halo * 100.0
                )
            } else {
                "Sharp".into()
            };
            widgets::info_row(ui, "Lens", lens);
            widgets::info_text(ui, help::PLATE.replace('\n', " "));
        });
    }
    widgets::subtitle(ui, "Plate", help::PLATE);
    let plates: Vec<Segment> = PLATES
        .iter()
        .map(|p| Segment {
            label: match p.id {
                "blue-sensitive" => "Blue",
                "orthochromatic" => "Ortho",
                "panchromatic" => "Pan",
                _ => p.name,
            },
            selected: s.plate == p.id,
            enabled: true,
            help: p.about,
        })
        .collect();
    if let Some(i) = widgets::choice(ui, &plates, 3) {
        s.plate = PLATES[i].id.to_string();
    }
    widgets::subtitle(ui, "Format", help::FORMAT);
    let formats: Vec<Segment> = FORMATS
        .iter()
        .map(|(label, mm, help)| Segment {
            label,
            selected: (s.format_mm - mm).abs() < 0.5,
            enabled: true,
            help,
        })
        .collect();
    if let Some(i) = widgets::choice(ui, &formats, 4) {
        s.format_mm = FORMATS[i].1;
    }
    let ev = SliderSpec {
        signed: true,
        ..spec(
            "pict.ev",
            "Exposure",
            help::EV,
            (-3.0, 3.0, 0.0, 1.0 / 3.0),
            2,
            " EV",
        )
    };
    widgets::slider(ui, &ev, &mut s.ev_compensation, true);
    ui.add_space(4.0);
    widgets::subtitle(ui, "Soft-focus lens", help::SOFTNESS);
    let softness = spec(
        "pict.softness",
        "Softness",
        help::SOFTNESS,
        (0.0, 90.0, 0.0, 1.0),
        0,
        "%",
    );
    let halo = SliderSpec {
        log: true,
        ..spec(
            "pict.halo",
            "Glow size",
            help::HALO,
            (0.1, 4.0, 0.6, 0.05),
            2,
            "%",
        )
    };
    let on = s.lens.softness > 0.0;
    percent_controls(
        ui,
        &mut [
            (&softness, &mut s.lens.softness, true),
            (&halo, &mut s.lens.halo, on),
        ],
    );
}

/// Negative: contrast, made for the print process.
pub fn negative_section(
    ui: &mut egui::Ui,
    s: &mut Style,
    summary: Option<&ModelSummary>,
    info: bool,
) {
    if info {
        widgets::info_pane(ui, |ui| {
            if let Some(m) = summary {
                widgets::info_row(
                    ui,
                    "Density range",
                    format!("{:.2} (zone I to VIII)", m.negative_range),
                );
                widgets::info_row(
                    ui,
                    "Print needs",
                    format!("{:.2} ({})", m.print_range, m.process_name),
                );
            }
            widgets::info_text(ui, help::CONTRAST.replace('\n', " "));
        });
    }
    let contrast = spec(
        "pict.contrast",
        "Contrast",
        help::CONTRAST,
        (0.5, 1.8, 1.0, 0.01),
        2,
        "×",
    );
    widgets::slider(ui, &contrast, &mut s.negative_contrast, true);
    if let Some(m) = summary {
        widgets::note(
            ui,
            format!(
                "Density range {:.2} for a print scale of {:.2}",
                m.negative_range, m.print_range
            ),
            help::CONTRAST,
        );
    }
}

/// Print: process, image colour, coats, exposure, paper and texture; the tone curve below.
pub fn print_section(ui: &mut egui::Ui, s: &mut Style, summary: Option<&ModelSummary>, info: bool) {
    let process = s.process_spec().ok();
    if info {
        widgets::info_pane(ui, |ui| {
            if let Some(m) = summary {
                widgets::info_row(ui, "Process", m.process_name);
                widgets::info_row(ui, "Colour", m.colour_name);
                if process.is_some_and(|p| p.has_coats()) {
                    widgets::info_row(ui, "Coats", format!("{}", m.coats));
                }
                widgets::info_row(ui, "Paper", m.paper_name);
                widgets::info_row(ui, "Calibration", m.level.label());
            }
            if let Some(p) = process {
                widgets::info_text(ui, p.about.replace('\n', " "));
            }
        });
    }
    let mut chosen = None;
    widgets::dropdown(
        ui,
        "pict.process",
        "Process",
        &fd_profiles::pictorial::process_label(&s.print),
        help::PROCESS,
        |ui| {
            for p in &PROCESSES {
                if ui
                    .add(egui::Button::selectable(s.print == p.id, p.name))
                    .on_hover_text(p.about)
                    .clicked()
                {
                    chosen = Some(p.id);
                }
            }
        },
    );
    if let Some(id) = chosen {
        s.set_process(id);
    }
    if let Ok(p) = s.process_spec() {
        widgets::subtitle(ui, "Colour", help::COLOUR);
        let current = p.colour(&s.colour).id;
        let colours: Vec<Segment> = p
            .colours
            .iter()
            .map(|c| Segment {
                label: c.name,
                selected: c.id == current,
                enabled: true,
                help: c.about,
            })
            .collect();
        if let Some(i) = widgets::choice(ui, &colours, 3) {
            s.colour = if i == 0 {
                String::new()
            } else {
                p.colours[i].id.to_string()
            };
        }
        if p.has_coats() {
            widgets::subtitle(ui, "Gum coats", help::COATS);
            let coats = if s.coats == 0 {
                p.default_coats()
            } else {
                s.coats
            };
            const LABELS: [&str; 4] = ["1", "2", "3", "4"];
            let segments: Vec<Segment> = LABELS
                .iter()
                .enumerate()
                .map(|(i, label)| Segment {
                    label,
                    selected: usize::from(coats) == i + 1,
                    enabled: true,
                    help: help::COATS,
                })
                .collect();
            if let Some(i) = widgets::choice(ui, &segments, 4) {
                let n = i as u8 + 1;
                s.coats = if n == p.default_coats() { 0 } else { n };
            }
        }
    }
    let exposure = SliderSpec {
        signed: true,
        ..spec(
            "pict.print_exposure",
            "Print exposure",
            help::PRINT_EXPOSURE,
            (-2.0, 2.0, 0.0, 1.0 / 12.0),
            2,
            " stops",
        )
    };
    widgets::slider(ui, &exposure, &mut s.print_exposure, true);
    let mut paper = None;
    widgets::dropdown(
        ui,
        "pict.paper",
        "Paper",
        &fd_profiles::pictorial::paper_label(&s.paper),
        help::PAPER,
        |ui| {
            for p in &PAPERS {
                if ui
                    .add(egui::Button::selectable(s.paper == p.id, p.name))
                    .on_hover_text(p.about)
                    .clicked()
                {
                    paper = Some(p.id);
                }
            }
        },
    );
    if let Some(id) = paper {
        s.paper = id.to_string();
    }
    let texture = spec(
        "pict.texture",
        "Texture",
        help::TEXTURE,
        (0.0, 2.5, 1.0, 0.05),
        2,
        "×",
    );
    widgets::slider(ui, &texture, &mut s.texture, true);
    widgets::subsection(ui, "Tone curve", help::CURVE, |ui| {
        inset(ui, |ui| tone_plot(ui, summary))
    });
}

/// Hand work: burning, diffusion, the coated border and the process's brushwork.
pub fn handwork_section(ui: &mut egui::Ui, s: &mut Style, info: bool) {
    let process = s.process_spec().ok();
    let working = process.map(|p| p.working(&s.working));
    let h = &mut s.hand;
    if info {
        widgets::info_pane(ui, |ui| {
            if let Some(w) = working {
                widgets::info_row(ui, "Working", w.name);
            }
            let or_none = |on: bool, text: String| if on { text } else { "None".into() };
            widgets::info_row(
                ui,
                "Edges burnt",
                or_none(h.burn != 0.0, format!("{:+.1} stops", h.burn)),
            );
            widgets::info_row(
                ui,
                "Diffusion",
                or_none(
                    h.diffusion > 0.0,
                    format!(
                        "{:.0}% · {:.1}% of the width",
                        h.diffusion * 100.0,
                        h.diffusion_size * 100.0
                    ),
                ),
            );
            widgets::info_row(
                ui,
                "Coated border",
                or_none(
                    h.border > 0.0,
                    format!("{:.1}% of the width", h.border * 100.0),
                ),
            );
            widgets::info_row(ui, "Brushwork", format!("{:.2}×", h.unevenness));
            widgets::info_row(ui, "Pattern", format!("No. {}", s.seed));
            if let Some(w) = working {
                widgets::info_text(ui, w.about.replace('\n', " "));
            }
            widgets::info_text(
                ui,
                "Press D and click the image to see the paper and brushwork at 1:1.",
            );
        });
    }
    if let (Some(p), Some(current)) = (process, working)
        && p.workings.len() > 1
    {
        widgets::subtitle(ui, "Working", help::WORKING);
        let segments: Vec<Segment> = p
            .workings
            .iter()
            .map(|w| Segment {
                label: w.name,
                selected: w.id == current.id,
                enabled: true,
                help: w.about,
            })
            .collect();
        if let Some(i) = widgets::choice(ui, &segments, segments.len()) {
            s.working = if i == 0 {
                String::new()
            } else {
                p.workings[i].id.to_string()
            };
        }
    }
    let h = &mut s.hand;
    let burn = SliderSpec {
        signed: true,
        ..spec(
            "pict.burn",
            "Burn edges",
            help::BURN,
            (-1.0, 3.0, 0.0, 1.0 / 6.0),
            2,
            " stops",
        )
    };
    let unevenness = spec(
        "pict.unevenness",
        "Brushwork",
        help::UNEVENNESS,
        (0.0, 2.5, 1.0, 0.05),
        2,
        "×",
    );
    widgets::controls(
        ui,
        &mut [
            (&burn, &mut h.burn, true),
            (&unevenness, &mut h.unevenness, true),
        ],
        2,
    );
    let diffusion = spec(
        "pict.diffusion",
        "Diffusion",
        help::DIFFUSION,
        (0.0, 60.0, 0.0, 1.0),
        0,
        "%",
    );
    let diffusion_size = SliderSpec {
        log: true,
        ..spec(
            "pict.diffusion_size",
            "Diffusion size",
            help::DIFFUSION_SIZE,
            (0.1, 3.0, 0.4, 0.05),
            2,
            "%",
        )
    };
    let border = spec(
        "pict.border",
        "Coated border",
        help::BORDER,
        (0.0, 15.0, 0.0, 0.5),
        1,
        "%",
    );
    let on = h.diffusion > 0.0;
    percent_controls(
        ui,
        &mut [
            (&diffusion, &mut h.diffusion, true),
            (&diffusion_size, &mut h.diffusion_size, on),
            (&border, &mut h.border, true),
        ],
    );
    inset(ui, |ui| {
        let new_pattern = if widgets::dials(ui.ctx()) {
            widgets::neon_button(ui, "New pattern", ui.available_width(), true)
        } else {
            widgets::text_button(ui, "New pattern", false, true)
        };
        if new_pattern.on_hover_text(help::NEW_PATTERN).clicked() {
            s.seed = s
                .seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1)
                % 100_000;
        }
    });
}

/// Print density against scene stops, with a strip of the print's colours.
fn tone_plot(ui: &mut egui::Ui, summary: Option<&ModelSummary>) {
    let Some(m) = summary else {
        ui.weak("No curve: the style can't be rendered.");
        return;
    };
    let width = ui.available_width().min(320.0);
    let (response, painter) = ui.allocate_painter(Vec2::new(width, 130.0), Sense::hover());
    let rect = response.rect.shrink(4.0);
    let plot = egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.max.y - 18.0));
    let (lo, hi) = (-6.0, 5.0);
    let d_max = m.curve.iter().map(|p| p.1).fold(1.0f64, f64::max).ceil();
    let to_screen = |stops: f64, d: f64| {
        Pos2::new(
            plot.min.x + ((stops - lo) / (hi - lo)) as f32 * plot.width(),
            plot.max.y - (d / d_max).clamp(0.0, 1.0) as f32 * plot.height(),
        )
    };
    let grid = Stroke::new(0.5, ui.visuals().weak_text_color().gamma_multiply(0.5));
    for k in [-4.0, -2.0, 0.0, 2.0, 4.0] {
        painter.line_segment([to_screen(k, 0.0), to_screen(k, d_max)], grid);
    }
    let mut d = 0.5;
    while d < d_max {
        painter.line_segment([to_screen(lo, d), to_screen(hi, d)], grid);
        d += 0.5;
    }
    let points: Vec<Pos2> = m.curve.iter().map(|&(x, d)| to_screen(x, d)).collect();
    painter.add(egui::Shape::line(
        points,
        Stroke::new(1.8, ui.visuals().strong_text_color()),
    ));
    // The print's colours, deep shadow to highlight (−4 to +4 stops), in sRGB.
    let n = m.swatches.len().max(1) as f32;
    let strip_w = rect.width() / n;
    for (i, c) in m.swatches.iter().enumerate() {
        let srgb = |v: f64| {
            let v = v.clamp(0.0, 1.0);
            let e = if v <= 0.003_130_8 {
                12.92 * v
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            };
            (e * 255.0).round() as u8
        };
        let r = egui::Rect::from_min_size(
            egui::pos2(rect.min.x + i as f32 * strip_w, rect.max.y - 14.0),
            Vec2::new(strip_w, 14.0),
        );
        painter.rect_filled(
            r,
            0.0,
            Color32::from_rgb(srgb(c[0]), srgb(c[1]), srgb(c[2])),
        );
    }
    response.on_hover_text(help::CURVE);
}
